// Dyllo Agent - loi agent, cong cu va goi API (Rust).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

const VERSION: &str = "1.7.0";
const DEFAULT_BASE_URL: &str = "https://meoai.top/api/v1";
const MAX_STEPS: usize = 40;
const MAX_READ_LINES: usize = 400;
const MAX_TOOL_OUTPUT: usize = 12000;
const MAX_PREVIEW_BYTES: u64 = 300_000;
const EV: &str = "dyllo-event";

// ---------------------------------------------------------------------------
// Cau hinh
// ---------------------------------------------------------------------------

#[derive(Clone, Serialize, Deserialize)]
struct Config {
    #[serde(default = "default_base_url")]
    base_url: String,
    #[serde(default)]
    api_key: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    reasoning: String,
    #[serde(default)]
    root: String,
}

fn clean_reasoning(v: &str) -> String {
    match v.trim().to_lowercase().as_str() {
        "none" => "none".to_string(),
        "low" => "low".to_string(),
        "high" => "high".to_string(),
        "max" => "max".to_string(),
        _ => String::new(),
    }
}

fn default_base_url() -> String {
    DEFAULT_BASE_URL.to_string()
}

impl Default for Config {
    fn default() -> Self {
        Config {
            base_url: default_base_url(),
            api_key: String::new(),
            model: String::new(),
            reasoning: String::new(),
            root: String::new(),
        }
    }
}

fn config_dir() -> PathBuf {
    match std::env::var("APPDATA") {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v).join("Dyllo Agent"),
        _ => PathBuf::from("."),
    }
}

fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

fn home_dir() -> PathBuf {
    std::env::var("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn load_config() -> Config {
    let mut cfg = Config::default();
    if let Ok(raw) = fs::read_to_string(config_path()) {
        if let Ok(data) = serde_json::from_str::<Value>(&raw) {
            if let Some(v) = data.get("base_url").and_then(|v| v.as_str()) {
                if !v.trim().is_empty() {
                    cfg.base_url = v.trim().to_string();
                }
            }
            if let Some(v) = data.get("api_key").and_then(|v| v.as_str()) {
                if !v.trim().is_empty() {
                    cfg.api_key = v.trim().to_string();
                }
            }
            if let Some(v) = data.get("model").and_then(|v| v.as_str()) {
                if !v.trim().is_empty() {
                    cfg.model = v.trim().to_string();
                }
            }
            if let Some(v) = data.get("reasoning").and_then(|v| v.as_str()) {
                cfg.reasoning = clean_reasoning(v);
            }
            if let Some(v) = data.get("root").and_then(|v| v.as_str()) {
                cfg.root = v.trim().to_string();
            }
        }
    }
    for (key, env) in [
        ("base_url", "DYLLO_BASE_URL"),
        ("api_key", "DYLLO_API_KEY"),
        ("model", "DYLLO_MODEL"),
    ] {
        if let Ok(v) = std::env::var(env) {
            if !v.trim().is_empty() {
                match key {
                    "base_url" => cfg.base_url = v.trim().to_string(),
                    "api_key" => cfg.api_key = v.trim().to_string(),
                    _ => cfg.model = v.trim().to_string(),
                }
            }
        }
    }
    cfg
}

fn save_config(cfg: &Config) -> Result<(), String> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục cấu hình: {e}"))?;
    let data = json!({
        "base_url": if cfg.base_url.trim().is_empty() { DEFAULT_BASE_URL } else { cfg.base_url.trim() },
        "api_key": cfg.api_key.trim(),
        "model": cfg.model.trim(),
        "reasoning": cfg.reasoning.trim(),
        "root": cfg.root.trim(),
    });
    let text = serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?;
    fs::write(config_path(), text + "\n").map_err(|e| format!("Không ghi được config.json: {e}"))
}

// ---------------------------------------------------------------------------
// Trang thai chia se
// ---------------------------------------------------------------------------

struct Inner {
    root: Mutex<PathBuf>,
    stop: AtomicBool,
    running: AtomicBool,
    confirm_tx: Mutex<Option<mpsc::Sender<bool>>>,
    child_pid: Mutex<Option<u32>>,
}

#[derive(Clone)]
struct AppState {
    inner: Arc<Inner>,
}

fn emit(app: &AppHandle, payload: Value) {
    let _ = app.emit(EV, payload);
}

fn current_root(state: &AppState) -> PathBuf {
    state.inner.root.lock().unwrap().clone()
}

// ---------------------------------------------------------------------------
// Goi API (tuong thich OpenAI)
// ---------------------------------------------------------------------------

fn api_request(cfg: &Config, method: &str, path: &str, body: Option<Value>, timeout: u64) -> Result<Value, String> {
    let url = format!("{}{}", cfg.base_url.trim_end_matches('/'), path);
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(30))
        .timeout(Duration::from_secs(timeout))
        .build();
    let retries = 4usize;
    let mut last = String::new();
    for attempt in 0..retries {
        let mut req = agent
            .request(method, &url)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json")
            .set("User-Agent", &format!("Dyllo-Agent/{VERSION}"));
        if !cfg.api_key.trim().is_empty() {
            req = req.set("Authorization", &format!("Bearer {}", cfg.api_key.trim()));
        }
        let result = match &body {
            Some(b) => req.send_json(b.clone()),
            None => req.call(),
        };
        match result {
            Ok(resp) => {
                let raw = resp.into_string().map_err(|e| format!("Không đọc được phản hồi: {e}"))?;
                if raw.trim().is_empty() {
                    return Ok(json!({}));
                }
                return serde_json::from_str::<Value>(&raw).map_err(|e| format!("Phản hồi không hợp lệ: {e}"));
            }
            Err(ureq::Error::Status(code, resp)) => {
                let detail = resp.into_string().unwrap_or_default();
                let low = detail.to_lowercase();
                let overload = low.contains("high load") || low.contains("temporarily unavailable");
                last = if overload {
                    format!("Model đang quá tải phía máy chủ (HTTP {code}). Thử lại sau ít phút.")
                } else {
                    format!("HTTP {code}: {}", detail.chars().take(600).collect::<String>())
                };
                let retryable = code == 429 || code >= 500 || overload;
                if retryable && attempt + 1 < retries {
                    thread::sleep(Duration::from_secs(3 * (attempt as u64 + 1)));
                    continue;
                }
                return Err(last);
            }
            Err(ureq::Error::Transport(t)) => {
                last = format!("Không kết nối được tới {url}: {t}");
                if attempt + 1 < retries {
                    thread::sleep(Duration::from_secs(2 * (attempt as u64 + 1)));
                    continue;
                }
                return Err(last);
            }
        }
    }
    Err(last)
}

fn chat_completion(cfg: &Config, messages: &[Value], tools: Option<Value>) -> Result<Value, String> {
    let mut body = json!({
        "model": cfg.model,
        "messages": messages,
        "stream": false,
    });
    if !cfg.reasoning.is_empty() {
        body["reasoning_effort"] = json!(cfg.reasoning);
    }
    if let Some(t) = tools {
        body["tools"] = t;
    }
    api_request(cfg, "POST", "/chat/completions", Some(body), 180)
}

fn fetch_models_impl(cfg: &Config) -> Result<Vec<String>, String> {
    let data = api_request(cfg, "GET", "/models", None, 60)?;
    let items = data.get("data").cloned().unwrap_or_else(|| data.clone());
    let mut ids: Vec<String> = Vec::new();
    if let Some(arr) = items.as_array() {
        for m in arr {
            if let Some(id) = m.get("id").and_then(|v| v.as_str()) {
                if !ids.iter().any(|x| x == id) {
                    ids.push(id.to_string());
                }
            }
        }
    }
    ids.sort();
    Ok(ids)
}

// ---------------------------------------------------------------------------
// Cong cu
// ---------------------------------------------------------------------------

fn tools() -> Value {
    json!([
        {
            "type": "function",
            "function": {
                "name": "list_dir",
                "description": "List files and folders in a directory.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Directory path relative to the working directory. Use '.' for the current directory."}
                    },
                    "required": ["path"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a text file with line numbers.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "File path relative to the working directory."},
                        "start_line": {"type": "integer", "description": "First line to read (1-based). Default 1."},
                        "end_line": {"type": "integer", "description": "Last line to read. Default start_line + 399."}
                    },
                    "required": ["path"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "write_file",
                "description": "Create or overwrite a text file with the full content.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "File path relative to the working directory."},
                        "content": {"type": "string", "description": "Full text content of the file."}
                    },
                    "required": ["path", "content"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "replace_in_file",
                "description": "Replace exact text in an existing file. Use it for small edits instead of rewriting the whole file.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "File path relative to the working directory."},
                        "old_text": {"type": "string", "description": "Exact text to find."},
                        "new_text": {"type": "string", "description": "Text to put in its place."}
                    },
                    "required": ["path", "old_text", "new_text"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "run_command",
                "description": "Run a shell command in the working directory and return its output.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "command": {"type": "string", "description": "Shell command to run."},
                        "timeout_seconds": {"type": "integer", "description": "Timeout in seconds. Default 60, max 600."}
                    },
                    "required": ["command"]
                }
            }
        }
    ])
}

// ---------------------------------------------------------------------------
// Tep dinh kem
// ---------------------------------------------------------------------------

const MAX_IMAGE_BYTES: u64 = 8_000_000;
const MAX_ATTACH_TEXT: usize = 60_000;
const MAX_ATTACH_TOTAL: usize = 120_000;
const ATTACH_SKIP_DIRS: &[&str] = &[
    "node_modules", ".git", "target", "dist", "build", ".next", "__pycache__", ".venv", "venv",
];

fn b64_encode(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        out.push(T[(b0 >> 2) as usize] as char);
        out.push(T[(((b0 & 3) << 4) | (b1 >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 { T[(((b1 & 15) << 2) | (b2 >> 6)) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[(b2 & 63) as usize] as char } else { '=' });
    }
    out
}

fn b64_decode(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    out
}

fn image_mime(p: &Path) -> Option<&'static str> {
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        _ => None,
    }
}

fn mime_to_ext(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/bmp" => "bmp",
        _ => "png",
    }
}

fn split_data_url(url: &str) -> Option<(String, Vec<u8>)> {
    let rest = url.strip_prefix("data:")?;
    let comma = rest.find(',')?;
    let head = &rest[..comma];
    let data = &rest[comma + 1..];
    if !head.contains(";base64") {
        return None;
    }
    let mime = head.split(';').next().unwrap_or("image/png").to_string();
    Some((mime, b64_decode(data)))
}

fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let trimmed = cleaned.trim_matches('.').to_string();
    if trimmed.is_empty() {
        "anh".to_string()
    } else {
        trimmed.chars().take(40).collect()
    }
}

fn count_folder_files(dir: &Path, depth: usize, count: &mut usize) {
    if depth > 5 || *count >= 2000 {
        return;
    }
    let entries: Vec<PathBuf> = match fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(_) => return,
    };
    for p in entries {
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        if p.is_dir() {
            if ATTACH_SKIP_DIRS.contains(&name.as_str()) {
                continue;
            }
            count_folder_files(&p, depth + 1, count);
        } else {
            *count += 1;
        }
    }
}

fn collect_folder(root: &Path, dir: &Path, depth: usize, lines: &mut Vec<String>, files: &mut Vec<PathBuf>, cap: usize) {
    if depth > 5 || files.len() >= cap {
        return;
    }
    let mut entries: Vec<PathBuf> = match fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(_) => return,
    };
    entries.sort();
    for p in entries {
        if files.len() >= cap {
            lines.push("... (đã cắt bớt)".to_string());
            return;
        }
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        let rel = p
            .strip_prefix(root)
            .unwrap_or(&p)
            .to_string_lossy()
            .replace('\\', "/");
        if p.is_dir() {
            if ATTACH_SKIP_DIRS.contains(&name.as_str()) {
                lines.push(format!("{rel}/ (bỏ qua)"));
                continue;
            }
            lines.push(format!("{rel}/"));
            collect_folder(root, &p, depth + 1, lines, files, cap);
        } else {
            let size = p.metadata().map(|m| m.len()).unwrap_or(0);
            lines.push(format!("{rel} ({size} bytes)"));
            files.push(p);
        }
    }
}

// Tao phan van ban mo ta tep/thu muc dinh kem, va cac part anh (neu co).
fn attachment_blocks(attachments: &[Value]) -> (String, Vec<Value>) {
    let mut text = String::new();
    let mut images: Vec<Value> = Vec::new();
    let mut budget = MAX_ATTACH_TOTAL;
    for att in attachments {
        let kind = att.get("kind").and_then(|v| v.as_str()).unwrap_or("text");
        let name = att.get("name").and_then(|v| v.as_str()).unwrap_or("tệp");
        let path_str = att.get("path").and_then(|v| v.as_str()).unwrap_or("");
        match kind {
            "image" => {
                let mut data_url: Option<String> = None;
                let mut saved_path = path_str.to_string();
                if !path_str.is_empty() {
                    let p = Path::new(path_str);
                    if let Some(mime) = image_mime(p) {
                        if let Ok(bytes) = fs::read(p) {
                            if bytes.len() as u64 <= MAX_IMAGE_BYTES {
                                data_url = Some(format!("data:{mime};base64,{}", b64_encode(&bytes)));
                            }
                        }
                    }
                } else if let Some(du) = att.get("data_url").and_then(|v| v.as_str()) {
                    if let Some((mime, bytes)) = split_data_url(du) {
                        let dir = config_dir().join("attachments");
                        let _ = fs::create_dir_all(&dir);
                        let stamp = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis())
                            .unwrap_or(0);
                        let base = format!("{stamp}-{}", sanitize_file_name(name));
                        let low = base.to_lowercase();
                        let fname = if low.ends_with(".png") || low.ends_with(".jpg") || low.ends_with(".jpeg") || low.ends_with(".webp") || low.ends_with(".gif") || low.ends_with(".bmp") {
                            base
                        } else {
                            format!("{base}.{}", mime_to_ext(&mime))
                        };
                        let p = dir.join(fname);
                        if fs::write(&p, &bytes).is_ok() {
                            saved_path = p.to_string_lossy().to_string();
                        }
                        if bytes.len() as u64 <= MAX_IMAGE_BYTES {
                            data_url = Some(format!("data:{mime};base64,{}", b64_encode(&bytes)));
                        }
                    }
                }
                text.push_str(&format!("\n[Ảnh đính kèm: {name}]\n"));
                if !saved_path.is_empty() {
                    text.push_str(&format!("Ảnh được lưu tại: {saved_path}\n"));
                }
                if let Some(u) = data_url {
                    images.push(json!({"type": "image_url", "image_url": {"url": u}}));
                }
            }
            "folder" => {
                if path_str.is_empty() {
                    continue;
                }
                let root = Path::new(path_str);
                if !root.is_dir() {
                    text.push_str(&format!("\n[Thư mục đính kèm: {name} — không tìm thấy]\n"));
                    continue;
                }
                let mut lines: Vec<String> = Vec::new();
                let mut files: Vec<PathBuf> = Vec::new();
                collect_folder(root, root, 0, &mut lines, &mut files, 80);
                text.push_str(&format!(
                    "\n[Thư mục đính kèm: {name} ({path_str})]\nCây thư mục:\n{}\n",
                    lines.join("\n")
                ));
                for f in files {
                    if budget == 0 {
                        text.push_str("... (đã đủ giới hạn nội dung đính kèm)\n");
                        break;
                    }
                    let rel = f
                        .strip_prefix(root)
                        .unwrap_or(&f)
                        .to_string_lossy()
                        .replace('\\', "/");
                    let size = f.metadata().map(|m| m.len()).unwrap_or(0);
                    if size > 400_000 {
                        text.push_str(&format!("--- {rel}: tệp lớn ({size} bytes), không kèm nội dung ---\n"));
                        continue;
                    }
                    match fs::read_to_string(&f) {
                        Ok(content) => {
                            let take: String = content.chars().take(budget.min(MAX_ATTACH_TEXT)).collect();
                            budget = budget.saturating_sub(take.chars().count());
                            text.push_str(&format!("\n--- {rel} ---\n{take}\n"));
                        }
                        Err(_) => text.push_str(&format!("--- {rel}: tệp nhị phân, không đọc được ---\n")),
                    }
                }
            }
            _ => {
                if path_str.is_empty() {
                    continue;
                }
                let p = Path::new(path_str);
                let size = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                if size > 600_000 {
                    text.push_str(&format!(
                        "\n[Tệp đính kèm: {name} ({path_str}) — tệp lớn {size} bytes, không kèm nội dung]\n"
                    ));
                    continue;
                }
                match fs::read_to_string(p) {
                    Ok(content) => {
                        let take: String = content.chars().take(budget.min(MAX_ATTACH_TEXT)).collect();
                        budget = budget.saturating_sub(take.chars().count());
                        text.push_str(&format!("\n[Tệp đính kèm: {name} ({path_str})]\n```\n{take}\n```\n"));
                    }
                    Err(_) => text.push_str(&format!(
                        "\n[Tệp đính kèm: {name} ({path_str}) — tệp nhị phân, không đọc được]\n"
                    )),
                }
            }
        }
    }
    (text, images)
}

fn has_array_content(messages: &[Value]) -> bool {
    messages.iter().any(|m| m.get("content").map(|c| c.is_array()).unwrap_or(false))
}

// Model khong nhan anh: doi cac part thanh van ban de van gui duoc.
fn flatten_images(messages: &mut Vec<Value>) {
    for m in messages.iter_mut() {
        let replaced = match m.get("content") {
            Some(Value::Array(parts)) => {
                let joined = parts
                    .iter()
                    .map(|p| match p.get("type").and_then(|t| t.as_str()) {
                        Some("text") => p.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string(),
                        Some("image_url") => "[Ảnh đính kèm: model hiện tại không nhận ảnh, chỉ có đường dẫn tệp ảnh ở trên.]".to_string(),
                        _ => String::new(),
                    })
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n");
                Some(joined)
            }
            _ => None,
        };
        if let Some(s) = replaced {
            m["content"] = json!(s);
        }
    }
}

// Lich su luu o giao dien: bo part anh de nhe localStorage.
fn sanitize_history(hist: Vec<Value>) -> Vec<Value> {
    hist.into_iter()
        .map(|mut m| {
            if let Some(Value::Array(parts)) = m.get("content").cloned() {
                let joined = parts
                    .iter()
                    .filter_map(|p| p.get("text").and_then(|t| t.as_str()).map(|s| s.to_string()))
                    .collect::<Vec<_>>()
                    .join("\n");
                m["content"] = json!(joined);
            }
            m
        })
        .collect()
}

fn system_prompt(root: &Path) -> String {
    format!(
        "You are Dyllo Agent, a coding agent running on the user's computer (Windows).\nWorking directory: {}\n\nYou help the user with files, code and shell commands.\nRules:\n- Inspect the working directory and files with tools before you change anything.\n- All file paths are relative to the working directory.\n- Keep changes small and focused. Never touch files outside the working directory.\n- Before you run a shell command, say briefly what the command does.\n- After you act, tell the user briefly what you did and what you checked.\n- Reply in the same language as the user.\n",
        root.display()
    )
}

fn resolve_in_root(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let raw = rel.trim();
    let p = if raw.is_empty() || raw == "." {
        root.to_path_buf()
    } else {
        Path::new(raw).to_path_buf()
    };
    let joined = if p.is_absolute() { p } else { root.join(p) };
    let full = joined
        .canonicalize()
        .map_err(|_| format!("LỖI: không tìm thấy {}", if raw.is_empty() { "." } else { raw }))?;
    if !full.starts_with(root) {
        return Err(format!("LỖI: Đường dẫn nằm ngoài thư mục làm việc: {}", full.display()));
    }
    Ok(full)
}

fn resolve_for_write(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let raw = rel.trim();
    if raw.is_empty() {
        return Err("LỖI: thiếu đường dẫn".into());
    }
    let p = Path::new(raw).to_path_buf();
    let joined = if p.is_absolute() { p } else { root.join(p) };
    let parent = joined.parent().ok_or_else(|| "LỖI: đường dẫn không hợp lệ".to_string())?;
    fs::create_dir_all(parent).map_err(|e| format!("LỖI: {e}"))?;
    let parent_full = parent.canonicalize().map_err(|e| format!("LỖI: {e}"))?;
    if !parent_full.starts_with(root) {
        return Err(format!("LỖI: Đường dẫn nằm ngoài thư mục làm việc: {}", joined.display()));
    }
    let name = joined.file_name().ok_or_else(|| "LỖI: thiếu tên tệp".to_string())?;
    Ok(parent_full.join(name))
}

fn tool_list_dir(root: &Path, path: &str) -> String {
    let target = match resolve_in_root(root, path) {
        Ok(p) => p,
        Err(e) => {
            return if e.starts_with("LỖI: không tìm thấy") {
                format!("LỖI: không tìm thấy thư mục {path}")
            } else {
                e
            }
        }
    };
    if !target.is_dir() {
        return format!("LỖI: {path} không phải là thư mục");
    }
    let mut entries: Vec<PathBuf> = match fs::read_dir(&target) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(e) => return format!("LỖI: {e}"),
    };
    entries.sort_by(|a, b| {
        let da = a.is_dir();
        let db = b.is_dir();
        db.cmp(&da).then_with(|| {
            a.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
                .cmp(&b.file_name().unwrap_or_default().to_string_lossy().to_lowercase())
        })
    });
    let total = entries.len();
    let mut lines: Vec<String> = Vec::new();
    for q in entries.iter().take(250) {
        let name = q.file_name().unwrap_or_default().to_string_lossy().to_string();
        if q.is_dir() {
            lines.push(format!("{name}/"));
        } else {
            let size = q.metadata().map(|m| m.len().to_string()).unwrap_or_else(|_| "?".into());
            lines.push(format!("{name}  ({size} bytes)"));
        }
    }
    if total > 250 {
        lines.push(format!("... và {} mục nữa", total - 250));
    }
    if lines.is_empty() {
        "(thư mục trống)".into()
    } else {
        lines.join("\n")
    }
}

fn tool_read_file(root: &Path, path: &str, start_line: Option<i64>, end_line: Option<i64>) -> String {
    let target = match resolve_in_root(root, path) {
        Ok(p) => p,
        Err(e) => {
            return if e.starts_with("LỖI: không tìm thấy") {
                format!("LỖI: không tìm thấy tệp {path}")
            } else {
                e
            }
        }
    };
    if target.is_dir() {
        return "LỖI: đây là thư mục, hãy dùng list_dir".into();
    }
    let text = match fs::read_to_string(&target) {
        Ok(t) => t,
        Err(e) => return format!("LỖI: {e}"),
    };
    let lines: Vec<&str> = text.lines().collect();
    let total = lines.len();
    if total == 0 {
        return "(tệp trống)".into();
    }
    let start = start_line.unwrap_or(1).max(1) as usize;
    let start = start.min(total);
    let end = match end_line {
        Some(v) if v > 0 => v as usize,
        _ => start + MAX_READ_LINES - 1,
    };
    let end = end.min(total).min(start + MAX_READ_LINES - 1);
    let mut out: Vec<String> = Vec::new();
    for i in start..=end {
        out.push(format!("{i}| {}", lines[i - 1]));
    }
    if end < total {
        out.push(format!("... (còn {} dòng nữa, tổng {total} dòng)", total - end));
    }
    out.join("\n")
}

fn tool_write_file(root: &Path, path: &str, content: Option<&str>) -> String {
    let target = match resolve_for_write(root, path) {
        Ok(p) => p,
        Err(e) => return e,
    };
    if target.is_dir() {
        return "LỖI: đây là thư mục, không ghi đè được".into();
    }
    let content = match content {
        Some(c) => c,
        None => return "LỖI: thiếu content".into(),
    };
    match fs::write(&target, content.as_bytes()) {
        Ok(()) => format!("Đã ghi {path} ({} bytes).", content.len()),
        Err(e) => format!("LỖI: {e}"),
    }
}

fn tool_replace_in_file(root: &Path, path: &str, old_text: &str, new_text: &str) -> String {
    let target = match resolve_in_root(root, path) {
        Ok(p) => p,
        Err(e) => {
            return if e.starts_with("LỖI: không tìm thấy") {
                format!("LỖI: không tìm thấy tệp {path}")
            } else {
                e
            }
        }
    };
    if target.is_dir() {
        return "LỖI: đây là thư mục".into();
    }
    if old_text.is_empty() {
        return "LỖI: old_text rỗng".into();
    }
    let text = match fs::read_to_string(&target) {
        Ok(t) => t,
        Err(e) => return format!("LỖI: {e}"),
    };
    let count = text.matches(old_text).count();
    if count == 0 {
        return "LỖI: không tìm thấy old_text trong tệp. Hãy đọc lại tệp trước khi sửa.".into();
    }
    let new_text_full = text.replace(old_text, new_text);
    match fs::write(&target, new_text_full.as_bytes()) {
        Ok(()) => format!("Đã thay {count} chỗ trong {path}."),
        Err(e) => format!("LỖI: {e}"),
    }
}

#[cfg(windows)]
fn no_window(cmd: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000)
}

#[cfg(windows)]
fn kill_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    let _ = Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000)
        .status();
}

#[cfg(not(windows))]
fn kill_tree(_pid: u32) {}

fn run_command(app: &AppHandle, state: &AppState, root: &Path, command: &str, timeout_secs: u64, auto_approve: bool) -> String {
    let command = command.trim();
    if command.is_empty() {
        return "LỖI: thiếu command".into();
    }
    let timeout_secs = timeout_secs.clamp(1, 600);
    if !auto_approve {
        let (tx, rx) = mpsc::channel::<bool>();
        *state.inner.confirm_tx.lock().unwrap() = Some(tx);
        emit(app, json!({"type": "confirm_request", "command": command}));
        let mut decision: Option<bool> = None;
        let deadline = Instant::now() + Duration::from_secs(600);
        while Instant::now() < deadline {
            if state.inner.stop.load(Ordering::SeqCst) {
                break;
            }
            match rx.recv_timeout(Duration::from_millis(120)) {
                Ok(v) => {
                    decision = Some(v);
                    break;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        *state.inner.confirm_tx.lock().unwrap() = None;
        if decision != Some(true) {
            return "Người dùng đã từ chối chạy lệnh này. Hãy hỏi họ cách khác.".into();
        }
    }
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", command]);
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", command]);
        c
    };
    cmd.current_dir(root).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    #[cfg(windows)]
    {
        no_window(&mut cmd);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return format!("LỖI: {e}"),
    };
    let pid = child.id();
    *state.inner.child_pid.lock().unwrap() = Some(pid);
    let out_pipe = child.stdout.take();
    let err_pipe = child.stderr.take();
    let out_t = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = out_pipe {
            let _ = p.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).to_string()
    });
    let err_t = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = err_pipe {
            let _ = p.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).to_string()
    });
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    let mut stopped = false;
    let mut timed_out = false;
    let mut code: Option<i32> = None;
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                code = st.code();
                break;
            }
            Ok(None) => {}
            Err(_) => break,
        }
        if state.inner.stop.load(Ordering::SeqCst) {
            stopped = true;
            kill_tree(pid);
            let _ = child.wait();
            break;
        }
        if Instant::now() > deadline {
            timed_out = true;
            kill_tree(pid);
            let _ = child.wait();
            break;
        }
        thread::sleep(Duration::from_millis(60));
    }
    *state.inner.child_pid.lock().unwrap() = None;
    if stopped || timed_out {
        // Cho luong doc output ket thuc sau khi tien trinh bi giet.
        thread::sleep(Duration::from_millis(80));
    }
    let stdout = out_t.join().unwrap_or_default();
    let stderr = err_t.join().unwrap_or_default();
    if stopped {
        return "LỖI: người dùng đã dừng lệnh.".into();
    }
    if timed_out {
        return format!("LỖI: lệnh chạy quá {timeout_secs} giây.");
    }
    let mut parts: Vec<String> = Vec::new();
    if !stdout.trim().is_empty() {
        parts.push(stdout.trim_end().to_string());
    }
    if !stderr.trim().is_empty() {
        parts.push(format!("[stderr]\n{}", stderr.trim_end()));
    }
    let mut out = if parts.is_empty() {
        "(không có output)".to_string()
    } else {
        parts.join("\n")
    };
    let chars: Vec<char> = out.chars().collect();
    if chars.len() > MAX_TOOL_OUTPUT {
        out = format!(
            "{}\n... (đã cắt bớt, tổng {} ký tự)",
            chars[..MAX_TOOL_OUTPUT].iter().collect::<String>(),
            chars.len()
        );
    }
    format!("[exit code {}]\n{out}", code.unwrap_or(-1))
}

fn execute_tool(app: &AppHandle, state: &AppState, root: &Path, name: &str, args: &Value, auto_approve: bool) -> String {
    let s = |k: &str| args.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    match name {
        "list_dir" => tool_list_dir(root, &s("path")),
        "read_file" => tool_read_file(
            root,
            &s("path"),
            args.get("start_line").and_then(|v| v.as_i64()),
            args.get("end_line").and_then(|v| v.as_i64()),
        ),
        "write_file" => tool_write_file(root, &s("path"), args.get("content").and_then(|v| v.as_str())),
        "replace_in_file" => tool_replace_in_file(root, &s("path"), &s("old_text"), &s("new_text")),
        "run_command" => {
            let t = args.get("timeout_seconds").and_then(|v| v.as_i64()).unwrap_or(60);
            run_command(app, state, root, &s("command"), t.max(1) as u64, auto_approve)
        }
        _ => format!("LỖI: không có công cụ tên {name}"),
    }
}

// So dong them / bot (LCS don gian, gioi han kich thuoc).
fn diff_stats(old: &str, new: &str) -> (i64, i64) {
    let a: Vec<&str> = old.lines().take(1200).collect();
    let b: Vec<&str> = new.lines().take(1200).collect();
    let (removed, added) = if a.is_empty() {
        (0, new.lines().count() as i64)
    } else if b.is_empty() {
        (old.lines().count() as i64, 0)
    } else {
        let n = a.len();
        let m = b.len();
        let mut prev = vec![0u32; m + 1];
        let mut cur = vec![0u32; m + 1];
        for i in 1..=n {
            for j in 1..=m {
                cur[j] = if a[i - 1] == b[j - 1] {
                    prev[j - 1] + 1
                } else {
                    prev[j].max(cur[j - 1])
                };
            }
            std::mem::swap(&mut prev, &mut cur);
            cur.iter_mut().for_each(|x| *x = 0);
        }
        let lcs = prev[m] as i64;
        ((n as i64) - lcs, (m as i64) - lcs)
    };
    (added, removed)
}

// ---------------------------------------------------------------------------
// Vong lap agent
// ---------------------------------------------------------------------------

fn run_agent(app: AppHandle, state: AppState, cfg: Config, root: PathBuf, history: Vec<Value>, text: String, attachments: Vec<Value>, auto_approve: bool) {
    state.inner.stop.store(false, Ordering::SeqCst);
    state.inner.running.store(true, Ordering::SeqCst);

    let mut messages: Vec<Value> = vec![json!({"role": "system", "content": system_prompt(&root)})];
    for m in history {
        if m.get("role").and_then(|v| v.as_str()).map(|r| r != "system").unwrap_or(false) {
            messages.push(m);
        }
    }
    let (att_text, att_images) = attachment_blocks(&attachments);
    let user_text = if att_text.trim().is_empty() {
        text.clone()
    } else {
        format!("{text}\n\n{att_text}")
    };
    let user_content = if att_images.is_empty() {
        json!(user_text)
    } else {
        let mut parts: Vec<Value> = vec![json!({"type": "text", "text": user_text})];
        parts.extend(att_images);
        Value::Array(parts)
    };
    messages.push(json!({"role": "user", "content": user_content}));

    let mut tokens_in: u64 = 0;
    let mut tokens_out: u64 = 0;

    let send_history = |app: &AppHandle, messages: &Vec<Value>| {
        let hist: Vec<Value> = messages
            .iter()
            .filter(|m| m.get("role").and_then(|v| v.as_str()) != Some("system"))
            .cloned()
            .collect();
        let hist = sanitize_history(hist);
        emit(app, json!({"type": "history", "messages": hist}));
    };

    let mut flattened = false;
    'outer: for step in 0..MAX_STEPS {
        if state.inner.stop.load(Ordering::SeqCst) {
            emit(&app, json!({"type": "stopped"}));
            break 'outer;
        }
        let resp = match chat_completion(&cfg, &messages, Some(tools())) {
            Ok(r) => r,
            Err(e) => {
                if !flattened && has_array_content(&messages) {
                    flatten_images(&mut messages);
                    flattened = true;
                    match chat_completion(&cfg, &messages, Some(tools())) {
                        Ok(r2) => r2,
                        Err(e2) => {
                            emit(&app, json!({"type": "error", "message": e2}));
                            break 'outer;
                        }
                    }
                } else {
                    emit(&app, json!({"type": "error", "message": e}));
                    break 'outer;
                }
            }
        };
        let usage = resp.get("usage").cloned().unwrap_or_else(|| json!({}));
        tokens_in += usage.get("prompt_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
        tokens_out += usage.get("completion_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
        emit(&app, json!({"type": "usage", "tokens_in": tokens_in, "tokens_out": tokens_out}));

        let choices = resp.get("choices").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        if choices.is_empty() {
            let err_text = format!("API trả về không có lựa chọn nào: {}", resp.to_string().chars().take(400).collect::<String>());
            emit(&app, json!({"type": "error", "message": err_text}));
            break 'outer;
        }
        let msg = choices[0].get("message").cloned().unwrap_or_else(|| json!({}));

        let reasoning = msg
            .get("reasoning_content")
            .and_then(|v| v.as_str())
            .or_else(|| msg.get("reasoning").and_then(|v| v.as_str()))
            .unwrap_or("");
        if !reasoning.is_empty() {
            emit(&app, json!({"type": "reasoning", "text": reasoning}));
        }

        let content = match msg.get("content") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Array(parts)) => parts
                .iter()
                .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                .collect::<Vec<_>>()
                .join(""),
            _ => String::new(),
        };
        let tool_calls = msg.get("tool_calls").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        if !content.trim().is_empty() {
            emit(
                &app,
                json!({"type": "assistant", "text": content.trim(), "final": tool_calls.is_empty()}),
            );
        }
        if tool_calls.is_empty() {
            break 'outer;
        }
        messages.push(json!({
            "role": "assistant",
            "content": content,
            "tool_calls": tool_calls,
        }));
        for (idx, tc) in tool_calls.iter().enumerate() {
            if state.inner.stop.load(Ordering::SeqCst) {
                emit(&app, json!({"type": "stopped"}));
                break 'outer;
            }
            let fn_obj = tc.get("function").cloned().unwrap_or_else(|| json!({}));
            let name = fn_obj.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let tc_id = tc
                .get("id")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("call_{step}_{idx}"));
            let raw_args = fn_obj.get("arguments").cloned().unwrap_or_else(|| json!("{}"));
            let mut targs: Value = json!({});
            let mut parse_err: Option<String> = None;
            match &raw_args {
                Value::String(s) => match serde_json::from_str::<Value>(s) {
                    Ok(v @ Value::Object(_)) => targs = v,
                    Ok(_) => {}
                    Err(_) => parse_err = Some(format!("LỖI: arguments không hợp lệ: {}", s.chars().take(200).collect::<String>())),
                },
                Value::Object(_) => targs = raw_args.clone(),
                _ => {}
            }
            emit(&app, json!({"type": "tool_start", "id": tc_id, "name": name, "args": targs}));

            let result: String;
            let mut ok = false;
            let started = Instant::now();
            if let Some(err) = parse_err {
                result = err;
            } else {
                let path_before = if name == "write_file" || name == "replace_in_file" {
                    let p = targs.get("path").and_then(|v| v.as_str()).unwrap_or("");
                    resolve_in_root(&root, p)
                        .ok()
                        .and_then(|f| if f.is_file() { fs::read_to_string(f).ok() } else { None })
                } else {
                    None
                };
                result = execute_tool(&app, &state, &root, &name, &targs, auto_approve);
                ok = !result.starts_with("LỖI:") && !result.contains("Người dùng đã từ chối");
                if ok && (name == "write_file" || name == "replace_in_file") {
                    let path = targs.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    if !path.is_empty() {
                        let after = resolve_in_root(&root, &path)
                            .ok()
                            .and_then(|f| fs::read_to_string(f).ok())
                            .unwrap_or_default();
                        let before = path_before.unwrap_or_default();
                        let (added, removed) = diff_stats(&before, &after);
                        emit(
                            &app,
                            json!({"type": "file_changed", "path": path, "action": name, "added": added, "removed": removed}),
                        );
                    }
                }
            }
            let duration = started.elapsed().as_secs_f64();
            emit(
                &app,
                json!({
                    "type": "tool_end",
                    "id": tc_id,
                    "name": name,
                    "args": targs,
                    "result": result,
                    "ok": ok,
                    "duration": duration
                }),
            );
            messages.push(json!({
                "role": "tool",
                "tool_call_id": tc_id,
                "content": result
            }));
        }
    }

    send_history(&app, &messages);
    state.inner.running.store(false, Ordering::SeqCst);
    emit(&app, json!({"type": "done"}));
}

// ---------------------------------------------------------------------------
// Lenh Tauri
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Value {
    let cfg = load_config();
    let root = current_root(&state);
    json!({
        "base_url": cfg.base_url,
        "api_key": cfg.api_key,
        "model": cfg.model,
        "root": root.to_string_lossy(),
        "reasoning": cfg.reasoning,
        "version": VERSION,
    })
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>, base_url: String, api_key: String, model: String, reasoning: Option<String>) -> Result<Value, String> {
    let mut cfg = load_config();
    cfg.base_url = if base_url.trim().is_empty() { DEFAULT_BASE_URL.to_string() } else { base_url.trim().trim_end_matches('/').to_string() };
    cfg.api_key = api_key.trim().to_string();
    cfg.model = model.trim().to_string();
    if let Some(r) = reasoning {
        cfg.reasoning = clean_reasoning(&r);
    }
    cfg.root = current_root(&state).to_string_lossy().to_string();
    save_config(&cfg)?;
    Ok(json!({"base_url": cfg.base_url, "api_key": cfg.api_key, "model": cfg.model, "reasoning": cfg.reasoning}))
}

#[tauri::command]
async fn fetch_models() -> Result<Vec<String>, String> {
    let cfg = load_config();
    if cfg.api_key.trim().is_empty() {
        return Err("Chưa có API Key. Nhập API Key trong Cài đặt trước.".into());
    }
    tauri::async_runtime::spawn_blocking(move || fetch_models_impl(&cfg))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn set_root(state: State<'_, AppState>, path: String) -> Result<String, String> {
    let p = PathBuf::from(path.trim());
    let full = p.canonicalize().map_err(|_| format!("Thư mục không tồn tại: {}", p.display()))?;
    if !full.is_dir() {
        return Err(format!("Không phải là thư mục: {}", full.display()));
    }
    *state.inner.root.lock().unwrap() = full.clone();
    let mut cfg = load_config();
    cfg.root = full.to_string_lossy().to_string();
    let _ = save_config(&cfg);
    Ok(full.to_string_lossy().to_string())
}

#[tauri::command]
fn list_dir(state: State<'_, AppState>, path: String) -> Result<Vec<Value>, String> {
    let root = current_root(&state);
    let target = resolve_in_root(&root, &path)?;
    if !target.is_dir() {
        return Err("Không phải là thư mục".into());
    }
    let mut entries: Vec<PathBuf> = fs::read_dir(&target)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    entries.sort_by(|a, b| {
        let da = a.is_dir();
        let db = b.is_dir();
        db.cmp(&da).then_with(|| {
            a.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
                .cmp(&b.file_name().unwrap_or_default().to_string_lossy().to_lowercase())
        })
    });
    let mut out: Vec<Value> = Vec::new();
    for p in entries.into_iter().take(600) {
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        if name.starts_with('.') && name != ".gitignore" {
            // Van hien thi, chi bo qua ten he thong khong can thiet.
        }
        let rel = p
            .strip_prefix(&root)
            .map(|r| r.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| name.clone());
        let is_dir = p.is_dir();
        let size = if is_dir { 0 } else { p.metadata().map(|m| m.len()).unwrap_or(0) };
        out.push(json!({"name": name, "path": rel, "is_dir": is_dir, "size": size}));
    }
    Ok(out)
}

#[tauri::command]
fn read_text_file(state: State<'_, AppState>, path: String) -> Result<Value, String> {
    let root = current_root(&state);
    let target = resolve_in_root(&root, &path)?;
    if target.is_dir() {
        return Err("Đây là thư mục".into());
    }
    let meta = fs::metadata(&target).map_err(|e| e.to_string())?;
    let size = meta.len();
    let mut file = fs::File::open(&target).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    let limit = MAX_PREVIEW_BYTES as usize;
    let mut chunk = vec![0u8; 64 * 1024];
    let mut truncated = false;
    loop {
        let n = file.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        if buf.len() + n > limit {
            let take = limit.saturating_sub(buf.len());
            buf.extend_from_slice(&chunk[..take]);
            truncated = true;
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    if buf.contains(&0) {
        return Ok(json!({"binary": true, "size": size, "content": "", "lines": 0, "truncated": false}));
    }
    let content = String::from_utf8_lossy(&buf).to_string();
    let lines = content.lines().count();
    Ok(json!({"binary": false, "size": size, "content": content, "lines": lines, "truncated": truncated}))
}

#[tauri::command]
fn send_message(app: AppHandle, state: State<'_, AppState>, text: String, history: Vec<Value>, attachments: Vec<Value>, auto_approve: bool) -> Result<(), String> {
    if state.inner.running.load(Ordering::SeqCst) {
        return Err("Dyllo Agent đang bận. Đợi xong hoặc bấm dừng trước.".into());
    }
    let cfg = load_config();
    if cfg.api_key.trim().is_empty() {
        return Err("Chưa có API Key. Mở Cài đặt để nhập API Key.".into());
    }
    if cfg.model.trim().is_empty() {
        return Err("Chưa chọn model. Mở Cài đặt để chọn model.".into());
    }
    let root = current_root(&state);
    let st = state.inner().clone();
    thread::spawn(move || {
        run_agent(app, st, cfg, root, history, text, attachments, auto_approve);
    });
    Ok(())
}

#[tauri::command]
fn stop_agent(state: State<'_, AppState>) {
    state.inner.stop.store(true, Ordering::SeqCst);
    let pid = *state.inner.child_pid.lock().unwrap();
    if let Some(p) = pid {
        kill_tree(p);
    }
}

#[tauri::command]
fn answer_confirm(state: State<'_, AppState>, ok: bool) {
    let sender = state.inner.confirm_tx.lock().unwrap().take();
    if let Some(tx) = sender {
        let _ = tx.send(ok);
    }
}

#[tauri::command]
fn describe_attachment(path: String) -> Result<Value, String> {
    let p = PathBuf::from(path.trim())
        .canonicalize()
        .map_err(|_| "Không tìm thấy tệp hoặc thư mục này.".to_string())?;
    let name = p
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| p.to_string_lossy().to_string());
    if p.is_dir() {
        let mut count = 0usize;
        count_folder_files(&p, 0, &mut count);
        return Ok(json!({
            "name": name,
            "kind": "folder",
            "path": p.to_string_lossy(),
            "size": 0,
            "file_count": count
        }));
    }
    let meta = fs::metadata(&p).map_err(|e| format!("Không đọc được tệp: {e}"))?;
    let size = meta.len();
    if let Some(mime) = image_mime(&p) {
        if size <= MAX_IMAGE_BYTES {
            let bytes = fs::read(&p).map_err(|e| format!("Không đọc được ảnh: {e}"))?;
            return Ok(json!({
                "name": name,
                "kind": "image",
                "path": p.to_string_lossy(),
                "size": size,
                "data_url": format!("data:{mime};base64,{}", b64_encode(&bytes))
            }));
        }
    }
    Ok(json!({
        "name": name,
        "kind": "text",
        "path": p.to_string_lossy(),
        "size": size
    }))
}

#[tauri::command]
async fn pick_files(app: AppHandle) -> Result<Vec<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = mpsc::channel::<Vec<String>>();
    app.dialog()
        .file()
        .set_title("Chọn tệp để gửi cho Dyllo Agent")
        .pick_files(move |fs| {
            let list = fs
                .unwrap_or_default()
                .into_iter()
                .map(|f| f.to_string())
                .collect::<Vec<_>>();
            let _ = tx.send(list);
        });
    rx.recv_timeout(Duration::from_secs(600))
        .map_err(|_| "Không chọn được tệp".to_string())
}

#[tauri::command]
async fn pick_attach_folder(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = mpsc::channel::<Option<String>>();
    app.dialog()
        .file()
        .set_title("Chọn thư mục để gửi cho Dyllo Agent")
        .pick_folder(move |f| {
            let _ = tx.send(f.map(|p| p.to_string()));
        });
    rx.recv_timeout(Duration::from_secs(600))
        .map_err(|_| "Không chọn được thư mục".to_string())
}

#[tauri::command]
async fn pick_directory(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = mpsc::channel::<Option<String>>();
    app.dialog()
        .file()
        .set_title("Chọn thư mục làm việc")
        .pick_folder(move |f| {
            let _ = tx.send(f.map(|p| p.to_string()));
        });
    rx.recv_timeout(Duration::from_secs(600)).map_err(|_| "Không chọn được thư mục".to_string())
}

// ---------------------------------------------------------------------------
// Khoi dong
// ---------------------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let cfg = load_config();
    let mut root = if cfg.root.trim().is_empty() { home_dir() } else { PathBuf::from(cfg.root.trim()) };
    root = root.canonicalize().unwrap_or_else(|_| home_dir());
    if !root.is_dir() {
        root = home_dir();
    }
    let state = AppState {
        inner: Arc::new(Inner {
            root: Mutex::new(root),
            stop: AtomicBool::new(false),
            running: AtomicBool::new(false),
            confirm_tx: Mutex::new(None),
            child_pid: Mutex::new(None),
        }),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            fetch_models,
            set_root,
            list_dir,
            read_text_file,
            send_message,
            stop_agent,
            answer_confirm,
            pick_directory,
            pick_files,
            pick_attach_folder,
            describe_attachment
        ])
        .run(tauri::generate_context!())
        .expect("Lỗi khi chạy Dyllo Agent");
}
