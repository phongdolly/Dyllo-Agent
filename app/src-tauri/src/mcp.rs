// Dyllo Agent - MCP client (stdio): doc mcp.json, khoi dong server, goi cong cu.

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
            if cfg.get("command").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false) {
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
        if let Err(_) = ensure_server(&name, &cfg) {
            continue;
        }
        let tools = {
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
    let mut map = procs().lock().unwrap();
    let proc_ = match map.get_mut(&server) {
        Some(p) => p,
        None => return format!("LỖI: MCP server '{server}' chưa chạy"),
    };
    match request(proc_, "tools/call", json!({"name": tool, "arguments": args}), 120) {
        Ok(res) => {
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
