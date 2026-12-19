mod routes;
use axum::{
    extract::DefaultBodyLimit,
    routing::{get, post},
    Router,
};
use serde_json::Value;
use std::{
    net::{IpAddr, Ipv4Addr, UdpSocket},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
};
use tauri::{AppHandle, State};
use tokio::{net::TcpListener, sync::oneshot};

const PORT: u16 = 34286;
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
type Reply = (u64, oneshot::Sender<Result<(), String>>);

struct Session {
    app: AppHandle,
    token: String,
    url: String,
    active: AtomicBool,
    snapshot: Mutex<Value>,
    pending: Mutex<Option<Reply>>,
}

struct Server {
    session: Arc<Session>,
    task: tauri::async_runtime::JoinHandle<()>,
}

#[derive(Default)]
pub struct Mobile(tokio::sync::Mutex<Option<Server>>);

fn lan_ip() -> Result<Ipv4Addr, String> {
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    // UDP connect selects the local route without transmitting a packet.
    socket.connect("192.0.2.1:9").map_err(|e| e.to_string())?;
    match socket.local_addr().map_err(|e| e.to_string())?.ip() {
        IpAddr::V4(ip) if ip.is_private() || ip.is_link_local() => Ok(ip),
        _ => Err("Connectez le PC au réseau local de votre téléphone.".into()),
    }
}

#[tauri::command]
pub async fn mobile_enable(
    app: AppHandle,
    state: State<'_, Mobile>,
    token: String,
) -> Result<String, String> {
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Clé de télécommande invalide.".into());
    }
    let mut server = state.0.lock().await;
    if let Some(server) = server.as_ref() {
        return Ok(server.session.url.clone());
    }
    let address = (lan_ip()?, PORT);
    let listener = TcpListener::bind(address)
        .await
        .map_err(|e| format!("Ouverture de la télécommande impossible : {e}"))?;
    let url = format!("http://{}:{PORT}/mobile", address.0);
    let session = Arc::new(Session {
        app,
        token,
        url: url.clone(),
        active: true.into(),
        snapshot: Mutex::default(),
        pending: Mutex::default(),
    });
    let router = Router::new()
        .route("/mobile", get(routes::page))
        .route("/assets/{file}", get(routes::asset))
        .route("/api/state", get(routes::snapshot))
        .route("/api/action", post(routes::action))
        .layer(DefaultBodyLimit::max(2048))
        .with_state(session.clone());
    let task = tauri::async_runtime::spawn(async move {
        if axum::serve(listener, router).await.is_err() {
            crate::diagnostics::error("mobile.server", "Le serveur de télécommande s’est arrêté.");
        }
    });
    *server = Some(Server { session, task });
    Ok(url)
}

#[tauri::command]
pub async fn mobile_disable(state: State<'_, Mobile>) -> Result<(), String> {
    if let Some(server) = state.0.lock().await.take() {
        server.session.active.store(false, Ordering::Release);
        server.session.pending.lock().unwrap().take();
        server.task.abort();
        let _ = server.task.await;
    }
    Ok(())
}

#[tauri::command]
pub async fn mobile_publish(state: State<'_, Mobile>, snapshot: Value) -> Result<(), String> {
    if let Some(server) = state.0.lock().await.as_ref() {
        *server.session.snapshot.lock().unwrap() = snapshot;
    }
    Ok(())
}

#[tauri::command]
pub async fn mobile_reply(
    state: State<'_, Mobile>,
    id: u64,
    error: Option<String>,
) -> Result<(), String> {
    if let Some(server) = state.0.lock().await.as_ref() {
        let mut pending = server.session.pending.lock().unwrap();
        if pending.as_ref().is_some_and(|(key, _)| *key == id) {
            if let Some((_, reply)) = pending.take() {
                let _ = reply.send(error.map_or(Ok(()), Err));
            }
        }
    }
    Ok(())
}
