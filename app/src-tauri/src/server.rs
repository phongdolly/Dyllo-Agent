// Dyllo Agent - may chu web noi bo (chay trong app) + cau noi ra internet mien phi (SSH).

use crate::{
    answer_confirm_for, answer_question_for, bus_subscribe, cancel_subagent, clean_reasoning, emit,
    fetch_models_impl, load_config, persist_chats, run_agent, save_config, AppState, VERSION,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const WEBUI: &str = include_str!("../../ui/webui.html");
const SW_JS: &str = include_str!("../../ui/sw.js");
const PWA_ICON_128: &[u8] = include_bytes!("../icons/128x128.png");
const PWA_ICON_256: &[u8] = include_bytes!("../icons/128x128@2x.png");

#[derive(Clone)]
struct Served {
    port: u16,
    token: String,
}

static SERVED: OnceLock<Mutex<Option<Served>>> = OnceLock::new();
static APP: OnceLock<AppHandle> = OnceLock::new();

fn served() -> &'static Mutex<Option<Served>> {
    SERVED.get_or_init(|| Mutex::new(None))
}

struct Tunnel {
    child: Option<Child>,
    url: String,
    want: bool,
    status: String,
    error: String,
}

static TUNNEL: OnceLock<Mutex<Tunnel>> = OnceLock::new();
static ATTEMPT_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn tunnel() -> &'static Mutex<Tunnel> {
    TUNNEL.get_or_init(|| Mutex::new(Tunnel {
        child: None,
        url: String::new(),
        want: false,
        status: String::new(),
        error: String::new(),
    }))
}

fn attempt_lock() -> &'static Mutex<()> {
    ATTEMPT_LOCK.get_or_init(|| Mutex::new(()))
}

static SERVEO_REG: OnceLock<Mutex<String>> = OnceLock::new();

fn serveo_reg() -> &'static Mutex<String> {
    SERVEO_REG.get_or_init(|| Mutex::new(String::new()))
}

pub fn serveo_register_url() -> String {
    serveo_reg().lock().unwrap().clone()
}

// ---------------------------------------------------------------------------
// Khoi dong may chu
// ---------------------------------------------------------------------------

pub fn start(app: AppHandle, state: AppState) {
    let _ = APP.set(app);
    let cfg = load_config();
    if !cfg.web_enabled {
        return;
    }
    let token = cfg.web_token.clone();
    let base_port = if cfg.web_port >= 1024 { cfg.web_port } else { 4870 };
    let mut listener: Option<(TcpListener, u16)> = None;
    for offset in 0..20u16 {
        let port = base_port.saturating_add(offset);
        if let Ok(l) = TcpListener::bind(("0.0.0.0", port)) {
            listener = Some((l, port));
            break;
        }
    }
    let (listener, port) = match listener {
        Some(v) => v,
        None => return,
    };
    *served().lock().unwrap() = Some(Served { port, token });
    thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(s) => {
                    let st = state.clone();
                    thread::spawn(move || {
                        let _ = handle_client(s, st);
                    });
                }
                Err(_) => thread::sleep(Duration::from_millis(60)),
            }
        }
    });
}

fn lan_ip() -> Option<String> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    sock.local_addr().ok().map(|a| a.ip().to_string())
}

pub fn info(_state: &AppState) -> Value {
    let s = served().lock().unwrap().clone();
    let cfg = load_config();
    let port = s.as_ref().map(|x| x.port).unwrap_or(0);
    let token = s.as_ref().map(|x| x.token.clone()).unwrap_or_else(|| cfg.web_token.clone());
    let running = s.is_some() && port > 0;
    let local = if running { format!("http://localhost:{port}/t/{token}") } else { String::new() };
    let lan = if running {
        lan_ip().map(|ip| format!("http://{ip}:{port}/t/{token}")).unwrap_or_default()
    } else {
        String::new()
    };
    let (tun, on, tstatus, terror) = {
        let t = tunnel().lock().unwrap();
        (t.url.clone(), t.want, t.status.clone(), t.error.clone())
    };
    json!({
        "running": running,
        "port": port,
        "token": token,
        "local": local,
        "lan": lan,
        "tunnel": tun,
        "tunnel_on": on,
        "tunnel_status": tstatus,
        "tunnel_error": terror,
        "serveo_register": serveo_register_url(),
        "web_enabled": cfg.web_enabled
    })
}

// Dia chi goc de tao link cong khai: uu tien tunnel dang bat, khong co thi dung localhost.
pub fn local_base() -> String {
    let s = served().lock().unwrap().clone();
    match s {
        Some(v) if v.port > 0 => format!("http://localhost:{}", v.port),
        _ => String::new(),
    }
}

pub fn public_base() -> String {
    let url = tunnel().lock().unwrap().url.trim().trim_end_matches('/').to_string();
    if !url.is_empty() {
        return url;
    }
    local_base()
}

pub fn open_local_ui(app: &AppHandle) {
    let s = served().lock().unwrap().clone();
    let url = match s {
        Some(v) if v.port > 0 => format!("http://localhost:{}/t/{}", v.port, v.token),
        _ => return,
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("cmd")
            .args(["/C", "start", "", &url])
            .creation_flags(0x0800_0000)
            .spawn();
    }
    let _ = app;
}

pub fn shutdown() {
    // Tat app: dung het lenh nen.
    crate::stop_all_background();
    // Tat app khong phai la tat truy cap tu xa: giu nguyen tunnel_on de lan mo sau tu bat lai.
    stop_tunnel(false);
}

// ---------------------------------------------------------------------------
// HTTP co ban
// ---------------------------------------------------------------------------

struct Req {
    method: String,
    path: String,
    query: HashMap<String, String>,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        } else if b[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn handle_client(mut stream: TcpStream, state: AppState) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 8192];
    let header_end;
    loop {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(i) = find_bytes(&buf, b"\r\n\r\n") {
            header_end = i;
            break;
        }
        if buf.len() > 200_000 {
            return Ok(());
        }
    }
    let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/");
    let (path, qs) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target.to_string(), String::new()),
    };
    let mut headers: HashMap<String, String> = HashMap::new();
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            headers.insert(k.trim().to_lowercase(), v.trim().to_string());
        }
    }
    let mut query: HashMap<String, String> = HashMap::new();
    for pair in qs.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            query.insert(k.to_string(), percent_decode(v));
        }
    }
    let want_len: usize = headers
        .get("content-length")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = buf[header_end + 4..].to_vec();
    while body.len() < want_len {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&tmp[..n]);
        if body.len() > 12_000_000 {
            break;
        }
    }
    body.truncate(want_len);
    let req = Req { method, path, query, headers, body };
    route(&mut stream, req, state);
    Ok(())
}

fn status_text(code: u16) -> &'static str {
    match code {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        409 => "Conflict",
        500 => "Internal Server Error",
        _ => "OK",
    }
}

fn respond(stream: &mut TcpStream, code: u16, ctype: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {code} {}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        status_text(code),
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn respond_json(stream: &mut TcpStream, code: u16, v: &Value) {
    respond(stream, code, "application/json; charset=utf-8", v.to_string().as_bytes());
}

fn sse(stream: &mut TcpStream, _state: AppState) {
    if write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\n\r\n"
    )
    .is_err()
    {
        return;
    }
    let _ = stream.flush();
    let rx = bus_subscribe();
    loop {
        match rx.recv_timeout(Duration::from_secs(15)) {
            Ok(line) => {
                if write!(stream, "data: {line}\n\n").is_err() {
                    break;
                }
                let _ = stream.flush();
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if write!(stream, ": ping\n\n").is_err() {
                    break;
                }
                let _ = stream.flush();
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

pub(crate) fn notify_chats_changed_public(changed_chat: Option<&str>) {
    notify_chats_changed(changed_chat);
}

fn notify_chats_changed(changed_chat: Option<&str>) {
    if let Some(app) = APP.get() {
        let _ = app.emit("chats_changed", json!({"from": "web", "chat_id": changed_chat}));
    }
    crate::bus_broadcast(&json!({"type": "chats_changed", "from": "web"}));
}

// ---------------------------------------------------------------------------
// Dinh tuyen API
// ---------------------------------------------------------------------------

fn route(stream: &mut TcpStream, req: Req, state: AppState) {
    let path = req.path.as_str();
    // Trang chia se cong khai, chi xem: /s/<id> (khong can token, co han dung / thu hoi).
    if req.method == "GET" {
        // Trang web tinh da dang bang publish_site: /site/<id>/... (khong can token).
        if let Some(rest) = path.strip_prefix("/site/") {
            match crate::sites::serve(rest) {
                Some((code, ctype, bytes)) => respond(stream, code, ctype, &bytes),
                None => {
                    let body = "<!doctype html><html lang=\"vi\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Không có trang</title></head><body style=\"font-family:Segoe UI,system-ui,sans-serif;background:#0a0f1c;color:#e6edf8;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0\"><div style=\"max-width:460px;padding:28px;text-align:center\"><h1 style=\"font-size:22px\">Trang không tồn tại</h1><p style=\"color:#9fb0cf\">Thư mục chưa được đăng hoặc đã thu hồi.</p></div></body></html>";
                    respond(stream, 404, "text/html; charset=utf-8", body.as_bytes());
                }
            }
            return;
        }
        if let Some(id) = path.strip_prefix("/s/") {
            let id = id.trim_end_matches('/');
            match crate::shares::public_html(id) {
                Some(html) => respond(stream, 200, "text/html; charset=utf-8", html.as_bytes()),
                None => {
                    let body = "<!doctype html><html lang=\"vi\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Không có trang</title></head><body style=\"font-family:Segoe UI,system-ui,sans-serif;background:#0a0f1c;color:#e6edf8;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0\"><div style=\"max-width:460px;padding:28px;text-align:center\"><h1 style=\"font-size:22px\">Trang không tồn tại</h1><p style=\"color:#9fb0cf\">Liên kết đã hết hạn, đã bị thu hồi hoặc không đúng.</p></div></body></html>";
                    respond(stream, 404, "text/html; charset=utf-8", body.as_bytes());
                }
            }
            return;
        }
        // PWA: service worker, icon, manifest (manifest kem token trong start_url).
        if path == "/sw.js" {
            respond(stream, 200, "application/javascript; charset=utf-8", SW_JS.as_bytes());
            return;
        }
        if path == "/pwa/icon-128.png" {
            respond(stream, 200, "image/png", PWA_ICON_128);
            return;
        }
        if path == "/pwa/icon-256.png" {
            respond(stream, 200, "image/png", PWA_ICON_256);
            return;
        }
        if path == "/manifest.webmanifest" {
            let want = served().lock().unwrap().as_ref().map(|s| s.token.clone()).unwrap_or_default();
            let got = req.query.get("t").cloned().unwrap_or_default();
            if want.is_empty() || got != want {
                respond_json(stream, 404, &json!({"error": "Không có manifest."}));
                return;
            }
            let manifest = json!({
                "name": "Dyllo Agent",
                "short_name": "Dyllo",
                "description": "Dieu khien Dyllo Agent tren may tinh tu dien thoai",
                "start_url": format!("/t/{want}/"),
                "scope": format!("/t/{want}/"),
                "display": "standalone",
                "orientation": "any",
                "background_color": "#070a12",
                "theme_color": "#070a12",
                "lang": "vi",
                "icons": [
                    {"src": "/pwa/icon-128.png", "sizes": "128x128", "type": "image/png", "purpose": "any"},
                    {"src": "/pwa/icon-256.png", "sizes": "256x256", "type": "image/png", "purpose": "any maskable"}
                ]
            });
            respond(stream, 200, "application/manifest+json; charset=utf-8", manifest.to_string().as_bytes());
            return;
        }
    }
    let token_page = path
        .strip_prefix("/t/")
        .map(|r| !r.is_empty() && !r.trim_end_matches('/').contains('/'))
        .unwrap_or(false);
    if req.method == "GET" && (path == "/" || path == "/index.html" || token_page) {
        respond(stream, 200, "text/html; charset=utf-8", WEBUI.as_bytes());
        return;
    }
    if path == "/api/ping" {
        respond_json(stream, 200, &json!({"ok": true, "app": "Dyllo Agent", "version": VERSION}));
        return;
    }
    // OAuth callback tu trinh duyet (khong can token; state ngan gon do app tao).
    if req.method == "GET" && path == "/oauth/callback" {
        let (code, html) = crate::oauth::handle_callback(&req.query);
        respond(stream, code, "text/html; charset=utf-8", html.as_bytes());
        return;
    }
    let token = served().lock().unwrap().as_ref().map(|s| s.token.clone()).unwrap_or_default();
    let got = req
        .headers
        .get("x-dyllo-token")
        .cloned()
        .or_else(|| req.query.get("t").cloned())
        .unwrap_or_default();
    if token.is_empty() || got != token {
        respond_json(stream, 401, &json!({"error": "Cần mã truy cập (token) đúng."}));
        return;
    }
    if req.method == "GET" && path == "/api/events" {
        sse(stream, state);
        return;
    }
    let body: Value = serde_json::from_slice::<Value>(&req.body).unwrap_or_else(|_| json!({}));

    if req.method == "GET" && path == "/api/state" {
        let cfg = load_config();
        let root = crate::current_root(&state).to_string_lossy().to_string();
        let chats = state.inner.chats.lock().unwrap().clone();
        let mut roots: Vec<String> = Vec::new();
        if !root.is_empty() {
            roots.push(root.clone());
        }
        for c in &chats {
            if let Some(r) = c.get("root").and_then(|v| v.as_str()) {
                if !r.is_empty() && !roots.iter().any(|x| x == r) {
                    roots.push(r.to_string());
                }
            }
        }
        let mut brief: Vec<Value> = Vec::new();
        for c in &chats {
            brief.push(json!({
                "id": c.get("id").cloned().unwrap_or(json!("")),
                "title": c.get("title").cloned().unwrap_or(json!("")),
                "root": c.get("root").cloned().unwrap_or(json!("")),
                "updatedAt": c.get("updatedAt").cloned().unwrap_or(json!(0)),
                "tokens": c.get("tokens").cloned().unwrap_or(json!({"in": 0, "out": 0}))
            }));
        }
        respond_json(
            stream,
            200,
            &json!({
                "version": VERSION,
                "root": root,
                "roots": roots,
                "model": cfg.model,
                "reasoning": cfg.reasoning,
                "running": !state.running_chat_ids().is_empty(),
                "running_chats": state.running_chat_ids(),
                "chats": brief
            }),
        );
        return;
    }

    if req.method == "GET" && path == "/api/shares" {
        respond_json(stream, 200, &crate::shares::list_json());
        return;
    }

    if req.method == "POST" && path == "/api/share/revoke" {
        let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        let ok = !id.is_empty() && crate::shares::revoke(&id);
        respond_json(stream, 200, &json!({"ok": ok}));
        return;
    }

    if req.method == "GET" && path == "/api/chats" {
        let chats = state.inner.chats.lock().unwrap().clone();
        respond_json(stream, 200, &json!({"chats": chats}));
        return;
    }

    if req.method == "GET" && path == "/api/models" {
        let cfg = load_config();
        match fetch_models_impl(&cfg) {
            Ok(list) => respond_json(stream, 200, &json!({"models": list})),
            Err(e) => respond_json(stream, 200, &json!({"models": [], "error": e})),
        }
        return;
    }

    if req.method == "POST" && path == "/api/chat" {
        let chat = body.get("chat").cloned().unwrap_or(Value::Null);
        if chat.get("id").and_then(|v| v.as_str()).map(|s| s.is_empty()).unwrap_or(true) {
            respond_json(stream, 400, &json!({"error": "Thiếu id cuộc trò chuyện."}));
            return;
        }
        let id = chat.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        {
            let mut list = state.inner.chats.lock().unwrap();
            if let Some(pos) = list.iter().position(|c| c.get("id").and_then(|v| v.as_str()) == Some(id.as_str())) {
                list[pos] = chat;
            } else {
                list.insert(0, chat);
            }
        }
        persist_chats(&state);
        notify_chats_changed(Some(&id));
        respond_json(stream, 200, &json!({"ok": true}));
        return;
    }

    if req.method == "POST" && path == "/api/chat/delete" {
        let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        {
            let mut list = state.inner.chats.lock().unwrap();
            list.retain(|c| c.get("id").and_then(|v| v.as_str()) != Some(id.as_str()));
        }
        persist_chats(&state);
        notify_chats_changed(Some(&id));
        respond_json(stream, 200, &json!({"ok": true}));
        return;
    }

    if req.method == "POST" && path == "/api/root" {
        let raw = body.get("root").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        let full = match PathBuf::from(&raw).canonicalize() {
            Ok(p) if p.is_dir() => p,
            _ => {
                respond_json(stream, 400, &json!({"error": "Thư mục không tồn tại trên máy."}));
                return;
            }
        };
        *state.inner.root.lock().unwrap() = full.clone();
        let mut cfg = load_config();
        if !crate::git::is_worktree_path(&full) {
            cfg.root = full.to_string_lossy().to_string();
            let _ = save_config(&cfg);
        }
        respond_json(stream, 200, &json!({"root": full.to_string_lossy()}));
        return;
    }

    if req.method == "POST" && path == "/api/settings" {
        let mut cfg = load_config();
        if let Some(m) = body.get("model").and_then(|v| v.as_str()) {
            if !m.trim().is_empty() {
                cfg.model = m.trim().to_string();
            }
        }
        if let Some(r) = body.get("reasoning").and_then(|v| v.as_str()) {
            cfg.reasoning = clean_reasoning(r);
        }
        if let Some(v) = body.get("max_requests_per_minute").and_then(|v| v.as_u64()) {
            cfg.max_requests_per_minute = (v as u32).clamp(1, 2000);
        }
        if let Some(v) = body.get("max_concurrent_requests").and_then(|v| v.as_u64()) {
            cfg.max_concurrent_requests = (v as u32).clamp(1, 64);
        }
        if let Some(v) = body.get("max_requests_per_retry").and_then(|v| v.as_u64()) {
            cfg.max_requests_per_retry = (v as u32).clamp(1, 8);
        }
        if let Some(v) = body.get("max_request_body_bytes").and_then(|v| v.as_u64()) {
            cfg.max_request_body_bytes = v.clamp(64_000, 50_000_000);
        }
        if let Some(v) = body.get("enable_context_trim").and_then(|v| v.as_bool()) {
            cfg.enable_context_trim = v;
        }
        if let Some(v) = body.get("context_trim_percent").and_then(|v| v.as_u64()) {
            cfg.context_trim_percent = (v as u32).clamp(20, 95);
        }
        if let Some(v) = body.get("approve_file_changes").and_then(|v| v.as_bool()) {
            cfg.approve_file_changes = v;
        }
        if let Some(v) = body.get("auto_self_review").and_then(|v| v.as_bool()) {
            cfg.auto_self_review = v;
        }
        if let Some(v) = body.get("enable_schedules").and_then(|v| v.as_bool()) {
            cfg.enable_schedules = v;
        }
        if let Err(e) = save_config(&cfg) {
            respond_json(stream, 500, &json!({"error": e}));
            return;
        }
        respond_json(stream, 200, &json!({
            "model": cfg.model,
            "reasoning": cfg.reasoning,
            "max_requests_per_minute": cfg.max_requests_per_minute,
            "max_concurrent_requests": cfg.max_concurrent_requests,
            "max_requests_per_retry": cfg.max_requests_per_retry,
            "max_request_body_bytes": cfg.max_request_body_bytes,
            "enable_context_trim": cfg.enable_context_trim,
            "context_trim_percent": cfg.context_trim_percent,
            "approve_file_changes": cfg.approve_file_changes,
            "auto_self_review": cfg.auto_self_review,
            "enable_schedules": cfg.enable_schedules
        }));
        return;
    }

    if req.method == "POST" && path == "/api/send" {
        let chat_id = body.get("chat_id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        if chat_id.is_empty() {
            respond_json(stream, 400, &json!({"error": "Thiếu chat_id."}));
            return;
        }
        let text = body.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        if text.is_empty() {
            respond_json(stream, 400, &json!({"error": "Tin nhắn trống."}));
            return;
        }
        let cfg = load_config();
        if cfg.api_key.trim().is_empty() {
            respond_json(stream, 400, &json!({"error": "Chưa có API Key. Nhập API Key trong app trên máy."}));
            return;
        }
        if cfg.model.trim().is_empty() {
            respond_json(stream, 400, &json!({"error": "Chưa chọn model. Nhập model trong app trên máy."}));
            return;
        }
        let history = body.get("history").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let auto_approve = body.get("auto_approve").and_then(|v| v.as_bool()).unwrap_or(false);
        // Thu muc lam viec: lay tu chat, khong co thi dung root hien tai.
        let mut root_opt: Option<PathBuf> = None;
        {
            let list = state.inner.chats.lock().unwrap();
            if let Some(c) = list.iter().find(|c| c.get("id").and_then(|v| v.as_str()) == Some(chat_id.as_str())) {
                if let Some(r) = c.get("root").and_then(|v| v.as_str()) {
                    if !r.trim().is_empty() {
                        root_opt = Some(PathBuf::from(r.trim()));
                    }
                }
            }
        }
        let root = match root_opt.and_then(|p| p.canonicalize().ok()).filter(|p| p.is_dir()) {
            Some(p) => p,
            None => crate::current_root(&state),
        };
        *state.inner.root.lock().unwrap() = root.clone();
        let ctx = match state.start_run(&chat_id) {
            Ok(c) => c,
            Err(e) => {
                respond_json(stream, 409, &json!({"error": e}));
                return;
            }
        };
        let st = state.clone();
        thread::spawn(move || {
            run_agent(None, st, cfg, root, history, text, Vec::new(), auto_approve, ctx);
        });
        respond_json(stream, 200, &json!({"ok": true}));
        return;
    }

    if req.method == "POST" && path == "/api/stop" {
        match body.get("chat_id").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            Some(cid) => state.cancel_run(&cid),
            None => {
                for cid in state.running_chat_ids() {
                    state.cancel_run(&cid);
                }
            }
        }
        respond_json(stream, 200, &json!({"ok": true}));
        return;
    }

    if req.method == "POST" && path == "/api/subagent/stop" {
        let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        let stopped = !id.is_empty() && cancel_subagent(&id);
        respond_json(stream, 200, &json!({"ok": stopped}));
        return;
    }

    if req.method == "POST" && path == "/api/confirm" {
        let ok = body.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
        let chat_id = body.get("chat_id").and_then(|v| v.as_str()).map(|s| s.to_string());
        let request_id = body.get("request_id").and_then(|v| v.as_u64());
        answer_confirm_for(&state, chat_id.as_deref(), request_id, ok);
        respond_json(stream, 200, &json!({"ok": true}));
        return;
    }

    if req.method == "POST" && path == "/api/answer" {
        let answer = body.get("answer").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let chat_id = body.get("chat_id").and_then(|v| v.as_str()).map(|s| s.to_string());
        let request_id = body.get("request_id").and_then(|v| v.as_u64());
        answer_question_for(&state, chat_id.as_deref(), request_id, answer);
        respond_json(stream, 200, &json!({"ok": true}));
        return;
    }

    respond_json(stream, 404, &json!({"error": "Không có đường dẫn này."}));
}

// ---------------------------------------------------------------------------
// Cau noi ra internet mien phi (SSH reverse tunnel: localhost.run, du phong serveo.net)
// ---------------------------------------------------------------------------

fn ssh_exe() -> String {
    #[cfg(windows)]
    {
        if let Ok(root) = std::env::var("SystemRoot") {
            let p = PathBuf::from(&root).join("System32").join("OpenSSH").join("ssh.exe");
            if p.is_file() {
                return p.to_string_lossy().to_string();
            }
        }
    }
    "ssh".to_string()
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for ch in chars.by_ref() {
                    if ch.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn extract_tunnel_url(s: &str) -> Option<String> {
    let s = strip_ansi(s);
    let mut rest = s.as_str();
    while let Some(i) = rest.find("https://") {
        let tail = &rest[i..];
        let end = tail
            .find(|c: char| c.is_whitespace() || c == '|' || c == '"' || c == '\'' || c == ',' || c == ')')
            .unwrap_or(tail.len());
        let u = tail[..end].trim_end_matches(&['.', ',', ')'][..]);
        if u.ends_with(".serveousercontent.com")
            || u.ends_with(".serveo.net")
            || u.ends_with(".lhr.life")
            || u.ends_with(".trycloudflare.com")
        {
            return Some(u.to_string());
        }
        rest = &tail[8..];
    }
    None
}

fn tunnel_alive(url: &str) -> bool {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout(Duration::from_secs(8))
        .build();
    match agent
        .get(&format!("{url}/api/ping"))
        .set("User-Agent", &format!("Dyllo-Agent/{VERSION}"))
        .set("serveo-skip-browser-warning", "true")
        .call()
    {
        Ok(r) => r.status() == 200,
        Err(_) => false,
    }
}

fn ssh_keygen_exe() -> String {
    #[cfg(windows)]
    {
        if let Ok(root) = std::env::var("SystemRoot") {
            let p = PathBuf::from(&root)
                .join("System32")
                .join("OpenSSH")
                .join("ssh-keygen.exe");
            if p.is_file() {
                return p.to_string_lossy().to_string();
            }
        }
    }
    "ssh-keygen".to_string()
}

fn ensure_serveo_key() -> Option<PathBuf> {
    let dir = std::env::var("APPDATA")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .map(|v| PathBuf::from(v).join("Dyllo Agent"))
        .unwrap_or_else(|| PathBuf::from("."));
    let _ = std::fs::create_dir_all(&dir);
    let key = dir.join("serveo_key");
    if !key.is_file() {
        let mut cmd = Command::new(ssh_keygen_exe());
        cmd.arg("-t")
            .arg("ed25519")
            .arg("-N")
            .arg("")
            .arg("-C")
            .arg("dyllo-agent")
            .arg("-f")
            .arg(&key)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        if cmd.status().map(|s| s.success()).unwrap_or(false) && key.is_file() {
            return Some(key);
        }
        return None;
    }
    Some(key)
}

fn extract_registration_url(s: &str) -> Option<String> {
    let s = strip_ansi(s);
    let i = s.find("https://console.serveo.net/ssh/keys?add=")?;
    let tail = &s[i..];
    let end = tail
        .find(|c: char| c.is_whitespace() || c == '"' || c == '\'')
        .unwrap_or(tail.len());
    Some(tail[..end].trim_end_matches(&['.', ',', ')'][..]).to_string())
}

fn spawn_ssh_tunnel(
    host: &str,
    user: Option<&str>,
    key: Option<&Path>,
    remote: &str,
) -> Result<(Child, mpsc::Receiver<String>), String> {
    let mut cmd = Command::new(ssh_exe());
    if let Some(u) = user {
        cmd.arg("-l").arg(u);
    }
    if let Some(k) = key {
        cmd.arg("-i").arg(k).args(["-o", "IdentitiesOnly=yes"]);
    }
    cmd.arg("-T")
        .args(["-o", "StrictHostKeyChecking=accept-new"])
        .args(["-o", "UserKnownHostsFile=NUL"])
        .args(["-o", "GlobalKnownHostsFile=NUL"])
        .args(["-o", "ConnectTimeout=15"])
        .args(["-o", "ServerAliveInterval=15"])
        .args(["-o", "ExitOnForwardFailure=yes"])
        .arg("-R")
        .arg(remote)
        .arg(host)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| format!("Không chạy được ssh.exe (OpenSSH): {e}"))?;
    let (tx, rx) = mpsc::channel::<String>();
    let mut readers: Vec<Box<dyn Read + Send>> = Vec::new();
    if let Some(out) = child.stdout.take() {
        readers.push(Box::new(out));
    }
    if let Some(err) = child.stderr.take() {
        readers.push(Box::new(err));
    }
    for r in readers {
        let tx = tx.clone();
        thread::spawn(move || {
            use std::io::{BufRead, BufReader};
            for line in BufReader::new(r).lines().map_while(|l| l.ok()) {
                let clean = strip_ansi(&line);
                let low = clean.to_ascii_lowercase();
                if low.contains("remote port forwarding failed")
                    || low.contains("permission denied")
                    || low.starts_with("error:")
                    || low.contains("connection refused")
                    || low.contains("could not resolve")
                    || low.contains("timed out")
                {
                    let e = clean.trim().trim_start_matches("Error:").trim().to_string();
                    let _ = tx.send(format!("err:{e}"));
                }
                if let Some(reg) = extract_registration_url(&line) {
                    let _ = tx.send(format!("reg:{reg}"));
                }
                if let Some(u) = extract_tunnel_url(&line) {
                    let _ = tx.send(format!("url:{u}"));
                }
            }
        });
    }
    Ok((child, rx))
}

fn attempt_tunnel(
    host: &str,
    user: Option<&str>,
    key: Option<&Path>,
    remote: &str,
) -> Result<(Child, String), (Option<String>, String)> {
    let (mut child, rx) = spawn_ssh_tunnel(host, user, key, remote).map_err(|e| (None, e))?;
    let mut url: Option<String> = None;
    let mut last_err: Option<String> = None;
    let mut waited = 0u64;
    while waited < 25_000 {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(msg) => {
                if let Some(e) = msg.strip_prefix("err:") {
                    last_err = Some(e.to_string());
                }
                if let Some(reg) = msg.strip_prefix("reg:") {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err((Some(reg.to_string()), "Serveo: khóa chưa đăng ký".to_string()));
                }
                if let Some(u) = msg.strip_prefix("url:") {
                    url = Some(u.to_string());
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                waited += 500;
                if let Ok(Some(_)) = child.try_wait() {
                    let _ = child.wait();
                    let why = last_err.unwrap_or_else(|| "ssh thoát sớm".to_string());
                    return Err((None, format!("{host}: {why}")));
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    if let Some(u) = url {
        for _ in 0..20 {
            if tunnel_alive(&u) {
                return Ok((child, u));
            }
            if let Ok(Some(_)) = child.try_wait() {
                break;
            }
            thread::sleep(Duration::from_millis(1000));
        }
        let _ = child.kill();
        let _ = child.wait();
        Err((None, format!("{host}: không mở được liên kết")))
    } else {
        let _ = child.kill();
        let _ = child.wait();
        let why = last_err.unwrap_or_else(|| "không có liên kết".to_string());
        Err((None, format!("{host}: {why}")))
    }
}

fn tray_tip(text: &str) {
    if let Some(app) = APP.get() {
        if let Some(tray) = app.tray_by_id("dyllo-tray") {
            let mut t: String = text.chars().take(120).collect();
            if t.is_empty() {
                t = "Dyllo Agent".to_string();
            }
            let _ = tray.set_tooltip(Some(t));
        }
    }
}

fn desktop_notify(app: &AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    let _ = app.notification().builder().title(title).body(body).show();
}

fn emit_tunnel(app: Option<&AppHandle>, url: &str, on: bool, status: &str, error: &str, msg: &str) {
    let payload = json!({
        "type": "tunnel",
        "url": url,
        "on": on,
        "status": status,
        "error": error,
        "notify": !msg.is_empty(),
        "message": msg,
    });
    if let Some(a) = app {
        let _ = a.emit("dyllo-event", payload.clone());
        if !msg.is_empty() {
            desktop_notify(a, "Dyllo Agent - truy cập từ xa", msg);
        }
    }
    crate::bus_broadcast(&payload);
    if status == "error" {
        tray_tip(&format!("Dyllo Agent - Lỗi Serveo: {error}"));
    } else {
        tray_tip("Dyllo Agent");
    }
}

fn tunnel_name(token: &str) -> String {
    let short: String = token.chars().filter(|c| c.is_ascii_alphanumeric()).take(12).collect();
    if short.is_empty() {
        "dyllo-agent".to_string()
    } else {
        format!("dyllo-{}", short.to_lowercase())
    }
}

// Thu mo dung ten co dinh (chi dung lai duoc khi Serveo khong con giu ten cu).
fn try_fixed_host(port: u16, key: &Path, name: &str) -> Result<(Child, String), (Option<String>, String)> {
    attempt_tunnel("serveo.net", None, Some(key), &format!("{name}:80:127.0.0.1:{port}"))
}

// Thu mo mot lien ket moi. Tra ve (url, ghi chu loi cua cac lan thu truoc do).
fn attempt_start() -> Result<(String, String), String> {
    let _guard = attempt_lock().lock().unwrap();
    let s = served()
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Máy chủ web chưa chạy. Bật lại app (và bật máy chủ web trong config.json).".to_string())?;
    {
        let t = tunnel().lock().unwrap();
        if t.want && !t.url.is_empty() && t.child.is_some() {
            return Ok((t.url.clone(), String::new()));
        }
    }
    let key = ensure_serveo_key();
    let name = tunnel_name(&s.token);
    let plain = format!("80:127.0.0.1:{}", s.port);
    let mut attempts: Vec<(&str, Option<&str>, Option<&Path>, String)> = Vec::new();
    if let Some(k) = key.as_deref() {
        attempts.push(("serveo.net", None, Some(k), format!("{name}:80:127.0.0.1:{}", s.port)));
        attempts.push(("serveo.net", None, Some(k), plain.clone()));
    }
    attempts.push(("serveo.net", None, None, plain.clone()));
    attempts.push(("localhost.run", Some("nokey"), None, plain));
    let mut errors: Vec<String> = Vec::new();
    let mut unregistered = false;
    for (host, user, k, remote) in attempts {
        if !tunnel().lock().unwrap().want {
            return Err("Đã tắt truy cập từ xa.".to_string());
        }
        if unregistered && k.is_some() {
            continue;
        }
        match attempt_tunnel(host, user, k, &remote) {
            Ok((child, u)) => {
                let mut t = tunnel().lock().unwrap();
                if !t.want {
                    let mut c = child;
                    let _ = c.kill();
                    let _ = c.wait();
                    return Err("Đã tắt truy cập từ xa.".to_string());
                }
                if k.is_some() {
                    serveo_reg().lock().unwrap().clear();
                }
                t.child = Some(child);
                t.url = u.clone();
                t.status = "on".to_string();
                t.error.clear();
                drop(t);
                return Ok((u, errors.join("; ")));
            }
            Err((reg, err)) => {
                if let Some(r) = reg {
                    *serveo_reg().lock().unwrap() = r;
                    unregistered = true;
                }
                errors.push(err);
            }
        }
    }
    Err(format!("Serveo từ chối hoặc không kết nối được ({}).", errors.join("; ")))
}

// Tu bat lai khi ssh/Serveo hết hạn (~30 phút) hoặc mất mạng.
fn spawn_watchdog() {
    static ONCE: OnceLock<()> = OnceLock::new();
    if ONCE.set(()).is_err() {
        return;
    }
    thread::spawn(move || {
        let mut ticks: u32 = 0;
        let mut ping_fails: u32 = 0;
        let mut fails: u32 = 0;
        let mut next_try = Instant::now();
        let mut last_url = String::new();
        let mut last_notified = String::new();
        loop {
            thread::sleep(Duration::from_secs(5));
            let app = match APP.get() {
                Some(a) => a.clone(),
                None => continue,
            };
            let alive;
            let url;
            {
                let mut t = tunnel().lock().unwrap();
                if !t.want {
                    ticks = 0;
                    ping_fails = 0;
                    fails = 0;
                    next_try = Instant::now();
                    last_url.clear();
                    last_notified.clear();
                    continue;
                }
                alive = match t.child.as_mut() {
                    Some(c) => match c.try_wait() {
                        Ok(None) => true,
                        _ => {
                            let _ = c.kill();
                            let _ = c.wait();
                            t.child = None;
                            false
                        }
                    },
                    None => false,
                };
                if !alive {
                    t.child = None;
                    t.url.clear();
                    if t.status != "error" && t.status != "restarting" {
                        t.status = "restarting".to_string();
                        t.error.clear();
                    }
                }
                url = t.url.clone();
            }
            if alive {
                last_url = url.clone();
                fails = 0;
                next_try = Instant::now();
                ticks = ticks.wrapping_add(1);
                if ticks % 6 == 0 {
                    let token = served().lock().unwrap().as_ref().map(|s| s.token.clone()).unwrap_or_default();
                    let name = tunnel_name(&token);
                    let fixed_base = format!("https://{name}.serveousercontent.com");
                    // Dang chay lien ket tam: thinh thoang thu lai ten co dinh.
                    if !url.starts_with(&fixed_base) && serveo_reg().lock().unwrap().is_empty() {
                        let sinfo = served().lock().unwrap().clone();
                        if let (Some(s), Some(key)) = (sinfo, ensure_serveo_key()) {
                            match try_fixed_host(s.port, &key, &name) {
                                Ok((new_child, new_u)) => {
                                    let mut t = tunnel().lock().unwrap();
                                    if t.want {
                                        if let Some(mut old) = t.child.replace(new_child) {
                                            let _ = old.kill();
                                            let _ = old.wait();
                                        }
                                        t.url = new_u.clone();
                                        t.status = "on".to_string();
                                        t.error.clear();
                                        drop(t);
                                        serveo_reg().lock().unwrap().clear();
                                        last_url = new_u.clone();
                                        ticks = 0;
                                        ping_fails = 0;
                                        let msg = format!("Đã khôi phục liên kết cố định: {new_u}/t/{token}");
                                        emit_tunnel(Some(&app), &new_u, true, "on", "", &msg);
                                        continue;
                                    }
                                    let mut c = new_child;
                                    let _ = c.kill();
                                    let _ = c.wait();
                                }
                                Err((Some(reg), _)) => {
                                    *serveo_reg().lock().unwrap() = reg;
                                }
                                Err((None, _)) => {}
                            }
                        }
                    }
                    if tunnel_alive(&url) {
                        ping_fails = 0;
                    } else {
                        ping_fails += 1;
                        if ping_fails >= 2 {
                            ping_fails = 0;
                            let mut t = tunnel().lock().unwrap();
                            if t.want {
                                if let Some(mut c) = t.child.take() {
                                    let _ = c.kill();
                                    let _ = c.wait();
                                    t.url.clear();
                                    t.status = "restarting".to_string();
                                    t.error.clear();
                                }
                            }
                        }
                    }
                }
                continue;
            }
            if Instant::now() < next_try {
                continue;
            }
            emit_tunnel(Some(&app), "", true, "restarting", "", "");
            match attempt_start() {
                Ok((u, note)) => {
                    fails = 0;
                    last_notified.clear();
                    let mut msg = String::new();
                    if !last_url.is_empty() && last_url != u {
                        let token = served().lock().unwrap().as_ref().map(|s| s.token.clone()).unwrap_or_default();
                        let why = if note.is_empty() {
                            String::new()
                        } else {
                            format!(" Lý do: {note}.")
                        };
                        msg = format!("Serveo không nhận lại liên kết cũ.{why} Liên kết tạm mới: {u}/t/{token}. App sẽ tự thử lại liên kết cố định.");
                    }
                    last_url = u.clone();
                    emit_tunnel(Some(&app), &u, true, "on", "", &msg);
                }
                Err(e) => {
                    let was_told = e == last_notified || e == "Đã tắt truy cập từ xa.";
                    fails = fails.saturating_add(1);
                    let wait = match fails {
                        1 => 5,
                        2 => 10,
                        3 => 20,
                        _ => 30,
                    };
                    next_try = Instant::now() + Duration::from_secs(wait);
                    {
                        let mut t = tunnel().lock().unwrap();
                        t.status = "error".to_string();
                        t.error = e.clone();
                    }
                    let msg = if was_told {
                        String::new()
                    } else {
                        last_notified = e.clone();
                        format!("Serveo từ chối hoặc lỗi: {e} App sẽ tự thử lại sau {wait} giây.")
                    };
                    emit_tunnel(Some(&app), "", true, "error", &e, &msg);
                }
            }
        }
    });
}

pub fn tunnel_start(app: &AppHandle) -> Result<Value, String> {
    {
        let mut t = tunnel().lock().unwrap();
        t.want = true;
        // Nho trang thai dang bat de lan mo app sau tu bat lai.
        let mut cfg = load_config();
        if !cfg.tunnel_on {
            cfg.tunnel_on = true;
            let _ = save_config(&cfg);
        }
        if !t.url.is_empty() && t.child.is_some() {
            return Ok(json!({"url": t.url}));
        }
        t.status = "starting".to_string();
        t.error.clear();
    }
    spawn_watchdog();
    match attempt_start() {
        Ok((u, note)) => {
            let mut msg = String::new();
            if !note.is_empty() && serveo_reg().lock().unwrap().is_empty() {
                let token = served().lock().unwrap().as_ref().map(|s| s.token.clone()).unwrap_or_default();
                msg = format!("Serveo không nhận tên cố định ({note}). Đang dùng liên kết tạm: {u}/t/{token}. App sẽ tự thử lại liên kết cố định.");
            }
            emit_tunnel(Some(app), &u, true, "on", "", &msg);
            Ok(json!({"url": u}))
        }
        Err(e) => {
            {
                let mut t = tunnel().lock().unwrap();
                t.status = "error".to_string();
                t.error = e.clone();
            }
            emit_tunnel(Some(app), "", true, "error", &e, "");
            Err(e)
        }
    }
}

pub fn tunnel_stop() {
    stop_tunnel(true);
}

// persist = true: nguoi dung bam tat trong Cai dat, nho trang thai tat.
// persist = false: chi tat tien trinh ssh khi thoat app.
fn stop_tunnel(persist: bool) {
    {
        let mut t = tunnel().lock().unwrap();
        t.want = false;
        if let Some(mut c) = t.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        t.url.clear();
        t.status.clear();
        t.error.clear();
    }
    if persist {
        let mut cfg = load_config();
        if cfg.tunnel_on {
            cfg.tunnel_on = false;
            let _ = save_config(&cfg);
        }
    }
    emit_tunnel(APP.get(), "", false, "", "", "");
}

#[allow(dead_code)]
fn _keep_emit_used(app: &AppHandle) {
    emit(Some(app), json!({"type": "noop"}));
}
