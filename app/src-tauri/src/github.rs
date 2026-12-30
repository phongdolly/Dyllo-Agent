// Dyllo Agent - dang trang web tinh len GitHub Pages bang GitHub CLI (gh).
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);
const SKIP_DIRS: &[&str] = &[".git", "node_modules", "target", ".next", "__pycache__", ".venv", "venv"];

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

fn run_capture(exe: &str, args: &[&str], cwd: Option<&Path>, timeout_secs: u64) -> Result<(bool, String, String), String> {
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
        std::thread::sleep(Duration::from_millis(80));
    }
    let out = child.wait_with_output().map_err(|e| format!("lỗi đọc kết quả {exe}: {e}"))?;
    Ok((
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).trim().to_string(),
        String::from_utf8_lossy(&out.stderr).trim().to_string(),
    ))
}

fn short(s: &str) -> String {
    let t: String = s.chars().take(500).collect();
    if s.chars().count() > 500 { format!("{t}…") } else { t }
}

fn first_line(s: &str) -> String {
    s.lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .chars()
        .take(300)
        .collect()
}

fn valid_segment(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && !s.starts_with('.')
        && !s.ends_with('.')
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn collect_files(dir: &Path, base: &Path, out: &mut Vec<(PathBuf, PathBuf)>, total: &mut u64) -> Result<(), String> {
    let rd = fs::read_dir(dir).map_err(|e| format!("không đọc được thư mục {}: {e}", dir.display()))?;
    for entry in rd.filter_map(|e| e.ok()) {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let meta = match fs::symlink_metadata(&p) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.is_symlink() {
            continue;
        }
        if meta.is_dir() {
            if SKIP_DIRS.contains(&name.as_str()) {
                continue;
            }
            collect_files(&p, base, out, total)?;
        } else if meta.is_file() {
            *total += meta.len();
            if out.len() >= 1500 {
                return Err("thư mục có quá nhiều tệp (tối đa 1.500 tệp).".into());
            }
            if *total > 120_000_000 {
                return Err("thư mục quá lớn để đăng (tối đa 120 MB).".into());
            }
            let rel = p.strip_prefix(base).unwrap_or(&p).to_path_buf();
            out.push((p, rel));
        }
    }
    Ok(())
}

fn copy_tree(src: &Path, dest: &Path) -> Result<usize, String> {
    let mut files: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut total: u64 = 0;
    collect_files(src, src, &mut files, &mut total)?;
    if files.is_empty() {
        return Err("thư mục không có tệp nào để đăng.".into());
    }
    for (from, rel) in &files {
        let to = dest.join(rel);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("không tạo được thư mục tạm: {e}"))?;
        }
        fs::copy(from, &to).map_err(|e| format!("không chép được tệp {}: {e}", rel.display()))?;
    }
    Ok(files.len())
}

fn publish_inner(root: &Path, args: &Value) -> Result<String, String> {
    let folder_raw = args.get("folder").and_then(|v| v.as_str()).unwrap_or(".").trim().to_string();
    let folder = if folder_raw.is_empty() { ".".to_string() } else { folder_raw };
    let src = crate::resolve_in_root(root, &folder).map_err(|e| format!("LỖI: {e}"))?;
    if !src.is_dir() {
        return Err(format!("LỖI: '{folder}' không phải là thư mục."));
    }
    if !src.join("index.html").is_file() {
        return Err(format!(
            "LỖI: thư mục '{folder}' không có tệp index.html. GitHub Pages cần index.html ở gốc thư mục đăng."
        ));
    }
    if run_capture("gh", &["--version"], None, 15).is_err() {
        return Err("LỖI: chưa cài GitHub CLI (gh). Hãy cài từ https://cli.github.com rồi chạy 'gh auth login' trên máy.".into());
    }
    let (auth_ok, _, auth_err) = run_capture("gh", &["auth", "status"], None, 20)
        .map_err(|e| format!("LỖI: {e}"))?;
    if !auth_ok {
        return Err(format!(
            "LỖI: GitHub CLI chưa đăng nhập. Hãy chạy 'gh auth login' trên máy rồi thử lại. ({})",
            first_line(&auth_err)
        ));
    }
    let _ = run_capture("gh", &["auth", "setup-git"], None, 20);

    // Xac dinh kho dich: owner/repo.
    let repo_arg = args.get("repo").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let (owner, repo) = if repo_arg.contains('/') {
        let mut parts = repo_arg.splitn(2, '/');
        let o = parts.next().unwrap_or("").trim().to_string();
        let r = parts.next().unwrap_or("").trim().to_string();
        if !valid_segment(&o) || !valid_segment(&r) {
            return Err(format!("LỖI: tên kho '{repo_arg}' không hợp lệ."));
        }
        (o, r)
    } else {
        let (ok, out, err) = run_capture("gh", &["api", "user", "--jq", ".login"], None, 20)
            .map_err(|e| format!("LỖI: {e}"))?;
        if !ok || out.trim().is_empty() {
            return Err(format!("LỖI: không lấy được tài khoản GitHub đang đăng nhập. {}", short(&err)));
        }
        let o = out.trim().to_string();
        let r = if repo_arg.is_empty() {
            // Lay ten thu muc lam ten kho.
            src.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "dyllo-site".to_string())
        } else {
            repo_arg
        };
        let r = r.trim().trim_end_matches(".git").to_string();
        if !valid_segment(&r) {
            return Err(format!(
                "LỖI: tên kho '{r}' không hợp lệ. Chỉ dùng chữ, số, dấu chấm, gạch ngang, gạch dưới."
            ));
        }
        (o, r)
    };
    let full = format!("{owner}/{repo}");

    let stamp = crate::now_millis();
    let seq = TMP_SEQ.fetch_add(1, Ordering::SeqCst);
    let tmp = std::env::temp_dir().join(format!("dyllo-pages-{stamp}-{seq}"));
    let _ = fs::remove_dir_all(&tmp);
    let result = (|| -> Result<String, String> {
        fs::create_dir_all(&tmp).map_err(|e| format!("không tạo được thư mục tạm: {e}"))?;
        let count = copy_tree(&src, &tmp)?;

        // Tao kho neu chua co (kho cong khai de bat GitHub Pages mien phi).
        let exists = run_capture("gh", &["repo", "view", &full, "--json", "name"], None, 25)
            .map(|(ok, _, _)| ok)
            .unwrap_or(false);
        let mut created_repo = false;
        if !exists {
            let desc_raw = args
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let desc = if desc_raw.is_empty() {
                format!("Trang web {repo} - tao boi Dyllo Agent")
            } else {
                desc_raw.chars().take(200).collect()
            };
            let (ok, _, err) = run_capture(
                "gh",
                &["repo", "create", &full, "--public", "--description", &desc],
                None,
                40,
            )
            .map_err(|e| format!("LỖI: {e}"))?;
            if !ok {
                return Err(format!("LỖI: không tạo được kho {full}: {}", short(&err)));
            }
            created_repo = true;
        }

        let git_c = |args: &[&str], timeout: u64| -> Result<(String, String), String> {
            let (ok, out, err) = run_capture("git", args, Some(&tmp), timeout).map_err(|e| format!("LỖI: {e}"))?;
            if !ok {
                return Err(format!(
                    "LỖI: git {} thất bại: {}",
                    args.first().copied().unwrap_or(""),
                    short(if err.is_empty() { &out } else { &err })
                ));
            }
            Ok((out, err))
        };
        git_c(&["init", "-q"], 20)?;
        git_c(&["add", "-A"], 40)?;
        git_c(
            &[
                "-c",
                "user.name=Dyllo Agent",
                "-c",
                "user.email=dyllo-agent@users.noreply.github.com",
                "commit",
                "-q",
                "-m",
                "Publish site from Dyllo Agent",
            ],
            30,
        )?;
        git_c(&["branch", "-M", "gh-pages"], 20)?;
        let remote_url = format!("https://github.com/{full}.git");
        git_c(&["remote", "add", "origin", &remote_url], 15)?;
        git_c(&["push", "-f", "origin", "gh-pages"], 120)?;

        // Bat GitHub Pages cho nhanh gh-pages.
        let (ok_pages, _, err_pages) = run_capture(
            "gh",
            &[
                "api",
                "--method",
                "POST",
                &format!("repos/{full}/pages"),
                "-f",
                "source[branch]=gh-pages",
                "-f",
                "source[path]=/",
            ],
            None,
            30,
        )
        .map_err(|e| format!("LỖI: {e}"))?;
        if !ok_pages {
            let configured = run_capture("gh", &["api", &format!("repos/{full}/pages")], None, 25)
                .map(|(ok, _, _)| ok)
                .unwrap_or(false);
            if !configured {
                return Err(format!(
                    "Đã đẩy mã nguồn lên kho {full} nhưng chưa bật được GitHub Pages: {}",
                    short(&err_pages)
                ));
            }
        }
        let url = run_capture("gh", &["api", &format!("repos/{full}/pages"), "--jq", ".html_url"], None, 25)
            .ok()
            .map(|(ok, out, _)| if ok { out.trim().to_string() } else { String::new() })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("https://{}.github.io/{}/", owner.to_lowercase(), repo));
        let mut msg = format!(
            "Đã đăng trang lên GitHub Pages.\n- Kho: https://github.com/{full}{}\n- Trang: {url}\n- Nhánh: gh-pages\n- Số tệp: {count}\n- Thư mục nguồn: {folder}\nGitHub cần 1-2 phút để trang lên sóng. Mở link để kiểm tra.",
            if created_repo { " (kho mới, công khai)" } else { "" }
        );
        if repo == format!("{owner}.github.io") || repo.eq_ignore_ascii_case(&format!("{owner}.github.io")) {
            msg.push_str("\nĐây là kho trang chính của tài khoản nên link có dạng https://<user>.github.io/.");
        }
        Ok(msg)
    })();
    let _ = fs::remove_dir_all(&tmp);
    result
}

pub fn publish(root: &Path, args: &Value) -> String {
    match publish_inner(root, args) {
        Ok(s) => s,
        Err(e) => {
            if e.starts_with("LỖI:") { e } else { format!("LỖI: {e}") }
        }
    }
}

pub fn describe_action(args: &Value) -> String {
    let folder = args.get("folder").and_then(|v| v.as_str()).unwrap_or(".").trim();
    let folder = if folder.is_empty() { "." } else { folder };
    let repo = args.get("repo").and_then(|v| v.as_str()).unwrap_or("").trim();
    if repo.is_empty() {
        format!("Đăng thư mục '{folder}' lên GitHub Pages (tự tạo kho công khai theo tên thư mục nếu chưa có)")
    } else {
        format!("Đăng thư mục '{folder}' lên GitHub Pages, kho '{repo}'")
    }
}
