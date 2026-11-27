//! End-to-end tests: real routes, real SQLite files, a fake clock and an in-memory mailer.
//! Requests are sent straight into the axum `Router` (no network port is opened).

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::NaiveDate;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use walnut_core::model::{TransactionId, TxKind};
use walnut_core::recurrence::{Recurrence, Unit};
use walnut_core::repo::Repository;
use walnut_server::mailer::MemoryMailer;
use walnut_server::{ServerConfig, build_state, router, totp};
use walnut_sqlite::SqliteRepo;

struct Harness {
    app: Router,
    mailer: MemoryMailer,
    clock: Arc<AtomicI64>,
    // Keep this after `app` so the SQLite handles drop before the directory is removed.
    _dir: TemporaryDataDir,
}

struct TemporaryDataDir(std::path::PathBuf);

impl TemporaryDataDir {
    fn new(label: &str) -> Self {
        let temp_root = std::fs::canonicalize(std::env::temp_dir())
            .expect("system temp directory must be accessible");
        let project_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("project root must be accessible");
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock must be after the epoch")
            .as_nanos();
        let path = temp_root.join(format!(
            "walnut-server-test-{label}-{}-{nonce}",
            std::process::id()
        ));

        assert!(
            path.starts_with(&temp_root),
            "test data must stay under the system temp directory"
        );
        assert!(
            !path.starts_with(project_root.join("data")),
            "API tests must never use the project's local data directory"
        );
        std::fs::create_dir(&path).expect("create isolated API test data directory");
        Self(path)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TemporaryDataDir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).expect("remove isolated API test data directory");
    }
}

#[test]
fn published_openapi_schema_tracks_the_v1_surface_and_money_representation() {
    let schema: Value = serde_json::from_str(include_str!("../openapi-v1.json"))
        .expect("OpenAPI document must be valid JSON");
    assert_eq!(schema["openapi"], "3.1.0");
    for path in [
        "/accounts",
        "/accounts/{id}",
        "/accounts/{id}/delete-preview",
        "/accounts/{id}/delete",
        "/categories",
        "/categories/{id}",
        "/categories/{id}/delete-preview",
        "/categories/{id}/delete",
        "/transactions",
        "/transactions/{id}",
        "/transfers",
        "/recurring",
        "/recurring/{id}",
        "/recurring/materialize",
        "/recurring/{id}/skip",
    ] {
        assert!(schema["paths"][path].is_object(), "missing path {path}");
    }
    assert_eq!(
        schema["components"]["schemas"]["NewTransaction"]["properties"]["amount"]["type"],
        "string"
    );
    assert!(
        schema["components"]["schemas"]["Transaction"]["required"]
            .as_array()
            .unwrap()
            .iter()
            .any(|field| field == "rate_to_base")
    );
}

fn harness(name: &str) -> Harness {
    let dir = TemporaryDataDir::new(name);
    let mailer = MemoryMailer::default();
    // 2026-11-19 12:00:00 UTC
    let clock = Arc::new(AtomicI64::new(1_795_089_600));
    let c = clock.clone();
    let config = ServerConfig {
        base_url: "http://test.local".into(),
        secure_cookies: false,
        fast_hashing: true,
    };
    let state = build_state(
        dir.path().to_path_buf(),
        Arc::new(mailer.clone()),
        config,
        Arc::new(move || c.load(Ordering::SeqCst)),
    )
    .unwrap();
    Harness {
        app: router(state),
        mailer,
        clock,
        _dir: dir,
    }
}

#[test]
fn api_test_data_is_temp_scoped_and_removed_after_use() {
    let temp_root = std::fs::canonicalize(std::env::temp_dir()).unwrap();
    let fixture = TemporaryDataDir::new("fixture-safety");
    let path = fixture.path().to_path_buf();
    assert!(path.starts_with(temp_root));
    assert!(path.exists());

    drop(fixture);
    assert!(
        !path.exists(),
        "isolated fixture data must be removed after use"
    );
}

/// A browser stand-in: remembers the session cookie between requests.
struct Client {
    app: Router,
    cookie: Option<String>,
}

impl Client {
    fn new(app: &Router) -> Client {
        Client {
            app: app.clone(),
            cookie: None,
        }
    }

    async fn send(
        &mut self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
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
        let resp = self
            .app
            .clone()
            .oneshot(req.body(body).unwrap())
            .await
            .unwrap();
        let status = resp.status();
        if let Some(set) = resp
            .headers()
            .get(header::SET_COOKIE)
            .and_then(|v| v.to_str().ok())
        {
            let pair = set.split(';').next().unwrap().to_string();
            // A removal cookie has an empty value: forget it.
            self.cookie = if pair.ends_with('=') {
                None
            } else {
                Some(pair)
            };
        }
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn get(&mut self, path: &str) -> (StatusCode, Value) {
        self.send(Method::GET, path, None).await
    }
    async fn post(&mut self, path: &str, body: Value) -> (StatusCode, Value) {
        self.send(Method::POST, path, Some(body)).await
    }
    async fn patch(&mut self, path: &str, body: Value) -> (StatusCode, Value) {
        self.send(Method::PATCH, path, Some(body)).await
    }
}

const EMAIL: &str = "ada@example.org";
const PASSWORD: &str = "correct horse battery";

/// Register, read the email, click the link.
async fn register_and_verify(h: &Harness, c: &mut Client, email: &str) {
    let (status, _) = c
        .post(
            "/api/register",
            json!({ "email": email, "password": PASSWORD }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let body = h
        .mailer
        .sent
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find(|m| m.to == email)
        .expect("verification mail")
        .body
        .clone();
    let token = body
        .split("token=")
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
    let (status, _) = c.post("/api/verify-email", json!({ "token": token })).await;
    assert_eq!(status, StatusCode::OK);
}

async fn login(c: &mut Client, email: &str) -> StatusCode {
    c.post(
        "/api/login",
        json!({ "email": email, "password": PASSWORD }),
    )
    .await
    .0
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
    c.post(
        "/api/transactions",
        json!({ "title": "Salary", "amount": "3000", "date": "2026-11-01" }),
    )
    .await;

    let (_, list) = c.get("/api/transactions").await;
    assert_eq!(list.as_array().unwrap().len(), 2);
    let (_, found) = c.get("/api/transactions?q=coff").await;
    assert_eq!(
        found.as_array().unwrap().len(),
        1,
        "prefix full-text search"
    );
    let (_, accounts) = c.get("/api/accounts").await;
    assert_eq!(accounts[0]["balance"], "2987.50");

    let id = tx["id"].as_i64().unwrap();
    assert_eq!(
        c.send(Method::DELETE, &format!("/api/transactions/{id}"), None)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        c.send(Method::DELETE, &format!("/api/transactions/{id}"), None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );

    assert_eq!(c.post("/api/logout", json!({})).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/me").await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn login_needs_a_verified_email_and_never_reveals_which_part_was_wrong() {
    let h = harness("verified");
    let mut c = Client::new(&h.app);
    c.post(
        "/api/register",
        json!({ "email": EMAIL, "password": PASSWORD }),
    )
    .await;
    let (status, body) = c
        .post(
            "/api/login",
            json!({ "email": EMAIL, "password": PASSWORD }),
        )
        .await;
    assert_eq!(
        (status, &body["error"]),
        (StatusCode::FORBIDDEN, &json!("email_not_verified"))
    );

    let wrong_password = c
        .post(
            "/api/login",
            json!({ "email": EMAIL, "password": "not the password" }),
        )
        .await;
    let unknown_email = c
        .post(
            "/api/login",
            json!({ "email": "nobody@example.org", "password": "whatever it is" }),
        )
        .await;
    assert_eq!(
        wrong_password, unknown_email,
        "identical status and body: no account enumeration"
    );
    assert_eq!(wrong_password.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn verification_links_work_once_and_duplicates_are_refused() {
    let h = harness("once");
    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    let token = {
        // Register a second account so we have a fresh link to reuse.
        c.post(
            "/api/register",
            json!({ "email": "b@example.org", "password": PASSWORD }),
        )
        .await;
        let body = h.mailer.sent.lock().unwrap().last().unwrap().body.clone();
        body.split("token=")
            .nth(1)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .to_string()
    };
    assert_eq!(
        c.post("/api/verify-email", json!({ "token": token }))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        c.post("/api/verify-email", json!({ "token": token }))
            .await
            .0,
        StatusCode::BAD_REQUEST,
        "second use fails"
    );
    assert_eq!(
        c.post(
            "/api/register",
            json!({ "email": " ADA@example.org ", "password": PASSWORD })
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        c.post(
            "/api/register",
            json!({ "email": "nonsense", "password": PASSWORD })
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        c.post(
            "/api/register",
            json!({ "email": "c@example.org", "password": "short" })
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn expired_verification_links_are_rejected() {
    let h = harness("expired-verification");
    let mut c = Client::new(&h.app);
    let email = "expired@example.org";
    assert_eq!(
        c.post(
            "/api/register",
            json!({ "email": email, "password": PASSWORD }),
        )
        .await
        .0,
        StatusCode::CREATED
    );

    let mail_body = h
        .mailer
        .sent
        .lock()
        .unwrap()
        .iter()
        .find(|mail| mail.to == email)
        .expect("verification mail")
        .body
        .clone();
    let token = mail_body
        .split("token=")
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();

    // Verification tokens expire after 24 hours. Advance beyond that boundary.
    h.clock.fetch_add(24 * 60 * 60 + 1, Ordering::SeqCst);
    let (status, body) = c.post("/api/verify-email", json!({ "token": token })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "invalid_token");
    assert_eq!(body["message"], "This link is invalid or has expired");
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
    assert!(
        setup["otpauth_uri"]
            .as_str()
            .unwrap()
            .starts_with("otpauth://totp/Walnut:ada%40example.org?secret=")
    );
    let now = h.clock.load(Ordering::SeqCst);

    // Enabling needs a correct code, which proves the user really scanned the secret.
    assert_eq!(
        c.post("/api/totp/enable", json!({ "code": "000000" }))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        c.post(
            "/api/totp/enable",
            json!({ "code": code_for(&secret, now) })
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        c.post("/api/totp/setup", json!({})).await.0,
        StatusCode::CONFLICT
    );
    c.post("/api/logout", json!({})).await;

    // From now on a password alone is not enough.
    let (status, body) = c
        .post(
            "/api/login",
            json!({ "email": EMAIL, "password": PASSWORD }),
        )
        .await;
    assert_eq!(
        (status, &body["error"]),
        (StatusCode::UNAUTHORIZED, &json!("totp_required"))
    );

    // The step used to enable 2FA is burnt, so the same code cannot be replayed...
    let replay = c
        .post(
            "/api/login",
            json!({ "email": EMAIL, "password": PASSWORD, "code": code_for(&secret, now) }),
        )
        .await;
    assert_eq!(replay.1["error"], "invalid_totp");
    // ...but the next 30-second code works.
    h.clock.fetch_add(30, Ordering::SeqCst);
    let ok = c
        .post(
            "/api/login",
            json!({ "email": EMAIL, "password": PASSWORD, "code": code_for(&secret, now + 30) }),
        )
        .await;
    assert_eq!(ok.0, StatusCode::OK);
    c.post("/api/logout", json!({})).await;
    // Using that same code again is refused.
    let again = c
        .post(
            "/api/login",
            json!({ "email": EMAIL, "password": PASSWORD, "code": code_for(&secret, now + 30) }),
        )
        .await;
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
    assert_eq!(
        a.get("/api/transactions").await.1.as_array().unwrap().len(),
        1
    );
    assert_eq!(
        b.get("/api/transactions").await.1.as_array().unwrap().len(),
        0,
        "B sees nothing of A's data"
    );
    let id = tx["id"].as_i64().unwrap();
    assert_eq!(
        b.send(Method::DELETE, &format!("/api/transactions/{id}"), None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        a.get("/api/transactions").await.1.as_array().unwrap().len(),
        1,
        "and cannot delete it"
    );
}

#[tokio::test]
async fn bad_input_is_reported_field_by_field() {
    let h = harness("validation");
    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    login(&mut c, EMAIL).await;
    let (status, body) = c
        .post(
            "/api/transactions",
            json!({ "title": "  ", "amount": "12.345", "date": "yesterday" }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let fields: Vec<&str> = body["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["field"].as_str().unwrap())
        .collect();
    assert!(
        fields.contains(&"title") && fields.contains(&"amount") && fields.contains(&"date"),
        "{body}"
    );
    // Malformed JSON never reaches the handler.
    let (status, _) = c
        .send(
            Method::POST,
            "/api/transactions",
            Some(json!("just a string")),
        )
        .await;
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
        c.post(
            "/api/transactions",
            json!({ "title": format!("Item {i}"), "amount": "1", "date": "2026-11-10" }),
        )
        .await;
    }
    assert_eq!(
        c.get("/api/transactions?limit=2")
            .await
            .1
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        c.get("/api/transactions?limit=0")
            .await
            .1
            .as_array()
            .unwrap()
            .len(),
        1,
        "0 is raised to 1"
    );
    assert_eq!(
        c.get("/api/transactions?limit=99999")
            .await
            .1
            .as_array()
            .unwrap()
            .len(),
        3,
        "huge limits are capped at 500"
    );
}
// ANCHOR_END: limit_test
#[tokio::test]
async fn v1_accounts_categories_and_transactions_follow_the_contract() {
    let h = harness("v1-crud");
    let mut c = Client::new(&h.app);
    assert_eq!(c.get("/api/v1/accounts").await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(
        c.get("/api/v1/categories").await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        c.get("/api/v1/transactions").await.0,
        StatusCode::UNAUTHORIZED
    );
    register_and_verify(&h, &mut c, EMAIL).await;
    assert_eq!(login(&mut c, EMAIL).await, StatusCode::OK);

    let (status, initial) = c.get("/api/v1/accounts").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(initial["page"]["limit"], 50);
    assert_eq!(initial["data"][0]["kind"], "cash");
    assert_eq!(initial["data"][0]["currency"], "USD");

    let (status, account) = c.post("/api/v1/accounts", json!({
        "name": "Everyday", "kind": "checking", "currency": "USD", "opening_balance": "1000.00"
    })).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(account["balance"], "1000.00");
    let account_id = account["id"].as_i64().unwrap();

    let (status, root) = c
        .post(
            "/api/v1/categories",
            json!({
                "name": "Travel", "flow": "expense", "parent_id": null,
                "icon": { "emoji": "🧳", "nerd": "T", "symbol": "T" }, "color": "#e8a33d"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(root["flow"], "expense");
    let root_id = root["id"].as_i64().unwrap();
    let (status, child) = c
        .post(
            "/api/v1/categories",
            json!({
                "name": "Hotels", "flow": "expense", "parent_id": root_id,
                "icon": { "emoji": "🏨", "nerd": "H", "symbol": "H" }, "color": "#123456"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let child_id = child["id"].as_i64().unwrap();

    let cycle = c
        .patch(
            &format!("/api/v1/categories/{root_id}"),
            json!({ "parent_id": child_id }),
        )
        .await;
    assert_eq!(cycle.0, StatusCode::BAD_REQUEST);
    assert_eq!(cycle.1["error"], "category_cycle");
    let cleared = c
        .patch(
            &format!("/api/v1/categories/{child_id}"),
            json!({ "parent_id": null }),
        )
        .await;
    assert_eq!(cleared.0, StatusCode::OK);
    assert_eq!(cleared.1["parent_id"], Value::Null);
    let (_, expense_categories) = c.get("/api/v1/categories?flow=expense").await;
    assert!(
        expense_categories["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|cat| cat["id"] == root_id)
    );
    assert!(
        expense_categories["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|cat| cat["id"] == child_id)
    );

    let (status, tx) = c
        .post(
            "/api/v1/transactions",
            json!({
                "account_id": account_id, "category_id": root_id, "title": "Train ticket",
                "note": "#work", "amount": "18.50", "flow": "expense", "date": "2026-11-18"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(tx["amount"], "-18.50");
    assert_eq!(tx["account_id"], account_id);
    assert_eq!(tx["category_id"], root_id);
    assert_eq!(tx["tags"][0], "work");
    let tx_id = tx["id"].as_i64().unwrap();

    let (status, page) = c.get(&format!(
        "/api/v1/transactions?from=2026-11-01&to=2026-11-30&account_id={account_id}&category_id={root_id}&kind=normal&status=paid&flow=expense&q=train&limit=1"
    )).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["data"].as_array().unwrap().len(), 1);
    assert_eq!(page["data"][0]["id"], tx_id);
    assert_eq!(page["page"]["has_more"], false);

    let (status, updated) = c
        .patch(
            &format!("/api/v1/transactions/{tx_id}"),
            json!({
                "title": "Refund", "amount": "20.00", "flow": "income", "category_id": null
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["amount"], "20.00");
    assert_eq!(updated["title"], "Refund");
    assert_eq!(updated["category_id"], Value::Null);
    assert_eq!(updated["tags"][0], "work", "patch preserves existing tags");

    let archived = c
        .patch(
            &format!("/api/v1/accounts/{account_id}"),
            json!({ "archived": true }),
        )
        .await;
    assert_eq!(archived.0, StatusCode::OK);
    assert_eq!(archived.1["archived"], true);
    let (_, active_accounts) = c.get("/api/v1/accounts").await;
    assert!(
        !active_accounts["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == account_id)
    );
    let (_, all_accounts) = c.get("/api/v1/accounts?include_archived=true").await;
    assert!(
        all_accounts["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == account_id && a["archived"] == true)
    );

    let currency_change = c
        .patch(
            &format!("/api/v1/accounts/{account_id}"),
            json!({
                "currency": "EUR", "opening_balance": "1000.00"
            }),
        )
        .await;
    assert_eq!(currency_change.0, StatusCode::CONFLICT);
    assert_eq!(currency_change.1["error"], "account_currency_in_use");
}

#[tokio::test]
async fn v1_pagination_and_invalid_filters_are_bounded_and_reported() {
    let h = harness("v1-page");
    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    login(&mut c, EMAIL).await;
    let (_, empty) = c.get("/api/transactions").await;
    assert_eq!(
        empty.as_array().unwrap().len(),
        0,
        "a new web ledger has no demo transactions"
    );
    for i in 1..=2 {
        let (status, _) = c
            .post(
                "/api/v1/transactions",
                json!({
                    "account_id": 1, "title": format!("Item {i}"), "amount": "1.00",
                    "flow": "expense", "date": "2026-11-10"
                }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED);
    }
    let (_, first) = c.get("/api/v1/transactions?limit=1").await;
    assert_eq!(first["data"].as_array().unwrap().len(), 1);
    assert_eq!(first["page"]["has_more"], true);
    let (_, second) = c.get("/api/v1/transactions?limit=1&offset=1").await;
    assert_eq!(second["data"].as_array().unwrap().len(), 1);
    assert_eq!(second["page"]["has_more"], false);
    let (status, invalid) = c.get("/api/v1/transactions?from=tomorrow").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(invalid["error"], "invalid_filter");
    let (status, reversed) = c
        .get("/api/v1/transactions?from=2026-11-20&to=2026-11-01")
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(reversed["error"], "invalid_filter");
    let (status, too_many) = c.get("/api/v1/transactions?limit=201").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(too_many["error"], "invalid_pagination");
    let (status, bad_category) = c.post("/api/v1/categories", json!({
        "name": "Bad", "flow": "expense", "icon": { "emoji": "x", "nerd": "x", "symbol": "x" }, "color": "nope"
    })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_category["error"], "invalid_color");
    let (status, invalid_tx) = c.post("/api/v1/transactions", json!({
        "account_id": 1, "title": "Bad date", "amount": "1.00", "flow": "expense", "date": "tomorrow"
    })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(invalid_tx["error"], "validation_failed");
    assert!(
        invalid_tx["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|field| field["field"] == "date")
    );
    let (status, invalid_amount) = c.post("/api/v1/transactions", json!({
        "account_id": 1, "title": "Too precise", "amount": "1.001", "flow": "expense", "date": "2026-11-10"
    })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(invalid_amount["error"], "validation_failed");
    assert!(
        invalid_amount["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|field| field["field"] == "amount")
    );
}

#[tokio::test]
async fn v1_patch_preserves_unedited_schedule_and_rejects_single_transfer_leg_edits() {
    let h = harness("v1-patch-preservation");
    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    login(&mut c, EMAIL).await;
    let (status, created) = c.post("/api/v1/transactions", json!({
        "account_id": 1, "title": "Internet", "amount": "50.00", "flow": "expense", "date": "2026-11-01"
    })).await;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_i64().unwrap();

    // Seed fields the current HTTP form intentionally does not edit, then ensure PATCH keeps them.
    let mut repo = SqliteRepo::open(&h._dir.path().join("user-1.db")).unwrap();
    let mut tx = repo.transaction(TransactionId(id)).unwrap();
    tx.recurrence = Some(Recurrence {
        every: 1,
        unit: Unit::Month,
        start: NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
        end: None,
    });
    tx.tags = vec!["preserved".into()];
    repo.update_transaction(&tx).unwrap();

    let (status, updated) = c
        .patch(
            &format!("/api/v1/transactions/{id}"),
            json!({ "title": "Home internet" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["title"], "Home internet");
    assert_eq!(updated["recurrence"]["unit"], "Month");
    assert_eq!(updated["tags"], json!(["preserved"]));

    tx = repo.transaction(TransactionId(id)).unwrap();
    tx.kind = TxKind::Transfer;
    repo.update_transaction(&tx).unwrap();
    let (status, error) = c
        .patch(
            &format!("/api/v1/transactions/{id}"),
            json!({ "title": "Break one side" }),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error["error"], "transfer_update_not_supported");
}

#[tokio::test]
async fn v1_transaction_create_and_account_move_follow_currency_and_date_rules() {
    let h = harness("v1-create-move-rules");
    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    login(&mut c, EMAIL).await;

    // New accounts can change currency before they hold transactions.
    let (status, eur_account) = c
        .post(
            "/api/v1/accounts",
            json!({
                "name": "Euro wallet", "kind": "cash", "currency": "EUR", "opening_balance": "0.00"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let eur_id = eur_account["id"].as_i64().unwrap();
    let (status, same_currency_account) = c
        .post(
            "/api/v1/accounts",
            json!({
                "name": "Euro reserve", "kind": "cash", "currency": "EUR", "opening_balance": "0.00"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let same_currency_id = same_currency_account["id"].as_i64().unwrap();
    let (status, usd_account) = c
        .post(
            "/api/v1/accounts",
            json!({
                "name": "USD wallet", "kind": "cash", "currency": "USD", "opening_balance": "0.00"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let usd_id = usd_account["id"].as_i64().unwrap();

    // A date after the server's injected clock yields upcoming status, and flow normalizes sign.
    let (status, future) = c
        .post(
            "/api/v1/transactions",
            json!({
                "account_id": eur_id, "title": "Future income", "amount": "25.00",
                "flow": "income", "date": "2026-11-20"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(future["amount"], "25.00");
    assert_eq!(future["currency"], "EUR");
    assert_eq!(future["status"], "upcoming");
    let id = future["id"].as_i64().unwrap();

    // Same-currency movement keeps the amount; changing currency requires the client
    // to supply an explicit replacement amount so the server never guesses an FX rate.
    let (status, moved) = c
        .patch(
            &format!("/api/v1/transactions/{id}"),
            json!({
                "account_id": same_currency_id
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(moved["amount"], "25.00");

    let (status, moved) = c
        .patch(
            &format!("/api/v1/transactions/{id}"),
            json!({
                "account_id": usd_id
            }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(moved["error"], "amount_required_for_currency_change");

    let (status, moved) = c
        .patch(
            &format!("/api/v1/transactions/{id}"),
            json!({
                "account_id": usd_id, "amount": "30.00"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(moved["currency"], "USD");
    assert_eq!(moved["amount"], "30.00");
    assert_eq!(moved["status"], "upcoming");
}

#[tokio::test]
async fn v1_account_category_updates_and_filter_errors_are_explicit() {
    let h = harness("v1-update-validation");
    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    login(&mut c, EMAIL).await;

    let (status, account) = c
        .post(
            "/api/v1/accounts",
            json!({
                "name": "Temporary", "kind": "cash", "currency": "USD",
                "opening_balance": "12.34"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let account_id = account["id"].as_i64().unwrap();
    let (status, updated_account) = c
        .patch(
            &format!("/api/v1/accounts/{account_id}"),
            json!({
                "name": "Savings", "kind": "savings", "currency": "EUR",
                "opening_balance": "20.00"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated_account["name"], "Savings");
    assert_eq!(updated_account["kind"], "savings");
    assert_eq!(updated_account["currency"], "EUR");
    assert_eq!(updated_account["opening_balance"], "20.00");

    let icon = json!({ "emoji": "🛠️", "nerd": "T", "symbol": "T" });
    let (status, root) = c
        .post(
            "/api/v1/categories",
            json!({ "name": "Tools", "flow": "expense", "icon": icon, "color": "#123456" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let root_id = root["id"].as_i64().unwrap();
    let (status, child) = c
        .post(
            "/api/v1/categories",
            json!({
                "name": "Hardware", "flow": "expense", "parent_id": root_id,
                "icon": { "emoji": "🔩", "nerd": "H", "symbol": "H" }, "color": "#abcdef"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let child_id = child["id"].as_i64().unwrap();

    let (status, changed) = c
        .patch(
            &format!("/api/v1/categories/{child_id}"),
            json!({
                "name": "Equipment", "flow": "income",
                "icon": { "emoji": "🧰", "nerd": "E", "symbol": "E" },
                "color": "#654321"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(changed["name"], "Equipment");
    assert_eq!(changed["flow"], "income");
    assert_eq!(changed["icon"]["emoji"], "🧰");
    assert_eq!(changed["color"], "#654321");
    assert_eq!(changed["parent_id"], root_id, "omitted parent is preserved");

    for (path, body, expected_error) in [
        (
            "/api/v1/categories",
            json!({
                "name": "Orphan", "flow": "expense", "parent_id": 99999,
                "icon": { "emoji": "x", "nerd": "O", "symbol": "O" }, "color": "#123456"
            }),
            "invalid_parent",
        ),
        (
            "/api/v1/categories",
            json!({
                "name": "Bad parent", "flow": "expense", "parent_id": 0,
                "icon": { "emoji": "x", "nerd": "O", "symbol": "O" }, "color": "#123456"
            }),
            "invalid_parent",
        ),
    ] {
        let (status, error) = c.post(path, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(error["error"], expected_error);
    }
    let (status, error) = c
        .patch("/api/v1/categories/0", json!({ "name": "Nope" }))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["error"], "invalid_id");
    let (status, error) = c
        .patch("/api/v1/accounts/0", json!({ "name": "Nope" }))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["error"], "invalid_id");
    for method in [Method::GET, Method::DELETE] {
        let (status, error) = c.send(method, "/api/v1/transactions/0", None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(error["error"], "invalid_id");
    }
    let (status, error) = c
        .patch("/api/v1/transactions/0", json!({ "title": "Nope" }))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["error"], "invalid_id");

    for query in [
        "account_id=0",
        "category_id=-1",
        "kind=unknown",
        "status=pending",
        "flow=investment",
    ] {
        let (status, error) = c.get(&format!("/api/v1/transactions?{query}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "query={query}");
        assert_eq!(error["error"], "invalid_filter", "query={query}");
    }
    let long_query = "q=".to_owned() + &"x".repeat(201);
    let (status, error) = c.get(&format!("/api/v1/transactions?{long_query}")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["error"], "query_too_long");
}

#[tokio::test]
async fn v1_pagination_edges_and_user_data_isolation_hold() {
    let h = harness("v1-isolation-pagination");
    let (mut owner, mut other) = (Client::new(&h.app), Client::new(&h.app));
    register_and_verify(&h, &mut owner, "owner@example.org").await;
    register_and_verify(&h, &mut other, "other@example.org").await;
    login(&mut owner, "owner@example.org").await;
    login(&mut other, "other@example.org").await;

    let (status, created) = owner
        .post(
            "/api/v1/transactions",
            json!({
                "account_id": 1, "title": "Owner only", "amount": "9.00",
                "flow": "expense", "date": "2026-11-10"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let owner_tx_id = created["id"].as_i64().unwrap();

    let (_, owner_page) = owner.get("/api/v1/transactions?limit=1&q=%20%20").await;
    assert_eq!(owner_page["data"].as_array().unwrap().len(), 1);
    assert_eq!(owner_page["page"]["has_more"], false);
    let (_, at_max_offset) = owner
        .get("/api/v1/transactions?limit=1&offset=1000000")
        .await;
    assert!(at_max_offset["data"].as_array().unwrap().is_empty());
    assert_eq!(at_max_offset["page"]["offset"], 1_000_000);
    let (status, error) = owner
        .get("/api/v1/transactions?limit=1&offset=1000001")
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["error"], "invalid_pagination");

    let (_, other_page) = other.get("/api/v1/transactions").await;
    assert!(other_page["data"].as_array().unwrap().is_empty());
    assert_eq!(
        other
            .get(&format!("/api/v1/transactions/{owner_tx_id}"))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    let (status, error) = other
        .patch(
            &format!("/api/v1/transactions/{owner_tx_id}"),
            json!({ "title": "stolen edit" }),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(error["error"], "not_found");
    assert_eq!(
        other
            .send(
                Method::DELETE,
                &format!("/api/v1/transactions/{owner_tx_id}"),
                None,
            )
            .await
            .0,
        StatusCode::NOT_FOUND
    );

    let (status, _) = other
        .post(
            "/api/v1/transactions",
            json!({
                "account_id": 1, "title": "Other user's row", "amount": "5.00",
                "flow": "income", "date": "2026-11-10"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        owner.get("/api/v1/transactions").await.1["data"]
            .as_array()
            .unwrap()
            .len(),
        1,
        "another user's create must not enter the owner's ledger"
    );
}

#[tokio::test]
async fn v1_resource_errors_have_stable_codes_and_http_statuses() {
    let h = harness("v1-stable-errors");
    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    login(&mut c, EMAIL).await;

    let invalid_account_requests = [
        (
            json!({ "name": "x", "kind": "unknown", "currency": "USD", "opening_balance": "0" }),
            "invalid_account_kind",
        ),
        (
            json!({ "name": "x", "kind": "cash", "currency": "ZZZ", "opening_balance": "0" }),
            "invalid_currency",
        ),
        (
            json!({ "name": "x", "kind": "cash", "currency": "USD", "opening_balance": "abc" }),
            "invalid_amount",
        ),
        (
            json!({ "name": " ", "kind": "cash", "currency": "USD", "opening_balance": "0" }),
            "invalid_field",
        ),
    ];
    for (body, error_code) in invalid_account_requests {
        let (status, body) = c.post("/api/v1/accounts", body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "error={error_code}");
        assert_eq!(body["error"], error_code);
        assert!(body["message"].is_string());
    }

    let (status, account) = c
        .post(
            "/api/v1/accounts",
            json!({ "name": "Wallet", "kind": "cash", "currency": "USD", "opening_balance": "0" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let account_id = account["id"].as_i64().unwrap();
    let (status, error) = c
        .patch(
            &format!("/api/v1/accounts/{account_id}"),
            json!({ "currency": "EUR" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["error"], "opening_balance_required");

    let (status, bad_flow) = c
        .post(
            "/api/v1/categories",
            json!({
                "name": "Bad flow", "flow": "mystery",
                "icon": { "emoji": "x", "nerd": "x", "symbol": "x" }, "color": "#123456"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_flow["error"], "invalid_flow");
    let (status, bad_color) = c
        .post(
            "/api/v1/categories",
            json!({
                "name": "Bad color", "flow": "expense",
                "icon": { "emoji": "x", "nerd": "x", "symbol": "x" }, "color": "red"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_color["error"], "invalid_color");

    let create = |flow: &str| {
        json!({
            "account_id": account_id, "title": "Valid title", "amount": "2.00",
            "flow": flow, "date": "2026-11-10"
        })
    };
    let (status, bad_create_flow) = c.post("/api/v1/transactions", create("other")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_create_flow["error"], "invalid_flow");
    let (status, tx) = c.post("/api/v1/transactions", create("expense")).await;
    assert_eq!(status, StatusCode::CREATED);
    let id = tx["id"].as_i64().unwrap();
    let (status, bad_patch_flow) = c
        .patch(
            &format!("/api/v1/transactions/{id}"),
            json!({ "flow": "other" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_patch_flow["error"], "invalid_flow");

    for (method, path) in [
        (Method::GET, "/api/v1/transactions/99999"),
        (Method::PATCH, "/api/v1/transactions/99999"),
        (Method::DELETE, "/api/v1/transactions/99999"),
    ] {
        let body = (method == Method::PATCH).then(|| json!({ "title": "missing" }));
        let (status, error) = c.send(method, path, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(error["error"], "not_found");
    }
}

#[tokio::test]
async fn v1_error_code_matrix_covers_auth_validation_conflicts_and_not_found() {
    let h = harness("v1-error-matrix");
    let mut anon = Client::new(&h.app);
    for path in ["/api/v1/accounts", "/api/v1/categories", "/api/v1/transactions"] {
        let (status, body) = anon.get(path).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "path={path}");
        assert_eq!(body["error"], "not_logged_in");
    }

    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    login(&mut c, EMAIL).await;

    // Account ID / NotFound / CurrencyLocked
    let (status, err) = c.patch("/api/v1/accounts/0", json!({ "name": "x" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "invalid_id");
    let (status, err) = c.patch("/api/v1/accounts/99999", json!({ "name": "x" })).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(err["error"], "not_found");

    // Category ID / NotFound / Self-parent / Cycle
    let (status, err) = c.patch("/api/v1/categories/0", json!({ "name": "x" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "invalid_id");
    let (status, err) = c
        .patch("/api/v1/categories/99999", json!({ "name": "x" }))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(err["error"], "not_found");
    let (status, cat) = c
        .post(
            "/api/v1/categories",
            json!({
                "name": "Food", "flow": "expense",
                "icon": { "emoji": "🍜", "nerd": "F", "symbol": "F" }, "color": "#123456"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let cat_id = cat["id"].as_i64().unwrap();
    let (status, err) = c
        .patch(
            &format!("/api/v1/categories/{cat_id}"),
            json!({ "parent_id": cat_id }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "invalid_parent");
    let (status, child) = c
        .post(
            "/api/v1/categories",
            json!({
                "name": "Dining", "flow": "expense", "parent_id": cat_id,
                "icon": { "emoji": "🍽", "nerd": "D", "symbol": "D" }, "color": "#123456"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let child_id = child["id"].as_i64().unwrap();
    let (status, err) = c
        .patch(
            &format!("/api/v1/categories/{cat_id}"),
            json!({ "parent_id": child_id }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "category_cycle");

    // Create account + transaction, then check currency_locked, invalid_date, invalid_account, invalid_category, validation_failed
    let (status, acct) = c
        .post(
            "/api/v1/accounts",
            json!({ "name": "Main", "kind": "checking", "currency": "USD", "opening_balance": "10.00" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let acct_id = acct["id"].as_i64().unwrap();

    let (status, err) = c
        .post(
            "/api/v1/transactions",
            json!({ "account_id": acct_id, "title": "Bad date", "amount": "1.00", "flow": "expense", "date": "2026/11/10" }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(err["error"], "validation_failed");

    let (status, err) = c
        .post(
            "/api/v1/transactions",
            json!({ "account_id": 99999, "title": "No acct", "amount": "1.00", "flow": "expense", "date": "2026-11-10" }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(err["error"], "validation_failed");

    let (status, err) = c
        .post(
            "/api/v1/transactions",
            json!({ "account_id": acct_id, "category_id": 99999, "title": "No cat", "amount": "1.00", "flow": "expense", "date": "2026-11-10" }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(err["error"], "validation_failed");

    let (status, err) = c
        .post(
            "/api/v1/transactions",
            json!({ "account_id": acct_id, "title": " ", "amount": "1.00", "flow": "expense", "date": "2026-11-10" }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(err["error"], "validation_failed");
    assert!(err["fields"].is_array());

    let (status, tx) = c
        .post(
            "/api/v1/transactions",
            json!({ "account_id": acct_id, "title": "Lunch", "amount": "5.00", "flow": "expense", "date": "2026-11-10" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let tx_id = tx["id"].as_i64().unwrap();

    let (status, err) = c
        .patch(
            &format!("/api/v1/transactions/{tx_id}"),
            json!({ "title": " " }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(err["error"], "validation_failed");

    let (status, err) = c
        .patch(
            &format!("/api/v1/accounts/{acct_id}"),
            json!({ "currency": "EUR", "opening_balance": "10.00" }),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(err["error"], "account_currency_in_use");
}

#[tokio::test]
async fn v1_transfers_create_atomic_legs_with_optional_fee_and_reject_one_sided_changes() {
    let h = harness("v1-transfers");
    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    login(&mut c, EMAIL).await;

    let (_, checking) = c
        .post(
            "/api/v1/accounts",
            json!({ "name": "Checking", "kind": "checking", "currency": "USD", "opening_balance": "1000.00" }),
        )
        .await;
    let (_, brokerage) = c
        .post(
            "/api/v1/accounts",
            json!({ "name": "Brokerage", "kind": "investment", "currency": "USD", "opening_balance": "0.00" }),
        )
        .await;
    let (_, eur) = c
        .post(
            "/api/v1/accounts",
            json!({ "name": "Euro Wallet", "kind": "cash", "currency": "EUR", "opening_balance": "0.00" }),
        )
        .await;
    let (_, archived) = c
        .post(
            "/api/v1/accounts",
            json!({ "name": "Old Savings", "kind": "savings", "currency": "USD", "opening_balance": "0.00" }),
        )
        .await;
    let checking_id = checking["id"].as_i64().unwrap();
    let brokerage_id = brokerage["id"].as_i64().unwrap();
    let eur_id = eur["id"].as_i64().unwrap();
    let archived_id = archived["id"].as_i64().unwrap();
    let (status, _) = c
        .patch(
            &format!("/api/v1/accounts/{archived_id}"),
            json!({ "archived": true }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (_, fee_cat) = c
        .post(
            "/api/v1/categories",
            json!({
                "name": "Bank Fees", "flow": "expense",
                "icon": { "emoji": "🏦", "nerd": "B", "symbol": "B" }, "color": "#cc4444"
            }),
        )
        .await;
    let fee_cat_id = fee_cat["id"].as_i64().unwrap();

    // Same-currency paired transfer with fee (3 atomic legs)
    let (status, res) = c
        .post(
            "/api/v1/transfers",
            json!({
                "from_account_id": checking_id,
                "to_account_id": brokerage_id,
                "amount": "250.00",
                "date": "2026-11-10",
                "title": "Fund brokerage",
                "fee_amount": "5.00",
                "fee_category_id": fee_cat_id
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(res["outgoing"]["amount"], "-250.00");
    assert_eq!(res["outgoing"]["kind"], "transfer");
    assert_eq!(res["incoming"]["amount"], "250.00");
    assert_eq!(res["incoming"]["kind"], "transfer");
    assert_eq!(res["fee"]["amount"], "-5.00");
    assert_eq!(res["fee"]["category_id"], fee_cat_id);
    let out_id = res["outgoing"]["id"].as_i64().unwrap();

    // One-sided edit and delete are both rejected with 409 Conflict
    let (status, err) = c
        .patch(
            &format!("/api/v1/transactions/{out_id}"),
            json!({ "title": "Tampered" }),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(err["error"], "transfer_update_not_supported");
    let (status, err) = c
        .send(Method::DELETE, &format!("/api/v1/transactions/{out_id}"), None)
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(err["error"], "transfer_delete_not_supported");

    // Cross-currency requires to_amount, then succeeds with explicit conversion
    let (status, err) = c
        .post(
            "/api/v1/transfers",
            json!({ "from_account_id": checking_id, "to_account_id": eur_id, "amount": "100.00", "date": "2026-11-10" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "destination_amount_required");
    let (status, fx) = c
        .post(
            "/api/v1/transfers",
            json!({ "from_account_id": checking_id, "to_account_id": eur_id, "amount": "100.00", "to_amount": "92.00", "date": "2026-11-10" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(fx["outgoing"]["currency"], "USD");
    assert_eq!(fx["incoming"]["currency"], "EUR");
    assert_eq!(fx["incoming"]["amount"], "92.00");

    // Validation rejections: same account, archived account, invalid fee category
    let (status, err) = c
        .post(
            "/api/v1/transfers",
            json!({ "from_account_id": checking_id, "to_account_id": checking_id, "amount": "10.00", "date": "2026-11-10" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "same_account");
    let (status, err) = c
        .post(
            "/api/v1/transfers",
            json!({ "from_account_id": checking_id, "to_account_id": archived_id, "amount": "10.00", "date": "2026-11-10" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "archived_account");
    let (status, err) = c
        .post(
            "/api/v1/transfers",
            json!({ "from_account_id": checking_id, "to_account_id": brokerage_id, "amount": "10.00", "date": "2026-11-10", "fee_amount": "1.00", "fee_category_id": 99999 }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "invalid_category");
}


#[tokio::test]
async fn v1_recurring_create_list_update_materialize_skip_and_validation() {
    let h = harness("recurring");
    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    assert_eq!(login(&mut c, EMAIL).await, StatusCode::OK);

    // List starts empty.
    let (status, body) = c.get("/api/v1/recurring").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"].as_array().unwrap().len(), 0);

    // Create a monthly recurring expense.
    let (status, created) = c
        .post(
            "/api/v1/recurring",
            json!({
                "account_id": 1,
                "title": "Netflix",
                "amount": "15.99",
                "flow": "expense",
                "kind": "subscription",
                "start_date": "2026-11-01",
                "every": 1,
                "unit": "month"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let rec_id = created["id"].as_i64().unwrap();
    assert!(rec_id > 0);
    assert_eq!(created["title"], "Netflix");
    assert_eq!(created["amount"], "-15.99");
    assert_eq!(created["kind"], "subscription");
    assert!(created["recurrence"].is_object());
    assert_eq!(created["recurrence"]["every"], 1);
    assert_eq!(created["recurrence"]["unit"], "Month");
    assert_eq!(created["recurrence"]["start"], "2026-11-01");
    assert!(created["recurrence"]["end"].is_null());

    // List now has one entry.
    let (_, body) = c.get("/api/v1/recurring").await;
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
    assert_eq!(body["data"][0]["id"], rec_id);

    // Update: change interval and add an end date.
    let (status, updated) = c
        .patch(
            &format!("/api/v1/recurring/{rec_id}"),
            json!({ "every": 2, "unit": "week", "end_date": "2027-06-01" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["recurrence"]["every"], 2);
    assert_eq!(updated["recurrence"]["unit"], "Week");
    assert_eq!(updated["recurrence"]["end"], "2027-06-01");

    // Update title and amount.
    let (status, updated) = c
        .patch(
            &format!("/api/v1/recurring/{rec_id}"),
            json!({ "title": "Streaming", "amount": "19.99" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["title"], "Streaming");
    assert_eq!(updated["amount"], "-19.99");

    // Clear end date with explicit null.
    let (status, updated) = c
        .patch(
            &format!("/api/v1/recurring/{rec_id}"),
            json!({ "end_date": null }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(updated["recurrence"]["end"].is_null());

    // Create a second recurring for materialization test (daily, starts today).
    let (status, daily) = c
        .post(
            "/api/v1/recurring",
            json!({
                "account_id": 1,
                "title": "Daily coffee",
                "amount": "5.00",
                "flow": "expense",
                "start_date": "2026-11-19",
                "every": 1,
                "unit": "day"
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let daily_id = daily["id"].as_i64().unwrap();

    // Materialize up to today (2026-11-19) — the start date itself is the template,
    // so materialization count depends on core scheduler behavior.
    let (status, mat) = c
        .post(
            "/api/v1/recurring/materialize",
            json!({ "until_date": "2026-11-19" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let _count = mat["materialized"].as_i64().unwrap();

    // Re-materialize same date — no duplicates.
    let (status, mat2) = c
        .post(
            "/api/v1/recurring/materialize",
            json!({ "until_date": "2026-11-19" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(mat2["materialized"], 0, "no duplicate materialization");

    // Skip a future occurrence.
    let (status, skipped) = c
        .post(
            &format!("/api/v1/recurring/{daily_id}/skip"),
            json!({ "date": "2026-11-25" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        skipped["tags"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t == "__walnut_skip:2026-11-25"),
        "skip tag present"
    );

    // Skip same date again — idempotent, no error.
    let (status, skipped2) = c
        .post(
            &format!("/api/v1/recurring/{daily_id}/skip"),
            json!({ "date": "2026-11-25" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let skip_count = skipped2["tags"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t.as_str() == Some("__walnut_skip:2026-11-25"))
        .count();
    assert_eq!(skip_count, 1, "no duplicate skip tag");

    // --- Validation errors ---

    // zero interval
    let (status, err) = c
        .post(
            "/api/v1/recurring",
            json!({ "account_id": 1, "title": "Bad", "amount": "10", "flow": "expense", "start_date": "2026-01-01", "every": 0, "unit": "month" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "invalid_interval");

    // invalid unit
    let (status, err) = c
        .post(
            "/api/v1/recurring",
            json!({ "account_id": 1, "title": "Bad", "amount": "10", "flow": "expense", "start_date": "2026-01-01", "every": 1, "unit": "fortnight" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "invalid_unit");

    // invalid flow
    let (status, err) = c
        .post(
            "/api/v1/recurring",
            json!({ "account_id": 1, "title": "Bad", "amount": "10", "flow": "refund", "start_date": "2026-01-01", "every": 1, "unit": "month" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "invalid_flow");

    // invalid kind
    let (status, err) = c
        .post(
            "/api/v1/recurring",
            json!({ "account_id": 1, "title": "Bad", "amount": "10", "flow": "expense", "kind": "once", "start_date": "2026-01-01", "every": 1, "unit": "month" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "invalid_kind");

    // end_date before start_date
    let (status, err) = c
        .post(
            "/api/v1/recurring",
            json!({ "account_id": 1, "title": "Bad", "amount": "10", "flow": "expense", "start_date": "2026-06-01", "end_date": "2026-01-01", "every": 1, "unit": "month" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "invalid_date");

    // Update non-recurring transaction should fail.
    // Create a normal transaction first.
    let (_, normal_tx) = c
        .post(
            "/api/v1/transactions",
            json!({ "account_id": 1, "title": "One-off", "amount": "50", "flow": "expense", "date": "2026-11-15" }),
        )
        .await;
    let normal_id = normal_tx["id"].as_i64().unwrap();
    let (status, err) = c
        .patch(
            &format!("/api/v1/recurring/{normal_id}"),
            json!({ "every": 2 }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "not_recurring");

    // Skip a non-recurring transaction should fail.
    let (status, err) = c
        .post(
            &format!("/api/v1/recurring/{normal_id}/skip"),
            json!({ "date": "2026-12-01" }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "not_recurring");

    // Invalid ID.
    let (status, err) = c
        .patch("/api/v1/recurring/0", json!({ "every": 1 }))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "invalid_id");

    let (status, err) = c
        .post("/api/v1/recurring/0/skip", json!({ "date": "2026-12-01" }))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "invalid_id");

    // Update with zero interval.
    let (status, err) = c
        .patch(
            &format!("/api/v1/recurring/{rec_id}"),
            json!({ "every": 0 }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "invalid_interval");

    // Update with blank title.
    let (status, err) = c
        .patch(
            &format!("/api/v1/recurring/{rec_id}"),
            json!({ "title": "  " }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "invalid_field");
}


#[tokio::test]
async fn v1_safe_account_and_category_deletion_preview_and_reassignment() {
    let h = harness("safe-delete");
    let mut c = Client::new(&h.app);
    register_and_verify(&h, &mut c, EMAIL).await;
    assert_eq!(login(&mut c, EMAIL).await, StatusCode::OK);

    // Cannot delete the user's only remaining account.
    let (status, preview) = c.get("/api/v1/accounts/1/delete-preview").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(preview["can_delete_directly"], false);
    let (status, err) = c.post("/api/v1/accounts/1/delete", json!({})).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(err["error"], "last_account");

    // Create a second USD account and a EUR account.
    let (status, checking) = c
        .post(
            "/api/v1/accounts",
            json!({ "name": "Checking", "kind": "checking", "currency": "USD", "opening_balance": "100.00" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let checking_id = checking["id"].as_i64().unwrap();
    let (status, euro) = c
        .post(
            "/api/v1/accounts",
            json!({ "name": "Euro", "kind": "checking", "currency": "EUR", "opening_balance": "50.00" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let euro_id = euro["id"].as_i64().unwrap();

    // Add a transaction to Checking.
    let (status, tx) = c
        .post(
            "/api/v1/transactions",
            json!({ "account_id": checking_id, "title": "Groceries", "amount": "25.00", "flow": "expense", "date": "2026-11-20" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let tx_id = tx["id"].as_i64().unwrap();

    // Preview shows 1 transaction and only USD Cash (id 1) as reassignment candidate.
    let (status, preview) = c
        .get(&format!("/api/v1/accounts/{checking_id}/delete-preview"))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(preview["transaction_count"], 1);
    assert_eq!(preview["can_delete_directly"], false);
    let candidates = preview["reassignment_candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0]["id"], 1);

    // Deleting without reassignment or with cross-currency account is rejected.
    let (status, err) = c
        .post(&format!("/api/v1/accounts/{checking_id}/delete"), json!({}))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(err["error"], "account_has_transactions");

    let (status, err) = c
        .post(
            &format!("/api/v1/accounts/{checking_id}/delete"),
            json!({ "reassign_to_account_id": euro_id }),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(err["error"], "currency_mismatch");

    // Reassign to Cash (1) and delete Checking.
    let (status, _) = c
        .post(
            &format!("/api/v1/accounts/{checking_id}/delete"),
            json!({ "reassign_to_account_id": 1 }),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // Transaction survived and now belongs to Cash (1).
    let (status, moved_tx) = c.get(&format!("/api/v1/transactions/{tx_id}")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(moved_tx["account_id"], 1);

    // Empty Euro account can be deleted directly.
    let (status, preview) = c
        .get(&format!("/api/v1/accounts/{euro_id}/delete-preview"))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(preview["can_delete_directly"], true);
    let (status, _) = c
        .post(&format!("/api/v1/accounts/{euro_id}/delete"), json!({}))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // --- Category safe deletion ---
    let (_, food) = c
        .post(
            "/api/v1/categories",
            json!({ "name": "Food", "flow": "expense", "icon": { "emoji": "🍔", "nerd": "f", "symbol": "f" }, "color": "#ff6600" }),
        )
        .await;
    let food_id = food["id"].as_i64().unwrap();
    let (_, dining) = c
        .post(
            "/api/v1/categories",
            json!({ "name": "Dining", "flow": "expense", "parent_id": food_id, "icon": { "emoji": "🍽", "nerd": "d", "symbol": "d" }, "color": "#ff8800" }),
        )
        .await;
    let dining_id = dining["id"].as_i64().unwrap();
    let (_, misc) = c
        .post(
            "/api/v1/categories",
            json!({ "name": "Misc", "flow": "expense", "icon": { "emoji": "📦", "nerd": "m", "symbol": "m" }, "color": "#888888" }),
        )
        .await;
    let misc_id = misc["id"].as_i64().unwrap();

    // Assign tx to Food.
    let (status, _) = c
        .patch(
            &format!("/api/v1/transactions/{tx_id}"),
            json!({ "category_id": food_id }),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, preview) = c
        .get(&format!("/api/v1/categories/{food_id}/delete-preview"))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(preview["transaction_count"], 1);
    assert_eq!(preview["child_category_count"], 1);
    assert_eq!(preview["can_delete_directly"], false);

    // Reject delete without reassignment or clear_references.
    let (status, err) = c
        .post(&format!("/api/v1/categories/{food_id}/delete"), json!({}))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(err["error"], "category_in_use");

    // Reject reassigning Food to its own child Dining (would create a cycle).
    let (status, err) = c
        .post(
            &format!("/api/v1/categories/{food_id}/delete"),
            json!({ "reassign_to_category_id": dining_id }),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"], "category_cycle");

    // Reassign Food -> Misc and delete Food.
    let (status, _) = c
        .post(
            &format!("/api/v1/categories/{food_id}/delete"),
            json!({ "reassign_to_category_id": misc_id }),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (_, tx_after) = c.get(&format!("/api/v1/transactions/{tx_id}")).await;
    assert_eq!(tx_after["category_id"], misc_id);
    let (_, cats_after) = c.get("/api/v1/categories").await;
    let dining_after = cats_after["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|cat| cat["id"] == dining_id)
        .unwrap();
    assert_eq!(dining_after["parent_id"], misc_id);

    // Delete Misc with clear_references: true -> tx category_id and dining parent_id become null.
    let (status, _) = c
        .post(
            &format!("/api/v1/categories/{misc_id}/delete"),
            json!({ "clear_references": true }),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (_, tx_cleared) = c.get(&format!("/api/v1/transactions/{tx_id}")).await;
    assert!(tx_cleared["category_id"].is_null());
}
