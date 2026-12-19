use super::{Session, NEXT_ID};
use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};
use std::{
    sync::{atomic::Ordering, Arc},
    time::Duration,
};
use tauri::Emitter;
use tokio::sync::oneshot;

type ApiError = (StatusCode, &'static str);
type Shared = State<Arc<Session>>;

fn authorized(session: &Session, headers: &HeaderMap) -> Result<(), ApiError> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "));
    if !session.active.load(Ordering::Acquire) || token != Some(session.token.as_str()) {
        return Err((
            StatusCode::UNAUTHORIZED,
            "Scannez le QR code affiché dans LumaSync sur le PC.",
        ));
    }
    Ok(())
}

pub(super) async fn page(State(s): Shared) -> Response {
    static_asset(&s, "index.html")
}

pub(super) async fn asset(State(s): Shared, Path(file): Path<String>) -> Response {
    if !file.starts_with("index-")
        || !file
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        || !(file.ends_with(".js") || file.ends_with(".css"))
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    static_asset(&s, &format!("assets/{file}"))
}

fn static_asset(session: &Session, path: &str) -> Response {
    let Some(asset) = session.app.asset_resolver().get(path.to_owned()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    ([(header::CONTENT_TYPE, asset.mime_type), (header::REFERRER_POLICY,"no-referrer".into()),
      (header::X_CONTENT_TYPE_OPTIONS,"nosniff".into()),
      (header::CONTENT_SECURITY_POLICY,"default-src 'self'; style-src 'self' 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'".into())],asset.bytes).into_response()
}

pub(super) async fn snapshot(State(s): Shared, headers: HeaderMap) -> Result<Response, ApiError> {
    authorized(&s, &headers)?;
    let state = s.snapshot.lock().unwrap().clone();
    if state.is_null() {
        return Err((StatusCode::SERVICE_UNAVAILABLE, "Connexion à LumaSync…"));
    }
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(state)).into_response())
}

pub(super) async fn action(
    State(s): Shared,
    headers: HeaderMap,
    Json(command): Json<Value>,
) -> Result<Response, ApiError> {
    authorized(&s, &headers)?;
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = oneshot::channel();
    {
        let mut pending = s.pending.lock().unwrap();
        if pending.is_some() {
            return Err((StatusCode::CONFLICT, "Une commande est déjà en cours."));
        }
        *pending = Some((id, tx));
    }
    let result = if s
        .app
        .emit_to(
            "main",
            "mobile-command",
            json!({ "id":id, "command":command }),
        )
        .is_ok()
    {
        tokio::time::timeout(Duration::from_secs(50), rx)
            .await
            .ok()
            .and_then(Result::ok)
    } else {
        None
    };
    let mut pending = s.pending.lock().unwrap();
    if pending.as_ref().is_some_and(|(key, _)| *key == id) {
        pending.take();
    }
    match result {
        Some(Ok(())) => Ok(StatusCode::NO_CONTENT.into_response()),
        Some(Err(message)) => Ok((StatusCode::BAD_REQUEST, message).into_response()),
        None => Err((
            StatusCode::SERVICE_UNAVAILABLE,
            "Le PC n’a pas confirmé la commande.",
        )),
    }
}
