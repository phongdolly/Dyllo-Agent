// Dyllo Agent - loi agent, cong cu va goi API (Rust).
#![recursion_limit = "1024"]

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

mod artifacts;
mod cli;
mod docread;
mod github;
mod git;
mod mcp;
mod media;
mod net;
mod oauth;
mod pc;
mod repoindex;
mod sched;
mod server;
mod services;
mod shares;
mod sites;
mod templates;
mod uia;

const VERSION: &str = "1.25.0";
const DEFAULT_BASE_URL: &str = "https://meoai.top/api/v1";
const MAX_STEPS: usize = 40;
const MAX_READ_LINES: usize = 400;
const MAX_TOOL_OUTPUT: usize = 12000;
const MAX_PREVIEW_BYTES: u64 = 300_000;
const EV: &str = "dyllo-event";
static UNDO_SEQ: AtomicU64 = AtomicU64::new(0);

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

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
    #[serde(default = "default_true")]
    web_enabled: bool,
    #[serde(default = "default_port")]
    web_port: u16,
    #[serde(default)]
    web_token: String,
    #[serde(default)]
    tunnel_on: bool,
    #[serde(default)]
    autostart: bool,
    #[serde(default)]
    max_chat_tokens: u64,
    #[serde(default = "default_max_rpm")]
    max_requests_per_minute: u32,
    #[serde(default = "default_max_concurrent")]
    max_concurrent_requests: u32,
    #[serde(default = "default_max_retries")]
    max_requests_per_retry: u32,
    #[serde(default = "default_max_body_bytes")]
    max_request_body_bytes: u64,
    #[serde(default = "default_true")]
    enable_context_trim: bool,
    #[serde(default = "default_trim_percent")]
    context_trim_percent: u32,
    #[serde(default)]
    approve_file_changes: bool,
    #[serde(default = "default_true")]
    auto_self_review: bool,
    #[serde(default)]
    enable_schedules: bool,
}

fn default_max_rpm() -> u32 { 120 }
fn default_max_concurrent() -> u32 { 4 }
fn default_max_retries() -> u32 { 4 }
fn default_max_body_bytes() -> u64 { 1_500_000 }
fn default_trim_percent() -> u32 { 70 }

fn default_true() -> bool {
    true
}

fn default_port() -> u16 {
    4870
}

fn gen_token() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut x = (now as u64) ^ ((std::process::id() as u64) << 32) ^ 0x9E37_79B9_7F4A_7C15;
    let mut out = String::new();
    for _ in 0..4 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.push_str(&format!("{:08x}", (x & 0xffff_ffff) as u32));
    }
    out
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
            web_enabled: true,
            web_port: 4870,
            web_token: String::new(),
            tunnel_on: false,
            autostart: false,
            max_chat_tokens: 0,
            max_requests_per_minute: default_max_rpm(),
            max_concurrent_requests: default_max_concurrent(),
            max_requests_per_retry: default_max_retries(),
            max_request_body_bytes: default_max_body_bytes(),
            enable_context_trim: true,
            context_trim_percent: default_trim_percent(),
            approve_file_changes: false,
            auto_self_review: true,
            enable_schedules: true,
        }
    }
}

pub(crate) fn config_dir() -> PathBuf {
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

fn hex_enc(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 2);
    for b in data {
        out.push_str(&format!("{:02x}", b));
    }
    out
}

fn hex_dec(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    if b.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(b.len() / 2);
    for pair in b.chunks(2) {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
    }
    Some(out)
}

#[cfg(windows)]
mod dpapi {
    use std::ffi::c_void;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    pub fn protect(data: &[u8]) -> Option<Vec<u8>> {
        let input = DataBlob { cb_data: data.len() as u32, pb_data: data.as_ptr() as *mut u8 };
        let mut out = DataBlob { cb_data: 0, pb_data: std::ptr::null_mut() };
        let ok = unsafe {
            CryptProtectData(&input, std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), 0x1, &mut out)
        };
        if ok == 0 || out.pb_data.is_null() {
            return None;
        }
        let result = unsafe { std::slice::from_raw_parts(out.pb_data, out.cb_data as usize).to_vec() };
        unsafe {
            LocalFree(out.pb_data as *mut c_void);
        }
        Some(result)
    }

    pub fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
        let input = DataBlob { cb_data: data.len() as u32, pb_data: data.as_ptr() as *mut u8 };
        let mut out = DataBlob { cb_data: 0, pb_data: std::ptr::null_mut() };
        let ok = unsafe {
            CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), 0x1, &mut out)
        };
        if ok == 0 || out.pb_data.is_null() {
            return None;
        }
        let result = unsafe { std::slice::from_raw_parts(out.pb_data, out.cb_data as usize).to_vec() };
        unsafe {
            LocalFree(out.pb_data as *mut c_void);
        }
        Some(result)
    }
}

const KEY_PREFIX: &str = "dpapi:";

pub(crate) fn protect_key(plain: &str) -> Result<String, String> {
    let plain = plain.trim();
    if plain.is_empty() {
        return Ok(String::new());
    }
    #[cfg(windows)]
    {
        let bytes = dpapi::protect(plain.as_bytes())
            .ok_or_else(|| "Không mã hoá được API key bằng Windows. Thử lại hoặc kiểm tra quyền tài khoản.".to_string())?;
        return Ok(format!("{KEY_PREFIX}{}", hex_enc(&bytes)));
    }
    #[cfg(not(windows))]
    {
        Ok(plain.to_string())
    }
}

pub(crate) fn unprotect_key(stored: &str) -> String {
    let stored = stored.trim();
    if stored.is_empty() {
        return String::new();
    }
    if let Some(hex) = stored.strip_prefix(KEY_PREFIX) {
        #[cfg(windows)]
        {
            if let Some(bytes) = hex_dec(hex).and_then(|d| dpapi::unprotect(&d)) {
                return String::from_utf8_lossy(&bytes).trim().to_string();
            }
        }
        return String::new();
    }
    stored.to_string()
}

pub(crate) fn load_config() -> Config {
    let mut cfg = Config::default();
    let mut needs_encrypt = false;
    if let Ok(raw) = fs::read_to_string(config_path()) {
        if let Ok(data) = serde_json::from_str::<Value>(&raw) {
            if let Some(v) = data.get("base_url").and_then(|v| v.as_str()) {
                if !v.trim().is_empty() {
                    cfg.base_url = v.trim().to_string();
                }
            }
            if let Some(v) = data.get("api_key").and_then(|v| v.as_str()) {
                if !v.trim().is_empty() {
                    needs_encrypt = !v.trim().starts_with(KEY_PREFIX);
                    cfg.api_key = unprotect_key(v);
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
            if let Some(v) = data.get("web_enabled").and_then(|v| v.as_bool()) {
                cfg.web_enabled = v;
            }
            if let Some(v) = data.get("web_port").and_then(|v| v.as_u64()) {
                if v >= 1024 && v <= 65535 {
                    cfg.web_port = v as u16;
                }
            }
            if let Some(v) = data.get("web_token").and_then(|v| v.as_str()) {
                cfg.web_token = v.trim().to_string();
            }
            if let Some(v) = data.get("tunnel_on").and_then(|v| v.as_bool()) {
                cfg.tunnel_on = v;
            }
            if let Some(v) = data.get("autostart").and_then(|v| v.as_bool()) {
                cfg.autostart = v;
            }
            if let Some(v) = data.get("max_chat_tokens").and_then(|v| v.as_u64()) {
                cfg.max_chat_tokens = v;
            }
            if let Some(v) = data.get("max_requests_per_minute").and_then(|v| v.as_u64()) {
                cfg.max_requests_per_minute = (v as u32).clamp(1, 2000);
            }
            if let Some(v) = data.get("max_concurrent_requests").and_then(|v| v.as_u64()) {
                cfg.max_concurrent_requests = (v as u32).clamp(1, 64);
            }
            if let Some(v) = data.get("max_requests_per_retry").and_then(|v| v.as_u64()) {
                cfg.max_requests_per_retry = (v as u32).clamp(1, 8);
            }
            if let Some(v) = data.get("max_request_body_bytes").and_then(|v| v.as_u64()) {
                cfg.max_request_body_bytes = v.clamp(64_000, 50_000_000);
            }
            if let Some(v) = data.get("enable_context_trim").and_then(|v| v.as_bool()) {
                cfg.enable_context_trim = v;
            }
            if let Some(v) = data.get("context_trim_percent").and_then(|v| v.as_u64()) {
                cfg.context_trim_percent = (v as u32).clamp(20, 95);
            }
            if let Some(v) = data.get("approve_file_changes").and_then(|v| v.as_bool()) {
                cfg.approve_file_changes = v;
            }
            if let Some(v) = data.get("auto_self_review").and_then(|v| v.as_bool()) {
                cfg.auto_self_review = v;
            }
            if let Some(v) = data.get("enable_schedules").and_then(|v| v.as_bool()) {
                cfg.enable_schedules = v;
            }
        }
    }
    if needs_encrypt && !cfg.api_key.is_empty() {
        let _ = save_config(&cfg);
    }
    if cfg.web_token.is_empty() {
        cfg.web_token = gen_token();
        let _ = save_config(&cfg);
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
    let stored_key = protect_key(&cfg.api_key)?;
    let data = json!({
        "base_url": if cfg.base_url.trim().is_empty() { DEFAULT_BASE_URL } else { cfg.base_url.trim() },
        "api_key": stored_key,
        "model": cfg.model.trim(),
        "reasoning": cfg.reasoning.trim(),
        "root": cfg.root.trim(),
        "web_enabled": cfg.web_enabled,
        "web_port": cfg.web_port,
        "web_token": cfg.web_token.trim(),
        "tunnel_on": cfg.tunnel_on,
        "autostart": cfg.autostart,
        "max_chat_tokens": cfg.max_chat_tokens,
        "max_requests_per_minute": cfg.max_requests_per_minute,
        "max_concurrent_requests": cfg.max_concurrent_requests,
        "max_requests_per_retry": cfg.max_requests_per_retry,
        "max_request_body_bytes": cfg.max_request_body_bytes,
        "enable_context_trim": cfg.enable_context_trim,
        "context_trim_percent": cfg.context_trim_percent,
        "approve_file_changes": cfg.approve_file_changes,
        "auto_self_review": cfg.auto_self_review,
        "enable_schedules": cfg.enable_schedules,
    });
    let text = serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?;
    fs::write(config_path(), text + "\n").map_err(|e| format!("Không ghi được config.json: {e}"))
}

// ---------------------------------------------------------------------------
// Trang thai chia se
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct FileChange {
    path: String,
    before: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
struct UndoEntry {
    path: String,
    existed: bool,
    backup: Option<String>,
    after_exists: bool,
    after_hash: Option<String>,
}

struct RunUndo {
    id: String,
    root: PathBuf,
    entries: Vec<UndoEntry>,
    seq: u32,
}

struct PendingPrompt<T> {
    id: u64,
    tx: mpsc::Sender<T>,
}

#[derive(Clone)]
struct RunCtx {
    chat_id: String,
    stop: Arc<AtomicBool>,
    child_pid: Arc<Mutex<Option<u32>>>,
    confirm: Arc<Mutex<Option<PendingPrompt<bool>>>>,
    ask: Arc<Mutex<Option<PendingPrompt<String>>>>,
    prompt_lock: Arc<Mutex<()>>,
    changes: Arc<Mutex<Vec<FileChange>>>,
    undo: Arc<Mutex<Option<RunUndo>>>,
    approvals: Arc<Mutex<Vec<String>>>,
    prompt_seq: Arc<AtomicU64>,
    approve_file: Arc<AtomicBool>,
}

impl RunCtx {
    fn new(chat_id: String) -> Self {
        Self {
            chat_id,
            stop: Arc::new(AtomicBool::new(false)),
            child_pid: Arc::new(Mutex::new(None)),
            confirm: Arc::new(Mutex::new(None)),
            ask: Arc::new(Mutex::new(None)),
            prompt_lock: Arc::new(Mutex::new(())),
            changes: Arc::new(Mutex::new(Vec::new())),
            undo: Arc::new(Mutex::new(None)),
            approvals: Arc::new(Mutex::new(Vec::new())),
            prompt_seq: Arc::new(AtomicU64::new(0)),
            approve_file: Arc::new(AtomicBool::new(false)),
        }
    }

    fn next_prompt_id(&self) -> u64 {
        self.prompt_seq.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn approve_command(&self, command: &str) {
        self.approvals.lock().unwrap().push(command.trim().to_string());
    }

    fn take_command_approval(&self, command: &str) -> bool {
        let mut list = self.approvals.lock().unwrap();
        let cmd = command.trim();
        if let Some(pos) = list.iter().position(|x| x == cmd) {
            list.remove(pos);
            true
        } else {
            false
        }
    }
}

struct Inner {
    root: Mutex<PathBuf>,
    chats: Mutex<Vec<Value>>,
    runs: Mutex<HashMap<String, RunCtx>>,
}

#[derive(Clone)]
struct AppState {
    inner: Arc<Inner>,
}

thread_local! {
    static CURRENT_RUN: RefCell<Option<RunCtx>> = RefCell::new(None);
    static CURRENT_SUB: RefCell<Option<SubHandle>> = RefCell::new(None);
}

fn current_run() -> Option<RunCtx> {
    CURRENT_RUN.with(|c| c.borrow().clone())
}

#[derive(Clone)]
struct SubHandle {
    stop: Arc<AtomicBool>,
    pid: Arc<Mutex<Option<u32>>>,
}

fn current_sub() -> Option<SubHandle> {
    CURRENT_SUB.with(|c| c.borrow().clone())
}

fn run_stopped(ctx: &RunCtx) -> bool {
    if ctx.stop.load(Ordering::SeqCst) {
        return true;
    }
    current_sub().map(|s| s.stop.load(Ordering::SeqCst)).unwrap_or(false)
}

struct CtxScope {
    prev: Option<RunCtx>,
    prev_sub: Option<SubHandle>,
}

impl CtxScope {
    fn enter(ctx: RunCtx) -> Self {
        Self::enter_full(ctx, None)
    }

    fn enter_full(ctx: RunCtx, sub: Option<SubHandle>) -> Self {
        let prev = CURRENT_RUN.with(|c| c.replace(Some(ctx)));
        let prev_sub = CURRENT_SUB.with(|c| c.replace(sub));
        Self { prev, prev_sub }
    }
}

impl Drop for CtxScope {
    fn drop(&mut self) {
        let prev = self.prev.take();
        let prev_sub = self.prev_sub.take();
        CURRENT_RUN.with(|c| {
            *c.borrow_mut() = prev;
        });
        CURRENT_SUB.with(|c| {
            *c.borrow_mut() = prev_sub;
        });
    }
}

type BusSink = mpsc::Sender<String>;
static BUS: OnceLock<Mutex<Vec<BusSink>>> = OnceLock::new();

fn bus() -> &'static Mutex<Vec<BusSink>> {
    BUS.get_or_init(|| Mutex::new(Vec::new()))
}

pub(crate) fn bus_subscribe() -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel();
    bus().lock().unwrap().push(tx);
    rx
}

pub(crate) fn bus_broadcast(payload: &Value) {
    let line = payload.to_string();
    let mut list = bus().lock().unwrap();
    list.retain(|tx| tx.send(line.clone()).is_ok());
}

fn emit(app: Option<&AppHandle>, mut payload: Value) {
    let ty = payload.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if payload.get("chat_id").is_none() && !ty.is_empty() && ty != "chats_changed" && ty != "tunnel" {
        if let Some(ctx) = current_run() {
            if !ctx.chat_id.is_empty() {
                payload["chat_id"] = json!(ctx.chat_id);
            }
        }
    }
    if let Some(a) = app {
        let _ = a.emit(EV, payload.clone());
    }
    bus_broadcast(&payload);
}

fn current_root(state: &AppState) -> PathBuf {
    state.inner.root.lock().unwrap().clone()
}

impl AppState {
    fn start_run(&self, chat_id: &str) -> Result<RunCtx, String> {
        let mut runs = self.inner.runs.lock().unwrap();
        if runs.contains_key(chat_id) {
            return Err("Cuộc trò chuyện này đang chạy. Đợi xong hoặc bấm dừng trước khi gửi tiếp.".into());
        }
        let ctx = RunCtx::new(chat_id.to_string());
        runs.insert(chat_id.to_string(), ctx.clone());
        Ok(ctx)
    }

    fn finish_run(&self, chat_id: &str) {
        self.inner.runs.lock().unwrap().remove(chat_id);
        cancel_subagents(chat_id);
    }

    fn get_run(&self, chat_id: &str) -> Option<RunCtx> {
        self.inner.runs.lock().unwrap().get(chat_id).cloned()
    }

    fn running_chat_ids(&self) -> Vec<String> {
        self.inner.runs.lock().unwrap().keys().cloned().collect()
    }

    fn cancel_run(&self, chat_id: &str) {
        if let Some(ctx) = self.get_run(chat_id) {
            ctx.stop.store(true, Ordering::SeqCst);
            if let Some(pid) = *ctx.child_pid.lock().unwrap() {
                kill_tree(pid);
            }
            cancel_subagents(chat_id);
        }
    }
}

struct RunCleanup {
    inner: Arc<Inner>,
    chat_id: String,
}

impl Drop for RunCleanup {
    fn drop(&mut self) {
        self.inner.runs.lock().unwrap().remove(&self.chat_id);
        cancel_subagents(&self.chat_id);
    }
}

// ---------------------------------------------------------------------------
// Agent con: dang ky, gioi han, huy tung agent con
// ---------------------------------------------------------------------------

const MAX_SUBAGENTS_PER_CHAT: usize = 4;

#[derive(Clone)]
struct SubagentEntry {
    id: String,
    chat_id: String,
    task: String,
    stop: Arc<AtomicBool>,
    pid: Arc<Mutex<Option<u32>>>,
}

static SUBAGENTS: OnceLock<Mutex<HashMap<String, SubagentEntry>>> = OnceLock::new();
static SUB_SEQ: AtomicU64 = AtomicU64::new(0);

fn subagents() -> &'static Mutex<HashMap<String, SubagentEntry>> {
    SUBAGENTS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn register_subagent(chat_id: &str, role: &str, task: &str) -> Result<(SubagentEntry, SubHandle), String> {
    let mut map = subagents().lock().unwrap();
    if map.values().filter(|s| s.chat_id == chat_id).count() >= MAX_SUBAGENTS_PER_CHAT {
        return Err(format!(
            "LỖI: đã đủ {MAX_SUBAGENTS_PER_CHAT} agent con chạy song song trong cuộc trò chuyện này. Đợi một agent con xong hoặc dừng bớt trước."
        ));
    }
    let n = SUB_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    let id = format!("sub{n}");
    let stop = Arc::new(AtomicBool::new(false));
    let pid = Arc::new(Mutex::new(None));
    let _ = role;
    let entry = SubagentEntry {
        id: id.clone(),
        chat_id: chat_id.to_string(),
        task: task.chars().take(200).collect(),
        stop: stop.clone(),
        pid: pid.clone(),
    };
    map.insert(id.clone(), entry.clone());
    let handle = SubHandle { stop, pid };
    Ok((entry, handle))
}

fn cancel_subagent(id: &str) -> bool {
    let entry = subagents().lock().unwrap().get(id).cloned();
    if let Some(e) = entry {
        e.stop.store(true, Ordering::SeqCst);
        if let Some(p) = *e.pid.lock().unwrap() {
            kill_tree(p);
        }
        true
    } else {
        false
    }
}

fn cancel_subagents(chat_id: &str) {
    let list: Vec<SubagentEntry> = subagents()
        .lock()
        .unwrap()
        .values()
        .filter(|s| s.chat_id == chat_id)
        .cloned()
        .collect();
    for e in list {
        e.stop.store(true, Ordering::SeqCst);
        if let Some(p) = *e.pid.lock().unwrap() {
            kill_tree(p);
        }
    }
}

// ---------------------------------------------------------------------------
// An toan lenh shell: chan lenh nguy hiem, hoi lai voi lenh rui ro / ra ngoai du an
// ---------------------------------------------------------------------------

enum CommandGuard {
    Safe,
    Confirm(String),
    Block(String),
}

fn root_key(root: &Path) -> String {
    let s = root.to_string_lossy().replace('/', "\\").to_lowercase();
    s.trim_start_matches("\\\\?\\").trim_end_matches('\\').to_string()
}

fn find_outside_path(command: &str, root: &str) -> Option<String> {
    let chars: Vec<char> = command.chars().collect();
    let n = chars.len();
    let stop_ch = |c: char| c.is_whitespace() || "\"';|&><".contains(c);
    let mut i = 0usize;
    while i < n {
        // Duong dan Windows co o dia: C:\... hoac C:/...
        if chars[i].is_ascii_alphabetic()
            && i + 2 < n
            && chars[i + 1] == ':'
            && (chars[i + 2] == '\\' || chars[i + 2] == '/')
            && (i == 0 || !chars[i - 1].is_ascii_alphanumeric())
        {
            let mut j = i;
            while j < n && !stop_ch(chars[j]) {
                j += 1;
            }
            let raw: String = chars[i..j].iter().collect();
            let norm = raw.replace('/', "\\").to_lowercase();
            let norm_trim = norm.trim_end_matches('\\');
            let inside = norm_trim == root || norm.starts_with(&format!("{root}\\"));
            if !inside {
                return Some(raw);
            }
            i = j;
            continue;
        }
        // Duong dan UNC: \\may\chia se
        if chars[i] == '\\' && i + 1 < n && chars[i + 1] == '\\' && (i == 0 || stop_ch(chars[i - 1])) {
            let mut j = i;
            while j < n && !stop_ch(chars[j]) {
                j += 1;
            }
            return Some(chars[i..j].iter().collect());
        }
        // Bien moi truong %...% (tru %cd%) hoac $HOME / $env:...
        if chars[i] == '%' {
            if let Some(end_rel) = chars[i + 1..].iter().position(|c| *c == '%') {
                let var: String = chars[i..i + end_rel + 2].iter().collect();
                if !var.eq_ignore_ascii_case("%cd%") && end_rel > 0 {
                    return Some(var);
                }
                i = i + end_rel + 2;
                continue;
            }
        }
        if chars[i] == '$' {
            let rest: String = chars[i..].iter().collect();
            let low = rest.to_lowercase();
            for pat in ["$home", "${home}", "$env:", "$userprofile", "$appdata", "$temp"] {
                if low.starts_with(pat) {
                    let mut j = i;
                    while j < n && !stop_ch(chars[j]) {
                        j += 1;
                    }
                    return Some(chars[i..j].iter().collect());
                }
            }
        }
        // ~ hoac ~/... hoac ~\...
        if chars[i] == '~' && (i == 0 || stop_ch(chars[i - 1])) {
            let mut j = i;
            while j < n && !stop_ch(chars[j]) {
                j += 1;
            }
            return Some(chars[i..j].iter().collect());
        }
        // Duong dan tuong doi di ra ngoai: .. / ..\ hoac token ".."
        if chars[i] == '.' && i + 1 < n && chars[i + 1] == '.' && (i == 0 || stop_ch(chars[i - 1]) || chars[i - 1] == '/' || chars[i - 1] == '\\') {
            let before_ok = i == 0 || stop_ch(chars[i - 1]);
            let after = chars.get(i + 2).copied();
            if before_ok && (after.is_none() || after.map(|c| c.is_whitespace() || c == '/' || c == '\\' || "\"';|&><".contains(c)).unwrap_or(true)) {
                let mut j = i;
                while j < n && !stop_ch(chars[j]) {
                    j += 1;
                }
                return Some(chars[i..j].iter().collect());
            }
        }
        // Duong dan kieu Git Bash /c/..., /mnt/..., /etc/...
        for pat in ["/c/", "/mnt/", "/etc/", "/home/", "/users/", "/windows/", "/program files"] {
            let rest: String = chars[i..].iter().collect();
            if rest.to_lowercase().starts_with(pat) && (i == 0 || stop_ch(chars[i - 1]) || chars[i - 1] == '=') {
                let mut j = i;
                while j < n && !stop_ch(chars[j]) {
                    j += 1;
                }
                let raw: String = chars[i..j].iter().collect();
                return Some(raw);
            }
        }
        i += 1;
    }
    None
}

fn command_guard(root: &Path, command: &str) -> CommandGuard {
    let raw = command.trim();
    if raw.is_empty() {
        return CommandGuard::Safe;
    }
    let low = raw.to_lowercase();
    let l = low.split_whitespace().collect::<Vec<_>>().join(" ");
    let has = |needle: &str| l.contains(needle);
    let block_list: &[(&str, &str)] = &[
        ("format c:", "định dạng ổ đĩa C"),
        ("format d:", "định dạng ổ đĩa D"),
        ("format e:", "định dạng ổ đĩa E"),
        ("diskpart", "quản lý và xoá phân vùng ổ đĩa"),
        ("bcdedit", "sửa cấu hình khởi động Windows"),
        ("vssadmin delete", "xoá bản sao lưu hệ thống"),
        ("wbadmin delete", "xoá bản sao lưu hệ thống"),
        ("cipher /w", "xoá an toàn dữ liệu ổ đĩa"),
        ("wevtutil cl", "xoá nhật ký hệ thống"),
        ("shutdown /s", "tắt máy"),
        ("shutdown /r", "khởi động lại máy"),
        ("shutdown -s", "tắt máy"),
        ("shutdown -r", "khởi động lại máy"),
        ("restart-computer", "khởi động lại máy"),
        ("stop-computer", "tắt máy"),
        ("del /f /s /q c:\\", "xoá toàn bộ ổ C"),
        ("del /s /q c:\\", "xoá toàn bộ ổ C"),
        ("rd /s /q c:\\", "xoá toàn bộ ổ C"),
        ("rmdir /s /q c:\\", "xoá toàn bộ ổ C"),
        ("takeown /f c:\\windows", "chiếm quyền tệp hệ thống Windows"),
        ("icacls c:\\windows", "sửa quyền tệp hệ thống Windows"),
        ("reg delete hklm", "xoá khoá registry hệ thống"),
        ("reg delete hkcr", "xoá khoá registry hệ thống"),
        ("reg delete hku", "xoá khoá registry người dùng"),
        ("reg delete hkey_local_machine", "xoá khoá registry hệ thống"),
        ("reg delete hkey_classes_root", "xoá khoá registry hệ thống"),
        ("reg add hklm\\software\\microsoft\\windows\\currentversion\\run", "thêm chương trình tự khởi động cùng Windows"),
        ("reg add hkcu\\software\\microsoft\\windows\\currentversion\\run", "thêm chương trình tự khởi động cùng Windows"),
        ("\\\\.\\physicaldrive", "ghi trực tiếp vào ổ đĩa vật lý"),
        ("mkfs", "định dạng phân vùng"),
        ("dd if=", "ghi đè dữ liệu ở mức ổ đĩa"),
        ("of=/dev/", "ghi trực tiếp vào thiết bị"),
        (":(){ :|:& };:", "fork bomb làm treo máy"),
        (":(){:|:&};:", "fork bomb làm treo máy"),
    ];
    for (needle, reason) in block_list {
        if has(needle) {
            return CommandGuard::Block((*reason).to_string());
        }
    }
    // Xoá toàn bộ gốc: rm -rf /, rm -rf ~, rm -rf * ...
    let recursive_rm = has("rm -rf") || has("rm -fr") || has("rm -r -") || (has("rm ") && (has(" -r ") || has(" -rf ") || l.ends_with(" -r")) && (has(" -f ") || has(" -rf ") || l.ends_with(" -f")));
    if recursive_rm {
        let tokens: Vec<&str> = l.split_whitespace().collect();
        let dangerous_targets = ["/", "/*", "~", "~/", "$home", "${home}", "%userprofile%", "c:\\", "c:/", "*", ".", "./", ".\\"];
        for t in tokens.iter().skip(1) {
            let t = t.trim_matches(|c| c == '\"' || c == '\'');
            if dangerous_targets.contains(&t) && l.starts_with("rm ") {
                return CommandGuard::Block(format!("lệnh xoá toàn bộ thư mục hoặc ổ đĩa ({t})"));
            }
        }
    }
    if has("remove-item") && (has("-recurse") || has("-force")) {
        let dangerous_targets = ["c:\\", "c:\\*", "/", "~", "*", "."];
        if dangerous_targets.iter().any(|t| l.contains(&format!(" {t}")) || l.ends_with(t)) {
            return CommandGuard::Block("xoá toàn bộ thư mục hoặc ổ đĩa".to_string());
        }
    }

    let risky: &[(&str, &str)] = &[
        ("rm -rf", "xoá thư mục vĩnh viễn, không hoàn tác được"),
        ("rm -fr", "xoá thư mục vĩnh viễn, không hoàn tác được"),
        ("rm -r", "xoá thư mục vĩnh viễn, không hoàn tác được"),
        ("rm -f", "xoá tệp vĩnh viễn, không hoàn tác được"),
        ("rmdir /s", "xoá thư mục và toàn bộ nội dung bên trong"),
        ("rd /s", "xoá thư mục và toàn bộ nội dung bên trong"),
        ("del /s", "xoá tệp trong thư mục và thư mục con"),
        ("del /q", "xoá tệp không hỏi lại"),
        ("del /f", "xoá tệp đang bị khoá hoặc chỉ đọc"),
        ("erase /s", "xoá tệp trong thư mục và thư mục con"),
        ("erase /q", "xoá tệp không hỏi lại"),
        ("remove-item", "xoá tệp hoặc thư mục bằng PowerShell"),
        ("runas", "chạy chương trình với quyền quản trị"),
        ("-verb runas", "chạy chương trình với quyền quản trị"),
        ("reg add", "sửa registry Windows"),
        ("reg delete", "xoá khoá registry Windows"),
        ("reg import", "nhập khoá registry Windows"),
        ("net user", "thay đổi tài khoản người dùng Windows"),
        ("net localgroup", "thay đổi nhóm người dùng Windows"),
        ("sc config", "sửa dịch vụ hệ thống"),
        ("sc delete", "xoá dịch vụ hệ thống"),
        ("sc stop", "dừng dịch vụ hệ thống"),
        ("sc create", "tạo dịch vụ hệ thống"),
        ("netsh ", "sửa cấu hình mạng"),
        ("wmic ", "sửa hoặc xem thông tin hệ thống qua WMI"),
        ("schtasks", "tạo hoặc sửa tác vụ hẹn giờ"),
        ("taskkill", "dừng chương trình đang chạy"),
        ("takeown", "thay đổi chủ sở hữu tệp"),
        ("icacls", "thay đổi quyền tệp"),
        ("set-executionpolicy", "đổi chính sách chạy script PowerShell"),
        ("setx ", "đổi biến môi trường người dùng"),
        ("| sh", "tải và chạy script từ mạng"),
        ("|sh", "tải và chạy script từ mạng"),
        ("| bash", "tải và chạy script từ mạng"),
        ("|bash", "tải và chạy script từ mạng"),
        ("| iex", "tải và chạy script từ mạng"),
        ("|iex", "tải và chạy script từ mạng"),
        ("| powershell", "tải và chạy script từ mạng"),
        ("|powershell", "tải và chạy script từ mạng"),
        ("| cmd", "tải và chạy script từ mạng"),
        ("invoke-expression", "chạy đoạn mã tải từ mạng"),
        ("certutil -urlcache", "tải tệp từ mạng bằng công cụ hệ thống"),
        ("git push --force", "ghi đè lịch sử trên kho từ xa"),
        ("git push -f", "ghi đè lịch sử trên kho từ xa"),
        ("git reset --hard", "xoá thay đổi chưa lưu trong dự án"),
        ("git clean -f", "xoá tệp chưa được theo dõi trong dự án"),
        ("git checkout -- ", "xoá thay đổi chưa lưu của tệp"),
        ("git restore .", "xoá thay đổi chưa lưu trong dự án"),
        ("git stash drop", "xoá bản lưu tạm thay đổi"),
        ("git filter-branch", "viết lại toàn bộ lịch sử git"),
        ("git branch -d", "xoá nhánh git"),
        ("npm publish", "đăng gói lên npm"),
        ("pnpm publish", "đăng gói lên npm"),
        ("yarn publish", "đăng gói lên npm"),
        ("cargo publish", "đăng gói lên crates.io"),
        ("twine upload", "đăng gói lên PyPI"),
        ("docker system prune", "xoá dữ liệu Docker"),
        ("docker volume rm", "xoá dữ liệu Docker"),
    ];
    for (needle, reason) in risky {
        if has(needle) {
            return CommandGuard::Confirm((*reason).to_string());
        }
    }
    let root = root_key(root);
    if let Some(p) = find_outside_path(raw, &root) {
        return CommandGuard::Confirm(format!("lệnh chạm tới đường dẫn ngoài thư mục dự án: {p}"));
    }
    CommandGuard::Safe
}

fn chats_file() -> PathBuf {
    config_dir().join("chats.json")
}

fn load_chats_disk() -> Vec<Value> {
    match fs::read_to_string(chats_file()) {
        Ok(raw) => match serde_json::from_str::<Value>(&raw) {
            Ok(Value::Array(v)) => v,
            Ok(v) => v.get("chats").and_then(|c| c.as_array()).cloned().unwrap_or_default(),
            Err(_) => Vec::new(),
        },
        Err(_) => Vec::new(),
    }
}

pub(crate) fn persist_chats(state: &AppState) {
    let list = state.inner.chats.lock().unwrap().clone();
    let _ = fs::create_dir_all(config_dir());
    if let Ok(text) = serde_json::to_string(&Value::Array(list)) {
        let _ = fs::write(chats_file(), text);
    }
}

// ---------------------------------------------------------------------------
// Goi API (tuong thich OpenAI)
// ---------------------------------------------------------------------------

static REQUEST_TIMES: OnceLock<Mutex<std::collections::VecDeque<Instant>>> = OnceLock::new();
static CONCURRENT_NOW: OnceLock<Mutex<u32>> = OnceLock::new();
static LAST_BLOCK_AT: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();

fn request_times() -> &'static Mutex<std::collections::VecDeque<Instant>> {
    REQUEST_TIMES.get_or_init(|| Mutex::new(std::collections::VecDeque::new()))
}
fn concurrent_now() -> &'static Mutex<u32> {
    CONCURRENT_NOW.get_or_init(|| Mutex::new(0))
}
fn last_block_at() -> &'static Mutex<Option<Instant>> {
    LAST_BLOCK_AT.get_or_init(|| Mutex::new(None))
}

fn note_rate_wait(reason: &str, wait_s: u64) {
    if wait_s > 0 {
        emit(None, json!({"type": "api_notice", "message": format!("{reason} — chờ {wait_s} giây rồi tự thử lại.")}));
    }
}

fn wait_for_slot(cfg: &Config) -> bool {
    let limit = cfg.max_requests_per_minute.max(1) as usize;
    let conc_limit = cfg.max_concurrent_requests.max(1);
    for _ in 0..240 {
        let now = Instant::now();
        let mut wait_s = 0u64;
        {
            let mut q = request_times().lock().unwrap();
            while let Some(&t) = q.front() {
                if now.duration_since(t) > Duration::from_secs(60) {
                    q.pop_front();
                } else {
                    break;
                }
            }
            if q.len() >= limit {
                let oldest = q.front().copied().unwrap_or(now);
                let wait = Duration::from_secs(60).saturating_sub(now.duration_since(oldest));
                wait_s = wait.as_secs().max(1).min(10);
            }
        }
        if wait_s > 0 {
            note_rate_wait("Đã chạm giới hạn tốc độ phía client", wait_s);
            thread::sleep(Duration::from_secs(wait_s));
            continue;
        }
        let mut entered = false;
        {
            let mut c = concurrent_now().lock().unwrap();
            if *c < conc_limit {
                *c += 1;
                entered = true;
            }
        }
        if !entered {
            thread::sleep(Duration::from_millis(250));
            continue;
        }
        {
            let mut q = request_times().lock().unwrap();
            q.push_back(Instant::now());
        }
        return true;
    }
    false
}

struct SlotGuard;
impl Drop for SlotGuard {
    fn drop(&mut self) {
        let mut c = concurrent_now().lock().unwrap();
        *c = c.saturating_sub(1);
    }
}

fn parse_retry_after(resp: &ureq::Response) -> Option<u64> {
    resp.header("retry-after")
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(|v| v.clamp(1, 120))
}

fn api_request(cfg: &Config, method: &str, path: &str, body: Option<Value>, timeout: u64) -> Result<Value, String> {
    let url = format!("{}{}", cfg.base_url.trim_end_matches('/'), path);
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(30))
        .timeout(Duration::from_secs(timeout))
        .build();
    let retries = (cfg.max_requests_per_retry.max(1) as usize).min(8);
    let mut last = String::new();
    if let Some(t) = *last_block_at().lock().unwrap() {
        let since = t.elapsed().as_secs();
        if since < 20 {
            let wait = 2u64.min(20 - since);
            thread::sleep(Duration::from_secs(wait));
        }
    }
    for attempt in 0..retries {
        if !wait_for_slot(cfg) {
            return Err("Đã chờ quá lâu do giới hạn tốc độ phía client (quá nhiều request cùng lúc). Thử lại sau.".into());
        }
        let _guard = SlotGuard;
        let mut req = agent
            .request(method, &url)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json")
            .set("User-Agent", &format!("Dyllo-Agent/{VERSION}"));
        if !cfg.api_key.trim().is_empty() {
            req = req.set("Authorization", &format!("Bearer {}", cfg.api_key.trim()));
        }
        let body_bytes = body.as_ref().map(|b| b.to_string().len()).unwrap_or(0);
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
                let retry_after = parse_retry_after(&resp);
                let detail = resp.into_string().unwrap_or_default();
                let low = detail.to_lowercase();
                let overload = low.contains("high load") || low.contains("temporarily unavailable");
                let blocked = code == 403 && (low.contains("block") || low.contains("banned") || low.contains("forbidden") || low.contains("rate"));
                let too_large = code == 413 || low.contains("length limit exceeded") || low.contains("payload too large") || low.contains("request body");
                if code == 429 || too_large || blocked {
                    *last_block_at().lock().unwrap() = Some(Instant::now());
                }
                last = if too_large {
                    format!("Dữ liệu gửi lên quá lớn (HTTP 413, {:.0} KB). Dyllo sẽ tự cắt bớt lịch sử/ảnh rồi thử lại.", body_bytes as f64 / 1024.0)
                } else if code == 429 || blocked {
                    format!("Bị giới hạn tần suất hoặc chặn tạm thời (HTTP {code}). Dyllo sẽ chờ rồi tự thử lại.")
                } else if overload {
                    format!("Model đang quá tải phía máy chủ (HTTP {code}). Thử lại sau ít phút.")
                } else {
                    format!("HTTP {code}: {}", detail.chars().take(600).collect::<String>())
                };
                let retryable = code == 429 || code >= 500 || overload || blocked;
                if retryable && attempt + 1 < retries {
                    let base = retry_after.unwrap_or_else(|| {
                        let exp = 2u64.saturating_mul(1u64 << attempt.min(5));
                        let jitter = (now_millis() % 1000) as u64 / 1000;
                        (exp + jitter).min(60)
                    });
                    let wait = base.min(60);
                    note_rate_wait(&last, wait);
                    thread::sleep(Duration::from_secs(wait));
                    continue;
                }
                return Err(last);
            }
            Err(ureq::Error::Transport(t)) => {
                last = format!("Không kết nối được tới {url}: {t}");
                if attempt + 1 < retries {
                    let wait = (2u64 * (attempt as u64 + 1)).min(20);
                    thread::sleep(Duration::from_secs(wait));
                    continue;
                }
                return Err(last);
            }
        }
    }
    Err(last)
}

fn call_model(cfg: &Config, model: &str, messages: &[Value], tools: Option<Value>, reasoning: &str) -> Result<Value, String> {
    let mut body = json!({
        "model": model,
        "messages": messages,
        "stream": false,
    });
    if !reasoning.is_empty() {
        body["reasoning_effort"] = json!(reasoning);
    }
    if let Some(t) = tools {
        body["tools"] = t;
    }
    api_request(cfg, "POST", "/chat/completions", Some(body), 180)
}

// Thong tin tin nhan nguoi dung cuoi: chu va co anh hay khong.
fn last_user_profile(messages: &[Value]) -> (String, bool) {
    for m in messages.iter().rev() {
        if m.get("role").and_then(|v| v.as_str()) != Some("user") {
            continue;
        }
        let mut text = String::new();
        let mut has_image = false;
        match m.get("content") {
            Some(Value::String(s)) => text = s.clone(),
            Some(Value::Array(parts)) => {
                for p in parts {
                    if p.get("type").and_then(|v| v.as_str()) == Some("image_url") {
                        has_image = true;
                    }
                    if let Some(t) = p.get("text").and_then(|v| v.as_str()) {
                        text.push_str(t);
                    }
                }
            }
            _ => {}
        }
        return (text, has_image);
    }
    (String::new(), false)
}

// Bo dinh tuyen model: chon model theo do kho cua viec va kha nang nhin anh.
fn route_models(cfg: &Config, messages: &[Value]) -> Vec<String> {
    let (text, has_image) = last_user_profile(messages);
    let low = text.to_lowercase();
    let complex = text.chars().count() > 600
        || [
            "refactor", "kiến trúc", "thiết kế", "sửa lỗi", "debug", "tối ưu", "phân tích", "review",
            "kế hoạch", "plan", "bảo mật", "thuật toán", "tạo dự án", "xây dựng ứng dụng", "viết ứng dụng",
            "từ đầu", "hoàn chỉnh", "nhiều tệp", "toàn bộ dự án", "kiểm thử", "test",
        ]
        .iter()
        .any(|k| low.contains(k));
    let mut models = fetch_models_impl(cfg).unwrap_or_default();
    let skip = ["embed", "whisper", "tts", "dall-e", "moderation", "rerank", "transcribe", "speech", "audio", "flux", "stable-diffusion", "sora", "veo"];
    models.retain(|m| {
        let l = m.to_lowercase();
        !skip.iter().any(|k| l.contains(k))
    });
    if models.is_empty() {
        return vec![cfg.model.clone()];
    }
    let cheap = ["flash", "mini", "lite", "haiku", "nano", "small", "instant", "turbo", "free", "air", "8b", "7b", "4b", "3b", "2b", "1b", "scout"];
    let strong = ["-pro", "pro-", "pro/", "max", "reason", "thinking", "opus", "sonnet", "r1", "qwq", "gpt-5", "o3", "o4", "deepseek-v4", "-v4", "claude", "coder", "-large", "72b", "70b", "32b", "235b"];
    let vision = ["vision", "-vl", "vl-", "vl/", "omni", "gpt-4o", "gpt-4.1", "gpt-5", "gemini", "claude", "grok-4", "qwen2.5-vl", "qwen3-vl", "glm-4v", "glm-4.5v", "llava", "pixtral"];
    let mut scored: Vec<(i32, String)> = models
        .iter()
        .map(|m| {
            let l = m.to_lowercase();
            let mut s = 0i32;
            if cheap.iter().any(|k| l.contains(k)) {
                s += if complex { -2 } else { 4 };
            }
            if strong.iter().any(|k| l.contains(k)) {
                s += if complex { 4 } else { 1 };
            }
            if has_image {
                if vision.iter().any(|k| l.contains(k)) {
                    s += 6;
                } else {
                    s -= 5;
                }
            }
            if cfg.model != "auto" && l == cfg.model.to_lowercase() {
                s += 2;
            }
            (s, m.clone())
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut out: Vec<String> = Vec::new();
    for (_, m) in scored {
        if !out.contains(&m) {
            out.push(m);
        }
        if out.len() >= 3 {
            break;
        }
    }
    if cfg.model != "auto" && !cfg.model.is_empty() && !out.contains(&cfg.model) {
        out.push(cfg.model.clone());
    }
    out
}

fn model_takes_reasoning(model: &str) -> bool {
    let l = model.to_lowercase();
    ["reason", "thinking", "deepseek", "claude", "gpt-5", "o3", "o4", "gemini", "qwen", "glm", "kimi", "r1", "-pro", "max"]
        .iter()
        .any(|k| l.contains(k))
}

pub(crate) fn chat_completion(app: Option<&AppHandle>, cfg: &Config, messages: &[Value], tools: Option<Value>) -> Result<(Value, String), String> {
    if cfg.model != "auto" {
        let r = call_model(cfg, &cfg.model, messages, tools, &cfg.reasoning)?;
        return Ok((r, cfg.model.clone()));
    }
    let candidates = route_models(cfg, messages);
    let mut last = String::new();
    for (i, m) in candidates.iter().enumerate() {
        let reasoning = if cfg.reasoning.is_empty() {
            String::new()
        } else if model_takes_reasoning(m) {
            cfg.reasoning.clone()
        } else {
            String::new()
        };
        match call_model(cfg, m, messages, tools.clone(), &reasoning) {
            Ok(r) => {
                return Ok((r, m.clone()));
            }
            Err(e) => {
                last = format!("{m}: {e}");
                emit(app, json!({"type": "route", "model": m, "failed": true}));
            }
        }
    }
    Err(format!("Bộ định tuyến không gọi được model nào. Lỗi cuối: {last}"))
}

fn cut_chars(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n).collect::<String>() + "…"
    }
}

fn parse_suggestions(raw: &str) -> Vec<String> {
    let t = raw.trim();
    let t = t.strip_prefix("```json").or_else(|| t.strip_prefix("```")).unwrap_or(t);
    let t = t.trim_end_matches("```").trim();
    let mut items: Vec<String> = Vec::new();
    if let (Some(a), Some(b)) = (t.find('['), t.rfind(']')) {
        if b > a {
            if let Ok(v) = serde_json::from_str::<Value>(&t[a..=b]) {
                if let Some(arr) = v.as_array() {
                    for x in arr {
                        if let Some(s) = x.as_str() {
                            items.push(s.to_string());
                        }
                    }
                }
            }
        }
    }
    if items.is_empty() {
        for line in t.lines() {
            let mut s = line.trim().trim_start_matches(['-', '*', '•']).trim();
            if s.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                if let Some(pos) = s.find(|c: char| c == '.' || c == ')') {
                    s = s[pos + 1..].trim();
                }
            }
            let s = s.trim_matches('"').trim();
            if !s.is_empty() {
                items.push(s.to_string());
            }
        }
    }
    let mut out: Vec<String> = Vec::new();
    for it in items {
        let s = it.trim().trim_matches('"').trim().to_string();
        let n = s.chars().count();
        if n < 2 || n > 64 {
            continue;
        }
        if out.iter().any(|x| x.to_lowercase() == s.to_lowercase()) {
            continue;
        }
        out.push(s);
        if out.len() >= 4 {
            break;
        }
    }
    out
}

// Goi y ngan cho luot tiep theo, sinh bang mot lan goi API nho sau cau tra loi.
fn generate_suggestions(cfg: &Config, user_text: &str, final_text: &str) -> Vec<String> {
    if final_text.trim().is_empty() {
        return Vec::new();
    }
    let msgs = vec![
        json!({"role": "system", "content": "You suggest short follow-up requests for a chat with an AI coding agent. Read the user's request and the assistant's reply. Write 4 suggestions for what the user may want to ask next. Use the same language as the user's request. Each suggestion has 2 to 6 words, starts with a verb, and is clearly different from the others. Do not repeat work that is already done. Reply with only a JSON array of strings."}),
        json!({"role": "user", "content": format!("User request:\n{}\n\nAssistant reply:\n{}", cut_chars(user_text, 1200), cut_chars(final_text, 4000))}),
    ];
    let models: Vec<String> = if cfg.model != "auto" && !cfg.model.is_empty() {
        vec![cfg.model.clone()]
    } else {
        route_models(cfg, &msgs).into_iter().take(2).collect()
    };
    for m in models {
        let body = json!({"model": m, "messages": msgs, "stream": false, "temperature": 0.6, "max_tokens": 400});
        if let Ok(resp) = api_request(cfg, "POST", "/chat/completions", Some(body), 25) {
            let content = match resp.pointer("/choices/0/message/content") {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Array(parts)) => parts
                    .iter()
                    .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                    .collect::<Vec<_>>()
                    .join(""),
                _ => String::new(),
            };
            let items = parse_suggestions(&content);
            if !items.is_empty() {
                return items;
            }
        }
    }
    Vec::new()
}

const HISTORY_CHARS_TRIGGER: usize = 60_000;
const HISTORY_KEEP_CHARS: usize = 24_000;

fn message_plain_text(m: &Value) -> String {
    match m.get("content") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn strip_images_one(m: &mut Value) -> bool {
    let replaced = match m.get("content") {
        Some(Value::Array(parts)) => {
            if !parts.iter().any(|p| p.get("type").and_then(|v| v.as_str()) == Some("image_url")) {
                None
            } else {
                Some(json!(parts
                    .iter()
                    .map(|p| match p.get("type").and_then(|t| t.as_str()) {
                        Some("text") => p.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string(),
                        Some("image_url") => "[Ảnh đã lược khỏi ngữ cảnh để giảm kích thước gửi meoai; xem lại đường dẫn ảnh ở tin nhắn trước.]".to_string(),
                        _ => String::new(),
                    })
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n")))
            }
        }
        _ => None,
    };
    if let Some(s) = replaced {
        m["content"] = s;
        true
    } else {
        false
    }
}

fn truncate_tool_content(m: &mut Value, cap: usize) -> bool {
    if m.get("role").and_then(|v| v.as_str()) != Some("tool") {
        return false;
    }
    match m.get("content") {
        Some(Value::Array(parts)) => {
            let joined: String = parts
                .iter()
                .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                .collect::<Vec<_>>()
                .join("\n");
            let cut = cut_chars(&joined, cap);
            if cut == joined {
                return false;
            }
            m["content"] = json!(cut);
            true
        }
        Some(Value::String(s)) => {
            if s.chars().count() <= cap {
                return false;
            }
            m["content"] = json!(cut_chars(s, cap));
            true
        }
        _ => false,
    }
}

fn compact_messages_to_budget(messages: &mut Vec<Value>, budget: usize) -> bool {
    if messages.is_empty() || budget == 0 {
        return false;
    }
    let mut changed = false;
    let current_total = |msgs: &Vec<Value>| -> usize {
        msgs.iter().map(|m| serde_json::to_string(m).map(|s| s.len()).unwrap_or(0)).sum()
    };
    if current_total(messages) <= budget {
        return false;
    }
    // 1. Bo anh base64.
    for m in messages.iter_mut().skip(1) {
        if strip_images_one(m) {
            changed = true;
        }
    }
    if current_total(messages) <= budget {
        return changed;
    }
    // 2. Giam output tool cu.
    for cap in [8000usize, 4000, 2000, 1000, 500] {
        for m in messages.iter_mut().skip(1) {
            if truncate_tool_content(m, cap) {
                changed = true;
            }
        }
        if current_total(messages) <= budget {
            return changed;
        }
    }
    // 3. Luoc lich su cu: giu system + tom tat + phan duoi vua budget.
    if messages.len() > 2 {
        let tail_budget = (budget / 2).max(1000);
        let mut tail_start = messages.len();
        let mut tail_size = 0usize;
        for i in (1..messages.len()).rev() {
            let sz = serde_json::to_string(&messages[i]).map(|s| s.len()).unwrap_or(0);
            if tail_size + sz > tail_budget && tail_start < messages.len() {
                break;
            }
            tail_size += sz;
            tail_start = i;
        }
        // Giu lien mach assistant->tool: neu bat dau tai 'tool', lui lai tim assistant truoc.
        while tail_start > 1 && messages[tail_start].get("role").and_then(|v| v.as_str()) == Some("tool") {
            tail_start -= 1;
        }
        if tail_start > 2 {
            let summary = format!(
                "[Hệ thống đã rút gọn {} tin nhắn cũ vì request vượt giới hạn kích thước của meoai. Nội dung cũ được lược bớt; hãy tiếp tục dựa trên các tin nhắn gần đây.]",
                tail_start - 1
            );
            let mut kept: Vec<Value> = Vec::new();
            kept.push(messages[0].clone());
            kept.push(json!({"role": "user", "content": summary}));
            for m in messages.iter().skip(tail_start) {
                kept.push(m.clone());
            }
            *messages = kept;
            changed = true;
        }
        if current_total(messages) <= budget {
            return changed;
        }
    }
    // 4. Cat phiếu cuoi cho tung message van.
    for m in messages.iter_mut().skip(1) {
        if m.get("role").and_then(|v| v.as_str()) == Some("tool") {
            if truncate_tool_content(m, 200) {
                changed = true;
            }
        }
    }
    changed
}

fn message_body_bytes(messages: &[Value], tools: Option<&Value>, model: &str) -> usize {
    let mut probe = json!({
        "model": model,
        "messages": messages,
        "stream": false,
    });
    if let Some(t) = tools {
        probe["tools"] = t.clone();
    }
    serde_json::to_string(&probe).map(|s| s.len()).unwrap_or(0)
}

fn message_weight(m: &Value) -> usize {
    let mut n = message_plain_text(m).chars().count();
    if let Some(tc) = m.get("tool_calls") {
        n += tc.to_string().chars().count();
    }
    n + 40
}

fn summarize_history(cfg: &Config, digest: &str) -> String {
    let msgs = vec![
        json!({"role": "system", "content": "You compress an old chat history between a user and an AI coding agent. Write a concise summary in the same language as the chat. Keep: the user's goals, decisions, files or paths touched, commands and results, errors, and open tasks. Use short bullet points. Do not invent facts. Reply with plain text only."}),
        json!({"role": "user", "content": cut_chars(digest, 16_000)}),
    ];
    let models: Vec<String> = if cfg.model != "auto" && !cfg.model.is_empty() {
        vec![cfg.model.clone()]
    } else {
        route_models(cfg, &msgs).into_iter().take(2).collect()
    };
    for m in models {
        let body = json!({"model": m, "messages": msgs, "stream": false, "temperature": 0.3, "max_tokens": 700});
        if let Ok(resp) = api_request(cfg, "POST", "/chat/completions", Some(body), 40) {
            let content = match resp.pointer("/choices/0/message/content") {
                Some(Value::String(s)) => s.trim().to_string(),
                Some(Value::Array(parts)) => parts
                    .iter()
                    .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                    .collect::<Vec<_>>()
                    .join("")
                    .trim()
                    .to_string(),
                _ => String::new(),
            };
            if !content.is_empty() {
                return content;
            }
        }
    }
    String::new()
}

// Khi lich su qua dai: giu lai cac luot gan day, tom tat phan cu thanh mot ghi chu ngan.
fn compact_history(cfg: &Config, history: Vec<Value>, _current_text: &str) -> (Vec<Value>, bool) {
    let trim_enabled = cfg.enable_context_trim;
    let pct = if trim_enabled { cfg.context_trim_percent.clamp(20, 95) as usize } else { 100 };
    let trigger = (HISTORY_CHARS_TRIGGER * pct / 100).max(12_000);
    let keep_cap = (HISTORY_KEEP_CHARS * pct / 100).max(6_000);
    let total: usize = history.iter().map(message_weight).sum();
    if !trim_enabled || total < trigger {
        return (history, false);
    }
    let mut suffix = 0usize;
    let mut split: Option<usize> = None;
    for i in (0..history.len()).rev() {
        suffix += message_weight(&history[i]);
        let is_user = history[i].get("role").and_then(|v| v.as_str()) == Some("user");
        if is_user && i > 0 && suffix <= keep_cap {
            split = Some(i);
        }
        if suffix > keep_cap {
            break;
        }
    }
    let Some(split) = split else {
        return (history, false);
    };
    let mut digest = String::new();
    for m in &history[..split] {
        let role = m.get("role").and_then(|v| v.as_str()).unwrap_or("");
        let t = message_plain_text(m);
        if t.trim().is_empty() {
            continue;
        }
        let label = if role == "user" {
            "Người dùng"
        } else if role == "assistant" {
            "Trợ lý"
        } else {
            continue;
        };
        digest.push_str(&format!("\n{label}: {}\n", cut_chars(t.trim(), 900)));
        if digest.chars().count() > 14_000 {
            break;
        }
    }
    let summary = if digest.trim().is_empty() {
        String::new()
    } else {
        summarize_history(cfg, &digest)
    };
    let note = if summary.trim().is_empty() {
        format!(
            "[Hệ thống đã lược bỏ {} tin nhắn cũ để tiết kiệm token, không có bản tóm tắt.]",
            split
        )
    } else {
        format!(
            "[Tóm tắt các lượt trò chuyện trước do hệ thống tạo để tiết kiệm token]\n{}",
            summary.trim()
        )
    };
    let mut kept: Vec<Value> = history[split..].to_vec();
    if let Some(first) = kept.first_mut() {
        if first.get("role").and_then(|v| v.as_str()) == Some("user") {
            let orig = message_plain_text(first);
            let joined = if orig.trim().is_empty() {
                note
            } else {
                format!("{}\n\n---\n{}", note, orig)
            };
            first["content"] = json!(joined);
        }
    }
    (kept, true)
}

pub(crate) fn fetch_models_impl(cfg: &Config) -> Result<Vec<String>, String> {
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

// Gia model (USD / 1 trieu token) lay tu /models cua may chu API, nho trong bo nho.
static PRICE_CACHE: OnceLock<Mutex<std::collections::HashMap<String, (f64, f64)>>> = OnceLock::new();

fn price_cache() -> &'static Mutex<std::collections::HashMap<String, (f64, f64)>> {
    PRICE_CACHE.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

fn model_price(cfg: &Config, model: &str) -> Option<(f64, f64)> {
    let key = model.trim();
    if key.is_empty() || key == "auto" {
        return None;
    }
    if let Some(v) = price_cache().lock().unwrap().get(key) {
        return Some(*v);
    }
    let resp = api_request(cfg, "GET", "/models", None, 20).ok()?;
    let arr = resp.get("data").and_then(|v| v.as_array())?;
    let mut out = None;
    let mut cache = price_cache().lock().unwrap();
    for m in arr {
        let id = m.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let p = match m.get("pricing") {
            Some(p) => p,
            None => continue,
        };
        let pin = p.get("input_per_1m_usd").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let pout = p.get("output_per_1m_usd").and_then(|v| v.as_f64()).unwrap_or(0.0);
        if id.is_empty() || (pin <= 0.0 && pout <= 0.0) {
            continue;
        }
        cache.insert(id.to_string(), (pin, pout));
        if id.eq_ignore_ascii_case(key) {
            out = Some((pin, pout));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Cong cu
// ---------------------------------------------------------------------------

pub(crate) fn tools(_root: &Path) -> Value {
    let base = json!([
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
                "name": "search_code",
                "description": "Search text inside files in the working directory. Returns matching lines as path:line: text. Use this before reading many files.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string", "description": "Text to search for."},
                        "path": {"type": "string", "description": "Optional file or folder to search in, relative to the working directory. Default '.'"},
                        "glob": {"type": "string", "description": "Optional file name filter, for example *.rs or *.ts."},
                        "case_sensitive": {"type": "boolean", "description": "Match upper/lower case when true. Default false."},
                        "max_results": {"type": "integer", "description": "Maximum matching lines. Default 80, max 200."}
                    },
                    "required": ["query"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "find_files",
                "description": "Find files by a name pattern (glob) in the working directory, for example *.rs, *.ts, src/**/*.py. Returns matching file paths.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "pattern": {"type": "string", "description": "Glob pattern. * matches within one name, ** matches across folders, ? matches one character."},
                        "path": {"type": "string", "description": "Optional folder or file to search in, relative to the working directory. Default '.'"},
                        "max_results": {"type": "integer", "description": "Maximum files to return. Default 100, max 300."}
                    },
                    "required": ["pattern"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "move_path",
                "description": "Rename or move a file inside the working directory. Fails if the destination exists. Folders are not supported (use run_command for folders).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Current file path relative to the working directory."},
                        "new_path": {"type": "string", "description": "New file path relative to the working directory."}
                    },
                    "required": ["path", "new_path"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "delete_path",
                "description": "Permanently delete a file inside the working directory. The app always asks the user for confirmation first. Folders are not supported (use run_command for folders).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "File path relative to the working directory."}
                    },
                    "required": ["path"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "create_document",
                "description": "Create a Word document (.docx) in the working directory. Content uses simple Markdown: '# ' and '## ' headings, '- ' bullets, '1. ' numbered lists, '| a | b |' tables, '**bold**', blank lines between paragraphs. A preview opens in the app automatically.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "File path ending with .docx, relative to the working directory."},
                        "title": {"type": "string", "description": "Document title (optional)."},
                        "content": {"type": "string", "description": "Document body in simple Markdown."}
                    },
                    "required": ["path", "content"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "create_spreadsheet",
                "description": "Create an Excel spreadsheet (.xlsx) in the working directory with one or more sheets. Cells can be text, numbers, booleans or formulas starting with = (for example =SUM(B2:B5)). The first row of each sheet is bold. A preview opens in the app automatically.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "File path ending with .xlsx, relative to the working directory."},
                        "sheets": {
                            "type": "array",
                            "description": "Sheets to create.",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "name": {"type": "string", "description": "Sheet name."},
                                    "rows": {"type": "array", "description": "Rows of cells: array of arrays. Each cell is a string, number, boolean or null.", "items": {"type": "array", "items": {}}}
                                },
                                "required": ["name", "rows"]
                            }
                        }
                    },
                    "required": ["path", "sheets"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "create_pdf",
                "description": "Create a PDF document in the working directory from simple Markdown content (same syntax as create_document: headings, bullets, tables, **bold**). Uses Chrome/Edge on the machine to print the PDF. A preview opens in the app automatically.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "File path ending with .pdf, relative to the working directory."},
                        "title": {"type": "string", "description": "Document title (optional)."},
                        "content": {"type": "string", "description": "Document body in simple Markdown."}
                    },
                    "required": ["path", "content"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "create_slides",
                "description": "Create a PowerPoint slide deck (.pptx, 16:9) in the working directory. Each slide has a title and bullet points (or body content). A preview opens in the app automatically.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "File path ending with .pptx, relative to the working directory."},
                        "title": {"type": "string", "description": "Deck title; shown as the first title slide (optional)."},
                        "slides": {
                            "type": "array",
                            "description": "Slides in order.",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "title": {"type": "string", "description": "Slide title."},
                                    "bullets": {"type": "array", "items": {"type": "string"}, "description": "Bullet points."},
                                    "content": {"type": "string", "description": "Optional body text (simple Markdown) used when bullets is empty."}
                                },
                                "required": ["title"]
                            }
                        }
                    },
                    "required": ["path", "slides"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "list_chats",
                "description": "List saved chat threads (id, title, message count) so you can read another chat thread with read_chat.",
                "parameters": {"type": "object", "properties": {}, "required": []}
            }
        },
        {
            "type": "function",
            "function": {
                "name": "read_chat",
                "description": "Read the conversation flow of another saved chat thread by its id (from list_chats). Returns user and assistant messages and tool calls. Use it when the user refers to an earlier or different chat.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "description": "Chat id from list_chats (or a unique part of the chat title)."},
                        "limit": {"type": "integer", "description": "How many recent messages to read. Default 30, max 100."}
                    },
                    "required": ["id"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "run_checks",
                "description": "Auto-detect the project in the working directory and run its checks (build, type-check, lint or tests). Call this after code edits, before you finish. Returns the commands run, exit codes and output.",
                "parameters": {"type": "object", "properties": {}, "required": []}
            }
        },
        {
            "type": "function",
            "function": {
                "name": "review_changes",
                "description": "Show every file you changed in this run with a before/after diff so you can review your own edits. Call this after editing code and before you finish.",
                "parameters": {"type": "object", "properties": {}, "required": []}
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
        },
        {
            "type": "function",
            "function": {
                "name": "web_search",
                "description": "Search the web (DuckDuckGo) and return titles, links and short snippets.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string", "description": "Search query."}
                    },
                    "required": ["query"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "fetch_url",
                "description": "Download a web page by URL and return its visible text (first ~9000 characters).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "url": {"type": "string", "description": "Full URL starting with http:// or https://"}
                    },
                    "required": ["url"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "browser_preview",
                "description": "Open a web page in a hidden Chrome/Edge, save a screenshot to disk and return the page title and visible text after JavaScript runs. Use it to check a web page you built or a site.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "url": {"type": "string", "description": "Page URL, for example http://localhost:8000 or http://127.0.0.1:5500/index.html"},
                        "width": {"type": "integer", "description": "Window width in pixels. Default 1280."},
                        "height": {"type": "integer", "description": "Window height in pixels. Default 800."}
                    },
                    "required": ["url"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "browser_open",
                "description": "Open a URL in the user's normal browser so the user can see it.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "url": {"type": "string", "description": "Full URL starting with http:// or https://"}
                    },
                    "required": ["url"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "browser_navigate",
                "description": "Open a URL in a hidden Chrome/Edge controlled by Dyllo (reuses the same browser session). Use this for interactive web checks: navigate, then click/type/scroll one action per turn and call browser_screenshot to see the page. Do not call browser_click, browser_type, browser_scroll or browser_screenshot in the same turn as browser_navigate.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "url": {"type": "string", "description": "Page URL starting with http:// or https://, for example http://127.0.0.1:3000"},
                        "width": {"type": "integer", "description": "Viewport width in pixels. Optional; default 1280."},
                        "height": {"type": "integer", "description": "Viewport height in pixels. Optional; default 800."}
                    },
                    "required": ["url"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "browser_click",
                "description": "Click an element in the controlled Chrome browser by CSS selector or by visible text on a button/link. Call browser_navigate first. Do one action per turn, then call browser_screenshot to see the result. If a click opens a new tab, the session switches to that tab.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "selector": {"type": "string", "description": "CSS selector of the element to click, for example #login or button.submit. Optional if text is given."},
                        "text": {"type": "string", "description": "Visible text of a button or link to click, for example Đăng nhập or Next. Optional if selector is given."}
                    },
                    "required": []
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "browser_type",
                "description": "Type text into an input, textarea or editable element in the controlled Chrome browser. Use selector (CSS) to choose the field, or leave selector empty to type into the focused field. Do one action per turn and call browser_screenshot afterwards.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "selector": {"type": "string", "description": "CSS selector of the input/textarea, for example input[name=q]. Leave empty to use the focused field."},
                        "text": {"type": "string", "description": "Text to type. Supports Vietnamese and Unicode."},
                        "clear": {"type": "boolean", "description": "Replace existing content (default true). Set false to append at the end."},
                        "press_enter": {"type": "boolean", "description": "Press Enter after typing (default false), useful to submit a search form."}
                    },
                    "required": ["text"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "browser_scroll",
                "description": "Scroll the controlled Chrome page with the mouse wheel. Use direction down/up/left/right and amount in pixels. Call browser_screenshot afterwards to see the new viewport.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "direction": {"type": "string", "description": "down (default), up, left or right."},
                        "amount": {"type": "integer", "description": "Scroll distance in pixels. Default 600, max 5000."}
                    },
                    "required": []
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "browser_screenshot",
                "description": "Capture the visible page in the controlled Chrome as a PNG and send the image to you so you can look at it. Use it after browser_navigate and after each click/type/scroll to inspect the UI. Returns the saved path, title, URL, scroll position and visible text.",
                "parameters": {"type": "object", "properties": {}, "required": []}
            }
        },
        {
            "type": "function",
            "function": {
                "name": "browser_close",
                "description": "Close the controlled Chrome browser session opened by browser_navigate.",
                "parameters": {"type": "object", "properties": {}, "required": []}
            }
        },
        {
            "type": "function",
            "function": {
                "name": "browser_errors",
                "description": "Return the page errors collected in the controlled hidden Chrome session: uncaught JavaScript exceptions, console.error messages, browser log errors, failed network requests and HTTP 400+ responses. Use it after browser_navigate/browser_click/browser_type to check whether the page has errors. The app WEB panel also shows the live Chrome view and these errors.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "clear": {"type": "boolean", "description": "Clear the error list after reading (default false)."}
                    },
                    "required": []
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "use_skill",
                "description": "Load the full instructions of a skill by name. Call it before doing a task that matches a skill description. With no name, list all skills.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "name": {"type": "string", "description": "Skill name. Leave empty to list skills."}
                    },
                    "required": []
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "spawn_subagent",
                "description": "Start a subagent with a fresh context to do one focused task and return its short report. Use it to split big work into smaller parts; several spawn_subagent calls in one turn run in parallel (max 4 per chat). Roles: general (all tools), researcher (web research only, no shell/edit), tester (read + run checks/commands, no edit), reader (read project files only), reviewer (independent code/security/architecture review of changed files; read-only + checks).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "task": {"type": "string", "description": "Clear, complete task for the subagent, including what to report back."},
                        "role": {"type": "string", "enum": ["general", "researcher", "tester", "reader", "reviewer"], "description": "Subagent role. Default general."}
                    },
                    "required": ["task"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "start_background_command",
                "description": "Start a long-running shell command in the background (dev server, watcher, big build, interactive script). Returns an id like bg1 to read its output, send input and stop it later. Do not use run_command for servers that never exit.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "command": {"type": "string", "description": "Shell command to run in the working directory."}
                    },
                    "required": ["command"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "read_background_output",
                "description": "Read the output of a background command by its id (for example bg1). Returns status and the latest output.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "description": "Background command id, for example bg1."},
                        "wait_seconds": {"type": "integer", "description": "Optional: wait up to this many seconds for new output or for the command to finish. Default 0, max 60."}
                    },
                    "required": ["id"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "list_background_commands",
                "description": "List all background commands with their id, state (running or exited), exit code, pid and command text.",
                "parameters": {"type": "object", "properties": {}, "required": []}
            }
        },
        {
            "type": "function",
            "function": {
                "name": "stop_background_command",
                "description": "Stop a background command and its child processes by id. The output log stays readable.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "description": "Background command id, for example bg1."}
                    },
                    "required": ["id"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "send_background_input",
                "description": "Send one line of text to the stdin of a running background command (for prompts, REPLs or interactive scripts). A newline is added.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "description": "Background command id, for example bg1."},
                        "input": {"type": "string", "description": "Text to send. Enter is added automatically."}
                    },
                    "required": ["id", "input"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "ask_user",
                "description": "Ask the user a question with 2-6 clear choices when you need a decision or missing information. Waits until the user picks one option or types their own answer. Do not use for trivial choices.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "question": {"type": "string", "description": "Short question in the user's language."},
                        "options": {"type": "array", "items": {"type": "string"}, "description": "2 to 6 short answer choices."}
                    },
                    "required": ["question", "options"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "update_plan",
                "description": "Create or update the task plan shown to the user. For multi-step work, send the full list of steps and call again whenever a step starts or finishes.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "items": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "title": {"type": "string", "description": "Short step description."},
                                    "status": {"type": "string", "enum": ["pending", "in_progress", "done"], "description": "Step state. Default pending."}
                                },
                                "required": ["title"]
                            },
                            "description": "Full ordered list of steps (max 20)."
                        }
                    },
                    "required": ["items"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "search_chats",
                "description": "Search all saved chat conversations by words in titles, user messages and assistant answers. Returns matching chats with short text snippets.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string", "description": "Words to find (not case sensitive)."},
                        "limit": {"type": "integer", "description": "Maximum matches. Default 20, max 50."}
                    },
                    "required": ["query"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "create_image",
                "description": "Generate a new image from a text prompt and save it as a .jpg file in the working directory. Uses a free image service because the chat API has no image endpoint. Write a detailed English prompt.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "File path relative to the working directory, ending in .jpg (for example images/logo.jpg)."},
                        "prompt": {"type": "string", "description": "Detailed description of the image to generate."},
                        "width": {"type": "integer", "description": "Optional width in pixels, 256 to 1536. Default 1024."},
                        "height": {"type": "integer", "description": "Optional height in pixels, 256 to 1536. Default 1024."}
                    },
                    "required": ["path", "prompt"]
                }
            }
        }
    ]);
    let mut defs = base.as_array().cloned().unwrap_or_default();
    defs.extend(mcp::tool_definitions());
    defs.extend(extra_tools());
    Value::Array(defs)
}

// Cong cu bo sung: dieu khien may tinh, mau du an, GitHub Pages, trang chia se, xuat PDF.
fn extra_tools() -> Vec<Value> {
    let mut v = vec![
        json!({
            "type": "function",
            "function": {
                "name": "edit_document",
                "description": "Edit an existing Word (.docx), Excel (.xlsx), PowerPoint (.pptx) or PDF document that was created with Dyllo (has preview data). Ops: docx/pdf: 'replace' (find/replace), 'append' (text), 'prepend' (text), 'set_title' (title), 'set_content' (content/content). xlsx: 'set_cell' (sheet?, row 1-based, col 1-based, value), 'add_sheet' (sheet, rows), 'replace' (find/replace). pptx: 'replace' (find/replace), 'set_slide' (slide 1-based, title/bullets/content), 'add_slide' (title, bullets/content), 'delete_slide' (slide), 'set_title' (title). The file and its preview are updated automatically.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Document path relative to working directory (.docx/.xlsx/.pptx/.pdf)."},
                        "op": {"type": "string", "enum": ["replace", "append", "prepend", "set_title", "set_content", "set_cell", "add_sheet", "set_slide", "add_slide", "delete_slide"], "description": "Edit operation."},
                        "find": {"type": "string", "description": "replace: text to find."},
                        "replace": {"type": "string", "description": "replace: replacement text."},
                        "text": {"type": "string", "description": "append/prepend: text to add."},
                        "content": {"type": "string", "description": "set_content/set_slide: body text."},
                        "title": {"type": "string", "description": "set_title/set_slide/add_slide: title."},
                        "sheet": {"type": "string", "description": "xlsx: sheet name (default first sheet for set_cell; new sheet name for add_sheet)."},
                        "row": {"type": "integer", "description": "xlsx set_cell: row number starting at 1."},
                        "col": {"type": "integer", "description": "xlsx set_cell: column number starting at 1."},
                        "value": {"description": "xlsx set_cell: cell value (text, number, boolean)."},
                        "rows": {"type": "array", "description": "xlsx add_sheet: array of rows of cells."},
                        "slide": {"type": "integer", "description": "pptx set_slide/delete_slide: slide number starting at 1."},
                        "bullets": {"type": "array", "items": {"type": "string"}, "description": "pptx: bullet list for the slide."}
                    },
                    "required": ["path", "op"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "pc_screenshot",
                "description": "Capture the primary Windows desktop screen as a PNG and send the image to you so you can see all apps. Use it before and after pc_mouse_* / pc_key / pc_type actions. Returns the image path and screen size in pixels. Mouse coordinates are 0..width-1 and 0..height-1.",
                "parameters": {"type": "object", "properties": {}, "required": []}
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "pc_mouse_move",
                "description": "Move the Windows desktop mouse cursor to screen coordinates (x, y). This controls the real computer, not the browser. The user must confirm each action.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "x": {"type": "integer", "description": "X coordinate in pixels from the left edge of the primary screen."},
                        "y": {"type": "integer", "description": "Y coordinate in pixels from the top edge of the primary screen."}
                    },
                    "required": ["x", "y"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "pc_mouse_click",
                "description": "Click the real Windows desktop mouse. Optionally move to (x, y) first. Use button left/right/middle; clicks 2 for double-click. The user must confirm each action.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "x": {"type": "integer", "description": "Optional X coordinate. Omit to click at the current cursor position."},
                        "y": {"type": "integer", "description": "Optional Y coordinate. Omit to click at the current cursor position."},
                        "button": {"type": "string", "enum": ["left", "right", "middle"], "description": "Mouse button. Default left."},
                        "clicks": {"type": "integer", "description": "Number of clicks: 1 (default) or 2 for double-click."}
                    },
                    "required": []
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "pc_mouse_scroll",
                "description": "Scroll with the Windows desktop mouse wheel at the current cursor position. Direction down/up/left/right; amount is number of wheel notches (default 3). The user must confirm each action.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "direction": {"type": "string", "enum": ["down", "up", "left", "right"], "description": "Scroll direction. Default down."},
                        "amount": {"type": "integer", "description": "Number of wheel notches, 1 to 30. Default 3."}
                    },
                    "required": []
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "pc_mouse_drag",
                "description": "Drag with the left (or right/middle) mouse button on the Windows desktop from (from_x, from_y) to (to_x, to_y). Use for moving windows, sliders, selecting text. The user must confirm.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "from_x": {"type": "integer"}, "from_y": {"type": "integer"},
                        "to_x": {"type": "integer"}, "to_y": {"type": "integer"},
                        "button": {"type": "string", "enum": ["left", "right", "middle"], "description": "Mouse button. Default left."}
                    },
                    "required": ["from_x", "from_y", "to_x", "to_y"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "pc_type",
                "description": "Type Unicode text (including Vietnamese) into the currently focused window on the Windows desktop. Click the target field first with pc_mouse_click. The user must confirm.",
                "parameters": {
                    "type": "object",
                    "properties": {"text": {"type": "string", "description": "Text to type. Supports Unicode and newlines."}},
                    "required": ["text"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "pc_key",
                "description": "Press a key or key combination on the Windows desktop, for example enter, esc, tab, space, backspace, delete, up, down, left, right, f5, ctrl+s, alt+tab, ctrl+shift+t, win. Optional times to repeat. The user must confirm.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "keys": {"type": "string", "description": "Key name or combo like ctrl+s, alt+tab, enter, esc."},
                        "times": {"type": "integer", "description": "Repeat count, 1 to 50. Default 1."}
                    },
                    "required": ["keys"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_templates",
                "description": "List built-in project templates (static HTML site, React/Vite, Tauri 2, Python) with their ids and hints.",
                "parameters": {"type": "object", "properties": {}, "required": []}
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "create_project",
                "description": "Create a new project folder from a built-in template inside the working directory. Returns the created folder and files. The user can also create projects from the app UI.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "template": {"type": "string", "enum": ["static", "react-vite", "tauri", "python"], "description": "Template id from list_templates."},
                        "name": {"type": "string", "description": "Project folder name, for example my-site."},
                        "parent": {"type": "string", "description": "Optional parent folder relative to the working directory. Default '.' (working directory root)."}
                    },
                    "required": ["template", "name"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "publish_github_pages",
                "description": "Publish a static site folder (must contain index.html) to GitHub Pages using GitHub CLI (gh) logged in on this PC. Creates a public repo if needed and pushes the folder to the gh-pages branch. ALWAYS waits for user confirmation before pushing. Use it for static sites only.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "folder": {"type": "string", "description": "Static site folder relative to the working directory. Default '.'"},
                        "repo": {"type": "string", "description": "Optional repo name (my-site) or owner/name. Default: repo named after the folder in the logged-in GitHub account."},
                        "description": {"type": "string", "description": "Optional short description for a newly created repo."}
                    },
                    "required": []
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "share_page",
                "description": "Create a live read-only HTML page (dashboard, diagram, whiteboard, report) with a public link served by Dyllo's web server. Returns the link, id and expiry. Links can expire and can be revoked later. The HTML can be full document or a body fragment.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "title": {"type": "string", "description": "Page title."},
                        "html": {"type": "string", "description": "HTML content: full document or fragment. Can include CSS, SVG and JavaScript."},
                        "expires_in": {"type": "string", "description": "How long the link works: 30m, 12h, 7d, 2w or never (default never)."},
                        "refresh_seconds": {"type": "integer", "description": "Optional auto-reload interval in seconds (0 = off, 2 to 3600)."}
                    },
                    "required": ["title", "html"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "update_share",
                "description": "Update the title, HTML content, expiry or auto-reload interval of an existing shared page. The link stays the same.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "description": "Share id returned by share_page or list_shares."},
                        "title": {"type": "string", "description": "Optional new title."},
                        "html": {"type": "string", "description": "Optional new HTML content."},
                        "expires_in": {"type": "string", "description": "Optional new expiry: 30m, 12h, 7d, 2w or never."},
                        "refresh_seconds": {"type": "integer", "description": "Optional new auto-reload interval in seconds (0 = off)."}
                    },
                    "required": ["id"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "revoke_share",
                "description": "Revoke a shared page. The old link stops working immediately.",
                "parameters": {
                    "type": "object",
                    "properties": {"id": {"type": "string", "description": "Share id to revoke."}},
                    "required": ["id"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_shares",
                "description": "List shared read-only pages with their ids, titles, links and expiry.",
                "parameters": {"type": "object", "properties": {}, "required": []}
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "export_pdf",
                "description": "Render a shared page, an HTML string or a URL to a PDF file inside the working directory using Chrome/Edge headless. Good for exporting dashboards, diagrams and reports to PDF.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Output PDF path relative to the working directory, ending in .pdf (for example report.pdf)."},
                        "share_id": {"type": "string", "description": "Optional id of a shared page to render."},
                        "html": {"type": "string", "description": "Optional HTML document or fragment to render."},
                        "url": {"type": "string", "description": "Optional http(s) URL to render."}
                    },
                    "required": ["path"]
                }
            }
        })
    ];
    v.extend(app_tools());
    v.extend(media_tools());
    v.extend(v21_tools());
    v.extend(git_tools());
    v.extend(repoindex_tools());
    v
}

// Cong cu Git cho agent: xem trang thai, diff, nhanh, commit, tao Pull Request.
fn git_tools() -> Vec<Value> {
    vec![
        json!({"type":"function","function":{
            "name":"git_status",
            "description":"Show the Git branch and working tree status (changed, untracked files) in the working directory. Read-only. Use it before committing or creating a branch.",
            "parameters":{"type":"object","properties":{},"required":[]}
        }}),
        json!({"type":"function","function":{
            "name":"git_diff",
            "description":"Show uncommitted Git changes (diff of tracked files and list of untracked files). Read-only. Optional path limits to one file.",
            "parameters":{"type":"object","properties":{
                "path":{"type":"string","description":"Optional file path to view diff for a single file."}
            },"required":[]}
        }}),
        json!({"type":"function","function":{
            "name":"git_branch",
            "description":"List Git branches when name is omitted. With name, create (default) or switch (switch=true) to that branch. Mutating calls ask the user to confirm first.",
            "parameters":{"type":"object","properties":{
                "name":{"type":"string","description":"Branch name, for example feature/login. Omit to list branches."},
                "switch":{"type":"boolean","description":"If true, switch to an existing branch instead of creating a new one. Default false."}
            },"required":[]}
        }}),
        json!({"type":"function","function":{
            "name":"git_commit",
            "description":"Stage all changes (git add -A) and create a Git commit with the given message. ALWAYS asks the user to confirm first. Use clear short commit messages.",
            "parameters":{"type":"object","properties":{
                "message":{"type":"string","description":"Commit message describing what changed."}
            },"required":["message"]}
        }}),
        json!({"type":"function","function":{
            "name":"git_create_pr",
            "description":"Push the current branch to origin and create a GitHub Pull Request with gh CLI. ALWAYS asks the user to confirm first. Requires GitHub CLI (gh) logged in.",
            "parameters":{"type":"object","properties":{
                "title":{"type":"string","description":"Pull Request title."},
                "body":{"type":"string","description":"Optional Pull Request description (markdown)."}
            },"required":["title"]}
        }})
    ]
}

fn repoindex_tools() -> Vec<Value> {
    vec![
        json!({"type":"function","function":{
            "name":"repo_index",
            "description":"Build a quick overview index of the whole working directory (file count, size, language mix, largest folders, important root files, code file summaries). Read-only. Use it at the start of a task to understand the project, and with detail='symbols' to list functions/structs/classes in code files.",
            "parameters":{"type":"object","properties":{
                "detail":{"type":"string","enum":["summary","symbols"],"description":"summary (default) for project overview; symbols for functions/structs/classes list."},
                "path":{"type":"string","description":"Optional subfolder path relative to working directory."},
                "max_files":{"type":"integer","description":"Max files to list symbols for (10..500, default 120)."}
            },"required":[]}
        }}),
        json!({"type":"function","function":{
            "name":"schedule_task",
            "description":"Create a recurring scheduled task (like a cron job inside the app) that runs a prompt automatically in the background. Specify either interval_minutes (e.g. 60) or daily_time (HH:MM, local time). Results appear as a new chat. Do not create tasks unless the user asks for scheduled/periodic work.",
            "parameters":{"type":"object","properties":{
                "name":{"type":"string","description":"Short task name shown in the list."},
                "prompt":{"type":"string","description":"Full instruction Dyllo should run each time."},
                "interval_minutes":{"type":"integer","description":"Repeat every N minutes (1..10080). Default 60."},
                "daily_time":{"type":"string","description":"Optional daily run time in HH:MM local time (UTC+7). Overrides interval."},
                "enabled":{"type":"boolean","description":"Whether the task is enabled (default true)."}
            },"required":["prompt"]}
        }}),
        json!({"type":"function","function":{
            "name":"list_scheduled_tasks",
            "description":"List all scheduled recurring tasks with id, schedule and next run. Read-only.",
            "parameters":{"type":"object","properties":{},"required":[]}
        }}),
        json!({"type":"function","function":{
            "name":"cancel_scheduled_task",
            "description":"Delete a scheduled recurring task by id.",
            "parameters":{"type":"object","properties":{
                "id":{"type":"string","description":"Task id from list_scheduled_tasks or schedule_task."}
            },"required":["id"]}
        }})
    ]
}

// Cong cu 1.21: dieu khien may qua cay nut/ô nhập (UI Automation), quyen quan tri, dich vu ben thu ba,
// dang web nhanh, dong bo ky nang, am thanh, dung video.
fn v21_tools() -> Vec<Value> {
    vec![
        json!({"type":"function","function":{
            "name":"ui_windows",
            "description":"List open top-level Windows windows with title, process id and size. Read-only. Use a title word with ui_tree/ui_activate.",
            "parameters":{"type":"object","properties":{},"required":[]}
        }}),
        json!({"type":"function","function":{
            "name":"ui_tree",
            "description":"Read the accessibility tree (buttons, edits, checkboxes, tabs, lists, menus) of a Windows window: element index, type, name, id, bounds, actions, value. Works without screenshots and can target hidden/background windows. Without window it reads the foreground window. Use filter to keep only matching lines, then ui_click(index) or ui_set_text(index, text). Read-only.",
            "parameters":{"type":"object","properties":{
                "window":{"type":"string","description":"Part of the window title (for example Notepad). Empty = foreground window."},
                "filter":{"type":"string","description":"Only show elements whose type/name/id/value contains this text (case-insensitive)."},
                "max":{"type":"integer","description":"Max lines, 10 to 120. Default 60."}
            },"required":[]}
        }}),
        json!({"type":"function","function":{
            "name":"ui_activate",
            "description":"Bring a window to the foreground by part of its title.",
            "parameters":{"type":"object","properties":{
                "title":{"type":"string","description":"Part of the window title."}
            },"required":["title"]}
        }}),
        json!({"type":"function","function":{
            "name":"ui_click",
            "description":"Click an element from the last ui_tree by its index. Uses the element's own action (Invoke/Toggle/Select/Expand) first, then falls back to a real mouse click at its center. The user must confirm first. Call ui_tree again after the action.",
            "parameters":{"type":"object","properties":{
                "index":{"type":"integer","description":"Element index from ui_tree."}
            },"required":["index"]}
        }}),
        json!({"type":"function","function":{
            "name":"ui_set_text",
            "description":"Set the text of an edit box from the last ui_tree by its index, without keyboard focus or typing (works for Vietnamese text). The user must confirm first. Call ui_tree again to verify.",
            "parameters":{"type":"object","properties":{
                "index":{"type":"integer","description":"Element index from ui_tree."},
                "text":{"type":"string","description":"New text content."}
            },"required":["index","text"]}
        }}),
        json!({"type":"function","function":{
            "name":"run_as_admin",
            "description":"Run a PowerShell command with administrator rights. Windows shows a UAC prompt; the user must approve it. The user must confirm in Dyllo first. Returns exit code, output and errors. Use only when a task really needs admin rights (installing services, changing system settings).",
            "parameters":{"type":"object","properties":{
                "command":{"type":"string","description":"PowerShell command or multi-line script to run elevated."},
                "timeout_seconds":{"type":"integer","description":"Max wait in seconds, 5 to 600. Default 120."}
            },"required":["command"]}
        }}),
        json!({"type":"function","function":{
            "name":"find_service",
            "description":"Find third-party services (databases, hosting, payments, email, auth, storage) for a project need. Returns matching services with what they do, free tier notes and sign-up links. Dyllo cannot create accounts for the user; after choosing, call service_guide(name) and help the user sign up in the browser, then add the keys to the project .env file.",
            "parameters":{"type":"object","properties":{
                "query":{"type":"string","description":"What you need, for example 'database', 'hosting', 'payments', 'email'. Empty lists all."}
            },"required":[]}
        }}),
        json!({"type":"function","function":{
            "name":"service_guide",
            "description":"Step-by-step sign-up guide for one service: sign-up URL, steps, and environment variable names to put in .env (never commit .env). Use browser_open to open the sign-up page for the user.",
            "parameters":{"type":"object","properties":{
                "name":{"type":"string","description":"Service name from find_service, for example Supabase, Neon, Vercel, Stripe, Resend."}
            },"required":["name"]}
        }}),
        json!({"type":"function","function":{
            "name":"publish_site",
            "description":"Publish a static web folder (must contain index.html) instantly through the built-in web server, without GitHub. Returns a public link when Remote access (free tunnel) is on, otherwise a localhost link. Files are served live from the folder, so edits show after refresh. Also keeps the folder in the shared sites list.",
            "parameters":{"type":"object","properties":{
                "folder":{"type":"string","description":"Folder relative to the working directory. Default '.'."},
                "title":{"type":"string","description":"Optional display title."}
            },"required":[]}
        }}),
        json!({"type":"function","function":{
            "name":"list_sites",
            "description":"List static sites published with publish_site with their links and folders. Read-only.",
            "parameters":{"type":"object","properties":{},"required":[]}
        }}),
        json!({"type":"function","function":{
            "name":"unpublish_site",
            "description":"Stop serving a published site by id (the project files stay untouched). Its link stops working.",
            "parameters":{"type":"object","properties":{
                "id":{"type":"string","description":"Site id from list_sites or publish_site."}
            },"required":["id"]}
        }}),
        json!({"type":"function","function":{
            "name":"sync_skills",
            "description":"Sync global skills across machines through a private GitHub Gist of the logged-in GitHub account (gh). action 'push' uploads all global skills; action 'pull' downloads them on another machine. Project skills in .dyllo/skills are not included.",
            "parameters":{"type":"object","properties":{
                "action":{"type":"string","enum":["push","pull"],"description":"push = upload local skills; pull = download skills from GitHub."}
            },"required":["action"]}
        }}),
        json!({"type":"function","function":{
            "name":"create_sound",
            "description":"Create a sound effect WAV file in the working directory using code on this PC (no internet, not AI). Kinds: chime, notify, success, error, click, pop, coin, alarm, whoosh. Use text_to_speech for voice and create_music for background music.",
            "parameters":{"type":"object","properties":{
                "path":{"type":"string","description":"Output .wav path relative to the working directory."},
                "kind":{"type":"string","enum":["chime","notify","success","error","click","pop","coin","alarm","whoosh"],"description":"Sound type. Default notify."},
                "seconds":{"type":"number","description":"Length in seconds, 0.2 to 10. Default 1."}
            },"required":["path"]}
        }}),
        json!({"type":"function","function":{
            "name":"create_music",
            "description":"Create a simple background music loop WAV file with code on this PC (synthesized chords and melody, not AI). Moods: happy, calm, epic, lofi. Good as background for videos or games.",
            "parameters":{"type":"object","properties":{
                "path":{"type":"string","description":"Output .wav path relative to the working directory."},
                "mood":{"type":"string","enum":["happy","calm","epic","lofi"],"description":"Music mood. Default happy."},
                "seconds":{"type":"number","description":"Length in seconds, 3 to 30. Default 8."}
            },"required":["path"]}
        }}),
        json!({"type":"function","function":{
            "name":"edit_video",
            "description":"Edit an existing video with ffmpeg and save a new MP4: trim (start, duration), resize (scale_width), change speed 0.5-2.0, mute, replace/add an audio track (audio, for example a text_to_speech .wav voiceover), and burn subtitles (subtitles, .srt file). Output must differ from input. Needs ffmpeg on the PC.",
            "parameters":{"type":"object","properties":{
                "input":{"type":"string","description":"Source video path relative to the working directory."},
                "output":{"type":"string","description":"Output .mp4 path relative to the working directory, different from input."},
                "start":{"type":"number","description":"Start time in seconds. Default 0."},
                "duration":{"type":"number","description":"Length in seconds. Omit to keep until the end."},
                "scale_width":{"type":"integer","description":"New width in pixels (height keeps aspect), 160 to 1920."},
                "speed":{"type":"number","description":"Speed factor 0.5 to 2.0. Default 1."},
                "mute":{"type":"boolean","description":"Remove all audio. Default false."},
                "audio":{"type":"string","description":"Optional audio file path (.wav/.mp3) to use as the new soundtrack (voiceover)."},
                "subtitles":{"type":"string","description":"Optional .srt subtitle file path to burn into the video."}
            },"required":["input","output"]}
        }}),
    ]
}

// Cong cu ung dung: GitHub API, Notion, Slack, Gmail.
fn app_tools() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "github_api",
                "description": "Call the GitHub REST API with the GitHub CLI (gh) logged in on this PC (one-click GitHub login in Settings). Use GET to read repos, issues, pull requests, comments, releases, for example endpoint 'user', 'user/repos?sort=updated', 'repos/{owner}/{repo}/issues?state=open', 'repos/{owner}/{repo}/pulls'. Use POST/PATCH/PUT/DELETE to create or change data; the user must confirm first. endpoint is the path after https://api.github.com/ (for example repos/octocat/hello/issues). fields are form fields key=value strings (title, body, state, head, base); body_json is a raw JSON object for complex bodies. Optional jq filters the output.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "method": {"type": "string", "enum": ["GET", "POST", "PATCH", "PUT", "DELETE"], "description": "HTTP method. Default GET."},
                        "endpoint": {"type": "string", "description": "API path, for example repos/{owner}/{repo}/issues or user."},
                        "fields": {"type": "object", "description": "Optional form fields as key -> value."},
                        "body_json": {"type": "string", "description": "Optional raw JSON object body (overrides fields)."},
                        "jq": {"type": "string", "description": "Optional jq expression to filter output."}
                    },
                    "required": ["endpoint"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "notion_search",
                "description": "Search Notion pages and databases shared with the connected Notion integration. Returns ids, titles and URLs. Use the id with notion_read_page or notion_create_page (parent_id).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string", "description": "Words to search. Empty lists recent items."},
                        "limit": {"type": "integer", "description": "Max results, 1 to 50. Default 10."},
                        "type": {"type": "string", "enum": ["page", "database"], "description": "Optional filter by object type."}
                    },
                    "required": []
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "notion_read_page",
                "description": "Read a Notion page title and its text blocks (paragraphs, headings, lists, code, child pages) by page_id.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "page_id": {"type": "string", "description": "Notion page id from notion_search or a Notion URL."}
                    },
                    "required": ["page_id"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "notion_create_page",
                "description": "Create a new Notion page inside an existing Notion page (parent_id). Each line of content becomes a paragraph. The user must confirm before the page is created.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "parent_id": {"type": "string", "description": "Id of the parent Notion page shared with the integration."},
                        "title": {"type": "string", "description": "Page title."},
                        "content": {"type": "string", "description": "Plain text content. Each line becomes a paragraph."}
                    },
                    "required": ["parent_id", "title"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "slack_list_channels",
                "description": "List Slack channels the connected bot can see, with channel names and ids. Use the channel name or id with slack_read_messages and slack_post_message.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "limit": {"type": "integer", "description": "Max channels, 1 to 200. Default 50."}
                    },
                    "required": []
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "slack_read_messages",
                "description": "Read recent messages from a Slack channel (name like #general or channel id), oldest first in the result, with sender names.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "channel": {"type": "string", "description": "Channel name (with or without #) or channel id."},
                        "limit": {"type": "integer", "description": "Number of messages, 1 to 100. Default 20."}
                    },
                    "required": ["channel"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "slack_post_message",
                "description": "Post a text message to a Slack channel as the connected bot. The user must confirm before the message is sent.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "channel": {"type": "string", "description": "Channel name (with or without #) or channel id."},
                        "text": {"type": "string", "description": "Message text (Slack mrkdwn supported)."}
                    },
                    "required": ["channel", "text"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "gmail_search",
                "description": "Search emails in the connected Gmail account. query uses Gmail search syntax, for example 'from:alice is:unread' or 'subject:invoice newer_than:7d'. Returns ids, subjects, senders, dates and snippets. Use the id with gmail_read.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string", "description": "Gmail search query. Empty lists recent emails."},
                        "limit": {"type": "integer", "description": "Max emails, 1 to 25. Default 8."}
                    },
                    "required": []
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "gmail_read",
                "description": "Read one Gmail email (subject, from, to, date and plain text body) by id from gmail_search.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "description": "Gmail message id from gmail_search."}
                    },
                    "required": ["id"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "gmail_send",
                "description": "Send a plain text email from the connected Gmail account. The user must confirm before the email is sent.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "to": {"type": "string", "description": "Recipient email address."},
                        "subject": {"type": "string", "description": "Email subject."},
                        "body": {"type": "string", "description": "Plain text email body."}
                    },
                    "required": ["to", "subject", "body"]
                }
            }
        }),
    ]
}

// Cong cu noi dung: giong doc Windows, sua anh, video tu anh.
fn media_tools() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "text_to_speech",
                "description": "Read text aloud with the Windows built-in voices (System.Speech, supports Vietnamese voices installed on Windows). Without path it speaks on the PC speakers. With path (ending in .wav) it saves an audio file in the working directory instead. Optional voice is an installed voice name.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "text": {"type": "string", "description": "Text to read aloud (max 12000 characters)."},
                        "voice": {"type": "string", "description": "Optional Windows voice name, for example Microsoft Linh (Vietnamese) or Microsoft David. Empty uses the default voice."},
                        "path": {"type": "string", "description": "Optional output .wav path relative to the working directory, for example audio/bao-cao.wav. Empty reads on speakers."}
                    },
                    "required": ["text"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "edit_image",
                "description": "Edit an existing image file and save the result as a new file. Offline actions: resize (width and/or height, keep aspect if one is 0), crop (x, y, width, height), rotate (angle 90, 180 or 270 clockwise), grayscale, sharp (amount via width 10..30, default 16), blur (radius via width 1..40), border (width, height color hex), watermark (text, width=font scale optional), overlay (width=opacity 1..100, height color hex 000000). AI action 'ai' uses free Pollinations image service with prompt (needs internet) for AI image editing. Output must differ from the source image.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": "Source image path relative to the working directory (png, jpg, jpeg)."},
                        "output": {"type": "string", "description": "Output image path relative to the working directory, ending in .png or .jpg. Must differ from path."},
                        "action": {"type": "string", "enum": ["resize", "crop", "rotate", "grayscale", "sharp", "blur", "border", "watermark", "overlay", "ai"], "description": "Edit action. Default resize."},
                        "prompt": {"type": "string", "description": "For action 'ai': description of the edit/change requested."},
                        "width": {"type": "integer", "description": "resize/crop: width in pixels. sharp: 10..30. blur: radius. border: border width. watermark: optional scale. overlay: opacity 1..100."},
                        "height": {"type": "integer", "description": "resize/crop: height in pixels. border/overlay: color hex (e.g. 1F3864)."},
                        "x": {"type": "integer", "description": "crop: left offset in pixels (default 0)."},
                        "y": {"type": "integer", "description": "crop: top offset in pixels (default 0)."},
                        "angle": {"type": "integer", "description": "rotate: 90 (default), 180 or 270 degrees clockwise."},
                        "text": {"type": "string", "description": "For action 'watermark': text to draw."}
                    },
                    "required": ["path", "output"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "create_video",
                "description": "Make a basic slideshow MP4 video from image files in the working directory using ffmpeg (H.264, 30 fps, images fit into the frame with black bars). Each image is shown for seconds_per_image seconds. Needs ffmpeg installed on the PC.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "images": {"type": "array", "items": {"type": "string"}, "description": "Image paths relative to the working directory, in order (1 to 40 images)."},
                        "output": {"type": "string", "description": "Output .mp4 path relative to the working directory."},
                        "seconds_per_image": {"type": "number", "description": "Seconds per image, 1 to 10. Default 3."},
                        "width": {"type": "integer", "description": "Video width in pixels, 320 to 1920. Default 1280."},
                        "height": {"type": "integer", "description": "Video height in pixels, 240 to 1080. Default 720."}
                    },
                    "required": ["images", "output"]
                }
            }
        }),
    ]
}

// ---------------------------------------------------------------------------
// Tep dinh kem
// ---------------------------------------------------------------------------

const MAX_IMAGE_BYTES: u64 = 8_000_000;
const MAX_ATTACH_IMAGE_BYTES: usize = 2_000_000;
const MAX_IMAGE_TOTAL_INLINE_BYTES: usize = 4_000_000;

fn compress_image_bytes_for_api(bytes: &[u8], _mime: &str, target: usize) -> Option<(String, String)> {
    if bytes.len() <= target {
        return None;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = UNDO_SEQ.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join("dyllo-img");
    let _ = fs::create_dir_all(&dir);
    let src = dir.join(format!("src-{}-{}-{}.bin", std::process::id(), stamp, seq));
    let dst = dir.join(format!("out-{}-{}-{}.jpg", std::process::id(), stamp, seq));
    if fs::write(&src, bytes).is_err() {
        return None;
    }
    let script = r#"param([string]$Src,[string]$Dst)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
$img = [System.Drawing.Image]::FromFile($Src)
try {
  $max = 1280
  $w = $img.Width; $h = $img.Height
  if ($w -gt $max -or $h -gt $max) {
    $r = [Math]::Min($max / $w, $max / $h)
    $w = [int][Math]::Max(1, [Math]::Round($w * $r))
    $h = [int][Math]::Max(1, [Math]::Round($h * $r))
  }
  $bmp = New-Object System.Drawing.Bitmap $w, $h
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.DrawImage($img, 0, 0, $w, $h)
  $g.Dispose()
  $codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
  $ep = New-Object System.Drawing.Imaging.EncoderParameters 1
  $ep.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality, [long]82)
  $bmp.Save($Dst, $codec, $ep)
  $bmp.Dispose()
} finally {
  $img.Dispose()
}
"#;
    let script_path = dir.join(format!("ps-{}-{}-{}.ps1", std::process::id(), stamp, seq));
    if fs::write(&script_path, script).is_err() {
        let _ = fs::remove_file(&src);
        return None;
    }
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script_path)
        .arg("-Src").arg(&src)
        .arg("-Dst").arg(&dst)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let ok = cmd.status().map(|s| s.success()).unwrap_or(false);
    let _ = fs::remove_file(&src);
    let _ = fs::remove_file(&script_path);
    if !ok {
        let _ = fs::remove_file(&dst);
        return None;
    }
    let out = fs::read(&dst).ok();
    let _ = fs::remove_file(&dst);
    let out = out?;
    if out.len() > target {
        return None;
    }
    Some((format!("data:image/jpeg;base64,{}", b64_encode(&out)), dst.to_string_lossy().to_string()))
}
const MAX_ATTACH_TEXT: usize = 60_000;
const MAX_DOC_ATTACH: usize = 30_000;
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
    let mut image_total = 0usize;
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
                                if let Some((small_url, _)) = compress_image_bytes_for_api(&bytes, mime, MAX_ATTACH_IMAGE_BYTES) {
                                    data_url = Some(small_url);
                                } else {
                                    data_url = Some(format!("data:{mime};base64,{}", b64_encode(&bytes)));
                                }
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
                            if let Some((small_url, _)) = compress_image_bytes_for_api(&bytes, &mime, MAX_ATTACH_IMAGE_BYTES) {
                                data_url = Some(small_url);
                            } else {
                                data_url = Some(format!("data:{mime};base64,{}", b64_encode(&bytes)));
                            }
                        }
                    }
                }
                text.push_str(&format!("\n[Ảnh đính kèm: {name}]\n"));
                if !saved_path.is_empty() {
                    text.push_str(&format!("Ảnh được lưu tại: {saved_path}\n"));
                }
                if let Some(u) = data_url {
                    if image_total + u.len() <= MAX_IMAGE_TOTAL_INLINE_BYTES || images.is_empty() {
                        image_total += u.len();
                        images.push(json!({"type": "image_url", "image_url": {"url": u}}));
                    } else {
                        text.push_str("(Ảnh quá lớn/tổng ảnh vượt giới hạn gửi API, chỉ giữ đường dẫn ảnh.)\n");
                    }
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
                let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                if ["pdf", "docx", "xlsx", "pptx"].contains(&ext.as_str()) {
                    if size > 25_000_000 {
                        text.push_str(&format!(
                            "\n[Tệp đính kèm: {name} ({path_str}) — tệp lớn {size} bytes, không kèm nội dung]\n"
                        ));
                        continue;
                    }
                    match docread::extract_text(p) {
                        Ok(doc) => {
                            let take: String = doc.chars().take(budget.min(MAX_DOC_ATTACH)).collect();
                            budget = budget.saturating_sub(take.chars().count());
                            text.push_str(&format!(
                                "\n[Tệp đính kèm: {name} ({path_str}) — nội dung trích xuất từ .{ext}]\n```\n{take}\n```\n"
                            ));
                        }
                        Err(e) => {
                            text.push_str(&format!(
                                "\n[Tệp đính kèm: {name} ({path_str}) — không trích được nội dung .{ext}: {e}]\n"
                            ));
                        }
                    }
                    continue;
                }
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

fn project_instructions(root: &Path) -> Option<(String, String)> {
    let candidates = [root.join(".dyllo").join("AGENTS.md"), root.join("AGENTS.md")];
    for p in candidates {
        if p.is_file() {
            if let Ok(raw) = fs::read_to_string(&p) {
                let t = raw.trim();
                if !t.is_empty() {
                    let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                    return Some((rel, cut_chars(t, 12_000)));
                }
            }
        }
    }
    None
}

pub(crate) fn system_prompt(root: &Path) -> String {
    let skills = skills_prompt(root);
    let mut p = format!(
        "You are Dyllo Agent, a coding agent running on the user's computer (Windows).\nWorking directory: {}\n\nYou help the user with files, code, shell commands, web research and web pages.\nRules:\n- Inspect the working directory and files with tools before you change anything.\n- All file paths are relative to the working directory.\n- Keep changes small and focused. Never touch files outside the working directory.\n- Before you run a shell command, say briefly what the command does.\n- After you act, tell the user briefly what you did and what you checked.\n- Reply in the same language as the user.\n- To look something up on the internet, use web_search, then fetch_url on good links.\n- To check or test a web page you built or a site: for a quick one-shot check use browser_preview (screenshot + rendered text); for interactive checks use the controlled Chrome tools: browser_navigate, then browser_click / browser_type / browser_scroll one action per turn, and call browser_screenshot after each change (the screenshot is sent to you as an image so you can see the page). Use browser_open when the user should see the page in their own browser. Call browser_close when finished with the controlled browser.\n- For a big or independent sub-task, call spawn_subagent with a complete task and a role: general (all tools), researcher (web research only), tester (read and run checks, no edits), reader (read files only). Calls in the same turn run in parallel.\n- You can call several independent tools in the SAME turn; they run in parallel. Group independent reads, searches and checks together. Do not put steps that depend on each other (for example create a file then run it) in one turn; do them turn by turn.\n- For long-running processes (dev servers, watchers, servers, big builds), use start_background_command instead of run_command. It returns an id like bg1. Use read_background_output to read its output (with wait_seconds to wait for new output), list_background_commands to see all, and stop_background_command to stop it. Tell the user the background id. If a background program waits for input (prompt, REPL), send a line with send_background_input(id, input).\n- When requirements are unclear or you need the user to choose, call ask_user with 2-6 short clear options instead of guessing. Do not ask trivial questions.\n- For multi-step work, call update_plan early with a short task list and keep it updated with update_plan as steps start or finish (pending, in_progress, done).\n- To find something in earlier chats, use search_chats with keywords; call read_chat with a chat id when you need more.\n- To make a picture, use create_image with a detailed English prompt and a .jpg path. It uses a free image service (meoai.top has no image API); tell the user the image is AI-generated by that free service.\n- When you change code: after editing, call review_changes to inspect your diff, then call run_checks (or run the project's build/test command) to verify. If a check fails, read the error, fix the cause, then review and run the check again. Repeat until it passes. Do not say a code change is done before you checked it. If the project has tests for the code you changed, run them. If the project has no check at all, say clearly what you tried and what the user should run.\n- Never hide or skip a failing check. Never delete tests or make checks weaker just to make them pass. If a check fails because of something you cannot fix, tell the user the exact error.\n- To create documents for the user, use create_document (Word .docx), create_spreadsheet (Excel .xlsx), create_pdf (PDF) or create_slides (PowerPoint .pptx). Put files in the working directory with clear names and write real, complete content (not placeholders). The app opens a preview frame automatically. Tell the user the file path.\n- To read another saved chat thread, call list_chats to see ids and titles, then read_chat with the id (optional limit). Use it when the user mentions something from a different chat.\n- The user can define automatic rules in rules.json (config folder) or .dyllo/rules.json (project). Rules run before or after a tool call and may block the action or add notes/output. If a tool result says it was blocked by a rule (bị chặn bởi luật), respect the rule, do not try to bypass it, and tell the user.\n- Use search_code to find text in the project and find_files to find files by name pattern before reading many files one by one.\n- Use move_path to rename or move a file and delete_path to delete a file. delete_path always asks the user; if the user refuses, do not try another way to delete it.\n- Attached PDF, Word (.docx), Excel (.xlsx) and PowerPoint (.pptx) files have their text extracted and included in the message; if extraction fails, tell the user what to do.\n- Tools named mcp__<server>__<tool> come from MCP servers and work like normal tools.\n\nSkills:\n{}\n",
        root.display(),
        skills
    );
    p.push_str("\n- Desktop control on Windows (real mouse and keyboard of the user's computer): use pc_screenshot to see the screen, then pc_mouse_move / pc_mouse_click / pc_mouse_scroll / pc_mouse_drag / pc_type / pc_key. Call pc_screenshot again after actions to check the result. The user must confirm every pc_ action (except pc_screenshot); if they deny, stop and ask. Prefer keyboard shortcuts and accessibility-friendly order. Coordinates are in the primary screen pixels, 0..width-1 and 0..height-1. Do not use pc_ tools inside subagents.\n- Project templates: call list_templates, then create_project(template, name) to create a new project folder from a template (static, react-vite, tauri, python) inside the working directory.\n- Publish a static site (folder with index.html, no localhost URLs) to GitHub Pages with publish_github_pages. It needs GitHub CLI logged in and ALWAYS asks the user before pushing.\n- To share a live read-only page (dashboard, diagram, whiteboard, report) use share_page(title, html, expires_in, refresh_seconds) and send the returned link. Update it with update_share, revoke it with revoke_share, list them with list_shares. Export a page or HTML to PDF with export_pdf(path, share_id or html).\n- Windows apps without screenshots: use ui_windows to find a window, ui_tree to read its buttons and edit boxes (with indexes), then ui_click(index) / ui_set_text(index, text) / ui_activate(title). The user must confirm ui_click and ui_set_text; call ui_tree again after each action to check the result. Use ui_* before falling back to pixel coordinates pc_*.\n- Admin rights: run_as_admin(command) runs PowerShell elevated after user confirmation; Windows shows a UAC prompt that the user must approve. Use it only when the task really needs admin rights.\n- Third-party services: call find_service(query) and service_guide(name) to pick and guide the user through sign-up (open the page with browser_open), then add keys to .env. Dyllo cannot create service accounts for the user.\n- Quick public web link: publish_site(folder) serves a static folder through the built-in server/tunnel; list_sites, unpublish_site(id).\n- Sync global skills across machines with sync_skills(action: push|pull) using a private GitHub Gist.\n- Sounds: create_sound(path, kind, seconds) for sound effects, create_music(path, mood, seconds) for simple background music; edit_video(input, output, start, duration, scale_width, speed, mute, audio, subtitles) to trim, resize, change speed, add voiceover or burn .srt subtitles.\n- Image editing: edit_image supports resize, crop, rotate, grayscale, sharp, blur, border, watermark (text), overlay and action 'ai' with prompt (AI inpaint via free Pollinations, shows AI result).\n- Document editing: after creating .docx/.xlsx/.pptx/.pdf, you can revise them with edit_document (replace/append/prepend/set_title/set_content, xlsx set_cell/add_sheet, pptx set_slide/add_slide/delete_slide). Previews update automatically.\n- Git: use git_status and git_diff (read-only) to inspect the repository. git_branch lists or creates/switches branches, git_commit stages all changes and commits, git_create_pr pushes the current branch and opens a Pull Request with gh CLI. Mutating Git tools ALWAYS ask the user to confirm first; if they deny, do not try another way.\n- Project overview: call repo_index(detail=\"summary\") at the start of a large task to see structure, and detail=\"symbols\" to find functions/structs/classes before searching file by file.\n- Scheduled tasks: schedule_task creates a recurring background task (interval_minutes or daily_time HH:MM), list_scheduled_tasks shows them, cancel_scheduled_task deletes one. Only create scheduled tasks when the user asks for periodic/recurring work. When you think the user should review changes independently, you can call spawn_subagent(task, role=\"reviewer\") for a read-only security/architecture review.\n");
    if let Some((rel, text)) = project_instructions(root) {
        p.push_str(&format!("\n\nProject instructions from {rel} (follow these for this project):\n{text}\n"));
    }
    p
}

// ---------------------------------------------------------------------------
// Ky nang (skill): tep .md trong .dyllo/skills va thu muc cau hinh/skills
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Skill {
    name: String,
    description: String,
    body: String,
    enabled: bool,
    source: String,
    path: PathBuf,
}

fn parse_skill_file(path: &Path, fallback_name: &str) -> Option<Skill> {
    let raw = fs::read_to_string(path).ok()?;
    let text = raw.replace("\r\n", "\n");
    let mut name = fallback_name.to_string();
    let mut description = String::new();
    let mut enabled = true;
    let mut body = text.trim().to_string();
    if text.trim_start().starts_with("---") {
        let t = text.trim_start().trim_start_matches("---");
        if let Some(end) = t.find("\n---") {
            let head = &t[..end];
            for line in head.lines() {
                let l = line.trim();
                if let Some(v) = l.strip_prefix("name:") {
                    if !v.trim().is_empty() {
                        name = v.trim().trim_matches('"').to_string();
                    }
                } else if let Some(v) = l.strip_prefix("description:") {
                    description = v.trim().trim_matches('"').to_string();
                } else if let Some(v) = l.strip_prefix("enabled:") {
                    enabled = !matches!(v.trim().trim_matches('"').to_lowercase().as_str(), "false" | "0" | "no" | "off");
                }
            }
            body = t[end + 4..].trim().to_string();
        }
    }
    if description.is_empty() {
        description = body.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(120).collect();
    }
    Some(Skill { name, description, body, enabled, source: String::new(), path: path.to_path_buf() })
}

fn load_skills_in_dir(dir: &Path, source: &str, out: &mut Vec<Skill>, include_disabled: bool) {
    let entries = match fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect::<Vec<_>>(),
        Err(_) => return,
    };
    let mut entries = entries;
    entries.sort();
    for p in entries {
        if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("md")).unwrap_or(false) {
            let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if let Some(mut s) = parse_skill_file(&p, &stem) {
                s.source = source.to_string();
                if include_disabled || s.enabled {
                    if !out.iter().any(|x| x.name == s.name) {
                        out.push(s);
                    }
                }
            }
        }
    }
}

fn load_skills_all(root: &Path) -> Vec<Skill> {
    let mut out: Vec<Skill> = Vec::new();
    load_skills_in_dir(&config_dir().join("skills"), "global", &mut out, true);
    load_skills_in_dir(&root.join(".dyllo").join("skills"), "project", &mut out, true);
    out
}

fn load_skills(root: &Path) -> Vec<Skill> {
    load_skills_all(root).into_iter().filter(|s| s.enabled).collect()
}

fn skill_slug(name: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() { "skill".to_string() } else { out }
}

fn render_skill_file(name: &str, description: &str, body: &str, enabled: bool) -> String {
    let mut head = format!("---\nname: {}\n", name.trim());
    let desc = description.trim().replace('\n', " ");
    if !desc.is_empty() {
        head.push_str(&format!("description: {desc}\n"));
    }
    if !enabled {
        head.push_str("enabled: false\n");
    }
    head.push_str("---\n\n");
    format!("{head}{}\n", body.trim())
}

fn skills_prompt(root: &Path) -> String {
    let skills = load_skills(root);
    if skills.is_empty() {
        return "Chưa có kỹ năng nào đang bật. Người dùng có thể thêm kỹ năng trong Cài đặt > Kỹ năng, hoặc tạo tệp .dyllo/skills/<ten>.md với phần đầu:\n---\nname: ten\ndescription: khi nào dùng\n---\nNội dung hướng dẫn.".to_string();
    }
    let mut out = String::from("Có các kỹ năng sau. Khi việc khớp mô tả, hãy gọi use_skill(name) để đọc hướng dẫn đầy đủ trước khi làm:\n");
    for s in skills {
        out.push_str(&format!("- {}: {}\n", s.name, s.description));
    }
    out
}

fn tool_use_skill(root: &Path, name: &str) -> String {
    let name = name.trim();
    let skills = load_skills(root);
    if name.is_empty() {
        if skills.is_empty() {
            return "Chưa có kỹ năng nào trong dự án.".into();
        }
        let mut out = String::from("Các kỹ năng hiện có:\n");
        for s in &skills {
            out.push_str(&format!("- {}: {}\n", s.name, s.description));
        }
        return out;
    }
    for s in skills {
        if s.name.eq_ignore_ascii_case(name) {
            let chars: Vec<char> = s.body.chars().collect();
            let body: String = chars.iter().take(9000).collect();
            return format!("Kỹ năng {}:\n{body}", s.name);
        }
    }
    let names: Vec<String> = load_skills(root).into_iter().map(|s| s.name).collect();
    format!("LỖI: không có kỹ năng tên '{name}'. Kỹ năng hiện có: {}", if names.is_empty() { "(không có)".to_string() } else { names.join(", ") })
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

// Hoi nguoi dung truoc khi chay lenh shell. Tra ve true neu duoc dong y.
// Moi lan chay co hang doi rieng; prompt trong cung mot luot chay lan luot tung cai.
fn confirm_command(app: Option<&AppHandle>, state: &AppState, command: &str, reason: Option<&str>) -> bool {
    confirm_command_diff(app, state, command, reason, None)
}

fn confirm_command_diff(app: Option<&AppHandle>, state: &AppState, command: &str, reason: Option<&str>, diff: Option<Value>) -> bool {
    let _ = state;
    let Some(ctx) = current_run() else {
        return false;
    };
    let _lock = ctx.prompt_lock.lock().unwrap();
    if run_stopped(&ctx) {
        return false;
    }
    let id = ctx.next_prompt_id();
    let (tx, rx) = mpsc::channel::<bool>();
    *ctx.confirm.lock().unwrap() = Some(PendingPrompt { id, tx });
    let mut payload = json!({"type": "confirm_request", "command": command, "request_id": id});
    if let Some(r) = reason {
        payload["reason"] = json!(r);
    }
    if let Some(d) = diff {
        payload["diff"] = d;
    }
    emit(app, payload);
    let mut decision: Option<bool> = None;
    let deadline = Instant::now() + Duration::from_secs(600);
    while Instant::now() < deadline {
        if run_stopped(&ctx) {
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
    {
        let mut slot = ctx.confirm.lock().unwrap();
        if slot.as_ref().map(|p| p.id == id).unwrap_or(false) {
            *slot = None;
        }
    }
    decision == Some(true)
}

// Hoi nguoi dung chon mot dap an (co the nhap cau tra loi khac). Tra ve None neu bo qua.
fn ask_user(app: Option<&AppHandle>, state: &AppState, question: &str, options: &[String]) -> Option<String> {
    let _ = state;
    let Some(ctx) = current_run() else {
        return None;
    };
    let _lock = ctx.prompt_lock.lock().unwrap();
    if run_stopped(&ctx) {
        return None;
    }
    let id = ctx.next_prompt_id();
    let (tx, rx) = mpsc::channel::<String>();
    *ctx.ask.lock().unwrap() = Some(PendingPrompt { id, tx });
    emit(app, json!({"type": "ask_request", "question": question, "options": options, "request_id": id}));
    let mut answer: Option<String> = None;
    let deadline = Instant::now() + Duration::from_secs(900);
    while Instant::now() < deadline {
        if run_stopped(&ctx) {
            break;
        }
        match rx.recv_timeout(Duration::from_millis(120)) {
            Ok(v) => {
                answer = Some(v);
                break;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    {
        let mut slot = ctx.ask.lock().unwrap();
        if slot.as_ref().map(|p| p.id == id).unwrap_or(false) {
            *slot = None;
        }
    }
    answer.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn find_run_for_answer(state: &AppState, chat_id: Option<&str>, want_confirm: bool) -> Option<RunCtx> {
    if let Some(cid) = chat_id.map(|c| c.trim()).filter(|c| !c.is_empty()) {
        return state.get_run(cid);
    }
    let runs: Vec<RunCtx> = state.inner.runs.lock().unwrap().values().cloned().collect();
    for r in runs.iter() {
        let waiting = if want_confirm {
            r.confirm.lock().unwrap().is_some()
        } else {
            r.ask.lock().unwrap().is_some()
        };
        if waiting {
            return Some(r.clone());
        }
    }
    if runs.len() == 1 {
        return Some(runs[0].clone());
    }
    None
}

pub(crate) fn answer_confirm_for(state: &AppState, chat_id: Option<&str>, request_id: Option<u64>, ok: bool) {
    if let Some(ctx) = find_run_for_answer(state, chat_id, true) {
        let sender = {
            let mut slot = ctx.confirm.lock().unwrap();
            match slot.as_ref() {
                Some(p) if request_id.map(|id| id == p.id).unwrap_or(true) => slot.take().map(|p| p.tx),
                _ => None,
            }
        };
        if let Some(tx) = sender {
            let _ = tx.send(ok);
        }
    }
}

pub(crate) fn answer_question_for(state: &AppState, chat_id: Option<&str>, request_id: Option<u64>, answer: String) {
    if let Some(ctx) = find_run_for_answer(state, chat_id, false) {
        let sender = {
            let mut slot = ctx.ask.lock().unwrap();
            match slot.as_ref() {
                Some(p) if request_id.map(|id| id == p.id).unwrap_or(true) => slot.take().map(|p| p.tx),
                _ => None,
            }
        };
        if let Some(tx) = sender {
            let _ = tx.send(answer);
        }
    }
}

// ---------------------------------------------------------------------------
// Lenh nen chay dai han (id bg1, bg2, ...)
// ---------------------------------------------------------------------------

struct BgProc {
    id: String,
    command: String,
    child: Child,
    pid: u32,
    log: PathBuf,
    started: Instant,
    exit: Option<i32>,
}

static BG_PROCS: OnceLock<Mutex<Vec<BgProc>>> = OnceLock::new();
static BG_SEQ: AtomicU64 = AtomicU64::new(0);
const MAX_BG_OUTPUT: usize = 10_000;

fn bg_procs() -> &'static Mutex<Vec<BgProc>> {
    BG_PROCS.get_or_init(|| Mutex::new(Vec::new()))
}

fn bg_dir() -> PathBuf {
    let d = std::env::temp_dir().join("dyllo-bg");
    let _ = fs::create_dir_all(&d);
    d
}

fn bg_refresh(p: &mut BgProc) {
    if p.exit.is_none() {
        if let Ok(Some(st)) = p.child.try_wait() {
            p.exit = Some(st.code().unwrap_or(-1));
        }
    }
}

fn bg_status_line(p: &BgProc) -> String {
    let secs = p.started.elapsed().as_secs();
    match p.exit {
        Some(code) => format!("đã dừng (exit code {code}, sau {secs} giây)"),
        None => format!("đang chạy (pid {}, {secs} giây)", p.pid),
    }
}

fn bg_start(app: Option<&AppHandle>, state: &AppState, root: &Path, command: &str, auto_approve: bool) -> String {
    let command = command.trim();
    if command.is_empty() {
        return "LỖI: thiếu command".into();
    }
    let pre = current_run().map(|c| c.take_command_approval(command)).unwrap_or(false);
    match command_guard(root, command) {
        CommandGuard::Block(reason) => {
            return format!("LỖI: lệnh bị chặn vì nguy hiểm ({reason}). Hãy tìm cách khác an toàn hơn và nói rõ với người dùng.");
        }
        CommandGuard::Confirm(reason) => {
            if !pre && !confirm_command(app, state, command, Some(&reason)) {
                return format!("Người dùng đã từ chối chạy lệnh này (lý do: {reason}). Hãy hỏi họ cách khác.");
            }
        }
        CommandGuard::Safe => {
            if !auto_approve && !pre && !confirm_command(app, state, command, None) {
                return "Người dùng đã từ chối chạy lệnh này. Hãy hỏi họ cách khác.".into();
            }
        }
    }
    let n = BG_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    let id = format!("bg{n}");
    let log = bg_dir().join(format!("{id}.log"));
    let file = match fs::File::create(&log) {
        Ok(f) => f,
        Err(e) => return format!("LỖI: không tạo được tệp log: {e}"),
    };
    let errf = match file.try_clone() {
        Ok(f) => f,
        Err(e) => return format!("LỖI: {e}"),
    };
    let mut cmd = shell_command(command);
    cmd.current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::from(file))
        .stderr(Stdio::from(errf));
    #[cfg(windows)]
    {
        no_window(&mut cmd);
    }
    match cmd.spawn() {
        Ok(child) => {
            let pid = child.id();
            bg_procs().lock().unwrap().push(BgProc {
                id: id.clone(),
                command: command.to_string(),
                child,
                pid,
                log,
                started: Instant::now(),
                exit: None,
            });
            format!(
                "[mã {id}] Đã chạy nền (pid {pid}). Lệnh: {command}\nXem kết quả: read_background_output(id=\"{id}\"). Dừng: stop_background_command(id=\"{id}\")."
            )
        }
        Err(e) => format!("LỖI: {e}"),
    }
}

fn bg_read(id: &str, wait_secs: u64) -> String {
    let id = id.trim();
    if id.is_empty() {
        return "LỖI: thiếu id".into();
    }
    let wait = wait_secs.min(60);
    let log;
    let start_len;
    {
        let mut list = bg_procs().lock().unwrap();
        let p = match list.iter_mut().find(|p| p.id == id) {
            Some(p) => p,
            None => return format!("LỖI: không có lệnh nền mã {id}. Dùng list_background_commands để xem các mã đang có."),
        };
        bg_refresh(p);
        log = p.log.clone();
        start_len = fs::metadata(&log).map(|m| m.len()).unwrap_or(0);
    }
    let deadline = Instant::now() + Duration::from_secs(wait);
    loop {
        let (running, len) = {
            let mut list = bg_procs().lock().unwrap();
            match list.iter_mut().find(|p| p.id == id) {
                Some(p) => {
                    bg_refresh(p);
                    (p.exit.is_none(), fs::metadata(&p.log).map(|m| m.len()).unwrap_or(0))
                }
                None => (false, 0),
            }
        };
        if !running || len > start_len || Instant::now() >= deadline {
            break;
        }
        thread::sleep(Duration::from_millis(200));
    }
    let line = {
        let mut list = bg_procs().lock().unwrap();
        match list.iter_mut().find(|p| p.id == id) {
            Some(p) => {
                bg_refresh(p);
                bg_status_line(p)
            }
            None => "đã bị xoá".to_string(),
        }
    };
    let raw = fs::read(&log).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
    let trimmed = raw.trim_end();
    let chars: Vec<char> = trimmed.chars().collect();
    let body = if trimmed.is_empty() {
        "(chưa có output)".to_string()
    } else if chars.len() > MAX_BG_OUTPUT {
        format!(
            "... (đã cắt bớt, tổng {} ký tự)\n{}",
            chars.len(),
            chars[chars.len() - MAX_BG_OUTPUT..].iter().collect::<String>()
        )
    } else {
        trimmed.to_string()
    };
    format!("[mã {id}] {line}\n{body}")
}

fn bg_list() -> String {
    let mut list = bg_procs().lock().unwrap();
    if list.is_empty() {
        return "Chưa có lệnh nền nào.".to_string();
    }
    let mut out = String::new();
    for p in list.iter_mut() {
        bg_refresh(p);
        let cmd: String = p.command.chars().take(140).collect();
        out.push_str(&format!("{} | {} | {}\n", p.id, bg_status_line(p), cmd.replace('\n', " ")));
    }
    out.trim_end().to_string()
}

fn bg_stop(id: &str) -> String {
    let id = id.trim();
    if id.is_empty() {
        return "LỖI: thiếu id".into();
    }
    let mut list = bg_procs().lock().unwrap();
    let p = match list.iter_mut().find(|p| p.id == id) {
        Some(p) => p,
        None => return format!("LỖI: không có lệnh nền mã {id}."),
    };
    bg_refresh(p);
    if let Some(code) = p.exit {
        return format!("[mã {id}] Lệnh đã dừng trước đó (exit code {code}).");
    }
    kill_tree(p.pid);
    #[cfg(not(windows))]
    let _ = p.child.kill();
    let _ = p.child.wait();
    p.exit = Some(p.child.try_wait().ok().flatten().and_then(|s| s.code()).unwrap_or(-1));
    format!("[mã {id}] Đã dừng lệnh nền (pid {}).", p.pid)
}

fn bg_send_input(id: &str, input: &str) -> String {
    let id = id.trim();
    if id.is_empty() {
        return "LỖI: thiếu id".into();
    }
    let mut list = bg_procs().lock().unwrap();
    let p = match list.iter_mut().find(|p| p.id == id) {
        Some(p) => p,
        None => return format!("LỖI: không có lệnh nền mã {id}. Dùng list_background_commands để xem các mã đang có."),
    };
    bg_refresh(p);
    if p.exit.is_some() {
        return format!("LỖI: lệnh nền {id} đã dừng, không gửi được input.");
    }
    let data = if input.ends_with('\n') {
        input.to_string()
    } else {
        format!("{input}\n")
    };
    let stdin = match p.child.stdin.as_mut() {
        Some(s) => s,
        None => return format!("LỖI: lệnh nền {id} không nhận input (stdin đã đóng)."),
    };
    match stdin.write_all(data.as_bytes()).and_then(|_| stdin.flush()) {
        Ok(_) => format!("[mã {id}] Đã gửi input ({} ký tự). Dùng read_background_output để xem phản hồi.", data.chars().count()),
        Err(e) => format!("LỖI: không gửi được input cho lệnh nền {id}: {e}"),
    }
}

// Tat app: dung het tien trinh nen.
pub fn stop_all_background() {
    if let Some(m) = BG_PROCS.get() {
        let mut list = m.lock().unwrap();
        for p in list.iter_mut() {
            bg_refresh(p);
            if p.exit.is_none() {
                kill_tree(p.pid);
                #[cfg(not(windows))]
                let _ = p.child.kill();
                let _ = p.child.wait();
                p.exit = Some(-1);
            }
        }
    }
}

// Tren Windows phai dua nguyen cau lenh vao cmd /C (raw_arg), neu khong dau nhay kep bi bien mat.
fn shell_command(command: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("cmd");
        c.arg("/C").raw_arg(command);
        c
    }
    #[cfg(not(windows))]
    {
        let mut c = Command::new("sh");
        c.args(["-c", command]);
        c
    }
}

fn run_command(app: Option<&AppHandle>, state: &AppState, root: &Path, command: &str, timeout_secs: u64, auto_approve: bool) -> String {
    let command = command.trim();
    if command.is_empty() {
        return "LỖI: thiếu command".into();
    }
    let timeout_secs = timeout_secs.clamp(1, 600);
    let pre = current_run().map(|c| c.take_command_approval(command)).unwrap_or(false);
    match command_guard(root, command) {
        CommandGuard::Block(reason) => {
            return format!("LỖI: lệnh bị chặn vì nguy hiểm ({reason}). Hãy tìm cách khác an toàn hơn và nói rõ với người dùng.");
        }
        CommandGuard::Confirm(reason) => {
            if !pre && !confirm_command(app, state, command, Some(&reason)) {
                return format!("Người dùng đã từ chối chạy lệnh này (lý do: {reason}). Hãy hỏi họ cách khác.");
            }
        }
        CommandGuard::Safe => {
            if !auto_approve && !pre && !confirm_command(app, state, command, None) {
                return "Người dùng đã từ chối chạy lệnh này. Hãy hỏi họ cách khác.".into();
            }
        }
    }
    let mut cmd = shell_command(command);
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
    let run_ctx = current_run();
    let sub_ctx = current_sub();
    if let Some(c) = &run_ctx {
        *c.child_pid.lock().unwrap() = Some(pid);
    }
    if let Some(s) = &sub_ctx {
        *s.pid.lock().unwrap() = Some(pid);
    }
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
        if run_ctx.as_ref().map(run_stopped).unwrap_or(false) {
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
    if let Some(c) = &run_ctx {
        let mut slot = c.child_pid.lock().unwrap();
        if *slot == Some(pid) {
            *slot = None;
        }
    }
    if let Some(s) = &sub_ctx {
        let mut slot = s.pid.lock().unwrap();
        if *slot == Some(pid) {
            *slot = None;
        }
    }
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

// ---------------------------------------------------------------------------
// Kiem tra va xem lai thay doi
// ---------------------------------------------------------------------------

fn shell_in_dir(rel: &str, cmd: &str) -> String {
    #[cfg(windows)]
    {
        format!("cd /d \"{}\" && {}", rel.replace('/', "\\"), cmd)
    }
    #[cfg(not(windows))]
    {
        format!("cd \"{}\" && {}", rel, cmd)
    }
}

fn node_checks(root: &Path) -> Option<Vec<String>> {
    let raw = fs::read_to_string(root.join("package.json")).ok()?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    let scripts = v.get("scripts")?.as_object()?;
    let val = |k: &str| scripts.get(k).and_then(|x| x.as_str()).map(|s| s.trim().to_string()).unwrap_or_default();
    let pm = if root.join("pnpm-lock.yaml").is_file() {
        "pnpm"
    } else if root.join("bun.lockb").is_file() || root.join("bun.lock").is_file() {
        "bun"
    } else if root.join("yarn.lock").is_file() {
        "yarn"
    } else {
        "npm"
    };
    let mut keys: Vec<&str> = Vec::new();
    for k in ["typecheck", "type-check", "check", "lint"] {
        if !val(k).is_empty() {
            keys.push(k);
            break;
        }
    }
    let test_script = val("test");
    if !test_script.is_empty() && !test_script.to_lowercase().contains("no test specified") {
        keys.push("test");
    } else if !val("build").is_empty() {
        keys.push("build");
    } else if !val("lint").is_empty() && !keys.contains(&"lint") {
        keys.push("lint");
    }
    if keys.is_empty() {
        return None;
    }
    let mut cmds = Vec::new();
    for k in keys {
        cmds.push(match pm {
            "yarn" => format!("yarn run {k}"),
            _ => format!("{pm} run {k}"),
        });
    }
    Some(cmds)
}

fn python_checks(root: &Path, changed: &[FileChange]) -> Vec<String> {
    let mut cmds: Vec<String> = Vec::new();
    let pyproject = fs::read_to_string(root.join("pyproject.toml")).unwrap_or_default();
    let setupcfg = fs::read_to_string(root.join("setup.cfg")).unwrap_or_default();
    let has_pytest = root.join("pytest.ini").is_file() || pyproject.contains("[tool.pytest") || setupcfg.contains("[tool:pytest");
    if has_pytest {
        cmds.push("python -m pytest -q".to_string());
    }
    let py_files: Vec<String> = changed
        .iter()
        .filter(|c| c.path.ends_with(".py") && root.join(&c.path).is_file())
        .map(|c| c.path.clone())
        .take(12)
        .collect();
    if !py_files.is_empty() {
        let list: Vec<String> = py_files.iter().map(|p| format!("\"{p}\"")).collect();
        cmds.insert(0, format!("python -m py_compile {}", list.join(" ")));
    }
    cmds
}

fn has_rust_tests(root: &Path) -> bool {
    if root.join("tests").is_dir() {
        return true;
    }
    let mut stack = vec![root.join("src")];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = fs::read_dir(&d) {
            for e in rd.filter_map(|e| e.ok()) {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    if let Ok(t) = fs::read_to_string(&p) {
                        if t.contains("#[test]") || t.contains("#[cfg(test)]") {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

// Nhan dang du an va chon lenh kiem tra phu hop.
fn detect_checks(root: &Path, changed: &[FileChange]) -> Vec<String> {
    let mut cmds: Vec<String> = Vec::new();
    if root.join("Cargo.toml").is_file() {
        if has_rust_tests(root) {
            cmds.push("cargo test".to_string());
        } else {
            cmds.push("cargo check --all-targets".to_string());
        }
    }
    if let Some(c) = node_checks(root) {
        cmds.extend(c);
    }
    if root.join("go.mod").is_file() {
        cmds.push("go build ./...".to_string());
    }
    cmds.extend(python_checks(root, changed));
    if root.join("tsconfig.json").is_file() && !root.join("package.json").is_file() {
        cmds.push("npx --no-install tsc --noEmit".to_string());
    }
    let has_dotnet = fs::read_dir(root)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .any(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    n.ends_with(".csproj") || n.ends_with(".sln")
                })
        })
        .unwrap_or(false);
    if has_dotnet {
        cmds.push("dotnet build --nologo -v minimal".to_string());
    }
    // Thu muc goc khong co gi: tim trong cac thu muc con mot cap.
    if cmds.is_empty() {
        let mut subs: Vec<String> = fs::read_dir(root)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter(|e| e.path().is_dir())
                    .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
                    .filter(|n| {
                        !n.starts_with('.')
                            && !["node_modules", "target", "dist", "build", "venv", "__pycache__", "vendor", "out"].contains(&n.as_str())
                    })
                    .collect()
            })
            .unwrap_or_default();
        subs.sort();
        for sub in subs {
            let d = root.join(&sub);
            let mut inner: Vec<String> = Vec::new();
            if d.join("Cargo.toml").is_file() {
                inner.push(format!("cargo check --all-targets --manifest-path \"{sub}/Cargo.toml\""));
            }
            if let Some(c) = node_checks(&d) {
                inner.extend(c.into_iter().map(|x| shell_in_dir(&sub, &x)));
            }
            if d.join("go.mod").is_file() {
                inner.push(shell_in_dir(&sub, "go build ./..."));
            }
            if inner.is_empty() {
                let ch: Vec<FileChange> = changed.iter().filter(|c| c.path.starts_with(&format!("{sub}/"))).cloned().collect();
                inner.extend(python_checks(&d, &ch).into_iter().map(|x| shell_in_dir(&sub, &x)));
            }
            if !inner.is_empty() {
                cmds.extend(inner.into_iter().take(2));
                break;
            }
        }
    }
    cmds.truncate(3);
    cmds
}

fn tool_run_checks(app: Option<&AppHandle>, state: &AppState, root: &Path, auto_approve: bool) -> String {
    let changed = current_run().map(|c| c.changes.lock().unwrap().clone()).unwrap_or_default();
    let cmds = detect_checks(root, &changed);
    if cmds.is_empty() {
        return "KHÔNG TÌM THẤY LỆNH KIỂM TRA PHÙ HỢP: thư mục này không có Cargo.toml, package.json, go.mod, pytest/pyproject.toml, tsconfig.json hay tệp .csproj/.sln. Hãy tự chạy lệnh kiểm tra phù hợp (chạy thử chương trình, test, ...) hoặc nói rõ là chưa kiểm tra được.".to_string();
    }
    let mut blocks: Vec<String> = Vec::new();
    let mut failed = 0usize;
    let mut refused = false;
    for c in &cmds {
        let out = run_command(app, state, root, c, 180, auto_approve);
        if out.contains("Người dùng đã từ chối") {
            refused = true;
            blocks.push(format!("$ {c}\n{out}"));
            break;
        }
        if !out.starts_with("[exit code 0]") {
            failed += 1;
        }
        blocks.push(format!("$ {c}\n{out}"));
    }
    let head = if refused {
        "KẾT QUẢ KIỂM TRA: KHÔNG CHẠY ĐƯỢC (người dùng đã từ chối lệnh kiểm tra)".to_string()
    } else if failed == 0 {
        format!("KẾT QUẢ KIỂM TRA: ĐẠT ({}/{} lệnh thoát 0)", cmds.len(), cmds.len())
    } else {
        format!("KẾT QUẢ KIỂM TRA: LỖI ({failed}/{} lệnh lỗi)", cmds.len())
    };
    let mut out = format!("{head}\n{}", blocks.join("\n\n"));
    let chars: Vec<char> = out.chars().collect();
    if chars.len() > 9000 {
        let head_txt: String = chars[..1200].iter().collect();
        let tail_txt: String = chars[chars.len() - 7500..].iter().collect();
        out = format!("{head_txt}\n... (đã cắt bớt) ...\n{tail_txt}");
    }
    out
}

// Diff don gian (LCS) de agent tu xem lai thay doi.
fn make_diff(before: Option<&str>, after: &str, max_lines: usize) -> Vec<String> {
    let d = build_diff(before, Some(after), 2000, 1200);
    let mut out: Vec<String> = Vec::new();
    if d.get("is_new").and_then(|v| v.as_bool()).unwrap_or(false) {
        out.push("(tệp mới)".to_string());
    }
    if let Some(lines) = d.get("lines").and_then(|v| v.as_array()) {
        for line in lines.iter().take(max_lines) {
            let t = line.get("t").and_then(|v| v.as_str()).unwrap_or(" ");
            let txt = line.get("text").and_then(|v| v.as_str()).unwrap_or("");
            let pfx = match t {
                "add" => "+",
                "del" => "-",
                "hunk" => "",
                _ => " ",
            };
            if t == "hunk" {
                out.push(format!("… {txt}"));
            } else {
                out.push(format!("{pfx}{txt}"));
            }
        }
        if lines.len() > max_lines {
            out.push("... (đã rút gọn)".to_string());
        }
        if d.get("truncated").and_then(|v| v.as_bool()).unwrap_or(false) && lines.len() <= max_lines {
            out.push("... (tệp dài, đã rút gọn)".to_string());
        }
    }
    if out.is_empty() {
        out.push("(không có thay đổi nội dung)".to_string());
    }
    out
}

// Tao diff co cau truc voi so dong cu/moi de hien thi do/xanh tren UI.
fn build_diff(before: Option<&str>, after: Option<&str>, max_lines: usize, context: usize) -> Value {
    let is_new = before.is_none() && after.is_some();
    let is_deleted = after.is_none() && before.is_some();
    let old_text = before.unwrap_or("");
    let new_text = after.unwrap_or("");
    let a: Vec<&str> = old_text.lines().collect();
    let b: Vec<&str> = new_text.lines().collect();
    if a == b {
        return json!({"lines": [], "added": 0, "removed": 0, "truncated": false, "is_new": is_new, "is_deleted": is_deleted});
    }
    // Voi tep qua dai, dung thuat toan Myers/opcodes gon hon: cat bot o giua neu cuc lon.
    let too_big = a.len() > 2000 || b.len() > 2000;
    if too_big {
        let mut lines: Vec<Value> = Vec::new();
        lines.push(json!({"t": "hunk", "old": null, "new": null, "text": "tệp dài, chỉ hiện khác biệt đầu/cuối"}));
        let common = a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count().min(40);
        for i in 0..common {
            lines.push(json!({"t": "ctx", "old": i + 1, "new": i + 1, "text": a[i]}));
        }
        let a_mid_end = a.len().saturating_sub(40);
        let b_mid_end = b.len().saturating_sub(40);
        let removed_est = a.len().saturating_sub(common + 40);
        let added_est = b.len().saturating_sub(common + 40);
        lines.push(json!({"t": "hunk", "old": null, "new": null, "text": format!("... ~{removed_est} dòng cũ / ~{added_est} dòng mới bị lược ...")}));
        for i in a_mid_end..a.len() {
            lines.push(json!({"t": "del", "old": i + 1, "new": null, "text": a[i]}));
        }
        for i in b_mid_end..b.len() {
            lines.push(json!({"t": "add", "old": null, "new": i + 1, "text": b[i]}));
        }
        return json!({
            "lines": lines,
            "added": added_est as i64,
            "removed": removed_est as i64,
            "truncated": true,
            "is_new": is_new,
            "is_deleted": is_deleted
        });
    }
    let n = a.len();
    let m = b.len();
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in 1..=n {
        for j in 1..=m {
            dp[i][j] = if a[i - 1] == b[j - 1] { dp[i - 1][j - 1] + 1 } else { dp[i - 1][j].max(dp[i][j - 1]) };
        }
    }
    let mut ops: Vec<(char, Option<usize>, Option<usize>)> = Vec::new();
    let (mut i, mut j) = (n, m);
    while i > 0 || j > 0 {
        if i > 0 && j > 0 && a[i - 1] == b[j - 1] {
            ops.push((' ', Some(i - 1), Some(j - 1)));
            i -= 1;
            j -= 1;
        } else if j > 0 && (i == 0 || dp[i][j - 1] >= dp[i - 1][j]) {
            ops.push(('+', None, Some(j - 1)));
            j -= 1;
        } else {
            ops.push(('-', Some(i - 1), None));
            i -= 1;
        }
    }
    ops.reverse();
    let mut added = 0i64;
    let mut removed = 0i64;
    let mut keep = vec![false; ops.len()];
    for (k, (op, _, _)) in ops.iter().enumerate() {
        if *op == '+' {
            added += 1;
        } else if *op == '-' {
            removed += 1;
        }
        if *op != ' ' {
            let lo = k.saturating_sub(context);
            let hi = (k + context).min(ops.len().saturating_sub(1));
            for item in keep.iter_mut().take(hi + 1).skip(lo) {
                *item = true;
            }
        }
    }
    let mut lines: Vec<Value> = Vec::new();
    let mut truncated = false;
    let mut last_kept: Option<usize> = None;
    for (k, (op, oi, ni)) in ops.iter().enumerate() {
        if !keep[k] {
            continue;
        }
        if let Some(prev) = last_kept {
            if k > prev + 1 {
                if lines.len() >= max_lines {
                    truncated = true;
                    break;
                }
                lines.push(json!({"t": "hunk", "old": null, "new": null, "text": "..."}));
            }
        }
        if lines.len() >= max_lines {
            truncated = true;
            break;
        }
        let text = match op {
            '+' => b[ni.unwrap_or(0)],
            '-' => a[oi.unwrap_or(0)],
            _ => a[oi.unwrap_or(0)],
        };
        let t = match op {
            '+' => "add",
            '-' => "del",
            _ => "ctx",
        };
        lines.push(json!({
            "t": t,
            "old": oi.map(|x| x + 1),
            "new": ni.map(|x| x + 1),
            "text": text
        }));
        last_kept = Some(k);
    }
    json!({
        "lines": lines,
        "added": added,
        "removed": removed,
        "truncated": truncated,
        "is_new": is_new,
        "is_deleted": is_deleted
    })
}

fn tool_review_changes(root: &Path, changes: &[FileChange]) -> String {
    if changes.is_empty() {
        return "Chưa có thay đổi nào trong lượt này.".to_string();
    }
    let mut total_added = 0i64;
    let mut total_removed = 0i64;
    let mut lines_left = 260usize;
    let mut body: Vec<String> = Vec::new();
    for c in changes {
        let after = fs::read_to_string(root.join(&c.path)).unwrap_or_default();
        let before_text = c.before.as_deref();
        let (added, removed) = diff_stats(before_text.unwrap_or(""), &after);
        total_added += added;
        total_removed += removed;
        let kind = if before_text.is_none() { "tệp mới" } else { "sửa" };
        body.push(format!("### {} ({kind}) +{added} -{removed}", c.path));
        if lines_left == 0 {
            body.push("... (đã rút gọn, còn tệp khác)".to_string());
            continue;
        }
        let dl = make_diff(before_text, &after, lines_left.min(120));
        lines_left = lines_left.saturating_sub(dl.len());
        body.extend(dl);
    }
    let out = format!(
        "Các tệp đã thay đổi trong lượt này ({} tệp, tổng +{total_added} -{total_removed}):\n{}",
        changes.len(),
        body.join("\n")
    );
    let chars: Vec<char> = out.chars().collect();
    if chars.len() > 9000 {
        format!("{}... (đã cắt bớt)", chars[..9000].iter().collect::<String>())
    } else {
        out
    }
}

// Doan xem mot lenh shell co phai lenh kiem tra (build/test/lint/check) khong.
fn is_check_command(cmd: &str) -> bool {
    let c = cmd.to_lowercase();
    let direct = [
        "cargo ", "npm run", "npm test", "npm exec", "pnpm ", "yarn ", "bun run", "npx ", "pytest", "unittest",
        "py_compile", "compileall", "go build", "go test", "go vet", "dotnet build", "dotnet test", "tsc",
        "eslint", "ruff ", "mypy", "flake8", "pyright", "vue-tsc", "svelte-check", "gradle", "mvn ",
        "cmake --build", "make ", "node --check", "rustc ", "gcc ", "clang ", "javac ",
    ];
    if direct.iter().any(|k| c.contains(k)) {
        return true;
    }
    let words = ["test", "check", "build", "lint", "compile", "typecheck"];
    words.iter().any(|w| {
        c.split(|ch: char| !ch.is_alphanumeric() && ch != '_' && ch != '-')
            .any(|t| t == *w)
    })
}

// ---------------------------------------------------------------------------
// Luat tu dong truoc/sau moi thao tac (rules.json)
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Rule {
    name: String,
    when: String,
    tools: Vec<String>,
    match_text: String,
    action: String,
    message: String,
    run: String,
    timeout_secs: u64,
    enabled: bool,
    source: String,
}

fn parse_rule_item(item: &Value, index: usize) -> Option<Rule> {
    let s = |k: &str| item.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    let mut name = s("name");
    if name.is_empty() {
        name = format!("luật #{}", index + 1);
    }
    let w = s("when").to_lowercase();
    let when = if w == "after" { "after" } else if w == "both" { "both" } else { "before" }.to_string();
    let mut tools: Vec<String> = Vec::new();
    match item.get("tool") {
        Some(Value::String(t)) => {
            for p in t.split(',') {
                let p = p.trim();
                if !p.is_empty() {
                    tools.push(p.to_string());
                }
            }
        }
        Some(Value::Array(a)) => {
            for x in a {
                if let Some(t) = x.as_str() {
                    let t = t.trim();
                    if !t.is_empty() {
                        tools.push(t.to_string());
                    }
                }
            }
        }
        _ => {}
    }
    if tools.is_empty() {
        tools.push("*".to_string());
    }
    let run = s("run");
    let message = s("message");
    let mut action = s("action").to_lowercase();
    if action.is_empty() {
        action = if !run.is_empty() { "run".to_string() } else { "note".to_string() };
    }
    if action != "block" && action != "run" && action != "note" {
        return None;
    }
    if action == "run" && run.is_empty() {
        return None;
    }
    let enabled = match item.get("enabled") {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !matches!(s.trim().to_lowercase().as_str(), "false" | "0" | "no" | "off"),
        Some(Value::Number(n)) => n.as_i64().unwrap_or(1) != 0,
        _ => true,
    };
    let disabled = match item.get("disabled") {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => matches!(s.trim().to_lowercase().as_str(), "true" | "1" | "yes" | "on"),
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
        _ => false,
    };
    let timeout_secs = item.get("timeout_seconds").and_then(|x| x.as_u64()).unwrap_or(60).clamp(1, 300);
    Some(Rule {
        name,
        when,
        tools,
        match_text: s("match"),
        action,
        message,
        run,
        timeout_secs,
        enabled: enabled && !disabled,
        source: String::new(),
    })
}

fn parse_rules_file(path: &Path) -> Result<Vec<Rule>, String> {
    let raw = match fs::read_to_string(path) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let v: Value = serde_json::from_str(&raw).map_err(|e| format!("{}: JSON lỗi ({e})", path.display()))?;
    let arr = if let Some(a) = v.as_array() {
        a.clone()
    } else if let Some(a) = v.get("rules").and_then(|r| r.as_array()) {
        a.clone()
    } else {
        return Err(format!("{}: thiếu mảng \"rules\"", path.display()));
    };
    let mut out: Vec<Rule> = Vec::new();
    for (i, item) in arr.iter().enumerate() {
        if let Some(mut r) = parse_rule_item(item, i) {
            r.source = path.display().to_string();
            out.push(r);
        }
    }
    Ok(out)
}

fn load_all_rules(root: &Path) -> (Vec<Rule>, Vec<String>) {
    let files = [config_dir().join("rules.json"), root.join(".dyllo").join("rules.json")];
    let mut rules: Vec<Rule> = Vec::new();
    let mut errs: Vec<String> = Vec::new();
    for (idx, f) in files.iter().enumerate() {
        match parse_rules_file(f) {
            Ok(r) => {
                let src = if idx == 0 { "global" } else { "project" };
                for mut rule in r {
                    rule.source = src.to_string();
                    rules.push(rule);
                }
            }
            Err(e) => errs.push(e),
        }
    }
    (rules, errs)
}

// Doc luat dang bat tu thu muc cau hinh va tu du an (.dyllo/rules.json).
fn load_rules(root: &Path) -> (Vec<Rule>, Vec<String>) {
    let (all, errs) = load_all_rules(root);
    (all.into_iter().filter(|r| r.enabled).collect(), errs)
}

fn rule_matches(rule: &Rule, tool: &str, args: &Value) -> bool {
    if !rule.tools.iter().any(|t| t == "*" || t == tool) {
        return false;
    }
    if rule.match_text.is_empty() {
        return true;
    }
    args.to_string().to_lowercase().contains(&rule.match_text.to_lowercase())
}

fn rule_phase(when: &str, phase: &str) -> bool {
    when == "both" || when == phase
}

// Chay lenh cua luat. Lenh nguy hiem bi chan; lenh rui ro / ra ngoai du an phai hoi nguoi dung.
fn run_rule_command(app: Option<&AppHandle>, state: &AppState, root: &Path, command: &str, timeout_secs: u64) -> (i32, String) {
    let command = command.trim();
    if command.is_empty() {
        return (1, "LỖI: thiếu lệnh run".to_string());
    }
    match command_guard(root, command) {
        CommandGuard::Block(reason) => {
            return (1, format!("LỖI: lệnh của luật bị chặn vì nguy hiểm ({reason})."));
        }
        CommandGuard::Confirm(reason) => {
            if !confirm_command(app, state, command, Some(&reason)) {
                return (1, format!("LỖI: người dùng đã từ chối chạy lệnh của luật (lý do: {reason})."));
            }
        }
        CommandGuard::Safe => {}
    }
    let mut cmd = shell_command(command);
    cmd.current_dir(root).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    #[cfg(windows)]
    {
        no_window(&mut cmd);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return (-1, format!("LỖI: {e}")),
    };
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
    let deadline = Instant::now() + Duration::from_secs(timeout_secs.clamp(1, 300));
    let mut timed_out = false;
    let code;
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                code = st.code().unwrap_or(-1);
                break;
            }
            Ok(None) => {}
            Err(_) => {
                code = -1;
                break;
            }
        }
        if Instant::now() > deadline {
            timed_out = true;
            kill_tree(child.id());
            let _ = child.wait();
            code = -2;
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    let stdout = out_t.join().unwrap_or_default();
    let stderr = err_t.join().unwrap_or_default();
    let mut out = String::new();
    if !stdout.trim().is_empty() {
        out.push_str(stdout.trim_end());
    }
    if !stderr.trim().is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str("[stderr]\n");
        out.push_str(stderr.trim_end());
    }
    if timed_out {
        out = format!("LỖI: lệnh luật chạy quá {timeout_secs} giây.\n{out}");
    }
    let chars: Vec<char> = out.chars().collect();
    if chars.len() > 2500 {
        out = format!("{}... (đã cắt bớt)", chars[..2500].iter().collect::<String>());
    }
    (if timed_out { -2 } else { code }, out)
}

// ---------------------------------------------------------------------------
// Doc luong chat khac
// ---------------------------------------------------------------------------

fn tool_list_chats(state: &AppState) -> String {
    let chats = state.inner.chats.lock().unwrap().clone();
    if chats.is_empty() {
        return "Chưa có cuộc trò chuyện nào được lưu.".to_string();
    }
    let cur = current_run().map(|c| c.chat_id).unwrap_or_default();
    let mut out = format!("Có {} cuộc trò chuyện đã lưu:\n", chats.len());
    for (i, c) in chats.iter().take(40).enumerate() {
        let id = c.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let title = c.get("title").and_then(|v| v.as_str()).unwrap_or("(không tiêu đề)");
        let n = c.get("apiMessages").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
        let exs = c.get("exchanges").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
        let count = if n > 0 { n } else { exs };
        let mark = if !cur.is_empty() && id == cur { " (đang mở)" } else { "" };
        out.push_str(&format!("{}. id={} | {} | {} tin nhắn{}\n", i + 1, id, title, count, mark));
    }
    out.push_str("Dùng read_chat với id để đọc nội dung.");
    out
}

fn tool_read_chat(state: &AppState, id: &str, limit: i64) -> String {
    let key = id.trim();
    if key.is_empty() {
        return "LỖI: thiếu id. Gọi list_chats để lấy id cuộc trò chuyện.".to_string();
    }
    let chats = state.inner.chats.lock().unwrap().clone();
    let chat = chats
        .iter()
        .find(|c| c.get("id").and_then(|v| v.as_str()) == Some(key))
        .or_else(|| {
            let low = key.to_lowercase();
            chats.iter().find(|c| {
                c.get("title")
                    .and_then(|v| v.as_str())
                    .map(|t| !t.is_empty() && t.to_lowercase().contains(&low))
                    .unwrap_or(false)
            })
        });
    let chat = match chat {
        Some(c) => c,
        None => return format!("LỖI: không tìm thấy cuộc trò chuyện id '{key}'. Gọi list_chats để xem danh sách."),
    };
    let title = chat.get("title").and_then(|v| v.as_str()).unwrap_or("(không tiêu đề)").to_string();
    let real_id = chat.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let limit = limit.clamp(1, 100) as usize;
    let cut = |s: &str, n: usize| -> String {
        let c: Vec<char> = s.chars().collect();
        if c.len() > n {
            format!("{}... (cắt bớt)", c[..n].iter().collect::<String>())
        } else {
            s.to_string()
        }
    };
    let msgs = chat.get("apiMessages").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let mut lines: Vec<String> = Vec::new();
    let total: usize;
    if !msgs.is_empty() {
        total = msgs.len();
        for m in msgs.iter().skip(total.saturating_sub(limit)) {
            let role = m.get("role").and_then(|v| v.as_str()).unwrap_or("");
            let text = match m.get("content") {
                Some(Value::String(s)) => s.trim().to_string(),
                Some(Value::Array(parts)) => parts
                    .iter()
                    .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                    .collect::<Vec<_>>()
                    .join("\n")
                    .trim()
                    .to_string(),
                _ => String::new(),
            };
            match role {
                "user" => {
                    if !text.is_empty() {
                        lines.push(format!("NGƯỜI DÙNG: {}", cut(&text, 1200)));
                    }
                }
                "assistant" => {
                    if !text.is_empty() {
                        lines.push(format!("AGENT: {}", cut(&text, 1500)));
                    }
                    if let Some(tcs) = m.get("tool_calls").and_then(|v| v.as_array()) {
                        for tc in tcs {
                            let f = tc.get("function").cloned().unwrap_or_else(|| json!({}));
                            let n = f.get("name").and_then(|v| v.as_str()).unwrap_or("");
                            let a = f
                                .get("arguments")
                                .map(|v| match v {
                                    Value::String(s) => s.clone(),
                                    other => other.to_string(),
                                })
                                .unwrap_or_default();
                            lines.push(format!("  [gọi công cụ {n}] {}", cut(&a, 160)));
                        }
                    }
                }
                _ => {}
            }
        }
    } else {
        let exs = chat.get("exchanges").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        total = exs.len();
        for ex in exs.iter().skip(total.saturating_sub(limit)) {
            if let Some(u) = ex.get("user").and_then(|v| v.as_str()) {
                if !u.trim().is_empty() {
                    lines.push(format!("NGƯỜI DÙNG: {}", cut(u.trim(), 1200)));
                }
            }
            for st in ex.get("steps").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
                if st.get("type").and_then(|v| v.as_str()) == Some("text") {
                    let t = st.get("text").and_then(|v| v.as_str()).unwrap_or("");
                    if !t.trim().is_empty() {
                        lines.push(format!("AGENT: {}", cut(t.trim(), 1500)));
                    }
                }
            }
        }
    }
    let mut body: Vec<String> = Vec::new();
    let mut used = 0usize;
    let mut skipped = 0usize;
    for l in lines.iter().rev() {
        let len = l.chars().count() + 1;
        if used + len > 10000 && !body.is_empty() {
            skipped += 1;
            continue;
        }
        used += len;
        body.push(l.clone());
    }
    body.reverse();
    let mut out = format!("Cuộc trò chuyện \"{}\" (id: {}, {} tin nhắn):\n", title, real_id, total);
    if total > limit {
        out.push_str(&format!("... (chỉ đọc {} tin nhắn gần nhất)\n", limit));
    }
    if skipped > 0 {
        out.push_str(&format!("... (bỏ bớt {} dòng cũ ở đầu)\n", skipped));
    }
    out.push_str(&body.join("\n"));
    out
}

fn chat_search_hay(c: &Value) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(t) = c.get("title").and_then(|v| v.as_str()) {
        if !t.trim().is_empty() {
            parts.push(t.trim().to_string());
        }
    }
    let mut seen_text = false;
    if let Some(exs) = c.get("exchanges").and_then(|v| v.as_array()) {
        for ex in exs {
            if let Some(u) = ex.get("user").and_then(|v| v.as_str()) {
                if !u.trim().is_empty() {
                    parts.push(u.trim().to_string());
                }
            }
            if let Some(steps) = ex.get("steps").and_then(|v| v.as_array()) {
                for st in steps {
                    if st.get("type").and_then(|v| v.as_str()) == Some("text") {
                        if let Some(t) = st.get("text").and_then(|v| v.as_str()) {
                            if !t.trim().is_empty() {
                                parts.push(t.trim().to_string());
                                seen_text = true;
                            }
                        }
                    }
                }
            }
        }
    }
    if !seen_text {
        if let Some(msgs) = c.get("apiMessages").and_then(|v| v.as_array()) {
            for m in msgs {
                let role = m.get("role").and_then(|v| v.as_str()).unwrap_or("");
                if role != "user" && role != "assistant" {
                    continue;
                }
                if let Some(t) = m.get("content").and_then(|v| v.as_str()) {
                    if !t.trim().is_empty() {
                        parts.push(t.trim().to_string());
                    }
                }
            }
        }
    }
    parts.join("\n")
}

fn tool_search_chats(state: &AppState, query: &str, limit: i64) -> String {
    let q = query.trim();
    if q.is_empty() {
        return "LỖI: thiếu query".into();
    }
    let ql = q.to_lowercase();
    let max_results = limit.clamp(1, 50) as usize;
    let chats = state.inner.chats.lock().unwrap().clone();
    let mut lines: Vec<String> = Vec::new();
    let mut chats_hit = 0usize;
    for c in chats.iter() {
        let hay = chat_search_hay(c);
        let hl = hay.to_lowercase();
        let id = c.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let title = c.get("title").and_then(|v| v.as_str()).unwrap_or("(không tiêu đề)");
        let mut pos = 0usize;
        let mut hits = 0usize;
        while let Some(idx) = hl[pos..].find(&ql) {
            let at = pos + idx;
            let end = at + ql.len();
            let before: String = hay.get(..at).unwrap_or("").chars().rev().take(70).collect::<Vec<_>>().into_iter().rev().collect();
            let matched = hay.get(at..end).unwrap_or(q);
            let after: String = hay.get(end..).unwrap_or("").chars().take(130).collect();
            let snippet = format!("{before}{matched}{after}").split_whitespace().collect::<Vec<_>>().join(" ");
            lines.push(format!("- [{}] {}: “...{}...”", id, title, snippet));
            hits += 1;
            if lines.len() >= max_results || hits >= 3 {
                break;
            }
            pos = end;
        }
        if hits > 0 {
            chats_hit += 1;
        }
        if lines.len() >= max_results {
            break;
        }
    }
    if lines.is_empty() {
        return format!("Không tìm thấy \"{}\" trong {} cuộc trò chuyện đã lưu.", q, chats.len());
    }
    format!(
        "Tìm thấy {} kết quả trong {} cuộc trò chuyện:\n{}\nDùng read_chat với id để đọc thêm.",
        lines.len(),
        chats_hit,
        lines.join("\n")
    )
}

// ---------------------------------------------------------------------------
// Tao tai lieu Word/Excel/PDF/slide va anh
// ---------------------------------------------------------------------------

fn artifact_sidecar(full: &Path) -> PathBuf {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in full.to_string_lossy().as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    config_dir().join("previews").join(format!("{h:016x}.json"))
}

fn tool_create_artifact(app: Option<&AppHandle>, root: &Path, name: &str, args: &Value) -> String {
    let s = |k: &str| args.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let want_ext = match name {
        "create_document" => "docx",
        "create_spreadsheet" => "xlsx",
        "create_pdf" => "pdf",
        "create_slides" => "pptx",
        _ => return "LỖI: công cụ không hỗ trợ".into(),
    };
    let path = s("path").replace('\\', "/");
    if path.is_empty() {
        return "LỖI: thiếu path".into();
    }
    let full = match artifact_full_path(root, name, args) {
        Ok(f) => f,
        Err(e) => return e,
    };
    let sidecar = artifact_sidecar(&full);
    let res = match name {
        "create_document" => artifacts::create_docx(&full, &s("title"), args.get("content").and_then(|v| v.as_str()).unwrap_or(""), &sidecar),
        "create_spreadsheet" => artifacts::create_xlsx(&full, args.get("sheets").cloned().unwrap_or_else(|| json!([])), &sidecar),
        "create_pdf" => artifacts::create_pdf(&full, &s("title"), args.get("content").and_then(|v| v.as_str()).unwrap_or(""), &sidecar),
        "create_slides" => artifacts::create_pptx(&full, &s("title"), args.get("slides").cloned().unwrap_or_else(|| json!([])), &sidecar),
        _ => return "LỖI: công cụ không hỗ trợ".into(),
    };
    match res {
        Ok(summary) => {
            let rel = full
                .strip_prefix(root)
                .map(|r| r.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| path.clone());
            let size = fs::metadata(&full).map(|m| m.len()).unwrap_or(0);
            emit(app, json!({"type": "artifact", "path": rel, "kind": want_ext, "size": size}));
            format!("Đã tạo {summary} tại {rel} ({size} bytes). Bản xem trước đã sẵn sàng trong khung xem trước của app.")
        }
        Err(e) => e,
    }
}

fn tool_create_image(app: Option<&AppHandle>, root: &Path, args: &Value) -> String {
    let prompt = args.get("prompt").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if prompt.is_empty() {
        return "LỖI: thiếu prompt".into();
    }
    let full = match artifact_full_path(root, "create_image", args) {
        Ok(f) => f,
        Err(e) => return e,
    };
    let w = args.get("width").and_then(|v| v.as_u64()).unwrap_or(1024).clamp(256, 1536);
    let h = args.get("height").and_then(|v| v.as_u64()).unwrap_or(1024).clamp(256, 1536);
    let seed = now_millis() % 1_000_000;
    let url = format!(
        "https://image.pollinations.ai/prompt/{}?width={}&height={}&nologo=true&seed={}",
        net::url_encode(&prompt),
        w,
        h,
        seed
    );
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(30))
        .timeout(Duration::from_secs(180))
        .build();
    let resp = match agent.get(&url).set("User-Agent", &format!("Dyllo-Agent/{VERSION}")).call() {
        Ok(r) => r,
        Err(ureq::Error::Status(code, _)) => {
            return format!("LỖI: dịch vụ tạo ảnh miễn phí trả về HTTP {code}. Thử lại sau hoặc đổi câu lệnh.")
        }
        Err(e) => return format!("LỖI: không kết nối được dịch vụ tạo ảnh miễn phí (Pollinations): {e}"),
    };
    let ctype = resp.header("content-type").unwrap_or("").to_lowercase();
    let mut bytes: Vec<u8> = Vec::new();
    if let Err(e) = resp.into_reader().read_to_end(&mut bytes) {
        return format!("LỖI: không tải được ảnh: {e}");
    }
    if bytes.len() < 500 || !ctype.starts_with("image/") {
        return format!("LỖI: dịch vụ tạo ảnh không trả về ảnh hợp lệ (content-type: {ctype}).");
    }
    let is_jpeg = bytes.starts_with(&[0xFF, 0xD8]);
    let is_png = bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]);
    let path_low = full.to_string_lossy().to_lowercase();
    if is_png {
        if !path_low.ends_with(".png") {
            return "LỖI: dịch vụ trả ảnh PNG nhưng đường dẫn không phải .png.".into();
        }
    } else if is_jpeg {
        if !path_low.ends_with(".jpg") && !path_low.ends_with(".jpeg") {
            return "LỖI: dịch vụ trả ảnh JPEG, dùng đường dẫn .jpg.".into();
        }
    }
    if let Some(parent) = full.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Err(e) = fs::write(&full, &bytes) {
        return format!("LỖI: không lưu được ảnh: {e}");
    }
    let rel = full
        .strip_prefix(root)
        .map(|r| r.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| full.to_string_lossy().to_string());
    let kind = if is_jpeg { "jpg" } else if is_png { "png" } else { "jpg" };
    emit(
        app,
        json!({"type": "artifact", "path": rel, "kind": kind, "size": bytes.len()}),
    );
    format!(
        "Đã tạo ảnh tại {rel} ({} bytes, {}x{}). Nguồn: dịch vụ miễn phí Pollinations (meoai.top không có API tạo ảnh). Câu lệnh: {prompt}",
        bytes.len(),
        w,
        h
    )
}

fn artifact_full_path(root: &Path, name: &str, args: &Value) -> Result<PathBuf, String> {
    let want_ext = match name {
        "create_document" => "docx",
        "create_spreadsheet" => "xlsx",
        "create_pdf" => "pdf",
        "create_slides" => "pptx",
        "create_image" => "jpg",
        "edit_document" => {
            let p = args.get("path").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
            if p.ends_with(".xlsx") { "xlsx" } else if p.ends_with(".pptx") { "pptx" } else if p.ends_with(".pdf") { "pdf" } else { "docx" }
        }
        _ => return Err("LỖI: công cụ không hỗ trợ".into()),
    };
    let mut path = args
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .replace('\\', "/");
    if path.is_empty() {
        return Err("LỖI: thiếu path".into());
    }
    let low = path.to_lowercase();
    let ext_ok = if want_ext == "jpg" {
        low.ends_with(".jpg") || low.ends_with(".jpeg")
    } else {
        low.ends_with(&format!(".{want_ext}"))
    };
    if !ext_ok {
        if Path::new(&path).extension().is_none() {
            path = format!("{path}.{want_ext}");
        } else if want_ext == "jpg" {
            return Err("LỖI: đường dẫn ảnh phải kết thúc bằng .jpg".into());
        } else {
            return Err(format!("LỖI: đường dẫn phải kết thúc bằng .{want_ext}"));
        }
    }
    resolve_for_write(root, &path)
}

enum GlobTok {
    Lit(char),
    Any,
    Star,
    DStar,
}

fn glob_to_tokens(pat: &str) -> Vec<GlobTok> {
    let cs: Vec<char> = pat.to_lowercase().chars().collect();
    let mut out: Vec<GlobTok> = Vec::new();
    let mut i = 0usize;
    while i < cs.len() {
        match cs[i] {
            '*' => {
                if i + 1 < cs.len() && cs[i + 1] == '*' {
                    out.push(GlobTok::DStar);
                    i += 2;
                    while i < cs.len() && cs[i] == '*' {
                        i += 1;
                    }
                    continue;
                }
                out.push(GlobTok::Star);
            }
            '?' => out.push(GlobTok::Any),
            c => out.push(GlobTok::Lit(c)),
        }
        i += 1;
    }
    out
}

fn glob_match(pattern: &str, text: &str) -> bool {
    let toks = glob_to_tokens(pattern);
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let m = t.len();
    let mut prev = vec![false; m + 1];
    prev[0] = true;
    for tok in &toks {
        let mut cur = vec![false; m + 1];
        match tok {
            GlobTok::Lit(c) => {
                for j in 1..=m {
                    cur[j] = prev[j - 1] && t[j - 1] == *c;
                }
            }
            GlobTok::Any => {
                for j in 1..=m {
                    cur[j] = prev[j - 1] && t[j - 1] != '/';
                }
            }
            GlobTok::Star => {
                cur[0] = prev[0];
                for j in 1..=m {
                    cur[j] = prev[j] || (cur[j - 1] && t[j - 1] != '/');
                }
            }
            GlobTok::DStar => {
                cur[0] = prev[0];
                for j in 1..=m {
                    cur[j] = prev[j] || cur[j - 1];
                }
            }
        }
        prev = cur;
    }
    prev[m]
}

fn walk_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 14 || out.len() >= 6000 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for p in entries {
        if out.len() >= 6000 {
            return;
        }
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        if p.is_dir() {
            if ATTACH_SKIP_DIRS.contains(&name.as_str()) {
                continue;
            }
            walk_files(&p, depth + 1, out);
        } else if p.is_file() {
            out.push(p);
        }
    }
}

fn tool_search_code(root: &Path, query: &str, path: &str, glob: &str, case_sensitive: bool, max_results: i64) -> String {
    let q = query.trim();
    if q.is_empty() {
        return "LỖI: thiếu query".into();
    }
    let target = match resolve_in_root(root, if path.trim().is_empty() { "." } else { path }) {
        Ok(p) => p,
        Err(e) => return e,
    };
    let max = max_results.clamp(1, 200) as usize;
    let mut files: Vec<PathBuf> = Vec::new();
    if target.is_file() {
        files.push(target.clone());
    } else {
        walk_files(&target, 0, &mut files);
    }
    let q_low = q.to_lowercase();
    let g = glob.trim();
    let mut out: Vec<String> = Vec::new();
    let mut total_chars = 0usize;
    'files: for f in files {
        let base = f.file_name().unwrap_or_default().to_string_lossy().to_string();
        if !g.is_empty() && !glob_match(g, &base) {
            continue;
        }
        let Ok(meta) = f.metadata() else { continue };
        if meta.len() > 2_000_000 {
            continue;
        }
        let Ok(bytes) = fs::read(&f) else { continue };
        if bytes.iter().take(2048).any(|b| *b == 0) {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        let rel = f
            .strip_prefix(root)
            .unwrap_or(&f)
            .to_string_lossy()
            .replace('\\', "/");
        for (idx, line) in text.lines().enumerate() {
            let hit = if case_sensitive {
                line.contains(q)
            } else {
                line.to_lowercase().contains(&q_low)
            };
            if !hit {
                continue;
            }
            let trimmed: String = line.trim().chars().take(220).collect();
            let entry = format!("{}:{}: {}", rel, idx + 1, trimmed);
            total_chars += entry.chars().count() + 1;
            out.push(entry);
            if out.len() >= max {
                break 'files;
            }
            if total_chars > 12_000 {
                out.push("... (đã cắt bớt kết quả)".into());
                break 'files;
            }
        }
    }
    if out.is_empty() {
        return format!(
            "Không tìm thấy kết quả cho \"{}\" trong {}.",
            q,
            if path.trim().is_empty() { "." } else { path }
        );
    }
    out.join("\n")
}

fn tool_find_files(root: &Path, pattern: &str, path: &str, max_results: i64) -> String {
    let pat = pattern.trim().replace('\\', "/");
    if pat.is_empty() {
        return "LỖI: thiếu pattern (ví dụ *.rs hoặc src/**/*.ts)".into();
    }
    let base_rel = if path.trim().is_empty() { "." } else { path.trim() };
    let target = match resolve_in_root(root, base_rel) {
        Ok(p) => p,
        Err(e) => return e,
    };
    let mut files: Vec<PathBuf> = Vec::new();
    if target.is_file() {
        files.push(target.clone());
    } else {
        walk_files(&target, 0, &mut files);
    }
    let max = max_results.clamp(1, 300) as usize;
    let use_path = pat.contains('/');
    let mut out: Vec<String> = Vec::new();
    for f in files {
        let rel = f
            .strip_prefix(root)
            .unwrap_or(&f)
            .to_string_lossy()
            .replace('\\', "/");
        let base = f.file_name().unwrap_or_default().to_string_lossy().to_string();
        let rel_target = f
            .strip_prefix(&target)
            .unwrap_or(&f)
            .to_string_lossy()
            .replace('\\', "/");
        let matched = if use_path {
            glob_match(&pat, &rel) || glob_match(&pat, &rel_target)
        } else {
            glob_match(&pat, &base)
        };
        if matched {
            let size = f.metadata().map(|m| m.len()).unwrap_or(0);
            out.push(format!("{rel} ({size} bytes)"));
            if out.len() >= max {
                break;
            }
        }
    }
    if out.is_empty() {
        return format!("Không tìm thấy tệp nào khớp \"{}\".", pat);
    }
    out.join("\n")
}

fn tool_move_path(root: &Path, from: &str, to: &str) -> String {
    let src = match resolve_in_root(root, from) {
        Ok(p) => p,
        Err(e) => return e,
    };
    if src == root {
        return "LỖI: không thể đổi tên thư mục làm việc".into();
    }
    if src.is_dir() {
        return "LỖI: chỉ hỗ trợ đổi tên/di chuyển tệp, không hỗ trợ thư mục. Với thư mục hãy dùng run_command.".into();
    }
    let dst = match resolve_for_write(root, to) {
        Ok(p) => p,
        Err(e) => return e,
    };
    if dst == src {
        return "LỖI: đường dẫn nguồn và đích giống nhau".into();
    }
    if dst.exists() {
        return format!("LỖI: đích đã tồn tại: {to}");
    }
    match fs::rename(&src, &dst) {
        Ok(()) => format!("Đã chuyển {from} → {to}."),
        Err(e) => format!("LỖI: {e}"),
    }
}

fn tool_delete_path(root: &Path, path: &str) -> String {
    let target = match resolve_in_root(root, path) {
        Ok(p) => p,
        Err(e) => return e,
    };
    if target == root {
        return "LỖI: không thể xoá thư mục làm việc".into();
    }
    if target.is_dir() {
        return "LỖI: chỉ hỗ trợ xoá tệp, không hỗ trợ thư mục. Với thư mục hãy dùng run_command.".into();
    }
    match fs::remove_file(&target) {
        Ok(()) => format!("Đã xoá tệp {path}."),
        Err(e) => format!("LỖI: {e}"),
    }
}

// ---------------------------------------------------------------------------
// Hoan tac thay doi tep cua mot luot
// ---------------------------------------------------------------------------

fn fnv64_hex(data: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in data {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn undo_dir() -> PathBuf {
    config_dir().join("backups")
}

fn save_undo_manifest(run: &RunUndo) {
    let dir = undo_dir();
    let _ = fs::create_dir_all(&dir);
    let data = json!({
        "id": run.id,
        "created_at": now_millis(),
        "root": run.root.to_string_lossy(),
        "entries": run.entries,
    });
    if let Ok(text) = serde_json::to_string(&data) {
        let _ = fs::write(dir.join(format!("{}.json", run.id)), text);
    }
}

fn prune_undo_backups(keep: usize) {
    let dir = undo_dir();
    let Ok(rd) = fs::read_dir(&dir) else { return };
    let mut items: Vec<(u64, PathBuf, Option<PathBuf>)> = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) == Some("json") {
            let m = p
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            let sub = dir.join(&stem);
            items.push((m, p, if sub.is_dir() { Some(sub) } else { None }));
        }
    }
    if items.len() <= keep {
        return;
    }
    items.sort_by_key(|(m, _, _)| *m);
    let remove_n = items.len() - keep;
    for (_, p, sub) in items.into_iter().take(remove_n) {
        let _ = fs::remove_file(&p);
        if let Some(s) = sub {
            let _ = fs::remove_dir_all(s);
        }
    }
}

fn capture_file_before(full: &Path) -> (bool, Option<Vec<u8>>) {
    if full.is_file() {
        match fs::read(full) {
            Ok(b) => (true, Some(b)),
            Err(_) => (true, None),
        }
    } else {
        (false, None)
    }
}

fn record_undo_after(state: &AppState, root: &Path, full: &Path, existed: bool, before: Option<Vec<u8>>) {
    let _ = state;
    let rel = match full.strip_prefix(root) {
        Ok(r) => r.to_string_lossy().replace('\\', "/"),
        Err(_) => return,
    };
    let Some(ctx) = current_run() else { return };
    let mut guard = ctx.undo.lock().unwrap();
    let Some(run) = guard.as_mut() else { return };
    let after_bytes = fs::read(full).ok();
    let after_exists = full.is_file() && after_bytes.is_some();
    let after_hash = after_bytes.as_ref().map(|b| fnv64_hex(b));
    if let Some(e) = run.entries.iter_mut().find(|e| e.path == rel) {
        e.after_exists = after_exists;
        e.after_hash = after_hash;
        save_undo_manifest(run);
        return;
    }
    let mut backup_name: Option<String> = None;
    if existed {
        let Some(bytes) = before else { return };
        let dir = undo_dir().join(&run.id);
        if fs::create_dir_all(&dir).is_err() {
            return;
        }
        let fname = format!("{}.bin", run.seq);
        if fs::write(dir.join(&fname), &bytes).is_err() {
            return;
        }
        run.seq += 1;
        backup_name = Some(fname);
    }
    run.entries.push(UndoEntry {
        path: rel,
        existed,
        backup: backup_name,
        after_exists,
        after_hash,
    });
    save_undo_manifest(run);
}

fn safe_join(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let p = Path::new(rel);
    if p.is_absolute() {
        return Err(format!("LỖI: đường dẫn không hợp lệ: {rel}"));
    }
    for comp in p.components() {
        if matches!(
            comp,
            std::path::Component::ParentDir | std::path::Component::RootDir | std::path::Component::Prefix(_)
        ) {
            return Err(format!("LỖI: đường dẫn không hợp lệ: {rel}"));
        }
    }
    Ok(root.join(p))
}

#[tauri::command]
fn undo_changes(state: State<'_, AppState>, id: String) -> Result<Value, String> {
    let _ = &state;
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("Mã hoàn tác không hợp lệ.".into());
    }
    let dir = undo_dir();
    let manifest = dir.join(format!("{id}.json"));
    let raw = fs::read_to_string(&manifest).map_err(|_| "Không tìm thấy bản sao để hoàn tác.".to_string())?;
    let v: Value = serde_json::from_str(&raw).map_err(|e| format!("Bản sao hoàn tác bị lỗi: {e}"))?;
    let root = PathBuf::from(v.get("root").and_then(|x| x.as_str()).unwrap_or(""));
    let root = root
        .canonicalize()
        .map_err(|_| "Thư mục dự án không còn tồn tại.".to_string())?;
    let entries = v.get("entries").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    if entries.is_empty() {
        return Err("Không có tệp nào để hoàn tác.".into());
    }
    for e in &entries {
        let rel = e.get("path").and_then(|x| x.as_str()).unwrap_or("");
        let full = safe_join(&root, rel)?;
        let cur = fs::read(&full).ok();
        let cur_exists = full.is_file() && cur.is_some();
        let after_exists = e.get("after_exists").and_then(|x| x.as_bool()).unwrap_or(false);
        let after_hash = e.get("after_hash").and_then(|x| x.as_str()).unwrap_or("");
        let same = cur_exists == after_exists
            && (!after_exists || cur.as_ref().map(|b| fnv64_hex(b)).unwrap_or_default() == after_hash);
        if !same {
            return Err(format!("Không hoàn tác được vì tệp {} đã thay đổi sau đó.", rel));
        }
        if e.get("existed").and_then(|x| x.as_bool()).unwrap_or(false) {
            let b = e.get("backup").and_then(|x| x.as_str()).unwrap_or("");
            let bp = dir.join(&id).join(b);
            if !bp.is_file() {
                return Err(format!("Thiếu bản sao của tệp {}.", rel));
            }
        }
    }
    let mut restored: Vec<String> = Vec::new();
    let mut removed: Vec<String> = Vec::new();
    for e in &entries {
        let rel = e.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let full = safe_join(&root, &rel)?;
        if e.get("existed").and_then(|x| x.as_bool()).unwrap_or(false) {
            let b = e.get("backup").and_then(|x| x.as_str()).unwrap_or("");
            let bytes = fs::read(dir.join(&id).join(b))
                .map_err(|err| format!("Không đọc được bản sao của {rel}: {err}"))?;
            if let Some(parent) = full.parent() {
                let _ = fs::create_dir_all(parent);
            }
            fs::write(&full, bytes).map_err(|err| format!("Không ghi lại được {rel}: {err}"))?;
            restored.push(rel);
        } else if full.is_file() {
            fs::remove_file(&full).map_err(|err| format!("Không xoá được {rel}: {err}"))?;
            removed.push(rel);
        }
    }
    let _ = fs::remove_dir_all(dir.join(&id));
    let _ = fs::remove_file(&manifest);
    Ok(json!({"restored": restored, "removed": removed}))
}

fn manifest_for_path(run_id: Option<&str>, path: &str) -> Option<(String, Value)> {
    let dir = undo_dir();
    if let Some(rid) = run_id.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if rid.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            if let Ok(raw) = fs::read_to_string(dir.join(format!("{rid}.json"))) {
                if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                    if v.get("entries").and_then(|e| e.as_array()).map(|arr| arr.iter().any(|e| e.get("path").and_then(|p| p.as_str()) == Some(path))).unwrap_or(false) {
                        return Some((rid.to_string(), v));
                    }
                }
            }
        }
    }
    // Tim manifest moi nhat co chua path.
    let Ok(rd) = fs::read_dir(&dir) else { return None };
    let mut items: Vec<(u64, String, Value)> = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&p) else { continue };
        let Ok(v) = serde_json::from_str::<Value>(&raw) else { continue };
        let has = v.get("entries").and_then(|e| e.as_array()).map(|arr| arr.iter().any(|e| e.get("path").and_then(|p| p.as_str()) == Some(path))).unwrap_or(false);
        if !has {
            continue;
        }
        let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let created = v.get("created_at").and_then(|x| x.as_u64()).unwrap_or(0);
        items.push((created, id, v));
    }
    items.sort_by(|a, b| b.0.cmp(&a.0));
    items.into_iter().next().map(|(_, id, v)| (id, v))
}

#[tauri::command]
fn get_file_diff(path: String, run_id: Option<String>) -> Result<Value, String> {
    let path = path.trim().to_string();
    if path.is_empty() {
        return Err("Thiếu đường dẫn tệp.".into());
    }
    let Some((id, manifest)) = manifest_for_path(run_id.as_deref(), &path) else {
        // Khong co manifest (vd thay doi ngoai Dyllo): thu doc tu git hoac bao khong co.
        return Ok(json!({
            "path": path,
            "run_id": "",
            "found": false,
            "lines": [],
            "added": 0,
            "removed": 0,
            "truncated": false,
            "message": "Không tìm thấy bản sao trước khi sửa để tạo diff cho tệp này."
        }));
    };
    let root = PathBuf::from(manifest.get("root").and_then(|x| x.as_str()).unwrap_or(""));
    let dir = undo_dir();
    let entries = manifest.get("entries").and_then(|e| e.as_array()).cloned().unwrap_or_default();
    let entry = entries.iter().find(|e| e.get("path").and_then(|p| p.as_str()) == Some(path.as_str()));
    let Some(entry) = entry else {
        return Ok(json!({"path": path, "run_id": id, "found": false, "lines": [], "added": 0, "removed": 0, "truncated": false}));
    };
    let existed = entry.get("existed").and_then(|x| x.as_bool()).unwrap_or(false);
    let before: Option<String> = if existed {
        let b = entry.get("backup").and_then(|x| x.as_str()).unwrap_or("");
        fs::read(dir.join(&id).join(b)).ok().map(|bytes| String::from_utf8_lossy(&bytes).to_string())
    } else {
        None
    };
    let full = safe_join(&root, &path).ok();
    let after: Option<String> = full
        .as_ref()
        .filter(|p| p.is_file())
        .and_then(|p| fs::read(p).ok())
        .map(|bytes| {
            if bytes.len() > 1_500_000 {
                String::from_utf8_lossy(&bytes[..1_500_000]).to_string()
            } else {
                String::from_utf8_lossy(&bytes).to_string()
            }
        });
    let d = build_diff(before.as_deref(), after.as_deref(), 1200, 3);
    Ok(json!({
        "path": path,
        "run_id": id,
        "found": true,
        "before_exists": existed,
        "after_exists": after.is_some(),
        "lines": d.get("lines").cloned().unwrap_or(json!([])),
        "added": d.get("added").cloned().unwrap_or(json!(0)),
        "removed": d.get("removed").cloned().unwrap_or(json!(0)),
        "truncated": d.get("truncated").cloned().unwrap_or(json!(false)),
        "is_new": d.get("is_new").cloned().unwrap_or(json!(false)),
        "is_deleted": d.get("is_deleted").cloned().unwrap_or(json!(false)),
    }))
}

#[tauri::command]
fn revert_file_change(run_id: Option<String>, path: String) -> Result<Value, String> {
    let path = path.trim().to_string();
    if path.is_empty() {
        return Err("Thiếu đường dẫn tệp.".into());
    }
    let Some((id, mut manifest)) = manifest_for_path(run_id.as_deref(), &path) else {
        return Err("Không tìm thấy bản sao để hoàn tác tệp này.".into());
    };
    let root = PathBuf::from(manifest.get("root").and_then(|x| x.as_str()).unwrap_or(""));
    let root = root.canonicalize().map_err(|_| "Thư mục dự án không còn tồn tại.".to_string())?;
    let dir = undo_dir();
    let mut entries = manifest.get("entries").and_then(|e| e.as_array()).cloned().unwrap_or_default();
    let pos = entries.iter().position(|e| e.get("path").and_then(|p| p.as_str()) == Some(path.as_str()));
    let Some(pos) = pos else {
        return Err(format!("Không tìm thấy bản ghi thay đổi của tệp {path}."));
    };
    let entry = entries[pos].clone();
    let full = safe_join(&root, &path)?;
    let cur = fs::read(&full).ok();
    let cur_exists = full.is_file() && cur.is_some();
    let after_exists = entry.get("after_exists").and_then(|x| x.as_bool()).unwrap_or(false);
    let after_hash = entry.get("after_hash").and_then(|x| x.as_str()).unwrap_or("");
    let same = cur_exists == after_exists
        && (!after_exists || cur.as_ref().map(|b| fnv64_hex(b)).unwrap_or_default() == after_hash);
    if !same {
        return Err(format!("Không hoàn tác được vì tệp {path} đã thay đổi sau đó."));
    }
    let existed = entry.get("existed").and_then(|x| x.as_bool()).unwrap_or(false);
    if existed {
        let b = entry.get("backup").and_then(|x| x.as_str()).unwrap_or("");
        let bp = dir.join(&id).join(b);
        if !bp.is_file() {
            return Err(format!("Thiếu bản sao của tệp {path}."));
        }
        let bytes = fs::read(&bp).map_err(|e| format!("Không đọc được bản sao của {path}: {e}"))?;
        if let Some(parent) = full.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(&full, bytes).map_err(|e| format!("Không ghi lại được {path}: {e}"))?;
    } else if full.is_file() {
        fs::remove_file(&full).map_err(|e| format!("Không xoá được {path}: {e}"))?;
    }
    // Bo entry nay khoi manifest de hoan tac ca luot khong bi loi sau do.
    entries.remove(pos);
    manifest["entries"] = Value::Array(entries);
    if let Ok(text) = serde_json::to_string(&manifest) {
        let _ = fs::write(dir.join(format!("{id}.json")), text);
    }
    Ok(json!({"ok": true, "path": path, "restored": existed, "removed": !existed}))
}

// ---------------------------------------------------------------------------
// Lenh Tauri: Git worktree rieng cho tung chat
// ---------------------------------------------------------------------------

#[tauri::command]
fn worktree_create(chat_id: String, repo: String) -> Result<Value, String> {
    git::worktree_create(&chat_id, &repo)
}

#[tauri::command]
fn worktree_info(chat_id: String) -> Value {
    git::worktree_info(&chat_id)
}

#[tauri::command]
fn worktree_merge(chat_id: String) -> Result<Value, String> {
    git::worktree_merge(&chat_id)
}

#[tauri::command]
fn worktree_discard(chat_id: String) -> Result<Value, String> {
    git::worktree_discard(&chat_id)
}

#[tauri::command]
fn get_scheduled_tasks() -> Vec<Value> {
    let mut tasks = sched::load_tasks();
    let mut dirty = false;
    let now = sched::now_ms();
    for t in tasks.iter_mut() {
        if t.get("next_run_at").and_then(|v| v.as_u64()).unwrap_or(0) == 0 {
            sched::sanitize_time_fields(t, now);
            dirty = true;
        }
    }
    if dirty {
        let _ = sched::save_tasks(&tasks);
    }
    tasks
}

#[tauri::command]
fn save_scheduled_tasks(mut tasks: Vec<Value>) -> Result<Vec<Value>, String> {
    let now = sched::now_ms();
    for t in tasks.iter_mut() {
        if t.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().is_empty() {
            t["name"] = json!("Tác vụ định kỳ");
        }
        if t.get("prompt").and_then(|v| v.as_str()).unwrap_or("").trim().is_empty() {
            return Err("Tác vụ định kỳ cần có prompt (nội dung việc cần làm).".into());
        }
        if let Some(im) = t.get("interval_minutes").and_then(|v| v.as_u64()) {
            t["interval_minutes"] = json!(im.clamp(1, 10080));
        }
        if let Some(dt) = t.get("daily_time").and_then(|v| v.as_str()).map(|s| s.trim().to_string()) {
            if !dt.is_empty() && sched::parse_hhmm(&dt).is_none() {
                return Err(format!("Giờ chạy '{dt}' không hợp lệ (định dạng HH:MM, ví dụ 08:30)."));
            }
            t["daily_time"] = json!(dt);
        }
        let mut next = t.clone();
        if next.get("interval_minutes").is_none() || next.get("interval_minutes").and_then(|v| v.as_u64()).unwrap_or(0) == 0 {
            next["interval_minutes"] = json!(60);
        }
        sched::sanitize_time_fields(&mut next, now);
        *t = next;
    }
    sched::save_tasks(&tasks)?;
    Ok(tasks)
}

#[tauri::command]
fn delete_scheduled_task(id: String) -> Result<Vec<Value>, String> {
    let id = id.trim();
    if id.is_empty() {
        return Err("Thiếu mã tác vụ.".into());
    }
    let mut tasks = sched::load_tasks();
    tasks.retain(|t| t.get("id").and_then(|v| v.as_str()) != Some(id));
    sched::save_tasks(&tasks)?;
    Ok(tasks)
}

#[tauri::command]
fn run_scheduled_task_now(state: State<'_, AppState>, task_id: Option<String>) -> Result<Value, String> {
    let tasks = sched::load_tasks();
    let task = match task_id.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        Some(id) => tasks
            .into_iter()
            .find(|t| t.get("id").and_then(|v| v.as_str()) == Some(id))
            .ok_or_else(|| "Không tìm thấy tác vụ.".to_string())?,
        None => tasks.into_iter().find(|t| t.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false))
            .ok_or_else(|| "Chưa có tác vụ định kỳ nào bật.".to_string())?,
    };
    let (chat_id, root, cfg) = {
        let cfg = load_config();
        let root = current_root(&state);
        let chat_id = format!("http://127.0.0.1:0/sched-{}", sched::new_task_id());
        (chat_id, root, cfg)
    };
    if cfg.api_key.trim().is_empty() || cfg.model.trim().is_empty() {
        return Err("Chưa cấu hình API Key / model. Mở Cài đặt trước.".into());
    }
    let st = AppState { inner: state.inner().inner.clone() };
    let prompt = task.get("prompt").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let title = task.get("name").and_then(|v| v.as_str()).unwrap_or("Tác vụ định kỳ").to_string();
    let chat_id2 = chat_id.clone();
    thread::spawn(move || {
        spawn_scheduled_run(st, chat_id2, root, cfg, title, prompt);
    });
    Ok(json!({"ok": true, "chat_id": chat_id}))
}

fn spawn_scheduled_run(state: AppState, chat_id: String, root: PathBuf, cfg: Config, title: String, prompt: String) {
    let ctx = match state.start_run(&chat_id) {
        Ok(c) => c,
        Err(_) => return,
    };
    // Tao chat moi luu trong state de UI thay cuoc tro chuyen ket qua.
    {
        let mut list = state.inner.chats.lock().unwrap();
        list.insert(
            0,
            json!({
                "id": chat_id,
                "title": title,
                "root": root.to_string_lossy(),
                "createdAt": now_millis(),
                "updatedAt": now_millis(),
                "exchanges": [],
                "apiMessages": [],
                "tokens": {"in": 0, "out": 0},
                "changes": []
            }),
        );
    }
    persist_chats(&state);
    crate::server::notify_chats_changed_public(Some(&chat_id));
    emit_sched_event(&state, json!({"type": "scheduled_start", "id": chat_id, "title": title, "chat_id": chat_id}));
    // Truyen Some(app) de UI desktop nhan su kien realtime (ket qua tao chat moi).
    let app_for_run = SCHED_APP.get().cloned();
    run_agent(app_for_run, state.clone(), cfg, root, Vec::new(), prompt, Vec::new(), true, ctx);
    emit_sched_event(&state, json!({"type": "scheduled_done", "id": chat_id, "chat_id": chat_id}));
}

fn emit_sched_event(state: &AppState, payload: Value) {
    let _ = state;
    let mut v = payload.clone();
    if v.get("chat_id").is_none() {
        v["chat_id"] = json!(v.get("id").and_then(|x| x.as_str()).unwrap_or(""));
    }
    bus_broadcast(&v);
    if let Some(app) = SCHED_APP.get() {
        let _ = app.emit(EV, v.clone());
    }
}

static SCHED_APP: OnceLock<AppHandle> = OnceLock::new();

fn schedule_loop(app: AppHandle, state: AppState) {
    let _ = SCHED_APP.set(app.clone());
    let mut last_tick = sched::now_ms();
    loop {
        thread::sleep(Duration::from_secs(20));
        let cfg = load_config();
        if !cfg.enable_schedules {
            continue;
        }
        if cfg.api_key.trim().is_empty() || cfg.model.trim().is_empty() {
            continue;
        }
        let now = sched::now_ms();
        let mut tasks = sched::load_tasks();
        let mut dirty = false;
        for t in tasks.iter_mut() {
            let enabled = t.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
            if !enabled {
                continue;
            }
            let next_run = t.get("next_run_at").and_then(|v| v.as_u64()).unwrap_or(0);
            if next_run > 0 && now >= next_run && next_run <= now + 120_000 && last_tick <= next_run {
                // Tranh ban trung neu app vua mo lai sau khi qua han rat lau.
                if t.get("last_run_at").and_then(|v| v.as_u64()).unwrap_or(0) == 0
                    || now.saturating_sub(t.get("last_run_at").and_then(|v| v.as_u64()).unwrap_or(0)) > 15_000
                {
                    let title = t.get("name").and_then(|v| v.as_str()).unwrap_or("Tác vụ định kỳ").to_string();
                    let prompt = t.get("prompt").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let chat_id = format!("sched-{}", sched::new_task_id());
                    let root = current_root(&state);
                    let task_cfg = cfg.clone();
                    let st = AppState { inner: state.inner.clone() };
                    if !prompt.trim().is_empty() {
                        let st2 = st.clone();
                        thread::spawn(move || {
                            spawn_scheduled_run(st2, chat_id, root, task_cfg, title, prompt);
                        });
                    }
                    t["last_run_at"] = json!(now);
                    t["next_run_at"] = json!(sched::compute_next_run(t, now));
                    dirty = true;
                    if let Some(app2) = SCHED_APP.get() {
                        use tauri_plugin_notification::NotificationExt;
                        let _ = app2.notification().builder().title("Dyllo Agent chạy tác vụ định kỳ").body(t.get("name").and_then(|v| v.as_str()).unwrap_or("Tác vụ định kỳ")).show();
                    }
                } else {
                    t["next_run_at"] = json!(sched::compute_next_run(t, now));
                    dirty = true;
                }
            }
        }
        if dirty {
            let _ = sched::save_tasks(&tasks);
            emit_sched_event(&state, json!({"type": "scheduled_updated"}));
        }
        last_tick = now;
    }
}

#[tauri::command]
fn git_repo_status(path: Option<String>) -> Value {
    let default_root = load_config().root;
    let p = path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| if default_root.trim().is_empty() { home_dir() } else { PathBuf::from(default_root) });
    let repo = git::is_repo(&p);
    json!({
        "is_repo": repo,
        "branch": if repo { git::current_branch(&p) } else { String::new() },
        "root": if repo { git::repo_root_for(&p).to_string_lossy().to_string() } else { String::new() }
    })
}

fn share_link_for(base: &str, id: &str) -> String {
    if base.trim().is_empty() {
        String::new()
    } else {
        format!("{}/s/{}", base.trim_end_matches('/'), id)
    }
}

fn remaining_text(expires: u64) -> String {
    if expires == 0 {
        return "không hết hạn".to_string();
    }
    let now = now_millis();
    if expires <= now {
        return "đã hết hạn".to_string();
    }
    let mins = (expires - now) / 60_000;
    if mins < 60 {
        format!("còn khoảng {} phút", mins.max(1))
    } else if mins < 24 * 60 {
        format!("còn khoảng {} giờ", mins / 60)
    } else {
        format!("còn khoảng {} ngày", mins / (24 * 60))
    }
}

fn share_summary(base: &str, id: &str, title: &str, expires: u64, refresh: u64) -> String {
    let link = share_link_for(base, id);
    let mut out = format!("- ID: {id}\n- Tiêu đề: {title}\n- Link chỉ xem: {}", if link.is_empty() { "(máy chủ web đang tắt)" } else { &link });
    out.push_str(&format!("\n- Hạn dùng: {}", remaining_text(expires)));
    if refresh > 0 {
        out.push_str(&format!("\n- Tự tải lại mỗi {refresh} giây"));
    }
    if link.starts_with("http://localhost") || link.starts_with("http://127.") {
        out.push_str("\n- Lưu ý: link đang dùng localhost, chỉ mở được trên máy này. Bật 'Truy cập từ xa' trong Cài đặt để chia sẻ ra điện thoại hoặc mạng khác.");
    }
    out
}

fn tool_share_page(args: &Value) -> String {
    let title = args.get("title").and_then(|v| v.as_str()).unwrap_or("");
    let html = args.get("html").and_then(|v| v.as_str()).unwrap_or("");
    let expires = args.get("expires_in").and_then(|v| v.as_str()).unwrap_or("never");
    let refresh = args.get("refresh_seconds").and_then(|v| v.as_u64()).unwrap_or(0);
    match shares::create(title, html, expires, refresh) {
        Ok(sh) => format!(
            "Đã tạo trang HTML sống, chỉ xem.\n{}",
            share_summary(&server::public_base(), &sh.id, &sh.title, sh.expires, sh.refresh_seconds)
        ),
        Err(e) => e,
    }
}

fn tool_update_share(args: &Value) -> String {
    let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let title = args.get("title").and_then(|v| v.as_str());
    let html = args.get("html").and_then(|v| v.as_str());
    let expires = args.get("expires_in").and_then(|v| v.as_str());
    let refresh = args.get("refresh_seconds").and_then(|v| v.as_u64());
    match shares::update(id, title, html, expires, refresh) {
        Ok(sh) => format!(
            "Đã cập nhật trang chia sẻ (giữ nguyên link cũ).\n{}",
            share_summary(&server::public_base(), &sh.id, &sh.title, sh.expires, sh.refresh_seconds)
        ),
        Err(e) => e,
    }
}

fn tool_revoke_share(id: &str) -> String {
    let id = id.trim();
    if id.is_empty() {
        return "LỖI: thiếu id trang chia sẻ.".into();
    }
    if shares::revoke(id) {
        format!("Đã thu hồi trang chia sẻ {id}. Link cũ sẽ báo không tồn tại.")
    } else {
        format!("LỖI: không có trang chia sẻ id '{id}'.")
    }
}

fn tool_list_shares() -> String {
    let v = shares::list_json();
    let items = v.get("shares").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    if items.is_empty() {
        return "Chưa có trang chia sẻ nào.".into();
    }
    let mut out = String::from("Các trang đã chia sẻ (chỉ xem):\n");
    for it in items {
        let id = it.get("id").and_then(|x| x.as_str()).unwrap_or("");
        let title = it.get("title").and_then(|x| x.as_str()).unwrap_or("");
        let link = it.get("link").and_then(|x| x.as_str()).unwrap_or("");
        let expires = it.get("expires").and_then(|x| x.as_u64()).unwrap_or(0);
        let refresh = it.get("refresh_seconds").and_then(|x| x.as_u64()).unwrap_or(0);
        out.push_str(&format!(
            "- [{id}] \"{title}\": {} | hạn dùng: {}{}\n",
            if link.is_empty() { "(máy chủ web đang tắt)" } else { link },
            remaining_text(expires),
            if refresh > 0 { format!(", tự tải lại mỗi {refresh} giây") } else { String::new() }
        ));
    }
    out.trim_end().to_string()
}

fn tool_create_project(root: &Path, args: &Value) -> String {
    let template = args.get("template").and_then(|v| v.as_str()).unwrap_or("");
    let raw_name = args.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let name = match templates::valid_name(raw_name) {
        Ok(v) => v,
        Err(e) => return format!("LỖI: {e}"),
    };
    let parent_rel = args.get("parent").and_then(|v| v.as_str()).unwrap_or(".").trim();
    let parent_rel = if parent_rel.is_empty() { "." } else { parent_rel };
    let parent = match resolve_in_root(root, parent_rel) {
        Ok(p) => p,
        Err(e) => return format!("LỖI: {e}"),
    };
    if !parent.is_dir() {
        return format!("LỖI: thư mục cha '{parent_rel}' không tồn tại.");
    }
    let dest = parent.join(&name);
    match templates::scaffold(template, &name, &dest) {
        Ok(files) => {
            let rel = dest
                .strip_prefix(root)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| dest.to_string_lossy().to_string());
            format!(
                "Đã tạo dự án '{}' từ mẫu '{}' tại {} ({} tệp):\n{}\nMở thư mục này để làm việc tiếp.",
                name,
                template,
                rel,
                files.len(),
                files.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n")
            )
        }
        Err(e) => {
            if e.starts_with("LỖI:") { e } else { format!("LỖI: {e}") }
        }
    }
}

fn file_url(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file:///");
    for ch in s.chars() {
        match ch {
            ' ' => out.push_str("%20"),
            '#' => out.push_str("%23"),
            '%' => out.push_str("%25"),
            '?' => out.push_str("%3F"),
            _ => out.push(ch),
        }
    }
    out
}

fn tool_export_pdf(root: &Path, args: &Value) -> String {
    let path_rel = args.get("path").and_then(|v| v.as_str()).unwrap_or("").trim();
    if path_rel.is_empty() {
        return "LỖI: thiếu path (tệp PDF đầu ra).".into();
    }
    if !path_rel.to_lowercase().ends_with(".pdf") {
        return "LỖI: path phải kết thúc bằng .pdf.".into();
    }
    let out = match resolve_for_write(root, path_rel) {
        Ok(p) => {
            // Bo tien to verbatim \\?\ vi Chrome khong in PDF duoc voi duong dan nay.
            let raw = p.to_string_lossy().to_string();
            let clean = raw.strip_prefix("\\\\?\\").unwrap_or(&raw);
            PathBuf::from(clean)
        }
        Err(e) => return format!("LỖI: {e}"),
    };
    let browser = match net::find_browser() {
        Some(b) => b,
        None => return "LỖI: không tìm thấy Chrome hoặc Edge để xuất PDF.".into(),
    };
    let stamp = now_millis();
    let mut tmp_html: Option<PathBuf> = None;
    let source_desc: String;
    let source: String;
    if let Some(id) = args.get("share_id").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let meta = match shares::get_meta(id) {
            Some(m) => m,
            None => return format!("LỖI: không có trang chia sẻ id '{id}'."),
        };
        if meta.get("expired").and_then(|v| v.as_bool()).unwrap_or(false) {
            return format!("LỖI: trang chia sẻ '{id}' đã hết hạn.");
        }
        source_desc = format!("trang chia sẻ {id}");
        // Luon dung ban HTML tinh (bo meta refresh) de xuat PDF, ke ca khi may chu web dang tat.
        if let Some(html) = shares::export_html(id) {
            let tmp = std::env::temp_dir().join(format!("dyllo-pdf-{stamp}.html"));
            if let Err(e) = fs::write(&tmp, html.as_bytes()) {
                return format!("LỖI: không ghi được tệp HTML tạm: {e}");
            }
            source = file_url(&tmp);
            tmp_html = Some(tmp);
        } else {
            return format!("LỖI: không đọc được trang chia sẻ '{id}'.");
        }
    } else if let Some(html) = args.get("html").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
        let tmp = std::env::temp_dir().join(format!("dyllo-pdf-{stamp}.html"));
        if let Err(e) = fs::write(&tmp, html.as_bytes()) {
            return format!("LỖI: không ghi được tệp HTML tạm: {e}");
        }
        source = file_url(&tmp);
        source_desc = "HTML".to_string();
        tmp_html = Some(tmp);
    } else if let Some(url) = args.get("url").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| s.starts_with("http://") || s.starts_with("https://")) {
        source = url.to_string();
        source_desc = url.to_string();
    } else {
        return "LỖI: cần share_id, html hoặc url để xuất PDF.".into();
    }
    if let Some(parent) = out.parent() {
        if let Err(e) = fs::create_dir_all(parent) {
            if let Some(t) = tmp_html.take() { let _ = fs::remove_file(t); }
            return format!("LỖI: không tạo được thư mục đầu ra: {e}");
        }
    }
    let _ = fs::remove_file(&out);
    let profile = std::env::temp_dir().join(format!("dyllo-pdf-profile-{stamp}"));
    let _ = fs::create_dir_all(&profile);
    let pdf_arg = format!("--print-to-pdf={}", out.to_string_lossy());
    let profile_arg = format!("--user-data-dir={}", profile.to_string_lossy());
    let mut cmd = Command::new(&browser);
    // Khong dung --virtual-time-budget: tren Chrome 159 co the lam headless treo vo han.
    cmd.args([
        "--headless=new",
        "--disable-gpu",
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-extensions",
        "--no-pdf-header-footer",
        "--print-to-pdf-no-header",
        &profile_arg,
        &pdf_arg,
        &source,
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            if let Some(t) = tmp_html.take() { let _ = fs::remove_file(t); }
            let _ = fs::remove_dir_all(&profile);
            return format!("LỖI: không chạy được trình duyệt để xuất PDF: {e}");
        }
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(35);
    let mut timed_out = false;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(_) => break,
        }
        if std::time::Instant::now() > deadline {
            timed_out = true;
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if let Some(t) = tmp_html.take() { let _ = fs::remove_file(t); }
    let _ = fs::remove_dir_all(&profile);
    if timed_out {
        let _ = fs::remove_file(&out);
        return "LỖI: trình duyệt xuất PDF quá lâu (quá 35 giây). Hãy thử lại hoặc kiểm tra Chrome/Edge.".into();
    }
    let size = fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
    let valid = size > 200 && fs::read(&out).map(|b| b.starts_with(b"%PDF")).unwrap_or(false);
    if !valid {
        let _ = fs::remove_file(&out);
        return "LỖI: không tạo được PDF. Hãy thử lại hoặc kiểm tra Chrome/Edge.".into();
    }
    format!(
        "Đã xuất PDF.\n- Tệp: {} ({:.1} KB)\n- Nguồn: {}",
        path_rel,
        size as f64 / 1024.0,
        source_desc
    )
}

pub(crate) fn execute_tool(app: Option<&AppHandle>, state: &AppState, root: &Path, name: &str, args: &Value, auto_approve: bool) -> String {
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
        "search_code" => tool_search_code(
            root,
            &s("query"),
            &s("path"),
            &s("glob"),
            args.get("case_sensitive").and_then(|v| v.as_bool()).unwrap_or(false),
            args.get("max_results").and_then(|v| v.as_i64()).unwrap_or(80),
        ),
        "find_files" => tool_find_files(
            root,
            &s("pattern"),
            &s("path"),
            args.get("max_results").and_then(|v| v.as_i64()).unwrap_or(100),
        ),
        "move_path" => tool_move_path(root, &s("path"), &s("new_path")),
        "delete_path" => {
            if !auto_approve
                && !confirm_command(app, state, &format!("Xoá vĩnh viễn tệp: {}", s("path")), None)
            {
                "Người dùng đã từ chối xoá tệp này.".to_string()
            } else {
                tool_delete_path(root, &s("path"))
            }
        }
        "create_document" | "create_spreadsheet" | "create_pdf" | "create_slides" => tool_create_artifact(app, root, name, args),
        "edit_document" => {
            let p = s("path");
            let full = match resolve_in_root(root, &p) {
                Ok(f) => f,
                Err(e) => return format!("LỖI: {e}"),
            };
            if !full.is_file() {
                return format!("LỖI: không tìm thấy tài liệu '{p}'.");
            }
            if artifacts::kind_of(&full).is_none() {
                return "LỖI: chỉ sửa được .docx, .xlsx, .pptx hoặc .pdf do Dyllo tạo.".into();
            }
            let sidecar = artifact_sidecar(&full);
            match artifacts::edit_document(&full, &sidecar, args) {
                Ok(msg) => {
                    let rel = full.strip_prefix(root).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| p.clone());
                    let size = fs::metadata(&full).map(|m| m.len()).unwrap_or(0);
                    let kind = artifacts::kind_of(&full).unwrap_or("docx");
                    emit(app, json!({"type": "artifact", "path": rel, "kind": kind, "size": size}));
                    format!("{msg} Tệp: {rel} ({size} bytes).")
                }
                Err(e) => e,
            }
        }
        "run_checks" => tool_run_checks(app, state, root, auto_approve),
        "git_status" => git::status_text(root),
        "git_diff" => git::diff_text(root, args.get("path").and_then(|v| v.as_str())),
        "git_branch" => {
            let bname = args.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
            if bname.is_empty() {
                git::branch_text(root, None, false)
            } else {
                let switch_only = args.get("switch").and_then(|v| v.as_bool()).unwrap_or(false);
                let desc = if switch_only {
                    format!("Chuyển sang nhánh Git: {bname}")
                } else {
                    format!("Tạo/chuyển sang nhánh Git: {bname}")
                };
                if !confirm_command(app, state, &desc, Some("thay đổi nhánh Git đang làm việc")) {
                    "Người dùng đã từ chối thao tác nhánh Git.".to_string()
                } else {
                    git::branch_text(root, Some(bname), switch_only)
                }
            }
        }
        "git_commit" => {
            let msg = args.get("message").and_then(|v| v.as_str()).unwrap_or("").trim();
            if msg.is_empty() {
                "LỖI: thiếu message (mô tả commit).".into()
            } else if !confirm_command(app, state, &format!("git commit -m \"{msg}\""), Some("lưu toàn bộ thay đổi hiện có vào lịch sử Git")) {
                "Người dùng đã từ chối thực hiện git commit.".to_string()
            } else {
                git::commit_text(root, msg)
            }
        }
        "git_create_pr" => {
            let title = args.get("title").and_then(|v| v.as_str()).unwrap_or("").trim();
            let body = args.get("body").and_then(|v| v.as_str()).unwrap_or("");
            if title.is_empty() {
                "LỖI: thiếu title (tiêu đề Pull Request).".into()
            } else if !confirm_command(
                app,
                state,
                &format!("git push nhánh hiện tại và tạo Pull Request: {title}"),
                Some("đẩy nhánh hiện tại lên GitHub và tạo Pull Request công khai"),
            ) {
                "Người dùng đã từ chối tạo Pull Request.".to_string()
            } else {
                git::create_pr_text(root, title, body)
            }
        }
        "list_chats" => tool_list_chats(state),
        "read_chat" => tool_read_chat(state, &s("id"), args.get("limit").and_then(|v| v.as_i64()).unwrap_or(30)),
        "review_changes" => {
            let changes = current_run().map(|c| c.changes.lock().unwrap().clone()).unwrap_or_default();
            tool_review_changes(root, &changes)
        }
        "repo_index" => repoindex::build_tool_result(root, args),
        "schedule_task" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("Tác vụ định kỳ").trim().to_string();
            let prompt = args.get("prompt").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            if prompt.is_empty() {
                "LỖI: thiếu prompt (việc cần làm mỗi lần chạy).".into()
            } else {
                let mut tasks = sched::load_tasks();
                let mut t = json!({
                    "id": sched::new_task_id(),
                    "name": name,
                    "prompt": prompt,
                    "enabled": args.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true),
                    "interval_minutes": args.get("interval_minutes").and_then(|v| v.as_u64()).unwrap_or(60).clamp(1, 10080),
                    "daily_time": args.get("daily_time").and_then(|v| v.as_str()).unwrap_or("").trim().to_string(),
                    "root": root.to_string_lossy(),
                    "created_at": sched::now_ms()
                });
                if let Some(dt) = t.get("daily_time").and_then(|v| v.as_str()).map(|s| s.to_string()) {
                    if !dt.is_empty() && sched::parse_hhmm(&dt).is_none() {
                        return format!("LỖI: giờ chạy '{dt}' không hợp lệ (HH:MM).");
                    }
                }
                sched::sanitize_time_fields(&mut t, sched::now_ms());
                let id = t.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                tasks.push(t);
                if let Err(e) = sched::save_tasks(&tasks) {
                    format!("LỖI: {e}")
                } else {
                    format!("Đã tạo lịch tác vụ định kỳ (id={id}). Xem/sửa/bật/tắt/xoá trong Cài đặt → TÁC VỤ ĐỊNH KỲ.")
                }
            }
        }
        "list_scheduled_tasks" => {
            let tasks = sched::load_tasks();
            if tasks.is_empty() {
                "Chưa có tác vụ định kỳ nào.".to_string()
            } else {
                let mut out = format!("Có {} tác vụ định kỳ:\n", tasks.len());
                for t in &tasks {
                    let id = t.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    let name = t.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    let en = t.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
                    let dt = t.get("daily_time").and_then(|v| v.as_str()).unwrap_or("");
                    let im = t.get("interval_minutes").and_then(|v| v.as_u64()).unwrap_or(60);
                    let next = t.get("next_run_at").and_then(|v| v.as_u64()).unwrap_or(0);
                    let schedule = if !dt.is_empty() { format!("mỗi ngày {dt}") } else { format!("mỗi {im} phút") };
                    out.push_str(&format!("- {name} | id={id} | {schedule} | {} | lần kế tiếp timestamp_ms={next}\n", if en { "bật" } else { "tắt" }));
                }
                out
            }
        }
        "cancel_scheduled_task" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("").trim();
            let mut tasks = sched::load_tasks();
            let before = tasks.len();
            tasks.retain(|t| t.get("id").and_then(|v| v.as_str()) != Some(id));
            if tasks.len() == before {
                format!("LỖI: không tìm thấy tác vụ id '{id}'.")
            } else if let Err(e) = sched::save_tasks(&tasks) {
                format!("LỖI: {e}")
            } else {
                format!("Đã xoá tác vụ định kỳ id={id}.")
            }
        }
        "run_command" => {
            let t = args.get("timeout_seconds").and_then(|v| v.as_i64()).unwrap_or(60);
            run_command(app, state, root, &s("command"), t.max(1) as u64, auto_approve)
        }
        "start_background_command" => bg_start(app, state, root, &s("command"), auto_approve),
        "read_background_output" => bg_read(
            &s("id"),
            args.get("wait_seconds").and_then(|v| v.as_i64()).unwrap_or(0).max(0) as u64,
        ),
        "list_background_commands" => bg_list(),
        "stop_background_command" => bg_stop(&s("id")),
        "send_background_input" => bg_send_input(&s("id"), &s("input")),
        "ask_user" => {
            let question = s("question");
            let options: Vec<String> = args
                .get("options")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
                .unwrap_or_default();
            if question.trim().is_empty() {
                "LỖI: thiếu question".into()
            } else if options.len() < 2 {
                "LỖI: cần ít nhất 2 lựa chọn trong options".into()
            } else {
                match ask_user(app, state, question.trim(), &options) {
                    Some(a) => format!("Người dùng đã chọn: {a}"),
                    None => "Người dùng không trả lời (hoặc đã bỏ qua). Hãy tiếp tục với giả định hợp lý và nói rõ giả định đó.".into(),
                }
            }
        }
        "update_plan" => {
            let mut out: Vec<Value> = Vec::new();
            if let Some(arr) = args.get("items").and_then(|v| v.as_array()) {
                for it in arr.iter().take(20) {
                    let (title, status) = match it {
                        Value::String(t) => (t.trim().to_string(), "pending".to_string()),
                        Value::Object(_) => {
                            let title = it
                                .get("title")
                                .or_else(|| it.get("step"))
                                .or_else(|| it.get("text"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            let raw = it.get("status").and_then(|v| v.as_str()).unwrap_or("pending").to_lowercase();
                            let status = match raw.as_str() {
                                "done" | "completed" | "complete" => "done",
                                "in_progress" | "doing" | "active" => "in_progress",
                                _ => "pending",
                            };
                            (title, status.to_string())
                        }
                        _ => continue,
                    };
                    if !title.is_empty() {
                        out.push(json!({"title": title, "status": status}));
                    }
                }
            }
            if out.is_empty() {
                "LỖI: thiếu items (danh sách việc cần làm)".into()
            } else {
                let count = out.len();
                emit(app, json!({"type": "plan", "items": out}));
                format!("Đã cập nhật kế hoạch ({count} việc). Kế hoạch hiện ở đầu khung chat.")
            }
        }
        "search_chats" => tool_search_chats(
            state,
            &s("query"),
            args.get("limit").and_then(|v| v.as_i64()).unwrap_or(20),
        ),
        "create_image" => tool_create_image(app, root, args),
        "web_search" => net::web_search(&s("query")),
        "fetch_url" => net::fetch_url(&s("url")),
        "browser_preview" => {
            let url = s("url");
            let res = net::browser_preview(
                &url,
                args.get("width").and_then(|v| v.as_u64()).unwrap_or(1280) as u32,
                args.get("height").and_then(|v| v.as_u64()).unwrap_or(800) as u32,
            );
            if !url.trim().is_empty() {
                emit(app, json!({"type": "web_preview", "url": url}));
            }
            res
        }
        "browser_open" => net::browser_open(&s("url")),
        "browser_navigate" => net::browser_navigate(
            &s("url"),
            args.get("width").and_then(|v| v.as_u64()).map(|v| v as u32),
            args.get("height").and_then(|v| v.as_u64()).map(|v| v as u32),
        ),
        "browser_click" => net::browser_click(&s("selector"), &s("text")),
        "browser_type" => net::browser_type(
            &s("selector"),
            &s("text"),
            args.get("clear").and_then(|v| v.as_bool()).unwrap_or(true),
            args.get("press_enter").and_then(|v| v.as_bool()).unwrap_or(false),
        ),
        "browser_scroll" => net::browser_scroll(
            &args.get("direction").and_then(|v| v.as_str()).unwrap_or("down"),
            args.get("amount").and_then(|v| v.as_i64()).unwrap_or(600),
        ),
        "browser_screenshot" => net::browser_screenshot(),
        "browser_close" => net::browser_close(),
        "browser_errors" => net::browser_errors(args.get("clear").and_then(|v| v.as_bool()).unwrap_or(false)),
        "use_skill" => tool_use_skill(root, &s("name")),
        "spawn_subagent" => run_subagent(app, state, &load_config(), root, &s("task"), &s("role"), auto_approve),
        "pc_screenshot" => pc::screenshot(),
        "pc_mouse_move" => pc::mouse_move(
            args.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            args.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
        ),
        "pc_mouse_click" => pc::mouse_click(
            args.get("x").and_then(|v| v.as_i64()).map(|v| v as i32),
            args.get("y").and_then(|v| v.as_i64()).map(|v| v as i32),
            &s("button"),
            args.get("clicks").and_then(|v| v.as_u64()).unwrap_or(1) as u32,
        ),
        "pc_mouse_scroll" => pc::mouse_scroll(
            &args.get("direction").and_then(|v| v.as_str()).unwrap_or("down"),
            args.get("amount").and_then(|v| v.as_i64()).unwrap_or(3) as i32,
        ),
        "pc_mouse_drag" => pc::mouse_drag(
            args.get("from_x").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            args.get("from_y").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            args.get("to_x").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            args.get("to_y").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            &s("button"),
        ),
        "pc_type" => pc::type_text(&s("text")),
        "pc_key" => pc::press_keys(&s("keys"), args.get("times").and_then(|v| v.as_u64()).unwrap_or(1) as u32),
        "list_templates" => templates::list_json().to_string(),
        "create_project" => tool_create_project(root, args),
        "publish_github_pages" => github::publish(root, args),
        "share_page" => tool_share_page(args),
        "update_share" => tool_update_share(args),
        "revoke_share" => tool_revoke_share(&s("id")),
        "list_shares" => tool_list_shares(),
        "export_pdf" => tool_export_pdf(root, args),
        "github_api" => github::api_call(args),
        "notion_search" => oauth::tool_notion_search(args),
        "notion_read_page" => oauth::tool_notion_read_page(args),
        "notion_create_page" => oauth::tool_notion_create_page(args),
        "slack_list_channels" => oauth::tool_slack_list_channels(args),
        "slack_read_messages" => oauth::tool_slack_read_messages(args),
        "slack_post_message" => oauth::tool_slack_post_message(args),
        "gmail_search" => oauth::tool_gmail_search(args),
        "gmail_read" => oauth::tool_gmail_read(args),
        "gmail_send" => oauth::tool_gmail_send(args),
        "text_to_speech" => media::tool_tts(app, root, args),
        "create_sound" => media::tool_create_sound(app, root, args),
        "create_music" => media::tool_create_music(app, root, args),
        "edit_image" => media::tool_edit_image(app, root, args),
        "create_video" => media::tool_create_video(app, root, args),
        "edit_video" => media::tool_edit_video(app, root, args),
        "ui_windows" => uia::windows(),
        "ui_tree" => uia::tree(args),
        "ui_click" => uia::click(args),
        "ui_set_text" => uia::set_text(args),
        "ui_activate" => uia::activate(args),
        "run_as_admin" => uia::run_as_admin(
            &s("command"),
            args.get("timeout_seconds").and_then(|v| v.as_u64()).unwrap_or(120),
        ),
        "find_service" => services::find(args),
        "service_guide" => services::guide(args),
        "publish_site" => sites::publish(root, args),
        "list_sites" => sites::list(),
        "unpublish_site" => sites::revoke(&s("id")),
        "sync_skills" => match s("action").trim().to_lowercase().as_str() {
            "push" => github::skills_push(),
            "pull" => github::skills_pull(),
            _ => "LỖI: action phải là push hoặc pull.".into(),
        },
        _ if mcp::is_mcp_tool(name) => mcp::call_tool(name, args),
        _ => format!("LỖI: không có công cụ tên {name}"),
    }
}

// Agent con: chay mot vong lap rieng, tra ve bao cao ngan cho agent chinh.
// Vai tro: general (lam moi viec), researcher (chi doc web), tester (chi doc + chay kiem tra), reader (chi doc tep).
fn normalize_subagent_role(role: &str) -> &'static str {
    match role.trim().to_lowercase().as_str() {
        "researcher" | "research" => "researcher",
        "tester" | "test" => "tester",
        "reader" | "read" => "reader",
        "reviewer" | "review" => "reviewer",
        _ => "general",
    }
}

fn filter_subagent_tools(role: &str, all: Value) -> Value {
    const RESEARCHER: &[&str] = &[
        "list_dir", "read_file", "search_code", "find_files", "web_search", "fetch_url",
        "browser_preview", "browser_open", "browser_navigate", "browser_click", "browser_type",
        "browser_scroll", "browser_screenshot", "browser_close", "list_chats", "read_chat",
        "search_chats", "use_skill",
    ];
    const TESTER: &[&str] = &[
        "list_dir", "read_file", "search_code", "find_files", "run_command",
        "start_background_command", "read_background_output", "list_background_commands",
        "stop_background_command", "send_background_input", "run_checks", "review_changes",
        "browser_preview", "browser_open", "browser_navigate", "browser_click", "browser_type",
        "browser_scroll", "browser_screenshot", "browser_close", "list_chats", "read_chat",
        "search_chats", "use_skill",
    ];
    const READER: &[&str] = &[
        "list_dir", "read_file", "search_code", "find_files", "list_chats", "read_chat",
        "search_chats", "use_skill",
    ];
    const REVIEWER: &[&str] = &[
        "list_dir", "read_file", "search_code", "find_files", "review_changes", "run_checks",
        "run_command", "repo_index", "git_status", "git_diff", "list_chats", "read_chat",
        "search_chats", "use_skill",
    ];
    let allow: Option<&[&str]> = match role {
        "researcher" => Some(RESEARCHER),
        "tester" => Some(TESTER),
        "reader" => Some(READER),
        "reviewer" => Some(REVIEWER),
        _ => None,
    };
    let mut arr = all;
    if let Some(items) = arr.as_array_mut() {
        items.retain(|t| {
            let n = t
                .get("function")
                .and_then(|f| f.get("name"))
                .and_then(|n| n.as_str())
                .unwrap_or("");
            if n == "spawn_subagent" || n == "ask_user" || n == "update_plan" {
                return false;
            }
            // Agent con khong duoc dieu khien may tinh, dang GitHub Pages, ghi len ung dung ngoai hay tao link chia se.
            if n.starts_with("pc_")
                || n.starts_with("ui_")
                || n.starts_with("notion_")
                || n.starts_with("slack_")
                || n.starts_with("gmail_")
                || matches!(
                    n,
                    "run_as_admin"
                        | "publish_site"
                        | "list_sites"
                        | "unpublish_site"
                        | "sync_skills"
                        | "edit_video"
                        | "create_sound"
                        | "create_music"
                        | "github_api"
                        | "publish_github_pages"
                        | "share_page"
                        | "update_share"
                        | "revoke_share"
                        | "create_project"
                        | "export_pdf"
                        | "create_video"
                        | "edit_image"
                        | "text_to_speech"
                        | "git_commit"
                        | "git_create_pr"
                        | "git_branch"
                )
            {
                return false;
            }
            match allow {
                Some(list) => list.contains(&n),
                None => true,
            }
        });
    }
    arr
}

fn subagent_system_prompt(role: &str, root: &Path) -> String {
    let role_text = match role {
        "researcher" => "You are a Dyllo Agent research subagent (role: researcher). You do ONE focused research task using web_search, fetch_url and the browser tools. You cannot edit files or run shell commands. Report findings with source links. Do not ask the user questions.",
        "tester" => "You are a Dyllo Agent tester subagent (role: tester). You do ONE focused checking task: read files, run checks/commands and browser tools to verify behavior. You cannot edit project files. Report what you ran, the results and exact errors. Do not ask the user questions.",
        "reader" => "You are a Dyllo Agent reader subagent (role: reader). You do ONE focused reading task: read files and report a short summary with file paths. You cannot edit files, use the web or run shell commands. Do not ask the user questions.",
        "reviewer" => "You are a Dyllo Agent reviewer subagent (role: reviewer). You do ONE independent review task. Read the code carefully (use review_changes/git_diff/repo_index/search_code/read_file), check for bugs, security issues, logic errors, race conditions, data loss risks, broken error handling and architecture/design flaws. You cannot edit files. You may run read-only checks/tests (run_checks/run_command) but never modify source code. Report findings as a concise numbered list: severity (CRITICAL/HIGH/MEDIUM/LOW), file:line, issue, why it matters and a concrete fix suggestion. If nothing serious is found, say so clearly. Do not ask the user questions.",
        _ => "You are a Dyllo Agent subagent (role: general). You do ONE focused task and return a short report to the main agent. Use tools when needed. Do not ask the user questions.\nIf you edit code: after editing, call review_changes to check your diff, then call run_checks (or the project's build/test command) and fix any error, then check again. Report what you checked.",
    };
    format!(
        "{role_text}\nWorking directory: {}\nReply in the same language as the task.\n\nSkills:\n{}",
        root.display(),
        skills_prompt(root)
    )
}

fn run_subagent(app: Option<&AppHandle>, state: &AppState, cfg: &Config, root: &Path, task: &str, role: &str, auto_approve: bool) -> String {
    let task = task.trim();
    if task.is_empty() {
        return "LỖI: thiếu task".into();
    }
    let Some(parent) = current_run() else {
        return "LỖI: không có phiên chạy hiện tại cho agent con.".into();
    };
    let role = normalize_subagent_role(role);
    let chat_id = parent.chat_id.clone();
    let (entry, handle) = match register_subagent(&chat_id, role, task) {
        Ok(v) => v,
        Err(e) => return e,
    };
    emit(
        app,
        json!({"type": "subagent_start", "id": entry.id, "role": role, "task": entry.task}),
    );
    let _scope = CtxScope::enter_full(parent.clone(), Some(handle.clone()));
    let result = (|| -> String {
        let sub_tools = filter_subagent_tools(role, tools(root));
        let mut messages = vec![
            json!({"role": "system", "content": subagent_system_prompt(role, root)}),
            json!({"role": "user", "content": task}),
        ];
        let mut report = String::new();
        let mut sub_flattened = false;
        for step in 0..15 {
            if run_stopped(&parent) {
                return "LỖI: agent con đã bị dừng.".into();
            }
            emit(
                app,
                json!({"type": "subagent_update", "id": entry.id, "role": role, "status": "thinking", "note": format!("Bước {}", step + 1)}),
            );
            let sub_res = match chat_completion(None, cfg, &messages, Some(sub_tools.clone())) {
                Ok(r) => Ok(r),
                Err(e) => {
                    let low = e.to_lowercase();
                    let size_err = low.contains("413") || low.contains("quá lớn") || low.contains("length limit") || low.contains("payload too large");
                    if size_err && cfg.enable_context_trim {
                        let limit = if cfg.max_request_body_bytes > 0 { cfg.max_request_body_bytes as usize } else { 1_000_000 };
                        let target = (limit * 7 / 10).max(200_000);
                        if compact_messages_to_budget(&mut messages, target) {
                            chat_completion(None, cfg, &messages, Some(sub_tools.clone()))
                        } else if !sub_flattened && has_array_content(&messages) {
                            flatten_images(&mut messages);
                            sub_flattened = true;
                            chat_completion(None, cfg, &messages, Some(sub_tools.clone()))
                        } else {
                            Err(e)
                        }
                    } else if !sub_flattened && has_array_content(&messages) {
                        flatten_images(&mut messages);
                        sub_flattened = true;
                        chat_completion(None, cfg, &messages, Some(sub_tools.clone()))
                    } else {
                        Err(e)
                    }
                }
            };
            let (resp, _model) = match sub_res {
                Ok(r) => r,
                Err(e) => return format!("LỖI subagent: {e}"),
            };
            let msg = resp
                .get("choices")
                .and_then(|c| c.get(0))
                .and_then(|c| c.get("message"))
                .cloned()
                .unwrap_or_else(|| json!({}));
            let content = msg.get("content").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let calls = msg.get("tool_calls").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            if !content.trim().is_empty() {
                report = content.trim().to_string();
            }
            if calls.is_empty() {
                break;
            }
            let names: Vec<String> = calls
                .iter()
                .filter_map(|tc| tc.get("function").and_then(|f| f.get("name")).and_then(|n| n.as_str()).map(|s| s.to_string()))
                .collect();
            emit(
                app,
                json!({"type": "subagent_update", "id": entry.id, "role": role, "status": "working", "note": format!("Đang dùng: {}", names.join(", "))}),
            );
            messages.push(json!({"role": "assistant", "content": content, "tool_calls": calls}));
            for (i, tc) in calls.iter().enumerate() {
                if run_stopped(&parent) {
                    return "LỖI: agent con đã bị dừng.".into();
                }
                let f = tc.get("function").cloned().unwrap_or_else(|| json!({}));
                let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let targs: Value = match f.get("arguments") {
                    Some(Value::String(s)) => serde_json::from_str(s).unwrap_or_else(|_| json!({})),
                    Some(v @ Value::Object(_)) => v.clone(),
                    _ => json!({}),
                };
                let tc_id = tc
                    .get("id")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("sub_{i}"));
                let result = if (name == "run_command" || name == "start_background_command" || name == "run_checks") && !auto_approve {
                    "LỖI: agent con không được chạy lệnh shell khi chưa bật Tự chạy lệnh.".to_string()
                } else {
                    let allow = if name == "delete_path" { false } else { auto_approve };
                    exec_tool_effect(app, state, root, &name, &targs, allow).0
                };
                let shot = if name == "browser_screenshot" || name == "pc_screenshot" {
                    screenshot_path_from_result(&result).map(|s| s.to_string())
                } else {
                    None
                };
                messages.push(json!({"role": "tool", "tool_call_id": tc_id, "content": result}));
                if let Some(sp) = shot {
                    push_screenshot_message(&mut messages, &sp);
                }
            }
        }
        if report.is_empty() {
            report = "Agent con không trả lời nội dung nào.".into();
        }
        let chars: Vec<char> = report.chars().collect();
        if chars.len() > 8000 {
            format!("{}... (đã cắt bớt)", chars[..8000].iter().collect::<String>())
        } else {
            report
        }
    })();
    subagents().lock().unwrap().remove(&entry.id);
    let ok = !result.starts_with("LỖI");
    let short: String = result.chars().take(1200).collect();
    emit(
        app,
        json!({"type": "subagent_end", "id": entry.id, "role": role, "ok": ok, "report": short}),
    );
    result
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

fn exec_tool_effect(app: Option<&AppHandle>, state: &AppState, root: &Path, name: &str, targs: &Value, auto_approve: bool) -> (String, bool) {
    // Luat tu dong: doc lai tep cau hinh moi lan chay de sua luat co hieu luc ngay.
    let (rules, rule_errs) = load_rules(root);
    let mut tail: Vec<String> = Vec::new();
    for e in &rule_errs {
        tail.push(format!("[luật] Lỗi đọc tệp luật: {e}"));
    }
    // Truoc thao tac: block / run (exit code khac 0 thi chan) / note.
    for r in rules.iter().filter(|r| rule_phase(&r.when, "before") && rule_matches(r, name, targs)) {
        match r.action.as_str() {
            "block" => {
                let msg = if r.message.is_empty() {
                    format!("LỖI: bị chặn bởi luật \"{}\".", r.name)
                } else {
                    format!("LỖI: bị chặn bởi luật \"{}\": {}", r.name, r.message)
                };
                return (msg, false);
            }
            "run" => {
                let (code, out) = run_rule_command(app, state, root, &r.run, r.timeout_secs);
                if code != 0 {
                    let mut msg = format!(
                        "LỖI: bị chặn bởi luật \"{}\" (kiểm tra trước thao tác thất bại, exit code {}).",
                        r.name, code
                    );
                    if !r.message.is_empty() {
                        msg.push_str(&format!(" {}", r.message));
                    }
                    if !out.trim().is_empty() {
                        msg.push_str(&format!("\n{out}"));
                    }
                    return (msg, false);
                }
                if !r.message.is_empty() {
                    tail.push(format!("[luật \"{}\"] {}", r.name, r.message));
                }
            }
            "note" => {
                if !r.message.is_empty() {
                    tail.push(format!("[luật \"{}\"] {}", r.name, r.message));
                }
            }
            _ => {}
        }
    }

    // Chup lai tep goc truoc khi sua de co the hoan tac ca luot.
    let mut undo_targets: Vec<(PathBuf, bool, Option<Vec<u8>>)> = Vec::new();
    match name {
        "write_file" => {
            let p = targs.get("path").and_then(|v| v.as_str()).unwrap_or("");
            if let Ok(full) = resolve_for_write(root, p) {
                let (existed, before) = capture_file_before(&full);
                if !existed || before.is_some() {
                    undo_targets.push((full, existed, before));
                }
            }
        }
        "replace_in_file" | "delete_path" => {
            let p = targs.get("path").and_then(|v| v.as_str()).unwrap_or("");
            if let Ok(full) = resolve_in_root(root, p) {
                let (existed, before) = capture_file_before(&full);
                if !existed || before.is_some() {
                    undo_targets.push((full, existed, before));
                }
            }
        }
        "move_path" => {
            let from = targs.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let to = targs.get("new_path").and_then(|v| v.as_str()).unwrap_or("");
            if let Ok(src) = resolve_in_root(root, from) {
                if src.is_file() {
                    let (existed, before) = capture_file_before(&src);
                    if before.is_some() {
                        undo_targets.push((src, existed, before));
                    }
                }
            }
            if let Ok(dst) = resolve_for_write(root, to) {
                undo_targets.push((dst, false, None));
            }
        }
        "create_document" | "create_spreadsheet" | "create_pdf" | "create_slides" | "create_image" | "edit_document" => {
            if let Ok(full) = artifact_full_path(root, name, targs) {
                let (existed, before) = capture_file_before(&full);
                if !existed || before.is_some() {
                    undo_targets.push((full, existed, before));
                }
            }
        }
        "edit_image" | "create_video" | "edit_video" => {
            let p = targs.get("output").and_then(|v| v.as_str()).unwrap_or("");
            if !p.trim().is_empty() {
                if let Ok(full) = resolve_for_write(root, p) {
                    let (existed, before) = capture_file_before(&full);
                    if !existed || before.is_some() {
                        undo_targets.push((full, existed, before));
                    }
                }
            }
        }
        "text_to_speech" | "create_sound" | "create_music" => {
            let p = targs.get("path").and_then(|v| v.as_str()).unwrap_or("").trim();
            if !p.is_empty() {
                if let Ok(full) = resolve_for_write(root, p) {
                    let (existed, before) = capture_file_before(&full);
                    if !existed || before.is_some() {
                        undo_targets.push((full, existed, before));
                    }
                }
            }
        }
        _ => {}
    }
    let path_before = if name == "write_file" || name == "replace_in_file" {
        let p = targs.get("path").and_then(|v| v.as_str()).unwrap_or("");
        resolve_in_root(root, p)
            .ok()
            .and_then(|f| if f.is_file() { fs::read_to_string(f).ok() } else { None })
    } else {
        None
    };
    // Che do Duyet thay doi tep: hien diff do/xanh truoc khi ghi.
    if let Some(ctx_c) = current_run() {
        if ctx_c.approve_file.load(Ordering::SeqCst) && matches!(name, "write_file" | "replace_in_file" | "move_path") {
            let p = targs.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let (prompt, preview) = match name {
                "write_file" => {
                    let after = targs.get("content").and_then(|v| v.as_str()).unwrap_or("");
                    (
                        format!("Ghi tệp: {p}"),
                        build_diff(path_before.as_deref(), Some(after), 300, 3),
                    )
                }
                "replace_in_file" => {
                    let old_t = targs.get("old_text").and_then(|v| v.as_str()).unwrap_or("");
                    let new_t = targs.get("new_text").and_then(|v| v.as_str()).unwrap_or("");
                    let after = path_before.as_deref().map(|t| t.replace(old_t, new_t));
                    (
                        format!("Sửa tệp: {p}"),
                        build_diff(path_before.as_deref(), after.as_deref(), 300, 3),
                    )
                }
                _ => {
                    let to = targs.get("new_path").and_then(|v| v.as_str()).unwrap_or("");
                    (
                        format!("Đổi tên/di chuyển tệp: {p} → {to}"),
                        json!({"lines": [{"t": "hunk", "old": null, "new": null, "text": format!("Chuyển {p} → {to}")}], "added": 0, "removed": 0, "truncated": false}),
                    )
                }
            };
            if !confirm_command_diff(app, state, &prompt, Some("bạn đang bật Duyệt thay đổi tệp trước khi ghi"), Some(preview)) {
                return ("Người dùng đã từ chối thay đổi tệp này. Không được sửa bằng cách khác; hãy hỏi người dùng.".to_string(), false);
            }
        }
    }
    let result = execute_tool(app, state, root, name, targs, auto_approve);
    let mut ok = !result.starts_with("LỖI:") && !result.contains("Người dùng đã từ chối");
    if name == "run_command" && result.starts_with("[exit code ") && !result.starts_with("[exit code 0]") {
        ok = false;
    }
    if name == "run_checks" && result.starts_with("KẾT QUẢ KIỂM TRA: LỖI") {
        ok = false;
    }
    if ok && (name == "write_file" || name == "replace_in_file") {
        let path = targs.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if !path.is_empty() {
            let full = resolve_in_root(root, &path).ok();
            let after = full.as_ref().and_then(|f| fs::read_to_string(f).ok()).unwrap_or_default();
            if let Some(f) = full.as_ref() {
                let rel = f
                    .strip_prefix(root)
                    .map(|r| r.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_else(|_| path.clone());
                let Some(ctx_c) = current_run() else { return (result, ok) };
                let mut changes = ctx_c.changes.lock().unwrap();
                if !changes.iter().any(|c| c.path == rel) {
                    changes.push(FileChange { path: rel, before: path_before.clone() });
                }
            }
            let before = path_before.unwrap_or_default();
            let (added, removed) = diff_stats(&before, &after);
            emit(
                app,
                json!({"type": "file_changed", "path": path, "action": name, "added": added, "removed": removed}),
            );
        }
    }
    if ok {
        for (full, existed, before) in undo_targets {
            record_undo_after(state, root, &full, existed, before);
        }
        if name == "move_path" || name == "delete_path" {
            emit(app, json!({"type": "tree_changed"}));
        }
    }
    // Sau thao tac: run (noi output vao ket qua) / note.
    for r in rules.iter().filter(|r| rule_phase(&r.when, "after") && rule_matches(r, name, targs)) {
        match r.action.as_str() {
            "run" => {
                let (code, out) = run_rule_command(app, state, root, &r.run, r.timeout_secs);
                let head = format!("[luật \"{}\" sau {} | exit code {}]", r.name, name, code);
                if out.trim().is_empty() {
                    tail.push(head);
                } else {
                    tail.push(format!("{head}\n{out}"));
                }
            }
            "note" | "block" => {
                if !r.message.is_empty() {
                    tail.push(format!("[luật \"{}\"] {}", r.name, r.message));
                }
            }
            _ => {}
        }
    }
    let mut final_result = result;
    if !tail.is_empty() {
        let mut extra = tail.join("\n");
        let chars: Vec<char> = extra.chars().collect();
        if chars.len() > 6000 {
            extra = format!("{}... (đã cắt bớt)", chars[..6000].iter().collect::<String>());
        }
        final_result.push_str("\n\n");
        final_result.push_str(&extra);
    }
    (final_result, ok)
}

const SHOT_MARKER: &str = "ẢNH CHỤP: ";
const SHOT_NOTE_PREFIX: &str = "[Dyllo tự xem ảnh chụp trình duyệt]";

fn screenshot_path_from_result(result: &str) -> Option<&str> {
    result
        .lines()
        .find_map(|l| l.trim().strip_prefix(SHOT_MARKER))
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
}

fn is_synthetic_screenshot_msg(m: &Value) -> bool {
    if m.get("role").and_then(|v| v.as_str()) != Some("user") {
        return false;
    }
    match m.get("content") {
        Some(Value::String(s)) => s.trim_start().starts_with(SHOT_NOTE_PREFIX),
        Some(Value::Array(parts)) => parts.iter().any(|p| {
            p.get("type").and_then(|v| v.as_str()) == Some("text")
                && p.get("text")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim_start().starts_with(SHOT_NOTE_PREFIX))
                    .unwrap_or(false)
        }),
        _ => false,
    }
}

// Dua anh chup trinh duyet vao luot goi model ke tiep de model tu nhin.
fn push_screenshot_message(messages: &mut Vec<Value>, path: &str) {
    let p = Path::new(path);
    let mime = match image_mime(p) {
        Some(m) => m,
        None => return,
    };
    let bytes = match fs::read(p) {
        Ok(b) => b,
        Err(_) => return,
    };
    if bytes.len() as u64 > MAX_IMAGE_BYTES {
        return;
    }
    messages.retain(|m| !is_synthetic_screenshot_msg(m));
    let text = format!(
        "{SHOT_NOTE_PREFIX} Đây là ảnh chụp màn hình từ công cụ chụp ảnh của Dyllo (trình duyệt hoặc màn hình máy tính). Hãy nhìn kỹ ảnh này để kiểm tra giao diện, nội dung và vị trí trước khi làm bước tiếp theo. Ảnh lưu tại: {path}"
    );
    let content = json!([
        {"type": "text", "text": text},
        {"type": "image_url", "image_url": {"url": format!("data:{mime};base64,{}", b64_encode(&bytes))}}
    ]);
    messages.push(json!({"role": "user", "content": content}));
}

fn run_agent(app: Option<AppHandle>, state: AppState, cfg: Config, root: PathBuf, history: Vec<Value>, text: String, attachments: Vec<Value>, auto_approve: bool, ctx: RunCtx) {
    let _scope = CtxScope::enter(ctx.clone());
    ctx.approve_file.store(cfg.approve_file_changes, Ordering::SeqCst);
    let _cleanup = RunCleanup { inner: state.inner.clone(), chat_id: ctx.chat_id.clone() };
    ctx.stop.store(false, Ordering::SeqCst);
    ctx.changes.lock().unwrap().clear();
    prune_undo_backups(80);
    let undo_id = format!("{}-{}", now_millis(), UNDO_SEQ.fetch_add(1, Ordering::SeqCst));
    *ctx.undo.lock().unwrap() = Some(RunUndo {
        id: undo_id,
        root: root.clone(),
        entries: Vec::new(),
        seq: 0,
    });
    let hist: Vec<Value> = history
        .into_iter()
        .filter(|m| m.get("role").and_then(|v| v.as_str()).map(|r| r != "system").unwrap_or(false))
        .collect();
    let (hist, compacted) = compact_history(&cfg, hist, &text);
    if compacted {
        emit(app.as_ref(), json!({"type": "history_compacted"}));
    }
    let mut messages: Vec<Value> = vec![json!({"role": "system", "content": system_prompt(&root)})];
    for m in hist {
        messages.push(m);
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
    let mut cost_usd: f64 = 0.0;
    let mut model_used = cfg.model.clone();
    let mut priced_model = String::new();
    let mut price: Option<(f64, f64)> = None;

    let send_history = |app: Option<&AppHandle>, messages: &Vec<Value>| {
        let hist: Vec<Value> = messages
            .iter()
            .filter(|m| {
                m.get("role").and_then(|v| v.as_str()) != Some("system") && !is_synthetic_screenshot_msg(m)
            })
            .cloned()
            .collect();
        let hist = sanitize_history(hist);
        emit(app, json!({"type": "history", "messages": hist}));
    };

    let mut flattened = false;
    let mut trim_attempts = 0u32;
    const MAX_TRIM_ATTEMPTS: u32 = 2;
    let mut final_text = String::new();
    let mut had_error = false;
    let mut edited_any = false;
    let mut reviewed = false;
    let mut check_attempted = false;
    let mut check_failed = false;
    let mut verify_nudges: u32 = 0;
    const MAX_VERIFY_NUDGES: u32 = 3;
    let mut self_review_done = false;
    'outer: for step in 0..MAX_STEPS {
        if ctx.stop.load(Ordering::SeqCst) {
            emit(app.as_ref(), json!({"type": "stopped"}));
            break 'outer;
        }
        if cfg.enable_context_trim {
            let limit = cfg.max_request_body_bytes as usize;
            let tool_payload = tools(&root);
            if limit > 0 && message_body_bytes(&messages, Some(&tool_payload), &cfg.model) > limit {
                let target = (limit as f64 * 0.8) as usize;
                if compact_messages_to_budget(&mut messages, target) {
                    trim_attempts += 1;
                    emit(app.as_ref(), json!({"type": "payload_trimmed", "message": "Đã rút gọn ngữ cảnh/ảnh để tránh giới hạn body của meoai."}));
                }
            }
        }
        let result = match chat_completion(app.as_ref(), &cfg, &messages, Some(tools(&root))) {
            Ok(r) => Ok(r),
            Err(e) => {
                let low = e.to_lowercase();
                let size_err = low.contains("413") || low.contains("quá lớn") || low.contains("length limit") || low.contains("payload too large");
                if size_err && trim_attempts < MAX_TRIM_ATTEMPTS {
                    trim_attempts += 1;
                    let limit = if cfg.max_request_body_bytes > 0 { cfg.max_request_body_bytes as usize } else { 1_000_000 };
                    let target = (limit * 6 / 10).max(150_000);
                    if compact_messages_to_budget(&mut messages, target) {
                        emit(app.as_ref(), json!({"type": "payload_trimmed", "message": "meoai báo dữ liệu quá lớn (413). Dyllo đã tự cắt bớt lịch sử/ảnh rồi gửi lại."}));
                        chat_completion(app.as_ref(), &cfg, &messages, Some(tools(&root)))
                    } else if !flattened && has_array_content(&messages) {
                        flatten_images(&mut messages);
                        flattened = true;
                        chat_completion(app.as_ref(), &cfg, &messages, Some(tools(&root)))
                    } else {
                        Err(e)
                    }
                } else if !flattened && has_array_content(&messages) {
                    flatten_images(&mut messages);
                    flattened = true;
                    chat_completion(app.as_ref(), &cfg, &messages, Some(tools(&root)))
                } else {
                    Err(e)
                }
            }
        };
        let resp = match result {
            Ok((r, chosen)) => {
                if cfg.model == "auto" {
                    if !chosen.trim().is_empty() {
                        model_used = chosen.clone();
                    }
                    emit(app.as_ref(), json!({"type": "route", "model": chosen, "auto": true}));
                }
                r
            }
            Err(e) => {
                had_error = true;
                emit(app.as_ref(), json!({"type": "error", "message": e}));
                break 'outer;
            }
        };
        let usage = resp.get("usage").cloned().unwrap_or_else(|| json!({}));
        let d_in = usage.get("prompt_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
        let d_out = usage.get("completion_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
        tokens_in += d_in;
        tokens_out += d_out;
        if model_used != priced_model {
            priced_model = model_used.clone();
            price = model_price(&cfg, &model_used);
        }
        let mut usage_ev = json!({"type": "usage", "tokens_in": tokens_in, "tokens_out": tokens_out});
        if let Some((pin, pout)) = price {
            cost_usd += d_in as f64 * pin / 1_000_000.0 + d_out as f64 * pout / 1_000_000.0;
            let rounded = (cost_usd * 1e8).round() / 1e8;
            usage_ev["cost_usd"] = json!(rounded);
            usage_ev["price_in"] = json!(pin);
            usage_ev["price_out"] = json!(pout);
        }
        emit(app.as_ref(), usage_ev);

        let choices = resp.get("choices").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        if choices.is_empty() {
            had_error = true;
            let err_text = format!("API trả về không có lựa chọn nào: {}", resp.to_string().chars().take(400).collect::<String>());
            emit(app.as_ref(), json!({"type": "error", "message": err_text}));
            break 'outer;
        }
        let msg = choices[0].get("message").cloned().unwrap_or_else(|| json!({}));

        let reasoning = msg
            .get("reasoning_content")
            .and_then(|v| v.as_str())
            .or_else(|| msg.get("reasoning").and_then(|v| v.as_str()))
            .unwrap_or("");
        if !reasoning.is_empty() {
            emit(app.as_ref(), json!({"type": "reasoning", "text": reasoning}));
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
        if tool_calls.is_empty() {
            let missing_review = edited_any && !reviewed;
            let missing_check = edited_any && !check_attempted;
            let failed_check = edited_any && check_failed;
            let need_nudge = edited_any && (missing_review || missing_check || failed_check) && verify_nudges < MAX_VERIFY_NUDGES;
            let need_self_review = edited_any && cfg.auto_self_review && !self_review_done && verify_nudges < MAX_VERIFY_NUDGES;
            if !content.trim().is_empty() {
                if !need_nudge && !need_self_review {
                    final_text = content.trim().to_string();
                    emit(
                        app.as_ref(),
                        json!({"type": "assistant", "text": content.trim(), "final": true}),
                    );
                } else {
                    emit(
                        app.as_ref(),
                        json!({"type": "assistant", "text": content.trim(), "final": false}),
                    );
                }
            }
            if need_nudge {
                verify_nudges += 1;
                let files: Vec<String> = ctx.changes.lock().unwrap().iter().map(|c| c.path.clone()).collect();
                let mut nmsg = format!(
                    "[Tự kiểm tra của Dyllo] Bạn vừa sửa: {}.",
                    if files.is_empty() { "(chưa rõ tệp)".to_string() } else { files.join(", ") }
                );
                if missing_review {
                    nmsg.push_str(" Hãy gọi review_changes để xem lại toàn bộ thay đổi.");
                }
                if failed_check {
                    nmsg.push_str(" Lần kiểm tra gần nhất báo LỖI. Hãy đọc lỗi, sửa nguyên nhân, xem lại thay đổi rồi chạy lại kiểm tra.");
                } else if missing_check {
                    nmsg.push_str(" Hãy gọi run_checks (hoặc chạy lệnh build/test phù hợp) để kiểm tra.");
                }
                nmsg.push_str(" Chạy lại kiểm tra đến khi đạt. Không bỏ qua lỗi và không xóa hay làm yếu kiểm tra để cho qua. Nếu dự án không có cách kiểm tra, hãy nói rõ trong câu trả lời.");
                messages.push(json!({"role": "user", "content": nmsg}));
                continue 'outer;
            }
            if need_self_review {
                verify_nudges += 1;
                self_review_done = true;
                let files: Vec<String> = ctx.changes.lock().unwrap().iter().map(|c| c.path.clone()).collect();
                let review_task = format!(
                    "Independently review the code changes made in this working directory during the current session.\nChanged files: {}\nRead the changed files and surrounding context (use review_changes / git_diff / repo_index / search_code / read_file). Check for bugs, logic errors, security issues, data loss/overwrite risks, race conditions, broken error handling, and architecture problems. Run read-only checks/tests if useful. Do NOT edit files. Return a concise priority-ordered report: severity (CRITICAL/HIGH/MEDIUM/LOW), file:line, issue, why it matters, concrete fix. If nothing serious is found, say so clearly.",
                    if files.is_empty() { "(xem review_changes)".to_string() } else { files.join(", ") }
                );
                emit(app.as_ref(), json!({"type": "review_start", "files": files}));
                let report = run_subagent(app.as_ref(), &state, &cfg, &root, &review_task, "reviewer", auto_approve);
                emit(app.as_ref(), json!({"type": "review_end", "report": report.chars().take(6000).collect::<String>()}));
                messages.push(json!({"role": "user", "content": format!("[Rà soát độc lập từ reviewer]\n{}\n\nHãy xử lý các vấn đề nghiêm trọng (nếu có) rồi báo lại ngắn gọn cho người dùng.", report.trim())}));
                continue 'outer;
            }
            break 'outer;
        }
        if !content.trim().is_empty() {
            emit(
                app.as_ref(),
                json!({"type": "assistant", "text": content.trim(), "final": false}),
            );
        }
        messages.push(json!({
            "role": "assistant",
            "content": content,
            "tool_calls": tool_calls,
        }));
        struct PreparedCall {
            tc_id: String,
            name: String,
            targs: Value,
            parse_err: Option<String>,
            pre_ok: bool,
        }
        let mut prepared: Vec<PreparedCall> = Vec::new();
        for (idx, tc) in tool_calls.iter().enumerate() {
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
            emit(app.as_ref(), json!({"type": "tool_start", "id": tc_id, "name": name, "args": targs}));
            prepared.push(PreparedCall { tc_id, name, targs, parse_err, pre_ok: false });
        }
        // Hoi nguoi dung: luon hoi khi xoa tep / dieu khien chuot-ban phim / dang GitHub Pages;
        // lenh nguy hiem bi chan; lenh rui ro hoac ra ngoai du an luon hoi
        // (ke ca khi bat Tu chay lenh); lenh thuong hoi khi chua bat Tu chay lenh.
        for p in prepared.iter_mut() {
            if p.parse_err.is_some() {
                continue;
            }
            let is_delete = p.name == "delete_path";
            let is_shell = p.name == "run_command" || p.name == "start_background_command";
            let is_ui = matches!(p.name.as_str(), "ui_click" | "ui_set_text");
            let is_pc = (p.name.starts_with("pc_") && p.name != "pc_screenshot") || is_ui;
            let is_admin = p.name == "run_as_admin";
            let is_pages = p.name == "publish_github_pages";
            let is_gh = p.name == "github_api"
                && p.targs.get("method").and_then(|v| v.as_str()).unwrap_or("GET").trim().to_uppercase() != "GET";
            let is_app_write = matches!(p.name.as_str(), "notion_create_page" | "slack_post_message" | "gmail_send");
            if !is_delete && !is_shell && !is_pc && !is_pages && !is_gh && !is_app_write && !is_admin {
                continue;
            }
            if ctx.stop.load(Ordering::SeqCst) {
                break;
            }
            let prompt = if is_delete {
                format!(
                    "Xoá vĩnh viễn tệp: {}",
                    p.targs.get("path").and_then(|v| v.as_str()).unwrap_or("")
                )
            } else if is_pc {
                if is_ui { uia::describe_action(&p.name, &p.targs) } else { pc::describe_action(&p.name, &p.targs) }
            } else if is_admin {
                uia::describe_action(&p.name, &p.targs)
            } else if is_pages {
                github::describe_action(&p.targs)
            } else if is_gh {
                github::describe_api(&p.targs)
            } else if is_app_write {
                oauth::describe_write(&p.name, &p.targs)
            } else {
                p.targs.get("command").and_then(|v| v.as_str()).unwrap_or("").to_string()
            };
            let mut reason: Option<String> = None;
            if is_shell {
                match command_guard(&root, &prompt) {
                    CommandGuard::Block(r) => {
                        p.parse_err = Some(format!(
                            "LỖI: lệnh bị chặn vì nguy hiểm ({r}). Hãy tìm cách khác an toàn hơn và nói rõ với người dùng."
                        ));
                        continue;
                    }
                    CommandGuard::Confirm(r) => reason = Some(r),
                    CommandGuard::Safe => {
                        if auto_approve {
                            continue;
                        }
                    }
                }
            } else if is_pc {
                reason = Some(if is_ui { "bấm nút / nhập chữ vào ứng dụng trên máy tính của bạn".to_string() } else { "điều khiển chuột và bàn phím trên màn hình máy tính của bạn".to_string() });
            } else if is_admin {
                reason = Some("chạy lệnh với quyền quản trị (Windows sẽ hỏi UAC)".to_string());
            } else if is_pages {
                // Kiem tra truoc de khong hoi xac nhan khi thu muc khong the dang.
                let folder = p.targs.get("folder").and_then(|v| v.as_str()).unwrap_or("").trim();
                let folder = if folder.is_empty() { "." } else { folder };
                match resolve_in_root(&root, folder) {
                    Ok(src) if src.is_dir() && src.join("index.html").is_file() => {
                        reason = Some("đẩy trang web công khai lên GitHub của bạn".to_string());
                    }
                    Ok(src) if src.is_dir() => {
                        p.parse_err = Some(format!(
                            "LỖI: thư mục '{folder}' không có tệp index.html. GitHub Pages cần index.html ở gốc thư mục đăng."
                        ));
                        continue;
                    }
                    Ok(_) => {
                        p.parse_err = Some(format!("LỖI: '{folder}' không phải là thư mục."));
                        continue;
                    }
                    Err(e) => {
                        p.parse_err = Some(format!("LỖI: {e}"));
                        continue;
                    }
                }
            } else if is_gh {
                reason = Some("gọi GitHub API có thể thay đổi dữ liệu trên GitHub của bạn".to_string());
            } else if is_app_write {
                reason = Some("gửi email / đăng tin nhắn / tạo dữ liệu trên ứng dụng đã kết nối".to_string());
            }
            if confirm_command(app.as_ref(), &state, &prompt, reason.as_deref()) {
                p.pre_ok = true;
                if is_shell {
                    ctx.approve_command(&prompt);
                }
            } else if is_delete {
                p.parse_err = Some(
                    "Người dùng đã từ chối xoá tệp này. Không được xoá bằng cách khác; hãy hỏi người dùng."
                        .to_string(),
                );
            } else if is_pc {
                p.parse_err = Some(
                    "Người dùng đã từ chối thao tác điều khiển máy tính này. Không được làm lại khi chưa hỏi người dùng."
                        .to_string(),
                );
            } else if is_pages {
                p.parse_err = Some(
                    "Người dùng đã từ chối đăng trang lên GitHub Pages. Không được tự đẩy lên; hãy hỏi người dùng."
                        .to_string(),
                );
            } else if is_gh || is_app_write || is_admin {
                p.parse_err = Some(
                    "Người dùng đã từ chối thao tác ghi/gửi/quyền quản trị này. Không được làm lại khi chưa hỏi người dùng."
                        .to_string(),
                );
            } else {
                p.parse_err = Some(match &reason {
                    Some(r) => format!("Người dùng đã từ chối chạy lệnh này (lý do: {r}). Hãy hỏi họ cách khác."),
                    None => "Người dùng đã từ chối chạy lệnh này. Hãy hỏi họ cách khác.".to_string(),
                });
            }
        }
        if ctx.stop.load(Ordering::SeqCst) {
            emit(app.as_ref(), json!({"type": "stopped"}));
            break 'outer;
        }
        let mut results: Vec<Option<(String, bool, f64)>> = vec![None; prepared.len()];
        if prepared.len() == 1 {
            let p = &prepared[0];
            let started = Instant::now();
            let (result, ok) = match &p.parse_err {
                Some(err) => (err.clone(), false),
                None => exec_tool_effect(app.as_ref(), &state, &root, &p.name, &p.targs, auto_approve || p.pre_ok),
            };
            let duration = started.elapsed().as_secs_f64();
            emit(
                app.as_ref(),
                json!({
                    "type": "tool_end",
                    "id": p.tc_id,
                    "name": p.name,
                    "args": p.targs,
                    "result": result,
                    "ok": ok,
                    "duration": duration
                }),
            );
            results[0] = Some((result, ok, duration));
        } else if !prepared.is_empty() {
            let mut handles = Vec::new();
            for p in prepared.iter() {
                let app_c = app.clone();
                let state_c = state.clone();
                let root_c = root.clone();
                let ctx_c = ctx.clone();
                let sub_c = current_sub();
                let name = p.name.clone();
                let targs = p.targs.clone();
                let tc_id = p.tc_id.clone();
                let parse_err = p.parse_err.clone();
                let allow = auto_approve || p.pre_ok;
                handles.push(thread::spawn(move || {
                    let _scope = CtxScope::enter_full(ctx_c, sub_c);
                    let started = Instant::now();
                    let (result, ok) = match parse_err {
                        Some(err) => (err, false),
                        None => exec_tool_effect(app_c.as_ref(), &state_c, &root_c, &name, &targs, allow),
                    };
                    let duration = started.elapsed().as_secs_f64();
                    emit(
                        app_c.as_ref(),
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
                    (result, ok, duration)
                }));
            }
            for (i, h) in handles.into_iter().enumerate() {
                results[i] = Some(h.join().unwrap_or_else(|_| {
                    ("LỖI: công cụ bị lỗi khi chạy song song.".to_string(), false, 0.0)
                }));
            }
        }
        let mut batch_edited = false;
        let mut batch_reviewed = false;
        let mut check_passed = false;
        let mut check_bad = false;
        let mut check_tried = false;
        let mut shot_paths: Vec<String> = Vec::new();
        for (p, r) in prepared.iter().zip(results.into_iter()) {
            let (result, ok, _dur) = r.unwrap_or_else(|| ("LỖI: không có kết quả.".to_string(), false, 0.0));
            match p.name.as_str() {
                "write_file" | "replace_in_file" if ok => batch_edited = true,
                "review_changes" if ok => batch_reviewed = true,
                "run_checks" => {
                    if result.starts_with("KẾT QUẢ KIỂM TRA: ĐẠT") {
                        check_tried = true;
                        check_passed = true;
                    } else if result.starts_with("KẾT QUẢ KIỂM TRA: LỖI") {
                        check_tried = true;
                        check_bad = true;
                    } else if result.starts_with("KHÔNG TÌM THẤY") || result.starts_with("KẾT QUẢ KIỂM TRA: KHÔNG CHẠY ĐƯỢC") {
                        check_tried = true;
                    }
                }
                "run_command" => {
                    let cmd = p.targs.get("command").and_then(|v| v.as_str()).unwrap_or("");
                    if is_check_command(cmd) {
                        if result.starts_with("[exit code 0]") {
                            check_tried = true;
                            check_passed = true;
                        } else if result.starts_with("[exit code ") || result.starts_with("LỖI: lệnh chạy quá") {
                            check_tried = true;
                            check_bad = true;
                        } else if result.contains("Người dùng đã từ chối") || result.contains("người dùng đã dừng lệnh") {
                            check_tried = true;
                        }
                    }
                }
                _ => {}
            }
            if (p.name == "browser_screenshot" || p.name == "pc_screenshot") && ok {
                if let Some(sp) = screenshot_path_from_result(&result) {
                    shot_paths.push(sp.to_string());
                }
            }
            messages.push(json!({
                "role": "tool",
                "tool_call_id": p.tc_id,
                "content": result
            }));
        }
        for sp in shot_paths {
            push_screenshot_message(&mut messages, &sp);
        }
        if batch_edited {
            edited_any = true;
            reviewed = false;
            check_attempted = false;
            check_failed = false;
        }
        if batch_reviewed && !batch_edited {
            reviewed = true;
        }
        if !batch_edited && check_tried {
            check_attempted = true;
            if check_bad {
                check_failed = true;
            } else if check_passed {
                check_failed = false;
            }
        }
        if ctx.stop.load(Ordering::SeqCst) {
            emit(app.as_ref(), json!({"type": "stopped"}));
            break 'outer;
        }
    }

    if !had_error && !ctx.stop.load(Ordering::SeqCst) && !final_text.is_empty() {
        let items = generate_suggestions(&cfg, &text, &final_text);
        if !items.is_empty() {
            emit(app.as_ref(), json!({"type": "suggestions", "items": items}));
        }
    }
    let undo_ready = {
        let guard = ctx.undo.lock().unwrap();
        match guard.as_ref() {
            Some(run) if !run.entries.is_empty() => {
                save_undo_manifest(run);
                Some((
                    run.id.clone(),
                    run.entries.iter().map(|e| e.path.clone()).collect::<Vec<_>>(),
                ))
            }
            _ => None,
        }
    };
    if let Some((id, files)) = undo_ready {
        emit(app.as_ref(), json!({"type": "undo_ready", "id": id, "files": files}));
    }
    send_history(app.as_ref(), &messages);
    state.finish_run(&ctx.chat_id);
    emit(app.as_ref(), json!({"type": "done"}));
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
        "web_enabled": cfg.web_enabled,
        "web_port": cfg.web_port,
        "autostart": autostart_enabled(),
        "max_chat_tokens": cfg.max_chat_tokens,
        "max_requests_per_minute": cfg.max_requests_per_minute,
        "max_concurrent_requests": cfg.max_concurrent_requests,
        "max_requests_per_retry": cfg.max_requests_per_retry,
        "max_request_body_bytes": cfg.max_request_body_bytes,
        "enable_context_trim": cfg.enable_context_trim,
        "context_trim_percent": cfg.context_trim_percent,
        "approve_file_changes": cfg.approve_file_changes,
        "auto_self_review": cfg.auto_self_review,
        "enable_schedules": cfg.enable_schedules,
    })
}

#[tauri::command]
fn save_settings(
    state: State<'_, AppState>,
    base_url: String,
    api_key: String,
    model: String,
    reasoning: Option<String>,
    max_chat_tokens: Option<u64>,
    max_requests_per_minute: Option<u32>,
    max_concurrent_requests: Option<u32>,
    max_requests_per_retry: Option<u32>,
    max_request_body_bytes: Option<u64>,
    enable_context_trim: Option<bool>,
    context_trim_percent: Option<u32>,
    approve_file_changes: Option<bool>,
    auto_self_review: Option<bool>,
    enable_schedules: Option<bool>,
) -> Result<Value, String> {
    let mut cfg = load_config();
    cfg.base_url = if base_url.trim().is_empty() { DEFAULT_BASE_URL.to_string() } else { base_url.trim().trim_end_matches('/').to_string() };
    cfg.api_key = api_key.trim().to_string();
    cfg.model = model.trim().to_string();
    if let Some(r) = reasoning {
        cfg.reasoning = clean_reasoning(&r);
    }
    if let Some(m) = max_chat_tokens {
        cfg.max_chat_tokens = m.min(1_000_000_000);
    }
    if let Some(v) = max_requests_per_minute {
        cfg.max_requests_per_minute = v.clamp(1, 2000);
    }
    if let Some(v) = max_concurrent_requests {
        cfg.max_concurrent_requests = v.clamp(1, 64);
    }
    if let Some(v) = max_requests_per_retry {
        cfg.max_requests_per_retry = v.clamp(1, 8);
    }
    if let Some(v) = max_request_body_bytes {
        cfg.max_request_body_bytes = v.clamp(64_000, 50_000_000);
    }
    if let Some(v) = enable_context_trim {
        cfg.enable_context_trim = v;
    }
    if let Some(v) = context_trim_percent {
        cfg.context_trim_percent = v.clamp(20, 95);
    }
    if let Some(v) = approve_file_changes {
        cfg.approve_file_changes = v;
    }
    if let Some(v) = auto_self_review {
        cfg.auto_self_review = v;
    }
    if let Some(v) = enable_schedules {
        cfg.enable_schedules = v;
    }
    let cur = current_root(&state);
    if !git::is_worktree_path(&cur) {
        cfg.root = cur.to_string_lossy().to_string();
    }
    save_config(&cfg)?;
    Ok(json!({
        "base_url": cfg.base_url,
        "api_key": cfg.api_key,
        "model": cfg.model,
        "reasoning": cfg.reasoning,
        "max_chat_tokens": cfg.max_chat_tokens,
        "max_requests_per_minute": cfg.max_requests_per_minute,
        "max_concurrent_requests": cfg.max_concurrent_requests,
        "max_requests_per_retry": cfg.max_requests_per_retry,
        "max_request_body_bytes": cfg.max_request_body_bytes,
        "enable_context_trim": cfg.enable_context_trim,
        "context_trim_percent": cfg.context_trim_percent,
        "approve_file_changes": cfg.approve_file_changes,
        "auto_self_review": cfg.auto_self_review,
        "enable_schedules": cfg.enable_schedules
    }))
}

#[tauri::command]
fn list_templates() -> Value {
    templates::list_json()
}

#[tauri::command]
fn create_template_project(state: State<'_, AppState>, template: String, name: String, parent: String) -> Result<Value, String> {
    let _ = state;
    let parent_raw = parent.trim();
    if parent_raw.is_empty() {
        return Err("Chọn thư mục cha cho dự án.".into());
    }
    let parent_dir = PathBuf::from(parent_raw)
        .canonicalize()
        .map_err(|_| format!("Thư mục cha không tồn tại: {parent_raw}"))?;
    if !parent_dir.is_dir() {
        return Err(format!("Không phải là thư mục: {parent_raw}"));
    }
    let name = templates::valid_name(&name)?;
    let dest = parent_dir.join(&name);
    let files = templates::scaffold(&template, &name, &dest)?;
    let full = dest.canonicalize().unwrap_or(dest);
    Ok(json!({
        "path": full.to_string_lossy(),
        "name": name,
        "template": template,
        "files": files
    }))
}

#[tauri::command]
fn list_shares() -> Value {
    shares::list_json()
}

#[tauri::command]
fn revoke_share(id: String) -> bool {
    shares::revoke(&id)
}

#[tauri::command]
fn get_mcp_servers() -> Value {
    let raw = fs::read_to_string(mcp::config_path())
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok());
    let servers = raw
        .as_ref()
        .and_then(|v| v.get("servers"))
        .filter(|v| v.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}));
    json!({"servers": servers, "path": mcp::config_path().to_string_lossy()})
}

#[tauri::command]
fn save_mcp_servers(servers: Value) -> Result<Value, String> {
    if !servers.is_object() {
        return Err("Danh sách server MCP không hợp lệ.".into());
    }
    let mut doc = fs::read_to_string(mcp::config_path())
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .unwrap_or_else(|| json!({}));
    if !doc.is_object() {
        doc = json!({});
    }
    doc["servers"] = servers.clone();
    if doc.get("_huong_dan").is_none() {
        doc["_huong_dan"] = json!("Moi server MCP (stdio): command, args (mang), env (doi tuong), disabled (true/false).");
    }
    fs::create_dir_all(mcp::config_dir()).map_err(|e| format!("Không tạo được thư mục cấu hình: {e}"))?;
    let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
    fs::write(mcp::config_path(), text + "\n").map_err(|e| format!("Không ghi được mcp.json: {e}"))?;
    mcp::reset_all();
    Ok(servers)
}

#[tauri::command]
async fn browser_live() -> Value {
    tauri::async_runtime::spawn_blocking(net::browser_live)
        .await
        .unwrap_or_else(|_| json!({"frame": "", "running": false, "title": "", "url": "", "errors": []}))
}

#[tauri::command]
fn gh_status() -> Value {
    github::auth_status()
}

#[tauri::command]
async fn gh_login_start() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(github::login_start)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn oauth_status() -> Value {
    oauth::status()
}

#[tauri::command]
fn oauth_save(key: String, client_id: String, client_secret: String) -> Result<Value, String> {
    oauth::save_client(&key, &client_id, &client_secret)
}

#[tauri::command]
fn oauth_connect(key: String) -> Result<Value, String> {
    oauth::start(&key)
}

#[tauri::command]
fn oauth_guided(key: String, open_console: Option<bool>) -> Result<Value, String> {
    oauth::guided_start(&key, open_console.unwrap_or(false))
}

#[tauri::command]
fn oauth_disconnect(key: String) -> Result<Value, String> {
    oauth::disconnect(&key)
}

#[tauri::command]
async fn tts_voices() -> Value {
    tauri::async_runtime::spawn_blocking(media::tts_voices)
        .await
        .unwrap_or_else(|_| json!({"ok": false, "voices": [], "error": "Không đọc được danh sách giọng"}))
}

#[tauri::command]
async fn tts_speak(text: String, voice: Option<String>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || media::tts_speak_to(&text, voice.as_deref().unwrap_or(""), None))
        .await
        .map_err(|e| e.to_string())?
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
    if !git::is_worktree_path(&full) {
        cfg.root = full.to_string_lossy().to_string();
        let _ = save_config(&cfg);
    }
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
fn preview_document(state: State<'_, AppState>, path: String) -> Result<Value, String> {
    let root = current_root(&state);
    let full = resolve_in_root(&root, &path)?;
    if !full.is_file() {
        return Err("Không tìm thấy tệp".into());
    }
    let kind = artifacts::kind_of(&full).ok_or_else(|| "Định dạng này không có khung xem trước.".to_string())?;
    let html = artifacts::load_preview(&artifact_sidecar(&full))?;
    Ok(json!({"kind": kind, "html": html}))
}

#[tauri::command]
fn edit_document(state: State<'_, AppState>, args: Value) -> Result<Value, String> {
    let root = current_root(&state);
    let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if path.is_empty() {
        return Err("Thiếu đường dẫn tài liệu.".into());
    }
    let full = resolve_in_root(&root, &path)?;
    if !full.is_file() {
        return Err(format!("Không tìm thấy tài liệu '{path}'."));
    }
    if artifacts::kind_of(&full).is_none() {
        return Err("Chỉ sửa được tệp .docx, .xlsx, .pptx hoặc .pdf.".into());
    }
    let sidecar = artifact_sidecar(&full);
    let msg = artifacts::edit_document(&full, &sidecar, &args)?;
    let rel = full
        .strip_prefix(&root)
        .map(|r| r.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| path.clone());
    let html = artifacts::load_preview(&sidecar).unwrap_or_default();
    let kind = artifacts::kind_of(&full).unwrap_or("docx");
    Ok(json!({"ok": true, "path": rel, "kind": kind, "message": msg, "html": html}))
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
fn read_image_file(state: State<'_, AppState>, path: String) -> Result<Value, String> {
    let root = current_root(&state);
    let full = resolve_in_root(&root, &path)?;
    if !full.is_file() {
        return Err("Không tìm thấy tệp".into());
    }
    let mime = image_mime(&full).ok_or_else(|| "Tệp này không phải ảnh xem được.".to_string())?;
    let size = fs::metadata(&full).map(|m| m.len()).unwrap_or(0);
    if size > 25_000_000 {
        return Err("Ảnh quá lớn để xem trước (tối đa 25 MB).".into());
    }
    let bytes = fs::read(&full).map_err(|e| format!("Không đọc được ảnh: {e}"))?;
    Ok(json!({"data_url": format!("data:{mime};base64,{}", b64_encode(&bytes)), "size": size}))
}

#[tauri::command]
fn send_message(app: AppHandle, state: State<'_, AppState>, text: String, history: Vec<Value>, attachments: Vec<Value>, auto_approve: bool, chat_id: Option<String>) -> Result<(), String> {
    let cfg = load_config();
    if cfg.api_key.trim().is_empty() {
        return Err("Chưa có API Key. Mở Cài đặt để nhập API Key.".into());
    }
    if cfg.model.trim().is_empty() {
        return Err("Chưa chọn model. Mở Cài đặt để chọn model.".into());
    }
    let cid = chat_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "default".to_string());
    let ctx = state.start_run(&cid)?;
    let root = current_root(&state);
    let st = state.inner().clone();
    thread::spawn(move || {
        run_agent(Some(app), st, cfg, root, history, text, attachments, auto_approve, ctx);
    });
    Ok(())
}

#[tauri::command]
fn stop_agent(state: State<'_, AppState>, chat_id: Option<String>) {
    match chat_id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        Some(cid) => state.cancel_run(&cid),
        None => {
            for cid in state.running_chat_ids() {
                state.cancel_run(&cid);
            }
        }
    }
}

#[tauri::command]
fn stop_subagent(state: State<'_, AppState>, id: String) -> bool {
    let _ = state;
    cancel_subagent(id.trim())
}

#[tauri::command]
fn get_running(state: State<'_, AppState>) -> Vec<String> {
    state.running_chat_ids()
}

#[tauri::command]
fn answer_confirm(state: State<'_, AppState>, ok: bool, chat_id: Option<String>, request_id: Option<u64>) {
    answer_confirm_for(&state, chat_id.as_deref(), request_id, ok);
}

#[tauri::command]
fn answer_question(state: State<'_, AppState>, answer: String, chat_id: Option<String>, request_id: Option<u64>) {
    answer_question_for(&state, chat_id.as_deref(), request_id, answer);
}

#[tauri::command]
fn notify_user(app: AppHandle, title: String, body: String) {
    use tauri_plugin_notification::NotificationExt;
    let _ = app.notification().builder().title(title).body(body).show();
}

// ---------------------------------------------------------------------------
// Ky nang va luat: lenh cho giao dien Cai dat
// ---------------------------------------------------------------------------

fn skill_json(s: &Skill) -> Value {
    json!({
        "name": s.name,
        "description": s.description,
        "body": s.body,
        "enabled": s.enabled,
        "source": s.source,
    })
}

#[tauri::command]
fn list_skills(state: State<'_, AppState>) -> Vec<Value> {
    let root = current_root(&state);
    load_skills_all(&root).iter().map(skill_json).collect()
}

#[tauri::command]
fn save_skill(
    state: State<'_, AppState>,
    name: String,
    description: String,
    body: String,
    enabled: bool,
    source: Option<String>,
) -> Result<Value, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Thiếu tên kỹ năng.".into());
    }
    if body.trim().is_empty() {
        return Err("Thiếu nội dung hướng dẫn của kỹ năng.".into());
    }
    let root = current_root(&state);
    let is_project = source.as_deref().map(|s| s.trim().eq_ignore_ascii_case("project")).unwrap_or(false);
    let dir = if is_project { root.join(".dyllo").join("skills") } else { config_dir().join("skills") };
    fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục kỹ năng: {e}"))?;
    let mut existing: Vec<Skill> = Vec::new();
    load_skills_in_dir(&dir, if is_project { "project" } else { "global" }, &mut existing, true);
    let target = if let Some(found) = existing.iter().find(|s| s.name.eq_ignore_ascii_case(name)) {
        found.path.clone()
    } else {
        let mut path = dir.join(format!("{}.md", skill_slug(name)));
        let mut n = 2;
        while path.exists() {
            path = dir.join(format!("{}-{}.md", skill_slug(name), n));
            n += 1;
        }
        path
    };
    let content = render_skill_file(name, &description, &body, enabled);
    fs::write(&target, content).map_err(|e| format!("Không ghi được tệp kỹ năng: {e}"))?;
    let mut s = parse_skill_file(&target, name).ok_or_else(|| "Không đọc lại được kỹ năng vừa lưu.".to_string())?;
    s.source = if is_project { "project".to_string() } else { "global".to_string() };
    Ok(skill_json(&s))
}

#[tauri::command]
fn delete_skill(state: State<'_, AppState>, name: String, source: Option<String>) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Thiếu tên kỹ năng.".into());
    }
    let root = current_root(&state);
    let is_project = source.as_deref().map(|s| s.trim().eq_ignore_ascii_case("project")).unwrap_or(false);
    let dir = if is_project { root.join(".dyllo").join("skills") } else { config_dir().join("skills") };
    let mut existing: Vec<Skill> = Vec::new();
    load_skills_in_dir(&dir, if is_project { "project" } else { "global" }, &mut existing, true);
    let found = existing.iter().find(|s| s.name.eq_ignore_ascii_case(name));
    let Some(found) = found else {
        return Err(format!("Không tìm thấy kỹ năng '{name}' trong nhóm này."));
    };
    fs::remove_file(&found.path).map_err(|e| format!("Không xoá được tệp kỹ năng: {e}"))?;
    Ok(())
}

#[tauri::command]
fn skills_sync(mode: String) -> String {
    match mode.trim().to_lowercase().as_str() {
        "push" => github::skills_push(),
        "pull" => github::skills_pull(),
        _ => "LỖI: mode phải là push hoặc pull.".into(),
    }
}

fn rule_json(r: &Rule, source: &str) -> Value {
    json!({
        "name": r.name,
        "when": r.when,
        "tool": r.tools.join(", "),
        "match": r.match_text,
        "action": r.action,
        "message": r.message,
        "run": r.run,
        "timeout_seconds": r.timeout_secs,
        "enabled": r.enabled,
        "source": source,
    })
}

#[tauri::command]
fn get_rules(state: State<'_, AppState>) -> Value {
    let root = current_root(&state);
    let (rules, errors) = load_all_rules(&root);
    let out: Vec<Value> = rules.iter().map(|r| rule_json(r, &r.source)).collect();
    json!({"rules": out, "errors": errors})
}

fn rule_to_saved_json(v: &Value) -> Value {
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    let enabled = match v.get("enabled") {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(x)) => !matches!(x.trim().to_lowercase().as_str(), "false" | "0" | "no" | "off"),
        Some(Value::Number(n)) => n.as_i64().unwrap_or(1) != 0,
        _ => true,
    };
    let timeout_secs = v.get("timeout_seconds").and_then(|x| x.as_u64()).unwrap_or(60).clamp(1, 300);
    json!({
        "name": s("name"),
        "when": if s("when").is_empty() { "before".to_string() } else { s("when") },
        "tool": if s("tool").is_empty() { "*".to_string() } else { s("tool") },
        "match": s("match"),
        "action": if s("action").is_empty() { "note".to_string() } else { s("action") },
        "message": s("message"),
        "run": s("run"),
        "timeout_seconds": timeout_secs,
        "enabled": enabled,
    })
}

#[tauri::command]
fn save_rules(state: State<'_, AppState>, rules: Vec<Value>, source: Option<String>) -> Result<Value, String> {
    let root = current_root(&state);
    let is_project = source.as_deref().map(|s| s.trim().eq_ignore_ascii_case("project")).unwrap_or(false);
    let path = if is_project { root.join(".dyllo").join("rules.json") } else { config_dir().join("rules.json") };
    let mut saved: Vec<Value> = Vec::new();
    for (i, v) in rules.iter().enumerate() {
        let item = rule_to_saved_json(v);
        let action = item.get("action").and_then(|x| x.as_str()).unwrap_or("");
        if action != "block" && action != "run" && action != "note" {
            return Err(format!("Luật #{} có hành động không hợp lệ (chỉ nhận block, run, note).", i + 1));
        }
        if action == "run" && item.get("run").and_then(|x| x.as_str()).unwrap_or("").is_empty() {
            return Err(format!("Luật #{} có hành động run nhưng thiếu lệnh run.", i + 1));
        }
        saved.push(item);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Không tạo được thư mục luật: {e}"))?;
    }
    let text = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| format!("Không ghi được tệp luật: {e}"))?;
    Ok(get_rules(state))
}

#[tauri::command]
fn test_rule(state: State<'_, AppState>, rule: Value, tool: String, args: Value) -> Value {
    let _ = state;
    let Some(r) = parse_rule_item(&rule, 0) else {
        return json!({"ok": false, "error": "Luật chưa hợp lệ: cần hành động block/run/note và lệnh run nếu chọn run."});
    };
    let tool = tool.trim();
    let tool_ok = !tool.is_empty();
    let matches = tool_ok && rule_matches(&r, tool, &args);
    let mut note = String::new();
    if !r.enabled {
        note.push_str("Luật đang tắt nên sẽ không chạy thật. ");
    }
    if !tool_ok {
        note.push_str("Thiếu tên công cụ để thử. ");
    } else if matches {
        note.push_str(&format!("Luật khớp với công cụ {tool}: sẽ {} khi {} thao tác.", match r.action.as_str() {
            "block" => "chặn",
            "run" => "chạy lệnh kiểm tra",
            _ => "ghi chú",
        }, if r.when == "after" { "sau" } else if r.when == "both" { "trước và sau" } else { "trước" }));
    } else {
        let tool_match = r.tools.iter().any(|t| t == "*" || t == tool);
        if !tool_match {
            note.push_str(&format!("Không khớp: luật chỉ áp dụng cho công cụ '{}', không áp dụng cho '{tool}'.", r.tools.join(", ")));
        } else if !r.match_text.is_empty() {
            note.push_str(&format!("Không khớp: nội dung tham số không chứa từ khoá '{}' (không phân biệt hoa thường).", r.match_text));
        } else {
            note.push_str("Không khớp.");
        }
    }
    json!({
        "ok": true,
        "matches": matches,
        "enabled": r.enabled,
        "when": r.when,
        "action": r.action,
        "message": r.message,
        "run": r.run,
        "note": note.trim(),
    })
}

#[tauri::command]
fn load_chats(state: State<'_, AppState>) -> Vec<Value> {
    state.inner.chats.lock().unwrap().clone()
}

#[tauri::command]
fn store_chats(state: State<'_, AppState>, chats: Vec<Value>) {
    *state.inner.chats.lock().unwrap() = chats;
    persist_chats(&state);
    bus_broadcast(&json!({"type": "chats_changed"}));
}

#[tauri::command]
fn server_info(state: State<'_, AppState>) -> Value {
    server::info(&state)
}

#[tauri::command]
async fn tunnel_start(app: AppHandle) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || server::tunnel_start(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn tunnel_stop() {
    server::tunnel_stop();
}

#[tauri::command]
fn serveo_register() -> Result<(), String> {
    let url = server::serveo_register_url();
    if url.is_empty() {
        return Err("Chưa có liên kết đăng ký Serveo. Hãy bấm “Bật truy cập từ xa” trước.".to_string());
    }
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "", url.as_str()]);
        no_window(&mut cmd).spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn open_config_dir() -> Result<(), String> {
    let dir = config_dir();
    let _ = fs::create_dir_all(&dir);
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", ""]).arg(&dir);
        no_window(&mut cmd).spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Tu chay cung Windows
// ---------------------------------------------------------------------------

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "Dyllo Agent";

fn autostart_enabled() -> bool {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("reg");
        cmd.args(["query", RUN_KEY, "/v", RUN_NAME]);
        no_window(&mut cmd);
        return cmd.output().map(|o| o.status.success()).unwrap_or(false);
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn apply_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| format!("Không tìm thấy tệp app: {e}"))?;
        let val = format!("\"{}\" --tray", exe.to_string_lossy());
        let mut cmd = Command::new("reg");
        if enabled {
            cmd.args(["add", RUN_KEY, "/v", RUN_NAME, "/t", "REG_SZ", "/d", &val, "/f"]);
        } else {
            cmd.args(["delete", RUN_KEY, "/v", RUN_NAME, "/f"]);
        }
        no_window(&mut cmd);
        let out = cmd.output().map_err(|e| format!("Không chạy được reg.exe: {e}"))?;
        if enabled && !out.status.success() {
            return Err(format!("Không ghi được khóa tự chạy: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
    }
    Ok(())
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<bool, String> {
    apply_autostart(enabled)?;
    let mut cfg = load_config();
    cfg.autostart = enabled;
    let _ = save_config(&cfg);
    Ok(autostart_enabled())
}

// ---------------------------------------------------------------------------
// Tu cap nhat qua GitHub Releases
// ---------------------------------------------------------------------------

const UPDATE_REPO: &str = "phongdolly/Dyllo-Agent";
const UPDATE_PREFIX: &str = "https://github.com/phongdolly/Dyllo-Agent/releases/download/";

fn parse_ver(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .take(4)
        .filter_map(|s| s.parse::<u64>().ok())
        .collect()
}

fn version_newer(latest: &str, current: &str) -> bool {
    let a = parse_ver(latest);
    let b = parse_ver(current);
    if a.is_empty() {
        return false;
    }
    for i in 0..a.len().max(b.len()) {
        let x = *a.get(i).unwrap_or(&0);
        let y = *b.get(i).unwrap_or(&0);
        if x != y {
            return x > y;
        }
    }
    false
}

fn check_update_impl() -> Result<Value, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(25))
        .build();
    let url = format!("https://api.github.com/repos/{UPDATE_REPO}/releases/latest");
    let resp = agent
        .get(&url)
        .set("User-Agent", &format!("Dyllo-Agent/{VERSION}"))
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(c, _) => format!("GitHub trả lỗi HTTP {c}"),
            other => format!("Không kết nối được GitHub: {other}"),
        })?;
    let data: Value = resp.into_json().map_err(|e| format!("Dữ liệu GitHub không hợp lệ: {e}"))?;
    let tag = data.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let latest = tag.trim_start_matches(['v', 'V']).to_string();
    let notes = data.get("body").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let mut dl = String::new();
    let mut size = 0u64;
    if let Some(arr) = data.get("assets").and_then(|v| v.as_array()) {
        for a in arr {
            let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
            if name.ends_with("_x64-setup.exe") {
                dl = a.get("browser_download_url").and_then(|v| v.as_str()).unwrap_or("").to_string();
                size = a.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                break;
            }
        }
    }
    let has = !latest.is_empty() && version_newer(&latest, VERSION);
    if has && (!dl.starts_with(UPDATE_PREFIX) || !dl.ends_with(".exe")) {
        return Err("Bản mới chưa có tệp cài đặt hợp lệ.".to_string());
    }
    Ok(json!({
        "current": VERSION,
        "latest": latest,
        "has_update": has,
        "url": dl,
        "size": size,
        "notes": notes
    }))
}

#[tauri::command]
async fn check_update() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(check_update_impl)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn install_update(app: AppHandle, url: String) -> Result<(), String> {
    if !url.starts_with(UPDATE_PREFIX) || !url.ends_with(".exe") {
        return Err("Liên kết cập nhật không hợp lệ.".to_string());
    }
    let setup = std::env::temp_dir().join("DylloAgent-update-setup.exe");
    let _ = fs::remove_file(&setup);
    let p2 = setup.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(20))
            .timeout(Duration::from_secs(300))
            .build();
        let resp = agent
            .get(&url)
            .set("User-Agent", &format!("Dyllo-Agent/{VERSION}"))
            .call()
            .map_err(|e| match e {
                ureq::Error::Status(c, _) => format!("Tải bản mới lỗi HTTP {c}"),
                other => format!("Không tải được bản mới: {other}"),
            })?;
        let mut reader = resp.into_reader();
        let mut f = fs::File::create(&p2).map_err(|e| format!("Không tạo được tệp tạm: {e}"))?;
        let n = std::io::copy(&mut reader, &mut f).map_err(|e| format!("Tải bản mới bị lỗi: {e}"))?;
        if n < 500_000 {
            return Err("Tệp cài đặt tải về không đủ lớn.".to_string());
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let setup_s = setup.to_string_lossy().to_string();
    let app_s = exe.to_string_lossy().to_string();
    // Cho app tat han, chay setup im lang, roi mo lai app. Dung tep .cmd de khong loi dau nhay.
    let bat = std::env::temp_dir().join("DylloAgent-update.cmd");
    let bat_body = format!(
        "@echo off\r\nping -n 3 127.0.0.1 >nul\r\n\"{}\" /S\r\nping -n 3 127.0.0.1 >nul\r\nstart \"\" \"{}\"\r\ndel /q \"{}\"\r\n",
        setup_s, app_s, setup_s
    );
    fs::write(&bat, bat_body).map_err(|e| format!("Không tạo được tệp cập nhật: {e}"))?;
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.arg("/C")
            .arg(&bat)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        no_window(&mut cmd)
            .spawn()
            .map_err(|e| format!("Không chạy được trình cài đặt: {e}"))?;
    }
    server::shutdown();
    std::thread::sleep(Duration::from_millis(600));
    app.exit(0);
    Ok(())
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
    // CLI mode: neu goi kem tham so dieu khien tu terminal, chay CLI roi thoat (khong mo cua so).
    let args: Vec<String> = std::env::args().skip(1).collect();
    if cli::is_cli_invocation(&args) {
        std::process::exit(cli::run(&args));
    }
    let cfg = load_config();
    let mut root = if cfg.root.trim().is_empty() { home_dir() } else { PathBuf::from(cfg.root.trim()) };
    root = root.canonicalize().unwrap_or_else(|_| home_dir());
    if !root.is_dir() {
        root = home_dir();
    }
    let state = AppState {
        inner: Arc::new(Inner {
            root: Mutex::new(root),
            chats: Mutex::new(load_chats_disk()),
            runs: Mutex::new(HashMap::new()),
        }),
    };
    let setup_state = state.clone();
    let start_in_tray = std::env::args().any(|a| a == "--tray");
    // Tao san tep luat mau neu chua co.
    let rules_path = config_dir().join("rules.json");
    if !rules_path.exists() {
        let _ = fs::create_dir_all(config_dir());
        let _ = fs::write(
            &rules_path,
            "{\n  \"rules\": [],\n  \"_huong_dan\": \"Moi luat gom: name, when (before/after/both), tool (ten cong cu, * hoac mang), match (tuy chon, chuoi con trong tham so), action (block/run/note), run (lenh shell), message, timeout_seconds. Xem README.md.\"\n}\n",
        );
    }
    // Don log lenh nen cua lan chay truoc.
    let _ = fs::remove_dir_all(std::env::temp_dir().join("dyllo-bg"));

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Mo lai app khi dang chay an: chi hien cua so cu, khong mo them may chu moi.
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .manage(state)
        .setup(move |app| {
            let handle = app.handle().clone();
            if let Err(e) = setup_tray(app) {
                eprintln!("Không tạo được biểu tượng khay: {e}");
            }
            server::start(handle.clone(), setup_state.clone());
            // Chay vong lap tac vu dinh ky (kiem tra moi 20 giay).
            {
                let h = handle.clone();
                let st = setup_state.clone();
                std::thread::spawn(move || schedule_loop(h, st));
            }
            // Chay cung Windows: an cua so, chi de bieu tuong o khay.
            if start_in_tray {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            // Lan truoc dang bat truy cap tu xa: tu bat lai de lien ket co dinh khong chet.
            if cfg.tunnel_on && cfg.web_enabled {
                let h = handle.clone();
                std::thread::spawn(move || {
                    let _ = server::tunnel_start(&h);
                });
            }
            // Kiem tra ban moi tren GitHub sau khi app mo on dinh.
            {
                use tauri_plugin_notification::NotificationExt;
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(8));
                    if let Ok(info) = check_update_impl() {
                        if info.get("has_update").and_then(|v| v.as_bool()).unwrap_or(false) {
                            let latest = info.get("latest").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let payload = json!({
                                "type": "update",
                                "latest": latest,
                                "url": info.get("url").cloned().unwrap_or(json!("")),
                                "notes": info.get("notes").cloned().unwrap_or(json!(""))
                            });
                            let _ = h.emit(EV, payload.clone());
                            bus_broadcast(&payload);
                            let _ = h
                                .notification()
                                .builder()
                                .title("Dyllo Agent có bản mới")
                                .body(format!("Bản {latest} đã sẵn sàng. Mở Cài đặt để tải và cài."))
                                .show();
                        }
                    }
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Dong cua so = an xuong khay he thong; may chu web van chay tiep.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            fetch_models,
            set_root,
            get_file_diff,
            revert_file_change,
            worktree_create,
            worktree_info,
            worktree_merge,
            worktree_discard,
            get_scheduled_tasks,
            save_scheduled_tasks,
            delete_scheduled_task,
            run_scheduled_task_now,
            git_repo_status,
            list_dir,
            read_text_file,
            preview_document,
            edit_document,
            send_message,
            stop_agent,
            stop_subagent,
            get_running,
            undo_changes,
            answer_confirm,
            answer_question,
            notify_user,
            list_templates,
            create_template_project,
            list_shares,
            revoke_share,
            list_skills,
            save_skill,
            delete_skill,
            get_rules,
            save_rules,
            test_rule,
            get_mcp_servers,
            save_mcp_servers,
            browser_live,
            gh_status,
            gh_login_start,
            oauth_status,
            oauth_save,
            oauth_connect,
            oauth_guided,
            oauth_disconnect,
            skills_sync,
            tts_voices,
            tts_speak,
            read_image_file,
            load_chats,
            store_chats,
            server_info,
            tunnel_start,
            tunnel_stop,
            serveo_register,
            open_config_dir,
            set_autostart,
            check_update,
            install_update,
            pick_directory,
            pick_files,
            pick_attach_folder,
            describe_attachment
        ])
        .build(tauri::generate_context!())
        .expect("Lỗi khi chạy Dyllo Agent")
        .run(|_app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                net::browser_session_close();
            }
        });
}

fn setup_tray(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let show = MenuItem::with_id(app, "show", "Mở Dyllo Agent", true, None::<&str>)?;
    let web = MenuItem::with_id(app, "web", "Mở giao diện web", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Thoát hẳn (tắt máy chủ web)", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &web, &quit])?;
    let icon = app.default_window_icon().cloned();
    let mut builder = TrayIconBuilder::with_id("dyllo-tray")
        .menu(&menu)
        .tooltip("Dyllo Agent")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.unminimize();
                    let _ = w.set_focus();
                }
            }
            "web" => server::open_local_ui(app),
            "quit" => {
                server::shutdown();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
        });
    if let Some(i) = icon {
        builder = builder.icon(i);
    }
    builder.build(app)?;
    Ok(())
}
