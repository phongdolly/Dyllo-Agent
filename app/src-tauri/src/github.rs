// Dyllo Agent - GitHub: dang trang web tinh len GitHub Pages, dang nhap 1 cham va goi API bang GitHub CLI (gh).
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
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

// ---------------------------------------------------------------------------
// Dong bo ky nang qua GitHub Gist bi mat (chi tai khoan GitHub cua ban xem duoc)
// ---------------------------------------------------------------------------

const SKILLS_GIST_FILE: &str = "dyllo-skills.json";

fn sync_cfg_path() -> PathBuf {
    crate::config_dir().join("skills_sync.json")
}

fn skills_dir() -> PathBuf {
    crate::config_dir().join("skills")
}

fn gist_id() -> String {
    fs::read_to_string(sync_cfg_path())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("gist_id").and_then(|x| x.as_str()).map(|s| s.to_string()))
        .unwrap_or_default()
}

pub fn skills_push() -> String {
    let dir = skills_dir();
    let mut files: Vec<(String, String)> = Vec::new();
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.extension().and_then(|x| x.to_str()).map(|x| x.eq_ignore_ascii_case("md")).unwrap_or(false) {
                continue;
            }
            let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if name.is_empty() || name.contains("..") || name.contains('/') || name.contains('\\') {
                continue;
            }
            if let Ok(t) = fs::read_to_string(&p) {
                files.push((name, t));
            }
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut map = serde_json::Map::new();
    for (k, v) in &files {
        map.insert(k.clone(), Value::String(v.clone()));
    }
    let payload = json!({"version": 1, "updated_at": crate::now_millis(), "skills": Value::Object(map)}).to_string();
    let body = json!({
        "description": "Dyllo Agent - dong bo ky nang (bi mat)",
        "public": false,
        "files": { SKILLS_GIST_FILE: { "content": payload } }
    })
    .to_string();
    let tmp = std::env::temp_dir().join(format!("dyllo-skills-{}.json", std::process::id()));
    if let Err(e) = fs::write(&tmp, body) {
        return format!("LỖI: không ghi được tệp tạm: {e}");
    }
    let tmp_arg = tmp.to_string_lossy().to_string();
    let cur = gist_id();
    let res: Result<String, String> = if cur.is_empty() {
        match run_capture("gh", &["api", "--method", "POST", "/gists", "--input", &tmp_arg], None, 45) {
            Ok((true, out, _)) => match serde_json::from_str::<Value>(&out).ok().and_then(|v| v.get("id").and_then(|x| x.as_str()).map(|s| s.to_string())) {
                Some(id) => Ok(id),
                None => Err("GitHub không trả về id gist.".to_string()),
            },
            Ok((false, o, e)) => Err(format!("GitHub báo lỗi: {}", short(if !e.is_empty() { &e } else { &o }))),
            Err(e) => Err(e),
        }
    } else {
        let endpoint = format!("/gists/{cur}");
        match run_capture("gh", &["api", "--method", "PATCH", &endpoint, "--input", &tmp_arg], None, 45) {
            Ok((true, _, _)) => Ok(cur.clone()),
            Ok((false, o, e)) => Err(format!("GitHub báo lỗi: {}", short(if !e.is_empty() { &e } else { &o }))),
            Err(e) => Err(e),
        }
    };
    let _ = fs::remove_file(&tmp);
    match res {
        Ok(gid) => {
            let _ = fs::write(sync_cfg_path(), json!({"gist_id": gid}).to_string());
            format!("Đã đẩy {} kỹ năng lên GitHub Gist bí mật (chỉ tài khoản GitHub của bạn xem được). Sang máy khác bấm Kéo về để nhận.", files.len())
        }
        Err(e) => format!("LỖI: không đẩy được kỹ năng: {e}"),
    }
}

pub fn skills_pull() -> String {
    let id = gist_id();
    if id.is_empty() {
        return "LỖI: máy này chưa có bản đẩy kỹ năng nào. Hãy bấm Đẩy lên GitHub ở máy đang có kỹ năng trước, hoặc dán gist id vào Cài đặt.".into();
    }
    let endpoint = format!("/gists/{id}");
    match run_capture("gh", &["api", &endpoint], None, 45) {
        Ok((true, out, _)) => {
            let v: Value = match serde_json::from_str(&out) {
                Ok(x) => x,
                Err(_) => return "LỖI: GitHub trả dữ liệu không hợp lệ.".into(),
            };
            let content = v
                .get("files")
                .and_then(|f| f.get(SKILLS_GIST_FILE))
                .and_then(|f| f.get("content"))
                .and_then(|c| c.as_str())
                .unwrap_or("");
            let inner: Value = match serde_json::from_str(content) {
                Ok(x) => x,
                Err(_) => return "LỖI: nội dung gist không đọc được.".into(),
            };
            let dir = skills_dir();
            if let Err(e) = fs::create_dir_all(&dir) {
                return format!("LỖI: không tạo được thư mục kỹ năng: {e}");
            }
            let mut n = 0usize;
            let mut skipped = 0usize;
            if let Some(map) = inner.get("skills").and_then(|x| x.as_object()) {
                for (name, val) in map {
                    let txt = val.as_str().unwrap_or("");
                    if !name.ends_with(".md") || name.contains("..") || name.contains('/') || name.contains('\\') {
                        skipped += 1;
                        continue;
                    }
                    if fs::write(dir.join(name), txt).is_ok() {
                        n += 1;
                    } else {
                        skipped += 1;
                    }
                }
            }
            format!(
                "Đã kéo {n} kỹ năng từ GitHub về máy (lưu trong thư mục kỹ năng chung).{} Mở lại Cài đặt để thấy danh sách mới.",
                if skipped > 0 { format!(" Bỏ qua {skipped} mục không hợp lệ.") } else { String::new() }
            )
        }
        Ok((false, o, e)) => format!("LỖI: GitHub báo lỗi: {}", short(if !e.is_empty() { &e } else { &o })),
        Err(e) => format!("LỖI: {e}"),
    }
}

// ---------------------------------------------------------------------------
// Dang nhap GitHub 1 cham (gh auth login --web)
// ---------------------------------------------------------------------------

struct GhLoginState {
    running: bool,
    code: String,
    output: String,
    error: String,
}

fn gh_state() -> &'static Mutex<GhLoginState> {
    static S: OnceLock<Mutex<GhLoginState>> = OnceLock::new();
    S.get_or_init(|| {
        Mutex::new(GhLoginState {
            running: false,
            code: String::new(),
            output: String::new(),
            error: String::new(),
        })
    })
}

fn gh_installed() -> bool {
    run_capture("gh", &["--version"], None, 10).is_ok()
}

fn extract_code(text: &str) -> String {
    let low = text.to_lowercase();
    let key = "one-time code";
    if let Some(i) = low.find(key) {
        let rest = &text[i + key.len()..];
        let rest = rest.trim_start().trim_start_matches(':').trim_start();
        let token: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        if token.len() >= 4 {
            return token;
        }
    }
    String::new()
}

fn append_gh_output(chunk: &str) {
    let mut st = gh_state().lock().unwrap_or_else(|e| e.into_inner());
    st.output.push_str(chunk);
    if st.output.chars().count() > 6000 {
        st.output = st.output.chars().rev().take(4000).collect::<Vec<_>>().into_iter().rev().collect();
    }
    if st.code.is_empty() {
        let c = extract_code(&st.output);
        if !c.is_empty() {
            st.code = c;
        }
    }
}

fn spawn_gh_reader<R: Read + Send + 'static>(reader: R) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut r = std::io::BufReader::new(reader);
        let mut all = String::new();
        let mut buf = [0u8; 512];
        loop {
            match r.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    let s = String::from_utf8_lossy(&buf[..n]).to_string();
                    all.push_str(&s);
                    append_gh_output(&s);
                }
                Err(_) => break,
            }
        }
        all
    })
}

fn finish_login_worker(mut child: Child) {
    let t_out = child.stdout.take().map(spawn_gh_reader);
    let t_err = child.stderr.take().map(spawn_gh_reader);
    let status = child.wait();
    let out_s = t_out.and_then(|h| h.join().ok()).unwrap_or_default();
    let err_s = t_err.and_then(|h| h.join().ok()).unwrap_or_default();
    let mut st = gh_state().lock().unwrap_or_else(|e| e.into_inner());
    st.running = false;
    if st.code.is_empty() {
        let c = extract_code(&format!("{out_s}\n{err_s}"));
        if !c.is_empty() {
            st.code = c;
        }
    }
    let ok = status.map(|s| s.success()).unwrap_or(false);
    if ok {
        st.error.clear();
    } else {
        let base = if err_s.trim().is_empty() { &out_s } else { &err_s };
        let line = first_line(base);
        st.error = if line.is_empty() {
            "Đăng nhập chưa xong hoặc mã đã hết hạn. Bấm Đăng nhập GitHub để thử lại.".to_string()
        } else {
            format!("Đăng nhập chưa xong: {line}")
        };
    }
}

pub fn login_start() -> Result<Value, String> {
    if !gh_installed() {
        return Err("Chưa cài GitHub CLI (gh). Tải tại https://cli.github.com rồi mở lại Dyllo Agent.".into());
    }
    {
        let mut st = gh_state().lock().unwrap_or_else(|e| e.into_inner());
        if st.running {
            return Ok(json!({"started": true, "running": true, "code": st.code.clone()}));
        }
        *st = GhLoginState { running: true, code: String::new(), output: String::new(), error: String::new() };
    }
    let mut cmd = Command::new("gh");
    cmd.args(["auth", "login", "--web", "--git-protocol", "https", "--hostname", "github.com"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    no_window(&mut cmd);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let mut st = gh_state().lock().unwrap_or_else(|e| e.into_inner());
            st.running = false;
            st.error = format!("Không chạy được gh: {e}");
            return Err(format!("Không chạy được gh: {e}"));
        }
    };
    // Gui san vai dong Enter de gh mo trinh duyet va nhan cac cau hoi mac dinh.
    if let Some(mut stdin) = child.stdin.take() {
        let _ = std::io::Write::write_all(&mut stdin, b"\n\n\n");
        drop(stdin);
    }
    std::thread::spawn(move || finish_login_worker(child));
    let st = gh_state().lock().unwrap_or_else(|e| e.into_inner());
    Ok(json!({"started": true, "running": st.running, "code": st.code.clone()}))
}

pub fn auth_status() -> Value {
    if !gh_installed() {
        let st = gh_state().lock().unwrap_or_else(|e| e.into_inner());
        return json!({
            "installed": false,
            "logged_in": false,
            "user": "",
            "running": st.running,
            "code": st.code.clone(),
            "error": String::new()
        });
    }
    let logged_in = run_capture("gh", &["auth", "status"], None, 20)
        .map(|(ok, _, _)| ok)
        .unwrap_or(false);
    let user = if logged_in {
        run_capture("gh", &["api", "user", "--jq", ".login"], None, 20)
            .ok()
            .and_then(|(ok, out, _)| if ok { Some(out.trim().to_string()) } else { None })
            .unwrap_or_default()
    } else {
        String::new()
    };
    let st = gh_state().lock().unwrap_or_else(|e| e.into_inner());
    json!({
        "installed": true,
        "logged_in": logged_in,
        "user": user,
        "running": st.running,
        "code": st.code.clone(),
        "error": if logged_in { String::new() } else { st.error.clone() }
    })
}

// ---------------------------------------------------------------------------
// Goi GitHub API bang gh api (doc: GET; ghi: POST/PATCH/PUT/DELETE - luon hoi)
// ---------------------------------------------------------------------------

pub fn api_call(args: &Value) -> String {
    let method = args.get("method").and_then(|v| v.as_str()).unwrap_or("GET").trim().to_uppercase();
    if !matches!(method.as_str(), "GET" | "POST" | "PATCH" | "PUT" | "DELETE") {
        return "LỖI: method phải là GET, POST, PATCH, PUT hoặc DELETE.".into();
    }
    let endpoint = args
        .get("endpoint")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .trim_start_matches('/')
        .to_string();
    if endpoint.is_empty() {
        return "LỖI: thiếu endpoint (ví dụ: repos/{owner}/{repo}/issues hoặc user).".into();
    }
    let ok_chars = endpoint
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '.' | ':' | '{' | '}' | '?' | '=' | '&' | ',' | '+' | '%'));
    if endpoint.len() > 400 || endpoint.starts_with('-') || !ok_chars {
        return "LỖI: endpoint không hợp lệ. Ví dụ hợp lệ: repos/{owner}/{repo}/issues, repos/{owner}/{repo}/pulls, user.".into();
    }
    if !gh_installed() {
        return "LỖI: chưa cài GitHub CLI (gh). Hãy cài từ https://cli.github.com rồi thử lại.".into();
    }
    let auth_ok = run_capture("gh", &["auth", "status"], None, 20)
        .map(|(ok, _, _)| ok)
        .unwrap_or(false);
    if !auth_ok {
        return "LỖI: chưa đăng nhập GitHub. Mở Cài đặt > GitHub (ĐĂNG NHẬP 1 CHẠM) và bấm Đăng nhập GitHub.".into();
    }
    let mut cmd_args: Vec<String> = vec!["api".into(), "--method".into(), method.clone(), endpoint.clone()];
    if let Some(jq) = args.get("jq").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty()) {
        cmd_args.push("--jq".into());
        cmd_args.push(jq.chars().take(300).collect());
    }
    let mut tmp_input: Option<PathBuf> = None;
    let body_json = args.get("body_json").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty());
    if let Some(bj) = body_json {
        if serde_json::from_str::<Value>(bj).is_err() {
            return "LỖI: body_json không phải JSON hợp lệ.".into();
        }
        let p = std::env::temp_dir().join(format!(
            "dyllo-gh-{}-{}.json",
            std::process::id(),
            TMP_SEQ.fetch_add(1, Ordering::SeqCst)
        ));
        if let Err(e) = fs::write(&p, bj) {
            return format!("LỖI: không ghi được tệp tạm: {e}");
        }
        cmd_args.push("--input".into());
        cmd_args.push(p.to_string_lossy().to_string());
        tmp_input = Some(p);
    } else if let Some(fields) = args.get("fields").and_then(|v| v.as_object()) {
        if fields.len() > 20 {
            return "LỖI: tối đa 20 trường trong fields.".into();
        }
        for (k, v) in fields {
            if k.is_empty() || k.len() > 80 || k.starts_with('-') {
                return "LỖI: tên trường trong fields không hợp lệ.".into();
            }
            let val = match v {
                Value::String(s) => s.clone(),
                Value::Null => continue,
                other => other.to_string(),
            };
            cmd_args.push("-f".into());
            cmd_args.push(format!("{k}={val}"));
        }
    }
    let arg_refs: Vec<&str> = cmd_args.iter().map(|s| s.as_str()).collect();
    let res = run_capture("gh", &arg_refs, None, 60);
    if let Some(p) = tmp_input {
        let _ = fs::remove_file(p);
    }
    match res {
        Ok((ok, out, err)) => {
            let mut text = if out.trim().is_empty() {
                if err.trim().is_empty() { "(GitHub không trả nội dung)".to_string() } else { err.trim().to_string() }
            } else if !ok && !err.trim().is_empty() {
                format!("{}\n{}", out.trim(), err.trim())
            } else {
                out.trim().to_string()
            };
            let chars: Vec<char> = text.chars().collect();
            if chars.len() > 9000 {
                text = format!(
                    "{}... (đã cắt bớt, tổng {} ký tự)",
                    chars[..9000].iter().collect::<String>(),
                    chars.len()
                );
            }
            if ok {
                text
            } else {
                format!("LỖI: GitHub API thất bại: {text}")
            }
        }
        Err(e) => format!("LỖI: {e}"),
    }
}

pub fn describe_api(args: &Value) -> String {
    let method = args.get("method").and_then(|v| v.as_str()).unwrap_or("GET").trim().to_uppercase();
    let endpoint = args.get("endpoint").and_then(|v| v.as_str()).unwrap_or("").trim().trim_start_matches('/');
    format!("Gọi GitHub API: {method} {endpoint} (có thể tạo hoặc sửa dữ liệu trên GitHub của bạn)")
}
