// Dyllo Agent - cong cu web: tim kiem, doc trang, mo trinh duyet, chup anh xem truoc.

use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

const MAX_PAGE_BYTES: u64 = 2_500_000;

fn http_agent(timeout: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(timeout))
        .redirects(8)
        .build()
}

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36";

pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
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
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn http_get(url: &str, timeout: u64) -> Result<String, String> {
    let agent = http_agent(timeout);
    let resp = agent
        .get(url)
        .set("User-Agent", UA)
        .set("Accept", "text/html,application/xhtml+xml,application/json;q=0.9,*/*;q=0.8")
        .set("Accept-Language", "vi,en;q=0.8")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("HTTP {code}"),
            other => format!("Không kết nối được: {other}"),
        })?;
    let mut buf = Vec::new();
    resp.into_reader()
        .take(MAX_PAGE_BYTES)
        .read_to_end(&mut buf)
        .map_err(|e| format!("Không đọc được trang: {e}"))?;
    Ok(String::from_utf8_lossy(&buf).to_string())
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&hellip;", "...")
        .replace("&mdash;", "-")
        .replace("&ndash;", "-")
}

fn strip_block(lower: &str, open: &str, close: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut from = 0;
    while let Some(i) = lower[from..].find(open) {
        let start = from + i;
        match lower[start..].find(close) {
            Some(j) => {
                let end = start + j + close.len();
                ranges.push((start, end));
                from = end;
            }
            None => {
                ranges.push((start, lower.len()));
                break;
            }
        }
    }
    ranges
}

pub fn strip_html(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut skip = strip_block(&lower, "<script", "</script>");
    skip.extend(strip_block(&lower, "<style", "</style>"));
    skip.extend(strip_block(&lower, "<!--", "-->"));
    skip.sort();
    let mut out = String::new();
    let mut pos = 0;
    let bytes = html.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if let Some(&(s, e)) = skip.iter().find(|(s, _)| *s == i) {
            if s > pos {
                // phan truoc da duoc xu ly o vong duoi
            }
            i = e;
            pos = e;
            continue;
        }
        if bytes[i] == b'<' {
            let tag_end = html[i..].find('>').map(|x| i + x + 1).unwrap_or(bytes.len());
            let tag = &lower[i..tag_end];
            if tag.starts_with("<br") || tag.starts_with("</p") || tag.starts_with("</div") || tag.starts_with("</li") || tag.starts_with("</h") || tag.starts_with("</tr") {
                out.push('\n');
            } else {
                out.push(' ');
            }
            i = tag_end;
            pos = i;
            continue;
        }
        // copy doan van ban thuong den ky tu < tiep theo
        let mut j = i;
        let mut next_skip = bytes.len();
        for &(s, _) in skip.iter() {
            if s > j && s < next_skip {
                next_skip = s;
            }
        }
        let mut next_tag = html[i..].find('<').map(|x| i + x).unwrap_or(bytes.len());
        if next_skip < next_tag {
            next_tag = next_skip;
        }
        while j < next_tag {
            j += 1;
        }
        let chunk = &html[i..j];
        if out.ends_with(' ') || out.ends_with('\n') {
            out.push_str(chunk.trim_start());
        } else {
            out.push_str(chunk);
        }
        i = j;
    }
    let decoded = decode_entities(&out);
    let mut lines: Vec<String> = Vec::new();
    for line in decoded.lines() {
        let l = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !l.is_empty() {
            lines.push(l);
        }
    }
    lines.join("\n")
}

fn cut_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

pub fn fetch_url(url: &str) -> String {
    let url = url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return "LỖI: url phải bắt đầu bằng http:// hoặc https://".into();
    }
    let raw = match http_get(url, 40) {
        Ok(t) => t,
        Err(e) => return format!("LỖI: {e}"),
    };
    let trimmed = raw.trim_start();
    let text = if trimmed.starts_with('{') || trimmed.starts_with('[') {
        trimmed.to_string()
    } else {
        strip_html(&raw)
    };
    let text = text.trim();
    if text.is_empty() {
        return "(trang không có nội dung văn bản)".into();
    }
    let total = text.chars().count();
    let body = cut_chars(text, 9000);
    if total > 9000 {
        format!("{body}\n... (đã cắt bớt, tổng {total} ký tự)")
    } else {
        body
    }
}

fn ddg_result_link(href: &str) -> String {
    let href = href.trim();
    if let Some(i) = href.find("uddg=") {
        let rest = &href[i + 5..];
        let end = rest.find('&').unwrap_or(rest.len());
        return percent_decode(&rest[..end]);
    }
    if href.starts_with("//") {
        return format!("https:{href}");
    }
    href.to_string()
}

fn parse_ddg(html: &str) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    let mut from = 0usize;
    while let Some(i) = html[from..].find("class=\"result__a\"") {
        let start = from + i;
        let tail = &html[start..];
        let href = match tail.find("href=\"") {
            Some(h) => {
                let hs = start + h + 6;
                match html[hs..].find('"') {
                    Some(e) => html[hs..hs + e].to_string(),
                    None => break,
                }
            }
            None => break,
        };
        let title = match html[start..].find('>') {
            Some(gt) => {
                let ts = start + gt + 1;
                match html[ts..].find("</a>") {
                    Some(te) => strip_html(&html[ts..ts + te]),
                    None => String::new(),
                }
            }
            None => String::new(),
        };
        let link = ddg_result_link(&href);
        let mut snippet = String::new();
        if let Some(si) = html[start..].find("result__snippet") {
            let ss = start + si;
            if let Some(gt) = html[ss..].find('>') {
                let ts = ss + gt + 1;
                if let Some(te) = html[ts..].find("</a>") {
                    snippet = strip_html(&html[ts..ts + te]);
                }
            }
        }
        if !title.is_empty() {
            items.push(format!("{}. {}\n   {}\n   {}", items.len() + 1, title, link, cut_chars(&snippet, 260)));
        }
        from = start + 14;
        if items.len() >= 8 {
            break;
        }
    }
    items
}

fn parse_ddg_lite(html: &str) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    let mut from = 0usize;
    while let Some(i) = html[from..].find("class='result-link'") {
        let start = from + i;
        let href = match html[..start].rfind("href=\"") {
            Some(h) => match html[h + 6..].find('"') {
                Some(e) => html[h + 6..h + 6 + e].to_string(),
                None => break,
            },
            None => break,
        };
        let title = match html[start..].find('>') {
            Some(gt) => {
                let ts = start + gt + 1;
                match html[ts..].find("</a>") {
                    Some(te) => strip_html(&html[ts..ts + te]),
                    None => String::new(),
                }
            }
            None => String::new(),
        };
        let mut snippet = String::new();
        if let Some(si) = html[start..].find("result-snippet") {
            let ss = start + si;
            if let Some(gt) = html[ss..].find('>') {
                let ts = ss + gt + 1;
                if let Some(te) = html[ts..].find("</td>") {
                    snippet = strip_html(&html[ts..ts + te]);
                }
            }
        }
        if !title.is_empty() {
            items.push(format!("{}. {}\n   {}\n   {}", items.len() + 1, title, ddg_result_link(&href), cut_chars(&snippet, 260)));
        }
        from = start + 16;
        if items.len() >= 8 {
            break;
        }
    }
    items
}

pub fn web_search(query: &str) -> String {
    let q = query.trim();
    if q.is_empty() {
        return "LỖI: thiếu query".into();
    }
    let enc = url_encode(q);
    let mut last_err = String::new();
    for (url, lite) in [
        (format!("https://html.duckduckgo.com/html/?q={enc}"), false),
        (format!("https://lite.duckduckgo.com/lite/?q={enc}"), true),
    ] {
        match http_get(&url, 30) {
            Ok(html) => {
                let items = if lite { parse_ddg_lite(&html) } else { parse_ddg(&html) };
                if !items.is_empty() {
                    return format!("Kết quả tìm web cho \"{q}\":\n{}", items.join("\n"));
                }
                last_err = "không có kết quả".into();
            }
            Err(e) => last_err = e,
        }
    }
    format!("LỖI: không tìm được kết quả cho \"{q}\" ({last_err}).")
}

pub fn find_browser() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(pf) = std::env::var("ProgramFiles") {
        candidates.push(Path::new(&pf).join("Google/Chrome/Application/chrome.exe"));
        candidates.push(Path::new(&pf).join("Microsoft/Edge/Application/msedge.exe"));
    }
    if let Ok(pf) = std::env::var("ProgramFiles(x86)") {
        candidates.push(Path::new(&pf).join("Microsoft/Edge/Application/msedge.exe"));
        candidates.push(Path::new(&pf).join("Google/Chrome/Application/chrome.exe"));
    }
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        candidates.push(Path::new(&la).join("Google/Chrome/Application/chrome.exe"));
        candidates.push(Path::new(&la).join("Microsoft/Edge/Application/msedge.exe"));
    }
    candidates.into_iter().find(|p| p.is_file())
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

fn run_with_timeout(cmd: &mut Command, timeout: u64) -> Result<std::process::Output, String> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        no_window(cmd);
    }
    let mut child = cmd.spawn().map_err(|e| format!("{e}"))?;
    let deadline = Instant::now() + Duration::from_secs(timeout);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(e) => return Err(format!("{e}")),
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err("trình duyệt chạy quá lâu".into());
        }
        thread::sleep(Duration::from_millis(80));
    }
    child.wait_with_output().map_err(|e| format!("{e}"))
}

pub fn browser_open(url: &str) -> String {
    let url = url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return "LỖI: url phải bắt đầu bằng http:// hoặc https://".into();
    }
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "", url]);
        match no_window(&mut cmd).spawn() {
            Ok(_) => format!("Đã mở {url} trong trình duyệt của máy."),
            Err(e) => format!("LỖI: {e}"),
        }
    }
    #[cfg(not(windows))]
    {
        format!("LỖI: chưa hỗ trợ trên hệ điều hành này")
    }
}

fn find_cfg_dir() -> PathBuf {
    match std::env::var("APPDATA") {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v).join("Dyllo Agent"),
        _ => PathBuf::from("."),
    }
}

// Mo trang bang trinh duyệt an (Chrome/Edge headless), chup anh va doc chu tren trang.
pub fn browser_preview(url: &str, width: u32, height: u32) -> String {
    let url = url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return "LỖI: url phải bắt đầu bằng http:// hoặc https://".into();
    }
    let browser = match find_browser() {
        Some(b) => b,
        None => {
            let page = fetch_url(url);
            return format!("Không tìm thấy Chrome/Edge trên máy để chụp ảnh. Nội dung trang (đọc trực tiếp):\n{page}");
        }
    };
    let w = width.clamp(320, 2400);
    let h = height.clamp(240, 2000);
    let dir = find_cfg_dir().join("screenshots");
    let _ = fs::create_dir_all(&dir);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let shot = dir.join(format!("shot-{stamp}.png"));
    let profile = std::env::temp_dir().join(format!("dyllo-shot-{stamp}"));
    let mut notes: Vec<String> = Vec::new();

    // 1. Chup anh
    let mut cmd = Command::new(&browser);
    cmd.args([
        "--headless=new",
        "--disable-gpu",
        "--hide-scrollbars",
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-extensions",
        &format!("--user-data-dir={}", profile.display()),
        &format!("--window-size={w},{h}"),
        "--virtual-time-budget=5000",
        &format!("--screenshot={}", shot.display()),
        url,
    ]);
    match run_with_timeout(&mut cmd, 45) {
        Ok(out) => {
            if shot.is_file() {
                notes.push(format!("Ảnh chụp màn hình: {} ({}x{})", shot.display(), w, h));
            } else {
                let err = String::from_utf8_lossy(&out.stderr);
                notes.push(format!("Không tạo được ảnh chụp: {}", cut_chars(err.trim(), 300)));
            }
        }
        Err(e) => notes.push(format!("Không chụp được ảnh: {e}")),
    }

    // 2. Doc chu tren trang sau khi trinh duyet dung JavaScript
    let mut cmd2 = Command::new(&browser);
    cmd2.args([
        "--headless=new",
        "--disable-gpu",
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-extensions",
        &format!("--user-data-dir={}", profile.display()),
        &format!("--window-size={w},{h}"),
        "--virtual-time-budget=5000",
        "--dump-dom",
        url,
    ]);
    match run_with_timeout(&mut cmd2, 45) {
        Ok(out) => {
            let dom = String::from_utf8_lossy(&out.stdout).to_string();
            let text = strip_html(&dom);
            if text.trim().is_empty() {
                notes.push("Trang không có chữ nào (có thể trang trống hoặc lỗi).".into());
            } else {
                let total = text.chars().count();
                notes.push(format!("Chữ trên trang (sau khi chạy JavaScript):\n{}", cut_chars(&text, 3500)));
                if total > 3500 {
                    notes.push(format!("... (đã cắt bớt, tổng {total} ký tự)"));
                }
            }
            let title = dom
                .to_lowercase()
                .find("<title")
                .and_then(|i| dom[i..].find('>').map(|j| i + j + 1))
                .and_then(|s| dom[s..].find("</title>").map(|e| strip_html(&dom[s..s + e])));
            if let Some(t) = title {
                notes.insert(0, format!("Tiêu đề trang: {t}"));
            }
        }
        Err(e) => notes.push(format!("Không đọc được nội dung trang: {e}")),
    }
    let _ = fs::remove_dir_all(&profile);
    notes.join("\n")
}

// ---------------------------------------------------------------------------
// Dieu khien Chrome co san qua cong go loi (CDP) - bam, go, cuon, chup anh.
// Khong can Node, khong them thu vien: WebSocket toi gian tren TCP localhost.
// ---------------------------------------------------------------------------

static WS_SEQ: AtomicU64 = AtomicU64::new(1);

fn ws_rand_bytes(n: usize) -> Vec<u8> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    let mut x = nanos
        ^ WS_SEQ.fetch_add(1, Ordering::SeqCst).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ ((std::process::id() as u64) << 17);
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.push((x & 0xff) as u8);
    }
    out
}

pub(crate) fn b64_std(data: &[u8]) -> String {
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

pub(crate) fn b64_std_decode(s: &str) -> Vec<u8> {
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

struct WsConn {
    stream: TcpStream,
    pending: Vec<u8>,
}

impl WsConn {
    fn connect(url: &str) -> Result<Self, String> {
        let rest = url
            .strip_prefix("ws://")
            .ok_or_else(|| "Địa chỉ WebSocket của Chrome không hợp lệ.".to_string())?;
        let (hostport, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let mut stream = TcpStream::connect(hostport).map_err(|e| format!("Không kết nối được Chrome: {e}"))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));
        let key = b64_std(&ws_rand_bytes(16));
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: {hostport}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        );
        stream.write_all(req.as_bytes()).map_err(|e| format!("Không gửi được yêu cầu WebSocket: {e}"))?;
        let mut head: Vec<u8> = Vec::new();
        let mut b = [0u8; 1];
        loop {
            stream.read_exact(&mut b).map_err(|e| format!("Chrome không trả lời bắt tay WebSocket: {e}"))?;
            head.push(b[0]);
            if head.len() > 16_384 {
                return Err("Chrome trả phản hồi bắt tay quá dài.".into());
            }
            if head.ends_with(b"\r\n\r\n") {
                break;
            }
        }
        let hs = String::from_utf8_lossy(&head).to_string();
        if !hs.starts_with("HTTP/1.1 101") {
            let first = hs.lines().next().unwrap_or("không rõ").trim().to_string();
            return Err(format!("Chrome từ chối kết nối WebSocket: {first}"));
        }
        Ok(Self { stream, pending: Vec::new() })
    }

    fn send_frame(&mut self, opcode: u8, payload: &[u8]) -> Result<(), String> {
        let mut out = Vec::with_capacity(payload.len() + 14);
        out.push(0x80 | opcode);
        let len = payload.len();
        if len <= 125 {
            out.push(0x80 | len as u8);
        } else if len <= 65_535 {
            out.push(0x80 | 126);
            out.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            out.push(0x80 | 127);
            out.extend_from_slice(&(len as u64).to_be_bytes());
        }
        let mask = ws_rand_bytes(4);
        out.extend_from_slice(&mask);
        for (i, b) in payload.iter().enumerate() {
            out.push(b ^ mask[i % 4]);
        }
        self.stream.write_all(&out).map_err(|e| format!("Mất kết nối Chrome khi gửi lệnh: {e}"))?;
        let _ = self.stream.flush();
        Ok(())
    }

    fn send_text(&mut self, text: &str) -> Result<(), String> {
        self.send_frame(0x1, text.as_bytes())
    }

    fn read_n(&mut self, n: usize) -> Result<Vec<u8>, String> {
        if self.pending.len() >= n {
            let rest = self.pending.split_off(n);
            return Ok(std::mem::replace(&mut self.pending, rest));
        }
        let mut out = std::mem::take(&mut self.pending);
        let need = n - out.len();
        let mut buf = vec![0u8; need];
        self.stream.read_exact(&mut buf).map_err(|e| format!("Mất kết nối Chrome: {e}"))?;
        out.extend_from_slice(&buf);
        Ok(out)
    }

    fn read_frame(&mut self) -> Result<(bool, u8, Vec<u8>), String> {
        let h = self.read_n(2)?;
        let fin = h[0] & 0x80 != 0;
        let opcode = h[0] & 0x0f;
        let masked = h[1] & 0x80 != 0;
        let mut len = (h[1] & 0x7f) as u64;
        if len == 126 {
            let b = self.read_n(2)?;
            len = u16::from_be_bytes([b[0], b[1]]) as u64;
        } else if len == 127 {
            let b = self.read_n(8)?;
            len = u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
        }
        if len > 32 * 1024 * 1024 {
            return Err("Chrome gửi gói dữ liệu quá lớn.".into());
        }
        let mask = if masked { Some(self.read_n(4)?) } else { None };
        let mut payload = self.read_n(len as usize)?;
        if let Some(m) = mask {
            for i in 0..payload.len() {
                payload[i] ^= m[i % 4];
            }
        }
        Ok((fin, opcode, payload))
    }

    fn read_message(&mut self) -> Result<String, String> {
        let mut acc: Vec<u8> = Vec::new();
        loop {
            let (fin, op, payload) = self.read_frame()?;
            match op {
                0x1 | 0x2 => {
                    acc = payload;
                    if fin {
                        return String::from_utf8(acc).map_err(|e| format!("Chrome gửi dữ liệu không hợp lệ: {e}"));
                    }
                }
                0x0 => {
                    acc.extend_from_slice(&payload);
                    if fin {
                        return String::from_utf8(acc).map_err(|e| format!("Chrome gửi dữ liệu không hợp lệ: {e}"));
                    }
                }
                0x8 => {
                    let _ = self.send_frame(0x8, &[]);
                    return Err("Chrome đã đóng kết nối WebSocket.".into());
                }
                0x9 => {
                    let _ = self.send_frame(0xA, &payload);
                }
                0xA => {}
                _ => {}
            }
        }
    }
}

struct Cdp {
    ws: WsConn,
    child: Child,
    profile: PathBuf,
    port: u16,
    target_ws: String,
    next_id: u64,
    width: u32,
    height: u32,
}

static CDP_SESSION: OnceLock<Mutex<Option<Cdp>>> = OnceLock::new();
static PAGE_ERRORS: OnceLock<Mutex<Vec<Value>>> = OnceLock::new();

fn page_errors() -> &'static Mutex<Vec<Value>> {
    PAGE_ERRORS.get_or_init(|| Mutex::new(Vec::new()))
}

fn push_page_error(kind: &str, text: &str, url: &str) {
    let text = cut_chars(text.trim(), 400);
    if text.is_empty() {
        return;
    }
    let mut list = page_errors().lock().unwrap_or_else(|e| e.into_inner());
    if list.iter().any(|e| {
        e.get("kind").and_then(|v| v.as_str()) == Some(kind)
            && e.get("text").and_then(|v| v.as_str()) == Some(text.as_str())
    }) {
        return;
    }
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    list.push(json!({"kind": kind, "text": text, "url": cut_chars(url, 200), "at": at}));
    let len = list.len();
    if len > 40 {
        list.drain(0..len - 40);
    }
}

fn handle_cdp_event(method: &str, p: Value) {
    match method {
        "Runtime.exceptionThrown" => {
            let d = p.get("exceptionDetails").cloned().unwrap_or_else(|| json!({}));
            let text = d
                .pointer("/exception/description")
                .and_then(|x| x.as_str())
                .or_else(|| d.get("text").and_then(|x| x.as_str()))
                .unwrap_or("");
            let url = d.get("url").and_then(|x| x.as_str()).unwrap_or("");
            push_page_error("exception", text, url);
        }
        "Runtime.consoleAPICalled" => {
            let ty = p.get("type").and_then(|x| x.as_str()).unwrap_or("");
            if ty == "error" || ty == "assert" {
                let text = p
                    .get("args")
                    .and_then(|x| x.as_array())
                    .map(|arr| {
                        arr.iter()
                            .map(|a| {
                                a.get("value")
                                    .filter(|v| !v.is_null())
                                    .map(|v| match v {
                                        Value::String(s) => s.clone(),
                                        other => other.to_string(),
                                    })
                                    .or_else(|| a.get("description").and_then(|v| v.as_str()).map(|s| s.to_string()))
                                    .unwrap_or_default()
                            })
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .unwrap_or_default();
                push_page_error("console", &text, "");
            }
        }
        "Log.entryAdded" => {
            let e = p.get("entry").cloned().unwrap_or_else(|| json!({}));
            if e.get("level").and_then(|x| x.as_str()) == Some("error") {
                let text = e.get("text").and_then(|x| x.as_str()).unwrap_or("");
                let url = e.get("url").and_then(|x| x.as_str()).unwrap_or("");
                push_page_error("log", text, url);
            }
        }
        "Network.responseReceived" => {
            let r = p.get("response").cloned().unwrap_or_else(|| json!({}));
            let status = r.get("status").and_then(|x| x.as_i64()).unwrap_or(0);
            if status >= 400 {
                let url = r.get("url").and_then(|x| x.as_str()).unwrap_or("");
                let st = r.get("statusText").and_then(|x| x.as_str()).unwrap_or("");
                let kind = if status >= 500 { "http" } else { "http" };
                push_page_error(kind, &format!("HTTP {status} {st}"), url);
            }
        }
        "Network.loadingFailed" => {
            if p.get("canceled").and_then(|x| x.as_bool()).unwrap_or(false) {
                return;
            }
            let err = p.get("errorText").and_then(|x| x.as_str()).unwrap_or("");
            if !err.is_empty() && err != "net::ERR_ABORTED" {
                push_page_error("network", err, "");
            }
        }
        _ => {}
    }
}

fn enable_domains(c: &mut Cdp) {
    let _ = c.call("Page.enable", json!({}));
    let _ = c.call("Runtime.enable", json!({}));
    let _ = c.call("Log.enable", json!({}));
    let _ = c.call("Network.enable", json!({}));
}

fn cdp_slot() -> &'static Mutex<Option<Cdp>> {
    CDP_SESSION.get_or_init(|| Mutex::new(None))
}

fn lock_cdp() -> MutexGuard<'static, Option<Cdp>> {
    cdp_slot().lock().unwrap_or_else(|e| e.into_inner())
}

impl Cdp {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next_id += 1;
        let id = self.next_id;
        let msg = json!({"id": id, "method": method, "params": params});
        self.ws.send_text(&msg.to_string())?;
        let deadline = Instant::now() + Duration::from_secs(35);
        loop {
            if Instant::now() > deadline {
                return Err(format!("Chrome không trả lời lệnh {method} trong 35 giây."));
            }
            let raw = self.ws.read_message()?;
            let v: Value = serde_json::from_str(&raw).map_err(|e| format!("Chrome trả dữ liệu không đúng: {e}"))?;
            if v.get("id").and_then(|x| x.as_u64()) == Some(id) {
                if let Some(err) = v.get("error") {
                    let m = err
                        .get("message")
                        .and_then(|x| x.as_str())
                        .unwrap_or("lỗi không rõ");
                    return Err(format!("Chrome báo lỗi khi {method}: {m}"));
                }
                return Ok(v.get("result").cloned().unwrap_or_else(|| json!({})));
            }
            if let Some(method) = v.get("method").and_then(|x| x.as_str()) {
                handle_cdp_event(method, v.get("params").cloned().unwrap_or_else(|| json!({})));
            }
        }
    }
}

fn cdp_alive(c: &mut Cdp) -> bool {
    matches!(c.child.try_wait(), Ok(None))
}

fn close_cdp_inner(mut c: Cdp) {
    let _ = c.ws.send_text(&json!({"id": 0, "method": "Browser.close"}).to_string());
    thread::sleep(Duration::from_millis(120));
    if !matches!(c.child.try_wait(), Ok(Some(_))) {
        let _ = c.child.kill();
    }
    let _ = c.child.wait();
    for _ in 0..6 {
        if fs::remove_dir_all(&c.profile).is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(120));
    }
}

fn close_slot(slot: &mut Option<Cdp>) {
    if let Some(c) = slot.take() {
        close_cdp_inner(c);
    }
}

fn drop_if_dead(slot: &mut Option<Cdp>) {
    let dead = match slot.as_mut() {
        Some(c) => !cdp_alive(c),
        None => false,
    };
    if dead {
        close_slot(slot);
    }
}

fn is_transport_error(e: &str) -> bool {
    e.contains("Mất kết nối Chrome")
        || e.contains("Chrome đã đóng")
        || e.contains("Chrome không trả lời")
        || e.contains("Không kết nối được Chrome")
        || e.contains("WebSocket")
}

pub fn browser_session_close() {
    let mut slot = lock_cdp();
    close_slot(&mut slot);
    page_errors().lock().unwrap_or_else(|e| e.into_inner()).clear();
}

fn browser_free_port() -> Result<u16, String> {
    let l = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| format!("Không tìm được cổng trống cho Chrome: {e}"))?;
    l.local_addr().map(|a| a.port()).map_err(|e| format!("Không đọc được cổng Chrome: {e}"))
}

fn cdp_launch(url: &str, width: u32, height: u32) -> Result<Cdp, String> {
    let browser = find_browser().ok_or_else(|| {
        "Không tìm thấy Google Chrome hoặc Microsoft Edge trên máy. Hãy cài Chrome rồi thử lại.".to_string()
    })?;
    let port = browser_free_port()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let profile = std::env::temp_dir().join(format!("dyllo-cdp-{}-{stamp}", std::process::id()));
    fs::create_dir_all(&profile).map_err(|e| format!("Không tạo được thư mục tạm cho Chrome: {e}"))?;
    let mut cmd = Command::new(&browser);
    cmd.args([
        "--headless=new",
        "--disable-gpu",
        "--hide-scrollbars",
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-extensions",
        "--disable-background-networking",
        "--remote-allow-origins=*",
        &format!("--remote-debugging-port={port}"),
        &format!("--user-data-dir={}", profile.display()),
        &format!("--window-size={width},{height}"),
    ]);
    // Mo about:blank truoc, bat theo doi loi/network xong moi mo URL that de khong mat loi ban dau.
    cmd.arg("about:blank");
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        no_window(&mut cmd);
    }
    let mut child = cmd.spawn().map_err(|e| format!("Không mở được Chrome: {e}"))?;
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut target_ws = String::new();
    while Instant::now() < deadline {
        if let Ok(body) = http_get(&format!("http://127.0.0.1:{port}/json/list"), 1) {
            if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&body) {
                if let Some(t) = arr
                    .iter()
                    .find(|t| t.get("type").and_then(|v| v.as_str()) == Some("page") && t.get("webSocketDebuggerUrl").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false))
                {
                    target_ws = t["webSocketDebuggerUrl"].as_str().unwrap_or("").to_string();
                    break;
                }
            }
        }
        if let Ok(Some(status)) = child.try_wait() {
            let _ = fs::remove_dir_all(&profile);
            return Err(format!(
                "Chrome đóng ngay sau khi mở ({status}). Có thể bản Chrome không hỗ trợ chế độ ẩn hoặc thiếu quyền."
            ));
        }
        thread::sleep(Duration::from_millis(150));
    }
    if target_ws.is_empty() {
        let _ = child.kill();
        let _ = child.wait();
        let _ = fs::remove_dir_all(&profile);
        return Err("Chrome không mở được cổng gỡ lỗi trong 20 giây.".into());
    }
    let ws = WsConn::connect(&target_ws)?;
    let mut cdp = Cdp {
        ws,
        child,
        profile,
        port,
        target_ws,
        next_id: 0,
        width,
        height,
    };
    page_errors().lock().unwrap_or_else(|e| e.into_inner()).clear();
    enable_domains(&mut cdp);
    let _ = cdp.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width": width, "height": height, "deviceScaleFactor": 1, "mobile": false}),
    );
    if let Err(e) = cdp.call("Page.navigate", json!({"url": url})) {
        let _ = e;
    }
    thread::sleep(Duration::from_millis(350));
    wait_page_ready(&mut cdp, Duration::from_secs(20));
    Ok(cdp)
}

fn eval_js(c: &mut Cdp, expr: &str) -> Result<Value, String> {
    let r = c.call(
        "Runtime.evaluate",
        json!({"expression": expr, "returnByValue": true, "awaitPromise": true}),
    )?;
    if let Some(ex) = r.get("exceptionDetails") {
        let msg = ex
            .pointer("/exception/description")
            .and_then(|v| v.as_str())
            .or_else(|| ex.get("text").and_then(|v| v.as_str()))
            .unwrap_or("lỗi JavaScript");
        return Err(format!("Trang báo lỗi JavaScript: {}", cut_chars(msg, 300)));
    }
    Ok(r.pointer("/result/value").cloned().unwrap_or(Value::Null))
}

fn wait_page_ready(c: &mut Cdp, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    let mut ok = false;
    while Instant::now() < deadline {
        if let Ok(v) = eval_js(c, "document.readyState") {
            if v.as_str() == Some("complete") {
                ok = true;
                break;
            }
        }
        thread::sleep(Duration::from_millis(200));
    }
    if ok {
        thread::sleep(Duration::from_millis(350));
    }
}

fn page_summary(c: &mut Cdp, lead: &str) -> Result<String, String> {
    let raw = eval_js(
        c,
        "JSON.stringify({title: document.title || '', url: location.href, sx: Math.round(window.scrollX), sy: Math.round(window.scrollY), iw: window.innerWidth, ih: window.innerHeight, dw: document.documentElement ? document.documentElement.scrollWidth : 0, dh: document.documentElement ? document.documentElement.scrollHeight : 0, text: ((document.body && document.body.innerText) ? document.body.innerText : '').slice(0, 2600)})",
    )?;
    let v: Value = serde_json::from_str(raw.as_str().unwrap_or("{}")).unwrap_or_else(|_| json!({}));
    let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("");
    let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("");
    let text = v.get("text").and_then(|x| x.as_str()).unwrap_or("");
    let mut out = String::new();
    if !lead.trim().is_empty() {
        out.push_str(lead.trim());
        out.push('\n');
    }
    out.push_str(&format!("Tiêu đề: {}\nURL: {}\n", title, url));
    out.push_str(&format!(
        "Vị trí cuộn: ngang {}px, dọc {}px (trang rộng {}px, cao {}px; khung nhìn {}x{}).\n",
        v.get("sx").and_then(|x| x.as_i64()).unwrap_or(0),
        v.get("sy").and_then(|x| x.as_i64()).unwrap_or(0),
        v.get("dw").and_then(|x| x.as_i64()).unwrap_or(0),
        v.get("dh").and_then(|x| x.as_i64()).unwrap_or(0),
        v.get("iw").and_then(|x| x.as_i64()).unwrap_or(0),
        v.get("ih").and_then(|x| x.as_i64()).unwrap_or(0),
    ));
    if text.trim().is_empty() {
        out.push_str("Trang không có chữ (có thể trang trống hoặc chỉ có ảnh).");
    } else {
        out.push_str("Chữ trên trang:\n");
        out.push_str(cut_chars(text.trim(), 2600).as_str());
    }
    Ok(out)
}

fn with_session<F>(f: F) -> Result<String, String>
where
    F: FnOnce(&mut Cdp) -> Result<String, String>,
{
    let mut slot = lock_cdp();
    drop_if_dead(&mut slot);
    if slot.is_none() {
        return Err("Chưa có phiên Chrome nào. Hãy gọi browser_navigate để mở trang trước.".into());
    }
    let res = {
        let c = slot.as_mut().unwrap();
        f(c)
    };
    if let Err(e) = &res {
        let dead = match slot.as_mut() {
            Some(c) => !cdp_alive(c),
            None => false,
        };
        if dead || is_transport_error(e) {
            close_slot(&mut slot);
        }
    }
    res
}

fn page_targets(port: u16) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(body) = http_get(&format!("http://127.0.0.1:{port}/json/list"), 1) {
        if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&body) {
            for t in arr.iter() {
                if t.get("type").and_then(|v| v.as_str()) == Some("page") {
                    if let Some(u) = t.get("webSocketDebuggerUrl").and_then(|v| v.as_str()) {
                        if !u.is_empty() {
                            out.push(u.to_string());
                        }
                    }
                }
            }
        }
    }
    out
}

fn follow_new_tab(c: &mut Cdp) -> bool {
    for u in page_targets(c.port).into_iter().rev() {
        if u == c.target_ws {
            continue;
        }
        if let Ok(ws) = WsConn::connect(&u) {
            let old = std::mem::replace(&mut c.ws, ws);
            drop(old);
            c.target_ws = u;
            enable_domains(c);
            return true;
        }
    }
    false
}

pub fn browser_navigate(url: &str, width: Option<u32>, height: Option<u32>) -> String {
    let url = url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return "LỖI: url phải bắt đầu bằng http:// hoặc https://".into();
    }
    let w = width.unwrap_or(1280).clamp(320, 2400);
    let h = height.unwrap_or(800).clamp(240, 2000);
    let mut slot = lock_cdp();
    drop_if_dead(&mut slot);
    if slot.is_none() {
        match cdp_launch(url, w, h) {
            Ok(c) => {
                *slot = Some(c);
            }
            Err(e) => return format!("LỖI: {e}"),
        }
    } else {
        let c = slot.as_mut().unwrap();
        let nw = width.unwrap_or(c.width).clamp(320, 2400);
        let nh = height.unwrap_or(c.height).clamp(240, 2000);
        if (width.is_some() || height.is_some()) && (nw != c.width || nh != c.height) {
            let _ = c.call(
                "Emulation.setDeviceMetricsOverride",
                json!({"width": nw, "height": nh, "deviceScaleFactor": 1, "mobile": false}),
            );
            c.width = nw;
            c.height = nh;
        }
        if let Err(e) = c.call("Page.navigate", json!({"url": url})) {
            if is_transport_error(&e) {
                close_slot(&mut slot);
            }
            return format!("LỖI: {e}");
        }
        thread::sleep(Duration::from_millis(350));
        wait_page_ready(c, Duration::from_secs(20));
    }
    let c = slot.as_mut().unwrap();
    match page_summary(c, &format!("Đã mở {url} trong Chrome ẩn ({}x{}).", c.width, c.height)) {
        Ok(s) => format!("{s}\nGhi chú: gọi browser_screenshot để chụp ảnh và tự xem trang."),
        Err(e) => format!("LỖI: {e}"),
    }
}

pub fn browser_click(selector: &str, text: &str) -> String {
    let sel = selector.trim();
    let txt = text.trim();
    if sel.is_empty() && txt.is_empty() {
        return "LỖI: cần selector (CSS) hoặc text (chữ hiển thị trên nút/liên kết).".into();
    }
    let script = format!(
        r#"(function(){{
  const sel = {sel};
  const want = {txt};
  const norm = s => (s || '').replace(/\s+/g, ' ').trim().toLowerCase();
  const vis = e => {{ const r = e.getBoundingClientRect(); const s = getComputedStyle(e); return r.width > 0 && r.height > 0 && s.display !== 'none' && s.visibility !== 'hidden' && s.opacity !== '0'; }};
  const labelOf = e => norm(e.innerText || e.value || e.getAttribute('aria-label') || e.getAttribute('title') || '');
  let el = null;
  if (sel) {{
    let list;
    try {{ list = Array.from(document.querySelectorAll(sel)); }} catch (e) {{ return {{error: 'selector không hợp lệ: ' + e.message}}; }}
    el = list.find(vis) || list[0] || null;
    if (!el) return {{error: 'Không tìm thấy phần tử khớp selector ' + sel}};
  }} else {{
    const w = norm(want);
    const cand = Array.from(document.querySelectorAll('button, a, [role="button"], input[type="submit"], input[type="button"], input[type="checkbox"], input[type="radio"], label, summary, [onclick]'));
    el = cand.find(e => vis(e) && labelOf(e) === w) || cand.find(e => vis(e) && labelOf(e).includes(w));
    if (!el) {{
      const all = Array.from(document.querySelectorAll('body *')).filter(e => vis(e) && labelOf(e) === w);
      el = all.length ? all[all.length - 1] : null;
    }}
    if (!el) return {{error: 'Không tìm thấy nút hay liên kết có chữ "' + want + '". Hãy thử selector CSS.'}};
  }}
  el.scrollIntoView({{block: 'center', inline: 'center'}});
  if (el.disabled) return {{error: 'Phần tử đang bị vô hiệu hoá (disabled).'}};
  const r = el.getBoundingClientRect();
  if (r.width <= 0 || r.height <= 0) return {{error: 'Phần tử không hiển thị (kích thước 0).'}};
  return {{ok: true, x: r.left + r.width / 2, y: r.top + r.height / 2, label: (el.innerText || el.value || el.getAttribute('aria-label') || el.tagName || '').replace(/\s+/g, ' ').trim().slice(0, 80), tag: el.tagName}};
}})()"#,
        sel = json!(sel),
        txt = json!(txt)
    );
    let res = with_session(|c| {
        let v = eval_js(c, &script)?;
        if let Some(err) = v.get("error").and_then(|x| x.as_str()) {
            return Err(err.to_string());
        }
        let x = v.get("x").and_then(|x| x.as_f64()).unwrap_or(-1.0);
        let y = v.get("y").and_then(|x| x.as_f64()).unwrap_or(-1.0);
        if x < 0.0 || y < 0.0 {
            return Err("Không xác định được vị trí phần tử để bấm.".into());
        }
        let label = v.get("label").and_then(|x| x.as_str()).unwrap_or("").to_string();
        c.call("Input.dispatchMouseEvent", json!({"type": "mouseMoved", "x": x, "y": y}))?;
        c.call(
            "Input.dispatchMouseEvent",
            json!({"type": "mousePressed", "x": x, "y": y, "button": "left", "buttons": 1, "clickCount": 1}),
        )?;
        c.call(
            "Input.dispatchMouseEvent",
            json!({"type": "mouseReleased", "x": x, "y": y, "button": "left", "buttons": 0, "clickCount": 1}),
        )?;
        thread::sleep(Duration::from_millis(500));
        let mut note = String::new();
        if follow_new_tab(c) {
            note = "Đã mở tab mới và chuyển sang tab đó. ".to_string();
            wait_page_ready(c, Duration::from_secs(15));
        } else {
            wait_page_ready(c, Duration::from_secs(10));
        }
        let lead = format!("{}Đã bấm phần tử: {} ({}).", note, if label.is_empty() { "(không có chữ)" } else { &label }, selector_or_text(sel, txt));
        page_summary(c, &lead)
    });
    res.unwrap_or_else(|e| format!("LỖI: {e}"))
}

fn selector_or_text(sel: &str, txt: &str) -> String {
    if !sel.is_empty() {
        format!("selector {sel}")
    } else {
        format!("chữ \"{txt}\"")
    }
}

pub fn browser_type(selector: &str, text: &str, clear: bool, press_enter: bool) -> String {
    let sel = selector.trim();
    if text.is_empty() {
        return "LỖI: thiếu text cần gõ.".into();
    }
    let script = format!(
        r#"(function(){{
  const sel = {sel};
  const clear = {clear};
  const vis = e => {{ const r = e.getBoundingClientRect(); const s = getComputedStyle(e); return r.width > 0 && r.height > 0 && s.display !== 'none' && s.visibility !== 'hidden' && s.opacity !== '0'; }};
  let el = null;
  if (sel) {{
    let list;
    try {{ list = Array.from(document.querySelectorAll(sel)); }} catch (e) {{ return {{error: 'selector không hợp lệ: ' + e.message}}; }}
    el = list.find(vis) || list[0] || null;
    if (!el) return {{error: 'Không tìm thấy ô nhập khớp selector ' + sel}};
    el.scrollIntoView({{block: 'center', inline: 'center'}});
  }} else {{
    el = document.activeElement;
  }}
  if (!el) return {{error: 'Không có ô nhập nào đang được chọn. Hãy truyền selector.'}};
  const tag = (el.tagName || '').toLowerCase();
  if (tag === 'input') {{
    const t = (el.getAttribute('type') || 'text').toLowerCase();
    if (['button','submit','checkbox','radio','file','image','hidden'].includes(t)) return {{error: 'Ô này không nhận chữ (type=' + t + ').'}};
  }}
  const editable = tag === 'input' || tag === 'textarea' || el.isContentEditable;
  if (!editable) return {{error: 'Phần tử không phải ô nhập chữ (tag ' + el.tagName + ').'}};
  el.focus();
  if (tag === 'input' || tag === 'textarea') {{
    if (clear) {{ try {{ el.select(); }} catch (e) {{}} }}
    else {{ try {{ el.setSelectionRange(el.value.length, el.value.length); }} catch (e) {{}} }}
  }} else {{
    const r = document.createRange();
    r.selectNodeContents(el);
    const s = window.getSelection();
    s.removeAllRanges();
    s.addRange(r);
    if (!clear) s.collapseToEnd();
  }}
  return {{ok: true, tag: el.tagName, label: norm(el.getAttribute('aria-label') || el.getAttribute('placeholder') || el.name || el.id || '')}};
  function norm(s) {{ return (s || '').replace(/\s+/g, ' ').trim().slice(0, 60); }}
}})()"#,
        sel = json!(sel),
        clear = clear
    );
    let res = with_session(|c| {
        let v = eval_js(c, &script)?;
        if let Some(err) = v.get("error").and_then(|x| x.as_str()) {
            return Err(err.to_string());
        }
        c.call("Input.insertText", json!({"text": text}))?;
        if press_enter {
            c.call(
                "Input.dispatchKeyEvent",
                json!({"type": "keyDown", "key": "Enter", "code": "Enter", "text": "\r", "unmodifiedText": "\r", "windowsVirtualKeyCode": 13, "nativeVirtualKeyCode": 13}),
            )?;
            c.call(
                "Input.dispatchKeyEvent",
                json!({"type": "keyUp", "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13, "nativeVirtualKeyCode": 13}),
            )?;
        }
        thread::sleep(Duration::from_millis(if press_enter { 600 } else { 350 }));
        wait_page_ready(c, Duration::from_secs(10));
        let target = if sel.is_empty() { "ô đang chọn".to_string() } else { format!("selector {sel}") };
        let lead = format!(
            "Đã gõ {} ký tự vào {}: \"{}\"{}. Cũng có thể gọi browser_screenshot để xem kết quả.",
            text.chars().count(),
            target,
            cut_chars(text, 120),
            if press_enter { " rồi nhấn Enter" } else { "" }
        );
        page_summary(c, &lead)
    });
    res.unwrap_or_else(|e| format!("LỖI: {e}"))
}

pub fn browser_scroll(direction: &str, amount: i64) -> String {
    let dir = direction.trim().to_lowercase();
    let amt = amount.clamp(50, 5000) as f64;
    let (dx, dy, desc) = match dir.as_str() {
        "up" => (0.0, -amt, format!("lên {amt:.0}px")),
        "left" => (-amt, 0.0, format!("sang trái {amt:.0}px")),
        "right" => (amt, 0.0, format!("sang phải {amt:.0}px")),
        _ => (0.0, amt, format!("xuống {amt:.0}px")),
    };
    let res = with_session(|c| {
        let vp = eval_js(c, "({w: window.innerWidth, h: window.innerHeight})")?;
        let vw = vp.get("w").and_then(|x| x.as_f64()).unwrap_or(c.width as f64);
        let vh = vp.get("h").and_then(|x| x.as_f64()).unwrap_or(c.height as f64);
        let before = eval_js(c, "({x: Math.round(window.scrollX), y: Math.round(window.scrollY)})")?;
        c.call(
            "Input.dispatchMouseEvent",
            json!({"type": "mouseWheel", "x": vw / 5.0, "y": vh / 2.0, "deltaX": dx, "deltaY": dy}),
        )?;
        thread::sleep(Duration::from_millis(500));
        let after = eval_js(c, "({x: Math.round(window.scrollX), y: Math.round(window.scrollY)})")?;
        let moved = before.get("x") != after.get("x") || before.get("y") != after.get("y");
        let mut fallback = false;
        if !moved {
            let expr = format!("window.scrollBy({dx}, {dy}); true");
            let _ = eval_js(c, &expr)?;
            thread::sleep(Duration::from_millis(250));
            fallback = true;
        }
        let lead = format!(
            "Đã cuộn {} trong Chrome ẩn{}.",
            desc,
            if fallback { " (bằng lệnh cuộn của trang)" } else { "" }
        );
        page_summary(c, &lead)
    });
    res.unwrap_or_else(|e| format!("LỖI: {e}"))
}

pub fn browser_screenshot() -> String {
    let res = with_session(|c| {
        let r = c.call(
            "Page.captureScreenshot",
            json!({"format": "png", "fromSurface": true, "captureBeyondViewport": false}),
        )?;
        let b64 = r
            .get("data")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Chrome không trả ảnh chụp.".to_string())?;
        let bytes = b64_std_decode(b64);
        if bytes.len() < 500 || !bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
            return Err("Chrome trả ảnh chụp không hợp lệ.".into());
        }
        let dir = find_cfg_dir().join("screenshots");
        fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục ảnh chụp: {e}"))?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let shot = dir.join(format!("web-{stamp}.png"));
        fs::write(&shot, &bytes).map_err(|e| format!("Không lưu được ảnh chụp: {e}"))?;
        let sum = page_summary(c, &format!("Đã chụp ảnh Chrome ẩn ({}x{}, {} bytes).", c.width, c.height, bytes.len()))?;
        Ok(format!("ẢNH CHỤP: {}\n{}", shot.display(), sum))
    });
    res.unwrap_or_else(|e| format!("LỖI: {e}"))
}

pub fn browser_close() -> String {
    browser_session_close();
    "Đã đóng phiên Chrome ẩn.".to_string()
}

pub fn browser_errors(clear: bool) -> String {
    let list = {
        let mut g = page_errors().lock().unwrap_or_else(|e| e.into_inner());
        if clear {
            std::mem::take(&mut *g)
        } else {
            g.clone()
        }
    };
    if list.is_empty() {
        return "Không có lỗi trang nào được ghi nhận trong phiên Chrome ẩn.".to_string();
    }
    let mut out = format!("Có {} lỗi trên trang (Chrome ẩn):", list.len());
    for e in list {
        let kind = match e.get("kind").and_then(|v| v.as_str()).unwrap_or("") {
            "exception" => "Lỗi JS",
            "console" => "console.error",
            "log" => "Log",
            "http" => "HTTP",
            "network" => "Mạng",
            _ => "Lỗi",
        };
        let text = e.get("text").and_then(|v| v.as_str()).unwrap_or("");
        let url = e.get("url").and_then(|v| v.as_str()).unwrap_or("");
        out.push_str(&format!(
            "\n- [{}] {}{}",
            kind,
            text,
            if url.is_empty() { String::new() } else { format!(" ({url})") }
        ));
    }
    out
}

// Anh xem truc tiep phien Chrome an cho bang WEB trong app (khong ghi dia).
pub fn browser_live() -> Value {
    let (frame, running, title, url) = {
        let mut slot = lock_cdp();
        drop_if_dead(&mut slot);
        match slot.as_mut() {
            Some(c) => {
                let r = c.call(
                    "Page.captureScreenshot",
                    json!({"format": "jpeg", "quality": 55, "fromSurface": true, "captureBeyondViewport": false}),
                );
                match r {
                    Ok(v) => {
                        let data = v.get("data").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let info = eval_js(c, "({t: document.title || '', u: location.href})").unwrap_or_else(|_| json!({}));
                        let t = info.get("t").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let u = info.get("u").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        (
                            if data.is_empty() { String::new() } else { format!("data:image/jpeg;base64,{data}") },
                            true,
                            t,
                            u,
                        )
                    }
                    Err(e) => {
                        if is_transport_error(&e) {
                            close_slot(&mut slot);
                        }
                        (String::new(), false, String::new(), String::new())
                    }
                }
            }
            None => (String::new(), false, String::new(), String::new()),
        }
    };
    let errors = page_errors().lock().unwrap_or_else(|e| e.into_inner()).clone();
    json!({"frame": frame, "running": running, "title": title, "url": url, "errors": errors})
}
