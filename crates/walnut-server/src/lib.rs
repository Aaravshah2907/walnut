//! Walnut web API: axum routes over the same `walnut-core` and `walnut-sqlite` as the terminal app.

pub mod auth;
pub mod error;
pub mod mailer;
pub mod routes;
pub mod store;
pub mod totp;

use std::path::PathBuf;
use std::sync::Arc;

use walnut_core::repo::Repository;
use walnut_core::sample::seed_starter_categories;
use walnut_core::model::{AccountKind, NewAccount};
use walnut_core::{Currency, Money};
use walnut_sqlite::SqliteRepo;

use crate::error::ApiError;
use crate::mailer::Mailer;
use crate::store::AuthStore;

// ANCHOR: state
#[derive(Clone)]
pub struct ServerConfig {
    /// Public address of the site, used to build links in emails.
    pub base_url: String,
    /// Set the cookie `Secure` flag (must be true behind HTTPS in production).
    pub secure_cookies: bool,
    /// Tiny Argon2 parameters. For tests only.
    pub fast_hashing: bool,
}

pub struct AppState {
    pub store: AuthStore,
    pub data_dir: PathBuf,
    pub mailer: Arc<dyn Mailer>,
    pub config: ServerConfig,
    /// Seconds since 1970. A field, not a call to `SystemTime::now()`, so tests control time.
    pub clock: Arc<dyn Fn() -> i64 + Send + Sync>,
    /// A real hash of a random password, verified against when the email is unknown.
    pub dummy_hash: String,
}

impl AppState {
    pub fn now(&self) -> i64 {
        (self.clock)()
    }

    /// Open (creating on first use) the private database of one user.
    pub fn user_repo(&self, user_id: i64) -> Result<SqliteRepo, ApiError> {
        let path = self.data_dir.join(format!("user-{user_id}.db"));
        let mut repo = SqliteRepo::open(&path)?;
        if repo.accounts()?.is_empty() {
            repo.add_account(NewAccount {
                name: "Cash".into(),
                kind: AccountKind::Cash,
                currency: Currency::USD,
                opening_balance: Money::from_minor(0, Currency::USD),
                archived: false,
            })?;
            seed_starter_categories(&mut repo)?;
        }
        Ok(repo)
    }
}
// ANCHOR_END: state

pub fn system_clock() -> Arc<dyn Fn() -> i64 + Send + Sync> {
    Arc::new(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0))
}

pub fn build_state(data_dir: PathBuf, mailer: Arc<dyn Mailer>, config: ServerConfig, clock: Arc<dyn Fn() -> i64 + Send + Sync>) -> Result<Arc<AppState>, ApiError> {
    std::fs::create_dir_all(&data_dir).map_err(|e| ApiError::Internal(e.to_string()))?;
    let store = AuthStore::open(&data_dir.join("auth.db"))?;
    let dummy_hash = auth::hash_password(&auth::new_token(), config.fast_hashing);
    Ok(Arc::new(AppState { store, data_dir, mailer, config, clock, dummy_hash }))
}

pub use routes::router;
