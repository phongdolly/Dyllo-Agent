// Dyllo Agent - ket noi ung dung qua OAuth (Notion, Slack, Gmail) va cong cu ung dung.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn config_dir() -> PathBuf {
    match std::env::var("APPDATA") {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v).join("Dyllo Agent"),
        _ => PathBuf::from("."),
    }
}
fn store_path() -> PathBuf {
    config_dir().join("oauth.json")
}

#[derive(Clone, Copy)]
struct Provider {
    key: &'static str,
    label: &'static str,
    auth_url: &'static str,
    token_url: &'static str,
    scope: &'static str,
    extra_auth: &'static [(&'static str, &'static str)],
    hint: &'static str,
    console_url: &'static str,
}

const PROVIDERS: &[Provider] = &[
    Provider {
        key: "notion",
        label: "Notion",
        auth_url: "https://api.notion.com/v1/oauth/authorize",
        token_url: "https://api.notion.com/v1/oauth/token",
        scope: "",
        extra_auth: &[("owner", "user")],
        hint: "Tạo Internal Integration tại notion.so/my-integrations, chép OAuth Client ID và Client Secret, rồi chia sẻ trang với integration. Trang tạo ứng dụng: https://www.notion.so/my-integrations",
        console_url: "https://www.notion.so/my-integrations",
    },
    Provider {
        key: "slack",
        label: "Slack",
        auth_url: "https://slack.com/oauth/v2/authorize",
        token_url: "https://slack.com/api/oauth.v2.access",
        scope: "channels:read,channels:history,groups:read,chat:write,users:read,im:read,im:write",
        extra_auth: &[],
        hint: "Tạo Slack App tại api.slack.com/apps, thêm Redirect URL bên dưới, thêm OAuth Scopes (channels:read, channels:history, groups:read, chat:write, users:read, im:read, im:write) rồi chép Client ID và Client Secret. Trang tạo ứng dụng: https://api.slack.com/apps",
        console_url: "https://api.slack.com/apps",
    },
    Provider {
        key: "google",
        label: "Gmail (Google)",
        auth_url: "https://accounts.google.com/o/oauth2/v2/auth",
        token_url: "https://oauth2.googleapis.com/token",
        scope: "openid email https://www.googleapis.com/auth/gmail.readonly https://www.googleapis.com/auth/gmail.send https://www.googleapis.com/auth/gmail.modify",
        extra_auth: &[("access_type", "offline"), ("prompt", "consent")],
        hint: "Tạo OAuth Client (loại Web) trong Google Cloud Console, thêm Redirect URI bên dưới, bật Gmail API rồi chép Client ID và Client Secret. Trang tạo ứng dụng: https://console.cloud.google.com/apis/credentials",
        console_url: "https://console.cloud.google.com/apis/credentials",
    },
];

fn provider(key: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.key == key)
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

// ---------------------------------------------------------------------------
// Luu tru (client secret + token ma hoa bang DPAPI)
// ---------------------------------------------------------------------------

fn load_store() -> Value {
    fs::read_to_string(store_path())
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .filter(|v| v.is_object())
        .unwrap_or_else(|| json!({"apps": {}}))
}

fn save_store(v: &Value) -> Result<(), String> {
    fs::create_dir_all(config_dir()).map_err(|e| format!("Không tạo được thư mục cấu hình: {e}"))?;
    let text = serde_json::to_string_pretty(v).unwrap_or_default();
    fs::write(store_path(), text + "\n").map_err(|e| format!("Không ghi được oauth.json: {e}"))
}

fn app_cfg(store: &Value, key: &str) -> Value {
    store
        .pointer(&format!("/apps/{key}"))
        .cloned()
        .unwrap_or_else(|| json!({}))
}

fn get_secret(cfg: &Value, field: &str) -> String {
    crate::unprotect_key(cfg.get(field).and_then(|v| v.as_str()).unwrap_or(""))
}

// ---------------------------------------------------------------------------
// Phien dang nhap dang cho (state -> ung dung)
// ---------------------------------------------------------------------------

struct Pending {
    provider: String,
    redirect: String,
    at: u64,
}

static PENDING: OnceLock<Mutex<HashMap<String, Pending>>> = OnceLock::new();

fn pending() -> &'static Mutex<HashMap<String, Pending>> {
    PENDING.get_or_init(|| Mutex::new(HashMap::new()))
}

fn rand_state() -> String {
    static N: AtomicU64 = AtomicU64::new(1);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut v = t
        ^ N.fetch_add(1, Ordering::SeqCst).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ ((std::process::id() as u64) << 21);
    let mut s = String::new();
    for _ in 0..4 {
        v ^= v << 13;
        v ^= v >> 7;
        v ^= v << 17;
        s.push_str(&format!("{:08x}", (v >> 16) as u32));
    }
    s
}

fn prune_pending() {
    let now = crate::now_millis();
    let mut map = pending().lock().unwrap_or_else(|e| e.into_inner());
    map.retain(|_, p| now.saturating_sub(p.at) < 10 * 60 * 1000);
}

// ---------------------------------------------------------------------------
// HTTP helpers
// ---------------------------------------------------------------------------

fn post_form(url: &str, headers: &[(&str, String)], form: &[(&str, &str)]) -> Result<Value, String> {
    let body: Vec<String> = form
        .iter()
        .map(|(k, v)| format!("{}={}", crate::net::url_encode(k), crate::net::url_encode(v)))
        .collect();
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(40))
        .build();
    let mut req = agent
        .post(url)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .set("Accept", "application/json")
        .set("User-Agent", &format!("Dyllo-Agent/{VERSION}"));
    for (k, v) in headers {
        req = req.set(k, v);
    }
    let read_body = |r: ureq::Response, cap: u64| -> String {
        let mut s = String::new();
        let _ = r.into_reader().take(cap).read_to_string(&mut s);
        s
    };
    match req.send_string(&body.join("&")) {
        Ok(r) => {
            let s = read_body(r, 2_000_000);
            serde_json::from_str(&s).map_err(|_| {
                format!("Dịch vụ trả dữ liệu không đúng: {}", s.chars().take(200).collect::<String>())
            })
        }
        Err(ureq::Error::Status(code, r)) => {
            let s = read_body(r, 4000);
            Err(format!("HTTP {code}: {}", s.chars().take(300).collect::<String>()))
        }
        Err(e) => Err(format!("Không kết nối được dịch vụ: {e}")),
    }
}

fn http_json(
    method: &str,
    url: &str,
    token: &str,
    headers: &[(&str, &str)],
    body: Option<&Value>,
    timeout: u64,
) -> Result<Value, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(timeout))
        .build();
    let mut req = agent
        .request(method, url)
        .set("Accept", "application/json")
        .set("User-Agent", &format!("Dyllo-Agent/{VERSION}"));
    if !token.is_empty() {
        req = req.set("Authorization", &format!("Bearer {token}"));
    }
    for (k, v) in headers {
        req = req.set(k, v);
    }
    let resp = match body {
        Some(b) => req.set("Content-Type", "application/json").send_string(&b.to_string()),
        None => req.call(),
    };
    let (status, text, ctype) = match resp {
        Ok(r) => {
            let ct = r.header("content-type").unwrap_or("").to_string();
            let mut s = String::new();
            let _ = r.into_reader().take(3_000_000).read_to_string(&mut s);
            (200u16, s, ct)
        }
        Err(ureq::Error::Status(code, r)) => {
            let ct = r.header("content-type").unwrap_or("").to_string();
            let mut s = String::new();
            let _ = r.into_reader().take(6000).read_to_string(&mut s);
            (code, s, ct)
        }
        Err(e) => return Err(format!("Không kết nối được dịch vụ: {e}")),
    };
    if !(200..300).contains(&status) {
        let msg = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| {
                v.pointer("/error/message")
                    .or_else(|| v.get("error_description"))
                    .or_else(|| v.get("error"))
                    .or_else(|| v.get("message"))
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| text.chars().take(240).collect());
        return Err(format!("HTTP {status}: {msg}"));
    }
    if !text.trim().is_empty() && (ctype.contains("json") || text.trim_start().starts_with('{') || text.trim_start().starts_with('[')) {
        serde_json::from_str::<Value>(text.trim()).map_err(|e| format!("Dữ liệu trả về không đúng: {e}"))
    } else {
        Ok(json!({"text": text}))
    }
}

// ---------------------------------------------------------------------------
// Bat dau dang nhap + nhan callback + luu token
// ---------------------------------------------------------------------------

pub fn start(key: &str) -> Result<Value, String> {
    let p = provider(key).ok_or("Ứng dụng không được hỗ trợ.")?;
    let store = load_store();
    let cfg = app_cfg(&store, key);
    let client_id = cfg.get("client_id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let client_secret = get_secret(&cfg, "client_secret");
    if client_id.is_empty() || client_secret.is_empty() {
        return Err(format!(
            "Chưa nhập Client ID / Client Secret cho {}. Bấm “Cấu hình” để nhập trước.",
            p.label
        ));
    }
    let base = crate::server::local_base();
    if base.is_empty() {
        return Err("Máy chủ web nội bộ chưa chạy nên không nhận được phản hồi đăng nhập. Kiểm tra Cài đặt > Máy chủ web.".into());
    }
    let redirect = format!("{base}/oauth/callback");
    let state = rand_state();
    prune_pending();
    pending().lock().unwrap_or_else(|e| e.into_inner()).insert(
        state.clone(),
        Pending { provider: key.to_string(), redirect: redirect.clone(), at: crate::now_millis() },
    );
    let mut url = format!(
        "{}?response_type=code&client_id={}&redirect_uri={}&state={}",
        p.auth_url,
        crate::net::url_encode(&client_id),
        crate::net::url_encode(&redirect),
        state
    );
    if !p.scope.is_empty() {
        url.push_str(&format!("&scope={}", crate::net::url_encode(p.scope)));
    }
    for (k, v) in p.extra_auth {
        url.push_str(&format!("&{k}={}", crate::net::url_encode(v)));
    }
    let _ = crate::net::browser_open(&url);
    Ok(json!({"url": url, "redirect_uri": redirect}))
}

fn page_html(title: &str, msg: &str, ok: bool) -> String {
    let color = if ok { "#5ee6a8" } else { "#ff7a8a" };
    format!(
        "<!doctype html><html lang=\"vi\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{title}</title></head><body style=\"font-family:Segoe UI,system-ui,sans-serif;background:#0a0f1c;color:#e6edf8;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0\"><div style=\"max-width:480px;padding:28px;text-align:center\"><h1 style=\"font-size:22px;color:{color}\">{title}</h1><p style=\"color:#9fb0cf;line-height:1.6\">{msg}</p><p style=\"color:#9fb0cf\">Bạn có thể đóng tab này và quay lại Dyllo Agent.</p></div></body></html>"
    )
}

fn email_from_token(access: &str) -> Option<String> {
    let v = http_json("GET", "https://www.googleapis.com/oauth2/v3/userinfo", access, &[], None, 20).ok()?;
    v.get("email").and_then(|x| x.as_str()).map(|s| s.to_string())
}

type TokenSet = (String, String, u64, String, Value);

fn exchange(p: &Provider, redirect: &str, code: &str) -> Result<TokenSet, String> {
    let store = load_store();
    let cfg = app_cfg(&store, p.key);
    let client_id = cfg.get("client_id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let client_secret = get_secret(&cfg, "client_secret");
    if p.key == "notion" {
        let basic = crate::net::b64_std(format!("{client_id}:{client_secret}").as_bytes());
        let v = post_form(
            p.token_url,
            &[("Authorization", format!("Basic {basic}"))],
            &[("grant_type", "authorization_code"), ("code", code), ("redirect_uri", redirect)],
        )?;
        let access = v.get("access_token").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if access.is_empty() {
            return Err(format!(
                "Notion không trả access token: {}",
                v.to_string().chars().take(200).collect::<String>()
            ));
        }
        let ws = v.get("workspace_name").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let bot = v.get("bot_id").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let label = if ws.is_empty() { "Notion".to_string() } else { format!("Notion · {ws}") };
        return Ok((access, String::new(), 0, label, json!({"bot_id": bot, "workspace_name": ws})));
    }
    if p.key == "slack" {
        let v = post_form(
            p.token_url,
            &[],
            &[
                ("client_id", &client_id),
                ("client_secret", &client_secret),
                ("code", code),
                ("redirect_uri", redirect),
            ],
        )?;
        if v.get("ok").and_then(|x| x.as_bool()) != Some(true) {
            return Err(format!(
                "Slack báo lỗi: {}",
                v.get("error").and_then(|x| x.as_str()).unwrap_or("không rõ")
            ));
        }
        let access = v.get("access_token").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if access.is_empty() {
            return Err("Slack không trả access token. Kiểm tra OAuth Scopes của ứng dụng.".into());
        }
        let team = v.pointer("/team/name").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let team_id = v.pointer("/team/id").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let bot_user = v.get("bot_user_id").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let label = if team.is_empty() { "Slack".to_string() } else { format!("Slack · {team}") };
        return Ok((
            access,
            String::new(),
            0,
            label,
            json!({"team_id": team_id, "team_name": team, "bot_user_id": bot_user}),
        ));
    }
    // google
    let v = post_form(
        p.token_url,
        &[],
        &[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("client_id", &client_id),
            ("client_secret", &client_secret),
            ("redirect_uri", redirect),
        ],
    )?;
    let access = v.get("access_token").and_then(|x| x.as_str()).unwrap_or("").to_string();
    if access.is_empty() {
        return Err(format!(
            "Google không trả access token: {}",
            v.get("error_description").and_then(|x| x.as_str()).unwrap_or("không rõ")
        ));
    }
    let refresh = v.get("refresh_token").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let expires = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600);
    let email = email_from_token(&access).unwrap_or_default();
    let label = if email.is_empty() { "Gmail".to_string() } else { format!("Gmail · {email}") };
    Ok((access, refresh, expires, label, json!({"email": email})))
}

fn tools_hint(key: &str) -> &'static str {
    match key {
        "notion" => "notion_search, notion_read_page, notion_create_page",
        "slack" => "slack_list_channels, slack_read_messages, slack_post_message",
        _ => "gmail_search, gmail_read, gmail_send",
    }
}

pub fn handle_callback(query: &HashMap<String, String>) -> (u16, String) {
    if let Some(err) = query.get("error") {
        let d = query.get("error_description").cloned().unwrap_or_default();
        return (
            200,
            page_html("Chưa kết nối được", &format!("Ứng dụng báo: {} {}", escape_html(err), escape_html(&d)), false),
        );
    }
    let state = query.get("state").cloned().unwrap_or_default();
    let code = query.get("code").cloned().unwrap_or_default();
    if state.is_empty() || code.is_empty() {
        return (400, page_html("Thiếu thông tin", "Phản hồi đăng nhập không có mã code hoặc state.", false));
    }
    prune_pending();
    let pend = pending().lock().unwrap_or_else(|e| e.into_inner()).remove(&state);
    let Some(pend) = pend else {
        return (400, page_html("Phiên đăng nhập hết hạn", "Hãy bấm Kết nối lại trong Dyllo Agent.", false));
    };
    let Some(p) = provider(&pend.provider) else {
        return (400, page_html("Ứng dụng không hỗ trợ", "", false));
    };
    match exchange(p, &pend.redirect, &code) {
        Ok((access, refresh, expires_in, label, extra)) => {
            let mut store = load_store();
            if !store.get("apps").map(|v| v.is_object()).unwrap_or(false) {
                store["apps"] = json!({});
            }
            let old = app_cfg(&store, p.key);
            let cid = old.get("client_id").cloned().unwrap_or(json!(""));
            let sec = old.get("client_secret").cloned().unwrap_or(json!(""));
            store["apps"][p.key] = json!({
                "client_id": cid,
                "client_secret": sec,
                "access_token": crate::protect_key(&access).unwrap_or_default(),
                "refresh_token": if refresh.is_empty() { String::new() } else { crate::protect_key(&refresh).unwrap_or_default() },
                "expires_at": if expires_in > 0 { crate::now_millis() + expires_in * 1000 } else { 0 },
                "label": label,
                "connected_at": crate::now_millis(),
                "extra": extra
            });
            if let Err(e) = save_store(&store) {
                return (500, page_html("Không lưu được kết nối", &escape_html(&e), false));
            }
            (
                200,
                page_html(
                    &format!("Đã kết nối {}", p.label),
                    &format!(
                        "{} đã sẵn sàng. Dyllo Agent dùng được các công cụ: {}.",
                        escape_html(p.label),
                        tools_hint(p.key)
                    ),
                    true,
                ),
            )
        }
        Err(e) => (200, page_html("Chưa kết nối được", &escape_html(&e), false)),
    }
}

pub fn status() -> Value {
    prune_pending();
    let store = load_store();
    let base = crate::server::local_base();
    let redirect = if base.is_empty() {
        "http://localhost:4870/oauth/callback".to_string()
    } else {
        format!("{base}/oauth/callback")
    };
    let mut out = Vec::new();
    for p in PROVIDERS {
        let cfg = app_cfg(&store, p.key);
        let client_id = cfg.get("client_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let has_secret = !get_secret(&cfg, "client_secret").is_empty();
        let connected = !get_secret(&cfg, "access_token").is_empty();
        let waiting = pending()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .any(|x| x.provider == p.key);
        out.push(json!({
            "key": p.key,
            "label": p.label,
            "has_client": !client_id.is_empty() && has_secret,
            "client_id": client_id,
            "has_secret": has_secret,
            "connected": connected,
            "label_account": cfg.get("label").and_then(|v| v.as_str()).unwrap_or(""),
            "hint": p.hint,
            "console_url": p.console_url,
            "waiting": waiting
        }));
    }
    json!({"providers": out, "redirect_uri": redirect})
}

// Huong dan 1 nut: mo trang tao ung dung + chep san Redirect URI + mo trang dang nhap neu da cau hinh.
pub fn guided_start(key: &str, open_console: bool) -> Result<Value, String> {
    let p = provider(key).ok_or("Ứng dụng không được hỗ trợ.")?;
    let store = load_store();
    let cfg = app_cfg(&store, key);
    let client_id = cfg.get("client_id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let has_secret = !get_secret(&cfg, "client_secret").is_empty();
    let base = crate::server::local_base();
    let redirect = if base.is_empty() {
        "http://localhost:4870/oauth/callback".to_string()
    } else {
        format!("{base}/oauth/callback")
    };
    let configured = !client_id.is_empty() && has_secret;
    let mut notes: Vec<String> = Vec::new();
    if open_console {
        let _ = crate::net::browser_open(p.console_url);
        notes.push(format!("Đã mở trang tạo ứng dụng {} trong trình duyệt.", p.label));
    }
    let mut auth_url = String::new();
    if configured {
        let r = start(key)?;
        auth_url = r.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
        notes.push("Đã mở trang đăng nhập OAuth. Hoàn tất đăng nhập trên trình duyệt rồi quay lại Dyllo.".to_string());
    } else {
        notes.push(format!("Chưa có Client ID/Secret cho {}. Làm theo 3 bước: 1) Bấm “Mở trang tạo ứng dụng” ({}); 2) Thêm Redirect URI bên dưới vào ứng dụng; 3) Dán Client ID + Client Secret rồi bấm “Lưu & Kết nối”.", p.label, p.console_url));
    }
    Ok(json!({
        "key": p.key,
        "label": p.label,
        "configured": configured,
        "redirect_uri": redirect,
        "console_url": p.console_url,
        "auth_url": auth_url,
        "steps": [
            "1. Mở trang tạo ứng dụng của dịch vụ (nút bên dưới) và tạo OAuth App / Client.",
            format!("2. Thêm Redirect URI chính xác: {}", redirect),
            "3. Dán Client ID và Client Secret vào ô bên dưới, bấm “Lưu & Kết nối”.",
            "4. Đăng nhập và bấm Cho phép trên trang của dịch vụ; quay lại Dyllo, thẻ sẽ báo Đã kết nối."
        ],
        "notes": notes
    }))
}

pub fn save_client(key: &str, client_id: &str, client_secret: &str) -> Result<Value, String> {
    let p = provider(key).ok_or("Ứng dụng không được hỗ trợ.")?;
    let cid = client_id.trim().to_string();
    let sec = client_secret.trim().to_string();
    if cid.is_empty() {
        return Err(format!("Nhập Client ID cho {}.", p.label));
    }
    let mut store = load_store();
    if !store.get("apps").map(|v| v.is_object()).unwrap_or(false) {
        store["apps"] = json!({});
    }
    if !store["apps"].get(key).map(|v| v.is_object()).unwrap_or(false) {
        store["apps"][key] = json!({});
    }
    store["apps"][key]["client_id"] = json!(cid);
    if !sec.is_empty() {
        store["apps"][key]["client_secret"] = json!(crate::protect_key(&sec)?);
    } else if get_secret(&app_cfg(&store, key), "client_secret").is_empty() {
        return Err(format!("Nhập Client Secret cho {}.", p.label));
    }
    save_store(&store)?;
    Ok(status())
}

pub fn disconnect(key: &str) -> Result<Value, String> {
    let _ = provider(key).ok_or("Ứng dụng không được hỗ trợ.")?;
    let mut store = load_store();
    if let Some(entry) = store.pointer_mut(&format!("/apps/{key}")) {
        if let Some(obj) = entry.as_object_mut() {
            for f in ["access_token", "refresh_token", "expires_at", "label", "connected_at", "extra"] {
                obj.remove(f);
            }
        }
    }
    save_store(&store)?;
    Ok(status())
}

// Lay access token; tu lam moi voi Google khi het han.
fn access_token(key: &str) -> Result<(String, Value), String> {
    let p = provider(key).ok_or("Ứng dụng không được hỗ trợ.")?;
    let store = load_store();
    let cfg = app_cfg(&store, key);
    let access = get_secret(&cfg, "access_token");
    if access.is_empty() {
        return Err(format!(
            "Chưa kết nối {}. Mở Cài đặt > KẾT NỐI ỨNG DỤNG (OAUTH) và bấm Kết nối.",
            p.label
        ));
    }
    let expires_at = cfg.get("expires_at").and_then(|v| v.as_u64()).unwrap_or(0);
    let refresh = get_secret(&cfg, "refresh_token");
    if key == "google" && expires_at > 0 && crate::now_millis() + 60_000 >= expires_at && !refresh.is_empty() {
        let client_id = cfg.get("client_id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        let client_secret = get_secret(&cfg, "client_secret");
        let v = post_form(
            p.token_url,
            &[],
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", &refresh),
                ("client_id", &client_id),
                ("client_secret", &client_secret),
            ],
        )?;
        let new_access = v.get("access_token").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if new_access.is_empty() {
            return Err(format!(
                "Không làm mới được phiên {}. Hãy Kết nối lại. ({})",
                p.label,
                v.get("error").and_then(|x| x.as_str()).unwrap_or("không rõ")
            ));
        }
        let expires = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600);
        let mut store2 = load_store();
        if let Some(entry) = store2.pointer_mut(&format!("/apps/{key}")) {
            entry["access_token"] = json!(crate::protect_key(&new_access).unwrap_or_default());
            entry["expires_at"] = json!(crate::now_millis() + expires * 1000);
            if let Some(rt) = v.get("refresh_token").and_then(|x| x.as_str()) {
                entry["refresh_token"] = json!(crate::protect_key(rt).unwrap_or_default());
            }
        }
        let _ = save_store(&store2);
        return Ok((new_access, cfg));
    }
    Ok((access, cfg))
}

fn arg(args: &Value, key: &str) -> String {
    args.get(key).and_then(|v| v.as_str()).unwrap_or("").trim().to_string()
}

fn cut(s: &str, n: usize) -> String {
    let total = s.chars().count();
    if total > n {
        format!("{}... (đã cắt bớt, tổng {} ký tự)", s.chars().take(n).collect::<String>(), total)
    } else {
        s.to_string()
    }
}

// ---------------------------------------------------------------------------
// Notion
// ---------------------------------------------------------------------------

const NOTION_VER: &str = "2022-06-28";

fn notion_api(method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
    let (token, _) = access_token("notion")?;
    http_json(method, &format!("https://api.notion.com{path}"), &token, &[("Notion-Version", NOTION_VER)], body, 40)
}

fn rich_text(arr: Option<&Value>) -> String {
    arr.and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.get("plain_text").and_then(|p| p.as_str()))
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default()
}

fn notion_title(obj: &Value) -> String {
    if let Some(arr) = obj.get("title").and_then(|v| v.as_array()) {
        let t = arr
            .iter()
            .filter_map(|x| x.get("plain_text").and_then(|p| p.as_str()))
            .collect::<Vec<_>>()
            .join("");
        if !t.is_empty() {
            return t;
        }
    }
    if let Some(props) = obj.get("properties").and_then(|v| v.as_object()) {
        for (_, p) in props {
            if p.get("type").and_then(|x| x.as_str()) == Some("title") {
                let t = rich_text(p.get("title"));
                if !t.is_empty() {
                    return t;
                }
            }
        }
    }
    String::new()
}

pub fn tool_notion_search(args: &Value) -> String {
    let query = arg(args, "query");
    let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(10).clamp(1, 50);
    let mut body = json!({"page_size": limit});
    if !query.is_empty() {
        body["query"] = json!(query);
    }
    if let Some(kind) = args.get("type").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| *s == "page" || *s == "database") {
        body["filter"] = json!({"property": "object", "value": kind});
    }
    let v = match notion_api("POST", "/v1/search", Some(&body)) {
        Ok(v) => v,
        Err(e) => return format!("LỖI: {e}"),
    };
    let results = v.get("results").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    if results.is_empty() {
        return "Không tìm thấy trang hay cơ sở dữ liệu Notion nào. Nhớ chia sẻ trang với integration Notion đã kết nối.".into();
    }
    let mut out = format!("Kết quả Notion ({} mục):", results.len());
    for (i, r) in results.iter().enumerate() {
        let id = r.get("id").and_then(|x| x.as_str()).unwrap_or("");
        let kind = r.get("object").and_then(|x| x.as_str()).unwrap_or("page");
        let title = notion_title(r);
        let url = r.get("url").and_then(|x| x.as_str()).unwrap_or("");
        let edited = r.get("last_edited_time").and_then(|x| x.as_str()).unwrap_or("");
        out.push_str(&format!(
            "\n{}. [{}] {} — id: {}{}{}",
            i + 1,
            kind,
            if title.is_empty() { "(không tiêu đề)" } else { &title },
            id,
            if url.is_empty() { String::new() } else { format!(" — {url}") },
            if edited.is_empty() { String::new() } else { format!(" — sửa lần cuối {edited}") }
        ));
    }
    cut(&out, 9000)
}

pub fn tool_notion_read_page(args: &Value) -> String {
    let id = arg(args, "page_id").replace('-', "");
    if id.is_empty() {
        return "LỖI: thiếu page_id.".into();
    }
    let page = match notion_api("GET", &format!("/v1/pages/{id}"), None) {
        Ok(v) => v,
        Err(e) => return format!("LỖI: {e}"),
    };
    let title = notion_title(&page);
    let blocks = match notion_api("GET", &format!("/v1/blocks/{id}/children?page_size=100"), None) {
        Ok(v) => v,
        Err(e) => return format!("LỖI: {e}"),
    };
    let mut out = format!("Trang Notion: {}\nID: {}\n", if title.is_empty() { "(không tiêu đề)" } else { &title }, id);
    let children = blocks.get("results").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    if children.is_empty() {
        out.push_str("(trang không có nội dung khối nào)");
    }
    for b in children {
        let ty = b.get("type").and_then(|x| x.as_str()).unwrap_or("");
        let data = b.get(ty).cloned().unwrap_or_else(|| json!({}));
        let text = match ty {
            "child_page" => data.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            "to_do" => {
                let checked = data.get("checked").and_then(|x| x.as_bool()).unwrap_or(false);
                format!("[{}] {}", if checked { "x" } else { " " }, rich_text(data.get("rich_text")))
            }
            "code" => {
                let lang = data.get("language").and_then(|x| x.as_str()).unwrap_or("");
                format!("```{}\n{}\n```", lang, rich_text(data.get("rich_text")))
            }
            _ => rich_text(data.get("rich_text")),
        };
        if text.trim().is_empty() {
            continue;
        }
        let prefix = match ty {
            "heading_1" => "# ",
            "heading_2" => "## ",
            "heading_3" => "### ",
            "bulleted_list_item" => "- ",
            "numbered_list_item" => "1. ",
            "quote" => "> ",
            "child_page" => "[trang con] ",
            _ => "",
        };
        out.push_str(&format!("{prefix}{text}\n"));
        if out.chars().count() > 9000 {
            out.push_str("... (đã cắt bớt)");
            break;
        }
    }
    cut(&out, 9500)
}

pub fn tool_notion_create_page(args: &Value) -> String {
    let parent = arg(args, "parent_id");
    let title = arg(args, "title");
    let content = arg(args, "content");
    if parent.is_empty() {
        return "LỖI: thiếu parent_id (ID trang Notion cha mà integration được chia sẻ).".into();
    }
    if title.is_empty() {
        return "LỖI: thiếu title.".into();
    }
    let mut children: Vec<Value> = Vec::new();
    for line in content.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let chars: Vec<char> = t.chars().collect();
        let text: String = chars.iter().take(1800).collect();
        children.push(json!({
            "object": "block",
            "type": "paragraph",
            "paragraph": {"rich_text": [{"type": "text", "text": {"content": text}}]}
        }));
        if children.len() >= 80 {
            break;
        }
    }
    let mut body = json!({
        "parent": {"page_id": parent},
        "properties": {"title": {"title": [{"type": "text", "text": {"content": title.chars().take(180).collect::<String>()}}]}}
    });
    if !children.is_empty() {
        body["children"] = json!(children);
    }
    match notion_api("POST", "/v1/pages", Some(&body)) {
        Ok(v) => {
            let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("");
            let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("");
            format!("Đã tạo trang Notion \"{title}\".\nID: {id}\nURL: {url}")
        }
        Err(e) => format!("LỖI: không tạo được trang Notion: {e}"),
    }
}

// ---------------------------------------------------------------------------
// Slack
// ---------------------------------------------------------------------------

fn slack_ok(v: Value) -> Result<Value, String> {
    if v.get("ok").and_then(|x| x.as_bool()) == Some(true) {
        Ok(v)
    } else {
        Err(format!("Slack báo lỗi: {}", v.get("error").and_then(|x| x.as_str()).unwrap_or("không rõ")))
    }
}

fn slack_get(path: &str) -> Result<Value, String> {
    let (token, _) = access_token("slack")?;
    let v = http_json("GET", &format!("https://slack.com/api/{path}"), &token, &[], None, 40)?;
    slack_ok(v)
}

fn slack_post(path: &str, body: &Value) -> Result<Value, String> {
    let (token, _) = access_token("slack")?;
    let v = http_json("POST", &format!("https://slack.com/api/{path}"), &token, &[], Some(body), 40)?;
    slack_ok(v)
}

fn looks_like_slack_id(c: &str) -> bool {
    c.len() >= 9
        && c.len() <= 14
        && c.chars().next().map(|ch| matches!(ch, 'C' | 'G' | 'D')).unwrap_or(false)
        && c.chars().all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit())
}

fn slack_channel(raw: &str) -> Result<String, String> {
    let c = raw.trim();
    if c.is_empty() {
        return Err("Thiếu channel (tên kênh như #general hoặc ID kênh).".into());
    }
    if looks_like_slack_id(c) {
        return Ok(c.to_string());
    }
    let want = c.trim_start_matches('#').to_lowercase();
    let mut cursor = String::new();
    for _ in 0..6 {
        let mut path = "conversations.list?types=public_channel,private_channel&limit=200&exclude_archived=true".to_string();
        if !cursor.is_empty() {
            path.push_str(&format!("&cursor={}", crate::net::url_encode(&cursor)));
        }
        let v = slack_get(&path)?;
        if let Some(chs) = v.get("channels").and_then(|x| x.as_array()) {
            for ch in chs {
                let name = ch.get("name").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
                if name == want {
                    return Ok(ch.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string());
                }
            }
        }
        cursor = v.pointer("/response_metadata/next_cursor").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if cursor.is_empty() {
            break;
        }
    }
    Err(format!("Không tìm thấy kênh Slack '{c}'. Dùng slack_list_channels để xem tên và ID kênh (bot cần được thêm vào kênh riêng)."))
}

pub fn tool_slack_list_channels(args: &Value) -> String {
    let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(50).clamp(1, 200);
    let v = match slack_get(&format!(
        "conversations.list?types=public_channel,private_channel&limit={limit}&exclude_archived=true"
    )) {
        Ok(v) => v,
        Err(e) => return format!("LỖI: {e}"),
    };
    let chs = v.get("channels").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    if chs.is_empty() {
        return "Không thấy kênh Slack nào. Nhớ thêm bot vào kênh (trong Slack: /invite @tên-bot).".into();
    }
    let mut out = format!("Kênh Slack ({}):", chs.len());
    for ch in chs {
        out.push_str(&format!(
            "\n- #{} — ID: {} — {} thành viên{}",
            ch.get("name").and_then(|x| x.as_str()).unwrap_or(""),
            ch.get("id").and_then(|x| x.as_str()).unwrap_or(""),
            ch.get("num_members").and_then(|x| x.as_i64()).unwrap_or(0),
            if ch.get("is_private").and_then(|x| x.as_bool()).unwrap_or(false) { " — riêng tư" } else { "" }
        ));
    }
    cut(&out, 8000)
}

pub fn tool_slack_read_messages(args: &Value) -> String {
    let ch = match slack_channel(&arg(args, "channel")) {
        Ok(c) => c,
        Err(e) => return format!("LỖI: {e}"),
    };
    let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(20).clamp(1, 100);
    let v = match slack_get(&format!("conversations.history?channel={}&limit={limit}", crate::net::url_encode(&ch))) {
        Ok(v) => v,
        Err(e) => return format!("LỖI: {e}"),
    };
    let msgs = v.get("messages").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    if msgs.is_empty() {
        return format!("Kênh {ch} chưa có tin nhắn nào (hoặc bot thiếu quyền channels:history).");
    }
    let mut names: HashMap<String, String> = HashMap::new();
    if let Ok(u) = slack_get("users.list?limit=200") {
        if let Some(arr) = u.get("members").and_then(|x| x.as_array()) {
            for m in arr {
                let id = m.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let name = m
                    .get("real_name")
                    .and_then(|x| x.as_str())
                    .or_else(|| m.get("name").and_then(|x| x.as_str()))
                    .unwrap_or("")
                    .to_string();
                if !id.is_empty() {
                    names.insert(id, name);
                }
            }
        }
    }
    let mut out = format!("Tin nhắn trong kênh {ch} ({} mới nhất):", msgs.len());
    for m in msgs.iter().rev() {
        let uid = m.get("user").and_then(|x| x.as_str()).unwrap_or("");
        let who = names
            .get(uid)
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| if uid.is_empty() { "bot".to_string() } else { uid.to_string() });
        let ts = m.get("ts").and_then(|x| x.as_str()).unwrap_or("");
        let text = m.get("text").and_then(|x| x.as_str()).unwrap_or("");
        out.push_str(&format!("\n[{ts}] {who}: {}", cut(text, 700)));
        if out.chars().count() > 8500 {
            out.push_str("\n... (đã cắt bớt)");
            break;
        }
    }
    cut(&out, 9000)
}

pub fn tool_slack_post_message(args: &Value) -> String {
    let ch_raw = arg(args, "channel");
    let text = arg(args, "text");
    if text.is_empty() {
        return "LỖI: thiếu text.".into();
    }
    let ch = match slack_channel(&ch_raw) {
        Ok(c) => c,
        Err(e) => return format!("LỖI: {e}"),
    };
    match slack_post("chat.postMessage", &json!({"channel": ch, "text": text.chars().take(3800).collect::<String>()})) {
        Ok(v) => {
            let ts = v.get("ts").and_then(|x| x.as_str()).unwrap_or("");
            format!("Đã gửi tin nhắn Slack tới kênh {ch_raw} (ts: {ts}).")
        }
        Err(e) => format!("LỖI: không gửi được tin nhắn Slack: {e}"),
    }
}

// ---------------------------------------------------------------------------
// Gmail
// ---------------------------------------------------------------------------

fn gmail_api(method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
    let (token, _) = access_token("google")?;
    http_json(method, &format!("https://gmail.googleapis.com/gmail/v1/users/me{path}"), &token, &[], body, 40)
}

fn gmail_header(msg: &Value, name: &str) -> String {
    msg.pointer("/payload/headers")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .find(|h| {
                    h.get("name")
                        .and_then(|x| x.as_str())
                        .map(|n| n.eq_ignore_ascii_case(name))
                        .unwrap_or(false)
                })
                .and_then(|h| h.get("value"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string()
        })
        .unwrap_or_default()
}

fn gmail_meta_message(id: &str) -> Result<(String, String, String, String, String), String> {
    let v = gmail_api(
        "GET",
        &format!("/messages/{id}?format=metadata&metadataHeaders=From&metadataHeaders=To&metadataHeaders=Subject&metadataHeaders=Date"),
        None,
    )?;
    Ok((
        gmail_header(&v, "Subject"),
        gmail_header(&v, "From"),
        gmail_header(&v, "Date"),
        v.get("snippet").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        v.get("id").and_then(|x| x.as_str()).unwrap_or(id).to_string(),
    ))
}

pub fn tool_gmail_search(args: &Value) -> String {
    let query = arg(args, "query");
    let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(8).clamp(1, 25);
    let mut path = format!("/messages?maxResults={limit}");
    if !query.is_empty() {
        path.push_str(&format!("&q={}", crate::net::url_encode(&query)));
    }
    let v = match gmail_api("GET", &path, None) {
        Ok(v) => v,
        Err(e) => return format!("LỖI: {e}"),
    };
    let ids: Vec<String> = v
        .get("messages")
        .and_then(|x| x.as_array())
        .map(|arr| arr.iter().filter_map(|m| m.get("id").and_then(|x| x.as_str()).map(|s| s.to_string())).collect())
        .unwrap_or_default();
    if ids.is_empty() {
        return if query.is_empty() { "Hộp thư không có email nào.".into() } else { format!("Không tìm thấy email nào khớp \"{query}\".") };
    }
    let mut out = format!("Email Gmail ({} kết quả{}):", ids.len(), if query.is_empty() { String::new() } else { format!(" cho \"{query}\"") });
    for (i, id) in ids.iter().enumerate() {
        match gmail_meta_message(id) {
            Ok((subj, from, date, snippet, mid)) => out.push_str(&format!(
                "\n{}. [{}] {} — {}\n   {} — {}",
                i + 1,
                mid,
                if subj.is_empty() { "(không tiêu đề)" } else { &subj },
                if from.is_empty() { "(không rõ người gửi)" } else { &from },
                date,
                cut(&snippet, 200)
            )),
            Err(e) => out.push_str(&format!("\n{}. [{}] (không đọc được: {e})", i + 1, id)),
        }
        if out.chars().count() > 8500 {
            out.push_str("\n... (đã cắt bớt)");
            break;
        }
    }
    cut(&out, 9000)
}

fn gmail_collect(part: &Value, out: &mut Vec<(String, String)>) {
    if let Some(parts) = part.get("parts").and_then(|v| v.as_array()) {
        for p in parts {
            gmail_collect(p, out);
        }
        return;
    }
    let mime = part.get("mimeType").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
    if let Some(data) = part.pointer("/body/data").and_then(|v| v.as_str()) {
        if !data.is_empty() {
            let norm: String = data
                .chars()
                .map(|c| match c {
                    '-' => '+',
                    '_' => '/',
                    _ => c,
                })
                .collect();
            let bytes = crate::net::b64_std_decode(&norm);
            out.push((mime, String::from_utf8_lossy(&bytes).to_string()));
        }
    }
}

pub fn tool_gmail_read(args: &Value) -> String {
    let id = arg(args, "id");
    if id.is_empty() {
        return "LỖI: thiếu id (lấy từ gmail_search).".into();
    }
    if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return "LỖI: id email không hợp lệ.".into();
    }
    let v = match gmail_api("GET", &format!("/messages/{id}?format=full"), None) {
        Ok(v) => v,
        Err(e) => return format!("LỖI: {e}"),
    };
    let mut parts: Vec<(String, String)> = Vec::new();
    if let Some(payload) = v.get("payload") {
        gmail_collect(payload, &mut parts);
    }
    let body = parts
        .iter()
        .find(|(m, t)| m == "text/plain" && !t.trim().is_empty())
        .map(|(_, t)| t.clone())
        .or_else(|| parts.iter().find(|(m, t)| m == "text/html" && !t.trim().is_empty()).map(|(_, t)| crate::net::strip_html(t)))
        .unwrap_or_default();
    let out = format!(
        "Tiêu đề: {}\nTừ: {}\nĐến: {}\nNgày: {}\nID: {}\n\n{}",
        gmail_header(&v, "Subject"),
        gmail_header(&v, "From"),
        gmail_header(&v, "To"),
        gmail_header(&v, "Date"),
        id,
        if body.trim().is_empty() { "(email không có nội dung chữ)" } else { body.trim() }
    );
    cut(&out, 9500)
}

fn b64url(data: &[u8]) -> String {
    crate::net::b64_std(data)
        .chars()
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            _ => c,
        })
        .collect()
}

fn encode_header(s: &str) -> String {
    if s.is_ascii() {
        s.to_string()
    } else {
        format!("=?UTF-8?B?{}?=", crate::net::b64_std(s.as_bytes()))
    }
}

pub fn tool_gmail_send(args: &Value) -> String {
    let to = arg(args, "to");
    let subject = arg(args, "subject");
    let body = arg(args, "body");
    if to.is_empty() || !to.contains('@') {
        return "LỖI: thiếu hoặc sai địa chỉ 'to'.".into();
    }
    if body.is_empty() {
        return "LỖI: thiếu nội dung 'body'.".into();
    }
    if [&to, &subject].iter().any(|s| s.contains('\r') || s.contains('\n')) {
        return "LỖI: địa chỉ hoặc tiêu đề không được chứa xuống dòng.".into();
    }
    let raw = format!(
        "To: {to}\r\nSubject: {}\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=UTF-8\r\nContent-Transfer-Encoding: 8bit\r\n\r\n{body}",
        encode_header(if subject.is_empty() { "(không tiêu đề)" } else { &subject })
    );
    let encoded = b64url(raw.as_bytes());
    match gmail_api("POST", "/messages/send", Some(&json!({"raw": encoded}))) {
        Ok(v) => {
            let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("");
            format!("Đã gửi email tới {to} (ID: {id}).")
        }
        Err(e) => format!("LỖI: không gửi được email: {e}"),
    }
}

// Mo ta thao tac ghi de hoi nguoi dung xac nhan.
pub fn describe_write(name: &str, args: &Value) -> String {
    match name {
        "notion_create_page" => format!(
            "Tạo trang Notion \"{}\" trong trang cha {}",
            arg(args, "title"),
            arg(args, "parent_id")
        ),
        "slack_post_message" => format!(
            "Gửi tin nhắn Slack tới {}: \"{}\"",
            arg(args, "channel"),
            cut(&arg(args, "text"), 80)
        ),
        "gmail_send" => format!(
            "Gửi email tới {} với tiêu đề \"{}\"",
            arg(args, "to"),
            arg(args, "subject")
        ),
        _ => format!("Thao tác ghi bằng công cụ {name}"),
    }
}
