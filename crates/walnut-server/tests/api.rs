//! End-to-end tests: real routes, real SQLite files, a fake clock and an in-memory mailer.
//! Requests are sent straight into the axum `Router` (no network port is opened).

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use walnut_server::mailer::MemoryMailer;
use walnut_server::{ServerConfig, build_state, router, totp};

struct Harness {
    app: Router,
    mailer: MemoryMailer,
    clock: Arc<AtomicI64>,
    _dir: std::path::PathBuf,
}

fn harness(name: &str) -> Harness {
    let dir = std::env::temp_dir().join(format!("walnut-server-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mailer = MemoryMailer::default();
    // 2026-11-19 12:00:00 UTC
    let clock = Arc::new(AtomicI64::new(1_795_089_600));
    let c = clock.clone();
    let config = ServerConfig { base_url: "http://test.local".into(), secure_cookies: false, fast_hashing: true };
    let state = build_state(dir.clone(), Arc::new(mailer.clone()), config, Arc::new(move || c.load(Ordering::SeqCst))).unwrap();
    Harness { app: router(state), mailer, clock, _dir: dir }
}

/// A browser stand-in: remembers the session cookie between requests.
struct Client {
    app: Router,
    cookie: Option<String>,
}

impl Client {
    fn new(app: &Router) -> Client {
        Client { app: app.clone(), cookie: None }
    }

    async fn send(&mut self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut req = Request::builder().method(method).uri(path);
        if let Some(c) = &self.cookie {
            req = req.header(header::COOKIE, c);
        }
        let body = match body {
            Some(v) => {
                req = req.header(header::CONTENT_TYPE, "application/json");
                Body::from(v.to_string())
            }
            None => Body::empty(),
        };
        let resp = self.app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
        let status = resp.status();
        if let Some(set) = resp.headers().get(header::SET_COOKIE).and_then(|v| v.to_str().ok()) {
            let pair = set.split(';').next().unwrap().to_string();
            // A removal cookie has an empty value: forget it.
            self.cookie = if pair.ends_with('=') { None } else { Some(pair) };
        }
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    async fn get(&mut self, path: &str) -> (StatusCode, Value) {
        self.send(Method::GET, path, None).await
    }
    async fn post(&mut self, path: &str, body: Value) -> (StatusCode, Value) {
        self.send(Method::POST, path, Some(body)).await
    }
}

const EMAIL: &str = "ada@example.org";
const PASSWORD: &str = "correct horse battery";

/// Register, read the email, click the link.
async fn register_and_verify(h: &Harness, c: &mut Client, email: &str) {
    let (status, _) = c.post("/api/register", json!({ "email": email, "password": PASSWORD })).await;
    assert_eq!(status, StatusCode::CREATED);
    let body = h.mailer.sent.lock().unwrap().iter().rev().find(|m| m.to == email).expect("verification mail").body.clone();
    let token = body.split("token=").nth(1).unwrap().split_whitespace().next().unwrap().to_string();
    let (status, _) = c.post("/api/verify-email", json!({ "token": token })).await;
    assert_eq!(status, StatusCode::OK);
}

async fn login(c: &mut Client, email: &str) -> StatusCode {
    c.post("/api/login", json!({ "email": email, "password": PASSWORD })).await.0
}

#[tokio::test]
async fn full_journey_register_verify_login_and_use_the_api() {
    let h = harness("journey");
    let mut c = Client::new(&h.app);
    assert_eq!(c.get("/api/me").await.0, StatusCode::UNAUTHORIZED);

    register_and_verify(&h, &mut c, EMAIL).await;
    assert_eq!(login(&mut c, EMAIL).await, StatusCode::OK);
    let (_, me) = c.get("/api/me").await;
    assert_eq!(me["email"], EMAIL);

    let (status, tx) = c.post("/api/transactions", json!({ "title": "Coffee beans", "amount": "12.50", "date": "2026-11-15", "expense": true })).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(tx["amount"], "-12.50");
    c.post("/api/transactions", json!({ "title": "Salary", "amount": "3000", "date": "2026-11-01" })).await;

    let (_, list) = c.get("/api/transactions").await;
    assert_eq!(list.as_array().unwrap().len(), 2);
    let (_, found) = c.get("/api/transactions?q=coff").await;
    assert_eq!(found.as_array().unwrap().len(), 1, "prefix full-text search");
    let (_, accounts) = c.get("/api/accounts").await;
    assert_eq!(accounts[0]["balance"], "2987.50");

    let id = tx["id"].as_i64().unwrap();
    assert_eq!(c.send(Method::DELETE, &format!("/api/transactions/{id}"), None).await.0, StatusCode::NO_CONTENT);
    assert_eq!(c.send(Method::DELETE, &format!("/api/transactions/{id}"), None).await.0, StatusCode::NOT_FOUND);

    assert_eq!(c.post("/api/logout", json!({})).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/me").await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn login_needs_a_verified_email_and_never_reveals_which_part_was_wrong() {
    let h = harness("verified");
    let mut c = Client::new(&h.app);
    c.post("/api/register", json!({ "email": EMAIL, "password": PASSWORD })).await;
    let (status, body) = c.post("/api/login", json!({ "email": EMAIL, "password": PASSWORD })).await;
    assert_eq!((status, &body["error"]), (StatusCode::FORBIDDEN, &json!("email_not_verified")));

    let wrong_password = c.post("/api/login", json!({ "email": EMAIL, "password": "not the password" })).await;
    let unknown_email = c.post("/api/login", json!({ "email": "nobody@example.org", "password": "whatever it is" })).await;
    assert_eq!(wrong_password, unknown_email, "identical status and body: no account enumeration");
    assert_eq!(wrong_password.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn verification_links_work_once_and_duplicates_are_refused() {
    let h = harness("once");
    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    let token = {
        // Register a second account so we have a fresh link to reuse.
        c.post("/api/register", json!({ "email": "b@example.org", "password": PASSWORD })).await;
        let body = h.mailer.sent.lock().unwrap().last().unwrap().body.clone();
        body.split("token=").nth(1).unwrap().split_whitespace().next().unwrap().to_string()
    };
    assert_eq!(c.post("/api/verify-email", json!({ "token": token })).await.0, StatusCode::OK);
    assert_eq!(c.post("/api/verify-email", json!({ "token": token })).await.0, StatusCode::BAD_REQUEST, "second use fails");
    assert_eq!(c.post("/api/register", json!({ "email": " ADA@example.org ", "password": PASSWORD })).await.0, StatusCode::CONFLICT);
    assert_eq!(c.post("/api/register", json!({ "email": "nonsense", "password": PASSWORD })).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(c.post("/api/register", json!({ "email": "c@example.org", "password": "short" })).await.0, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn sessions_expire() {
    let h = harness("expiry");
    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    login(&mut c, EMAIL).await;
    assert_eq!(c.get("/api/me").await.0, StatusCode::OK);
    h.clock.fetch_add(8 * 24 * 3600, Ordering::SeqCst); // eight days later
    assert_eq!(c.get("/api/me").await.0, StatusCode::UNAUTHORIZED);
}

fn code_for(secret_b32: &str, unix: i64) -> String {
    let secret = base32::decode(base32::Alphabet::Rfc4648 { padding: false }, secret_b32).unwrap();
    format!("{:06}", totp::totp_at(&secret, unix as u64))
}

#[tokio::test]
async fn two_factor_setup_login_and_replay_protection() {
    let h = harness("totp");
    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    login(&mut c, EMAIL).await;

    let (status, setup) = c.post("/api/totp/setup", json!({})).await;
    assert_eq!(status, StatusCode::OK);
    let secret = setup["secret"].as_str().unwrap().to_string();
    assert!(setup["otpauth_uri"].as_str().unwrap().starts_with("otpauth://totp/Walnut:ada%40example.org?secret="));
    let now = h.clock.load(Ordering::SeqCst);

    // Enabling needs a correct code, which proves the user really scanned the secret.
    assert_eq!(c.post("/api/totp/enable", json!({ "code": "000000" })).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(c.post("/api/totp/enable", json!({ "code": code_for(&secret, now) })).await.0, StatusCode::OK);
    assert_eq!(c.post("/api/totp/setup", json!({})).await.0, StatusCode::CONFLICT);
    c.post("/api/logout", json!({})).await;

    // From now on a password alone is not enough.
    let (status, body) = c.post("/api/login", json!({ "email": EMAIL, "password": PASSWORD })).await;
    assert_eq!((status, &body["error"]), (StatusCode::UNAUTHORIZED, &json!("totp_required")));

    // The step used to enable 2FA is burnt, so the same code cannot be replayed...
    let replay = c.post("/api/login", json!({ "email": EMAIL, "password": PASSWORD, "code": code_for(&secret, now) })).await;
    assert_eq!(replay.1["error"], "invalid_totp");
    // ...but the next 30-second code works.
    h.clock.fetch_add(30, Ordering::SeqCst);
    let ok = c.post("/api/login", json!({ "email": EMAIL, "password": PASSWORD, "code": code_for(&secret, now + 30) })).await;
    assert_eq!(ok.0, StatusCode::OK);
    c.post("/api/logout", json!({})).await;
    // Using that same code again is refused.
    let again = c.post("/api/login", json!({ "email": EMAIL, "password": PASSWORD, "code": code_for(&secret, now + 30) })).await;
    assert_eq!(again.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn every_user_has_a_private_database() {
    let h = harness("isolation");
    let (mut a, mut b) = (Client::new(&h.app), Client::new(&h.app));
    register_and_verify(&h, &mut a, "a@example.org").await;
    register_and_verify(&h, &mut b, "b@example.org").await;
    login(&mut a, "a@example.org").await;
    login(&mut b, "b@example.org").await;

    let (_, tx) = a.post("/api/transactions", json!({ "title": "Secret gift", "amount": "99", "date": "2026-11-10", "expense": true })).await;
    assert_eq!(a.get("/api/transactions").await.1.as_array().unwrap().len(), 1);
    assert_eq!(b.get("/api/transactions").await.1.as_array().unwrap().len(), 0, "B sees nothing of A's data");
    let id = tx["id"].as_i64().unwrap();
    assert_eq!(b.send(Method::DELETE, &format!("/api/transactions/{id}"), None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(a.get("/api/transactions").await.1.as_array().unwrap().len(), 1, "and cannot delete it");
}

#[tokio::test]
async fn bad_input_is_reported_field_by_field() {
    let h = harness("validation");
    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    login(&mut c, EMAIL).await;
    let (status, body) = c.post("/api/transactions", json!({ "title": "  ", "amount": "12.345", "date": "yesterday" })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let fields: Vec<&str> = body["fields"].as_array().unwrap().iter().map(|f| f["field"].as_str().unwrap()).collect();
    assert!(fields.contains(&"title") && fields.contains(&"amount") && fields.contains(&"date"), "{body}");
    // Malformed JSON never reaches the handler.
    let (status, _) = c.send(Method::POST, "/api/transactions", Some(json!("just a string"))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

// ANCHOR: limit_test
#[tokio::test]
async fn list_limit_is_clamped_to_a_sane_range() {
    let h = harness("limit");
    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    login(&mut c, EMAIL).await;
    for i in 1..=3 {
        c.post("/api/transactions", json!({ "title": format!("Item {i}"), "amount": "1", "date": "2026-11-10" })).await;
    }
    assert_eq!(c.get("/api/transactions?limit=2").await.1.as_array().unwrap().len(), 2);
    assert_eq!(c.get("/api/transactions?limit=0").await.1.as_array().unwrap().len(), 1, "0 is raised to 1");
    assert_eq!(c.get("/api/transactions?limit=99999").await.1.as_array().unwrap().len(), 3, "huge limits are capped at 500");
}
// ANCHOR_END: limit_test
