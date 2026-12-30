// Dyllo Agent - MCP client: doc mcp.json, khoi dong server (stdio) hoac goi server tu xa (Streamable HTTP), goi cong cu.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");

struct ServerProc {
    child: Child,
    stdin: ChildStdin,
    rx: mpsc::Receiver<String>,
    next_id: u64,
    tools: Vec<Value>,
}

static PROCS: OnceLock<Mutex<HashMap<String, ServerProc>>> = OnceLock::new();
static TOOL_MAP: OnceLock<Mutex<HashMap<String, (String, String)>>> = OnceLock::new();

fn procs() -> &'static Mutex<HashMap<String, ServerProc>> {
    PROCS.get_or_init(|| Mutex::new(HashMap::new()))
}
fn tool_map() -> &'static Mutex<HashMap<String, (String, String)>> {
    TOOL_MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn config_dir() -> PathBuf {
    match std::env::var("APPDATA") {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v).join("Dyllo Agent"),
        _ => PathBuf::from("."),
    }
}

pub fn config_path() -> PathBuf {
    config_dir().join("mcp.json")
}

fn ensure_config_file() {
    let p = config_path();
    if !p.exists() {
        let _ = fs::create_dir_all(config_dir());
        let sample = json!({
            "servers": {},
            "_huong_dan": "Them server MCP (stdio) vao servers. Vi du: \"filesystem\": {\"command\": \"npx\", \"args\": [\"-y\", \"@modelcontextprotocol/server-filesystem\", \"C:/duong/dan\"], \"env\": {}, \"disabled\": false}. Dat disabled=true de tat server."
        });
        let _ = fs::write(p, serde_json::to_string_pretty(&sample).unwrap_or_default());
    }
}

pub fn load_servers() -> Vec<(String, Value)> {
    ensure_config_file();
    let raw = match fs::read_to_string(config_path()) {
        Ok(r) => r,
        Err(_) => return Vec::new(),
    };
    let data: Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    let mut out = Vec::new();
    if let Some(obj) = data.get("servers").and_then(|v| v.as_object()) {
        for (name, cfg) in obj {
            if cfg.get("disabled").and_then(|v| v.as_bool()).unwrap_or(false) {
                continue;
            }
            if cfg.get("enabled").and_then(|v| v.as_bool()).map(|e| !e).unwrap_or(false) {
                continue;
            }
            let has_command = cfg.get("command").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false);
            let has_url = cfg.get("url").and_then(|v| v.as_str()).map(|s| s.trim().starts_with("http")).unwrap_or(false);
            if has_command || has_url {
                out.push((name.clone(), cfg.clone()));
            }
        }
    }
    out
}

// Dung het cac server MCP dang chay (sau khi doi cau hinh).
pub fn reset_all() {
    let mut map = procs().lock().unwrap();
    for (_, mut p) in map.drain() {
        let _ = p.child.kill();
        let _ = p.child.wait();
    }
    tool_map().lock().unwrap().clear();
    remotes().lock().unwrap().clear();
}

// ---------------------------------------------------------------------------
// MCP tu xa: Streamable HTTP (JSON-RPC qua POST, ho tro phan hoi SSE)
// ---------------------------------------------------------------------------

struct Remote {
    url: String,
    headers: Vec<(String, String)>,
    session: String,
    next_id: u64,
    tools: Vec<Value>,
}

static REMOTES: OnceLock<Mutex<HashMap<String, Remote>>> = OnceLock::new();

fn remotes() -> &'static Mutex<HashMap<String, Remote>> {
    REMOTES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn is_remote_cfg(cfg: &Value) -> bool {
    cfg.get("url")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().starts_with("http://") || s.trim().starts_with("https://"))
        .unwrap_or(false)
}

fn remote_headers(cfg: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(obj) = cfg.get("headers").and_then(|v| v.as_object()) {
        for (k, v) in obj {
            let val = match v {
                Value::String(s) => s.clone(),
                Value::Null => continue,
                other => other.to_string(),
            };
            if !k.trim().is_empty() {
                out.push((k.trim().to_string(), val.trim().to_string()));
            }
        }
    }
    out
}

// Gui 1 POST JSON-RPC, tra ve (session id, content-type, body).
fn remote_post(
    url: &str,
    headers: &[(String, String)],
    session: &str,
    body: &Value,
    timeout: u64,
) -> Result<(String, String, String), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(timeout))
        .build();
    let text_body = serde_json::to_string(body).map_err(|e| e.to_string())?;
    let mut req = agent
        .post(url)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json, text/event-stream")
        .set("User-Agent", &format!("Dyllo-Agent/{VERSION}"));
    for (k, v) in headers {
        req = req.set(k, v);
    }
    if !session.is_empty() {
        req = req.set("Mcp-Session-Id", session);
    }
    let resp = match req.send_string(&text_body) {
        Ok(r) => r,
        Err(ureq::Error::Status(code, r)) => {
            let sess = r.header("mcp-session-id").unwrap_or("").to_string();
            let mut s = String::new();
            let _ = r.into_reader().take(4000).read_to_string(&mut s);
            if (200..300).contains(&code) {
                return Ok((sess, "".into(), s));
            }
            return Err(format!(
                "MCP HTTP {code}: {}",
                s.chars().take(300).collect::<String>()
            ));
        }
        Err(e) => return Err(format!("không kết nối được MCP HTTP ({url}): {e}")),
    };
    let ct = resp.header("content-type").unwrap_or("").to_lowercase();
    let sess = resp.header("mcp-session-id").unwrap_or("").to_string();
    let mut s = String::new();
    let _ = resp.into_reader().take(4_000_000).read_to_string(&mut s);
    Ok((sess, ct, s))
}

fn remote_parse_result(ct: &str, body: &str, id: u64) -> Result<Value, String> {
    let pick = |v: &Value| -> Option<Result<Value, String>> {
        if v.get("id").and_then(|x| x.as_u64()) == Some(id) {
            if let Some(err) = v.get("error") {
                return Some(Err(format!("MCP lỗi: {err}")));
            }
            return Some(Ok(v.get("result").cloned().unwrap_or_else(|| json!({}))));
        }
        None
    };
    let trimmed = body.trim();
    if ct.contains("text/event-stream") || trimmed.starts_with("event:") || trimmed.starts_with("data:") {
        let mut joined: Vec<String> = Vec::new();
        for line in trimmed.lines() {
            let l = line.trim();
            if let Some(data) = l.strip_prefix("data:") {
                let data = data.trim();
                if data.is_empty() || data == "[DONE]" {
                    continue;
                }
                joined.push(data.to_string());
                if let Ok(v) = serde_json::from_str::<Value>(data) {
                    if let Some(r) = pick(&v) {
                        return r;
                    }
                }
            } else if l.is_empty() && !joined.is_empty() {
                // Gop cac dong data cua cung mot su kien neu JSON bi tach dong.
                let all = joined.join("");
                joined.clear();
                if let Ok(v) = serde_json::from_str::<Value>(&all) {
                    if let Some(r) = pick(&v) {
                        return r;
                    }
                }
            }
        }
        if !joined.is_empty() {
            if let Ok(v) = serde_json::from_str::<Value>(&joined.join("")) {
                if let Some(r) = pick(&v) {
                    return r;
                }
            }
        }
        return Err("MCP HTTP không trả kết quả đúng (SSE rỗng).".into());
    }
    if trimmed.is_empty() {
        return Err("MCP HTTP trả phản hồi rỗng.".into());
    }
    let v: Value = serde_json::from_str(trimmed).map_err(|e| format!("MCP HTTP trả dữ liệu không đúng: {e}"))?;
    match pick(&v) {
        Some(r) => r,
        None => Ok(v),
    }
}

fn remote_rpc(
    url: &str,
    headers: &[(String, String)],
    session: &str,
    id: u64,
    method: &str,
    params: Value,
    timeout: u64,
) -> Result<(String, Value), String> {
    let body = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
    let (sess, ct, text) = remote_post(url, headers, session, &body, timeout)?;
    let res = remote_parse_result(&ct, &text, id)?;
    Ok((sess, res))
}

fn remote_notify(
    url: &str,
    headers: &[(String, String)],
    session: &str,
    method: &str,
    timeout: u64,
) -> Result<String, String> {
    let body = json!({"jsonrpc": "2.0", "method": method});
    let (sess, _ct, _t) = remote_post(url, headers, session, &body, timeout)?;
    Ok(sess)
}

fn ensure_remote(name: &str, cfg: &Value) -> Result<(), String> {
    let url = cfg.get("url").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(format!("MCP server '{name}': url phải bắt đầu bằng http:// hoặc https://"));
    }
    let mut headers = remote_headers(cfg);
    let mut map = remotes().lock().unwrap();
    if map.get(name).map(|r| r.url == url).unwrap_or(false) {
        return Ok(());
    }
    let init = json!({
        "protocolVersion": "2025-03-26",
        "capabilities": {},
        "clientInfo": {"name": "dyllo-agent", "version": VERSION}
    });
    let (mut sess, res) = remote_rpc(&url, &headers, "", 1, "initialize", init, 30)
        .map_err(|e| format!("MCP server '{name}': {e}"))?;
    let proto = res
        .get("protocolVersion")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("2025-03-26")
        .to_string();
    headers.push(("MCP-Protocol-Version".to_string(), proto));
    let s2 = remote_notify(&url, &headers, &sess, "notifications/initialized", 15).unwrap_or_default();
    if !s2.is_empty() {
        sess = s2;
    }
    let (_s3, list) = remote_rpc(&url, &headers, &sess, 2, "tools/list", json!({}), 30)
        .map_err(|e| format!("MCP server '{name}': {e}"))?;
    let tools = list.get("tools").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    map.insert(
        name.to_string(),
        Remote { url, headers, session: sess, next_id: 2, tools },
    );
    // Ghi chu: danh sach tool cua server tu xa da san sang.
    Ok(())
}

fn format_mcp_result(res: &Value) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(arr) = res.get("content").and_then(|v| v.as_array()) {
        for c in arr {
            match c.get("type").and_then(|v| v.as_str()) {
                Some("text") => {
                    if let Some(t) = c.get("text").and_then(|v| v.as_str()) {
                        parts.push(t.to_string());
                    }
                }
                Some("image") => parts.push("[ảnh từ MCP]".into()),
                Some("resource") => {
                    if let Some(t) = c.get("resource").and_then(|r| r.get("text")).and_then(|v| v.as_str()) {
                        parts.push(t.to_string());
                    } else {
                        parts.push("[tài nguyên từ MCP]".into());
                    }
                }
                _ => {}
            }
        }
    }
    if parts.is_empty() {
        parts.push(res.to_string());
    }
    let mut text = parts.join("\n");
    if res.get("isError").and_then(|v| v.as_bool()).unwrap_or(false) {
        text = format!("LỖI: {text}");
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() > 12000 {
        text = format!("{}\n... (đã cắt bớt)", chars[..12000].iter().collect::<String>());
    }
    text
}

fn sanitize(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    s.chars().take(40).collect()
}

fn send_msg(proc_: &mut ServerProc, msg: &Value) -> Result<(), String> {
    let line = serde_json::to_string(msg).map_err(|e| e.to_string())?;
    proc_
        .stdin
        .write_all(line.as_bytes())
        .and_then(|_| proc_.stdin.write_all(b"\n"))
        .and_then(|_| proc_.stdin.flush())
        .map_err(|e| format!("MCP ghi lỗi: {e}"))
}

fn request(proc_: &mut ServerProc, method: &str, params: Value, timeout_secs: u64) -> Result<Value, String> {
    proc_.next_id += 1;
    let id = proc_.next_id;
    send_msg(proc_, &json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
    let deadline = std::time::Instant::now() + Duration::from_secs(timeout_secs);
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return Err(format!("MCP hết thời gian chờ ({method})"));
        }
        match proc_.rx.recv_timeout(left) {
            Ok(line) => {
                let v: Value = match serde_json::from_str(&line) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                if v.get("id").and_then(|x| x.as_u64()) == Some(id) {
                    if let Some(err) = v.get("error") {
                        return Err(format!("MCP lỗi: {}", err));
                    }
                    return Ok(v.get("result").cloned().unwrap_or_else(|| json!({})));
                }
                // Thong bao khac (khong phai ket qua cua minh) thi bo qua.
            }
            Err(mpsc::RecvTimeoutError::Timeout) => return Err(format!("MCP hết thời gian chờ ({method})")),
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err("MCP server đã dừng".into()),
        }
    }
}

#[cfg(windows)]
fn no_window(cmd: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000)
}
#[cfg(not(windows))]
fn no_window(cmd: &mut Command) -> &mut Command {
    cmd
}

fn spawn_server(name: &str, cfg: &Value) -> Result<ServerProc, String> {
    let command = cfg.get("command").and_then(|v| v.as_str()).unwrap_or("").trim();
    if command.is_empty() {
        return Err("thiếu command".into());
    }
    let mut cmd = Command::new(command);
    if let Some(args) = cfg.get("args").and_then(|v| v.as_array()) {
        for a in args {
            if let Some(s) = a.as_str() {
                cmd.arg(s);
            }
        }
    }
    if let Some(env) = cfg.get("env").and_then(|v| v.as_object()) {
        for (k, v) in env {
            if let Some(s) = v.as_str() {
                cmd.env(k, s);
            }
        }
    }
    if let Some(cwd) = cfg.get("cwd").and_then(|v| v.as_str()) {
        if !cwd.trim().is_empty() {
            cmd.current_dir(cwd);
        }
    }
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        no_window(&mut cmd);
    }
    let mut child = cmd.spawn().map_err(|e| format!("không khởi động được '{command}': {e}"))?;
    let stdin = child.stdin.take().ok_or("không mở được stdin")?;
    let stdout = child.stdout.take().ok_or("không mở được stdout")?;
    let (tx, rx) = mpsc::channel::<String>();
    thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            match line {
                Ok(l) => {
                    if tx.send(l).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    let mut proc_ = ServerProc { child, stdin, rx, next_id: 0, tools: Vec::new() };
    // Bat tay MCP
    let init = request(
        &mut proc_,
        "initialize",
        json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "dyllo-agent", "version": VERSION}
        }),
        25,
    )
    .map_err(|e| format!("MCP server '{name}': {e}"))?;
    let _ = init;
    let _ = send_msg(&mut proc_, &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    let list = request(&mut proc_, "tools/list", json!({}), 25).map_err(|e| format!("MCP server '{name}': {e}"))?;
    proc_.tools = list.get("tools").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    Ok(proc_)
}

fn ensure_server(name: &str, cfg: &Value) -> Result<(), String> {
    let mut map = procs().lock().unwrap();
    let alive = map.get_mut(name).map(|p| matches!(p.child.try_wait(), Ok(None))).unwrap_or(false);
    if alive {
        return Ok(());
    }
    map.remove(name);
    let proc_ = spawn_server(name, cfg)?;
    map.insert(name.to_string(), proc_);
    Ok(())
}

// Lay danh sach tool tu tat ca server MCP, them vao danh sach tool cho model.
pub fn tool_definitions() -> Vec<Value> {
    let mut out = Vec::new();
    let mut mapping: HashMap<String, (String, String)> = HashMap::new();
    for (name, cfg) in load_servers() {
        let tools = if is_remote_cfg(&cfg) {
            if ensure_remote(&name, &cfg).is_err() {
                continue;
            }
            let map = remotes().lock().unwrap();
            map.get(&name).map(|r| r.tools.clone()).unwrap_or_default()
        } else {
            if ensure_server(&name, &cfg).is_err() {
                continue;
            }
            let mut map = procs().lock().unwrap();
            match map.get_mut(&name) {
                Some(p) => p.tools.clone(),
                None => Vec::new(),
            }
        };
        for t in tools {
            let tname = t.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if tname.is_empty() {
                continue;
            }
            let full = format!("mcp__{}__{}", sanitize(&name), sanitize(&tname));
            let desc = t.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let params = t.get("inputSchema").cloned().unwrap_or_else(|| json!({"type": "object", "properties": {}}));
            mapping.insert(full.clone(), (name.clone(), tname.clone()));
            out.push(json!({
                "type": "function",
                "function": {
                    "name": full,
                    "description": format!("[MCP {}] {}", name, desc),
                    "parameters": params
                }
            }));
        }
    }
    *tool_map().lock().unwrap() = mapping;
    out
}

pub fn is_mcp_tool(name: &str) -> bool {
    tool_map().lock().unwrap().contains_key(name)
}

pub fn call_tool(name: &str, args: &Value) -> String {
    let entry = tool_map().lock().unwrap().get(name).cloned();
    let (server, tool) = match entry {
        Some(v) => v,
        None => {
            // Thu nap lai danh sach (server co the vua bat).
            tool_definitions();
            match tool_map().lock().unwrap().get(name).cloned() {
                Some(v) => v,
                None => return format!("LỖI: không tìm thấy công cụ MCP {name}"),
            }
        }
    };
    let cfg = load_servers()
        .into_iter()
        .find(|(n, _)| n == &server)
        .map(|(_, c)| c)
        .unwrap_or(Value::Null);
    if is_remote_cfg(&cfg) {
        if let Err(e) = ensure_remote(&server, &cfg) {
            return format!("LỖI: {e}");
        }
        let (url, headers, session, id) = {
            let mut map = remotes().lock().unwrap();
            let r = match map.get_mut(&server) {
                Some(r) => r,
                None => return format!("LỖI: MCP server '{server}' chưa sẵn sàng"),
            };
            r.next_id += 1;
            (r.url.clone(), r.headers.clone(), r.session.clone(), r.next_id)
        };
        return match remote_rpc(&url, &headers, &session, id, "tools/call", json!({"name": tool, "arguments": args}), 120) {
            Ok((sess, res)) => {
                if !sess.is_empty() {
                    if let Some(r) = remotes().lock().unwrap().get_mut(&server) {
                        r.session = sess;
                    }
                }
                format_mcp_result(&res)
            }
            Err(e) => format!("LỖI: {e}"),
        };
    }
    let mut map = procs().lock().unwrap();
    let proc_ = match map.get_mut(&server) {
        Some(p) => p,
        None => return format!("LỖI: MCP server '{server}' chưa chạy"),
    };
    match request(proc_, "tools/call", json!({"name": tool, "arguments": args}), 120) {
        Ok(res) => format_mcp_result(&res),
        Err(e) => format!("LỖI: {e}"),
    }
}

// Dung de kiem tra (khong dung cho model): so server va so tool.
#[allow(dead_code)]
pub fn summary() -> String {
    let mut lines: Vec<String> = Vec::new();
    let servers = load_servers();
    if servers.is_empty() {
        return "Chưa cấu hình MCP server nào.".into();
    }
    let defs = tool_definitions();
    for (name, _) in &servers {
        let map = procs().lock().unwrap();
        match map.get(name) {
            Some(p) => lines.push(format!("{}: {} công cụ", name, p.tools.len())),
            None => lines.push(format!("{}: không khởi động được", name)),
        }
    }
    format!("{}\nTổng {} công cụ MCP.", lines.join("\n"), defs.len())
}

#[allow(dead_code)]
fn _unused(_: &mut dyn Read) {}
