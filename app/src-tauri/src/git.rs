// Dyllo Agent - Git va worktree cho tung cuoc tro chuyen (nhanh rieng, gop nhanh, cong cu Git).

use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub(crate) fn config_dir() -> PathBuf {
    match std::env::var("APPDATA") {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v).join("Dyllo Agent"),
        _ => PathBuf::from("."),
    }
}

fn worktrees_file() -> PathBuf {
    config_dir().join("worktrees.json")
}

fn worktrees_base() -> PathBuf {
    let local = std::env::var("LOCALAPPDATA")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| config_dir());
    local.join("Dyllo Agent").join("worktrees")
}

pub(crate) fn is_worktree_path(p: &Path) -> bool {
    let base = worktrees_base();
    let b = base.to_string_lossy().to_lowercase().replace('/', "\\");
    let s = p.to_string_lossy().to_lowercase().replace('/', "\\");
    s == b || s.starts_with(&format!("{b}\\"))
}

fn load_worktrees() -> Value {
    if let Ok(raw) = fs::read_to_string(worktrees_file()) {
        if let Ok(v) = serde_json::from_str::<Value>(&raw) {
            if v.is_object() {
                return v;
            }
        }
    }
    json!({})
}

fn save_worktrees(v: &Value) -> Result<(), String> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục cấu hình: {e}"))?;
    let text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    fs::write(worktrees_file(), text + "\n").map_err(|e| format!("Không ghi được worktrees.json: {e}"))
}

fn no_window(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000)
    }
    #[cfg(not(windows))]
    {
        cmd
    }
}

fn run_cmd(exe: &str, args: &[&str], cwd: Option<&Path>, timeout_secs: u64) -> Result<(bool, String, String), String> {
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(d) = cwd {
        cmd.current_dir(d);
    }
    no_window(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("không chạy được {exe}: {e}"))?;
    let out_pipe = child.stdout.take();
    let err_pipe = child.stderr.take();
    let out_t = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = out_pipe {
            let _ = p.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).trim().to_string()
    });
    let err_t = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = err_pipe {
            let _ = p.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).trim().to_string()
    });
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(e) => return Err(format!("lỗi chờ {exe}: {e}")),
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("{exe} chạy quá lâu (quá {timeout_secs} giây)"));
        }
        thread::sleep(Duration::from_millis(60));
    }
    let out = out_t.join().unwrap_or_default();
    let err = err_t.join().unwrap_or_default();
    let ok = child.wait().map(|s| s.success()).unwrap_or(false);
    Ok((ok, out, err))
}

fn git(root: &Path, args: &[&str], timeout_secs: u64) -> Result<(bool, String, String), String> {
    let mut full: Vec<&str> = vec!["-C"];
    let root_s = root.to_string_lossy().to_string();
    full.push(&root_s);
    full.extend_from_slice(args);
    run_cmd("git", &full, None, timeout_secs)
}

fn short(s: &str, max: usize) -> String {
    let t: String = s.chars().take(max).collect();
    if s.chars().count() > max {
        format!("{t}…")
    } else {
        t
    }
}

fn err_msg(out: &str, err: &str) -> String {
    let m = if err.trim().is_empty() { out } else { err };
    short(m.trim(), 800)
}

fn valid_branch_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 80 {
        return false;
    }
    if name.starts_with('-') || name.ends_with('/') || name.ends_with('.') || name.ends_with(".lock") {
        return false;
    }
    if name.contains("..") || name.contains("@{") || name.contains("//") || name.contains('\\') || name.contains(' ') {
        return false;
    }
    name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'))
}

fn valid_path_segment(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 120
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

pub fn is_repo(root: &Path) -> bool {
    matches!(git(root, &["rev-parse", "--is-inside-work-tree"], 15), Ok((true, out, _)) if out.trim() == "true")
}

fn has_head(root: &Path) -> bool {
    matches!(git(root, &["rev-parse", "--verify", "HEAD"], 15), Ok((true, _, _)))
}

pub fn current_branch(root: &Path) -> String {
    match git(root, &["rev-parse", "--abbrev-ref", "HEAD"], 15) {
        Ok((true, out, _)) => out.trim().to_string(),
        _ => String::new(),
    }
}

pub fn repo_root_for(root: &Path) -> PathBuf {
    match git(root, &["rev-parse", "--show-toplevel"], 15) {
        Ok((true, out, _)) if !out.trim().is_empty() => PathBuf::from(out.trim()),
        _ => root.to_path_buf(),
    }
}

fn repo_clean(root: &Path) -> Result<bool, String> {
    match git(root, &["status", "--porcelain"], 20) {
        Ok((true, out, _)) => Ok(out.trim().is_empty()),
        Ok((false, out, err)) => Err(err_msg(&out, &err)),
        Err(e) => Err(e),
    }
}

fn branch_exists(root: &Path, name: &str) -> bool {
    matches!(git(root, &["show-ref", "--verify", "--quiet", &format!("refs/heads/{name}")], 15), Ok((true, _, _)))
}

pub fn status_text(root: &Path) -> String {
    if !is_repo(root) {
        return "LỖI: thư mục này không phải là kho Git (chưa có .git). Hãy chạy 'git init' nếu muốn dùng tính năng Git.".into();
    }
    let branch = current_branch(root);
    let (ok, out, err) = match git(root, &["status", "--short", "--branch"], 20) {
        Ok(v) => v,
        Err(e) => return format!("LỖI: {e}"),
    };
    if !ok {
        return format!("LỖI: git status lỗi: {}", err_msg(&out, &err));
    }
    let mut lines: Vec<String> = out.lines().map(|l| l.to_string()).collect();
    let truncated = lines.len() > 80;
    lines.truncate(80);
    let mut s = format!("Nhánh: {branch}\n{}\n", lines.join("\n"));
    if truncated {
        s.push_str("... (còn nhiều dòng khác)\n");
    }
    s
}

pub fn diff_text(root: &Path, path: Option<&str>) -> String {
    if !is_repo(root) {
        return "LỖI: thư mục này không phải là kho Git.".into();
    }
    let mut chunks: Vec<String> = Vec::new();
    let mut args1: Vec<&str> = vec!["diff", "--no-color"];
    let mut args2: Vec<&str> = vec!["diff", "--no-color", "--cached"];
    if let Some(p) = path.filter(|s| !s.trim().is_empty()) {
        args1.extend_from_slice(&["--", p]);
        args2.extend_from_slice(&["--", p]);
    }
    for args in [args1, args2] {
        match git(root, &args, 30) {
            Ok((true, out, _)) if !out.trim().is_empty() => chunks.push(short(&out, 7000)),
            Ok(_) => {}
            Err(e) => return format!("LỖI: {e}"),
        }
    }
    let untracked = match git(root, &["ls-files", "--others", "--exclude-standard"], 20) {
        Ok((true, out, _)) if !out.trim().is_empty() => {
            format!("Tệp mới chưa theo dõi:\n{}", short(&out, 2000))
        }
        _ => String::new(),
    };
    if chunks.is_empty() && untracked.is_empty() {
        return "Không có thay đổi chưa commit.".into();
    }
    let mut s = chunks.join("\n");
    if !untracked.is_empty() {
        if !s.is_empty() {
            s.push_str("\n");
        }
        s.push_str(&untracked);
    }
    s
}

pub fn branch_text(root: &Path, name: Option<&str>, switch_only: bool) -> String {
    if !is_repo(root) {
        return "LỖI: thư mục này không phải là kho Git.".into();
    }
    let Some(raw) = name.map(|s| s.trim()).filter(|s| !s.is_empty()) else {
        let (ok, out, err) = match git(root, &["branch", "--list", "--all"], 15) {
            Ok(v) => v,
            Err(e) => return format!("LỖI: {e}"),
        };
        if !ok {
            return format!("LỖI: {}", err_msg(&out, &err));
        }
        let cur = current_branch(root);
        let lines: Vec<String> = out
            .lines()
            .map(|l| {
                let t = l.trim();
                let star = t.starts_with('*');
                let nm = t.trim_start_matches('*').trim();
                format!("{}{}", if star { "* " } else { "  " }, nm)
            })
            .collect();
        return format!("Nhánh hiện tại: {cur}\n{}", lines.join("\n"));
    };
    if !valid_branch_name(raw) {
        return format!("LỖI: tên nhánh không hợp lệ '{raw}'. Chỉ dùng chữ, số, '-', '_', '.', '/'.");
    }
    if switch_only {
        let (ok, out, err) = match git(root, &["checkout", raw], 30) {
            Ok(v) => v,
            Err(e) => return format!("LỖI: {e}"),
        };
        return if ok {
            format!("Đã chuyển sang nhánh {raw}.\n{}", out.trim())
        } else {
            format!("LỖI: không chuyển được nhánh: {}", err_msg(&out, &err))
        };
    }
    if branch_exists(root, raw) {
        let (ok, out, err) = match git(root, &["checkout", raw], 30) {
            Ok(v) => v,
            Err(e) => return format!("LỖI: {e}"),
        };
        return if ok {
            format!("Đã chuyển sang nhánh có sẵn {raw}.")
        } else {
            format!("LỖI: không chuyển được nhánh: {}", err_msg(&out, &err))
        };
    }
    let (ok, out, err) = match git(root, &["checkout", "-b", raw], 30) {
        Ok(v) => v,
        Err(e) => return format!("LỖI: {e}"),
    };
    if ok {
        format!("Đã tạo và chuyển sang nhánh mới {raw}.")
    } else {
        format!("LỖI: không tạo được nhánh: {}", err_msg(&out, &err))
    }
}

pub fn commit_text(root: &Path, message: &str) -> String {
    if !is_repo(root) {
        return "LỖI: thư mục này không phải là kho Git.".into();
    }
    let msg = message.trim();
    if msg.is_empty() {
        return "LỖI: thiếu message (mô tả commit).".into();
    }
    if msg.len() > 2000 {
        return "LỖI: message quá dài (tối đa 2000 ký tự).".into();
    }
    // Luu lai message trong commit; add tat ca thay doi hien co.
    match git(root, &["add", "-A"], 30) {
        Ok((true, _, _)) => {}
        Ok((false, out, err)) => return format!("LỖI: git add lỗi: {}", err_msg(&out, &err)),
        Err(e) => return format!("LỖI: {e}"),
    }
    let (ok, out, err) = match git(root, &["commit", "-m", msg], 60) {
        Ok(v) => v,
        Err(e) => return format!("LỖI: {e}"),
    };
    if ok {
        let head = match git(root, &["log", "-1", "--oneline"], 15) {
            Ok((true, o, _)) => o,
            _ => String::new(),
        };
        format!("Đã commit.\n{head}\n{}", short(&out, 800))
    } else {
        let text = format!("{out}\n{err}");
        if text.to_lowercase().contains("nothing to commit") {
            "Không có thay đổi nào để commit.".into()
        } else {
            format!("LỖI: git commit thất bại: {}", err_msg(&out, &err))
        }
    }
}

pub fn create_pr_text(root: &Path, title: &str, body: &str) -> String {
    if !is_repo(root) {
        return "LỖI: thư mục này không phải là kho Git.".into();
    }
    let title = title.trim();
    if title.is_empty() {
        return "LỖI: thiếu title (tiêu đề Pull Request).".into();
    }
    let branch = current_branch(root);
    if branch.is_empty() || branch == "HEAD" {
        return "LỖI: không xác định được nhánh hiện tại.".into();
    }
    // Kiem tra remote truoc.
    match git(root, &["remote"], 15) {
        Ok((true, out, _)) if !out.trim().is_empty() => {}
        Ok(_) => return "LỖI: kho Git chưa có remote (ví dụ origin trên GitHub).".into(),
        Err(e) => return format!("LỖI: {e}"),
    }
    // Kiem tra gh CLI va dang nhap.
    match run_cmd("gh", &["--version"], None, 10) {
        Ok((true, _, _)) => {}
        _ => return "LỖI: chưa cài GitHub CLI (gh). Cài từ https://cli.github.com rồi chạy 'gh auth login'.".into(),
    }
    match run_cmd("gh", &["auth", "status"], None, 20) {
        Ok((true, _, _)) => {}
        _ => return "LỖI: GitHub CLI chưa đăng nhập. Hãy đăng nhập GitHub trong Cài đặt hoặc chạy 'gh auth login'.".into(),
    }
    let root_s = root.to_string_lossy().to_string();
    let (ok_push, out_p, err_p) = match run_cmd("git", &["-C", &root_s, "push", "-u", "origin", "HEAD"], None, 120) {
        Ok(v) => v,
        Err(e) => return format!("LỖI: {e}"),
    };
    if !ok_push {
        return format!("LỖI: git push thất bại: {}", err_msg(&out_p, &err_p));
    }
    let body_text = if body.trim().is_empty() {
        format!("Pull Request tạo bởi Dyllo Agent (nhánh {branch}).")
    } else {
        body.trim().to_string()
    };
    let (ok, out, err) = match run_cmd(
        "gh",
        &["pr", "create", "--title", title, "--body", &body_text, "--head", &branch],
        Some(root),
        60,
    ) {
        Ok(v) => v,
        Err(e) => return format!("LỖI: {e}"),
    };
    if ok {
        format!("Đã tạo Pull Request.\n{}", short(&out, 1000))
    } else {
        format!("LỖI: gh pr create thất bại: {}", err_msg(&out, &err))
    }
}

// ---------------------------------------------------------------------------
// Worktree cho tung cuoc tro chuyen
// ---------------------------------------------------------------------------

pub fn worktree_for_chat(chat_id: &str) -> Option<(PathBuf, String, PathBuf)> {
    let map = load_worktrees();
    let entry = map.get(chat_id)?;
    let path = PathBuf::from(entry.get("path").and_then(|v| v.as_str()).unwrap_or(""));
    let branch = entry.get("branch").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let repo = PathBuf::from(entry.get("repo").and_then(|v| v.as_str()).unwrap_or(""));
    if path.is_dir() && !repo.as_os_str().is_empty() {
        Some((repo, branch, path))
    } else {
        None
    }
}

pub fn worktree_info(chat_id: &str) -> Value {
    if let Some((repo, branch, path)) = worktree_for_chat(chat_id) {
        let map = load_worktrees();
        let mut entry = map.get(chat_id).cloned().unwrap_or_else(|| json!({}));
        entry["repo"] = json!(repo.to_string_lossy());
        entry["branch"] = json!(branch);
        entry["path"] = json!(path.to_string_lossy());
        entry["exists"] = json!(true);
        return entry;
    }
    Value::Null
}

fn sanitize_chat_id(chat_id: &str) -> String {
    let s: String = chat_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(24)
        .collect();
    if s.is_empty() {
        "chat".to_string()
    } else {
        s
    }
}

pub fn worktree_create(chat_id: &str, repo_raw: &str) -> Result<Value, String> {
    let chat_id = chat_id.trim();
    if !valid_path_segment(chat_id) && sanitize_chat_id(chat_id) != chat_id {
        // chat id co the chua ky tu khac: van map duoc bang file worktrees.json, chi can khong rong.
    }
    if chat_id.is_empty() {
        return Err("Thiếu mã cuộc trò chuyện.".into());
    }
    if let Some((repo, branch, path)) = worktree_for_chat(chat_id) {
        return Ok(json!({
            "chat_id": chat_id,
            "repo": repo.to_string_lossy(),
            "branch": branch,
            "path": path.to_string_lossy(),
            "existed": true
        }));
    }
    let repo = PathBuf::from(repo_raw.trim())
        .canonicalize()
        .map_err(|_| format!("Thư mục dự án không tồn tại: {repo_raw}"))?;
    let repo_top = repo_root_for(&repo);
    if !is_repo(&repo_top) {
        return Err("Thư mục dự án không phải là kho Git (chưa có .git). Không tạo được nhánh riêng.".into());
    }
    if !has_head(&repo_top) {
        return Err("Kho Git chưa có commit nào. Hãy commit lần đầu (hoặc để Dyllo tạo commit) trước khi tách nhánh riêng.".into());
    }
    let base = worktrees_base();
    fs::create_dir_all(&base).map_err(|e| format!("Không tạo được thư mục worktree: {e}"))?;
    let short_id = sanitize_chat_id(chat_id);
    let mut branch = format!("dyllo/{short_id}");
    let mut suffix = 1;
    while branch_exists(&repo_top, &branch) {
        suffix += 1;
        branch = format!("dyllo/{short_id}-{suffix}");
        if suffix > 50 {
            return Err("Không tạo được tên nhánh duy nhất.".into());
        }
    }
    let wt_path = base.join(&short_id);
    if wt_path.exists() {
        let _ = fs::remove_dir_all(&wt_path);
    }
    let wt_str = wt_path.to_string_lossy().to_string();
    match git(&repo_top, &["worktree", "add", "-b", &branch, &wt_str, "HEAD"], 60) {
        Ok((true, _, _)) => {}
        Ok((false, out, err)) => {
            let _ = fs::remove_dir_all(&wt_path);
            return Err(format!("Không tạo được worktree/nhánh: {}", err_msg(&out, &err)));
        }
        Err(e) => return Err(e),
    }
    let wt_canon = wt_path.canonicalize().unwrap_or(wt_path);
    let mut map = load_worktrees();
    let entry = json!({
        "chat_id": chat_id,
        "repo": repo_top.to_string_lossy(),
        "path": wt_canon.to_string_lossy(),
        "branch": branch,
        "created_at": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    });
    map[chat_id] = entry.clone();
    save_worktrees(&map)?;
    Ok(json!({
        "chat_id": chat_id,
        "repo": repo_top.to_string_lossy(),
        "branch": branch,
        "path": wt_canon.to_string_lossy(),
        "existed": false
    }))
}

pub fn worktree_merge(chat_id: &str) -> Result<Value, String> {
    let chat_id = chat_id.trim();
    let (repo, branch, wt_path) = worktree_for_chat(chat_id)
        .ok_or_else(|| "Cuộc trò chuyện này chưa có nhánh/worktree riêng.".to_string())?;
    if !is_repo(&repo) || !is_repo(&wt_path) {
        return Err("Kho Git hoặc worktree không còn tồn tại.".into());
    }
    // Neu worktree co thay doi chua commit, tu commit de khong mat.
    let mut auto_committed = false;
    let dirty = git(&wt_path, &["status", "--porcelain"], 20)
        .map(|(ok, out, _)| ok && !out.trim().is_empty())
        .unwrap_or(false);
    if dirty {
        let _ = git(&wt_path, &["add", "-A"], 30);
        match git(&wt_path, &["commit", "-m", &format!("Dyllo: lưu thay đổi của phiên {chat_id}")], 60) {
            Ok((true, _, _)) => auto_committed = true,
            Ok((false, out, err)) => return Err(format!("Không commit được thay đổi trong worktree: {}", err_msg(&out, &err))),
            Err(e) => return Err(e),
        }
    }
    if !repo_clean(&repo)? {
        return Err("Kho chính đang có thay đổi chưa commit. Hãy commit hoặc stash trên nhánh chính rồi thử gộp lại.".into());
    }
    let merge_msg = format!("Merge nhánh {branch} (Dyllo chat {chat_id})");
    match git(&repo, &["merge", "--no-ff", &branch, "-m", &merge_msg], 60) {
        Ok((true, out, _)) => {
            // Gop xong: go worktree va xoa nhanh.
            let wt_str = wt_path.to_string_lossy().to_string();
            let _ = git(&repo, &["worktree", "remove", "--force", &wt_str], 30);
            let _ = fs::remove_dir_all(&wt_path);
            let _ = git(&repo, &["branch", "-d", &branch], 20);
            let mut map = load_worktrees();
            if let Some(obj) = map.as_object_mut() {
                obj.remove(chat_id);
            }
            let _ = save_worktrees(&map);
            Ok(json!({
                "merged": true,
                "branch": branch,
                "auto_committed": auto_committed,
                "message": format!("Đã gộp nhánh {branch} vào kho chính.{}", if auto_committed { " (đã tự commit thay đổi trong worktree trước khi gộp)" } else { "" }),
                "output": short(&out, 1000)
            }))
        }
        Ok((false, out, err)) => {
            // Co the conflict: huy merge de giu repo sach, worktree van con.
            let _ = git(&repo, &["merge", "--abort"], 20);
            Err(format!("Gộp nhánh thất bại (có thể xung đột, đã huỷ merge an toàn): {}", err_msg(&out, &err)))
        }
        Err(e) => Err(e),
    }
}

pub fn worktree_discard(chat_id: &str) -> Result<Value, String> {
    let chat_id = chat_id.trim();
    let Some((repo, branch, wt_path)) = worktree_for_chat(chat_id) else {
        // Xoa entry stale neu co.
        let mut map = load_worktrees();
        if let Some(obj) = map.as_object_mut() {
            obj.remove(chat_id);
        }
        let _ = save_worktrees(&map);
        return Ok(json!({"discarded": true, "branch": "", "message": "Không có worktree nào để xoá." }));
    };
    let wt_str = wt_path.to_string_lossy().to_string();
    let _ = git(&repo, &["worktree", "remove", "--force", &wt_str], 30);
    if wt_path.exists() {
        let _ = fs::remove_dir_all(&wt_path);
    }
    let _ = git(&repo, &["worktree", "prune"], 20);
    if !branch.is_empty() {
        let _ = git(&repo, &["branch", "-D", &branch], 20);
    }
    let mut map = load_worktrees();
    if let Some(obj) = map.as_object_mut() {
        obj.remove(chat_id);
    }
    let _ = save_worktrees(&map);
    Ok(json!({
        "discarded": true,
        "branch": branch,
        "message": format!("Đã bỏ worktree và nhánh {branch}.")
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_name_validation() {
        assert!(valid_branch_name("feature/login-2"));
        assert!(!valid_branch_name("bad name"));
        assert!(!valid_branch_name("-x"));
        assert!(!valid_branch_name("a..b"));
    }

    #[test]
    fn worktree_flow() {
        let base = std::env::temp_dir().join(format!("dyllo-git-test-{}", std::process::id()));
        let repo = base.join("repo");
        let data = base.join("appdata");
        let local = base.join("localappdata");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&repo).unwrap();
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&local).unwrap();
        let old_app = std::env::var_os("APPDATA");
        let old_local = std::env::var_os("LOCALAPPDATA");
        std::env::set_var("APPDATA", &data);
        std::env::set_var("LOCALAPPDATA", &local);
        let run = |args: &[&str]| {
            run_cmd("git", args, Some(&repo), 20).unwrap().0
        };
        assert!(run(&["init"]));
        let _ = run(&["config", "user.email", "test@example.com"]);
        let _ = run(&["config", "user.name", "Test"]);
        fs::write(repo.join("a.txt"), "hello\n").unwrap();
        assert!(run(&["add", "-A"]));
        assert!(run(&["commit", "-m", "init"]));
        let res = worktree_create("chat-test-1", &repo.to_string_lossy()).unwrap();
        let wt_path = PathBuf::from(res["path"].as_str().unwrap());
        let branch = res["branch"].as_str().unwrap().to_string();
        assert!(wt_path.is_dir(), "worktree dir exists");
        assert!(wt_path.join("a.txt").is_file());
        fs::write(wt_path.join("a.txt"), "hello\nworld\n").unwrap();
        let merged = worktree_merge("chat-test-1").unwrap();
        assert!(merged["merged"].as_bool().unwrap());
        let content = fs::read_to_string(repo.join("a.txt")).unwrap();
        assert!(content.contains("world"), "merged change present");
        assert!(!wt_path.exists(), "worktree removed after merge");
        assert!(!branch_exists(&repo, &branch));
        match old_app {
            Some(v) => std::env::set_var("APPDATA", v),
            None => std::env::remove_var("APPDATA"),
        }
        match old_local {
            Some(v) => std::env::set_var("LOCALAPPDATA", v),
            None => std::env::remove_var("LOCALAPPDATA"),
        }
        let _ = fs::remove_dir_all(&base);
    }
}
