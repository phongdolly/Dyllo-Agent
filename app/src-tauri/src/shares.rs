// Dyllo Agent - trang HTML song, chia se link chi xem (co han dung, thu hoi duoc).
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Serialize, Deserialize)]
pub struct Share {
    pub id: String,
    pub title: String,
    pub html: String,
    pub created: u64,
    pub updated: u64,
    #[serde(default)]
    pub expires: u64,
    #[serde(default)]
    pub refresh_seconds: u64,
}

static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static ID_SEQ: AtomicU64 = AtomicU64::new(1);

fn lock() -> &'static Mutex<()> {
    LOCK.get_or_init(|| Mutex::new(()))
}

fn store_path() -> std::path::PathBuf {
    crate::config_dir().join("shares.json")
}

fn load() -> Vec<Share> {
    match fs::read_to_string(store_path()) {
        Ok(raw) => serde_json::from_str::<Vec<Share>>(&raw).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

fn save(list: &[Share]) -> Result<(), String> {
    let dir = crate::config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục cấu hình: {e}"))?;
    let text = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    fs::write(store_path(), text).map_err(|e| format!("Không lưu được danh sách trang chia sẻ: {e}"))
}

fn new_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let seq = ID_SEQ.fetch_add(1, Ordering::SeqCst);
    let mut x = nanos ^ (seq.wrapping_mul(0x9E37_79B9_7F4A_7C15)) ^ ((std::process::id() as u64) << 17);
    let mut a = String::new();
    let mut b = String::new();
    for _ in 0..3 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        a.push_str(&format!("{:04x}", (x & 0xffff) as u16));
    }
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ nanos.rotate_left(23);
    for _ in 0..3 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        b.push_str(&format!("{:04x}", (x & 0xffff) as u16));
    }
    format!("{a}{b}")
}

// Do dai han dung: "30m", "12h", "7d", "2w", "never" hoac so gio. Tra ve so gio (0 = khong het han).
pub fn parse_expires(raw: &str) -> Result<f64, String> {
    let s = raw.trim().to_lowercase();
    if s.is_empty() || matches!(s.as_str(), "never" | "none" | "off" | "khong" | "không" | "0") {
        return Ok(0.0);
    }
    let (num, mult) = if let Some(v) = s.strip_suffix("ms") {
        (v, 1.0 / 3_600_000.0)
    } else if let Some(v) = s.strip_suffix('s') {
        (v, 1.0 / 3600.0)
    } else if let Some(v) = s.strip_suffix('m') {
        (v, 1.0 / 60.0)
    } else if let Some(v) = s.strip_suffix('h') {
        (v, 1.0)
    } else if let Some(v) = s.strip_suffix('d') {
        (v, 24.0)
    } else if let Some(v) = s.strip_suffix('w') {
        (v, 24.0 * 7.0)
    } else {
        (s.as_str(), 1.0)
    };
    let n: f64 = num.trim().parse().map_err(|_| {
        format!("LỖI: thời hạn '{raw}' không hợp lệ. Dùng dạng 30m, 12h, 7d, 2w hoặc never.")
    })?;
    if !n.is_finite() || n < 0.0 {
        return Err("LỖI: thời hạn không được âm.".into());
    }
    let hours = n * mult;
    if hours > 24.0 * 3650.0 {
        return Err("LỖI: thời hạn quá dài (tối đa 10 năm).".into());
    }
    Ok(hours)
}

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn inject_refresh(html: &str, seconds: u64) -> String {
    if seconds == 0 {
        return html.to_string();
    }
    let lower = html.to_lowercase();
    if lower.contains("http-equiv=\"refresh\"") || lower.contains("http-equiv='refresh'") {
        return html.to_string();
    }
    let meta = format!("<meta http-equiv=\"refresh\" content=\"{seconds}\">");
    if let Some(pos) = lower.find("</head>") {
        let mut out = String::with_capacity(html.len() + meta.len());
        out.push_str(&html[..pos]);
        out.push_str(&meta);
        out.push_str(&html[pos..]);
        return out;
    }
    if let Some(hpos) = lower.find("<head") {
        if let Some(gt) = lower[hpos..].find('>') {
            let pos = hpos + gt + 1;
            let mut out = String::with_capacity(html.len() + meta.len());
            out.push_str(&html[..pos]);
            out.push_str(&meta);
            out.push_str(&html[pos..]);
            return out;
        }
    }
    format!("{meta}{html}")
}

fn render_page(s: &Share) -> String {
    let lower = s.html.trim_start().to_lowercase();
    let looks_full = lower.starts_with("<!doctype") || lower.starts_with("<html") || (lower.contains("<html") && lower.contains("</head>"));
    if looks_full {
        return inject_refresh(&s.html, s.refresh_seconds);
    }
    // Chi chen meta refresh khi co bat tu tai lai (0 = khong chen, tranh trang tu reload lien tuc).
    let refresh_meta = if s.refresh_seconds > 0 {
        format!("<meta http-equiv=\"refresh\" content=\"{}\">\n", clamp_refresh(s.refresh_seconds))
    } else {
        String::new()
    };
    format!(
        "<!doctype html>\n<html lang=\"vi\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n{}<style>\n:root{{color-scheme:light dark}}\n*{{box-sizing:border-box}}\nbody{{margin:0;padding:24px;font-family:\"Segoe UI\",system-ui,-apple-system,sans-serif;line-height:1.55;color:#1b2433;background:#f5f7fb}}\n.wrap{{max-width:1080px;margin:0 auto;background:#fff;border:1px solid #e3e8f0;border-radius:16px;padding:24px;box-shadow:0 10px 30px rgba(15,30,60,.06)}}\nh1,h2,h3{{line-height:1.25}}table{{border-collapse:collapse;width:100%;margin:12px 0}}th,td{{border:1px solid #d8e0ec;padding:8px 10px;text-align:left}}th{{background:#eef3fb}}img,svg,video,canvas{{max-width:100%;height:auto}}pre{{background:#0f172a;color:#e2e8f0;padding:12px;border-radius:10px;overflow:auto}}code{{font-family:Consolas,monospace}}a{{color:#2563eb}}@media(prefers-color-scheme:dark){{body{{background:#0a0f1c;color:#e6edf8}}.wrap{{background:#111829;border-color:#24314a}}th{{background:#1a2439}}th,td{{border-color:#2a3954}}pre{{background:#060a12}}a{{color:#7cb7ff}}}}\n</style>\n</head>\n<body>\n<div class=\"wrap\">\n{}\n</div>\n</body>\n</html>\n",
        esc_html(&s.title),
        refresh_meta,
        s.html
    )
}

// Ban HTML tinh (khong meta refresh) de xuat PDF, khong phu thuoc may chu web.
pub fn export_html(id: &str) -> Option<String> {
    let id = id.trim();
    if !is_valid_id(id) {
        return None;
    }
    let _g = lock().lock().unwrap();
    let list = load();
    let now = crate::now_millis();
    list.iter()
        .find(|s| s.id == id && !(s.expires > 0 && now >= s.expires))
        .map(|s| {
            let mut copy = s.clone();
            copy.refresh_seconds = 0;
            render_page(&copy)
        })
}

fn clamp_refresh(v: u64) -> u64 {
    if v == 0 { 0 } else { v.clamp(2, 3600) }
}

fn clean_title(t: &str) -> String {
    let t = t.trim();
    if t.is_empty() { "Trang chia sẻ".to_string() } else { t.chars().take(140).collect() }
}

pub fn create(title: &str, html: &str, expires_in: &str, refresh_seconds: u64) -> Result<Share, String> {
    let html = html.trim();
    if html.is_empty() {
        return Err("LỖI: thiếu html (nội dung trang).".into());
    }
    if html.chars().count() > 600_000 {
        return Err("LỖI: nội dung HTML quá lớn (tối đa 600.000 ký tự).".into());
    }
    let hours = parse_expires(expires_in)?;
    let now = crate::now_millis();
    let share = Share {
        id: new_id(),
        title: clean_title(title),
        html: html.to_string(),
        created: now,
        updated: now,
        expires: if hours > 0.0 { now + (hours * 3_600_000.0).round() as u64 } else { 0 },
        refresh_seconds: clamp_refresh(refresh_seconds),
    };
    let _g = lock().lock().unwrap();
    let mut list = load();
    list.insert(0, share.clone());
    save(&list)?;
    Ok(share)
}

pub fn update(
    id: &str,
    title: Option<&str>,
    html: Option<&str>,
    expires_in: Option<&str>,
    refresh_seconds: Option<u64>,
) -> Result<Share, String> {
    let id = id.trim();
    if id.is_empty() {
        return Err("LỖI: thiếu id trang chia sẻ.".into());
    }
    let hours = match expires_in {
        Some(v) => Some(parse_expires(v)?),
        None => None,
    };
    if let Some(h) = html {
        if h.trim().is_empty() {
            return Err("LỖI: html mới đang trống.".into());
        }
        if h.chars().count() > 600_000 {
            return Err("LỖI: nội dung HTML quá lớn (tối đa 600.000 ký tự).".into());
        }
    }
    let _g = lock().lock().unwrap();
    let mut list = load();
    let Some(item) = list.iter_mut().find(|s| s.id == id) else {
        return Err(format!("LỖI: không có trang chia sẻ id '{id}'."));
    };
    let now = crate::now_millis();
    if let Some(t) = title {
        if !t.trim().is_empty() {
            item.title = clean_title(t);
        }
    }
    if let Some(h) = html {
        item.html = h.trim().to_string();
    }
    if let Some(h) = hours {
        item.expires = if h > 0.0 { now + (h * 3_600_000.0).round() as u64 } else { 0 };
    }
    if let Some(r) = refresh_seconds {
        item.refresh_seconds = clamp_refresh(r);
    }
    item.updated = now;
    let out = item.clone();
    save(&list)?;
    Ok(out)
}

pub fn revoke(id: &str) -> bool {
    let id = id.trim();
    if id.is_empty() {
        return false;
    }
    let _g = lock().lock().unwrap();
    let mut list = load();
    let before = list.len();
    list.retain(|s| s.id != id);
    if list.len() == before {
        return false;
    }
    let _ = save(&list);
    true
}

fn is_valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_alphanumeric())
}

// Tra ve HTML day du de phuc vu cong khai (khong can token), hoac None neu khong co / het han.
pub fn public_html(id: &str) -> Option<String> {
    let id = id.trim();
    if !is_valid_id(id) {
        return None;
    }
    let _g = lock().lock().unwrap();
    let mut list = load();
    let now = crate::now_millis();
    let before = list.len();
    let expired = |s: &Share| s.expires > 0 && now >= s.expires;
    list.retain(|s| !expired(s));
    if list.len() != before {
        let _ = save(&list);
    }
    list.iter().find(|s| s.id == id).map(render_page)
}

fn share_json(s: &Share, base: &str) -> Value {
    let now = crate::now_millis();
    let expired = s.expires > 0 && now >= s.expires;
    json!({
        "id": s.id,
        "title": s.title,
        "created": s.created,
        "updated": s.updated,
        "expires": s.expires,
        "expired": expired,
        "refresh_seconds": s.refresh_seconds,
        "link": if base.is_empty() { String::new() } else { format!("{}/s/{}", base.trim_end_matches('/'), s.id) },
    })
}

pub fn list_json() -> Value {
    let base = crate::server::public_base();
    let local = crate::server::local_base();
    let _g = lock().lock().unwrap();
    let now = crate::now_millis();
    let mut list = load();
    let before = list.len();
    list.retain(|s| !(s.expires > 0 && now >= s.expires));
    if list.len() != before {
        let _ = save(&list);
    }
    let items: Vec<Value> = list.iter().map(|s| share_json(s, &base)).collect();
    json!({ "base": base, "local_base": local, "shares": items })
}

pub fn get_meta(id: &str) -> Option<Value> {
    let base = crate::server::public_base();
    let _g = lock().lock().unwrap();
    let list = load();
    list.iter().find(|s| s.id == id).map(|s| share_json(s, &base))
}

