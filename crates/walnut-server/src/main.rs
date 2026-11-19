use std::path::PathBuf;
use std::sync::Arc;

use walnut_server::mailer::LogMailer;
use walnut_server::{ServerConfig, build_state, router, system_clock};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())).init();
    let data_dir = PathBuf::from(std::env::var("WALNUT_DATA").unwrap_or_else(|_| "./data".into()));
    let addr = std::env::var("WALNUT_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());
    let config = ServerConfig {
        base_url: std::env::var("WALNUT_BASE_URL").unwrap_or_else(|_| format!("http://{addr}")),
        secure_cookies: std::env::var("WALNUT_SECURE_COOKIES").map(|v| v == "1").unwrap_or(false),
        fast_hashing: false,
    };
    let state = build_state(data_dir, Arc::new(LogMailer), config, system_clock()).expect("start-up failed");
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("cannot bind address");
    tracing::info!("walnut-server listening on http://{addr}");
    axum::serve(listener, router(state)).with_graceful_shutdown(shutdown()).await.expect("server error");
}

async fn shutdown() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutting down");
}
