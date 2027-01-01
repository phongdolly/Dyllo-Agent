// Dyllo Agent - Index toan repo: dem file, phat hien ky hieu (ham/struct/class ...) va tim kiem nhanh.

use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

const SKIP_DIRS: &[&str] = &[
    "node_modules", ".git", "target", "dist", "build", ".next", "__pycache__", ".venv", "venv",
    ".idea", ".vscode", "vendor", "bin", "obj",
];
const CODE_EXTS: &[&str] = &[
    "rs", "py", "js", "mjs", "cjs", "ts", "tsx", "jsx", "go", "java", "c", "h", "cpp", "hpp",
    "cs", "rb", "php", "swift", "kt", "lua", "sql", "vue", "svelte", "html", "htm", "css", "scss",
    "json", "yaml", "yml", "toml", "xml", "md", "sh", "ps1", "bat", "cmd",
];

fn ext_of(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

fn is_code_ext(ext: &str) -> bool {
    CODE_EXTS.contains(&ext)
}

fn is_binary(path: &Path) -> bool {
    let Ok(mut f) = fs::File::open(path) else { return true };
    use std::io::Read;
    let mut buf = [0u8; 1024];
    let Ok(n) = f.read(&mut buf) else { return true };
    buf[..n].contains(&0)
}

fn collect_files(root: &Path, dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 8 || out.len() >= 4000 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            if SKIP_DIRS.contains(&name.as_str()) || name.starts_with(".dyllo") {
                continue;
            }
            collect_files(root, &p, depth + 1, out);
        } else if p.is_file() {
            out.push(p);
            if out.len() >= 4000 {
                return;
            }
        }
    }
}

fn extract_symbols(text: &str, ext: &str) -> Vec<(String, usize, String)> {
    // Tra ve (ten, dong 1-based, kind)
    let mut out: Vec<(String, usize, String)> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let t = line.trim_start();
        if t.len() > 220 {
            continue;
        }
        let mut sym: Option<(String, String)> = None;
        match ext {
            "rs" => {
                if t.starts_with("pub fn ") || t.starts_with("fn ") || t.starts_with("pub async fn ") || t.starts_with("async fn ") {
                    let rest = t.trim_start_matches("pub ").trim_start_matches("async ");
                    if let Some(r) = rest.strip_prefix("fn ") {
                        if let Some(name) = r.split(|c: char| !(c.is_alphanumeric() || c == '_')).next() {
                            if !name.is_empty() {
                                sym = Some((name.to_string(), "fn".to_string()));
                            }
                        }
                    }
                } else if t.starts_with("struct ") || t.starts_with("pub struct ") {
                    let r = t.trim_start_matches("pub ").trim_start_matches("struct ");
                    if let Some(name) = r.split(|c: char| !(c.is_alphanumeric() || c == '_')).next() {
                        if !name.is_empty() {
                            sym = Some((name.to_string(), "struct".to_string()));
                        }
                    }
                } else if t.starts_with("enum ") || t.starts_with("pub enum ") {
                    let r = t.trim_start_matches("pub ").trim_start_matches("enum ");
                    if let Some(name) = r.split(|c: char| !(c.is_alphanumeric() || c == '_')).next() {
                        if !name.is_empty() {
                            sym = Some((name.to_string(), "enum".to_string()));
                        }
                    }
                } else if t.starts_with("trait ") || t.starts_with("pub trait ") {
                    let r = t.trim_start_matches("pub ").trim_start_matches("trait ");
                    if let Some(name) = r.split(|c: char| !(c.is_alphanumeric() || c == '_')).next() {
                        if !name.is_empty() {
                            sym = Some((name.to_string(), "trait".to_string()));
                        }
                    }
                }
            }
            "py" => {
                if t.starts_with("def ") || t.starts_with("async def ") {
                    let r = t.trim_start_matches("async ");
                    if let Some(r) = r.strip_prefix("def ") {
                        if let Some(name) = r.split('(').next() {
                            if !name.trim().is_empty() {
                                sym = Some((name.trim().to_string(), "fn".to_string()));
                            }
                        }
                    }
                } else if t.starts_with("class ") {
                    if let Some(name) = t.strip_prefix("class ").and_then(|r| r.split([':', '(']).next()) {
                        if !name.trim().is_empty() {
                            sym = Some((name.trim().to_string(), "class".to_string()));
                        }
                    }
                }
            }
            "js" | "mjs" | "cjs" | "ts" | "tsx" | "jsx" | "vue" | "svelte" => {
                if t.starts_with("export function ")
                    || t.starts_with("function ")
                    || t.starts_with("export async function ")
                    || t.starts_with("async function ")
                {
                    let rest = t
                        .trim_start_matches("export ")
                        .trim_start_matches("async ")
                        .trim_start_matches("function ");
                    if let Some(name) = rest.split('(').next() {
                        let n = name.trim();
                        if !n.is_empty() && n.len() < 80 {
                            sym = Some((n.to_string(), "fn".to_string()));
                        }
                    }
                } else if t.starts_with("class ") || t.starts_with("export class ") {
                    let rest = t.trim_start_matches("export ").trim_start_matches("class ");
                    if let Some(name) = rest.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).next() {
                        if !name.is_empty() {
                            sym = Some((name.to_string(), "class".to_string()));
                        }
                    }
                } else if t.starts_with("const ") || t.starts_with("export const ") || t.starts_with("let ") || t.starts_with("export let ") {
                    let rest = t.trim_start_matches("export ").trim_start_matches("const ").trim_start_matches("let ");
                    if rest.contains(" = ") && (rest.contains("=>") || rest.contains("function")) {
                        if let Some(name) = rest.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).next() {
                            if !name.is_empty() && name.len() < 60 {
                                sym = Some((name.to_string(), "fn".to_string()));
                            }
                        }
                    }
                }
            }
            "go" => {
                if t.starts_with("func ") {
                    let r = t.strip_prefix("func ").unwrap_or("");
                    if let Some(r) = r.strip_prefix('(') {
                        if let Some(name) = r.split(')').nth(1).and_then(|x| x.trim().split('(').next()) {
                            sym = Some((name.to_string(), "fn".to_string()));
                        }
                    } else if let Some(name) = r.split('(').next() {
                        sym = Some((name.trim().to_string(), "fn".to_string()));
                    }
                } else if t.starts_with("type ") && t.contains(" struct") {
                    if let Some(name) = t.strip_prefix("type ").and_then(|r| r.split_whitespace().next()) {
                        sym = Some((name.to_string(), "struct".to_string()));
                    }
                }
            }
            "java" | "cs" | "c" | "h" | "cpp" | "hpp" | "kt" | "swift" => {
                if t.contains("class ") || t.contains("struct ") || t.contains("interface ") {
                    for kw in ["class ", "struct ", "interface "] {
                        if let Some(pos) = t.find(kw) {
                            let r = &t[pos + kw.len()..];
                            if let Some(name) = r.split(|c: char| !(c.is_alphanumeric() || c == '_')).next() {
                                if !name.is_empty() {
                                    sym = Some((name.to_string(), kw.trim().to_string()));
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        if let Some((name, kind)) = sym {
            if !out.iter().any(|(n, _, _)| n == &name) {
                out.push((name, i + 1, kind));
            }
        }
    }
    out
}

fn summarize_text(text: &str) -> String {
    // Lay dong mo ta dau tien co y nghia: comment hoac cau gioi thieu.
    for line in text.lines().take(25) {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if t.starts_with("//") || t.starts_with("#") || t.starts_with("/*") || t.starts_with("*") {
            let c = t.trim_start_matches(|ch| ch == '/' || ch == '#' || ch == '*' || ch == ' ').trim();
            if c.len() > 6 && !c.starts_with("!") {
                return c.chars().take(140).collect();
            }
        } else if t.starts_with("\"\"\"") || t.starts_with("'''") {
            let c = t.trim_matches('"').trim_matches('\'').trim();
            if c.len() > 6 {
                return c.chars().take(140).collect();
            }
        } else if t.starts_with("<h1") || t.starts_with("# ") || t.starts_with("export default") {
            return t.trim_start_matches('<').chars().take(140).collect();
        }
    }
    String::new()
}

pub fn build_tool_result(root: &Path, args: &Value) -> String {
    let started = Instant::now();
    let detail = args.get("detail").and_then(|v| v.as_str()).unwrap_or("summary");
    let path_filter = args.get("path").and_then(|v| v.as_str()).unwrap_or("").trim();
    let max_files = args.get("max_files").and_then(|v| v.as_i64()).unwrap_or(120).clamp(10, 500) as usize;
    let base = if path_filter.is_empty() {
        root.to_path_buf()
    } else {
        match crate::resolve_in_root(root, path_filter) {
            Ok(p) => p,
            Err(e) => return e,
        }
    };
    if !base.is_dir() {
        return format!("LỖI: '{}' không phải là thư mục.", if path_filter.is_empty() { "." } else { path_filter });
    }
    let mut files: Vec<PathBuf> = Vec::new();
    collect_files(&base, &base, 0, &mut files);
    // Tong hop theo thu muc va ngon ngu.
    let mut by_ext: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_dir: BTreeMap<String, usize> = BTreeMap::new();
    let mut total_bytes: u64 = 0;
    let mut code_files: Vec<PathBuf> = Vec::new();
    for f in &files {
        let size = f.metadata().map(|m| m.len()).unwrap_or(0);
        total_bytes += size;
        let ext = ext_of(f);
        let key = if ext.is_empty() { "(khong ro)".to_string() } else { ext.clone() };
        *by_ext.entry(key).or_insert(0) += 1;
        let rel = f.strip_prefix(root).unwrap_or(f).to_string_lossy().replace('\\', "/");
        let dir = rel.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_else(|| ".".to_string());
        *by_dir.entry(dir).or_insert(0) += 1;
        if is_code_ext(&ext) && size <= 600_000 && !is_binary(f) {
            code_files.push(f.clone());
        }
    }
    let mut out = String::new();
    out.push_str(&format!(
        "Index toàn repo ({}): {} tệp, tổng {} KB, {:.2} giây.\n",
        if path_filter.is_empty() { "." } else { path_filter },
        files.len(),
        total_bytes / 1024,
        started.elapsed().as_secs_f64()
    ));
    if detail == "symbols" {
        // Liet ke cac ham/struct/class trong cac tep (toi da max_files).
        let mut count = 0usize;
        for f in code_files.iter().take(max_files) {
            let Ok(text) = fs::read_to_string(f) else { continue };
            let ext = ext_of(f);
            let syms = extract_symbols(&text, &ext);
            if syms.is_empty() {
                continue;
            }
            let rel = f.strip_prefix(root).unwrap_or(f).to_string_lossy().replace('\\', "/");
            let list: Vec<String> = syms.iter().take(40).map(|(n, line, kind)| format!("{kind} {n} (dòng {line})")).collect();
            out.push_str(&format!("- {rel}: {}\n", list.join(", ")));
            count += 1;
            if out.len() > 12_000 || count >= 60 {
                out.push_str("... (đã rút gọn, dùng max_files/path để xem thêm)\n");
                break;
            }
        }
        if count == 0 {
            out.push_str("Không tìm thấy ký hiệu hàm/struct/class nào trong các tệp mã.\n");
        }
        return out;
    }
    // Summary: cau truc thu muc + ngon ngu.
    out.push_str("Phân bố theo đuôi tệp:\n");
    let mut exts: Vec<(String, usize)> = by_ext.into_iter().collect();
    exts.sort_by(|a, b| b.1.cmp(&a.1));
    for (ext, n) in exts.into_iter().take(12) {
        out.push_str(&format!("  .{ext}: {n}\n"));
    }
    out.push_str("Thư mục nhiều tệp nhất:\n");
    let mut dirs: Vec<(String, usize)> = by_dir.into_iter().collect();
    dirs.sort_by(|a, b| b.1.cmp(&a.1));
    for (d, n) in dirs.into_iter().take(12) {
        if d != "." {
            out.push_str(&format!("  {d}/: {n}\n"));
        }
    }
    if files.len() > 1 {
        out.push_str("Tệp gốc / quan trọng:\n");
        let root_names: Vec<String> = files
            .iter()
            .filter_map(|f| f.strip_prefix(root).ok())
            .filter(|r| !r.to_string_lossy().contains('/') && !r.to_string_lossy().contains('\\'))
            .take(20)
            .map(|r| r.to_string_lossy().replace('\\', "/"))
            .collect();
        if !root_names.is_empty() {
            out.push_str(&format!("  {}\n", root_names.join(", ")));
        }
        out.push_str("Tóm tắt một số tệp mã:\n");
        for f in code_files.iter().take(18) {
            let Ok(text) = fs::read_to_string(f) else { continue };
            let ext = ext_of(f);
            let syms = extract_symbols(&text, &ext);
            let rel = f.strip_prefix(root).unwrap_or(f).to_string_lossy().replace('\\', "/");
            let desc = summarize_text(&text);
            let mut parts: Vec<String> = Vec::new();
            if !desc.is_empty() {
                parts.push(desc);
            }
            if !syms.is_empty() {
                let names: Vec<String> = syms.iter().take(6).map(|(n, _, _)| n.clone()).collect();
                parts.push(format!("ký hiệu: {}", names.join(", ")));
            }
            out.push_str(&format!("- {rel}: {}\n", if parts.is_empty() { format!("{} dòng", text.lines().count()) } else { parts.join(" | ") }));
        }
    }
    let chars: Vec<char> = out.chars().collect();
    if chars.len() > 12_000 {
        format!("{}... (đã cắt bớt)", chars[..12_000].iter().collect::<String>())
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_py_js_rs() {
        let py = "def foo(x):\n  pass\nclass Bar:\n  pass\n";
        let s = extract_symbols(py, "py");
        assert!(s.iter().any(|(n, _, _)| n == "foo"));
        assert!(s.iter().any(|(n, _, _)| n == "Bar"));
        let rs = "pub fn hello() {}\nstruct Thing\n";
        let s2 = extract_symbols(rs, "rs");
        assert!(s2.iter().any(|(n, _, _)| n == "hello"));
        assert!(s2.iter().any(|(n, _, _)| n == "Thing"));
    }
}
