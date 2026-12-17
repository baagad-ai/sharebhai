//! HTTP routes, the two WebSockets and the PC-only guard.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::Router;
use axum::body::Body;
use axum::extract::connect_info::ConnectInfo;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use serde::Deserialize;
use serde_json::json;
use tokio::net::TcpListener;
use tokio::sync::broadcast::error::RecvError;

use crate::clipboard;
use crate::core::{ClipState, Core, CoreError, Device, Event, LanConn, SettingsUpdate};

type Shared = Arc<Core>;

const WS_MAX_BYTES: usize = 8 * 1024 * 1024;
const AUTH_TIMEOUT: Duration = Duration::from_secs(10);
const NETWORK_RECHECK: Duration = Duration::from_secs(10);

pub struct ApiError(StatusCode, &'static str);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, self.1).into_response()
    }
}

impl From<CoreError> for ApiError {
    fn from(e: CoreError) -> Self {
        match e {
            CoreError::BadToken(r) => ApiError(StatusCode::UNAUTHORIZED, r),
            CoreError::TooManyPending => ApiError(
                StatusCode::TOO_MANY_REQUESTS,
                "Too many waiting requests. Ask the PC owner to answer them first.",
            ),
            CoreError::Empty => ApiError(
                StatusCode::BAD_REQUEST,
                "Text is empty. Type some text first.",
            ),
            CoreError::TooLarge => ApiError(
                StatusCode::PAYLOAD_TOO_LARGE,
                "Text is over 1 MB. Shorten it, or send it as a file.",
            ),
            CoreError::NotFound => ApiError(
                StatusCode::NOT_FOUND,
                "That item is gone. It may have been cleared. Send it again from the strip.",
            ),
            CoreError::BadName => ApiError(
                StatusCode::BAD_REQUEST,
                "That name is empty. Type a name of up to 64 characters, then save.",
            ),
            CoreError::Conflict(r) => ApiError(StatusCode::CONFLICT, r),
            CoreError::FileTooLarge => ApiError(
                StatusCode::PAYLOAD_TOO_LARGE,
                "That file is over the size limit set on the PC. Send a smaller file, or raise the limit in sharebhai Settings on the PC.",
            ),
            CoreError::NoSpace => ApiError(
                StatusCode::INSUFFICIENT_STORAGE,
                "There is not enough free space on the PC. Free some disk space on the PC, then send again.",
            ),
            CoreError::Storage => ApiError(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not save to the history file. Free some disk space on the PC, then quit sharebhai from the tray and open it again.",
            ),
        }
    }
}

type ApiResult<T> = Result<T, ApiError>;

#[derive(rust_embed::RustEmbed)]
#[folder = "web/dist"]
struct Dist;

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "glb" => "model/gltf-binary",
        "png" => "image/png",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

/// Serve one embedded file. Pages are never cached; hashed assets are immutable.
fn embedded(path: &str) -> Response {
    let Some(file) = Dist::get(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let cache = if path.ends_with(".html") || path == "sw.js" || path.ends_with(".webmanifest") {
        "no-cache"
    } else if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        // Fixed names (icons): not safe to cache forever.
        "public, max-age=3600"
    };
    (
        [
            (header::CONTENT_TYPE, content_type(path)),
            (header::CACHE_CONTROL, cache),
        ],
        file.data.into_owned(),
    )
        .into_response()
}

async fn assets(Path(path): Path<String>) -> Response {
    embedded(&format!("assets/{path}"))
}

async fn service_worker() -> Response {
    let mut res = embedded("sw.js");
    res.headers_mut()
        .insert("service-worker-allowed", HeaderValue::from_static("/"));
    res
}

async fn app_files(Path(path): Path<String>) -> Response {
    embedded(&format!("app/{path}"))
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "ok": true }))
}

/// Static pictures (the glass icons).
async fn ui_files(Path(path): Path<String>) -> Response {
    embedded(&format!("ui/{path}"))
}

pub fn router(core: Shared) -> Router {
    let pc = Router::new()
        .route("/island", get(|| async { embedded("island.html") }))
        .route("/pc/api/island/shape", post(pc_island_shape))
        .route("/pc/api/pick", post(pc_pick))
        .route("/pc/api/lan/open", post(pc_lan_open))
        .route("/pc/api/lan/forget-public", post(pc_lan_forget_public))
        .route("/pc/api/firewall", get(pc_firewall))
        .route("/pc/api/firewall/open-settings", post(pc_firewall_settings))
        .route("/pc/api/firewall/allow", post(pc_firewall_allow))
        .route("/pc/api/files/{id}/thumb", get(pc_thumb))
        .route("/pc/api/files/{id}/content", get(pc_content))
        .route("/pc/api/files/{id}/open", post(pc_open))
        .route("/pc/api/files/{id}/reveal", post(pc_reveal))
        .route("/pc/api/files/{id}/cancel", post(pc_cancel))
        .route("/pc/api/files/{id}/send", post(pc_send))
        .route("/pc/api/files/{id}/exists", get(pc_exists))
        .route("/pc/api/items", get(pc_items))
        .route("/pc/api/items/{id}/retry", post(pc_retry))
        .route("/pc/api/open-url", post(pc_open_url))
        .route("/pc/api/items/pin", post(pc_items_pin))
        .route("/pc/api/items/board", post(pc_items_board))
        .route("/pc/api/items/delete", post(pc_items_delete))
        .route("/pc/api/items/clear-unpinned", post(pc_items_clear))
        .route("/pc/api/state", get(pc_state))
        .route("/pc/api/qr.svg", get(pc_qr))
        .route("/pc/api/pairing/refresh", post(pc_refresh))
        .route("/pc/api/pairing/{id}/approve", post(pc_approve))
        .route("/pc/api/pairing/{id}/deny", post(pc_deny))
        .route("/pc/api/devices/{id}/revoke", post(pc_revoke))
        .route("/pc/api/devices/{id}/rename", post(pc_rename))
        .route("/pc/api/devices/{id}/secure", post(pc_ask_to_secure))
        .route("/pc/api/network/make-private", post(pc_network_private))
        .route("/pc/api/text", post(pc_text))
        .route("/pc/api/settings", post(pc_settings))
        .route("/pc/api/receive-dir/pick", post(pc_pick_receive_dir))
        .route("/pc/api/clipboard/send", post(pc_clipboard_send))
        .route("/pc/api/ws", get(pc_ws))
        .route("/pc/api/secure", get(pc_secure))
        .route("/pc/api/secure/regenerate", post(pc_secure_regenerate))
        .layer(middleware::from_fn_with_state(core.clone(), pc_guard));

    Router::new()
        .route("/", get(|| async { embedded("phone.html") }))
        .route("/assets/{*path}", get(assets))
        .route("/ui/{*path}", get(ui_files))
        .route("/favicon.svg", get(|| async { embedded("favicon.svg") }))
        .route("/favicon.ico", get(|| async { embedded("favicon.ico") }))
        .route(
            "/apple-touch-icon.png",
            get(|| async { embedded("apple-touch-icon.png") }),
        )
        .route(
            "/manifest.webmanifest",
            get(|| async { embedded("manifest.webmanifest") }),
        )
        .route("/sw.js", get(service_worker))
        .route("/app/{*path}", get(app_files))
        .route("/api/health", get(health))
        .route("/api/pair", post(pair))
        .route("/api/pair/{id}", get(pair_poll).delete(pair_cancel))
        .route("/api/ws", get(phone_ws))
        .route("/api/upload", put(upload))
        .route("/api/files/{id}/ticket", post(file_ticket))
        .route("/api/dl/{ticket}", get(phone_download))
        .route("/secure/ca.crt", get(secure_ca))
        .route("/secure/sharebhai.mobileconfig", get(secure_profile))
        .route("/api/secure/info", get(secure_info))
        .route("/api/secure/handoff", post(secure_handoff))
        .route("/api/secure/claim", post(secure_claim))
        .merge(pc)
        .layer(middleware::map_response_with_state(
            core.clone(),
            security_headers,
        ))
        .with_state(core)
}

pub async fn serve(listener: TcpListener, core: Shared) -> std::io::Result<()> {
    axum::serve(
        listener,
        router(core).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
}

/// The HTTPS listener and its TLS settings, ready to serve.
pub struct HttpsListener {
    pub listener: TcpListener,
    pub config: Arc<rustls::ServerConfig>,
}

/// Open the CA and an HTTPS port (8443, then 8444 to 8450), or say why not.
async fn open_https(
    lan: Option<std::net::Ipv4Addr>,
    host: std::net::IpAddr,
) -> Result<(Arc<crate::tls::Tls>, HttpsListener, u16), String> {
    let dir = crate::tls::default_dir().ok_or("There is no data folder for the certificate.")?;
    let lan: Vec<_> = lan.into_iter().collect();
    let tls = tokio::task::spawn_blocking(move || crate::tls::Tls::open(dir, &lan))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let config = tls.server_config().map_err(|e| e.to_string())?;
    let listener = crate::net::bind_first_free_on(host, 8443..=8450)
        .await
        .map_err(|e| {
            format!("Ports 8443 to 8450 are busy ({e}). Close the other app using them.")
        })?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    Ok((tls, HttpsListener { listener, config }, port))
}

/// Build the shared core. If HTTPS cannot start, the core carries a warning
/// and HTTP keeps working.
pub async fn make_core(
    cfg: crate::core::Config,
    port: u16,
    lan: Option<std::net::Ipv4Addr>,
) -> (Shared, Option<HttpsListener>) {
    make_core_on(cfg, port, lan, crate::net::bind_host()).await
}

/// Like `make_core`, with the host the HTTPS listener binds (the desktop app
/// starts on loopback and opens the LAN later, see `open_lan`).
pub async fn make_core_on(
    cfg: crate::core::Config,
    port: u16,
    lan: Option<std::net::Ipv4Addr>,
    https_host: std::net::IpAddr,
) -> (Shared, Option<HttpsListener>) {
    let installed_copy = cfg.store_path.is_none();
    let store_path = cfg.store_path.clone().or_else(crate::store::default_path);
    let mut core = Core::new(cfg, port, lan);
    core = match store_path {
        Some(path) => match crate::store::Store::open(&path) {
            Ok(store) => {
                if installed_copy {
                    crate::startup::consume_install_choice(&store);
                }
                core.with_store(store)
            }
            Err(why) => {
                tracing::warn!("history is not saved: {why}");
                core.with_store_error(why)
            }
        },
        None => core.with_store_error("There is no data folder.".into()),
    };
    match open_https(lan, https_host).await {
        Ok((tls, https, https_port)) => (Arc::new(core.with_https(tls, https_port)), Some(https)),
        Err(why) => {
            tracing::warn!("HTTPS is not running: {why}");
            (Arc::new(core.with_https_error(why)), None)
        }
    }
}

/// Run HTTP and, when present, HTTPS until HTTP stops. An HTTPS failure is
/// logged and leaves HTTP running.
pub async fn serve_all(
    http: TcpListener,
    https: Option<HttpsListener>,
    core: Shared,
) -> std::io::Result<()> {
    tokio::spawn(maintenance(core.clone()));
    tokio::spawn(network_watch(core.clone()));
    let tls_core = core.clone();
    let tls_side = async move {
        if let Some(h) = https
            && let Err(e) = serve_tls(h.listener, tls_core, h.config, false).await
        {
            tracing::error!("HTTPS stopped: {e}");
        }
        std::future::pending::<()>().await
    };
    tokio::select! {
        r = serve(http, core) => r,
        _ = tls_side => Ok(()),
    }
}

/// Start answering on this PC's LAN address, beside the loopback listeners.
/// This is the moment Windows may ask about the firewall, so the app calls it
/// only after the person has been told what the prompt is. A run with
/// SHAREBHAI_BIND on loopback (tests) opens nothing and says so (`bound`
/// false).
pub async fn open_lan(core: Shared, allow_public: bool) -> Result<(), LanError> {
    let cur = tokio::task::spawn_blocking(crate::firewall::current)
        .await
        .unwrap_or(crate::firewall::Current {
            network: crate::firewall::Network::Unknown,
            id: None,
        });
    open_lan_on(core, allow_public, cur.network, cur.id.as_deref()).await
}

pub const PUBLIC_REFUSED: &str = "This network is set to Public. sharebhai only shares on Private networks. Set this network to Private in Windows Settings, then try again.";

#[derive(Debug)]
pub enum LanError {
    Public,
    Failed(String),
}

impl std::fmt::Display for LanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LanError::Public => f.write_str(PUBLIC_REFUSED),
            LanError::Failed(why) => f.write_str(why),
        }
    }
}

pub async fn open_lan_on(
    core: Shared,
    allow_public: bool,
    network: crate::firewall::Network,
    network_id: Option<&str>,
) -> Result<(), LanError> {
    let bound = !crate::net::bind_host().is_loopback();
    open_lan_bound(core, allow_public, network, network_id, bound).await
}

pub async fn open_lan_bound(
    core: Shared,
    allow_public: bool,
    network: crate::firewall::Network,
    network_id: Option<&str>,
    bound: bool,
) -> Result<(), LanError> {
    let _gate = core.lan_gate().lock().await;
    if core.lan_open() {
        return Ok(());
    }
    let public = network == crate::firewall::Network::Public;
    let remembered = network_id.is_some_and(|id| core.public_remembered(id));
    if public && !allow_public && !remembered {
        core.refuse_public(PUBLIC_REFUSED.to_string());
        return Err(LanError::Public);
    }
    if bound {
        let fail = |why: String| {
            core.set_lan(false, false, Some(why.clone()));
            LanError::Failed(why)
        };
        let ip = core.lan_ip().ok_or_else(|| {
            fail("No local network address was found. Connect this PC to Wi-Fi or Ethernet.".into())
        })?;
        let http = TcpListener::bind((ip, core.port()))
            .await
            .map_err(|e| fail(format!(
                "Could not listen on {ip}:{}: {e}. Close the other app using that port, then quit sharebhai from the tray and open it again.",
                core.port()
            )))?;
        let c = core.clone();
        let task = tokio::spawn(serve_lan_http(http, c));
        core.track_lan(task.abort_handle());
        if let (Some(p), Some(tls)) = (core.https_port(), core.tls().cloned()) {
            match (TcpListener::bind((ip, p)).await, tls.server_config()) {
                (Ok(l), Ok(cfg)) => {
                    let c = core.clone();
                    let task = tokio::spawn(async move {
                        if let Err(e) = serve_tls(l, c, cfg, true).await {
                            tracing::error!("LAN HTTPS listener stopped: {e}");
                        }
                    });
                    core.track_lan(task.abort_handle());
                }
                _ => tracing::warn!("the LAN HTTPS address could not be opened"),
            }
        }
    }
    if public && let Some(id) = network_id {
        core.remember_public(id);
    }
    core.set_public_in_use(public);
    core.set_lan(true, bound, None);
    Ok(())
}

/// Apply retention every hour (it also runs once when the history opens).
async fn maintenance(core: Shared) {
    let mut tick = tokio::time::interval(Duration::from_secs(3600));
    tick.tick().await; // the first tick is immediate and the start already pruned
    loop {
        tick.tick().await;
        let c = core.clone();
        let _ = tokio::task::spawn_blocking(move || c.prune()).await;
    }
}

/// Serve the same router over TLS. HTTP/1.1 only, so WebSockets upgrade.
pub async fn serve_tls(
    listener: TcpListener,
    core: Shared,
    config: Arc<rustls::ServerConfig>,
    lan: bool,
) -> std::io::Result<()> {
    let acceptor = tokio_rustls::TlsAcceptor::from(config);
    let app = router(core.clone());
    loop {
        let (tcp, peer) = match listener.accept().await {
            Ok(c) => c,
            Err(_) => {
                // e.g. too many open files; do not spin.
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        let (acceptor, app) = (acceptor.clone(), app.clone());
        let conn = lan.then(|| core.lan_conn());
        tokio::spawn(async move {
            // A client that never finishes the handshake must not hold a task.
            let Ok(Ok(tls)) = tokio::time::timeout(AUTH_TIMEOUT, acceptor.accept(tcp)).await else {
                return;
            };
            run_conn(tls, peer, app, conn).await;
        });
    }
}

async fn serve_lan_http(listener: TcpListener, core: Shared) {
    let app = router(core.clone());
    loop {
        let (tcp, peer) = match listener.accept().await {
            Ok(c) => c,
            Err(_) => {
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        tokio::spawn(run_conn(tcp, peer, app.clone(), Some(core.lan_conn())));
    }
}

async fn run_conn<S>(io: S, peer: SocketAddr, app: Router, mut lan: Option<LanConn>)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    use hyper::service::service_fn;
    use hyper_util::rt::TokioIo;
    use tower::ServiceExt;

    let tag = lan.clone();
    let svc = service_fn(move |mut req: hyper::Request<hyper::body::Incoming>| {
        req.extensions_mut().insert(ConnectInfo(peer));
        if let Some(t) = &tag {
            req.extensions_mut().insert(t.clone());
        }
        app.clone().oneshot(req.map(Body::new))
    });
    let conn = hyper::server::conn::http1::Builder::new()
        .serve_connection(TokioIo::new(io), svc)
        .with_upgrades();
    tokio::select! {
        _ = conn => {}
        _ = lan_closed(&mut lan) => {}
    }
}

async fn lan_closed(lan: &mut Option<LanConn>) {
    match lan {
        Some(l) => l.closed().await,
        None => std::future::pending().await,
    }
}

async fn security_headers(State(core): State<Shared>, mut res: Response) -> Response {
    let h = res.headers_mut();
    let set = |h: &mut HeaderMap, k: HeaderName, v: &'static str| {
        h.insert(k, HeaderValue::from_static(v));
    };
    if !h.contains_key(header::CACHE_CONTROL) {
        set(h, header::CACHE_CONTROL, "no-store");
    }
    set(h, header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    set(h, header::REFERRER_POLICY, "no-referrer");
    // A route may set its own framing rules (the Quick look shows a PDF in a frame).
    if !h.contains_key(header::X_FRAME_OPTIONS) {
        set(h, header::X_FRAME_OPTIONS, "DENY");
    }
    if !h.contains_key(header::CONTENT_SECURITY_POLICY) {
        let https = core
            .https_url()
            .map(|u| format!(" {}", u.trim_end_matches('/')))
            .unwrap_or_default();
        let csp = format!(
            "default-src 'self'; connect-src 'self' ws: wss:{https}; img-src 'self'; frame-ancestors 'none'"
        );
        if let Ok(v) = HeaderValue::from_str(&csp) {
            h.insert(header::CONTENT_SECURITY_POLICY, v);
        }
    }
    res
}

// ---- PC guard ----

fn pc_origins(http_port: u16, https_port: Option<u16>) -> Vec<String> {
    let mut v = Vec::new();
    for host in ["127.0.0.1", "localhost"] {
        v.push(format!("http://{host}:{http_port}"));
        if let Some(p) = https_port {
            v.push(format!("https://{host}:{p}"));
        }
    }
    v
}

fn header_str<'a>(h: &'a HeaderMap, name: &HeaderName) -> Option<&'a str> {
    h.get(name).and_then(|v| v.to_str().ok())
}

/// Loopback only, and only for requests that came from the PC page itself.
async fn pc_guard(
    State(core): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    let deny = |why: &'static str| (StatusCode::FORBIDDEN, why).into_response();
    if !peer.ip().to_canonical().is_loopback() {
        return deny(
            "This page is only available on the PC itself. On a phone, scan the code from sharebhai on the PC.",
        );
    }
    let origins = pc_origins(core.port(), core.https_port());
    let h = req.headers();
    // A DNS-rebinding page reaches us with a foreign Host header.
    let host_ok = header_str(h, &header::HOST)
        .is_some_and(|host| origins.iter().any(|o| o.ends_with(&format!("//{host}"))));
    if !host_ok {
        return deny("Unexpected host. Open the address that sharebhai shows on your PC.");
    }
    let origin = header_str(h, &header::ORIGIN);
    if let Some(o) = origin
        && !origins.iter().any(|a| a == o)
    {
        return deny(
            "Cross-site request refused. Open the address that sharebhai shows on your PC.",
        );
    }
    let path = req.uri().path();
    if path == "/pc/api/ws" && origin.is_none() {
        return deny("Origin required. Open this from the sharebhai window on this PC.");
    }
    if req.method() == Method::POST && header_str(h, &HeaderName::from_static("x-ps")) != Some("1")
    {
        return deny("Missing X-PS header. Open this from the sharebhai window on this PC.");
    }
    next.run(req).await
}

// ---- phone routes ----

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PairBody {
    token: String,
    device_name: Option<String>,
}

async fn pair(
    State(core): State<Shared>,
    Json(b): Json<PairBody>,
) -> ApiResult<Json<serde_json::Value>> {
    let (id, code) = core.pair(&b.token, b.device_name.as_deref().unwrap_or(""))?;
    Ok(Json(json!({ "requestId": id, "code": code })))
}

async fn pair_poll(
    State(core): State<Shared>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let r = core.poll(&id)?;
    let mut v = json!({ "state": r.state.as_str() });
    if let Some(t) = r.session_token {
        v["sessionToken"] = t.into();
    }
    Ok(Json(v))
}

async fn pair_cancel(
    State(core): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    own_origin_only(&core, &headers)?;
    core.cancel_request(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn phone_ws(
    ws: WebSocketUpgrade,
    State(core): State<Shared>,
    headers: HeaderMap,
    lan: Option<axum::Extension<LanConn>>,
) -> Response {
    let origin = header_str(&headers, &header::ORIGIN).map(str::to_string);
    let lan = lan.map(|e| e.0);
    ws.max_message_size(WS_MAX_BYTES)
        .on_upgrade(move |s| phone_socket(s, core, origin, lan))
}

fn text_msg(v: serde_json::Value) -> Message {
    Message::Text(v.to_string().into())
}

async fn phone_socket(
    mut socket: WebSocket,
    core: Shared,
    origin: Option<String>,
    mut lan: Option<LanConn>,
) {
    // Subscribe first so a revoke between auth and the loop is not missed.
    let mut rx = core.subscribe();
    let device: Option<Device> = match tokio::time::timeout(AUTH_TIMEOUT, socket.recv()).await {
        Ok(Some(Ok(Message::Text(t)))) => serde_json::from_str::<serde_json::Value>(&t)
            .ok()
            .filter(|v| v["type"] == "auth")
            .and_then(|v| v["token"].as_str().and_then(|t| core.authenticate(t))),
        _ => None,
    };
    let Some(device) = device else {
        let _ = socket
            .send(Message::Close(Some(CloseFrame {
                code: 4401,
                reason: "unauthorized".into(),
            })))
            .await;
        return;
    };
    core.note_origin(&device.id, origin.as_deref());
    core.mark_connected(&device.id, true);
    let _conn = ConnGuard {
        core: core.clone(),
        id: device.id.clone(),
    };
    let hello = text_msg(json!({
        "type": "ready",
        "device": { "id": device.id, "name": device.name },
        "maxFileBytes": core.settings().max_file_bytes,
    }));
    let history = || text_msg(json!({ "type": "history", "items": core.history_for(&device.id) }));
    if socket.send(hello).await.is_err() || socket.send(history()).await.is_err() {
        return;
    }
    loop {
        tokio::select! {
            _ = lan_closed(&mut lan) => break,
            msg = socket.recv() => match msg {
                Some(Ok(Message::Text(t))) => {
                    if let Some(reply) = handle_phone_message(&core, &device, &t).await
                        && socket.send(text_msg(reply)).await.is_err()
                    {
                        break;
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => {}
            },
            ev = rx.recv() => match ev {
                Ok(Event::Item(item)) => {
                    // Files are private to the device they are for.
                    if item.file.is_some() && item.device_id.as_deref() != Some(device.id.as_str()) {
                        continue;
                    }
                    if socket.send(text_msg(json!({ "type": "item", "item": item }))).await.is_err() {
                        break;
                    }
                }
                Ok(Event::Revoked(id)) if id == device.id => break,
                Ok(Event::Renamed(id, name)) => {
                    if id == device.id
                        && socket.send(text_msg(json!({ "type": "name", "name": name }))).await.is_err()
                    {
                        break;
                    }
                }
                Ok(Event::Progress(t)) => {
                    if t.device_id == device.id
                        && socket.send(text_msg(json!({ "type": "progress", "transfer": t }))).await.is_err()
                    {
                        break;
                    }
                }
                Ok(Event::Secure(id)) => {
                    if id == device.id && socket.send(text_msg(json!({ "type": "secure" }))).await.is_err() {
                        break;
                    }
                }
                Ok(_) => {}
                Err(RecvError::Lagged(_)) => {
                    if socket.send(history()).await.is_err() {
                        break;
                    }
                }
                Err(RecvError::Closed) => break,
            }
        }
    }
}

/// Returns an error message to send back, if any.
async fn handle_phone_message(
    core: &Shared,
    device: &Device,
    raw: &str,
) -> Option<serde_json::Value> {
    let v: serde_json::Value = serde_json::from_str(raw).ok()?;
    if v["type"] == "clip" {
        let state = match v["state"].as_str() {
            Some("synced") => ClipState::Synced,
            Some("copied") => ClipState::Copied,
            _ => return None,
        };
        if let Some(id) = v["id"].as_u64() {
            core.clip_seen(&device.id, id, state);
        }
        return None;
    }
    if v["type"] == "model" {
        if let Some(model) = v["model"].as_str() {
            core.suggest_device_name(&device.id, model);
        }
        return None;
    }
    if v["type"] != "text" {
        return None;
    }
    let text = v["text"].as_str().unwrap_or("").to_string();
    match core.phone_text(device, text.clone()) {
        Ok((_, to_clip)) => {
            if to_clip {
                write_clipboard(text).await;
            }
            None
        }
        Err(e) => {
            let ApiError(code, why) = e.into();
            Some(json!({ "type": "error", "status": code.as_u16(), "error": why }))
        }
    }
}

async fn write_clipboard(text: String) {
    match tokio::task::spawn_blocking(move || clipboard::write_text(&text)).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => tracing::warn!("could not write the PC clipboard: {e}"),
        Err(e) => tracing::warn!("clipboard task failed: {e}"),
    }
}

// ---- PC routes ----

async fn pc_state(State(core): State<Shared>) -> Json<serde_json::Value> {
    Json(core.snapshot())
}

async fn pc_qr(State(core): State<Shared>) -> Response {
    let svg = qrcode::QrCode::new(core.pair_url().as_bytes()).map(|code| {
        code.render::<qrcode::render::svg::Color>()
            .min_dimensions(256, 256)
            .quiet_zone(true)
            .build()
    });
    match svg {
        Ok(svg) => ([(header::CONTENT_TYPE, "image/svg+xml")], svg).into_response(),
        Err(_) => {
            ApiError(StatusCode::INTERNAL_SERVER_ERROR, "Could not draw the code").into_response()
        }
    }
}

async fn pc_refresh(State(core): State<Shared>) -> Json<serde_json::Value> {
    core.refresh_pairing();
    Json(core.snapshot())
}

async fn pc_approve(State(core): State<Shared>, Path(id): Path<String>) -> ApiResult<StatusCode> {
    core.approve(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn pc_deny(State(core): State<Shared>, Path(id): Path<String>) -> ApiResult<StatusCode> {
    core.deny(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn pc_revoke(State(core): State<Shared>, Path(id): Path<String>) -> ApiResult<StatusCode> {
    core.revoke(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn pc_ask_to_secure(
    State(core): State<Shared>,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    core.ask_to_secure(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct RenameBody {
    name: String,
}

async fn pc_rename(
    State(core): State<Shared>,
    Path(id): Path<String>,
    Json(b): Json<RenameBody>,
) -> ApiResult<Json<Device>> {
    Ok(Json(core.rename_device(&id, &b.name)?))
}

#[derive(Deserialize)]
struct PickBody {
    target: Option<String>,
}

async fn pc_pick(State(core): State<Shared>, Json(b): Json<PickBody>) -> ApiResult<StatusCode> {
    let target = match b.target.as_deref() {
        None => None,
        Some(t) => Some(
            crate::menu::SendTarget::parse(t)
                .ok_or(ApiError(StatusCode::BAD_REQUEST, "Unknown target"))?,
        ),
    };
    let out = core.finish_pick(target.as_ref()).ok_or(ApiError(
        StatusCode::CONFLICT,
        "Nothing is waiting to be sent. Choose Send to in Explorer again.",
    ))?;
    for id in out.items {
        let c = core.clone();
        tokio::task::spawn_blocking(move || c.make_thumb(id));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct TextBody {
    text: String,
}

/// The Island page reports where its visible shape is, so the shell can let
/// clicks through everywhere else. Loopback only, like every PC route.
async fn pc_island_shape(
    State(core): State<Shared>,
    Json(shape): Json<crate::island::Shape>,
) -> ApiResult<StatusCode> {
    let shape = shape
        .validated()
        .ok_or(ApiError(StatusCode::BAD_REQUEST, "Bad shape"))?;
    core.set_island_shape(shape);
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ItemsQuery {
    q: Option<String>,
    board: Option<String>,
    pinned: Option<bool>,
    before: Option<u64>,
    limit: Option<usize>,
    filter: Option<String>,
}

/// Search saved history: newest first, one page. `before` is the oldest id of
/// the previous page.
async fn pc_items(
    State(core): State<Shared>,
    axum::extract::Query(q): axum::extract::Query<ItemsQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let items = core.search_items(&crate::store::Query {
        q: q.q,
        board: q.board,
        pinned_only: q.pinned.unwrap_or(false),
        before: q.before,
        limit,
        filter: q.filter,
    })?;
    let next = (items.len() == limit)
        .then(|| items.last().map(|i| i.id))
        .flatten();
    Ok(Json(json!({ "items": items, "next": next })))
}

#[derive(Deserialize)]
struct PinBody {
    ids: Vec<u64>,
    pinned: bool,
}

async fn pc_items_pin(
    State(core): State<Shared>,
    Json(b): Json<PinBody>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(json!({ "changed": core.pin(&b.ids, b.pinned)? })))
}

#[derive(Deserialize)]
struct BoardBody {
    ids: Vec<u64>,
    /// Empty or missing takes the items off their board.
    board: Option<String>,
}

async fn pc_items_board(
    State(core): State<Shared>,
    Json(b): Json<BoardBody>,
) -> ApiResult<Json<serde_json::Value>> {
    let n = core.set_board(&b.ids, b.board.as_deref().unwrap_or(""))?;
    Ok(Json(json!({ "changed": n })))
}

#[derive(Deserialize)]
struct IdsBody {
    ids: Vec<u64>,
}

async fn pc_items_delete(
    State(core): State<Shared>,
    Json(b): Json<IdsBody>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(json!({ "deleted": core.delete_items(&b.ids)? })))
}

async fn pc_items_clear(State(core): State<Shared>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(json!({ "deleted": core.clear_unpinned()? })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LanBody {
    #[serde(default)]
    allow_public: bool,
}

/// The person pressed Continue on the firewall step: open the LAN listener and
/// remember it, so later runs open it at once.
async fn pc_lan_open(
    State(core): State<Shared>,
    body: Option<Json<LanBody>>,
) -> ApiResult<Json<serde_json::Value>> {
    let allow_public = body.is_some_and(|b| b.0.allow_public);
    match open_lan(core.clone(), allow_public).await {
        Ok(()) => {
            core.remember_lan_enabled();
            Ok(Json(json!({ "open": true })))
        }
        Err(LanError::Public) => Err(ApiError(StatusCode::CONFLICT, PUBLIC_REFUSED)),
        Err(LanError::Failed(_)) => Err(ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "Could not open the network address. Check this PC is on Wi-Fi, then choose Continue again.",
        )),
    }
}

async fn pc_lan_forget_public(State(core): State<Shared>) -> ApiResult<StatusCode> {
    forget_public(&core)
        .await
        .map(|()| StatusCode::NO_CONTENT)
        .map_err(|line| ApiError(StatusCode::INTERNAL_SERVER_ERROR, line))
}

pub async fn forget_public(core: &Shared) -> Result<(), &'static str> {
    let _gate = core.lan_gate().lock().await;
    core.forget_public_networks()
}

pub async fn recheck_lan(core: &Shared, now: &crate::firewall::Current) -> bool {
    let _gate = core.lan_gate().lock().await;
    if !core.lan_open() || !core.lan_bound() {
        return false;
    }
    let public = now.network == crate::firewall::Network::Public;
    let allowed = !public
        || now
            .id
            .as_deref()
            .is_some_and(|id| core.public_remembered(id));
    if allowed {
        core.set_public_in_use(public);
        return false;
    }
    core.close_lan(Some(PUBLIC_REFUSED.to_string()));
    true
}

async fn network_watch(core: Shared) {
    let mut tick = tokio::time::interval(NETWORK_RECHECK);
    tick.tick().await;
    loop {
        tick.tick().await;
        if !core.lan_bound() {
            continue;
        }
        if let Ok(now) = tokio::task::spawn_blocking(crate::firewall::current).await {
            recheck_lan(&core, &now).await;
        }
    }
}

/// The Blocked step's main button: open Windows' "Allowed apps" page. No
/// arguments from the page; the target is fixed in `shell`.
async fn pc_firewall_settings() -> ApiResult<StatusCode> {
    if tokio::task::spawn_blocking(crate::shell::open_firewall_settings)
        .await
        .unwrap_or(false)
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Windows could not open the firewall settings. Use the steps under Or do it by hand.",
        ))
    }
}

async fn elevated(job: fn() -> crate::elevate::Outcome) -> Json<serde_json::Value> {
    let outcome = tokio::task::spawn_blocking(job)
        .await
        .unwrap_or(crate::elevate::Outcome::Failed);
    Json(json!({ "result": outcome }))
}

async fn pc_network_private() -> Json<serde_json::Value> {
    elevated(crate::elevate::make_this_network_private).await
}

async fn pc_firewall_allow() -> Json<serde_json::Value> {
    elevated(|| crate::elevate::request(crate::elevate::Task::AllowFirewall)).await
}

/// What Windows Firewall will do with this program, and which kind of network
/// this PC is on now.
async fn pc_firewall(State(core): State<Shared>) -> Json<serde_json::Value> {
    let (s, id) = tokio::task::spawn_blocking(|| {
        let s = crate::firewall::status();
        (s, crate::firewall::current().id)
    })
    .await
    .unwrap_or_else(|_| (crate::firewall::Status::unknown(), None));
    let allowed = id.is_some_and(|id| core.public_remembered(&id));
    let mut v = serde_json::to_value(s).unwrap_or_default();
    v["publicAllowed"] = json!(allowed);
    Json(v)
}

async fn pc_text(
    State(core): State<Shared>,
    Json(b): Json<TextBody>,
) -> ApiResult<Json<crate::core::Item>> {
    Ok(Json(core.pc_text(b.text)?))
}

async fn pc_settings(
    State(core): State<Shared>,
    Json(u): Json<SettingsUpdate>,
) -> ApiResult<Json<crate::core::Settings>> {
    if let Some(dir) = &u.receive_dir {
        core.set_receive_dir(dir)?;
    }
    Ok(Json(core.update_settings(u)))
}

async fn pc_pick_receive_dir(State(core): State<Shared>) -> ApiResult<axum::response::Response> {
    let start = core.receive_dir();
    let picked = tokio::task::spawn_blocking(move || crate::shell::pick_folder(&start))
        .await
        .map_err(|_| {
            ApiError(
                StatusCode::INTERNAL_SERVER_ERROR,
                "The folder picker stopped. Try again.",
            )
        })?;
    match picked {
        Ok(Some(dir)) => {
            core.set_receive_dir(&dir.to_string_lossy())?;
            Ok(Json(json!({ "receiveDir": core.receive_dir().to_string_lossy() })).into_response())
        }
        Ok(None) => Ok(StatusCode::NO_CONTENT.into_response()),
        Err(e) => {
            tracing::warn!("folder picker failed: {e}");
            Err(ApiError(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Windows could not open the folder picker. Try again.",
            ))
        }
    }
}

async fn pc_clipboard_send(State(core): State<Shared>) -> ApiResult<Json<crate::core::Item>> {
    if !core.clipboard_enabled() {
        return Err(ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "Clipboard access is off in this run of sharebhai. Type the text instead.",
        ));
    }
    let private = tokio::task::spawn_blocking(|| clipboard::privacy_marks().is_private())
        .await
        .unwrap_or(false);
    if private {
        core.note_private_skip();
        return Err(ApiError(
            StatusCode::CONFLICT,
            "That copy is marked private, so it was not sent. Copy something else to send it.",
        ));
    }
    let text = tokio::task::spawn_blocking(clipboard::read_text)
        .await
        .ok()
        .flatten()
        .ok_or(ApiError(
            StatusCode::BAD_REQUEST,
            "The clipboard has no text. Copy some text, then try again.",
        ))?;
    Ok(Json(core.pc_text(text)?))
}

async fn pc_ws(ws: WebSocketUpgrade, State(core): State<Shared>) -> Response {
    ws.max_message_size(4096)
        .on_upgrade(move |s| pc_socket(s, core))
}

async fn pc_socket(mut socket: WebSocket, core: Shared) {
    let mut rx = core.subscribe();
    let snap = |c: &Core| text_msg(json!({ "type": "state", "state": c.snapshot() }));
    if socket.send(snap(&core)).await.is_err() {
        return;
    }
    loop {
        tokio::select! {
            msg = socket.recv() => match msg {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => {}
            },
            ev = rx.recv() => match ev {
                Ok(Event::Item(_)) | Ok(Event::Revoked(_)) | Ok(Event::Renamed(..)) | Ok(Event::Secure(_)) => {}
                Ok(Event::Progress(t)) => {
                    if socket.send(text_msg(json!({ "type": "progress", "transfer": t }))).await.is_err() {
                        break;
                    }
                }
                Ok(Event::Changed) | Err(RecvError::Lagged(_)) => {
                    if socket.send(snap(&core)).await.is_err() {
                        break;
                    }
                }
                Err(RecvError::Closed) => break,
            }
        }
    }
}

// ---- secure (HTTPS) routes ----

const NO_SECURE: ApiError = ApiError(
    StatusCode::SERVICE_UNAVAILABLE,
    "The secure address is not running on this PC. On the PC, quit sharebhai from the tray and open it again.",
);

fn download(content_type: &'static str, name: &'static str, body: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        body,
    )
        .into_response()
}

async fn secure_ca(State(core): State<Shared>) -> Response {
    match core.tls() {
        Some(t) => download(
            "application/x-x509-ca-cert",
            "sharebhai-ca.crt",
            t.authority().cert_der().to_vec(),
        ),
        None => NO_SECURE.into_response(),
    }
}

async fn secure_profile(State(core): State<Shared>) -> Response {
    match core.tls() {
        Some(t) => download(
            "application/x-apple-aspen-config",
            "sharebhai.mobileconfig",
            t.authority()
                .mobileconfig(&crate::tls::pc_name())
                .into_bytes(),
        ),
        None => NO_SECURE.into_response(),
    }
}

async fn secure_info(State(core): State<Shared>) -> ApiResult<Json<serde_json::Value>> {
    core.secure_info().map(Json).ok_or(NO_SECURE)
}

/// POSTs from a page must come from one of this server's own origins.
fn own_origin_only(core: &Core, headers: &HeaderMap) -> Result<Option<String>, ApiError> {
    let origin = header_str(headers, &header::ORIGIN);
    if let Some(o) = origin
        && !core.own_origins().iter().any(|a| a == o)
    {
        return Err(ApiError(
            StatusCode::FORBIDDEN,
            "Cross-site request refused. Open the address that sharebhai shows on your PC.",
        ));
    }
    Ok(origin.map(str::to_string))
}

#[derive(Deserialize)]
struct HandoffBody {
    token: String,
}

async fn secure_handoff(
    State(core): State<Shared>,
    headers: HeaderMap,
    Json(b): Json<HandoffBody>,
) -> ApiResult<Json<serde_json::Value>> {
    own_origin_only(&core, &headers)?;
    let code = core.create_handoff(&b.token)?;
    let url = core.https_url().ok_or(NO_SECURE)?;
    Ok(Json(json!({
        "code": code,
        "expiresInSeconds": crate::core::HANDOFF_TTL_MS / 1000,
        "url": format!("{url}#h={code}"),
    })))
}

#[derive(Deserialize)]
struct ClaimBody {
    code: String,
}

async fn secure_claim(
    State(core): State<Shared>,
    headers: HeaderMap,
    Json(b): Json<ClaimBody>,
) -> ApiResult<Json<serde_json::Value>> {
    let origin = own_origin_only(&core, &headers)?;
    let (token, device) = core.claim_handoff(&b.code)?;
    core.note_origin(&device.id, origin.as_deref());
    Ok(Json(json!({ "sessionToken": token })))
}

async fn pc_secure(State(core): State<Shared>) -> ApiResult<Json<serde_json::Value>> {
    secure_summary(&core).map(Json).ok_or(NO_SECURE)
}

fn secure_summary(core: &Core) -> Option<serde_json::Value> {
    let tls = core.tls()?;
    let mut v = core.secure_info()?;
    v["caCreatedAt"] = tls.authority().created_at_ms().into();
    v["devicesSecure"] = core.devices_secure().into();
    Some(v)
}

async fn pc_secure_regenerate(State(core): State<Shared>) -> ApiResult<Json<serde_json::Value>> {
    let tls = core.tls().cloned().ok_or(NO_SECURE)?;
    let done = tokio::task::spawn_blocking(move || tls.regenerate())
        .await
        .map_err(|_| {
            ApiError(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not make a new certificate authority. Try again in a moment.",
            )
        })?;
    if let Err(e) = done {
        tracing::error!("CA regenerate failed: {e}");
        return Err(ApiError(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not make a new certificate authority. The old one is still in use. Try again in a moment.",
        ));
    }
    core.clear_secure_flags();
    let mut v = secure_summary(&core).ok_or(NO_SECURE)?;
    v["warning"] = "Every phone and tablet must install and trust the new certificate again before the secure address works for it. On each one, open sharebhai and tap Secure this device.".into();
    Ok(Json(v))
}

// ---- files ----

/// Marks a phone as connected while its socket lives.
struct ConnGuard {
    core: Shared,
    id: String,
}

impl Drop for ConnGuard {
    fn drop(&mut self) {
        self.core.mark_connected(&self.id, false);
    }
}

/// The paired device a request's `Authorization: Bearer <session key>` names.
fn bearer(headers: &HeaderMap, core: &Core) -> Result<Device, ApiError> {
    let token = header_str(headers, &header::AUTHORIZATION)
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(ApiError(
            StatusCode::UNAUTHORIZED,
            "This phone is not paired. Scan the code on your PC to pair it.",
        ))?;
    core.authenticate(token).ok_or(ApiError(
        StatusCode::UNAUTHORIZED,
        "This phone is not paired. Scan the code on your PC to pair it.",
    ))
}

/// Deletes a half-received file unless the upload finished. Declared before the
/// open file in `upload`, so the file is closed first (Windows cannot delete an
/// open file).
struct UploadGuard {
    core: Shared,
    id: u64,
    done: bool,
}

impl Drop for UploadGuard {
    fn drop(&mut self) {
        if !self.done {
            self.core
                .abort_transfer(self.id, "The upload was cancelled");
        }
    }
}

#[derive(Deserialize)]
struct UploadQuery {
    name: String,
}

/// A phone sends one file as the raw request body. The bytes go to a .part
/// file first and only become the real file when all of them have arrived.
async fn upload(
    State(core): State<Shared>,
    headers: HeaderMap,
    axum::extract::Query(q): axum::extract::Query<UploadQuery>,
    body: Body,
) -> ApiResult<Json<serde_json::Value>> {
    use http_body_util::BodyExt;
    use tokio::io::AsyncWriteExt;

    let device = bearer(&headers, &core)?;
    let size = header_str(&headers, &header::CONTENT_LENGTH)
        .and_then(|v| v.parse::<u64>().ok())
        .ok_or(ApiError(
            StatusCode::LENGTH_REQUIRED,
            "The file size is missing. Send the file again.",
        ))?;
    let up = core.begin_upload(&device, &q.name, size)?;
    let id = up.id;
    let mut guard = UploadGuard {
        core: core.clone(),
        id,
        done: false,
    };
    let mut file = tokio::fs::File::from_std(up.file);
    let mut body = body;
    let mut got = 0u64;
    loop {
        if up.cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(ApiError(
                StatusCode::CONFLICT,
                "The PC cancelled this file. Send it again if you still want it on the PC.",
            ));
        }
        let Some(frame) = body.frame().await else {
            break;
        };
        let frame = frame.map_err(|_| {
            ApiError(
                StatusCode::BAD_REQUEST,
                "The upload was interrupted. Send the file again.",
            )
        })?;
        let Ok(data) = frame.into_data() else {
            continue;
        };
        got += data.len() as u64;
        if got > size {
            return Err(ApiError(
                StatusCode::PAYLOAD_TOO_LARGE,
                "More data arrived than the file size said. Send the file again.",
            ));
        }
        file.write_all(&data).await.map_err(|_| {
            ApiError(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not write the file. Free some disk space on the PC, then send it again.",
            )
        })?;
        core.upload_progress(id, got);
    }
    file.flush().await.map_err(|_| {
        ApiError(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not write the file. Free some disk space on the PC, then send it again.",
        )
    })?;
    drop(file);
    let item = core.finish_upload(id)?;
    guard.done = true;
    let c = core.clone();
    tokio::task::spawn_blocking(move || c.make_thumb(id));
    Ok(Json(json!({ "id": item.id, "name": item.text })))
}

async fn file_ticket(
    State(core): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> ApiResult<Json<serde_json::Value>> {
    let device = bearer(&headers, &core)?;
    let t = core.create_ticket(&device, id)?;
    Ok(Json(json!({ "url": format!("/api/dl/{t}") })))
}

/// The phone's browser downloads from here, with the ticket from `file_ticket`.
async fn phone_download(
    State(core): State<Shared>,
    Path(ticket): Path<String>,
    headers: HeaderMap,
) -> Response {
    match core.redeem_ticket(&ticket) {
        Some(fr) => serve_file(&core, fr, &headers, false, true).await,
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Stream a file with Range support. `inline` lets the Quick look show safe
/// types in the page; everything else is a download. `count` reports the bytes
/// handed out as transfer progress.
async fn serve_file(
    core: &Shared,
    fr: crate::store::FileRef,
    headers: &HeaderMap,
    inline: bool,
    count: bool,
) -> Response {
    use futures_util::StreamExt;
    use tokio::io::{AsyncReadExt, AsyncSeekExt};

    let Ok(mut file) = tokio::fs::File::open(&fr.path).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(meta) = file.metadata().await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let len = meta.len();
    let (status, start, end) =
        match crate::files::parse_range(header_str(headers, &header::RANGE), len) {
            crate::files::RangeSpec::Full => (StatusCode::OK, 0, len.saturating_sub(1)),
            crate::files::RangeSpec::Part(a, b) => (StatusCode::PARTIAL_CONTENT, a, b),
            crate::files::RangeSpec::Unsatisfiable => {
                return (
                    StatusCode::RANGE_NOT_SATISFIABLE,
                    [(header::CONTENT_RANGE, format!("bytes */{len}"))],
                )
                    .into_response();
            }
        };
    let show = inline && crate::files::inline_ok(&fr.mime);
    let mut res = Response::builder()
        .status(status)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(
            header::CONTENT_TYPE,
            if show {
                fr.mime.as_str()
            } else {
                "application/octet-stream"
            },
        )
        .header(
            header::CONTENT_DISPOSITION,
            crate::files::content_disposition(if show { "inline" } else { "attachment" }, &fr.name),
        );
    if len == 0 {
        return res
            .header(header::CONTENT_LENGTH, 0)
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }
    let n = end - start + 1;
    res = res.header(header::CONTENT_LENGTH, n);
    if status == StatusCode::PARTIAL_CONTENT {
        res = res.header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{len}"));
    }
    if file.seek(std::io::SeekFrom::Start(start)).await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let stream = tokio_util::io::ReaderStream::with_capacity(file.take(n), 64 * 1024);
    let mut dl = count.then(|| core.begin_download(&fr, start));
    let stream = stream.map(move |chunk| {
        if let (Ok(bytes), Some(dl)) = (&chunk, dl.as_mut()) {
            if dl.cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Err(std::io::Error::other("cancelled"));
            }
            dl.add(bytes.len());
        }
        chunk
    });
    res.body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn no_file() -> ApiError {
    ApiError(StatusCode::NOT_FOUND, "That file is not in history")
}

/// The file behind a history id, and only if it is still on disk.
fn file_on_disk(core: &Core, id: u64) -> Result<crate::store::FileRef, ApiError> {
    let fr = core.file_for(id).ok_or_else(no_file)?;
    if fr.path.is_file() {
        Ok(fr)
    } else {
        Err(ApiError(
            StatusCode::GONE,
            "The file is no longer on this PC. Delete this item from history, or ask the phone to send it again.",
        ))
    }
}

async fn pc_thumb(State(core): State<Shared>, Path(id): Path<u64>) -> Response {
    match core.thumb_file(id).map(std::fs::read) {
        Some(Ok(bytes)) => (
            [
                (header::CONTENT_TYPE, "image/png"),
                (header::CACHE_CONTROL, "no-cache"),
            ],
            bytes,
        )
            .into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

/// The file itself, for the Quick look. Only history ids are accepted, never a path.
async fn pc_content(
    State(core): State<Shared>,
    Path(id): Path<u64>,
    headers: HeaderMap,
) -> Response {
    let fr = match file_on_disk(&core, id) {
        Ok(f) => f,
        Err(e) => return e.into_response(),
    };
    let mut res = serve_file(&core, fr, &headers, true, false).await;
    // The Quick look frames this page, so allow our own origin to do it.
    let h = res.headers_mut();
    h.insert(
        header::X_FRAME_OPTIONS,
        HeaderValue::from_static("SAMEORIGIN"),
    );
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("frame-ancestors 'self'"),
    );
    res
}

/// Open with the default app. Files that run code are shown in their folder instead.
async fn pc_open(
    State(core): State<Shared>,
    Path(id): Path<u64>,
) -> ApiResult<Json<serde_json::Value>> {
    let fr = file_on_disk(&core, id)?;
    let risky = crate::files::runs_code(&fr.name);
    let ok = tokio::task::spawn_blocking(move || {
        if risky {
            crate::shell::reveal(&fr.path)
        } else {
            crate::shell::open(&fr.path)
        }
    })
    .await
    .unwrap_or(false);
    if ok {
        Ok(Json(json!({ "opened": !risky, "shownInFolder": risky })))
    } else {
        Err(ApiError(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Windows could not open the file. Open it from File Explorer.",
        ))
    }
}

async fn pc_reveal(State(core): State<Shared>, Path(id): Path<u64>) -> ApiResult<StatusCode> {
    let fr = file_on_disk(&core, id)?;
    let ok = tokio::task::spawn_blocking(move || crate::shell::reveal(&fr.path))
        .await
        .unwrap_or(false);
    if ok {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Windows could not open the folder. Open it from File Explorer.",
        ))
    }
}

async fn pc_exists(
    State(core): State<Shared>,
    Path(id): Path<u64>,
) -> ApiResult<Json<serde_json::Value>> {
    let exists = tokio::task::spawn_blocking(move || core.file_exists(id))
        .await
        .ok()
        .flatten()
        .ok_or_else(no_file)?;
    Ok(Json(json!({ "exists": exists })))
}

async fn pc_retry(State(core): State<Shared>, Path(id): Path<u64>) -> ApiResult<StatusCode> {
    match core.retry_item(id) {
        Err(CoreError::NotFound) if core.file_for(id).is_some() => Err(ApiError(
            StatusCode::NOT_FOUND,
            "That phone is no longer paired. Pair it again, then send the file again.",
        )),
        other => {
            other?;
            Ok(StatusCode::NO_CONTENT)
        }
    }
}

#[derive(Deserialize)]
struct OpenUrlBody {
    url: String,
}

async fn pc_open_url(Json(b): Json<OpenUrlBody>) -> ApiResult<StatusCode> {
    let url = crate::shell::checked_web_url(&b.url).ok_or(ApiError(
        StatusCode::BAD_REQUEST,
        "That is not a web address sharebhai can open. Only http and https links open.",
    ))?;
    if tokio::task::spawn_blocking(move || crate::shell::open_url(&url))
        .await
        .unwrap_or(false)
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Windows could not open the link. Copy it and paste it into your browser.",
        ))
    }
}

async fn pc_cancel(State(core): State<Shared>, Path(id): Path<u64>) -> ApiResult<StatusCode> {
    if core.cancel_transfer(id) {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError(
            StatusCode::NOT_FOUND,
            "Nothing is moving for that file",
        ))
    }
}

#[derive(Deserialize, Default)]
struct SendBody {
    #[serde(default)]
    all: bool,
    #[serde(default)]
    devices: Vec<String>,
}

/// Offer a file already in history to one device, several, or all.
async fn pc_send(
    State(core): State<Shared>,
    Path(id): Path<u64>,
    Json(b): Json<SendBody>,
) -> ApiResult<Json<serde_json::Value>> {
    let targets = if b.all {
        crate::core::Targets::All
    } else {
        crate::core::Targets::Devices(b.devices)
    };
    let items = core.send_file(id, &targets)?;
    for i in &items {
        let (c, iid) = (core.clone(), i.id);
        tokio::task::spawn_blocking(move || c.make_thumb(iid));
    }
    Ok(Json(json!({ "offered": items.len() })))
}
