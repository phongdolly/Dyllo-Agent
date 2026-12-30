// Dang nhanh mot thu muc web tinh len may chu noi bo (/site/<id>/), qua tunnel neu dang bat.
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

static LOCK: Mutex<()> = Mutex::new(());

fn store_path() -> PathBuf {
    crate::config_dir().join("sites.json")
}

fn load() -> Vec<Value> {
    fs::read_to_string(store_path())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("sites").and_then(|s| s.as_array()).cloned())
        .unwrap_or_default()
}

fn save(list: &[Value]) -> Result<(), String> {
    let p = store_path();
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|e| format!("Không tạo được thư mục cấu hình: {e}"))?;
    }
    fs::write(&p, json!({ "sites": list }).to_string()).map_err(|e| format!("Không lưu được danh sách trang: {e}"))
}

fn new_id() -> String {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let mut x = (t as u64) ^ ((std::process::id() as u64) << 32) ^ 0x9E37_79B9_7F4A_7C15;
    const T: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut s = String::new();
    for _ in 0..10 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.push(T[(x % 36) as usize] as char);
    }
    s
}

fn plain(p: &Path) -> String {
    let s = p.to_string_lossy().to_string();
    if let Some(r) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{r}")
    } else if let Some(r) = s.strip_prefix(r"\\?\") {
        r.to_string()
    } else {
        s
    }
}

fn site_link(id: &str) -> String {
    let base = crate::server::public_base();
    if base.is_empty() {
        String::new()
    } else {
        format!("{}/site/{}/", base.trim_end_matches('/'), id)
    }
}

pub fn publish(root: &Path, args: &Value) -> String {
    let folder = args.get("folder").and_then(|v| v.as_str()).unwrap_or(".").trim();
    let folder = if folder.is_empty() { "." } else { folder };
    let title = args.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let full = match crate::resolve_in_root(root, folder) {
        Ok(p) => p,
        Err(e) => return format!("LỖI: {e}"),
    };
    if !full.is_dir() {
        return format!("LỖI: '{folder}' không phải là thư mục.");
    }
    if !full.join("index.html").is_file() {
        return format!("LỖI: thư mục '{folder}' không có tệp index.html. Cần index.html ở gốc thư mục đăng.");
    }
    let abs = plain(&full);
    let title = if title.is_empty() {
        full.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Trang web".to_string())
    } else {
        title
    };
    let _g = LOCK.lock().unwrap();
    let mut list = load();
    let id = if let Some(ex) = list.iter().find(|s| s.get("folder").and_then(|v| v.as_str()) == Some(abs.as_str())) {
        ex.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string()
    } else if let Some(ex) = list.iter_mut().find(|s| s.get("folder").and_then(|v| v.as_str()) == Some(abs.as_str())) {
        ex.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string()
    } else {
        String::new()
    };
    let id = if !id.is_empty() {
        for s in list.iter_mut() {
            if s.get("id").and_then(|v| v.as_str()) == Some(id.as_str()) {
                s["title"] = json!(title);
                s["folder"] = json!(abs);
                s["updated_at"] = json!(crate::now_millis());
            }
        }
        id
    } else {
        let nid = new_id();
        list.push(json!({
            "id": nid,
            "title": title,
            "folder": abs,
            "created_at": crate::now_millis(),
            "updated_at": crate::now_millis()
        }));
        nid
    };
    if let Err(e) = save(&list) {
        return format!("LỖI: {e}");
    }
    let link = site_link(&id);
    let local = {
        let lb = crate::server::local_base();
        if lb.is_empty() { String::new() } else { format!("{lb}/site/{id}/") }
    };
    if link.is_empty() {
        format!(
            "Đã đăng trang \"{title}\" (thư mục {folder}, id {id}). Máy chủ web đang tắt nên chưa có link. Bật máy chủ web trong Cài đặt rồi đăng lại.")
    } else if local.is_empty() || link == local {
        format!(
            "Đã đăng trang \"{title}\" (thư mục {folder}).\nLink trên máy này: {link}\nChưa bật Truy cập từ xa nên link chỉ mở được trên máy này. Bật Truy cập từ xa (miễn phí) trong Cài đặt để mở link công khai; link công khai sẽ có cùng đường dẫn /site/{id}/.")
    } else {
        format!(
            "Đã đăng trang \"{title}\" công khai (thư mục {folder}).\nLink công khai: {link}\nLink trên máy này: {local}\nMỗi lần sửa tệp trong thư mục, tải lại trang là thấy ngay. Thu hồi bằng unpublish_site(id=\"{id}\").")
    }
}

pub fn list() -> String {
    let _g = LOCK.lock().unwrap();
    let items = load();
    if items.is_empty() {
        return "Chưa có trang web nào được đăng bằng publish_site.".into();
    }
    let mut out = String::from("Các trang web đã đăng:\n");
    for s in items.iter() {
        let id = s.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let title = s.get("title").and_then(|v| v.as_str()).unwrap_or("");
        let folder = s.get("folder").and_then(|v| v.as_str()).unwrap_or("");
        let link = site_link(id);
        out.push_str(&format!(
            "- {title} (id {id}) — {}\n  Thư mục: {folder}\n",
            if link.is_empty() { "(máy chủ web đang tắt)".to_string() } else { link }
        ));
    }
    out
}

pub fn revoke(id: &str) -> String {
    let id = id.trim();
    if id.is_empty() {
        return "LỖI: thiếu id trang web.".into();
    }
    let _g = LOCK.lock().unwrap();
    let mut items = load();
    let before = items.len();
    items.retain(|s| s.get("id").and_then(|v| v.as_str()) != Some(id));
    if items.len() == before {
        return format!("LỖI: không tìm thấy trang web id {id}.");
    }
    match save(&items) {
        Ok(()) => format!("Đã thu hồi (gỡ) trang web {id}. Link cũ báo không tồn tại. Tệp trong dự án vẫn giữ nguyên."),
        Err(e) => format!("LỖI: {e}"),
    }
}

fn mime(ext: &str) -> &'static str {
    match ext.to_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "json" | "webmanifest" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "txt" | "md" => "text/plain; charset=utf-8",
        "wasm" => "application/wasm",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "pdf" => "application/pdf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

// Tra ve (ma HTTP, content-type, du lieu) cho duong dan sau /site/.
pub fn serve(rest: &str) -> Option<(u16, &'static str, Vec<u8>)> {
    let rest = rest.split('?').next().unwrap_or(rest);
    let (id, sub) = match rest.split_once('/') {
        Some((a, b)) => (a, b),
        None => (rest, ""),
    };
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let _g = LOCK.lock().unwrap();
    let items = load();
    let folder = items
        .iter()
        .find(|s| s.get("id").and_then(|v| v.as_str()) == Some(id))?
        .get("folder")
        .and_then(|v| v.as_str())
        .map(PathBuf::from)?;
    let mut rel = sub.replace('\\', "/");
    if rel.ends_with('/') {
        rel.push_str("index.html");
    }
    if rel.is_empty() {
        rel = "index.html".to_string();
    }
    // Chan duong dan thoat ra ngoai thu muc.
    let mut parts: Vec<&str> = Vec::new();
    for seg in rel.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." || seg.contains(':') {
            return Some((400, "text/plain; charset=utf-8", b"Bad path".to_vec()));
        }
        parts.push(seg);
    }
    if parts.is_empty() {
        return None;
    }
    let mut full = folder.clone();
    for p in &parts {
        full.push(p);
    }
    if full.is_dir() {
        full.push("index.html");
    }
    if !full.is_file() {
        return None;
    }
    let meta = fs::metadata(&full).ok()?;
    if meta.len() > 60_000_000 {
        return Some((400, "text/plain; charset=utf-8", b"File too large".to_vec()));
    }
    let bytes = fs::read(&full).ok()?;
    let ext = full.extension().and_then(|e| e.to_str()).unwrap_or("").to_string();
    Some((200, mime(&ext), bytes))
}
