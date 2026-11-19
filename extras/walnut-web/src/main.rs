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
    currency: String,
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
    let resp = Request::get("/api/v1/accounts")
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
