// Dyllo Agent - CLI (chay tu terminal khi goi Dyllo Agent.exe voi tham so).
// Ho tro: --version, --help, ask, models, status, doctor, open-config, chat-list, chat-delete, ping.

use crate::{chat_completion, config_dir, fetch_models_impl, load_config, system_prompt, VERSION};
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const HELP: &str = r#"Dyllo Agent (CLI)

Cach dung: Dyllo Agent.exe <lenh> [tham so]
(Khong co lenh: mo app desktop binh thuong)

Lenh:
  --version, -V          In phien ban
  --help, -h             In tro giup nay
  status                 Xem trang thai cau hinh (base_url, model, cwd, running web)
  doctor                 Kiem tra cau hinh, khoa API, ket noi meoai, thu muc lam viec, git, web server
  models                 Lay danh sach model tu base_url
  ask "<cau hoi>"        Hoi agent mot lan, in cau tra loi ra terminal
  chat-list              Liet ke cac cuoc tro chuyen da luu
  chat-delete <id>       Xoa mot cuoc tro chuyen da luu
  open-config            Mo thu muc cau hinh %APPDATA%\Dyllo Agent
  ping                   Goi http://127.0.0.1:4870/api/ping neu app dang chay

Tuy chon cho ask:
  --cwd <duong_dan>      Thu muc lam viec (mac dinh: cwd hien tai)
  --model <ten>          Model (mac dinh trong config)
  --max-iter N           So buoc toi da (mac dinh 8)
  --json                 In cau tra loi dang JSON
"#;

pub fn is_cli_invocation(args: &[String]) -> bool {
    let Some(first) = args.first() else { return false; };
    matches!(
        first.to_lowercase().as_str(),
        "--version" | "-v" | "--help" | "-h" | "help" | "status" | "doctor" | "models" | "ask" | "chat-list" | "chat-delete" | "open-config" | "ping"
    )
}

fn now_iso() -> String {
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let secs = ms / 1000;
    let days = secs / 86400;
    let rem = secs % 86400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    format!("epoch+{days}d {h:02}:{m:02}:{s:02}")
}

fn chat_db_path() -> PathBuf {
    config_dir().join("chats.json")
}

fn load_chats() -> Vec<Value> {
    fs::read_to_string(chat_db_path())
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .map(|v| v.as_array().cloned().unwrap_or_default())
        .unwrap_or_default()
}

fn save_chats(chats: &[Value]) -> Result<(), String> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string(&Value::Array(chats.to_vec())).map_err(|e| e.to_string())?;
    fs::write(chat_db_path(), text).map_err(|e| e.to_string())
}

fn arg_val(args: &[String], key: &str) -> Option<String> {
    args.iter().position(|a| a == key).and_then(|i| args.get(i + 1)).cloned()
}

fn has_flag(args: &[String], key: &str) -> bool {
    args.iter().any(|a| a == key)
}

fn http_get(url: &str, timeout_secs: u64) -> Result<(u16, String), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(2))
        .timeout(Duration::from_secs(timeout_secs))
        .build();
    match agent.get(url).call() {
        Ok(r) => {
            let mut s = String::new();
            let _ = r.into_reader().read_to_string(&mut s);
            Ok((200, s))
        }
        Err(ureq::Error::Status(code, r)) => {
            let mut s = String::new();
            let _ = r.into_reader().read_to_string(&mut s);
            Ok((code, s))
        }
        Err(e) => Err(e.to_string()),
    }
}

fn tcp_ping(port: u16) -> Result<String, String> {
    let addr = format!("127.0.0.1:{port}");
    let mut stream = TcpStream::connect_timeout(
        &addr.parse().map_err(|e| format!("bad addr: {e}"))?,
        Duration::from_secs(1),
    )
    .map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok();
    let req = format!("GET /api/ping HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut buf = String::new();
    stream.read_to_string(&mut buf).map_err(|e| e.to_string())?;
    let body = buf.split("\r\n\r\n").nth(1).unwrap_or("").trim().to_string();
    Ok(body)
}

fn cmd_status(cfg: &crate::Config) -> i32 {
    let cwd = std::env::current_dir().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    let port = cfg.web_port;
    let ping = tcp_ping(port).ok();
    let cfg_key_ok = !cfg.api_key.trim().is_empty();
    println!("Dyllo Agent v{VERSION}");
    println!("- base_url : {}", cfg.base_url);
    println!("- model    : {}", if cfg.model.is_empty() { "(chưa chọn)" } else { &cfg.model });
    println!("- api_key  : {}", if cfg_key_ok { "đã cấu hình (ẩn)" } else { "CHƯA có" });
    println!("- reasoning: {}", if cfg.reasoning.is_empty() { "mặc định" } else { &cfg.reasoning });
    println!("- root(cfg): {}", if cfg.root.is_empty() { "(trống)" } else { &cfg.root });
    println!("- cwd      : {cwd}");
    println!("- web_port : {port} ({})", ping.as_deref().unwrap_or("máy chủ web không chạy"));
    println!("- config   : {}", config_dir().join("config.json").display());
    println!("- time     : {}", now_iso());
    0
}

fn cmd_doctor(cfg: &crate::Config) -> i32 {
    let mut problems = 0u32;
    println!("Dyllo Agent doctor — v{VERSION}");
    let port = cfg.web_port;
    match tcp_ping(port) {
        Ok(body) => println!("[OK] Web server :{port} — {body}"),
        Err(e) => println!("[--] Web server :{port} chưa chạy ({e}) — chỉ cần khi muốn dùng web/điện thoại"),
    }
    if cfg.api_key.trim().is_empty() {
        println!("[LỖI] API key trống — mở app hoặc Cài đặt để nhập key");
        problems += 1;
    } else {
        println!("[OK] API key đã nạp (ẩn)");
    }
    if cfg.model.trim().is_empty() {
        println!("[LỖI] Chưa chọn model");
        problems += 1;
    } else {
        println!("[OK] Model: {}", cfg.model);
    }
    match fetch_models_impl(cfg) {
        Ok(list) => println!("[OK] Kết nối {} — {} model khả dụng", cfg.base_url, list.len()),
        Err(e) => {
            println!("[LỖI] Không gọi được {}: {e}", cfg.base_url);
            problems += 1;
        }
    }
    let cwd = std::env::current_dir().map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."));
    println!("[OK] Thư mục hiện tại: {}", cwd.display());
    if crate::git::is_repo(&cwd) {
        println!("[OK] Git repo, nhánh: {}", crate::git::current_branch(&cwd));
    } else {
        println!("[--] Không phải Git repo (tính năng nhánh/worktree sẽ cần git init)");
    }
    let cfg_file = config_dir().join("config.json");
    if cfg_file.is_file() {
        println!("[OK] config.json tồn tại");
    } else {
        println!("[--] Chưa có config.json ở {}", cfg_file.display());
    }
    println!("Kết quả: {}", if problems == 0 { "sẵn sàng" } else { return 1 });
    0
}

fn cmd_models(cfg: &crate::Config) -> i32 {
    match fetch_models_impl(cfg) {
        Ok(list) => {
            for m in list {
                println!("{m}");
            }
            0
        }
        Err(e) => {
            eprintln!("LỖI: {e}");
            1
        }
    }
}

fn cmd_ask(cfg: &crate::Config, args: &[String]) -> i32 {
    // Gom cau hoi tu cac tham so khong phai co/option.
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        let a = &args[i];
        if matches!(a.as_str(), "--cwd" | "--model" | "--max-iter" | "--reasoning") {
            i += 2;
            continue;
        }
        if a.starts_with("--") {
            i += 1;
            continue;
        }
        parts.push(a.clone());
        i += 1;
    }
    let prompt = parts.join(" ").trim().to_string();
    if prompt.is_empty() {
        eprintln!("LỖI: thiếu câu hỏi. Ví dụ: Dyllo Agent.exe ask \"Giải thích cấu trúc thư mục này\"");
        return 2;
    }
    if cfg.api_key.trim().is_empty() {
        eprintln!("LỖI: chưa có API key. Mở app (Cài đặt) hoặc đặt biến DYLLO_API_KEY.");
        return 1;
    }
    let mut run_cfg = cfg.clone();
    if let Some(m) = arg_val(args, "--model").filter(|s| !s.trim().is_empty()) {
        run_cfg.model = m.trim().to_string();
    }
    if let Some(r) = arg_val(args, "--reasoning") {
        run_cfg.reasoning = crate::clean_reasoning(&r);
    }
    let max_iter = arg_val(args, "--max-iter").and_then(|s| s.parse::<usize>().ok()).unwrap_or(8).clamp(1, 30);
    let root = match arg_val(args, "--cwd") {
        Some(p) => PathBuf::from(&p).canonicalize().unwrap_or_else(|_| PathBuf::from(p)),
        None => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    };
    if !root.is_dir() {
        eprintln!("LỖI: thư mục làm việc không tồn tại: {}", root.display());
        return 1;
    }
    let mut messages: Vec<Value> = vec![json!({"role":"system","content": system_prompt(&root)})];
    messages.push(json!({"role":"user","content": prompt}));
    let tools = crate::tools(&root);
    let mut final_text = String::new();
    for step in 0..max_iter {
        match chat_completion(None, &run_cfg, &messages, Some(tools.clone())) {
            Ok((resp, chosen)) => {
                let msg = resp.pointer("/choices/0/message").cloned().unwrap_or_else(|| json!({}));
                let content = match msg.get("content") {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Array(parts)) => parts.iter().filter_map(|p| p.get("text").and_then(|t| t.as_str())).collect::<Vec<_>>().join(""),
                    _ => String::new(),
                };
                let calls = msg.get("tool_calls").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                if calls.is_empty() {
                    final_text = content.trim().to_string();
                    if final_text.is_empty() {
                        final_text = format!("(không có nội dung trả lời, model={chosen})");
                    }
                    break;
                }
                messages.push(json!({"role":"assistant","content":content,"tool_calls":calls}));
                // Chay tung tool trong CLI (chi tool doc/khong tuong tac UI).
                let state = crate::AppState {
                    inner: std::sync::Arc::new(crate::Inner {
                        root: std::sync::Mutex::new(root.clone()),
                        chats: std::sync::Mutex::new(Vec::new()),
                        runs: std::sync::Mutex::new(std::collections::HashMap::new()),
                    }),
                };
                for (idx, tc) in calls.iter().enumerate() {
                    let f = tc.get("function").cloned().unwrap_or_else(|| json!({}));
                    let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let targs = match f.get("arguments") {
                        Some(Value::String(s)) => serde_json::from_str::<Value>(s).unwrap_or_else(|_| json!({})),
                        Some(v @ Value::Object(_)) => v.clone(),
                        _ => json!({}),
                    };
                    let tc_id = tc.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| format!("cli_{step}_{idx}"));
                    let blocked = matches!(name.as_str(), "ask_user" | "run_command" | "start_background_command" | "delete_path" | "run_as_admin" | "pc_mouse_move" | "pc_mouse_click" | "pc_mouse_scroll" | "pc_mouse_drag" | "pc_type" | "pc_key" | "ui_click" | "ui_set_text" | "ui_activate" | "publish_github_pages" | "spawn_subagent");
                    let result = if blocked {
                        format!("LỖI: công cụ '{name}' cần giao diện app hoặc sự đồng ý của người dùng; không chạy được trong chế độ CLI ask. Hãy trả lời trực tiếp cho người dùng mà không cần công cụ này.")
                    } else {
                        crate::execute_tool(None, &state, &root, &name, &targs, true)
                    };
                    eprintln!("  · {name} -> {} ký tự", result.chars().count());
                    messages.push(json!({"role":"tool","tool_call_id":tc_id,"content":result}));
                }
            }
            Err(e) => {
                eprintln!("LỖI gọi model: {e}");
                return 1;
            }
        }
    }
    if has_flag(args, "--json") {
        println!("{}", json!({"ok": true, "model": run_cfg.model, "answer": final_text, "cwd": root.to_string_lossy()}));
    } else {
        println!("{final_text}");
    }
    0
}

fn cmd_chat_list() -> i32 {
    let chats = load_chats();
    println!("{} cuộc trò chuyện:", chats.len());
    for (i, c) in chats.iter().enumerate() {
        let id = c.get("id").and_then(|v| v.as_str()).unwrap_or("?");
        let title = c.get("title").and_then(|v| v.as_str()).unwrap_or("(không tiêu đề)");
        let root = c.get("root").and_then(|v| v.as_str()).unwrap_or("");
        println!("{}. {} | {} | {}", i + 1, id, title, root);
    }
    0
}

fn cmd_chat_delete(id: &str) -> i32 {
    let id = id.trim();
    if id.is_empty() {
        eprintln!("LỖI: thiếu id cuộc trò chuyện.");
        return 2;
    }
    let mut chats = load_chats();
    let before = chats.len();
    chats.retain(|c| c.get("id").and_then(|v| v.as_str()) != Some(id));
    if chats.len() == before {
        eprintln!("LỖI: không tìm thấy cuộc trò chuyện id '{id}'.");
        return 1;
    }
    match save_chats(&chats) {
        Ok(()) => {
            println!("Đã xoá cuộc trò chuyện {id} khỏi chats.json.");
            0
        }
        Err(e) => {
            eprintln!("LỖI ghi chats.json: {e}");
            1
        }
    }
}

fn cmd_open_config() -> i32 {
    let dir = config_dir();
    let _ = fs::create_dir_all(&dir);
    #[cfg(windows)]
    {
        use std::process::Command;
        let _ = Command::new("explorer").arg(&dir).spawn();
    }
    println!("{}", dir.display());
    0
}

fn cmd_ping(port: u16) -> i32 {
    match tcp_ping(port) {
        Ok(body) => {
            println!("{body}");
            0
        }
        Err(e) => {
            eprintln!("Không có máy chủ web ở cổng {port}: {e}");
            1
        }
    }
}

pub fn run(args: &[String]) -> i32 {
    let first = args.first().map(|s| s.to_lowercase()).unwrap_or_default();
    match first.as_str() {
        "--version" | "-v" => {
            println!("Dyllo Agent {VERSION}");
            0
        }
        "--help" | "-h" | "help" => {
            print!("{HELP}");
            0
        }
        "status" => cmd_status(&load_config()),
        "doctor" => cmd_doctor(&load_config()),
        "models" => cmd_models(&load_config()),
        "ask" => cmd_ask(&load_config(), &args[1..]),
        "chat-list" => cmd_chat_list(),
        "chat-delete" => cmd_chat_delete(&args.get(1).cloned().unwrap_or_default()),
        "open-config" => cmd_open_config(),
        "ping" => cmd_ping(load_config().web_port),
        _ => {
            // Tham so la .exe -> mo app desktop (khong phai CLI).
            let cfg = load_config();
            let _ = http_get(&format!("http://127.0.0.1:{}/api/ping", cfg.web_port), 1);
            0
        }
    }
}

// Gioi thieu: _ = Path de tranh canh bao khi khong dung Path truc tiep
#[allow(dead_code)]
fn _path_marker(_p: &Path) {}
