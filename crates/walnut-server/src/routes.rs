//! HTTP routes. Handlers stay thin: parse, call core/store, shape the response.

use std::sync::Arc;

use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::DateTime;
use serde::{Deserialize, Serialize};
use walnut_core::model::TransactionId;
use walnut_core::repo::{Repository, TxFilter};
use walnut_core::report::account_balance;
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
        .route(
            "/api/transactions",
            get(list_transactions).post(add_transaction),
        )
        .route("/api/transactions/{id}", delete(delete_transaction))
        .route("/api/accounts", get(accounts))
        // Versioned routes are the contract for new browser-client work. Legacy routes above
        // remain available while the snapshot client is migrated.
        .route("/api/v1/accounts", get(v1_accounts).post(v1_add_account))
        .route("/api/v1/accounts/{id}", patch(v1_update_account))
        .route(
            "/api/v1/accounts/{id}/delete-preview",
            get(v1_account_delete_preview),
        )
        .route("/api/v1/accounts/{id}/delete", post(v1_delete_account))
        .route(
            "/api/v1/categories",
            get(v1_categories).post(v1_add_category),
        )
        .route("/api/v1/categories/{id}", patch(v1_update_category))
        .route(
            "/api/v1/categories/{id}/delete-preview",
            get(v1_category_delete_preview),
        )
        .route("/api/v1/categories/{id}/delete", post(v1_delete_category))
        .route(
            "/api/v1/transactions",
            get(v1_list_transactions).post(v1_add_transaction),
        )
        .route(
            "/api/v1/transactions/{id}",
            get(v1_get_transaction)
                .patch(v1_update_transaction)
                .delete(v1_delete_transaction),
        )
        .route("/api/v1/transfers", post(v1_create_transfer))
        .route(
            "/api/v1/recurring",
            get(v1_list_recurring).post(v1_create_recurring),
        )
        .route("/api/v1/recurring/{id}", patch(v1_update_recurring))
        .route("/api/v1/recurring/materialize", post(v1_materialize_recurring))
        .route("/api/v1/recurring/{id}/skip", post(v1_skip_recurring))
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
    tokio::task::spawn_blocking(move || f(&state))
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
}

// ANCHOR: extractor
/// An extractor: any handler that lists `CurrentUser` among its arguments is only reached by a
/// logged-in user. Otherwise the request is rejected with 401 before the handler body runs.
pub struct CurrentUser(pub User);

impl FromRequestParts<Shared> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &Shared) -> Result<Self, ApiError> {
        let jar = CookieJar::from_headers(&parts.headers);
        let token = jar
            .get(SESSION_COOKIE)
            .map(|c| c.value().to_owned())
            .ok_or(ApiError::Unauthorized("not_logged_in", "Log in first"))?;
        let st = state.clone();
        let user = tokio::task::spawn_blocking(move || {
            st.store.session_user(&auth::token_hash(&token), st.now())
        })
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))??;
        user.map(CurrentUser).ok_or(ApiError::Unauthorized(
            "not_logged_in",
            "Session expired, log in again",
        ))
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
async fn register(
    State(state): State<Shared>,
    Json(body): Json<Credentials>,
) -> Result<(StatusCode, Json<Message>), ApiError> {
    let email = auth::normalise_email(&body.email).ok_or(ApiError::BadRequest(
        "invalid_email",
        "Enter a valid email address".into(),
    ))?;
    auth::password_acceptable(&body.password)
        .map_err(|m| ApiError::BadRequest("weak_password", m.into()))?;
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
    Ok((
        StatusCode::CREATED,
        Json(Message {
            message: "Check your email to confirm your address",
        }),
    ))
}
// ANCHOR_END: register

#[derive(Deserialize)]
struct TokenBody {
    token: String,
}

async fn verify_email(
    State(state): State<Shared>,
    Json(body): Json<TokenBody>,
) -> Result<Json<Message>, ApiError> {
    let verified = blocking(&state, move |st| {
        let user =
            st.store
                .consume_token(&auth::token_hash(&body.token), PURPOSE_VERIFY, st.now())?;
        let Some(user) = user else {
            return Ok(false);
        };
        st.store.mark_verified(user)?;
        Ok(true)
    })
    .await?;
    if !verified {
        tracing::warn!("email verification rejected: invalid or expired token");
        return Err(ApiError::BadRequest(
            "invalid_token",
            "This link is invalid or has expired".into(),
        ));
    }
    tracing::info!("email verification completed successfully");
    Ok(Json(Message {
        message: "Email confirmed. You can log in now.",
    }))
}

// ANCHOR: login
async fn login(
    State(state): State<Shared>,
    jar: CookieJar,
    Json(body): Json<Credentials>,
) -> Result<(CookieJar, Json<Message>), ApiError> {
    let secure = state.config.secure_cookies;
    let token = blocking(&state, move |st| {
        let email = auth::normalise_email(&body.email).unwrap_or_default();
        let user = st.store.user_by_email(&email)?;
        // Always do one password verification, even for an unknown email, so response time does not reveal who has an account.
        let hash = user
            .as_ref()
            .map_or(st.dummy_hash.as_str(), |u| u.password_hash.as_str());
        let password_ok = auth::verify_password(&body.password, hash, st.config.fast_hashing);
        let user = match user {
            Some(u) if password_ok => u,
            _ => {
                return Err(ApiError::Unauthorized(
                    "invalid_credentials",
                    "Wrong email or password",
                ));
            }
        };
        if !user.email_verified {
            return Err(ApiError::Forbidden(
                "email_not_verified",
                "Confirm your email address first",
            ));
        }
        if user.totp_enabled {
            let code = body.code.as_deref().ok_or(ApiError::Unauthorized(
                "totp_required",
                "Enter the 6-digit code from your authenticator app",
            ))?;
            let secret = user
                .totp_secret
                .as_deref()
                .ok_or_else(|| ApiError::Internal("totp enabled without a secret".into()))?;
            let step = totp::verify(secret, code, st.now() as u64).ok_or(
                ApiError::Unauthorized("invalid_totp", "That code is not valid"),
            )?;
            if !st.store.use_totp_step(user.id, step)? {
                return Err(ApiError::Unauthorized(
                    "invalid_totp",
                    "That code was already used; wait for the next one",
                ));
            }
        }
        let token = auth::new_token();
        st.store.add_token(
            &auth::token_hash(&token),
            user.id,
            PURPOSE_SESSION,
            st.now() + SESSION_SECONDS,
        )?;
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
    Ok((
        jar.add(cookie),
        Json(Message {
            message: "Logged in",
        }),
    ))
}
// ANCHOR_END: login

fn time_duration(seconds: i64) -> time::Duration {
    time::Duration::seconds(seconds)
}

async fn logout(
    State(state): State<Shared>,
    jar: CookieJar,
) -> Result<(CookieJar, Json<Message>), ApiError> {
    if let Some(c) = jar.get(SESSION_COOKIE) {
        let hash = auth::token_hash(c.value());
        blocking(&state, move |st| Ok(st.store.delete_token(&hash)?)).await?;
    }
    Ok((
        jar.remove(Cookie::build(SESSION_COOKIE).path("/").build()),
        Json(Message {
            message: "Logged out",
        }),
    ))
}

#[derive(Serialize)]
struct MeResponse {
    email: String,
    totp_enabled: bool,
}

async fn me(CurrentUser(user): CurrentUser) -> Json<MeResponse> {
    Json(MeResponse {
        email: user.email,
        totp_enabled: user.totp_enabled,
    })
}

#[derive(Serialize)]
struct TotpSetup {
    secret: String,
    otpauth_uri: String,
}

async fn totp_setup(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<TotpSetup>, ApiError> {
    if user.totp_enabled {
        return Err(ApiError::Conflict(
            "totp_already_enabled",
            "Two-factor is already on",
        ));
    }
    let secret = totp::generate_secret();
    let uri = totp::otpauth_uri("Walnut", &user.email, &secret);
    let stored = secret.clone();
    blocking(&state, move |st| {
        Ok(st.store.set_totp_secret(user.id, &stored)?)
    })
    .await?;
    Ok(Json(TotpSetup {
        secret,
        otpauth_uri: uri,
    }))
}

#[derive(Deserialize)]
struct CodeBody {
    code: String,
}

async fn totp_enable(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Json(body): Json<CodeBody>,
) -> Result<Json<Message>, ApiError> {
    blocking(&state, move |st| {
        let secret = user.totp_secret.as_deref().ok_or(ApiError::BadRequest(
            "no_setup",
            "Start two-factor setup first".into(),
        ))?;
        let step = totp::verify(secret, &body.code, st.now() as u64).ok_or(
            ApiError::BadRequest("invalid_totp", "That code is not valid".into()),
        )?;
        st.store.enable_totp(user.id, step)?;
        Ok(())
    })
    .await?;
    Ok(Json(Message {
        message: "Two-factor is on",
    }))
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

async fn list_transactions(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<TxDto>>, ApiError> {
    let limit = query.limit.unwrap_or(50).clamp(1, 500);
    let txs = blocking(&state, move |st| {
        let repo = st.user_repo(user.id)?;
        Ok(
            match query.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
                Some(q) => repo
                    .search(q, limit)?
                    .into_iter()
                    .map(|id| repo.transaction(id))
                    .collect::<Result<Vec<_>, _>>()?,
                None => repo
                    .transactions(&TxFilter::default())?
                    .into_iter()
                    .take(limit)
                    .collect(),
            },
        )
    })
    .await?;
    Ok(Json(txs.iter().map(to_dto).collect()))
}

fn to_dto(t: &walnut_core::model::Transaction) -> TxDto {
    TxDto {
        id: t.id.0,
        date: t.date.to_string(),
        title: t.title.clone(),
        amount: t.amount.to_decimal().to_string(),
        currency: t.amount.currency().to_string(),
        category: t.category.map(|c| c.0),
    }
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
async fn add_transaction(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Json(body): Json<NewTx>,
) -> Result<(StatusCode, Json<TxDto>), ApiError> {
    let created = blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let accounts = repo.accounts()?;
        let categories = repo.categories()?;
        let today = DateTime::from_timestamp(st.now(), 0)
            .map(|d| d.date_naive())
            .unwrap_or_default();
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
        let new = validate_transaction(
            &input,
            &Context {
                today,
                accounts: &accounts,
                categories: &categories,
            },
        )
        .map_err(ApiError::Validation)?;
        Ok(repo.add_transaction(new)?)
    })
    .await?;
    Ok((StatusCode::CREATED, Json(to_dto(&created))))
}
// ANCHOR_END: add

async fn delete_transaction(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if id <= 0 {
        return Err(ApiError::BadRequest(
            "invalid_id",
            "ID must be positive".into(),
        ));
    }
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

async fn accounts(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Vec<AccountDto>>, ApiError> {
    let list = blocking(&state, move |st| {
        let repo = st.user_repo(user.id)?;
        let accounts = repo.accounts()?;
        let txs = repo.transactions(&TxFilter::default())?;
        Ok(accounts
            .iter()
            .map(|a| AccountDto {
                name: a.name.clone(),
                currency: a.currency.to_string(),
                balance: account_balance(a, &txs).to_decimal().to_string(),
            })
            .collect::<Vec<_>>())
    })
    .await?;
    Ok(Json(list))
}

// Version 1 read/write DTOs. These deliberately live in the HTTP layer rather than serializing
// repository structs directly, so the contract can evolve without changing storage formats.
#[derive(Serialize)]
struct Page<T> {
    data: Vec<T>,
    page: PageInfo,
}

#[derive(Serialize)]
struct PageInfo {
    limit: usize,
    offset: usize,
    has_more: bool,
}

fn page<T>(mut data: Vec<T>, limit: usize, offset: usize) -> Page<T> {
    let has_more = data.len() > limit;
    data.truncate(limit);
    Page {
        data,
        page: PageInfo {
            limit,
            offset,
            has_more,
        },
    }
}

#[derive(Serialize)]
struct V1Account {
    id: i64,
    name: String,
    kind: String,
    currency: String,
    opening_balance: String,
    balance: String,
    archived: bool,
}

fn v1_account(a: walnut_core::model::Account, balance: walnut_core::Money) -> V1Account {
    V1Account {
        id: a.id.0,
        name: a.name,
        kind: account_kind_name(a.kind).into(),
        currency: a.currency.to_string(),
        opening_balance: a.opening_balance.to_decimal().to_string(),
        balance: balance.to_decimal().to_string(),
        archived: a.archived,
    }
}

fn account_kind_name(kind: walnut_core::model::AccountKind) -> &'static str {
    use walnut_core::model::AccountKind::*;
    match kind {
        Cash => "cash",
        Checking => "checking",
        Current => "current",
        Salaried => "salaried",
        Expense => "expense",
        Savings => "savings",
        CreditCard => "credit_card",
        Investment => "investment",
        Loan => "loan",
        Mortgage => "mortgage",
        Other => "other",
    }
}

async fn v1_accounts(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Query(query): Query<PageQuery>,
) -> Result<Json<Page<V1Account>>, ApiError> {
    let (limit, offset, include_archived) = query.validate()?;
    let items = blocking(&state, move |st| {
        let repo = st.user_repo(user.id)?;
        let accounts = repo.accounts()?;
        let txs = repo.transactions(&TxFilter::default())?;
        let mut items = accounts
            .into_iter()
            .filter(|a| include_archived || !a.archived)
            .map(|a| {
                let balance = account_balance(&a, &txs);
                v1_account(a, balance)
            })
            .collect::<Vec<_>>();
        items.sort_by_key(|a| a.id);
        Ok(items.into_iter().skip(offset).take(limit + 1).collect())
    })
    .await?;
    Ok(Json(page(items, limit, offset)))
}

fn parse_account_kind(kind: &str) -> Result<walnut_core::model::AccountKind, ApiError> {
    use walnut_core::model::AccountKind::*;
    match kind {
        "cash" => Ok(Cash),
        "checking" => Ok(Checking),
        "current" => Ok(Current),
        "salaried" => Ok(Salaried),
        "expense" => Ok(Expense),
        "savings" => Ok(Savings),
        "credit_card" => Ok(CreditCard),
        "investment" => Ok(Investment),
        "loan" => Ok(Loan),
        "mortgage" => Ok(Mortgage),
        "other" => Ok(Other),
        _ => Err(ApiError::BadRequest(
            "invalid_account_kind",
            "Unknown account kind".into(),
        )),
    }
}

#[derive(Deserialize)]
struct V1NewAccount {
    name: String,
    kind: String,
    currency: String,
    opening_balance: String,
}

fn clean_name(name: &str, field: &'static str) -> Result<String, ApiError> {
    let value = name.trim();
    if value.is_empty() || value.chars().count() > 80 {
        return Err(ApiError::BadRequest(
            "invalid_field",
            format!("{field} must be 1–80 characters"),
        ));
    }
    Ok(value.to_owned())
}

fn parse_currency(code: &str) -> Result<walnut_core::Currency, ApiError> {
    walnut_core::Currency::from_code(code)
        .map_err(|_| ApiError::BadRequest("invalid_currency", "Unknown currency code".into()))
}

async fn v1_add_account(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Json(body): Json<V1NewAccount>,
) -> Result<(StatusCode, Json<V1Account>), ApiError> {
    let name = clean_name(&body.name, "name")?;
    let kind = parse_account_kind(&body.kind)?;
    let currency = parse_currency(&body.currency)?;
    let opening = walnut_core::Money::parse(&body.opening_balance, currency).map_err(|_| {
        ApiError::BadRequest(
            "invalid_amount",
            "Opening balance is invalid for this currency".into(),
        )
    })?;
    let account = blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let account = repo.add_account(walnut_core::model::NewAccount {
            name,
            kind,
            currency,
            opening_balance: opening,
            archived: false,
        })?;
        Ok(v1_account(account.clone(), account_balance(&account, &[])))
    })
    .await?;
    Ok((StatusCode::CREATED, Json(account)))
}

#[derive(Deserialize)]
struct V1PatchAccount {
    name: Option<String>,
    kind: Option<String>,
    currency: Option<String>,
    opening_balance: Option<String>,
    archived: Option<bool>,
}

async fn v1_update_account(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    Json(body): Json<V1PatchAccount>,
) -> Result<Json<V1Account>, ApiError> {
    if id <= 0 {
        return Err(ApiError::BadRequest(
            "invalid_id",
            "ID must be positive".into(),
        ));
    }
    let name = body.name.map(|v| clean_name(&v, "name")).transpose()?;
    let kind = body.kind.as_deref().map(parse_account_kind).transpose()?;
    let currency = body.currency.as_deref().map(parse_currency).transpose()?;
    let result = blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let mut account = repo
            .accounts()?
            .into_iter()
            .find(|a| a.id.0 == id)
            .ok_or(ApiError::NotFound)?;
        if let Some(name) = name {
            account.name = name;
        }
        if let Some(kind) = kind {
            account.kind = kind;
        }
        if let Some(archived) = body.archived {
            account.archived = archived;
        }
        let txs = repo.transactions(&TxFilter::default())?;
        let currency = currency.unwrap_or(account.currency);
        if currency != account.currency && txs.iter().any(|t| t.account == account.id) {
            return Err(ApiError::Conflict(
                "account_currency_in_use",
                "Currency cannot change while the account has transactions",
            ));
        }
        if let Some(opening) = body.opening_balance.as_deref() {
            account.opening_balance =
                walnut_core::Money::parse(opening, currency).map_err(|_| {
                    ApiError::BadRequest(
                        "invalid_amount",
                        "Opening balance is invalid for this currency".into(),
                    )
                })?;
        } else if currency != account.currency {
            return Err(ApiError::BadRequest(
                "opening_balance_required",
                "Provide opening_balance when changing currency".into(),
            ));
        }
        account.currency = currency;
        repo.update_account(&account)?;
        Ok(v1_account(account.clone(), account_balance(&account, &txs)))
    })
    .await?;
    Ok(Json(result))
}

#[derive(Deserialize)]
struct PageQuery {
    limit: Option<usize>,
    offset: Option<usize>,
    include_archived: Option<bool>,
    flow: Option<String>,
}

impl PageQuery {
    fn validate(&self) -> Result<(usize, usize, bool), ApiError> {
        let limit = self.limit.unwrap_or(50);
        let offset = self.offset.unwrap_or(0);
        if !(1..=200).contains(&limit) || offset > 1_000_000 {
            return Err(ApiError::BadRequest(
                "invalid_pagination",
                "Use limit 1–200 and offset 0–1000000".into(),
            ));
        }
        Ok((limit, offset, self.include_archived.unwrap_or(false)))
    }
}

#[derive(Serialize)]
struct V1Icon {
    emoji: String,
    nerd: char,
    symbol: char,
}

#[derive(Deserialize)]
struct V1NewCategory {
    name: String,
    flow: String,
    parent_id: Option<i64>,
    icon: V1Icon,
    color: String,
}

fn deserialize_nullable<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: serde::Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Ok(Some(Option::<T>::deserialize(deserializer)?))
}

impl<'de> Deserialize<'de> for V1Icon {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Input {
            emoji: String,
            nerd: char,
            symbol: char,
        }
        let input = Input::deserialize(deserializer)?;
        Ok(Self {
            emoji: input.emoji,
            nerd: input.nerd,
            symbol: input.symbol,
        })
    }
}

fn parse_flow(flow: &str) -> Result<walnut_core::model::Flow, ApiError> {
    use walnut_core::model::Flow::*;
    match flow {
        "expense" => Ok(Expense),
        "income" => Ok(Income),
        "investment" => Ok(Investment),
        "transfer" => Ok(Transfer),
        _ => Err(ApiError::BadRequest(
            "invalid_flow",
            "Unknown category flow".into(),
        )),
    }
}

fn parse_color(color: &str) -> Result<walnut_core::model::Rgb, ApiError> {
    walnut_core::model::Rgb::from_hex(color).ok_or_else(|| {
        ApiError::BadRequest(
            "invalid_color",
            "Color must be a six-digit hex value".into(),
        )
    })
}

fn validate_parent(
    categories: &[walnut_core::model::Category],
    id: Option<i64>,
    self_id: Option<i64>,
) -> Result<Option<walnut_core::model::CategoryId>, ApiError> {
    let Some(parent_id) = id else {
        return Ok(None);
    };
    if parent_id <= 0 || Some(parent_id) == self_id {
        return Err(ApiError::BadRequest(
            "invalid_parent",
            "Category parent is invalid".into(),
        ));
    }
    let by_id = categories
        .iter()
        .map(|c| (c.id.0, c.parent.map(|p| p.0)))
        .collect::<std::collections::HashMap<_, _>>();
    if !by_id.contains_key(&parent_id) {
        return Err(ApiError::BadRequest(
            "invalid_parent",
            "Parent category does not exist".into(),
        ));
    }
    let mut current = Some(parent_id);
    let mut seen = std::collections::HashSet::new();
    while let Some(next) = current {
        if !seen.insert(next) || Some(next) == self_id {
            return Err(ApiError::BadRequest(
                "category_cycle",
                "Category hierarchy cannot contain a cycle".into(),
            ));
        }
        current = by_id.get(&next).copied().flatten();
    }
    Ok(Some(walnut_core::model::CategoryId(parent_id)))
}

async fn v1_add_category(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Json(body): Json<V1NewCategory>,
) -> Result<(StatusCode, Json<V1Category>), ApiError> {
    let name = clean_name(&body.name, "name")?;
    let flow = parse_flow(&body.flow)?;
    let color = parse_color(&body.color)?;
    let category = blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let categories = repo.categories()?;
        let parent = validate_parent(&categories, body.parent_id, None)?;
        let category = repo.add_category(walnut_core::model::NewCategory {
            name,
            parent,
            flow,
            icon: walnut_core::model::Icon::new(&body.icon.emoji, body.icon.nerd, body.icon.symbol),
            color,
            archived: false,
        })?;
        Ok(V1Category {
            id: category.id.0,
            name: category.name,
            parent_id: category.parent.map(|p| p.0),
            flow: body.flow,
            icon: body.icon,
            color: category.color.to_hex(),
        })
    })
    .await?;
    Ok((StatusCode::CREATED, Json(category)))
}

#[derive(Deserialize)]
struct V1PatchCategory {
    name: Option<String>,
    flow: Option<String>,
    #[serde(default, deserialize_with = "deserialize_nullable")]
    parent_id: Option<Option<i64>>,
    icon: Option<V1Icon>,
    color: Option<String>,
}

async fn v1_update_category(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    Json(body): Json<V1PatchCategory>,
) -> Result<Json<V1Category>, ApiError> {
    if id <= 0 {
        return Err(ApiError::BadRequest(
            "invalid_id",
            "ID must be positive".into(),
        ));
    }
    let name = body
        .name
        .as_deref()
        .map(|v| clean_name(v, "name"))
        .transpose()?;
    let flow = body.flow.as_deref().map(parse_flow).transpose()?;
    let color = body.color.as_deref().map(parse_color).transpose()?;
    let result = blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let categories = repo.categories()?;
        let mut category = categories
            .iter()
            .find(|c| c.id.0 == id)
            .cloned()
            .ok_or(ApiError::NotFound)?;
        if let Some(parent_id) = body.parent_id {
            category.parent = validate_parent(&categories, parent_id, Some(id))?;
        }
        if let Some(name) = name {
            category.name = name;
        }
        if let Some(flow) = flow {
            category.flow = flow;
        }
        if let Some(icon) = body.icon {
            category.icon = walnut_core::model::Icon::new(&icon.emoji, icon.nerd, icon.symbol);
        }
        if let Some(color) = color {
            category.color = color;
        }
        repo.update_category(&category)?;
        Ok(V1Category {
            id: category.id.0,
            name: category.name,
            parent_id: category.parent.map(|p| p.0),
            flow: match category.flow {
                walnut_core::model::Flow::Expense => "expense",
                walnut_core::model::Flow::Income => "income",
                walnut_core::model::Flow::Investment => "investment",
                walnut_core::model::Flow::Transfer => "transfer",
            }
            .into(),
            icon: V1Icon {
                emoji: category.icon.emoji,
                nerd: category.icon.nerd,
                symbol: category.icon.symbol,
            },
            color: category.color.to_hex(),
        })
    })
    .await?;
    Ok(Json(result))
}

#[derive(Serialize)]
struct V1Category {
    id: i64,
    name: String,
    parent_id: Option<i64>,
    flow: String,
    icon: V1Icon,
    color: String,
}

async fn v1_categories(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Query(query): Query<PageQuery>,
) -> Result<Json<Page<V1Category>>, ApiError> {
    let (limit, offset, _) = query.validate()?;
    let flow_filter = query.flow.as_deref().map(parse_flow).transpose()?;
    let items = blocking(&state, move |st| {
        let repo = st.user_repo(user.id)?;
        let mut items = repo
            .categories()?
            .into_iter()
            .filter(|c| flow_filter.is_none_or(|flow| c.flow == flow))
            .map(|c| V1Category {
                id: c.id.0,
                name: c.name,
                parent_id: c.parent.map(|p| p.0),
                flow: match c.flow {
                    walnut_core::model::Flow::Expense => "expense",
                    walnut_core::model::Flow::Income => "income",
                    walnut_core::model::Flow::Investment => "investment",
                    walnut_core::model::Flow::Transfer => "transfer",
                }
                .into(),
                icon: V1Icon {
                    emoji: c.icon.emoji,
                    nerd: c.icon.nerd,
                    symbol: c.icon.symbol,
                },
                color: c.color.to_hex(),
            })
            .collect::<Vec<_>>();
        items.sort_by_key(|c| c.id);
        Ok(items.into_iter().skip(offset).take(limit + 1).collect())
    })
    .await?;
    Ok(Json(page(items, limit, offset)))
}

#[derive(Deserialize)]
struct V1TxQuery {
    limit: Option<usize>,
    offset: Option<usize>,
    q: Option<String>,
    #[serde(rename = "from")]
    from_date: Option<String>,
    #[serde(rename = "to")]
    to_date: Option<String>,
    account_id: Option<i64>,
    category_id: Option<i64>,
    kind: Option<String>,
    status: Option<String>,
    flow: Option<String>,
}

#[derive(Serialize)]
struct V1Transaction {
    id: i64,
    account_id: i64,
    category_id: Option<i64>,
    title: String,
    note: String,
    amount: String,
    currency: String,
    date: String,
    kind: String,
    status: String,
    rate_to_base: Option<String>,
    recurrence: Option<walnut_core::recurrence::Recurrence>,
    tags: Vec<String>,
    goal_id: Option<i64>,
}

fn v1_transaction(t: walnut_core::model::Transaction) -> V1Transaction {
    use walnut_core::model::{TxKind::*, TxStatus::*};
    let kind = match t.kind {
        Normal => "normal",
        Subscription => "subscription",
        Repeating => "repeating",
        Borrowed => "borrowed",
        Lent => "lent",
        Transfer => "transfer",
    };
    let status = match t.status {
        Paid => "paid",
        Upcoming => "upcoming",
    };
    V1Transaction {
        id: t.id.0,
        account_id: t.account.0,
        category_id: t.category.map(|v| v.0),
        title: t.title,
        note: t.note,
        amount: t.amount.to_decimal().to_string(),
        currency: t.amount.currency().to_string(),
        date: t.date.to_string(),
        kind: kind.into(),
        status: status.into(),
        rate_to_base: t.rate_to_base.map(|r| r.to_string()),
        recurrence: t.recurrence,
        tags: t.tags,
        goal_id: t.goal.map(|v| v.0),
    }
}

async fn v1_list_transactions(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Query(query): Query<V1TxQuery>,
) -> Result<Json<Page<V1Transaction>>, ApiError> {
    let limit = query.limit.unwrap_or(50);
    let offset = query.offset.unwrap_or(0);
    if !(1..=200).contains(&limit) || offset > 1_000_000 {
        return Err(ApiError::BadRequest(
            "invalid_pagination",
            "Use limit 1–200 and offset 0–1000000".into(),
        ));
    }
    if query.q.as_ref().is_some_and(|q| q.len() > 200) {
        return Err(ApiError::BadRequest(
            "query_too_long",
            "Search text must be 200 characters or fewer".into(),
        ));
    }
    let parse_date = |field: &'static str,
                      value: &Option<String>|
     -> Result<Option<chrono::NaiveDate>, ApiError> {
        value
            .as_deref()
            .map(|s| {
                chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| {
                    ApiError::BadRequest("invalid_filter", format!("{field} must use YYYY-MM-DD"))
                })
            })
            .transpose()
    };
    let from = parse_date("from", &query.from_date)?;
    let to = parse_date("to", &query.to_date)?;
    if from.zip(to).is_some_and(|(from, to)| from > to) {
        return Err(ApiError::BadRequest(
            "invalid_filter",
            "from must be on or before to".into(),
        ));
    }
    if query.account_id.is_some_and(|id| id <= 0) || query.category_id.is_some_and(|id| id <= 0) {
        return Err(ApiError::BadRequest(
            "invalid_filter",
            "IDs must be positive integers".into(),
        ));
    }
    let kind = query
        .kind
        .as_deref()
        .map(|s| match s {
            "normal" => Ok(walnut_core::model::TxKind::Normal),
            "subscription" => Ok(walnut_core::model::TxKind::Subscription),
            "repeating" => Ok(walnut_core::model::TxKind::Repeating),
            "borrowed" => Ok(walnut_core::model::TxKind::Borrowed),
            "lent" => Ok(walnut_core::model::TxKind::Lent),
            "transfer" => Ok(walnut_core::model::TxKind::Transfer),
            _ => Err(ApiError::BadRequest(
                "invalid_filter",
                "Unknown transaction kind".into(),
            )),
        })
        .transpose()?;
    let status = query
        .status
        .as_deref()
        .map(|s| match s {
            "paid" => Ok(walnut_core::model::TxStatus::Paid),
            "upcoming" => Ok(walnut_core::model::TxStatus::Upcoming),
            _ => Err(ApiError::BadRequest(
                "invalid_filter",
                "Status must be paid or upcoming".into(),
            )),
        })
        .transpose()?;
    let flow = match query.flow.as_deref() {
        None => None,
        Some("expense") => Some(true),
        Some("income") => Some(false),
        Some(_) => {
            return Err(ApiError::BadRequest(
                "invalid_filter",
                "Flow must be expense or income".into(),
            ));
        }
    };
    let account_id = query.account_id.map(walnut_core::model::AccountId);
    let category_id = query.category_id.map(walnut_core::model::CategoryId);
    let txs = blocking(&state, move |st| {
        let repo = st.user_repo(user.id)?;
        let text = query
            .q
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(str::to_owned);
        let mut txs = repo.transactions(&TxFilter {
            from,
            to,
            account: account_id,
            category: category_id,
            kind,
            status,
            text,
        })?;
        if let Some(expense) = flow {
            txs.retain(|tx| tx.amount.is_negative() == expense);
        }
        txs.sort_by(|a, b| b.date.cmp(&a.date).then(b.id.cmp(&a.id)));
        Ok(txs
            .into_iter()
            .skip(offset)
            .take(limit + 1)
            .map(v1_transaction)
            .collect())
    })
    .await?;
    Ok(Json(page(txs, limit, offset)))
}

async fn v1_get_transaction(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<V1Transaction>, ApiError> {
    if id <= 0 {
        return Err(ApiError::BadRequest(
            "invalid_id",
            "ID must be positive".into(),
        ));
    }
    let tx = blocking(&state, move |st| {
        let repo = st.user_repo(user.id)?;
        Ok(v1_transaction(repo.transaction(TransactionId(id))?))
    })
    .await?;
    Ok(Json(tx))
}

#[derive(Deserialize)]
struct V1NewTx {
    account_id: i64,
    category_id: Option<i64>,
    title: String,
    note: Option<String>,
    amount: String,
    flow: String,
    date: String,
}

#[derive(Deserialize)]
struct V1PatchTx {
    account_id: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_nullable")]
    category_id: Option<Option<i64>>,
    title: Option<String>,
    note: Option<String>,
    amount: Option<String>,
    flow: Option<String>,
    date: Option<String>,
}

async fn v1_update_transaction(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    Json(body): Json<V1PatchTx>,
) -> Result<Json<V1Transaction>, ApiError> {
    if id <= 0 {
        return Err(ApiError::BadRequest(
            "invalid_id",
            "ID must be positive".into(),
        ));
    }
    if body
        .flow
        .as_deref()
        .is_some_and(|f| !matches!(f, "expense" | "income"))
    {
        return Err(ApiError::BadRequest(
            "invalid_flow",
            "Flow must be expense or income".into(),
        ));
    }
    let updated = blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let mut tx = repo.transaction(TransactionId(id))?;
        if tx.kind == walnut_core::model::TxKind::Transfer {
            return Err(ApiError::Conflict(
                "transfer_update_not_supported",
                "Transfers must be edited through the paired transfer operation",
            ));
        }
        let accounts = repo.accounts()?;
        let categories = repo.categories()?;
        let account_id = body.account_id.unwrap_or(tx.account.0);
        let category_id = body.category_id.unwrap_or(tx.category.map(|c| c.0));
        let account = accounts
            .iter()
            .find(|a| a.id.0 == account_id)
            .ok_or_else(|| {
                ApiError::Validation(walnut_core::validate::ValidationErrors(vec![
                    walnut_core::validate::FieldError {
                        field: "account",
                        code: walnut_core::validate::Code::UnknownAccount,
                        message: "Choose an account".into(),
                    },
                ]))
            })?;
        let old_currency = accounts
            .iter()
            .find(|a| a.id == tx.account)
            .map(|a| a.currency);
        if old_currency.is_some_and(|c| c != account.currency) && body.amount.is_none() {
            return Err(ApiError::BadRequest(
                "amount_required_for_currency_change",
                "Provide amount when moving a transaction to an account with another currency"
                    .into(),
            ));
        }
        let expense = body
            .flow
            .as_deref()
            .map(|f| f == "expense")
            .unwrap_or_else(|| tx.amount.is_negative());
        let input = TransactionInput {
            account: Some(account.id),
            category: category_id.map(walnut_core::model::CategoryId),
            title: body.title.unwrap_or_else(|| tx.title.clone()),
            amount: body
                .amount
                .unwrap_or_else(|| tx.amount.abs().to_decimal().to_string()),
            date: body.date.unwrap_or_else(|| tx.date.to_string()),
            note: body.note.unwrap_or_else(|| tx.note.clone()),
            expense,
            rate: tx.rate_to_base.map(|r| r.to_string()).unwrap_or_default(),
        };
        let today = DateTime::from_timestamp(st.now(), 0)
            .map(|d| d.date_naive())
            .unwrap_or_default();
        let new = validate_transaction(
            &input,
            &Context {
                today,
                accounts: &accounts,
                categories: &categories,
            },
        )
        .map_err(ApiError::Validation)?;
        tx.account = new.account;
        tx.category = new.category;
        tx.title = new.title;
        tx.note = new.note;
        tx.amount = new.amount;
        tx.date = new.date;
        tx.status = new.status;
        tx.rate_to_base = new.rate_to_base;
        repo.update_transaction(&tx)?;
        Ok(v1_transaction(tx))
    })
    .await?;
    Ok(Json(updated))
}

async fn v1_add_transaction(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Json(body): Json<V1NewTx>,
) -> Result<(StatusCode, Json<V1Transaction>), ApiError> {
    let expense = match body.flow.as_str() {
        "expense" => true,
        "income" => false,
        _ => {
            return Err(ApiError::BadRequest(
                "invalid_flow",
                "Flow must be expense or income".into(),
            ));
        }
    };
    let created = blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let accounts = repo.accounts()?;
        let categories = repo.categories()?;
        let today = DateTime::from_timestamp(st.now(), 0)
            .map(|d| d.date_naive())
            .unwrap_or_default();
        let input = TransactionInput {
            account: Some(walnut_core::model::AccountId(body.account_id)),
            category: body.category_id.map(walnut_core::model::CategoryId),
            title: body.title,
            amount: body.amount,
            date: body.date,
            note: body.note.unwrap_or_default(),
            expense,
            rate: String::new(),
        };
        let new = validate_transaction(
            &input,
            &Context {
                today,
                accounts: &accounts,
                categories: &categories,
            },
        )
        .map_err(ApiError::Validation)?;
        Ok(v1_transaction(repo.add_transaction(new)?))
    })
    .await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn v1_delete_transaction(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if id <= 0 {
        return Err(ApiError::BadRequest(
            "invalid_id",
            "ID must be positive".into(),
        ));
    }
    blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let tx = repo.transaction(TransactionId(id))?;
        if tx.kind == walnut_core::model::TxKind::Transfer {
            return Err(ApiError::Conflict(
                "transfer_delete_not_supported",
                "Transfers must be deleted through the paired transfer operation",
            ));
        }
        Ok(repo.delete_transaction(TransactionId(id))?)
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct V1NewTransfer {
    from_account_id: i64,
    to_account_id: i64,
    amount: String,
    #[serde(default)]
    to_amount: Option<String>,
    date: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    fee_amount: Option<String>,
    #[serde(default)]
    fee_category_id: Option<i64>,
}

#[derive(Serialize)]
struct V1TransferResult {
    outgoing: V1Transaction,
    incoming: V1Transaction,
    #[serde(skip_serializing_if = "Option::is_none")]
    fee: Option<V1Transaction>,
}

fn parse_positive_money(
    raw: &str,
    currency: walnut_core::currency::Currency,
) -> Result<walnut_core::money::Money, ApiError> {
    let parsed = walnut_core::Money::parse(raw, currency).map_err(|_| {
        ApiError::BadRequest("invalid_amount", "Enter a valid positive amount".into())
    })?;
    if parsed.minor() <= 0 {
        return Err(ApiError::BadRequest(
            "invalid_amount",
            "Amount must be greater than zero".into(),
        ));
    }
    Ok(parsed)
}

async fn v1_create_transfer(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Json(body): Json<V1NewTransfer>,
) -> Result<(StatusCode, Json<V1TransferResult>), ApiError> {
    if body.from_account_id <= 0 || body.to_account_id <= 0 {
        return Err(ApiError::BadRequest(
            "invalid_id",
            "Account IDs must be positive integers".into(),
        ));
    }
    if body.from_account_id == body.to_account_id {
        return Err(ApiError::BadRequest(
            "same_account",
            "Source and destination accounts must differ".into(),
        ));
    }
    let date = chrono::NaiveDate::parse_from_str(body.date.trim(), "%Y-%m-%d").map_err(|_| {
        ApiError::BadRequest("invalid_date", "Date must use YYYY-MM-DD".into())
    })?;

    let created = blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let accounts = repo.accounts()?;
        let source = accounts
            .iter()
            .find(|a| a.id.0 == body.from_account_id)
            .ok_or_else(|| {
                ApiError::BadRequest("invalid_account", "Source account not found".into())
            })?;
        let dest = accounts
            .iter()
            .find(|a| a.id.0 == body.to_account_id)
            .ok_or_else(|| {
                ApiError::BadRequest("invalid_account", "Destination account not found".into())
            })?;
        if source.archived || dest.archived {
            return Err(ApiError::BadRequest(
                "archived_account",
                "Cannot transfer to or from an archived account".into(),
            ));
        }

        let amount = parse_positive_money(&body.amount, source.currency)?;
        let dest_amount = match body.to_amount.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => parse_positive_money(raw, dest.currency)?,
            None if source.currency == dest.currency => {
                walnut_core::money::Money::from_minor(amount.minor(), dest.currency)
            }
            None => {
                return Err(ApiError::BadRequest(
                    "destination_amount_required",
                    "Cross-currency transfers require to_amount in the destination currency".into(),
                ));
            }
        };

        let fee_money = body
            .fee_amount
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|raw| parse_positive_money(raw, source.currency))
            .transpose()?;
        let fee_category = match (fee_money, body.fee_category_id) {
            (Some(_), Some(cid)) => {
                if cid <= 0
                    || !repo
                        .categories()?
                        .iter()
                        .any(|c| c.id.0 == cid)
                {
                    return Err(ApiError::BadRequest(
                        "invalid_category",
                        "Fee category does not exist".into(),
                    ));
                }
                Some(walnut_core::model::CategoryId(cid))
            }
            _ => None,
        };

        let today = DateTime::from_timestamp(st.now(), 0)
            .map(|d| d.date_naive())
            .unwrap_or_default();
        let status = if date <= today {
            walnut_core::model::TxStatus::Paid
        } else {
            walnut_core::model::TxStatus::Upcoming
        };
        let note = body.note.unwrap_or_default().trim().to_owned();
        let out_title = body
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Transfer to {}", dest.name));

        let mut batch = vec![
            walnut_core::model::NewTransaction {
                account: source.id,
                category: None,
                title: out_title,
                note: note.clone(),
                amount: amount.neg(),
                date,
                kind: walnut_core::model::TxKind::Transfer,
                status,
                rate_to_base: None,
                recurrence: None,
                tags: vec!["transfer".into()],
                goal: None,
            },
            walnut_core::model::NewTransaction {
                account: dest.id,
                category: None,
                title: format!("Transfer from {}", source.name),
                note,
                amount: dest_amount,
                date,
                kind: walnut_core::model::TxKind::Transfer,
                status,
                rate_to_base: None,
                recurrence: None,
                tags: vec!["transfer".into()],
                goal: None,
            },
        ];
        if let Some(fee) = fee_money {
            batch.push(walnut_core::model::NewTransaction {
                account: source.id,
                category: fee_category,
                title: format!("Transfer fee: {}", dest.name),
                note: format!("Fee for transfer to {}", dest.name),
                amount: fee.neg(),
                date,
                kind: walnut_core::model::TxKind::Normal,
                status,
                rate_to_base: None,
                recurrence: None,
                tags: vec!["transfer-fee".into()],
                goal: None,
            });
        }
        let mut saved = repo.add_transactions_atomic(batch)?;
        let fee = (saved.len() == 3).then(|| v1_transaction(saved.remove(2)));
        let incoming = v1_transaction(saved.remove(1));
        let outgoing = v1_transaction(saved.remove(0));
        Ok(V1TransferResult {
            outgoing,
            incoming,
            fee,
        })
    })
    .await?;
    Ok((StatusCode::CREATED, Json(created)))
}


#[derive(Deserialize)]
struct V1NewRecurring {
    account_id: i64,
    category_id: Option<i64>,
    title: String,
    #[serde(default)]
    note: Option<String>,
    amount: String,
    flow: String,
    #[serde(default)]
    kind: Option<String>,
    start_date: String,
    every: u32,
    unit: String,
    #[serde(default)]
    end_date: Option<String>,
}

#[derive(Deserialize)]
struct V1PatchRecurring {
    title: Option<String>,
    note: Option<String>,
    amount: Option<String>,
    flow: Option<String>,
    #[serde(default, deserialize_with = "deserialize_nullable")]
    category_id: Option<Option<i64>>,
    every: Option<u32>,
    unit: Option<String>,
    #[serde(default, deserialize_with = "deserialize_nullable")]
    end_date: Option<Option<String>>,
}

#[derive(Deserialize)]
struct V1MaterializeReq {
    #[serde(default)]
    until_date: Option<String>,
}

#[derive(Deserialize)]
struct V1SkipReq {
    date: String,
}

fn parse_unit(raw: &str) -> Result<walnut_core::recurrence::Unit, ApiError> {
    use walnut_core::recurrence::Unit;
    match raw.to_ascii_lowercase().as_str() {
        "day" => Ok(Unit::Day),
        "week" => Ok(Unit::Week),
        "month" => Ok(Unit::Month),
        "year" => Ok(Unit::Year),
        _ => Err(ApiError::BadRequest(
            "invalid_unit",
            "Unit must be day, week, month, or year".into(),
        )),
    }
}

async fn v1_list_recurring(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Page<V1Transaction>>, ApiError> {
    let data = blocking(&state, move |st| {
        let repo = st.user_repo(user.id)?;
        let mut items: Vec<V1Transaction> = repo
            .transactions(&walnut_core::repo::TxFilter::default())?
            .into_iter()
            .filter(|t| t.recurrence.is_some())
            .map(v1_transaction)
            .collect();
        items.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.id.cmp(&b.id)));
        Ok(items)
    })
    .await?;
    let limit = data.len().max(1);
    Ok(Json(Page {
        data,
        page: PageInfo {
            limit,
            offset: 0,
            has_more: false,
        },
    }))
}

async fn v1_create_recurring(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Json(body): Json<V1NewRecurring>,
) -> Result<(StatusCode, Json<V1Transaction>), ApiError> {
    if body.every == 0 {
        return Err(ApiError::BadRequest(
            "invalid_interval",
            "Interval must be at least 1".into(),
        ));
    }
    let unit = parse_unit(&body.unit)?;
    let expense = match body.flow.as_str() {
        "expense" => true,
        "income" => false,
        _ => {
            return Err(ApiError::BadRequest(
                "invalid_flow",
                "Flow must be expense or income".into(),
            ));
        }
    };
    let kind = match body.kind.as_deref().unwrap_or("repeating") {
        "repeating" => walnut_core::model::TxKind::Repeating,
        "subscription" => walnut_core::model::TxKind::Subscription,
        _ => {
            return Err(ApiError::BadRequest(
                "invalid_kind",
                "Recurring kind must be repeating or subscription".into(),
            ));
        }
    };
    let start = chrono::NaiveDate::parse_from_str(body.start_date.trim(), "%Y-%m-%d")
        .map_err(|_| ApiError::BadRequest("invalid_date", "start_date must use YYYY-MM-DD".into()))?;
    let end = body
        .end_date
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| {
                ApiError::BadRequest("invalid_date", "end_date must use YYYY-MM-DD".into())
            })
        })
        .transpose()?;
    if end.is_some_and(|e| e < start) {
        return Err(ApiError::BadRequest(
            "invalid_date",
            "end_date must be on or after start_date".into(),
        ));
    }

    let created = blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let accounts = repo.accounts()?;
        let categories = repo.categories()?;
        let today = DateTime::from_timestamp(st.now(), 0)
            .map(|d| d.date_naive())
            .unwrap_or_default();
        let input = TransactionInput {
            account: Some(walnut_core::model::AccountId(body.account_id)),
            category: body.category_id.map(walnut_core::model::CategoryId),
            title: body.title,
            amount: body.amount,
            date: body.start_date,
            note: body.note.unwrap_or_default(),
            expense,
            rate: String::new(),
        };
        let mut new = validate_transaction(
            &input,
            &Context {
                today,
                accounts: &accounts,
                categories: &categories,
            },
        )
        .map_err(ApiError::Validation)?;
        new.kind = kind;
        new.recurrence = Some(walnut_core::recurrence::Recurrence {
            every: body.every,
            unit,
            start,
            end,
        });
        Ok(v1_transaction(repo.add_transaction(new)?))
    })
    .await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn v1_update_recurring(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    Json(body): Json<V1PatchRecurring>,
) -> Result<Json<V1Transaction>, ApiError> {
    if id <= 0 {
        return Err(ApiError::BadRequest(
            "invalid_id",
            "ID must be positive".into(),
        ));
    }
    if body.every.is_some_and(|e| e == 0) {
        return Err(ApiError::BadRequest(
            "invalid_interval",
            "Interval must be at least 1".into(),
        ));
    }
    let unit = body.unit.as_deref().map(parse_unit).transpose()?;
    if body
        .flow
        .as_deref()
        .is_some_and(|f| !matches!(f, "expense" | "income"))
    {
        return Err(ApiError::BadRequest(
            "invalid_flow",
            "Flow must be expense or income".into(),
        ));
    }
    let end_patch = body
        .end_date
        .map(|opt| {
            opt.map(|s| {
                chrono::NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").map_err(|_| {
                    ApiError::BadRequest("invalid_date", "end_date must use YYYY-MM-DD".into())
                })
            })
            .transpose()
        })
        .transpose()?;

    let updated = blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let mut tx = repo.transaction(TransactionId(id))?;
        let Some(mut rec) = tx.recurrence else {
            return Err(ApiError::BadRequest(
                "not_recurring",
                "Transaction does not have a recurrence schedule".into(),
            ));
        };
        if let Some(every) = body.every {
            rec.every = every;
        }
        if let Some(u) = unit {
            rec.unit = u;
        }
        if let Some(end) = end_patch {
            if end.is_some_and(|e| e < rec.start) {
                return Err(ApiError::BadRequest(
                    "invalid_date",
                    "end_date must be on or after start_date".into(),
                ));
            }
            rec.end = end;
        }
        if let Some(title) = body.title {
            let trimmed = title.trim();
            if trimmed.is_empty() {
                return Err(ApiError::BadRequest(
                    "invalid_field",
                    "Title cannot be blank".into(),
                ));
            }
            tx.title = trimmed.to_owned();
        }
        if let Some(note) = body.note {
            tx.note = note.trim().to_owned();
        }
        if let Some(cat_opt) = body.category_id {
            if let Some(cid) = cat_opt
                && (cid <= 0 || !repo.categories()?.iter().any(|c| c.id.0 == cid))
            {
                return Err(ApiError::BadRequest(
                    "invalid_category",
                    "Category does not exist".into(),
                ));
            }
            tx.category = cat_opt.map(walnut_core::model::CategoryId);
        }
        if body.amount.is_some() || body.flow.is_some() {
            let currency = tx.amount.currency();
            let raw_amount = body
                .amount
                .unwrap_or_else(|| tx.amount.abs().to_decimal().to_string());
            let parsed = parse_positive_money(&raw_amount, currency)?;
            let is_expense = body
                .flow
                .as_deref()
                .map(|f| f == "expense")
                .unwrap_or_else(|| tx.amount.minor() < 0);
            tx.amount = if is_expense { parsed.neg() } else { parsed };
        }
        tx.recurrence = Some(rec);
        repo.update_transaction(&tx)?;
        Ok(v1_transaction(tx))
    })
    .await?;
    Ok(Json(updated))
}

async fn v1_materialize_recurring(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Json(body): Json<V1MaterializeReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let custom_until = body
        .until_date
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| {
                ApiError::BadRequest("invalid_date", "until_date must use YYYY-MM-DD".into())
            })
        })
        .transpose()?;

    let count = blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let until = custom_until.unwrap_or_else(|| {
            DateTime::from_timestamp(st.now(), 0)
                .map(|d| d.date_naive())
                .unwrap_or_default()
        });
        Ok(walnut_core::scheduler::materialize_recurring(
            &mut repo,
            until,
        )?)
    })
    .await?;
    Ok(Json(serde_json::json!({ "materialized": count })))
}

async fn v1_skip_recurring(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    Json(body): Json<V1SkipReq>,
) -> Result<Json<V1Transaction>, ApiError> {
    if id <= 0 {
        return Err(ApiError::BadRequest(
            "invalid_id",
            "ID must be positive".into(),
        ));
    }
    let skip_date = chrono::NaiveDate::parse_from_str(body.date.trim(), "%Y-%m-%d")
        .map_err(|_| ApiError::BadRequest("invalid_date", "date must use YYYY-MM-DD".into()))?;
    let updated = blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let mut tx = repo.transaction(TransactionId(id))?;
        if tx.recurrence.is_none() {
            return Err(ApiError::BadRequest(
                "not_recurring",
                "Transaction does not have a recurrence schedule".into(),
            ));
        }
        let tag = format!("__walnut_skip:{skip_date}");
        if !tx.tags.contains(&tag) {
            tx.tags.push(tag);
            repo.update_transaction(&tx)?;
        }
        Ok(v1_transaction(tx))
    })
    .await?;
    Ok(Json(updated))
}


#[derive(Serialize)]
struct V1AccountCandidate {
    id: i64,
    name: String,
    currency: String,
}

#[derive(Serialize)]
struct V1AccountDeletePreview {
    account_id: i64,
    transaction_count: usize,
    can_delete_directly: bool,
    reassignment_candidates: Vec<V1AccountCandidate>,
}

#[derive(Deserialize)]
struct V1DeleteAccountReq {
    #[serde(default)]
    reassign_to_account_id: Option<i64>,
}

#[derive(Serialize)]
struct V1CategoryDeletePreview {
    category_id: i64,
    transaction_count: usize,
    child_category_count: usize,
    can_delete_directly: bool,
}

#[derive(Deserialize)]
struct V1DeleteCategoryReq {
    #[serde(default)]
    reassign_to_category_id: Option<i64>,
    #[serde(default)]
    clear_references: bool,
}

async fn v1_account_delete_preview(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<V1AccountDeletePreview>, ApiError> {
    if id <= 0 {
        return Err(ApiError::BadRequest(
            "invalid_id",
            "ID must be positive".into(),
        ));
    }
    let preview = blocking(&state, move |st| {
        let repo = st.user_repo(user.id)?;
        let accounts = repo.accounts()?;
        let target = accounts
            .iter()
            .find(|a| a.id.0 == id)
            .ok_or(ApiError::NotFound)?;
        let txs = repo.transactions(&TxFilter::default())?;
        let transaction_count = txs.iter().filter(|t| t.account.0 == id).count();
        let reassignment_candidates = accounts
            .iter()
            .filter(|a| a.id.0 != id && !a.archived && a.currency == target.currency)
            .map(|a| V1AccountCandidate {
                id: a.id.0,
                name: a.name.clone(),
                currency: a.currency.to_string(),
            })
            .collect();
        Ok(V1AccountDeletePreview {
            account_id: id,
            transaction_count,
            can_delete_directly: transaction_count == 0 && accounts.len() > 1,
            reassignment_candidates,
        })
    })
    .await?;
    Ok(Json(preview))
}

async fn v1_delete_account(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    Json(body): Json<V1DeleteAccountReq>,
) -> Result<StatusCode, ApiError> {
    if id <= 0 {
        return Err(ApiError::BadRequest(
            "invalid_id",
            "ID must be positive".into(),
        ));
    }
    blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let accounts = repo.accounts()?;
        let source = accounts
            .iter()
            .find(|a| a.id.0 == id)
            .ok_or(ApiError::NotFound)?
            .clone();
        if accounts.len() <= 1 {
            return Err(ApiError::Conflict(
                "last_account",
                "Cannot delete your only remaining account",
            ));
        }
        let txs = repo.transactions(&TxFilter::default())?;
        let matching: Vec<_> = txs.into_iter().filter(|t| t.account.0 == id).collect();
        if !matching.is_empty() {
            let Some(target_id) = body.reassign_to_account_id else {
                return Err(ApiError::Conflict(
                    "account_has_transactions",
                    "Account has transactions; provide reassign_to_account_id before deleting",
                ));
            };
            if target_id <= 0 || target_id == id {
                return Err(ApiError::BadRequest(
                    "invalid_account",
                    "Reassignment account is invalid".into(),
                ));
            }
            let target = accounts
                .iter()
                .find(|a| a.id.0 == target_id)
                .ok_or_else(|| {
                    ApiError::BadRequest("invalid_account", "Reassignment account not found".into())
                })?;
            if target.archived {
                return Err(ApiError::BadRequest(
                    "archived_account",
                    "Cannot reassign transactions to an archived account".into(),
                ));
            }
            if target.currency != source.currency {
                return Err(ApiError::Conflict(
                    "currency_mismatch",
                    "Reassignment account must use the same currency",
                ));
            }
            for mut tx in matching {
                tx.account = target.id;
                repo.update_transaction(&tx)?;
            }
        }
        repo.delete_account(walnut_core::model::AccountId(id))?;
        Ok(())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn v1_category_delete_preview(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<V1CategoryDeletePreview>, ApiError> {
    if id <= 0 {
        return Err(ApiError::BadRequest(
            "invalid_id",
            "ID must be positive".into(),
        ));
    }
    let preview = blocking(&state, move |st| {
        let repo = st.user_repo(user.id)?;
        let categories = repo.categories()?;
        if !categories.iter().any(|c| c.id.0 == id) {
            return Err(ApiError::NotFound);
        }
        let txs = repo.transactions(&TxFilter::default())?;
        let transaction_count = txs
            .iter()
            .filter(|t| t.category.is_some_and(|c| c.0 == id))
            .count();
        let child_category_count = categories
            .iter()
            .filter(|c| c.parent.is_some_and(|p| p.0 == id))
            .count();
        Ok(V1CategoryDeletePreview {
            category_id: id,
            transaction_count,
            child_category_count,
            can_delete_directly: transaction_count == 0 && child_category_count == 0,
        })
    })
    .await?;
    Ok(Json(preview))
}

async fn v1_delete_category(
    State(state): State<Shared>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    Json(body): Json<V1DeleteCategoryReq>,
) -> Result<StatusCode, ApiError> {
    if id <= 0 {
        return Err(ApiError::BadRequest(
            "invalid_id",
            "ID must be positive".into(),
        ));
    }
    blocking(&state, move |st| {
        let mut repo = st.user_repo(user.id)?;
        let categories = repo.categories()?;
        if !categories.iter().any(|c| c.id.0 == id) {
            return Err(ApiError::NotFound);
        }
        let txs = repo.transactions(&TxFilter::default())?;
        let matching_txs: Vec<_> = txs
            .into_iter()
            .filter(|t| t.category.is_some_and(|c| c.0 == id))
            .collect();
        let matching_children: Vec<_> = categories
            .iter()
            .filter(|c| c.parent.is_some_and(|p| p.0 == id))
            .cloned()
            .collect();

        if !matching_txs.is_empty() || !matching_children.is_empty() {
            if let Some(target_id) = body.reassign_to_category_id {
                let target_cat = validate_parent(&categories, Some(target_id), Some(id))?;
                for mut tx in matching_txs {
                    tx.category = target_cat;
                    repo.update_transaction(&tx)?;
                }
                for mut child in matching_children {
                    child.parent = target_cat;
                    repo.update_category(&child)?;
                }
            } else if body.clear_references {
                for mut tx in matching_txs {
                    tx.category = None;
                    repo.update_transaction(&tx)?;
                }
                for mut child in matching_children {
                    child.parent = None;
                    repo.update_category(&child)?;
                }
            } else {
                return Err(ApiError::Conflict(
                    "category_in_use",
                    "Category is in use; provide reassign_to_category_id or clear_references: true",
                ));
            }
        }
        repo.delete_category(walnut_core::model::CategoryId(id))?;
        Ok(())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
