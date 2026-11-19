//! Walnut in the browser: Rust compiled to WebAssembly, with Leptos 0.8 and plain CSS (no JavaScript written).
use gloo_net::http::Request;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};

// ANCHOR: api
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Tx {
    pub id: i64,
    pub date: String,
    pub title: String,
    pub amount: String,
    pub currency: String,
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

#[derive(Deserialize)]
struct ApiProblem {
    message: Option<String>,
    error: String,
}

fn display_problem(problem: ApiProblem) -> String {
    problem.message.unwrap_or(problem.error)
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

async fn load_transactions() -> Result<Vec<Tx>, String> {
    let resp = Request::get("/api/v1/transactions?limit=100")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        resp.json::<Page<Tx>>()
            .await
            .map(|p| p.data)
            .map_err(|e| e.to_string())
    } else {
        let status = resp.status();
        Err(request_problem_for_status(status, problem(resp).await))
    }
}

async fn add_tx(
    account_id: i64,
    title: &str,
    amount: &str,
    date: &str,
    flow: &str,
) -> Result<(), String> {
    let resp = Request::post("/api/v1/transactions")
        .json(&NewTx {
            account_id,
            category_id: None,
            title,
            note: None,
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
        Err(problem(resp).await)
    }
}
// ANCHOR_END: api

// ANCHOR: login_view
#[component]
fn LoginForm(on_success: Callback<()>) -> impl IntoView {
    let (email, set_email) = signal(String::new());
    let (password, set_password) = signal(String::new());
    let (code, set_code) = signal(String::new());
    let (error, set_error) = signal(None::<String>);

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default(); // stay on the page: we talk to the API ourselves
        spawn_local(async move {
            let code = code.get_untracked();
            let code = (!code.trim().is_empty()).then_some(code);
            match login(
                &email.get_untracked(),
                &password.get_untracked(),
                code.as_deref(),
            )
            .await
            {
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
                <button type="submit">"Log in"</button>
            </form>
            <Show when=move || error.get().is_some()>
                <p class="error">{move || error.get().unwrap_or_default()}</p>
            </Show>
        </section>
    }
}
// ANCHOR_END: login_view

#[component]
fn RegisterForm() -> impl IntoView {
    let (email, set_email) = signal(String::new());
    let (password, set_password) = signal(String::new());
    let (message, set_message) = signal(None::<String>);
    let (error, set_error) = signal(None::<String>);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        spawn_local(async move {
            match register(&email.get_untracked(), &password.get_untracked()).await {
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
                <button type="submit">"Register"</button>
            </form>
            <Show when=move || message.get().is_some()>
                <p role="status">{move || message.get().unwrap_or_default()}</p>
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
    let slot = w / values.len().max(1) as f64;
    let bars = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let height = v.abs() / max * (mid - 4.0);
            let (y, class) = if *v < 0.0 { (mid, "bar-neg") } else { (mid - height, "bar-pos") };
            view! { <rect class=class x=i as f64 * slot + 2.0 y=y width=slot - 4.0 height=height /> }
        })
        .collect_view();
    view! {
        <svg viewBox=format!("0 0 {w} {h}") role="img" aria-label="Recent transactions: income above the line, spending below">
            <line x1="0" x2=w y1=mid y2=mid stroke="currentColor" opacity="0.3" />
            {bars}
        </svg>
    }
}
// ANCHOR_END: chart

#[component]
fn AccountsPanel(on_change: Callback<()>) -> impl IntoView {
    let (items, set_items) = signal(Vec::<Account>::new());
    let (error, set_error) = signal(None::<String>);
    let (editing, set_editing) = signal(None::<i64>);
    let (archived, set_archived) = signal(false);
    let (name, set_name) = signal(String::new());
    let (kind, set_kind) = signal("cash".to_owned());
    let (currency, set_currency) = signal("USD".to_owned());
    let (opening, set_opening) = signal("0.00".to_owned());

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
        spawn_local(async move {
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
            match result {
                Ok(()) => {
                    set_editing.set(None);
                    set_archived.set(false);
                    set_name.set(String::new());
                    set_kind.set("cash".into());
                    set_currency.set("USD".into());
                    set_opening.set("0.00".into());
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
            <ul>
                <For each=move || items.get() key=|a| a.id let:account>
                    <li>
                        <span>{account.name.clone()} " · " {account.kind.clone()} " · " {account.currency.clone()} " · " {account.balance.clone()}</span>
                        <span>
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
                        </span>
                    </li>
                </For>
            </ul>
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
                <button type="submit">{move || if editing.get().is_some() { "Save account" } else { "Create account" }}</button>
                <Show when=move || editing.get().is_some()>
                    <button type="button" on:click=move |_| set_editing.set(None)>"Cancel edit"</button>
                </Show>
            </form>
            <Show when=move || error.get().is_some()>
                <p class="error" role="alert">{move || error.get().unwrap_or_default()}</p>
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
    let (error, set_error) = signal(None::<String>);
    let (editing, set_editing) = signal(None::<i64>);
    let (name, set_name) = signal(String::new());
    let (flow, set_flow) = signal("expense".to_owned());
    let (parent, set_parent) = signal(None::<i64>);
    let (emoji, set_emoji) = signal("📦".to_owned());
    let (nerd, set_nerd) = signal("C".to_owned());
    let (symbol, set_symbol) = signal("•".to_owned());
    let (color, set_color) = signal("#e8a33d".to_owned());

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
        spawn_local(async move {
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
            match result {
                Ok(()) => {
                    set_editing.set(None);
                    set_name.set(String::new());
                    set_parent.set(None);
                    reload();
                }
                Err(problem) => set_error.set(Some(problem)),
            }
        });
    };

    view! {
        <section>
            <h2>"Categories"</h2>
            <ul>
                <For each=move || items.get() key=|category| category.id let:category>
                    <li>
                        <span>{"  ".repeat(category_depth(&category, &items.get()))}{category.icon.emoji.clone()} " " {category.name.clone()} " · " {category.flow.clone()}</span>
                        <button type="button" on:click={
                            let selected = category.clone();
                            move |_| {
                                set_editing.set(Some(selected.id));
                                set_name.set(selected.name.clone());
                                set_flow.set(selected.flow.clone());
                                set_parent.set(selected.parent_id);
                                set_emoji.set(selected.icon.emoji.clone());
                                set_nerd.set(selected.icon.nerd.to_string());
                                set_symbol.set(selected.icon.symbol.to_string());
                                set_color.set(selected.color.clone());
                            }
                        }>{"Edit"}</button>
                    </li>
                </For>
            </ul>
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
                <button type="submit">{move || if editing.get().is_some() { "Save category" } else { "Create category" }}</button>
                <Show when=move || editing.get().is_some()>
                    <button type="button" on:click=move |_| set_editing.set(None)>"Cancel edit"</button>
                </Show>
            </form>
            <Show when=move || error.get().is_some()>
                <p class="error" role="alert">{move || error.get().unwrap_or_default()}</p>
            </Show>
        </section>
    }
}

#[component]
fn Dashboard(user: Me, on_logout: Callback<()>) -> impl IntoView {
    let (txs, set_txs) = signal(Vec::<Tx>::new());
    let (account_list, set_account_list) = signal(Vec::<Account>::new());
    let (account_id, set_account_id) = signal(0_i64);
    let (error, set_error) = signal(None::<String>);
    let (title, set_title) = signal(String::new());
    let (amount, set_amount) = signal(String::new());
    let (date, set_date) = signal(String::new());
    let (totp_secret, set_totp_secret) = signal(None::<String>);
    let (totp_uri, set_totp_uri) = signal(None::<String>);
    let (totp_code, set_totp_code) = signal(String::new());
    let expire_session = on_logout.clone();
    let expire_on_create = on_logout.clone();

    let reload = move || {
        spawn_local(async move {
            match (accounts().await, load_transactions().await) {
                (Ok(available), Ok(list)) => {
                    if account_id.get_untracked() == 0 {
                        if let Some(first) = available.first() {
                            set_account_id.set(first.id);
                        }
                    }
                    set_account_list.set(available);
                    set_error.set(None);
                    set_txs.set(list);
                }
                (Err(problem), _) | (_, Err(problem)) => {
                    if problem.starts_with("session_expired:") {
                        expire_session.run(());
                    } else {
                        set_error.set(Some(problem));
                    }
                }
            }
        });
    };
    reload(); // load once when the dashboard appears

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        spawn_local(async move {
            match add_tx(
                account_id.get_untracked(),
                &title.get_untracked(),
                &amount.get_untracked(),
                &date.get_untracked(),
                "expense",
            )
            .await
            {
                Ok(()) => reload(),
                Err(message) if message.starts_with("session_expired:") => expire_on_create.run(()),
                Err(message) => set_error.set(Some(message)),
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

    view! {
        <section class="toolbar">
            <span>{user.email.clone()}</span>
            <button type="button" on:click=sign_out>"Log out"</button>
        </section>
        <section>
            <h2>"Recent activity"</h2>
            {move || txs.get().is_empty().then(|| view! { <p>"No transactions yet."</p> })}
            {move || view! { <Bars txs=txs.get() /> }}
            <ul>
                <For each=move || txs.get() key=|t| t.id let:t>
                    <li>
                        <span>{t.date.clone()} " · " {t.title.clone()}</span>
                        <span class=if t.amount.starts_with('-') { "neg" } else { "pos" }>{t.amount.clone()} " " {t.currency.clone()}</span>
                    </li>
                </For>
            </ul>
        </section>
        <section>
            <h2>"Add an expense"</h2>
            <form on:submit=submit>
                <label for="tx-account">"Account"</label>
                <select id="tx-account" required on:change:target=move |ev| {
                    if let Ok(id) = ev.target().value().parse::<i64>() { set_account_id.set(id); }
                }>
                    <For each=move || account_list.get() key=|a| a.id let:a>
                        <option value=a.id selected=move || account_id.get() == a.id>{format!("{} ({})", a.name, a.currency)}</option>
                    </For>
                </select>
                <label for="tx-title">"Title"</label>
                <input id="tx-title" required on:input:target=move |ev| set_title.set(ev.target().value()) />
                <label for="tx-amount">"Amount"</label>
                <input id="tx-amount" required inputmode="decimal" placeholder="12.50" on:input:target=move |ev| set_amount.set(ev.target().value()) />
                <label for="tx-date">"Date"</label>
                <input id="tx-date" type="date" required on:input:target=move |ev| set_date.set(ev.target().value()) />
                <button type="submit">"Add"</button>
            </form>
        </section>
        <Show when=move || !user.totp_enabled>
            <section>
                <h2>"Two-factor authentication"</h2>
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
            </section>
        </Show>
        <Show when=move || error.get().is_some()>
            <p class="error" role="alert">{move || error.get().unwrap_or_default()}</p>
        </Show>
        <AccountsPanel on_change=refresh_accounts />
        <CategoriesPanel />
    }
}

#[component]
fn App() -> impl IntoView {
    let (user, set_user) = signal(None::<Me>);
    let (notice, set_notice) = signal(None::<String>);
    let verification_token = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .and_then(|search| web_sys::UrlSearchParams::new_with_str(&search).ok())
        .and_then(|params| params.get("token"));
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
        assert_eq!(display_problem(parsed), "Check the submitted fields.");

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
    }
}
