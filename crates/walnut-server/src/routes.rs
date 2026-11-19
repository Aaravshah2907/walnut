//! HTTP routes. Handlers stay thin: parse, call core/store, shape the response.

use std::sync::Arc;

use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::DateTime;
use serde::{Deserialize, Serialize};
use walnut_core::model::TransactionId;
use walnut_core::report::account_balance;
use walnut_core::repo::{Repository, TxFilter};
use walnut_core::validate::{Context, TransactionInput, validate_transaction};

use crate::error::ApiError;
use crate::mailer::Mail;
use crate::store::{PURPOSE_SESSION, PURPOSE_VERIFY, User};
use crate::{AppState, auth, totp};

const SESSION_COOKIE: &str = "walnut_session";
const SESSION_SECONDS: i64 = 7 * 24 * 3600;
const VERIFY_SECONDS: i64 = 24 * 3600;

type Shared = Arc<AppState>;

// ANCHOR: router
pub fn router(state: Shared) -> Router {
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/api/register", post(register))
        .route("/api/verify-email", post(verify_email))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/me", get(me))
        .route("/api/totp/setup", post(totp_setup))
        .route("/api/totp/enable", post(totp_enable))
        .route("/api/transactions", get(list_transactions).post(add_transaction))
        .route("/api/transactions/{id}", delete(delete_transaction))
        .route("/api/accounts", get(accounts))
        .with_state(state)
}
// ANCHOR_END: router

/// Run blocking work (SQLite, password hashing) off the async executor threads.
async fn blocking<T, F>(state: &Shared, f: F) -> Result<T, ApiError>
where
    F: FnOnce(&AppState) -> Result<T, ApiError> + Send + 'static,
    T: Send + 'static,
{
    let state = state.clone();
    tokio::task::spawn_blocking(move || f(&state)).await.map_err(|e| ApiError::Internal(e.to_string()))?
}

// ANCHOR: extractor
/// An extractor: any handler that lists `CurrentUser` among its arguments is only reached by a
/// logged-in user. Otherwise the request is rejected with 401 before the handler body runs.
pub struct CurrentUser(pub User);

impl FromRequestParts<Shared> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &Shared) -> Result<Self, ApiError> {
        let jar = CookieJar::from_headers(&parts.headers);
        let token = jar.get(SESSION_COOKIE).map(|c| c.value().to_owned()).ok_or(ApiError::Unauthorized("not_logged_in", "Log in first"))?;
        let st = state.clone();
        let user = tokio::task::spawn_blocking(move || st.store.session_user(&auth::token_hash(&token), st.now()))
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))??;
        user.map(CurrentUser).ok_or(ApiError::Unauthorized("not_logged_in", "Session expired, log in again"))
    }
}
// ANCHOR_END: extractor

#[derive(Deserialize)]
struct Credentials {
    email: String,
    password: String,
    /// Six-digit two-factor code, when the account has two-factor enabled.
    code: Option<String>,
}

#[derive(Serialize)]
struct Message {
    message: &'static str,
}

// ANCHOR: register
async fn register(State(state): State<Shared>, Json(body): Json<Credentials>) -> Result<(StatusCode, Json<Message>), ApiError> {
    let email = auth::normalise_email(&body.email).ok_or(ApiError::BadRequest("invalid_email", "Enter a valid email address".into()))?;
    auth::password_acceptable(&body.password).map_err(|m| ApiError::BadRequest("weak_password", m.into()))?;
    blocking(&state, move |st| {
        let hash = auth::hash_password(&body.password, st.config.fast_hashing); // deliberately slow
        let now = st.now();
        let user_id = st.store.create_user(&email, &hash, now)?;
        let token = auth::new_token();
        st.store.add_token(&auth::token_hash(&token), user_id, PURPOSE_VERIFY, now + VERIFY_SECONDS)?;
        let link = format!("{}/verify?token={token}", st.config.base_url);
        st.mailer
            .send(Mail { to: email, subject: "Confirm your Walnut account".into(), body: format!("Welcome to Walnut!\n\nConfirm your email address:\n{link}\n\nThe link works once and expires in 24 hours.") })
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        Ok(())
    })
    .await?;
    Ok((StatusCode::CREATED, Json(Message { message: "Check your email to confirm your address" })))
}
// ANCHOR_END: register

#[derive(Deserialize)]
struct TokenBody {
    token: String,
}

async fn verify_email(State(state): State<Shared>, Json(body): Json<TokenBody>) -> Result<Json<Message>, ApiError> {
    blocking(&state, move |st| {
        let user = st.store.consume_token(&auth::token_hash(&body.token), PURPOSE_VERIFY, st.now())?;
        let user = user.ok_or(ApiError::BadRequest("invalid_token", "This link is invalid or has expired".into()))?;
        st.store.mark_verified(user)?;
        Ok(())
    })
    .await?;
    Ok(Json(Message { message: "Email confirmed. You can log in now." }))
}

// ANCHOR: login
async fn login(State(state): State<Shared>, jar: CookieJar, Json(body): Json<Credentials>) -> Result<(CookieJar, Json<Message>), ApiError> {
    let secure = state.config.secure_cookies;
    let token = blocking(&state, move |st| {
        let email = auth::normalise_email(&body.email).unwrap_or_default();
        let user = st.store.user_by_email(&email)?;
        // Always do one password verification, even for an unknown email, so response time does not reveal who has an account.
        let hash = user.as_ref().map_or(st.dummy_hash.as_str(), |u| u.password_hash.as_str());
        let password_ok = auth::verify_password(&body.password, hash, st.config.fast_hashing);
        let user = match user {
            Some(u) if password_ok => u,
            _ => return Err(ApiError::Unauthorized("invalid_credentials", "Wrong email or password")),
        };
        if !user.email_verified {
            return Err(ApiError::Forbidden("email_not_verified", "Confirm your email address first"));
        }
        if user.totp_enabled {
            let code = body.code.as_deref().ok_or(ApiError::Unauthorized("totp_required", "Enter the 6-digit code from your authenticator app"))?;
            let secret = user.totp_secret.as_deref().ok_or_else(|| ApiError::Internal("totp enabled without a secret".into()))?;
            let step = totp::verify(secret, code, st.now() as u64).ok_or(ApiError::Unauthorized("invalid_totp", "That code is not valid"))?;
            if !st.store.use_totp_step(user.id, step)? {
                return Err(ApiError::Unauthorized("invalid_totp", "That code was already used; wait for the next one"));
            }
        }
        let token = auth::new_token();
        st.store.add_token(&auth::token_hash(&token), user.id, PURPOSE_SESSION, st.now() + SESSION_SECONDS)?;
        Ok(token)
    })
    .await?;
    let cookie = Cookie::build((SESSION_COOKIE, token))
        .http_only(true) // invisible to JavaScript, so an XSS bug cannot steal it
        .same_site(SameSite::Strict) // not sent on cross-site requests: the CSRF defence
        .secure(secure)
        .path("/")
        .max_age(time_duration(SESSION_SECONDS))
        .build();
    Ok((jar.add(cookie), Json(Message { message: "Logged in" })))
}
// ANCHOR_END: login

fn time_duration(seconds: i64) -> time::Duration {
    time::Duration::seconds(seconds)
}

async fn logout(State(state): State<Shared>, jar: CookieJar) -> Result<(CookieJar, Json<Message>), ApiError> {
    if let Some(c) = jar.get(SESSION_COOKIE) {
        let hash = auth::token_hash(c.value());
        blocking(&state, move |st| Ok(st.store.delete_token(&hash)?)).await?;
    }
    Ok((jar.remove(Cookie::build(SESSION_COOKIE).path("/").build()), Json(Message { message: "Logged out" })))
}

#[derive(Serialize)]
struct MeResponse {
    email: String,
    totp_enabled: bool,
}

async fn me(CurrentUser(user): CurrentUser) -> Json<MeResponse> {
    Json(MeResponse { email: user.email, totp_enabled: user.totp_enabled })
}

#[derive(Serialize)]
struct TotpSetup {
    secret: String,
    otpauth_uri: String,
}

async fn totp_setup(State(state): State<Shared>, CurrentUser(user): CurrentUser) -> Result<Json<TotpSetup>, ApiError> {
    if user.totp_enabled {
        return Err(ApiError::Conflict("totp_already_enabled", "Two-factor is already on"));
    }
    let secret = totp::generate_secret();
    let uri = totp::otpauth_uri("Walnut", &user.email, &secret);
    let stored = secret.clone();
    blocking(&state, move |st| Ok(st.store.set_totp_secret(user.id, &stored)?)).await?;
    Ok(Json(TotpSetup { secret, otpauth_uri: uri }))
}

#[derive(Deserialize)]
struct CodeBody {
    code: String,
}

async fn totp_enable(State(state): State<Shared>, CurrentUser(user): CurrentUser, Json(body): Json<CodeBody>) -> Result<Json<Message>, ApiError> {
    blocking(&state, move |st| {
        let secret = user.totp_secret.as_deref().ok_or(ApiError::BadRequest("no_setup", "Start two-factor setup first".into()))?;
        let step = totp::verify(secret, &body.code, st.now() as u64).ok_or(ApiError::BadRequest("invalid_totp", "That code is not valid".into()))?;
        st.store.enable_totp(user.id, step)?;
        Ok(())
    })
    .await?;
    Ok(Json(Message { message: "Two-factor is on" }))
}

#[derive(Serialize)]
struct TxDto {
    id: i64,
    date: String,
    title: String,
    amount: String,
    currency: String,
    category: Option<i64>,
}

#[derive(Deserialize)]
struct ListQuery {
    q: Option<String>,
    limit: Option<usize>,
}

async fn list_transactions(State(state): State<Shared>, CurrentUser(user): CurrentUser, Query(query): Query<ListQuery>) -> Result<Json<Vec<TxDto>>, ApiError> {
    let limit = query.limit.unwrap_or(50).clamp(1, 500);
    let txs = blocking(&state, move |st| {
        let repo = st.user_repo(user.id)?;
        Ok(match query.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
            Some(q) => repo.search(q, limit)?.into_iter().map(|id| repo.transaction(id)).collect::<Result<Vec<_>, _>>()?,
            None => repo.transactions(&TxFilter::default())?.into_iter().take(limit).collect(),
        })
    })
    .await?;
    Ok(Json(txs.iter().map(to_dto).collect()))
}

fn to_dto(t: &walnut_core::model::Transaction) -> TxDto {
    TxDto { id: t.id.0, date: t.date.to_string(), title: t.title.clone(), amount: t.amount.to_decimal().to_string(), currency: t.amount.currency().to_string(), category: t.category.map(|c| c.0) }
}

#[derive(Deserialize)]
struct NewTx {
    title: String,
    /// Typed text, such as "12.50". Never trust a number you did not parse yourself.
    amount: String,
    date: String,
    #[serde(default)]
    expense: bool,
    #[serde(default)]
    note: String,
    category: Option<i64>,
}

// ANCHOR: add
async fn add_transaction(State(state): State<Shared>, CurrentUser(user): CurrentUser, Json(body): Json<NewTx>) -> Result<(StatusCode, Json<TxDto>), ApiError> {
    let created = blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let accounts = repo.accounts()?;
        let categories = repo.categories()?;
        let today = DateTime::from_timestamp(st.now(), 0).map(|d| d.date_naive()).unwrap_or_default();
        let input = TransactionInput {
            account: accounts.first().map(|a| a.id),
            category: body.category.map(walnut_core::model::CategoryId),
            title: body.title,
            amount: body.amount,
            date: body.date,
            note: body.note,
            expense: body.expense,
            rate: String::new(),
        };
        // The very same validation the terminal app uses.
        let new = validate_transaction(&input, &Context { today, accounts: &accounts, categories: &categories }).map_err(ApiError::Validation)?;
        Ok(repo.add_transaction(new)?)
    })
    .await?;
    Ok((StatusCode::CREATED, Json(to_dto(&created))))
}
// ANCHOR_END: add

async fn delete_transaction(State(state): State<Shared>, CurrentUser(user): CurrentUser, Path(id): Path<i64>) -> Result<StatusCode, ApiError> {
    blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        Ok(repo.delete_transaction(TransactionId(id))?)
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
struct AccountDto {
    name: String,
    currency: String,
    balance: String,
}

async fn accounts(State(state): State<Shared>, CurrentUser(user): CurrentUser) -> Result<Json<Vec<AccountDto>>, ApiError> {
    let list = blocking(&state, move |st| {
        let repo = st.user_repo(user.id)?;
        let accounts = repo.accounts()?;
        let txs = repo.transactions(&TxFilter::default())?;
        Ok(accounts
            .iter()
            .map(|a| AccountDto { name: a.name.clone(), currency: a.currency.to_string(), balance: account_balance(a, &txs).to_decimal().to_string() })
            .collect::<Vec<_>>())
    })
    .await?;
    Ok(Json(list))
}
