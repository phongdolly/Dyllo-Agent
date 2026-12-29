// Dyllo Agent - cong cu web: tim kiem, doc trang, mo trinh duyet, chup anh xem truoc.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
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
