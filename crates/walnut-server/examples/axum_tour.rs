//! axum in one file: routing, extractors, shared state and JSON, exercised without opening a port.
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{Request, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use http_body_util::BodyExt;
use serde::{Deserialize, Serialize};
use tower::ServiceExt;

// ANCHOR: tour
#[derive(Clone, Default)]
struct Shared {
    hits: Arc<AtomicU32>,
}

#[derive(Deserialize)]
struct Search {
    q: String,
    limit: Option<u32>,
}

#[derive(Deserialize)]
struct NewNote {
    title: String,
}

#[derive(Serialize)]
struct Note {
    id: u32,
    title: String,
}

// Each argument is an *extractor*: axum builds it from the request, or answers 4xx itself.
async fn hello() -> &'static str {
    "hello"
}
async fn by_id(Path(id): Path<u32>) -> String {
    format!("note {id}")
}
async fn search(Query(s): Query<Search>) -> String {
    format!("searching {:?} (limit {})", s.q, s.limit.unwrap_or(10))
}
async fn create(State(st): State<Shared>, Json(body): Json<NewNote>) -> (StatusCode, Json<Note>) {
    let id = st.hits.fetch_add(1, Ordering::SeqCst) + 1;
    (StatusCode::CREATED, Json(Note { id, title: body.title }))
}

fn app() -> Router {
    Router::new()
        .route("/", get(hello))
        .route("/notes/{id}", get(by_id))
        .route("/search", get(search))
        .route("/notes", post(create))
        .with_state(Shared::default())
}
// ANCHOR_END: tour

async fn show(app: &Router, method: &str, uri: &str, body: Option<&str>) {
    let mut req = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(b) => {
            req = req.header("content-type", "application/json");
            Body::from(b.to_string())
        }
        None => Body::empty(),
    };
    let resp = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = resp.status().as_u16();
    let text = String::from_utf8_lossy(&resp.into_body().collect().await.unwrap().to_bytes()).to_string();
    println!("{method:<6} {uri:<26} -> {status} {}", text.chars().take(70).collect::<String>());
}

#[tokio::main]
async fn main() {
    let app = app();
    show(&app, "GET", "/", None).await;
    show(&app, "GET", "/notes/7", None).await;
    show(&app, "GET", "/notes/seven", None).await;
    show(&app, "GET", "/search?q=coffee&limit=3", None).await;
    show(&app, "GET", "/search", None).await;
    show(&app, "POST", "/notes", Some(r#"{"title":"Buy beans"}"#)).await;
    show(&app, "POST", "/notes", Some(r#"{"title":42}"#)).await;
    show(&app, "GET", "/nowhere", None).await;
    show(&app, "DELETE", "/", None).await;
}
