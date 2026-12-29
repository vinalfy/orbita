//! Handler HTTP Orbit Agent: mulai run, status, setujui, edit, tolak.
//! Semua endpoint wajib Bearer token, kena rate limit agen, dan 503 bila env AI kosong.

use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::limit::ClientIp;
use crate::{agent_ai, limit, store, ApiError, ApiResult, AppState};

#[derive(Debug, Default, Deserialize)]
pub struct AgentMulaiReq {
    #[serde(default)]
    pub perintah: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct AgentEditReq {
    #[serde(default)]
    pub argumen: Value,
    #[serde(default)]
    pub alasan: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct AgentTolakReq {
    #[serde(default)]
    pub alasan: String,
}

fn cek_limit(state: &AppState, session: &crate::auth::Session, ip: Option<std::net::IpAddr>) -> ApiResult<()> {
    match state.limiter.cek_agent(session, ip) {
        Ok(()) => Ok(()),
        Err(retry) => Err(ApiError::too_many_requests(
            "Terlalu banyak permintaan. Coba lagi nanti.",
            retry,
        )),
    }
}

pub(crate) async fn mulai(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ClientIp(ip): ClientIp,
    body: Result<Json<AgentMulaiReq>, JsonRejection>,
) -> ApiResult<Json<Value>> {
    let (_, session) = store::require_active(&state, &headers)?;
    cek_limit(&state, &session, ip)?;
    let body = store::json_body(body)?;
    let perintah = body.perintah.trim().to_string();
    limit::validasi_perintah(&perintah).map_err(ApiError::bad_request)?;
    let res = agent_ai::mulai(&state, &session, &perintah).await?;
    Ok(Json(res))
}

pub(crate) async fn status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ClientIp(ip): ClientIp,
    Path(run_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let (_, session) = store::require_active(&state, &headers)?;
    cek_limit(&state, &session, ip)?;
    let res = agent_ai::status(&state, &session, &run_id)?;
    Ok(Json(res))
}

pub(crate) async fn setujui(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ClientIp(ip): ClientIp,
    Path((run_id, step_id)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let (_, session) = store::require_active(&state, &headers)?;
    cek_limit(&state, &session, ip)?;
    let res = agent_ai::setujui(&state, &session, &run_id, &step_id)?;
    Ok(Json(res))
}

pub(crate) async fn edit(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ClientIp(ip): ClientIp,
    Path((run_id, step_id)): Path<(String, String)>,
    body: Result<Json<AgentEditReq>, JsonRejection>,
) -> ApiResult<Json<Value>> {
    let (_, session) = store::require_active(&state, &headers)?;
    cek_limit(&state, &session, ip)?;
    let body = store::json_body(body)?;
    let res = agent_ai::edit(
        &state,
        &session,
        &run_id,
        &step_id,
        &body.argumen,
        &body.alasan,
    )?;
    Ok(Json(res))
}

pub(crate) async fn tolak(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ClientIp(ip): ClientIp,
    Path((run_id, step_id)): Path<(String, String)>,
    body: Result<Json<AgentTolakReq>, JsonRejection>,
) -> ApiResult<Json<Value>> {
    let (_, session) = store::require_active(&state, &headers)?;
    cek_limit(&state, &session, ip)?;
    let body = store::json_body(body)?;
    let res = agent_ai::tolak(&state, &session, &run_id, &step_id, &body.alasan)?;
    Ok(Json(res))
}

#[allow(dead_code)]
fn _json_kosong() -> Value {
    json!({})
}
