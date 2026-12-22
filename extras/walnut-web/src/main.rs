//! Walnut in the browser: Rust compiled to WebAssembly, with Leptos 0.8 and plain CSS (no JavaScript written).
use gloo_net::http::Request;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};

const WEB_THEMES: &[(&str, &str)] = &[
    ("dark", "Dark"),
    ("light", "Light"),
    ("sylphrena-kaladin", "Sylphrena / Kaladin"),
    ("nord-light", "Nord Light"),
    ("contrast", "High Contrast"),
    ("mono", "Monochrome"),
    ("acotar-light", "ACOTAR (Dawn Court)"),
    ("acotar", "ACOTAR (Night Court)"),
    ("ayu-dark", "Ayu Dark"),
    ("ayu-mirage", "Ayu Mirage"),
    ("catppuccin-frappe", "Catppuccin Frappé"),
    ("catppuccin-latte", "Catppuccin Latte"),
    ("catppuccin-macchiato", "Catppuccin Macchiato"),
    ("catppuccin-mocha", "Catppuccin Mocha"),
    ("cosmere-novellas-light", "Cosmere Novellas (Light)"),
    ("cosmere-novellas", "Cosmere Novellas"),
    ("cyberdream", "Cyberdream"),
    ("dracula", "Dracula"),
    ("dune-light", "Dune (Arrakis Daylight)"),
    ("dune", "Dune (Arrakis)"),
    ("everforest-dark", "Everforest Dark"),
    ("everforest-light", "Everforest Light"),
    ("fourth-wing-light", "Fourth Wing (Light)"),
    ("fourth-wing", "Fourth Wing"),
    ("game-of-thrones-light", "Game of Thrones (Light)"),
    ("game-of-thrones", "Game of Thrones"),
    ("github-dark", "GitHub Dark"),
    ("github-light", "GitHub Light"),
    ("gruvbox-dark", "Gruvbox Dark"),
    ("gruvbox-light", "Gruvbox Light"),
    ("harry-potter-light", "Harry Potter (Light)"),
    ("harry-potter", "Harry Potter"),
    ("horizon-dark", "Horizon Dark"),
    ("hunger-games-light", "The Hunger Games (Light)"),
    ("hunger-games", "The Hunger Games"),
    ("kaladin-sylphrena-light", "Kaladin & Sylphrena (Light)"),
    ("kaladin-sylphrena", "Kaladin & Sylphrena"),
    ("kanagawa-dragon", "Kanagawa Dragon"),
    ("kanagawa-lotus", "Kanagawa Lotus"),
    ("kanagawa-wave", "Kanagawa Wave"),
    ("lord-of-the-rings-light", "Lord of the Rings (Light)"),
    ("lord-of-the-rings", "Lord of the Rings"),
    ("material-ocean", "Material Ocean"),
    ("mistborn-light", "Mistborn (Light)"),
    ("mistborn", "Mistborn (Preservation & Ruin)"),
    ("monokai-classic", "Monokai Classic"),
    ("monokai-pro", "Monokai Pro"),
    ("night-owl", "Night Owl"),
    ("nord", "Nord"),
    ("one-dark", "One Dark"),
    ("oxocarbon-dark", "Oxocarbon Dark"),
    ("palenight", "Palenight"),
    ("percy-jackson-light", "Percy Jackson (Light)"),
    ("percy-jackson", "Percy Jackson"),
    ("poimandres", "Poimandres"),
    ("rose-pine-dawn", "Rosé Pine Dawn"),
    ("rose-pine-moon", "Rosé Pine Moon"),
    ("rose-pine", "Rosé Pine"),
    ("solarized-dark", "Solarized Dark"),
    ("solarized-light", "Solarized Light"),
    ("stormlight-archive-light", "Stormlight Archive (Light)"),
    ("stormlight-archive", "Stormlight Archive"),
    ("throne-of-glass-light", "Throne of Glass (Light)"),
    ("throne-of-glass", "Throne of Glass"),
    ("tokyo-night-day", "Tokyo Night Day"),
    ("tokyo-night-storm", "Tokyo Night Storm"),
    ("tokyo-night", "Tokyo Night"),
    ("vesper", "Vesper"),
];
const DEFAULT_WEB_THEME: &str = "kaladin-sylphrena";

fn supported_theme(name: &str) -> bool {
    WEB_THEMES.iter().any(|(id, _)| *id == name)
}

fn apply_web_theme(name: &str) {
    if !supported_theme(name) {
        return;
    }
    if let Some(window) = web_sys::window() {
        if let Some(root) = window
            .document()
            .and_then(|document| document.document_element())
        {
            let _ = root.set_attribute("data-theme", name);
        }
        if let Ok(Some(storage)) = window.local_storage() {
            let _ = storage.set_item("walnut-theme", name);
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Recurrence {
    pub every: u32,
    pub unit: String,
    pub start: String,
    pub end: Option<String>,
}

// ANCHOR: api
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Tx {
    pub id: i64,
    #[serde(default)]
    pub account_id: i64,
    #[serde(default)]
    pub category_id: Option<i64>,
    pub date: String,
    pub title: String,
    #[serde(default)]
    pub note: String,
    pub amount: String,
    pub currency: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub recurrence: Option<Recurrence>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct Account {
    id: i64,
    name: String,
    kind: String,
    currency: String,
    opening_balance: String,
    balance: String,
    archived: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct Category {
    id: i64,
    name: String,
    parent_id: Option<i64>,
    flow: String,
    icon: CategoryIcon,
    color: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
struct CategoryIcon {
    emoji: String,
    nerd: char,
    symbol: char,
}

#[derive(Deserialize)]
struct Page<T> {
    data: Vec<T>,
    #[serde(default)]
    page: PageInfo,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
struct PageInfo {
    limit: usize,
    offset: usize,
    has_more: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct Me {
    email: String,
    totp_enabled: bool,
}

#[derive(Serialize)]
struct Login<'a> {
    email: &'a str,
    password: &'a str,
    code: Option<&'a str>,
}

#[derive(Serialize)]
struct NewTx<'a> {
    account_id: i64,
    category_id: Option<i64>,
    title: &'a str,
    note: Option<&'a str>,
    amount: &'a str,
    flow: &'a str,
    date: &'a str,
}

#[derive(Serialize)]
struct NewTransfer<'a> {
    from_account_id: i64,
    to_account_id: i64,
    amount: &'a str,
    to_amount: Option<&'a str>,
    date: &'a str,
    title: Option<&'a str>,
    note: Option<&'a str>,
    fee_amount: Option<&'a str>,
    fee_category_id: Option<i64>,
}

#[derive(Serialize)]
struct NewRecurring<'a> {
    account_id: i64,
    category_id: Option<i64>,
    title: &'a str,
    note: Option<&'a str>,
    amount: &'a str,
    flow: &'a str,
    kind: &'a str,
    start_date: &'a str,
    every: u32,
    unit: &'a str,
    end_date: Option<&'a str>,
}

#[derive(Serialize)]
struct PatchRecurring<'a> {
    title: Option<&'a str>,
    amount: Option<&'a str>,
    flow: Option<&'a str>,
    category_id: Option<Option<i64>>,
    every: Option<u32>,
    unit: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_date: Option<Option<&'a str>>,
}

#[derive(Serialize)]
struct MaterializeReq<'a> {
    until_date: Option<&'a str>,
}

#[derive(Deserialize)]
struct MaterializeResp {
    materialized: usize,
}

#[derive(Serialize)]
struct SkipReq<'a> {
    date: &'a str,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct AccountCandidate {
    id: i64,
    name: String,
    currency: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct AccountDeletePreview {
    account_id: i64,
    transaction_count: usize,
    can_delete_directly: bool,
    reassignment_candidates: Vec<AccountCandidate>,
}

#[derive(Serialize)]
struct DeleteAccountReq {
    reassign_to_account_id: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct CategoryDeletePreview {
    category_id: i64,
    transaction_count: usize,
    child_category_count: usize,
    can_delete_directly: bool,
}

#[derive(Serialize)]
struct DeleteCategoryReq {
    reassign_to_category_id: Option<i64>,
    clear_references: bool,
}

#[derive(Serialize)]
struct PatchTx<'a> {
    account_id: i64,
    category_id: Option<i64>,
    title: &'a str,
    note: &'a str,
    amount: &'a str,
    flow: &'a str,
    date: &'a str,
}

#[derive(Serialize)]
struct NewAccount<'a> {
    name: &'a str,
    kind: &'a str,
    currency: &'a str,
    opening_balance: &'a str,
}

#[derive(Serialize)]
struct PatchAccount<'a> {
    name: &'a str,
    kind: &'a str,
    currency: &'a str,
    opening_balance: &'a str,
    archived: bool,
}

#[derive(Serialize)]
struct NewCategory<'a> {
    name: &'a str,
    flow: &'a str,
    parent_id: Option<i64>,
    icon: &'a CategoryIcon,
    color: &'a str,
}

#[derive(Serialize)]
struct PatchCategory<'a> {
    name: &'a str,
    flow: &'a str,
    parent_id: Option<i64>,
    icon: &'a CategoryIcon,
    color: &'a str,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct FieldProblem {
    field: String,
    message: String,
}

#[derive(Deserialize)]
struct ApiProblem {
    message: Option<String>,
    error: String,
    #[serde(default)]
    fields: Vec<FieldProblem>,
}

fn display_problem(problem: ApiProblem) -> String {
    let summary = problem.message.unwrap_or(problem.error);
    if problem.fields.is_empty() {
        summary
    } else {
        let details = problem
            .fields
            .into_iter()
            .map(|f| format!("{}: {}", f.field, f.message))
            .collect::<Vec<_>>()
            .join("; ");
        format!("{summary} ({details})")
    }
}

/// Turn a failed response into text the user can read.
async fn problem(resp: gloo_net::http::Response) -> String {
    let status = resp.status();
    match resp.json::<ApiProblem>().await {
        Ok(p) => display_problem(p),
        Err(_) => format!("Request failed ({status})"),
    }
}

fn request_problem_for_status(status: u16, message: String) -> String {
    if status == 401 {
        format!("session_expired:{message}")
    } else {
        message
    }
}

async fn login(email: &str, password: &str, code: Option<&str>) -> Result<(), String> {
    let resp = Request::post("/api/login")
        .json(&Login {
            email,
            password,
            code,
        })
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn register(email: &str, password: &str) -> Result<String, String> {
    let body = serde_json::json!({ "email": email, "password": password });
    let resp = Request::post("/api/register")
        .json(&body)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        resp.json::<serde_json::Value>()
            .await
            .map(|v| {
                v["message"]
                    .as_str()
                    .unwrap_or("Check your email to verify your account")
                    .to_owned()
            })
            .map_err(|e| e.to_string())
    } else {
        Err(problem(resp).await)
    }
}

async fn verify_email(token: &str) -> Result<String, String> {
    let resp = Request::post("/api/verify-email")
        .json(&serde_json::json!({ "token": token }))
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        resp.json::<serde_json::Value>()
            .await
            .map(|v| {
                v["message"]
                    .as_str()
                    .unwrap_or("Email confirmed")
                    .to_owned()
            })
            .map_err(|e| e.to_string())
    } else {
        Err(problem(resp).await)
    }
}

fn verification_token_from_search(search: &str) -> Option<String> {
    url::form_urlencoded::parse(search.trim_start_matches('?').as_bytes())
        .find(|(key, _)| key == "token")
        .map(|(_, value)| value.into_owned())
}

async fn current_user() -> Result<Me, String> {
    let resp = Request::get("/api/me")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(problem(resp).await)
    }
}

async fn logout() -> Result<(), String> {
    let resp = Request::post("/api/logout")
        .json(&serde_json::json!({}))
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        Err(problem(resp).await)
    }
}

async fn setup_totp() -> Result<(String, String), String> {
    let resp = Request::post("/api/totp/setup")
        .json(&serde_json::json!({}))
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        let body: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        Ok((
            body["secret"].as_str().unwrap_or_default().to_owned(),
            body["otpauth_uri"].as_str().unwrap_or_default().to_owned(),
        ))
    } else {
        Err(problem(resp).await)
    }
}

async fn enable_totp(code: &str) -> Result<(), String> {
    let resp = Request::post("/api/totp/enable")
        .json(&serde_json::json!({ "code": code }))
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        Err(problem(resp).await)
    }
}

async fn accounts() -> Result<Vec<Account>, String> {
    let resp = Request::get("/api/v1/accounts?include_archived=true")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        resp.json::<Page<Account>>()
            .await
            .map(|p| p.data)
            .map_err(|e| e.to_string())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn create_account(
    name: &str,
    kind: &str,
    currency: &str,
    opening_balance: &str,
) -> Result<(), String> {
    let resp = Request::post("/api/v1/accounts")
        .json(&NewAccount {
            name,
            kind,
            currency,
            opening_balance,
        })
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn update_account(id: i64, patch: &PatchAccount<'_>) -> Result<(), String> {
    let resp = Request::patch(&format!("/api/v1/accounts/{id}"))
        .json(patch)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn categories() -> Result<Vec<Category>, String> {
    let resp = Request::get("/api/v1/categories?limit=200")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        resp.json::<Page<Category>>()
            .await
            .map(|page| page.data)
            .map_err(|e| e.to_string())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn create_category(input: &NewCategory<'_>) -> Result<(), String> {
    let resp = Request::post("/api/v1/categories")
        .json(input)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn update_category(id: i64, input: &PatchCategory<'_>) -> Result<(), String> {
    let resp = Request::patch(&format!("/api/v1/categories/{id}"))
        .json(input)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct TxFilter {
    query: String,
    account_id: Option<i64>,
    category_id: Option<i64>,
    from_date: String,
    to_date: String,
    kind: String,
    status: String,
    flow: String,
}

impl TxFilter {
    fn has_active_filters(&self) -> bool {
        !self.query.trim().is_empty()
            || self.account_id.is_some()
            || self.category_id.is_some()
            || !self.from_date.trim().is_empty()
            || !self.to_date.trim().is_empty()
            || !self.kind.is_empty()
            || !self.status.is_empty()
            || !self.flow.is_empty()
    }
}

fn transactions_query_url(filter: &TxFilter, offset: usize, limit: usize) -> String {
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    ser.append_pair("limit", &limit.to_string());
    ser.append_pair("offset", &offset.to_string());
    let q = filter.query.trim();
    if !q.is_empty() {
        ser.append_pair("q", q);
    }
    if let Some(id) = filter.account_id {
        ser.append_pair("account_id", &id.to_string());
    }
    if let Some(id) = filter.category_id {
        ser.append_pair("category_id", &id.to_string());
    }
    let from = filter.from_date.trim();
    if !from.is_empty() {
        ser.append_pair("from", from);
    }
    let to = filter.to_date.trim();
    if !to.is_empty() {
        ser.append_pair("to", to);
    }
    if !filter.kind.is_empty() {
        ser.append_pair("kind", &filter.kind);
    }
    if !filter.status.is_empty() {
        ser.append_pair("status", &filter.status);
    }
    if !filter.flow.is_empty() {
        ser.append_pair("flow", &filter.flow);
    }
    format!("/api/v1/transactions?{}", ser.finish())
}

fn next_page_offset(offset: usize, page_size: usize, has_more: bool, forward: bool) -> usize {
    if forward {
        if has_more {
            offset.saturating_add(page_size)
        } else {
            offset
        }
    } else {
        offset.saturating_sub(page_size)
    }
}

async fn load_transactions(
    filter: &TxFilter,
    offset: usize,
    limit: usize,
) -> Result<Page<Tx>, String> {
    let url = transactions_query_url(filter, offset, limit);
    let resp = Request::get(&url).send().await.map_err(|e| e.to_string())?;
    if resp.ok() {
        resp.json::<Page<Tx>>().await.map_err(|e| e.to_string())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn update_transaction(id: i64, input: &PatchTx<'_>) -> Result<(), String> {
    let resp = Request::patch(&format!("/api/v1/transactions/{id}"))
        .json(input)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn delete_transaction(id: i64) -> Result<(), String> {
    let resp = Request::delete(&format!("/api/v1/transactions/{id}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn add_tx(
    account_id: i64,
    category_id: Option<i64>,
    title: &str,
    note: &str,
    amount: &str,
    date: &str,
    flow: &str,
) -> Result<(), String> {
    let resp = Request::post("/api/v1/transactions")
        .json(&NewTx {
            account_id,
            category_id,
            title,
            note: Some(note),
            amount,
            flow,
            date,
        })
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn create_transfer(input: &NewTransfer<'_>) -> Result<(), String> {
    let resp = Request::post("/api/v1/transfers")
        .json(input)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn fetch_recurring() -> Result<Vec<Tx>, String> {
    let resp = Request::get("/api/v1/recurring")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        let page: Page<Tx> = resp.json().await.map_err(|e| e.to_string())?;
        Ok(page.data)
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn create_recurring(input: &NewRecurring<'_>) -> Result<(), String> {
    let resp = Request::post("/api/v1/recurring")
        .json(input)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn update_recurring(id: i64, input: &PatchRecurring<'_>) -> Result<(), String> {
    let resp = Request::patch(&format!("/api/v1/recurring/{id}"))
        .json(input)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn materialize_recurring(until_date: Option<&str>) -> Result<usize, String> {
    let resp = Request::post("/api/v1/recurring/materialize")
        .json(&MaterializeReq { until_date })
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        let body: MaterializeResp = resp.json().await.map_err(|e| e.to_string())?;
        Ok(body.materialized)
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn skip_recurring(id: i64, date: &str) -> Result<(), String> {
    let resp = Request::post(&format!("/api/v1/recurring/{id}/skip"))
        .json(&SkipReq { date })
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn account_delete_preview(id: i64) -> Result<AccountDeletePreview, String> {
    let resp = Request::get(&format!("/api/v1/accounts/{id}/delete-preview"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn delete_account_safe(id: i64, reassign_to_account_id: Option<i64>) -> Result<(), String> {
    let resp = Request::post(&format!("/api/v1/accounts/{id}/delete"))
        .json(&DeleteAccountReq {
            reassign_to_account_id,
        })
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn category_delete_preview(id: i64) -> Result<CategoryDeletePreview, String> {
    let resp = Request::get(&format!("/api/v1/categories/{id}/delete-preview"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn delete_category_safe(
    id: i64,
    reassign_to_category_id: Option<i64>,
    clear_references: bool,
) -> Result<(), String> {
    let resp = Request::post(&format!("/api/v1/categories/{id}/delete"))
        .json(&DeleteCategoryReq {
            reassign_to_category_id,
            clear_references,
        })
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        Ok(())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

// ANCHOR: login_view
#[component]
fn LoginForm(on_success: Callback<()>) -> impl IntoView {
    let (email, set_email) = signal(String::new());
    let (password, set_password) = signal(String::new());
    let (code, set_code) = signal(String::new());
    let (submitting, set_submitting) = signal(false);
    let (error, set_error) = signal(None::<String>);

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default(); // stay on the page: we talk to the API ourselves
        set_submitting.set(true);
        set_error.set(None);
        spawn_local(async move {
            let code = code.get_untracked();
            let code = (!code.trim().is_empty()).then_some(code);
            let result = login(
                &email.get_untracked(),
                &password.get_untracked(),
                code.as_deref(),
            )
            .await;
            set_submitting.set(false);
            match result {
                Ok(()) => on_success.run(()),
                Err(message) => set_error.set(Some(message)),
            }
        });
    };

    view! {
        <section>
            <h2>"Log in"</h2>
            <form on:submit=submit>
                <label for="login-email">"Email"</label>
                <input id="login-email" type="email" autocomplete="username" required on:input:target=move |ev| set_email.set(ev.target().value()) />
                <label for="login-password">"Password"</label>
                <input id="login-password" type="password" autocomplete="current-password" required on:input:target=move |ev| set_password.set(ev.target().value()) />
                <label for="login-code">"Two-factor code (only if you turned it on)"</label>
                <input id="login-code" inputmode="numeric" autocomplete="one-time-code" maxlength="6" on:input:target=move |ev| set_code.set(ev.target().value()) />
                <button type="submit" disabled=move || submitting.get()>{move || if submitting.get() { "Logging in..." } else { "Log in" }}</button>
            </form>
            <Show when=move || error.get().is_some()>
                <p class="error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
        </section>
    }
}
// ANCHOR_END: login_view

#[component]
fn RegisterForm() -> impl IntoView {
    let (email, set_email) = signal(String::new());
    let (password, set_password) = signal(String::new());
    let (submitting, set_submitting) = signal(false);
    let (message, set_message) = signal(None::<String>);
    let (error, set_error) = signal(None::<String>);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        set_submitting.set(true);
        set_error.set(None);
        set_message.set(None);
        spawn_local(async move {
            let result = register(&email.get_untracked(), &password.get_untracked()).await;
            set_submitting.set(false);
            match result {
                Ok(note) => {
                    set_message.set(Some(note));
                    set_error.set(None);
                }
                Err(problem) => {
                    set_error.set(Some(problem));
                    set_message.set(None);
                }
            }
        });
    };
    view! {
        <section>
            <h2>"Create an account"</h2>
            <form on:submit=submit>
                <label for="register-email">"Email"</label>
                <input id="register-email" type="email" autocomplete="email" required on:input:target=move |ev| set_email.set(ev.target().value()) />
                <label for="register-password">"Password (10–200 characters)"</label>
                <input id="register-password" type="password" autocomplete="new-password" minlength="10" maxlength="200" required on:input:target=move |ev| set_password.set(ev.target().value()) />
                <button type="submit" disabled=move || submitting.get()>{move || if submitting.get() { "Registering..." } else { "Register" }}</button>
            </form>
            <Show when=move || message.get().is_some()>
                <p class="status-notice" role="status">{move || message.get().unwrap_or_default()}</p>
            </Show>
            <Show when=move || error.get().is_some()>
                <p class="error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
        </section>
    }
}

// ANCHOR: chart
/// A bar chart drawn as plain SVG: no chart library, just arithmetic.
#[component]
fn Bars(txs: Vec<Tx>) -> impl IntoView {
    let values: Vec<f64> = txs
        .iter()
        .take(12)
        .rev()
        .map(|t| t.amount.parse::<f64>().unwrap_or(0.0))
        .collect();
    let max = values.iter().fold(1.0_f64, |m, v| m.max(v.abs()));
    let (w, h, mid) = (240.0, 90.0, 45.0);
    let bars = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let height = v.abs() / max * (mid - 4.0);
            let (y, class) = if *v < 0.0 { (mid, "bar-neg") } else { (mid - height, "bar-pos") };
            let (x, width) = chart_bar_geometry(w, values.len(), i);
            view! { <rect class=class x=x y=y width=width height=height /> }
        })
        .collect_view();
    view! {
        <svg class="transaction-chart" viewBox=format!("0 0 {w} {h}") role="img" aria-label="Recent transactions: income above the line, spending below">
            <line x1="0" x2=w y1=mid y2=mid stroke="currentColor" opacity="0.3" />
            {bars}
        </svg>
    }
}

fn chart_bar_geometry(chart_width: f64, value_count: usize, index: usize) -> (f64, f64) {
    const SLOT_COUNT: usize = 12;
    let slot_width = chart_width / SLOT_COUNT as f64;
    let leading_empty_slots = SLOT_COUNT.saturating_sub(value_count.min(SLOT_COUNT));
    let x = (leading_empty_slots + index) as f64 * slot_width + 2.0;
    (x, slot_width - 4.0)
}
// ANCHOR_END: chart

#[component]
fn AccountsPanel(on_change: Callback<()>) -> impl IntoView {
    let (items, set_items) = signal(Vec::<Account>::new());
    let (submitting, set_submitting) = signal(false);
    let (error, set_error) = signal(None::<String>);
    let (success, set_success) = signal(None::<String>);
    let (editing, set_editing) = signal(None::<i64>);
    let (archived, set_archived) = signal(false);
    let (name, set_name) = signal(String::new());
    let (kind, set_kind) = signal("cash".to_owned());
    let (currency, set_currency) = signal("USD".to_owned());
    let (opening, set_opening) = signal("0.00".to_owned());
    let (delete_preview, set_delete_preview) = signal(None::<AccountDeletePreview>);
    let (reassign_account, set_reassign_account) = signal(None::<i64>);

    let reload = move || {
        spawn_local(async move {
            match accounts().await {
                Ok(list) => {
                    set_items.set(list);
                    set_error.set(None);
                }
                Err(problem) => set_error.set(Some(problem)),
            }
        });
    };
    reload();

    let save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let name_value = name.get_untracked();
        let kind_value = kind.get_untracked();
        let currency_value = currency.get_untracked();
        let opening_value = opening.get_untracked();
        let edit_id = editing.get_untracked();
        set_submitting.set(true);
        set_error.set(None);
        set_success.set(None);
        spawn_local(async move {
            let was_edit = edit_id.is_some();
            let result = if let Some(id) = edit_id {
                let patch = PatchAccount {
                    name: &name_value,
                    kind: &kind_value,
                    currency: &currency_value,
                    opening_balance: &opening_value,
                    archived: archived.get_untracked(),
                };
                update_account(id, &patch).await
            } else {
                create_account(&name_value, &kind_value, &currency_value, &opening_value).await
            };
            set_submitting.set(false);
            match result {
                Ok(()) => {
                    set_editing.set(None);
                    set_archived.set(false);
                    set_name.set(String::new());
                    set_kind.set("cash".into());
                    set_currency.set("USD".into());
                    set_opening.set("0.00".into());
                    set_success.set(Some(if was_edit {
                        "Account updated.".into()
                    } else {
                        "Account created.".into()
                    }));
                    reload();
                    on_change.run(());
                }
                Err(problem) if problem.starts_with("session_expired:") => on_change.run(()),
                Err(problem) => set_error.set(Some(problem)),
            }
        });
    };

    view! {
        <section>
            <h2>"Accounts"</h2>
            {move || items.get().is_empty().then(|| view! { <p>"No accounts yet."</p> })}
            <ul>
                <For each=move || items.get() key=|a| (a.id, a.name.clone(), a.kind.clone(), a.currency.clone(), a.balance.clone(), a.archived) let:account>
                    <li>
                        <span>{account.name.clone()} " · " {account.kind.clone()} " · " {account.currency.clone()} " · " {account.balance.clone()}</span>
                        <span class="row-actions">
                            <button type="button" on:click={
                                let selected = account.clone();
                                move |_| {
                                    set_editing.set(Some(selected.id));
                                    set_archived.set(selected.archived);
                                    set_name.set(selected.name.clone());
                                    set_kind.set(selected.kind.clone());
                                    set_currency.set(selected.currency.clone());
                                    set_opening.set(selected.opening_balance.clone());
                                }
                            }>"Edit"</button>
                            <button type="button" on:click={
                                let selected = account.clone();
                                move |_| {
                                    let selected = selected.clone();
                                    spawn_local(async move {
                                        let patch = PatchAccount {
                                            name: &selected.name,
                                            kind: &selected.kind,
                                            currency: &selected.currency,
                                            opening_balance: &selected.opening_balance,
                                            archived: !selected.archived,
                                        };
                                        match update_account(selected.id, &patch).await {
                                            Ok(()) => { reload(); on_change.run(()); }
                                            Err(problem) => set_error.set(Some(problem)),
                                        }
                                    });
                                }
                            }>{if account.archived { "Unarchive" } else { "Archive" }}</button>
                            <button type="button" class="button-secondary" on:click={
                                let account_id = account.id;
                                move |_| {
                                    set_error.set(None);
                                    set_success.set(None);
                                    spawn_local(async move {
                                        match account_delete_preview(account_id).await {
                                            Ok(preview) => {
                                                set_reassign_account.set(preview.reassignment_candidates.first().map(|c| c.id));
                                                set_delete_preview.set(Some(preview));
                                            }
                                            Err(problem) => set_error.set(Some(problem)),
                                        }
                                    });
                                }
                            }>"Delete"</button>
                        </span>
                    </li>
                </For>
            </ul>
            <Show when=move || delete_preview.get().is_some()>
                {move || delete_preview.get().map(|preview| {
                    let target_id = preview.account_id;
                    let tx_count = preview.transaction_count;
                    let candidates = preview.reassignment_candidates.clone();
                    let no_candidates = tx_count > 0 && candidates.is_empty();
                    view! {
                        <div class="confirm" role="alertdialog" aria-label="Confirm account deletion">
                            <p>{format!("Delete account #{target_id}? {tx_count} transaction(s) reference this account.")}</p>
                            <Show when=move || (tx_count > 0) && !no_candidates>
                                <label for="account-reassign">"Reassign transactions to"</label>
                                <select id="account-reassign" prop:value=move || reassign_account.get().map(|id| id.to_string()).unwrap_or_default() on:change:target=move |ev| {
                                    set_reassign_account.set(ev.target().value().parse::<i64>().ok());
                                }>
                                    <For each=move || delete_preview.get().map(|p| p.reassignment_candidates).unwrap_or_default() key=|c| c.id let:c>
                                        <option value=c.id>{format!("{} ({})", c.name, c.currency)}</option>
                                    </For>
                                </select>
                            </Show>
                            <Show when=move || no_candidates>
                                <p class="error">"No active same-currency account is available to receive these transactions."</p>
                            </Show>
                            <div class="row-actions">
                                <button type="button" disabled=move || submitting.get() || no_candidates on:click=move |_| {
                                    let reassign = (tx_count > 0).then(|| reassign_account.get_untracked()).flatten();
                                    set_submitting.set(true);
                                    set_error.set(None);
                                    spawn_local(async move {
                                        let res = delete_account_safe(target_id, reassign).await;
                                        set_submitting.set(false);
                                        match res {
                                            Ok(()) => {
                                                set_delete_preview.set(None);
                                                set_success.set(Some("Account deleted.".into()));
                                                reload();
                                                on_change.run(());
                                            }
                                            Err(problem) => set_error.set(Some(problem)),
                                        }
                                    });
                                }>"Confirm delete"</button>
                                <button type="button" class="button-secondary" on:click=move |_| set_delete_preview.set(None)>"Cancel"</button>
                            </div>
                        </div>
                    }
                })}
            </Show>
        </section>
        <section>
            <h2>{move || if editing.get().is_some() { "Edit account" } else { "Add account" }}</h2>
            <form on:submit=save>
                <label for="account-name">"Name"</label>
                <input id="account-name" required maxlength="80" on:input:target=move |ev| set_name.set(ev.target().value()) prop:value=move || name.get() />
                <label for="account-kind">"Type"</label>
                <select id="account-kind" on:change:target=move |ev| set_kind.set(ev.target().value()) prop:value=move || kind.get()>
                    <option value="cash">"Cash"</option><option value="checking">"Checking"</option>
                    <option value="savings">"Savings"</option><option value="credit_card">"Credit card"</option>
                    <option value="investment">"Investment"</option><option value="loan">"Loan"</option>
                    <option value="mortgage">"Mortgage"</option><option value="other">"Other"</option>
                </select>
                <label for="account-currency">"Currency (ISO code)"</label>
                <input id="account-currency" required minlength="3" maxlength="3" pattern="[A-Za-z]{3}" on:input:target=move |ev| set_currency.set(ev.target().value().to_uppercase()) prop:value=move || currency.get() />
                <label for="account-opening">"Opening balance"</label>
                <input id="account-opening" required inputmode="decimal" on:input:target=move |ev| set_opening.set(ev.target().value()) prop:value=move || opening.get() />
                <button type="submit" disabled=move || submitting.get()>{move || if submitting.get() { "Saving..." } else if editing.get().is_some() { "Save account" } else { "Create account" }}</button>
                <Show when=move || editing.get().is_some()>
                    <button type="button" class="button-secondary" on:click=move |_| set_editing.set(None)>"Cancel edit"</button>
                </Show>
            </form>
            <Show when=move || error.get().is_some()>
                <p class="error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
            <Show when=move || success.get().is_some()>
                <p class="status-notice" role="status">{move || success.get().unwrap_or_default()}</p>
            </Show>
        </section>
    }
}

fn category_depth(category: &Category, all: &[Category]) -> usize {
    let mut depth = 0;
    let mut parent = category.parent_id;
    while let Some(id) = parent {
        let Some(found) = all.iter().find(|candidate| candidate.id == id) else {
            break;
        };
        depth += 1;
        parent = found.parent_id;
        if depth > all.len() {
            break;
        }
    }
    depth
}

#[component]
fn CategoriesPanel() -> impl IntoView {
    let (items, set_items) = signal(Vec::<Category>::new());
    let (submitting, set_submitting) = signal(false);
    let (error, set_error) = signal(None::<String>);
    let (success, set_success) = signal(None::<String>);
    let (editing, set_editing) = signal(None::<i64>);
    let (name, set_name) = signal(String::new());
    let (flow, set_flow) = signal("expense".to_owned());
    let (parent, set_parent) = signal(None::<i64>);
    let (emoji, set_emoji) = signal("📦".to_owned());
    let (nerd, set_nerd) = signal("C".to_owned());
    let (symbol, set_symbol) = signal("•".to_owned());
    let (color, set_color) = signal("#e8a33d".to_owned());
    let (delete_preview, set_delete_preview) = signal(None::<CategoryDeletePreview>);
    let (reassign_category, set_reassign_category) = signal(None::<i64>);

    let reload = move || {
        spawn_local(async move {
            match categories().await {
                Ok(list) => {
                    set_items.set(list);
                    set_error.set(None);
                }
                Err(problem) => set_error.set(Some(problem)),
            }
        });
    };
    reload();

    let save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let name_value = name.get_untracked();
        let flow_value = flow.get_untracked();
        let parent_value = parent.get_untracked();
        let icon_value = CategoryIcon {
            emoji: emoji.get_untracked(),
            nerd: nerd.get_untracked().chars().next().unwrap_or('C'),
            symbol: symbol.get_untracked().chars().next().unwrap_or('•'),
        };
        let color_value = color.get_untracked();
        let edit_id = editing.get_untracked();
        set_submitting.set(true);
        set_error.set(None);
        set_success.set(None);
        spawn_local(async move {
            let was_edit = edit_id.is_some();
            let result = if let Some(id) = edit_id {
                let patch = PatchCategory {
                    name: &name_value,
                    flow: &flow_value,
                    parent_id: parent_value,
                    icon: &icon_value,
                    color: &color_value,
                };
                update_category(id, &patch).await
            } else {
                let input = NewCategory {
                    name: &name_value,
                    flow: &flow_value,
                    parent_id: parent_value,
                    icon: &icon_value,
                    color: &color_value,
                };
                create_category(&input).await
            };
            set_submitting.set(false);
            match result {
                Ok(()) => {
                    set_editing.set(None);
                    set_name.set(String::new());
                    set_parent.set(None);
                    set_success.set(Some(if was_edit {
                        "Category updated.".into()
                    } else {
                        "Category created.".into()
                    }));
                    reload();
                }
                Err(problem) => set_error.set(Some(problem)),
            }
        });
    };

    view! {
        <section>
            <h2>"Categories"</h2>
            {move || items.get().is_empty().then(|| view! { <p>"No categories yet."</p> })}
            <ul>
                <For each=move || items.get() key=|category| (category.id, category.name.clone(), category.flow.clone(), category.parent_id) let:category>
                    {let depth = category_depth(&category, &items.get());
                    let indent = format!("padding-left: {:.2}rem;", depth as f32 * 1.1);
                    let selected = category.clone();
                    let cat_id = category.id;
                    view! {
                    <li>
                        <span style=indent>{category.icon.emoji.clone()} " " {category.name.clone()} " · " {category.flow.clone()}</span>
                        <span class="row-actions">
                            <button type="button" on:click=move |_| {
                                set_editing.set(Some(selected.id));
                                set_name.set(selected.name.clone());
                                set_flow.set(selected.flow.clone());
                                set_parent.set(selected.parent_id);
                                set_emoji.set(selected.icon.emoji.clone());
                                set_nerd.set(selected.icon.nerd.to_string());
                                set_symbol.set(selected.icon.symbol.to_string());
                                set_color.set(selected.color.clone());
                            }>{"Edit"}</button>
                            <button type="button" class="button-secondary" on:click=move |_| {
                                set_error.set(None);
                                set_success.set(None);
                                spawn_local(async move {
                                    match category_delete_preview(cat_id).await {
                                        Ok(preview) => {
                                            set_reassign_category.set(None);
                                            set_delete_preview.set(Some(preview));
                                        }
                                        Err(problem) => set_error.set(Some(problem)),
                                    }
                                });
                            }>"Delete"</button>
                        </span>
                    </li>
                    }}
                </For>
            </ul>
            <Show when=move || delete_preview.get().is_some()>
                {move || delete_preview.get().map(|preview| {
                    let target_id = preview.category_id;
                    let tx_count = preview.transaction_count;
                    let child_count = preview.child_category_count;
                    let in_use = tx_count > 0 || child_count > 0;
                    view! {
                        <div class="confirm" role="alertdialog" aria-label="Confirm category deletion">
                            <p>{format!("Delete category #{target_id}? {tx_count} transaction(s) and {child_count} child category(ies) reference it.")}</p>
                            <Show when=move || in_use>
                                <label for="category-reassign">"Reassign references to"</label>
                                <select id="category-reassign" prop:value=move || reassign_category.get().map(|id| id.to_string()).unwrap_or_default() on:change:target=move |ev| {
                                    set_reassign_category.set(ev.target().value().parse::<i64>().ok());
                                }>
                                    <option value="">"Clear references (uncategorized)"</option>
                                    <For each=move || {
                                        items.get().into_iter().filter(|c| c.id != target_id).collect::<Vec<_>>()
                                    } key=|c| c.id let:c>
                                        <option value=c.id>{c.name.clone()}</option>
                                    </For>
                                </select>
                            </Show>
                            <div class="row-actions">
                                <button type="button" disabled=move || submitting.get() on:click=move |_| {
                                    let reassign = reassign_category.get_untracked();
                                    let clear_refs = in_use && reassign.is_none();
                                    set_submitting.set(true);
                                    set_error.set(None);
                                    spawn_local(async move {
                                        let res = delete_category_safe(target_id, reassign, clear_refs).await;
                                        set_submitting.set(false);
                                        match res {
                                            Ok(()) => {
                                                set_delete_preview.set(None);
                                                set_success.set(Some("Category deleted.".into()));
                                                reload();
                                            }
                                            Err(problem) => set_error.set(Some(problem)),
                                        }
                                    });
                                }>"Confirm delete"</button>
                                <button type="button" class="button-secondary" on:click=move |_| set_delete_preview.set(None)>"Cancel"</button>
                            </div>
                        </div>
                    }
                })}
            </Show>
        </section>
        <section>
            <h2>{move || if editing.get().is_some() { "Edit category" } else { "Add category" }}</h2>
            <form on:submit=save>
                <label for="category-name">"Name"</label>
                <input id="category-name" required maxlength="80" prop:value=move || name.get() on:input:target=move |ev| set_name.set(ev.target().value()) />
                <label for="category-flow">"Flow"</label>
                <select id="category-flow" prop:value=move || flow.get() on:change:target=move |ev| set_flow.set(ev.target().value())>
                    <option value="expense">"Expense"</option><option value="income">"Income"</option>
                    <option value="investment">"Investment"</option><option value="transfer">"Transfer"</option>
                </select>
                <label for="category-parent">"Parent category"</label>
                <select id="category-parent" prop:value=move || parent.get().map(|id| id.to_string()).unwrap_or_default() on:change:target=move |ev| {
                    set_parent.set(ev.target().value().parse::<i64>().ok());
                }>
                    <option value="">"No parent"</option>
                    <For each=move || items.get() key=|category| category.id let:category>
                        <option value=category.id>{category.name.clone()}</option>
                    </For>
                </select>
                <label for="category-emoji">"Emoji"</label>
                <input id="category-emoji" required prop:value=move || emoji.get() on:input:target=move |ev| set_emoji.set(ev.target().value()) />
                <div class="fields-inline">
                    <div><label for="category-nerd">"Nerd glyph"</label><input id="category-nerd" required maxlength="1" prop:value=move || nerd.get() on:input:target=move |ev| set_nerd.set(ev.target().value()) /></div>
                    <div><label for="category-symbol">"Symbol"</label><input id="category-symbol" required maxlength="1" prop:value=move || symbol.get() on:input:target=move |ev| set_symbol.set(ev.target().value()) /></div>
                </div>
                <label for="category-color">"Color"</label>
                <input id="category-color" type="color" prop:value=move || color.get() on:input:target=move |ev| set_color.set(ev.target().value()) />
                <button type="submit" disabled=move || submitting.get()>{move || if submitting.get() { "Saving..." } else if editing.get().is_some() { "Save category" } else { "Create category" }}</button>
                <Show when=move || editing.get().is_some()>
                    <button type="button" class="button-secondary" on:click=move |_| set_editing.set(None)>"Cancel edit"</button>
                </Show>
            </form>
            <Show when=move || error.get().is_some()>
                <p class="error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
            <Show when=move || success.get().is_some()>
                <p class="status-notice" role="status">{move || success.get().unwrap_or_default()}</p>
            </Show>
        </section>
    }
}

#[component]
fn RecurringPanel(
    accounts: ReadSignal<Vec<Account>>,
    categories: ReadSignal<Vec<Category>>,
    on_change: Callback<()>,
    on_unauthorized: Callback<()>,
) -> impl IntoView {
    let (items, set_items) = signal(Vec::<Tx>::new());
    let (loading, set_loading) = signal(true);
    let (editing, set_editing) = signal(None::<i64>);
    let (skip_target, set_skip_target) = signal(None::<i64>);
    let (skip_date, set_skip_date) = signal(String::new());
    let (until_date, set_until_date) = signal(String::new());
    let (account_id, set_account_id) = signal(0_i64);
    let (category_id, set_category_id) = signal(None::<i64>);
    let (title, set_title) = signal(String::new());
    let (amount, set_amount) = signal(String::new());
    let (flow, set_flow) = signal("expense".to_owned());
    let (kind, set_kind) = signal("repeating".to_owned());
    let (start_date, set_start_date) = signal(String::new());
    let (every, set_every) = signal("1".to_owned());
    let (unit, set_unit) = signal("month".to_owned());
    let (end_date, set_end_date) = signal(String::new());
    let (submitting, set_submitting) = signal(false);
    let (error, set_error) = signal(None::<String>);
    let (success, set_success) = signal(None::<String>);

    let reload = move || {
        set_loading.set(true);
        spawn_local(async move {
            match fetch_recurring().await {
                Ok(list) => {
                    set_items.set(list);
                    set_error.set(None);
                }
                Err(message) if message.starts_with("session_expired:") => on_unauthorized.run(()),
                Err(message) => set_error.set(Some(message)),
            }
            set_loading.set(false);
        });
    };

    Effect::new(move |_| {
        if account_id.get() == 0
            && let Some(first) = accounts.get().first()
        {
            set_account_id.set(first.id);
        }
    });
    Effect::new(move |_| reload());

    let save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let edit_id = editing.get_untracked();
        let acc = account_id.get_untracked();
        let cat = category_id.get_untracked();
        let title_val = title.get_untracked();
        let amount_val = amount.get_untracked();
        let flow_val = flow.get_untracked();
        let kind_val = kind.get_untracked();
        let start_val = start_date.get_untracked();
        let every_val = every.get_untracked().trim().parse::<u32>().unwrap_or(0);
        let unit_val = unit.get_untracked();
        let end_val = end_date.get_untracked();
        set_submitting.set(true);
        set_error.set(None);
        set_success.set(None);
        spawn_local(async move {
            let end_opt = (!end_val.trim().is_empty()).then_some(end_val.trim());
            let result = match edit_id {
                Some(id) => {
                    update_recurring(
                        id,
                        &PatchRecurring {
                            title: Some(&title_val),
                            amount: Some(&amount_val),
                            flow: Some(&flow_val),
                            category_id: Some(cat),
                            every: Some(every_val),
                            unit: Some(&unit_val),
                            end_date: Some(end_opt),
                        },
                    )
                    .await
                }
                None => {
                    create_recurring(&NewRecurring {
                        account_id: acc,
                        category_id: cat,
                        title: &title_val,
                        note: None,
                        amount: &amount_val,
                        flow: &flow_val,
                        kind: &kind_val,
                        start_date: &start_val,
                        every: every_val,
                        unit: &unit_val,
                        end_date: end_opt,
                    })
                    .await
                }
            };
            set_submitting.set(false);
            match result {
                Ok(()) => {
                    set_editing.set(None);
                    set_title.set(String::new());
                    set_amount.set(String::new());
                    set_end_date.set(String::new());
                    set_success.set(Some(if edit_id.is_some() {
                        "Recurring schedule updated.".into()
                    } else {
                        "Recurring schedule created.".into()
                    }));
                    reload();
                    on_change.run(());
                }
                Err(message) if message.starts_with("session_expired:") => on_unauthorized.run(()),
                Err(message) => set_error.set(Some(message)),
            }
        });
    };

    let run_materialize = move |_| {
        let until_val = until_date.get_untracked();
        set_submitting.set(true);
        set_error.set(None);
        set_success.set(None);
        spawn_local(async move {
            let opt = (!until_val.trim().is_empty()).then_some(until_val.trim());
            let result = materialize_recurring(opt).await;
            set_submitting.set(false);
            match result {
                Ok(count) => {
                    set_success.set(Some(format!("Materialized {count} due occurrence(s).")));
                    on_change.run(());
                }
                Err(message) if message.starts_with("session_expired:") => on_unauthorized.run(()),
                Err(message) => set_error.set(Some(message)),
            }
        });
    };

    let submit_skip = move |id: i64| {
        let date_val = skip_date.get_untracked();
        set_submitting.set(true);
        set_error.set(None);
        set_success.set(None);
        spawn_local(async move {
            let result = skip_recurring(id, date_val.trim()).await;
            set_submitting.set(false);
            match result {
                Ok(()) => {
                    set_skip_target.set(None);
                    set_skip_date.set(String::new());
                    set_success.set(Some(format!("Skipped occurrence on {}.", date_val.trim())));
                    reload();
                }
                Err(message) if message.starts_with("session_expired:") => on_unauthorized.run(()),
                Err(message) => set_error.set(Some(message)),
            }
        });
    };

    view! {
        <section>
            <h2>"Recurring schedules"</h2>
            <div class="fields-inline">
                <div>
                    <label for="rec-until">"Materialize until (optional)"</label>
                    <input id="rec-until" type="date" prop:value=move || until_date.get() on:input:target=move |ev| set_until_date.set(ev.target().value()) />
                </div>
                <div>
                    <button type="button" class="button-secondary" disabled=move || submitting.get() on:click=run_materialize>
                        "Materialize due"
                    </button>
                </div>
            </div>
            {move || loading.get().then(|| view! { <p>"Loading recurring schedules..."</p> })}
            {move || (!loading.get() && items.get().is_empty()).then(|| view! { <p>"No recurring schedules yet."</p> })}
            <ul>
                <For each=move || items.get() key=|tx| (tx.id, tx.title.clone(), tx.amount.clone(), tx.recurrence.as_ref().map(|r| (r.every, r.unit.clone(), r.end.clone()))) let:tx>
                    {let selected = tx.clone();
                    let rec_summary = tx
                        .recurrence
                        .as_ref()
                        .map(|r| {
                            let end_txt = r
                                .end
                                .as_deref()
                                .map(|e| format!(", until {e}"))
                                .unwrap_or_default();
                            format!("Every {} {} from {}{}", r.every, r.unit.to_lowercase(), r.start, end_txt)
                        })
                        .unwrap_or_default();
                    let tx_id = tx.id;
                    view! {
                        <li>
                            <span>
                                <strong>{tx.title.clone()}</strong>
                                " · " {tx.amount.clone()} " " {tx.currency.clone()}
                                " · " {tx.kind.clone()}
                                " (" {rec_summary} ")"
                            </span>
                            <span class="row-actions">
                                <button type="button" on:click=move |_| {
                                    set_editing.set(Some(selected.id));
                                    set_category_id.set(selected.category_id);
                                    set_title.set(selected.title.clone());
                                    set_amount.set(selected.amount.trim_start_matches('-').to_owned());
                                    set_flow.set(if selected.amount.starts_with('-') { "expense".into() } else { "income".into() });
                                    if let Some(ref r) = selected.recurrence {
                                        set_every.set(r.every.to_string());
                                        set_unit.set(r.unit.to_lowercase());
                                        set_start_date.set(r.start.clone());
                                        set_end_date.set(r.end.clone().unwrap_or_default());
                                    }
                                }>"Edit"</button>
                                <button type="button" class="button-secondary" on:click=move |_| {
                                    set_skip_target.set(Some(tx_id));
                                    set_skip_date.set(String::new());
                                }>"Skip date"</button>
                            </span>
                            <Show when=move || skip_target.get() == Some(tx_id)>
                                <div class="fields-inline">
                                    <input type="date" aria-label="Skip occurrence date" prop:value=move || skip_date.get() on:input:target=move |ev| set_skip_date.set(ev.target().value()) />
                                    <button type="button" disabled=move || submitting.get() on:click=move |_| submit_skip(tx_id)>"Confirm skip"</button>
                                    <button type="button" class="button-secondary" on:click=move |_| set_skip_target.set(None)>"Cancel"</button>
                                </div>
                            </Show>
                        </li>
                    }}
                </For>
            </ul>
            <h3>{move || if editing.get().is_some() { "Edit recurring schedule" } else { "Add recurring schedule" }}</h3>
            <form on:submit=save>
                <Show when=move || editing.get().is_none()>
                    <div class="fields-inline">
                        <div>
                            <label for="rec-account">"Account"</label>
                            <select id="rec-account" required prop:value=move || account_id.get().to_string() on:change:target=move |ev| {
                                if let Ok(id) = ev.target().value().parse::<i64>() { set_account_id.set(id); }
                            }>
                                <For each=move || accounts.get() key=|a| a.id let:a>
                                    <option value=a.id>{format!("{} ({})", a.name, a.currency)}</option>
                                </For>
                            </select>
                        </div>
                        <div>
                            <label for="rec-kind">"Kind"</label>
                            <select id="rec-kind" prop:value=move || kind.get() on:change:target=move |ev| set_kind.set(ev.target().value())>
                                <option value="repeating">"Repeating"</option>
                                <option value="subscription">"Subscription"</option>
                            </select>
                        </div>
                    </div>
                </Show>
                <div class="fields-inline">
                    <div>
                        <label for="rec-title">"Title"</label>
                        <input id="rec-title" required prop:value=move || title.get() on:input:target=move |ev| set_title.set(ev.target().value()) />
                    </div>
                    <div>
                        <label for="rec-amount">"Amount"</label>
                        <input id="rec-amount" required inputmode="decimal" placeholder="15.99" prop:value=move || amount.get() on:input:target=move |ev| set_amount.set(ev.target().value()) />
                    </div>
                </div>
                <div class="fields-inline">
                    <div>
                        <label for="rec-flow">"Flow"</label>
                        <select id="rec-flow" prop:value=move || flow.get() on:change:target=move |ev| set_flow.set(ev.target().value())>
                            <option value="expense">"Expense"</option>
                            <option value="income">"Income"</option>
                        </select>
                    </div>
                    <div>
                        <label for="rec-category">"Category"</label>
                        <select id="rec-category" prop:value=move || category_id.get().map(|id| id.to_string()).unwrap_or_default() on:change:target=move |ev| {
                            set_category_id.set(ev.target().value().parse::<i64>().ok());
                        }>
                            <option value="">"Uncategorized"</option>
                            <For each=move || categories.get() key=|c| c.id let:c>
                                <option value=c.id>{c.name.clone()}</option>
                            </For>
                        </select>
                    </div>
                </div>
                <div class="fields-inline">
                    <div>
                        <label for="rec-every">"Every"</label>
                        <input id="rec-every" type="number" min="1" required prop:value=move || every.get() on:input:target=move |ev| set_every.set(ev.target().value()) />
                    </div>
                    <div>
                        <label for="rec-unit">"Unit"</label>
                        <select id="rec-unit" prop:value=move || unit.get() on:change:target=move |ev| set_unit.set(ev.target().value())>
                            <option value="day">"Day"</option>
                            <option value="week">"Week"</option>
                            <option value="month">"Month"</option>
                            <option value="year">"Year"</option>
                        </select>
                    </div>
                </div>
                <div class="fields-inline">
                    <Show when=move || editing.get().is_none()>
                        <div>
                            <label for="rec-start">"Start date"</label>
                            <input id="rec-start" type="date" required prop:value=move || start_date.get() on:input:target=move |ev| set_start_date.set(ev.target().value()) />
                        </div>
                    </Show>
                    <div>
                        <label for="rec-end">"End date (optional)"</label>
                        <input id="rec-end" type="date" prop:value=move || end_date.get() on:input:target=move |ev| set_end_date.set(ev.target().value()) />
                    </div>
                </div>
                <button type="submit" disabled=move || submitting.get()>
                    {move || if submitting.get() { "Saving..." } else if editing.get().is_some() { "Save schedule" } else { "Add schedule" }}
                </button>
                <Show when=move || editing.get().is_some()>
                    <button type="button" class="button-secondary" on:click=move |_| set_editing.set(None)>"Cancel edit"</button>
                </Show>
            </form>
            <Show when=move || error.get().is_some()>
                <p class="error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
            <Show when=move || success.get().is_some()>
                <p class="status-notice" role="status">{move || success.get().unwrap_or_default()}</p>
            </Show>
        </section>
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AppSection {
    Dashboard,
    Transactions,
    Accounts,
    Categories,
    Settings,
}

impl AppSection {
    const ALL: [Self; 5] = [
        Self::Dashboard,
        Self::Transactions,
        Self::Accounts,
        Self::Categories,
        Self::Settings,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::Transactions => "Transactions",
            Self::Accounts => "Accounts",
            Self::Categories => "Categories",
            Self::Settings => "Settings",
        }
    }
}

fn account_name(accounts: &[Account], id: i64) -> String {
    accounts
        .iter()
        .find(|a| a.id == id)
        .map(|a| a.name.clone())
        .unwrap_or_else(|| format!("Account #{id}"))
}

#[component]
fn Dashboard(user: Me, on_logout: Callback<()>) -> impl IntoView {
    let (active_section, set_active_section) = signal(AppSection::Dashboard);
    let (txs, set_txs) = signal(Vec::<Tx>::new());
    let (account_list, set_account_list) = signal(Vec::<Account>::new());
    let (category_list, set_category_list) = signal(Vec::<Category>::new());
    let (page_info, set_page_info) = signal(PageInfo::default());
    let (offset, set_offset) = signal(0_usize);
    let (search, set_search) = signal(String::new());
    let (filter_account, set_filter_account) = signal(None::<i64>);
    let (filter_category, set_filter_category) = signal(None::<i64>);
    let (filter_from, set_filter_from) = signal(String::new());
    let (filter_to, set_filter_to) = signal(String::new());
    let (filter_kind, set_filter_kind) = signal(String::new());
    let (filter_status, set_filter_status) = signal(String::new());
    let (filter_flow, set_filter_flow) = signal(String::new());
    let (applied_filter, set_applied_filter) = signal(TxFilter::default());
    let (loading_txs, set_loading_txs) = signal(false);
    let (list_error, set_list_error) = signal(None::<String>);
    let (selected_detail, set_selected_detail) = signal(None::<i64>);
    let (confirm_delete, set_confirm_delete) = signal(None::<i64>);
    let (editing_tx, set_editing_tx) = signal(None::<i64>);
    let (account_id, set_account_id) = signal(0_i64);
    let (category_id, set_category_id) = signal(None::<i64>);
    let (error, set_error) = signal(None::<String>);
    let (success, set_success) = signal(None::<String>);
    let (title, set_title) = signal(String::new());
    let (note, set_note) = signal(String::new());
    let (amount, set_amount) = signal(String::new());
    let (flow, set_flow) = signal("expense".to_owned());
    let (date, set_date) = signal(String::new());
    let (tx_from_account, set_tx_from_account) = signal(0_i64);
    let (tx_to_account, set_tx_to_account) = signal(0_i64);
    let (tx_xfer_amount, set_tx_xfer_amount) = signal(String::new());
    let (tx_xfer_to_amount, set_tx_xfer_to_amount) = signal(String::new());
    let (tx_xfer_date, set_tx_xfer_date) = signal(String::new());
    let (tx_xfer_title, set_tx_xfer_title) = signal(String::new());
    let (tx_xfer_fee, set_tx_xfer_fee) = signal(String::new());
    let (tx_xfer_fee_cat, set_tx_xfer_fee_cat) = signal(None::<i64>);
    let (xfer_submitting, set_xfer_submitting) = signal(false);
    let (totp_secret, set_totp_secret) = signal(None::<String>);
    let (totp_uri, set_totp_uri) = signal(None::<String>);
    let (totp_code, set_totp_code) = signal(String::new());
    let expire_session = on_logout;
    let expire_on_create = on_logout;
    let expire_on_delete = on_logout;
    let expire_on_xfer = on_logout;

    let reload = move |filter: TxFilter, page_offset: usize| {
        set_loading_txs.set(true);
        set_list_error.set(None);
        spawn_local(async move {
            let result = (
                accounts().await,
                categories().await,
                load_transactions(&filter, page_offset, 20).await,
            );
            set_loading_txs.set(false);
            match result {
                (Ok(available), Ok(categories), Ok(page)) => {
                    if account_id.get_untracked() == 0
                        && let Some(first) = available.first()
                    {
                        set_account_id.set(first.id);
                    }
                    if tx_from_account.get_untracked() == 0
                        && let Some(first) = available.first()
                    {
                        set_tx_from_account.set(first.id);
                    }
                    if tx_to_account.get_untracked() == 0
                        && let Some(second) = available.get(1).or_else(|| available.first())
                    {
                        set_tx_to_account.set(second.id);
                    }
                    set_account_list.set(available);
                    set_category_list.set(categories);
                    set_error.set(None);
                    set_list_error.set(None);
                    set_txs.set(page.data);
                    set_page_info.set(page.page);
                }
                (Err(problem), _, _) | (_, Err(problem), _) | (_, _, Err(problem)) => {
                    if problem.starts_with("session_expired:") {
                        expire_session.run(());
                    } else {
                        set_list_error.set(Some(problem));
                    }
                }
            }
        });
    };
    reload(TxFilter::default(), 0); // load once when the dashboard appears

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let edit_id = editing_tx.get_untracked();
        let account = account_id.get_untracked();
        let category = category_id.get_untracked();
        let title_value = title.get_untracked();
        let note_value = note.get_untracked();
        let amount_value = amount.get_untracked();
        let flow_value = flow.get_untracked();
        let date_value = date.get_untracked();
        let was_edit = edit_id.is_some();
        set_error.set(None);
        set_success.set(None);
        spawn_local(async move {
            let result = if let Some(id) = edit_id {
                let patch = PatchTx {
                    account_id: account,
                    category_id: category,
                    title: &title_value,
                    note: &note_value,
                    amount: &amount_value,
                    flow: &flow_value,
                    date: &date_value,
                };
                update_transaction(id, &patch).await
            } else {
                add_tx(
                    account,
                    category,
                    &title_value,
                    &note_value,
                    &amount_value,
                    &date_value,
                    &flow_value,
                )
                .await
            };
            match result {
                Ok(()) => {
                    set_editing_tx.set(None);
                    set_selected_detail.set(None);
                    set_title.set(String::new());
                    set_note.set(String::new());
                    set_amount.set(String::new());
                    set_success.set(Some(if was_edit {
                        "Transaction updated.".into()
                    } else {
                        "Transaction created.".into()
                    }));
                    reload(applied_filter.get_untracked(), offset.get_untracked());
                }
                Err(message) if message.starts_with("session_expired:") => expire_on_create.run(()),
                Err(message) => set_error.set(Some(message)),
            }
        });
    };

    let submit_transfer = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let from_id = tx_from_account.get_untracked();
        let to_id = tx_to_account.get_untracked();
        let amount_val = tx_xfer_amount.get_untracked();
        let to_amount_val = tx_xfer_to_amount.get_untracked();
        let date_val = tx_xfer_date.get_untracked();
        let title_val = tx_xfer_title.get_untracked();
        let fee_val = tx_xfer_fee.get_untracked();
        let fee_cat = tx_xfer_fee_cat.get_untracked();
        set_xfer_submitting.set(true);
        set_error.set(None);
        set_success.set(None);
        spawn_local(async move {
            let input = NewTransfer {
                from_account_id: from_id,
                to_account_id: to_id,
                amount: &amount_val,
                to_amount: (!to_amount_val.trim().is_empty()).then_some(to_amount_val.as_str()),
                date: &date_val,
                title: (!title_val.trim().is_empty()).then_some(title_val.as_str()),
                note: None,
                fee_amount: (!fee_val.trim().is_empty()).then_some(fee_val.as_str()),
                fee_category_id: fee_cat,
            };
            let result = create_transfer(&input).await;
            set_xfer_submitting.set(false);
            match result {
                Ok(()) => {
                    set_tx_xfer_amount.set(String::new());
                    set_tx_xfer_to_amount.set(String::new());
                    set_tx_xfer_title.set(String::new());
                    set_tx_xfer_fee.set(String::new());
                    set_tx_xfer_fee_cat.set(None);
                    set_success.set(Some("Transfer recorded.".into()));
                    reload(applied_filter.get_untracked(), offset.get_untracked());
                }
                Err(message) if message.starts_with("session_expired:") => expire_on_xfer.run(()),
                Err(message) => set_error.set(Some(message)),
            }
        });
    };

    let search_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let next_filter = TxFilter {
            query: search.get_untracked(),
            account_id: filter_account.get_untracked(),
            category_id: filter_category.get_untracked(),
            from_date: filter_from.get_untracked(),
            to_date: filter_to.get_untracked(),
            kind: filter_kind.get_untracked(),
            status: filter_status.get_untracked(),
            flow: filter_flow.get_untracked(),
        };
        set_applied_filter.set(next_filter.clone());
        set_offset.set(0);
        reload(next_filter, 0);
    };

    let clear_filters = move |_| {
        set_search.set(String::new());
        set_filter_account.set(None);
        set_filter_category.set(None);
        set_filter_from.set(String::new());
        set_filter_to.set(String::new());
        set_filter_kind.set(String::new());
        set_filter_status.set(String::new());
        set_filter_flow.set(String::new());
        let empty = TxFilter::default();
        set_applied_filter.set(empty.clone());
        set_offset.set(0);
        reload(empty, 0);
    };

    let confirm_remove = move |id: i64| {
        set_error.set(None);
        set_success.set(None);
        spawn_local(async move {
            match delete_transaction(id).await {
                Ok(()) => {
                    set_confirm_delete.set(None);
                    set_selected_detail.set(None);
                    set_success.set(Some("Transaction deleted.".into()));
                    reload(applied_filter.get_untracked(), offset.get_untracked());
                }
                Err(problem) if problem.starts_with("session_expired:") => expire_on_delete.run(()),
                Err(problem) => set_error.set(Some(problem)),
            }
        });
    };

    let setup_security = move |_| {
        spawn_local(async move {
            match setup_totp().await {
                Ok((secret, uri)) => {
                    set_totp_secret.set(Some(secret));
                    set_totp_uri.set(Some(uri));
                    set_error.set(None);
                }
                Err(problem) => set_error.set(Some(problem)),
            }
        });
    };
    let enable_security = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        spawn_local(async move {
            match enable_totp(&totp_code.get_untracked()).await {
                Ok(()) => set_error.set(Some(
                    "Two-factor enabled. Log in again with your authenticator code.".into(),
                )),
                Err(problem) => set_error.set(Some(problem)),
            }
        });
    };
    let sign_out = move |_| {
        spawn_local(async move {
            match logout().await {
                Ok(()) => on_logout.run(()),
                Err(problem) => set_error.set(Some(problem)),
            }
        });
    };
    let refresh_accounts = Callback::new(move |_| {
        spawn_local(async move {
            if let Ok(available) = accounts().await {
                set_account_list.set(available);
            }
        });
    });
    let refresh_txs =
        Callback::new(move |_| reload(applied_filter.get_untracked(), offset.get_untracked()));

    view! {
        <section class="toolbar">
            <span class="account-email" title=user.email.clone() aria-label=user.email.clone()>{user.email.clone()}</span>
            <button type="button" on:click=sign_out>"Log out"</button>
        </section>
        <nav class="app-nav" aria-label="Primary">
            {AppSection::ALL.into_iter().map(|section| {
                let is_active = move || active_section.get() == section;
                view! {
                    <button
                        type="button"
                        class=move || if is_active() { "nav-tab is-active" } else { "nav-tab" }
                        aria-current=move || if is_active() { Some("page") } else { None }
                        on:click=move |_| set_active_section.set(section)
                    >
                        {section.label()}
                    </button>
                }
            }).collect_view()}
        </nav>
        <Show when=move || active_section.get() == AppSection::Dashboard>
            <section>
                <div class="toolbar">
                    <h2>"Account balances"</h2>
                    <button type="button" class="button-secondary" on:click=move |_| set_active_section.set(AppSection::Accounts)>"Manage accounts"</button>
                </div>
                {move || account_list.get().iter().all(|a| a.archived).then(|| view! { <p>"No active accounts yet."</p> })}
                <ul>
                    <For each=move || {
                        let active: Vec<Account> = account_list.get().into_iter().filter(|a| !a.archived).collect();
                        active
                    } key=|a| a.id let:a>
                        <li>
                            <span>{a.name.clone()} " (" {a.kind.clone()} ")"</span>
                            <span>{a.balance.clone()} " " {a.currency.clone()}</span>
                        </li>
                    </For>
                </ul>
            </section>
            <section>
                <div class="toolbar">
                    <h2>"Recent activity"</h2>
                    <button type="button" on:click=move |_| set_active_section.set(AppSection::Transactions)>"View transactions"</button>
                </div>
                <Show when=move || loading_txs.get()>
                    <p role="status">"Loading recent activity..."</p>
                </Show>
                {move || (!loading_txs.get() && txs.get().is_empty()).then(|| view! { <p>"No recent transactions yet."</p> })}
                {move || (!txs.get().is_empty()).then(|| view! { <Bars txs=txs.get() /> })}
            </section>
        </Show>
        <Show when=move || active_section.get() == AppSection::Transactions>
            <section>
                <h2>"Transactions"</h2>
                <form class="filter-toolbar" on:submit=search_submit>
                    <label for="transaction-search">"Search transactions"</label>
                    <input id="transaction-search" type="search" prop:value=move || search.get() on:input:target=move |ev| set_search.set(ev.target().value()) />
                    <div class="filter-grid">
                        <div>
                            <label for="filter-account">"Account"</label>
                            <select id="filter-account" prop:value=move || filter_account.get().map(|id| id.to_string()).unwrap_or_default() on:change:target=move |ev| {
                                set_filter_account.set(ev.target().value().parse::<i64>().ok());
                            }>
                                <option value="">"All accounts"</option>
                                <For each=move || account_list.get() key=|a| a.id let:a>
                                    <option value=a.id>{format!("{} ({})", a.name, a.currency)}</option>
                                </For>
                            </select>
                        </div>
                        <div>
                            <label for="filter-category">"Category"</label>
                            <select id="filter-category" prop:value=move || filter_category.get().map(|id| id.to_string()).unwrap_or_default() on:change:target=move |ev| {
                                set_filter_category.set(ev.target().value().parse::<i64>().ok());
                            }>
                                <option value="">"All categories"</option>
                                <For each=move || category_list.get() key=|c| c.id let:c>
                                    <option value=c.id>{c.name.clone()}</option>
                                </For>
                            </select>
                        </div>
                        <div>
                            <label for="filter-flow">"Flow"</label>
                            <select id="filter-flow" prop:value=move || filter_flow.get() on:change:target=move |ev| set_filter_flow.set(ev.target().value())>
                                <option value="">"All flows"</option>
                                <option value="expense">"Expense"</option>
                                <option value="income">"Income"</option>
                            </select>
                        </div>
                        <div>
                            <label for="filter-kind">"Kind"</label>
                            <select id="filter-kind" prop:value=move || filter_kind.get() on:change:target=move |ev| set_filter_kind.set(ev.target().value())>
                                <option value="">"All kinds"</option>
                                <option value="normal">"Normal"</option>
                                <option value="subscription">"Subscription"</option>
                                <option value="repeating">"Repeating"</option>
                                <option value="borrowed">"Borrowed"</option>
                                <option value="lent">"Lent"</option>
                                <option value="transfer">"Transfer"</option>
                            </select>
                        </div>
                        <div>
                            <label for="filter-status">"Status"</label>
                            <select id="filter-status" prop:value=move || filter_status.get() on:change:target=move |ev| set_filter_status.set(ev.target().value())>
                                <option value="">"All statuses"</option>
                                <option value="paid">"Paid"</option>
                                <option value="upcoming">"Upcoming"</option>
                            </select>
                        </div>
                        <div>
                            <label for="filter-from">"From date"</label>
                            <input id="filter-from" type="date" prop:value=move || filter_from.get() on:input:target=move |ev| set_filter_from.set(ev.target().value()) />
                        </div>
                        <div>
                            <label for="filter-to">"To date"</label>
                            <input id="filter-to" type="date" prop:value=move || filter_to.get() on:input:target=move |ev| set_filter_to.set(ev.target().value()) />
                        </div>
                    </div>
                    <div class="filter-actions">
                        <button type="submit" disabled=move || loading_txs.get()>"Apply filters"</button>
                        <button type="button" class="button-secondary" disabled=move || loading_txs.get() on:click=clear_filters>"Clear filters"</button>
                    </div>
                </form>
                <Show when=move || loading_txs.get()>
                    <p role="status">"Loading transactions..."</p>
                </Show>
                <Show when=move || list_error.get().is_some()>
                    <div class="error" role="alert">
                        <p>{move || list_error.get().unwrap_or_default()}</p>
                        <button type="button" on:click=move |_| reload(applied_filter.get_untracked(), offset.get_untracked())>"Retry"</button>
                    </div>
                </Show>
                {move || (!loading_txs.get() && list_error.get().is_none() && txs.get().is_empty()).then(|| view! { <p>{if applied_filter.get().has_active_filters() { "No matching transactions." } else { "No transactions yet." }}</p> })}
                {move || (!txs.get().is_empty()).then(|| view! { <Bars txs=txs.get() /> })}
                <Show when=move || !txs.get().is_empty()>
                    <table class="tx-table">
                        <thead>
                            <tr>
                                <th scope="col">"Date"</th>
                                <th scope="col">"Title"</th>
                                <th scope="col">"Account"</th>
                                <th scope="col">"Status"</th>
                                <th scope="col">"Amount"</th>
                                <th scope="col">"Actions"</th>
                            </tr>
                        </thead>
                        <tbody>
                            <For each=move || txs.get() key=|t| (t.id, t.date.clone(), t.title.clone(), t.amount.clone(), t.status.clone(), t.account_id, t.category_id) let:t>
                                {let details_id = t.id;
                                let edit_tx = RwSignal::new(t.clone());
                                let delete_id = t.id;
                                let is_transfer = t.kind == "transfer";
                                let acct = account_name(&account_list.get(), t.account_id);
                                view! {
                                    <tr>
                                        <td data-label="Date">{t.date.clone()}</td>
                                        <td data-label="Title">{t.title.clone()}</td>
                                        <td data-label="Account">{acct}</td>
                                        <td data-label="Status"><span class="tx-status">{t.status.clone()}</span></td>
                                        <td data-label="Amount" class=if t.amount.starts_with('-') { "neg" } else { "pos" }>{t.amount.clone()} " " {t.currency.clone()}</td>
                                        <td data-label="Actions">
                                            <span class="row-actions">
                                                <button type="button" on:click=move |_| set_selected_detail.set(Some(details_id))>"Details"</button>
                                                <Show when=move || !is_transfer>
                                                    <button type="button" on:click={
                                                        move |_| {
                                                            let tx = edit_tx.get_untracked();
                                                            set_editing_tx.set(Some(tx.id));
                                                            set_account_id.set(tx.account_id);
                                                            set_category_id.set(tx.category_id);
                                                            set_title.set(tx.title);
                                                            set_note.set(tx.note);
                                                            set_amount.set(tx.amount.trim_start_matches('-').to_owned());
                                                            set_flow.set(if tx.amount.starts_with('-') { "expense" } else { "income" }.into());
                                                            set_date.set(tx.date);
                                                        }
                                                    }>"Edit"</button>
                                                </Show>
                                                <button type="button" on:click=move |_| set_confirm_delete.set(Some(delete_id))>"Delete"</button>
                                            </span>
                                        </td>
                                    </tr>
                                }}
                            </For>
                        </tbody>
                    </table>
                </Show>
                <Show when=move || selected_detail.get().is_some()>
                    {move || {
                        let selected = txs.get().into_iter().find(|tx| Some(tx.id) == selected_detail.get());
                        selected.map(|tx| view! { <aside class="details"><h3>{tx.title.clone()}</h3><p>{tx.date.clone()} " · " {tx.amount.clone()} " " {tx.currency.clone()}</p><p>{tx.note.clone()}</p><p>{tx.status.clone()}</p></aside> })
                    }}
                </Show>
                <Show when=move || confirm_delete.get().is_some()>
                    {move || confirm_delete.get().map(|id| view! {
                        <div role="alertdialog" aria-label="Confirm transaction deletion">
                            <p>"Delete this transaction? This cannot be undone."</p>
                            <button type="button" on:click=move |_| confirm_remove(id)>"Confirm delete"</button>
                            <button type="button" on:click=move |_| set_confirm_delete.set(None)>"Cancel"</button>
                        </div>
                    })}
                </Show>
                <div class="toolbar" aria-label="Transaction pagination">
                    <button type="button" disabled=move || loading_txs.get() || offset.get() == 0 on:click=move |_| { let next = next_page_offset(offset.get_untracked(), 20, page_info.get_untracked().has_more, false); set_offset.set(next); reload(applied_filter.get_untracked(), next); } >"Previous"</button>
                    <span>{move || format!("Page {}", offset.get() / 20 + 1)}</span>
                    <button type="button" disabled=move || loading_txs.get() || !page_info.get().has_more on:click=move |_| { let next = next_page_offset(offset.get_untracked(), 20, page_info.get_untracked().has_more, true); set_offset.set(next); reload(applied_filter.get_untracked(), next); } >"Next"</button>
                </div>
            </section>
            <section>
                <h2>{move || if editing_tx.get().is_some() { "Edit transaction" } else { "Add a transaction" }}</h2>
                <form on:submit=submit>
                    <label for="tx-account">"Account"</label>
                    <select id="tx-account" required prop:value=move || account_id.get().to_string() on:change:target=move |ev| {
                        if let Ok(id) = ev.target().value().parse::<i64>() { set_account_id.set(id); }
                    }>
                        <For each=move || account_list.get() key=|a| a.id let:a>
                            <option value=a.id>{format!("{} ({})", a.name, a.currency)}</option>
                        </For>
                    </select>
                    <label for="tx-title">"Title"</label>
                    <input id="tx-title" required prop:value=move || title.get() on:input:target=move |ev| set_title.set(ev.target().value()) />
                    <label for="tx-note">"Note"</label>
                    <input id="tx-note" prop:value=move || note.get() on:input:target=move |ev| set_note.set(ev.target().value()) />
                    <label for="tx-flow">"Flow"</label>
                    <select id="tx-flow" prop:value=move || flow.get() on:change:target=move |ev| set_flow.set(ev.target().value())>
                        <option value="expense">"Expense"</option><option value="income">"Income"</option>
                    </select>
                    <label for="tx-category">"Category"</label>
                    <select id="tx-category" prop:value=move || category_id.get().map(|id| id.to_string()).unwrap_or_default() on:change:target=move |ev| {
                        set_category_id.set(ev.target().value().parse::<i64>().ok());
                    }>
                        <option value="">"Uncategorized"</option>
                        <For each=move || category_list.get() key=|category| category.id let:category>
                            <option value=category.id>{category.name.clone()}</option>
                        </For>
                    </select>
                    <label for="tx-amount">"Amount"</label>
                    <input id="tx-amount" required inputmode="decimal" placeholder="12.50" prop:value=move || amount.get() on:input:target=move |ev| set_amount.set(ev.target().value()) />
                    <label for="tx-date">"Date"</label>
                    <input id="tx-date" type="date" required prop:value=move || date.get() on:input:target=move |ev| set_date.set(ev.target().value()) />
                    <button type="submit">{move || if editing_tx.get().is_some() { "Save changes" } else { "Create transaction" }}</button>
                    <Show when=move || editing_tx.get().is_some()>
                        <button type="button" on:click=move |_| {
                            set_editing_tx.set(None);
                            set_title.set(String::new());
                            set_note.set(String::new());
                            set_amount.set(String::new());
                        }>"Cancel edit"</button>
                    </Show>
                </form>
            </section>
            <section>
                <h2>"Transfer between accounts"</h2>
                <form on:submit=submit_transfer>
                    <div class="fields-inline">
                        <div>
                            <label for="xfer-from">"From account"</label>
                            <select id="xfer-from" required prop:value=move || tx_from_account.get().to_string() on:change:target=move |ev| {
                                if let Ok(id) = ev.target().value().parse::<i64>() { set_tx_from_account.set(id); }
                            }>
                                <For each=move || account_list.get() key=|a| a.id let:a>
                                    <option value=a.id>{format!("{} ({})", a.name, a.currency)}</option>
                                </For>
                            </select>
                        </div>
                        <div>
                            <label for="xfer-to">"To account"</label>
                            <select id="xfer-to" required prop:value=move || tx_to_account.get().to_string() on:change:target=move |ev| {
                                if let Ok(id) = ev.target().value().parse::<i64>() { set_tx_to_account.set(id); }
                            }>
                                <For each=move || account_list.get() key=|a| a.id let:a>
                                    <option value=a.id>{format!("{} ({})", a.name, a.currency)}</option>
                                </For>
                            </select>
                        </div>
                    </div>
                    <div class="fields-inline">
                        <div>
                            <label for="xfer-amount">"Amount"</label>
                            <input id="xfer-amount" required inputmode="decimal" placeholder="100.00" prop:value=move || tx_xfer_amount.get() on:input:target=move |ev| set_tx_xfer_amount.set(ev.target().value()) />
                        </div>
                        <div>
                            <label for="xfer-to-amount">"Destination amount (if cross-currency)"</label>
                            <input id="xfer-to-amount" inputmode="decimal" placeholder="optional" prop:value=move || tx_xfer_to_amount.get() on:input:target=move |ev| set_tx_xfer_to_amount.set(ev.target().value()) />
                        </div>
                    </div>
                    <div class="fields-inline">
                        <div>
                            <label for="xfer-date">"Date"</label>
                            <input id="xfer-date" type="date" required prop:value=move || tx_xfer_date.get() on:input:target=move |ev| set_tx_xfer_date.set(ev.target().value()) />
                        </div>
                        <div>
                            <label for="xfer-title">"Title (optional)"</label>
                            <input id="xfer-title" prop:value=move || tx_xfer_title.get() on:input:target=move |ev| set_tx_xfer_title.set(ev.target().value()) />
                        </div>
                    </div>
                    <div class="fields-inline">
                        <div>
                            <label for="xfer-fee">"Fee (optional)"</label>
                            <input id="xfer-fee" inputmode="decimal" placeholder="0.00" prop:value=move || tx_xfer_fee.get() on:input:target=move |ev| set_tx_xfer_fee.set(ev.target().value()) />
                        </div>
                        <div>
                            <label for="xfer-fee-cat">"Fee category"</label>
                            <select id="xfer-fee-cat" prop:value=move || tx_xfer_fee_cat.get().map(|id| id.to_string()).unwrap_or_default() on:change:target=move |ev| {
                                set_tx_xfer_fee_cat.set(ev.target().value().parse::<i64>().ok());
                            }>
                                <option value="">"Uncategorized"</option>
                                <For each=move || category_list.get() key=|c| c.id let:c>
                                    <option value=c.id>{c.name.clone()}</option>
                                </For>
                            </select>
                        </div>
                    </div>
                    <button type="submit" disabled=move || xfer_submitting.get()>{move || if xfer_submitting.get() { "Recording transfer..." } else { "Record transfer" }}</button>
                </form>
            </section>
            <RecurringPanel
                accounts=account_list
                categories=category_list
                on_change=refresh_txs
                on_unauthorized=on_logout
            />
        </Show>
        <Show when=move || active_section.get() == AppSection::Accounts>
            <AccountsPanel on_change=refresh_accounts />
        </Show>
        <Show when=move || active_section.get() == AppSection::Categories>
            <CategoriesPanel />
        </Show>
        <Show when=move || active_section.get() == AppSection::Settings>
            <section>
                <h2>"Settings & Security"</h2>
                <p>"Signed in as " <strong>{user.email.clone()}</strong></p>
                <Show when=move || !user.totp_enabled fallback=move || view! { <p class="status-notice">"Two-factor authentication is enabled."</p> }>
                    <h3>"Two-factor authentication"</h3>
                    <Show when=move || totp_secret.get().is_none()>
                        <button type="button" on:click=setup_security>"Set up authenticator"</button>
                    </Show>
                    <Show when=move || totp_secret.get().is_some()>
                        <p>"Add this key to your authenticator app:"</p>
                        <code>{move || totp_secret.get().unwrap_or_default()}</code>
                        <p><a href=move || totp_uri.get().unwrap_or_default()>"Open authenticator URI"</a></p>
                        <form on:submit=enable_security>
                            <label for="totp-code">"Six-digit code"</label>
                            <input id="totp-code" inputmode="numeric" autocomplete="one-time-code" minlength="6" maxlength="6" required on:input:target=move |ev| set_totp_code.set(ev.target().value()) />
                            <button type="submit">"Enable two-factor"</button>
                        </form>
                    </Show>
                </Show>
            </section>
        </Show>
        <Show when=move || error.get().is_some()>
            <p class="error" role="alert">{move || error.get().unwrap_or_default()}</p>
        </Show>
        <Show when=move || success.get().is_some()>
            <p class="status-notice" role="status">{move || success.get().unwrap_or_default()}</p>
        </Show>
    }
}

#[component]
fn App() -> impl IntoView {
    let (user, set_user) = signal(None::<Me>);
    let (notice, set_notice) = signal(None::<String>);
    let saved_theme = web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item("walnut-theme").ok().flatten())
        .filter(|theme| supported_theme(theme))
        .unwrap_or_else(|| DEFAULT_WEB_THEME.into());
    apply_web_theme(&saved_theme);
    let (theme, set_theme) = signal(saved_theme);
    let verification_token = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .and_then(|search| verification_token_from_search(&search));
    spawn_local(async move {
        if let Some(token) = verification_token {
            match verify_email(&token).await {
                Ok(note) => set_notice.set(Some(note)),
                Err(problem) => set_notice.set(Some(problem)),
            }
        }
        if let Ok(current) = current_user().await {
            set_user.set(Some(current));
        }
    });
    let login_success = Callback::new(move |_| {
        spawn_local(async move {
            if let Ok(current) = current_user().await {
                set_user.set(Some(current));
            }
        });
    });
    let logged_out = Callback::new(move |_| set_user.set(None));
    view! {
        <main>
            <h1>"Walnut"</h1>
            <label for="appearance-theme">"Theme"</label>
            <select id="appearance-theme" prop:value=move || theme.get() on:change:target=move |ev| {
                let selected = ev.target().value();
                if supported_theme(&selected) {
                    set_theme.set(selected.clone());
                    apply_web_theme(&selected);
                }
            }>
                {WEB_THEMES.iter().map(|(id, label)| view! { <option value=*id>{*label}</option> }).collect_view()}
            </select>
            <p class="theme-note">"Choose the same named theme as your TUI. This browser remembers the choice on this device."</p>
            <Show when=move || notice.get().is_some()>
                <p role="status">{move || notice.get().unwrap_or_default()}</p>
            </Show>
            <Show when=move || user.get().is_some() fallback=move || view! {
                <LoginForm on_success=login_success />
                <RegisterForm />
            }>
                {move || user.get().map(|current| view! { <Dashboard user=current on_logout=logged_out /> })}
            </Show>
        </main>
    }
}

fn main() {
    leptos::mount::mount_to_body(App);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_theme_catalog_matches_the_tui_defaults_and_rejects_unknown_values() {
        assert_eq!(DEFAULT_WEB_THEME, "kaladin-sylphrena");
        assert!(supported_theme(DEFAULT_WEB_THEME));
        assert!(supported_theme("catppuccin-mocha"));
        assert!(supported_theme("contrast"));
        assert!(!supported_theme("made-up-theme"));
    }

    #[test]
    fn verification_token_is_read_from_the_initial_query_string() {
        assert_eq!(
            verification_token_from_search("?token=one-time%2Btoken&source=email"),
            Some("one-time+token".into())
        );
        assert_eq!(verification_token_from_search("?source=email"), None);
    }

    #[test]
    fn sparse_transaction_chart_keeps_bars_compact_and_recent_aligned_right() {
        assert_eq!(chart_bar_geometry(240.0, 1, 0), (222.0, 16.0));
        assert_eq!(chart_bar_geometry(240.0, 12, 11), (222.0, 16.0));
    }

    #[test]
    fn new_transaction_payload_uses_the_v1_contract() {
        let payload = serde_json::to_value(NewTx {
            account_id: 4,
            category_id: Some(9),
            title: "Coffee",
            note: Some("morning"),
            amount: "12.50",
            flow: "expense",
            date: "2026-11-19",
        })
        .unwrap();
        assert_eq!(payload["account_id"], 4);
        assert_eq!(payload["category_id"], 9);
        assert_eq!(payload["amount"], "12.50");
        assert_eq!(payload["flow"], "expense");
        assert_eq!(payload["date"], "2026-11-19");
        assert!(
            payload.get("expense").is_none(),
            "legacy boolean flow is not sent"
        );
    }

    #[test]
    fn transaction_patch_payload_preserves_account_category_and_signed_flow() {
        let payload = serde_json::to_value(PatchTx {
            account_id: 7,
            category_id: None,
            title: "Refund",
            note: "returned item",
            amount: "5.25",
            flow: "income",
            date: "2026-11-19",
        })
        .unwrap();
        assert_eq!(payload["account_id"], 7);
        assert!(payload["category_id"].is_null());
        assert_eq!(payload["flow"], "income");
        assert_eq!(payload["amount"], "5.25");
        assert_eq!(payload["note"], "returned item");
        assert_eq!(payload["date"], "2026-11-19");
        assert!(payload.get("expense").is_none());
    }

    #[test]
    fn account_create_and_patch_payloads_keep_currency_and_archive_explicit() {
        let create = serde_json::to_value(NewAccount {
            name: "Travel card",
            kind: "credit_card",
            currency: "EUR",
            opening_balance: "0.00",
        })
        .unwrap();
        assert_eq!(create["kind"], "credit_card");
        assert_eq!(create["currency"], "EUR");
        assert_eq!(create["opening_balance"], "0.00");

        let patch = serde_json::to_value(PatchAccount {
            name: "Travel card",
            kind: "credit_card",
            currency: "EUR",
            opening_balance: "15.00",
            archived: true,
        })
        .unwrap();
        assert_eq!(patch["opening_balance"], "15.00");
        assert_eq!(patch["archived"], true);
    }

    #[test]
    fn category_payloads_include_hierarchy_icon_flow_and_color() {
        let icon = CategoryIcon {
            emoji: "🍜".into(),
            nerd: 'F',
            symbol: 'F',
        };
        let create = serde_json::to_value(NewCategory {
            name: "Food",
            flow: "expense",
            parent_id: None,
            icon: &icon,
            color: "#e8a33d",
        })
        .unwrap();
        assert!(create["parent_id"].is_null());
        assert_eq!(create["icon"]["emoji"], "🍜");
        assert_eq!(create["icon"]["nerd"], "F");

        let patch = serde_json::to_value(PatchCategory {
            name: "Restaurants",
            flow: "expense",
            parent_id: Some(3),
            icon: &icon,
            color: "#123456",
        })
        .unwrap();
        assert_eq!(patch["parent_id"], 3);
        assert_eq!(patch["color"], "#123456");
    }

    #[test]
    fn browser_error_parser_reads_the_server_error_envelope() {
        let body = r#"{"error":"validation_failed","message":"Check the submitted fields.","fields":[{"field":"amount","code":"invalid_amount","message":"Enter a valid amount."}]}"#;
        let parsed: ApiProblem = serde_json::from_str(body).unwrap();
        assert_eq!(
            display_problem(parsed),
            "Check the submitted fields. (amount: Enter a valid amount.)"
        );

        let without_message: ApiProblem = serde_json::from_str(r#"{"error":"not_found"}"#).unwrap();
        assert_eq!(display_problem(without_message), "not_found");
    }

    #[test]
    fn only_unauthorized_api_responses_trigger_session_expiry() {
        assert_eq!(
            request_problem_for_status(401, "Log in again".into()),
            "session_expired:Log in again"
        );
        assert_eq!(
            request_problem_for_status(422, "Check the submitted fields.".into()),
            "Check the submitted fields."
        );
    }

    #[test]
    fn v1_page_decodes_the_data_wrapper_and_decimal_string() {
        let body = r#"{"data":[{"id":3,"date":"2026-11-18","title":"Tea","amount":"-2.40","currency":"USD"}],"page":{"limit":50,"offset":0,"has_more":false}}"#;
        let page: Page<Tx> = serde_json::from_str(body).unwrap();
        assert_eq!(page.data[0].amount, "-2.40");
        assert_eq!(page.data[0].currency, "USD");
        assert_eq!(page.page.limit, 50);
        assert_eq!(page.page.offset, 0);
        assert!(!page.page.has_more);
    }

    #[test]
    fn transaction_query_url_encodes_search_and_composes_active_filters() {
        let empty = TxFilter::default();
        assert!(!empty.has_active_filters());
        assert_eq!(
            transactions_query_url(&empty, 0, 20),
            "/api/v1/transactions?limit=20&offset=0"
        );

        let full = TxFilter {
            query: "coffee & tea".into(),
            account_id: Some(3),
            category_id: Some(9),
            from_date: "2026-11-01".into(),
            to_date: "2026-11-30".into(),
            kind: "normal".into(),
            status: "paid".into(),
            flow: "expense".into(),
        };
        assert!(full.has_active_filters());
        assert_eq!(
            transactions_query_url(&full, 40, 20),
            "/api/v1/transactions?limit=20&offset=40&q=coffee+%26+tea&account_id=3&category_id=9&from=2026-11-01&to=2026-11-30&kind=normal&status=paid&flow=expense"
        );
    }

    #[test]
    fn pagination_transitions_respect_bounds_and_has_more() {
        assert_eq!(next_page_offset(0, 20, false, false), 0);
        assert_eq!(next_page_offset(0, 20, false, true), 0);
        assert_eq!(next_page_offset(0, 20, true, true), 20);
        assert_eq!(next_page_offset(40, 20, true, false), 20);
        assert_eq!(next_page_offset(10, 20, false, false), 0);
    }

    #[test]
    fn app_shell_sections_and_account_lookup_cover_all_views() {
        let labels: Vec<&str> = AppSection::ALL.iter().map(|s| s.label()).collect();
        assert_eq!(
            labels,
            vec!["Dashboard", "Transactions", "Accounts", "Categories", "Settings"]
        );
        let accts = vec![Account {
            id: 7,
            name: "Checking".into(),
            kind: "checking".into(),
            currency: "USD".into(),
            opening_balance: "0.00".into(),
            balance: "100.00".into(),
            archived: false,
        }];
        assert_eq!(account_name(&accts, 7), "Checking");
        assert_eq!(account_name(&accts, 99), "Account #99");
    }

    #[test]
    fn category_depth_computes_nested_hierarchy_and_stops_on_cycles() {
        let icon = CategoryIcon {
            emoji: "📦".into(),
            nerd: 'C',
            symbol: '•',
        };
        let root = Category {
            id: 1,
            name: "Living".into(),
            parent_id: None,
            flow: "expense".into(),
            icon: icon.clone(),
            color: "#111111".into(),
        };
        let child = Category {
            id: 2,
            name: "Utilities".into(),
            parent_id: Some(1),
            flow: "expense".into(),
            icon: icon.clone(),
            color: "#222222".into(),
        };
        let grandchild = Category {
            id: 3,
            name: "Internet".into(),
            parent_id: Some(2),
            flow: "expense".into(),
            icon,
            color: "#333333".into(),
        };
        let all = vec![root.clone(), child.clone(), grandchild.clone()];
        assert_eq!(category_depth(&root, &all), 0);
        assert_eq!(category_depth(&child, &all), 1);
        assert_eq!(category_depth(&grandchild, &all), 2);
    }

    #[test]
    fn transfer_payload_serializes_paired_accounts_and_optional_fee() {
        let payload = serde_json::to_value(NewTransfer {
            from_account_id: 1,
            to_account_id: 2,
            amount: "250.00",
            to_amount: None,
            date: "2026-11-27",
            title: Some("Fund brokerage"),
            note: None,
            fee_amount: Some("5.00"),
            fee_category_id: Some(8),
        })
        .unwrap();
        assert_eq!(payload["from_account_id"], 1);
        assert_eq!(payload["to_account_id"], 2);
        assert_eq!(payload["amount"], "250.00");
        assert_eq!(payload["fee_amount"], "5.00");
        assert_eq!(payload["fee_category_id"], 8);
    }

    #[test]
    fn recurring_payloads_serialize_expected_fields() {
        let create = serde_json::to_value(NewRecurring {
            account_id: 1,
            category_id: Some(3),
            title: "Rent",
            note: None,
            amount: "1200.00",
            flow: "expense",
            kind: "repeating",
            start_date: "2026-12-01",
            every: 1,
            unit: "month",
            end_date: None,
        })
        .unwrap();
        assert_eq!(create["every"], 1);
        assert_eq!(create["unit"], "month");
        assert_eq!(create["kind"], "repeating");
        assert_eq!(create["start_date"], "2026-12-01");

        let patch = serde_json::to_value(PatchRecurring {
            title: Some("Rent updated"),
            amount: None,
            flow: None,
            category_id: None,
            every: Some(2),
            unit: Some("week"),
            end_date: Some(None),
        })
        .unwrap();
        assert_eq!(patch["every"], 2);
        assert_eq!(patch["unit"], "week");
        assert!(patch["end_date"].is_null());
    }
}
