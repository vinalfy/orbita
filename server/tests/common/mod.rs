#![allow(dead_code)]

use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use starlord_server::{router, AppState};

pub const COUNSELING_MARKERS: [&str; 5] = [
    "kesulitan berkonsentrasi",
    "kecemasan menjelang ujian",
    "teknik relaksasi",
    "Siswa bercerita",
    "cemas menjelang ujian",
];

pub fn app_with(state: Arc<AppState>) -> Router {
    router(state)
}

pub async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, String) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let req = match body {
        Some(v) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    send_request(app, req).await
}

pub async fn send_raw_json(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    raw_body: &str,
) -> (StatusCode, String) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    send_request(app, builder.body(Body::from(raw_body.to_string())).unwrap()).await
}

async fn send_request(app: &Router, req: Request<Body>) -> (StatusCode, String) {
    let (status, _headers, body) = send_full_request(app, req).await;
    (status, body)
}

/// Seperti `send`, tetapi juga mengembalikan header respons (untuk Retry-After).
pub async fn send_with_headers(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, axum::http::HeaderMap, String) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let req = match body {
        Some(v) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    send_full_request(app, req).await
}

async fn send_full_request(
    app: &Router,
    req: Request<Body>,
) -> (StatusCode, axum::http::HeaderMap, String) {
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        headers,
        String::from_utf8_lossy(&bytes).to_string(),
    )
}

pub async fn login_value(app: &Router, username: &str, pin: &str) -> Value {
    let (status, body) = send(
        app,
        Method::POST,
        "/api/login",
        None,
        Some(json!({ "username": username, "pin": pin })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "login {username} gagal: {body}");
    serde_json::from_str(&body).unwrap()
}

pub async fn login(app: &Router, username: &str, pin: &str) -> String {
    login_value(app, username, pin)
        .await
        .get("token")
        .and_then(|v| v.as_str())
        .unwrap()
        .to_string()
}

/// Login lalu ganti PIN (untuk akun yang wajib ganti PIN seperti budi).
pub async fn login_settled(app: &Router, username: &str, pin: &str, new_pin: &str) -> String {
    let v = login_value(app, username, pin).await;
    let token = v["token"].as_str().unwrap().to_string();
    if v["must_change_pin"].as_bool().unwrap_or(false) {
        let (status, body) = send(
            app,
            Method::POST,
            "/api/change-pin",
            Some(&token),
            Some(json!({ "pin_baru": new_pin })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "ganti PIN {username} gagal: {body}");
    }
    token
}

pub fn json(body: &str) -> Value {
    serde_json::from_str(body).unwrap_or_else(|e| panic!("bukan JSON ({e}): {body}"))
}

pub fn assert_no_counseling(body: &str) {
    for marker in COUNSELING_MARKERS {
        assert!(!body.contains(marker), "bocor konten konseling: {marker}");
    }
}
