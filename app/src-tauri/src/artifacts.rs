// Tao tai lieu Word (.docx), Excel (.xlsx), PDF va slide (.pptx), kem ban xem truoc HTML.

use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub fn kind_of(path: &Path) -> Option<&'static str> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "docx" => Some("docx"),
        "xlsx" => Some("xlsx"),
        "pptx" => Some("pptx"),
        "pdf" => Some("pdf"),
        _ => None,
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Luu / doc ban xem truoc (HTML) trong thu muc cau hinh
// ---------------------------------------------------------------------------

fn save_preview(preview_file: &Path, html: &str) -> Result<(), String> {
    if let Some(dir) = preview_file.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("LỖI: không tạo được thư mục xem trước: {e}"))?;
    }
    let data = serde_json::json!({"mtime": now_ms(), "html": html});
    fs::write(preview_file, data.to_string()).map_err(|e| format!("LỖI: không lưu được bản xem trước: {e}"))
}

pub fn load_preview(preview_file: &Path) -> Result<String, String> {
    let raw = fs::read_to_string(preview_file).map_err(|_| {
        "Chưa có bản xem trước cho tệp này. Khung xem trước chỉ có cho tệp Word/Excel/PDF/slide do Dyllo Agent tạo trong app.".to_string()
    })?;
    let v: Value = serde_json::from_str(&raw).map_err(|e| format!("Bản xem trước bị lỗi: {e}"))?;
    Ok(v.get("html").and_then(|h| h.as_str()).unwrap_or("").to_string())
}

// Luu / doc metadata nguon (tieu de, markdown, sheets, slides...) de sua tai lieu sau nay.
pub fn save_meta(preview_file: &Path, meta: &Value) -> Result<(), String> {
    let raw = fs::read_to_string(preview_file).unwrap_or_else(|_| "{}".to_string());
    let mut v: Value = serde_json::from_str(&raw).unwrap_or_else(|_| json!({}));
    if !v.is_object() {
        v = json!({});
    }
    v["meta"] = meta.clone();
    fs::write(preview_file, v.to_string()).map_err(|e| format!("LỖI: không lưu được thông tin tài liệu: {e}"))
}

pub fn load_meta(preview_file: &Path) -> Option<Value> {
    let raw = fs::read_to_string(preview_file).ok()?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    v.get("meta").cloned()
}

// ---------------------------------------------------------------------------
// Tien ich chung: thoat XML/HTML, ZIP don gian (khong nen), doc markdown
// ---------------------------------------------------------------------------

fn xesc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

// Dong goi ZIP kieu "stored" (khong nen) - du cho OOXML va khong can thu vien ngoai.
fn build_zip(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let time: u16 = 0;
    let date: u16 = ((2026 - 1980) << 9) | (1 << 5) | 1;
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in entries {
        let crc = crc32(data);
        let size = data.len() as u32;
        let offset = out.len() as u32;
        let nb = name.as_bytes();
        out.extend_from_slice(&0x04034b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0x0800u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&time.to_le_bytes());
        out.extend_from_slice(&date.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(nb);
        out.extend_from_slice(data);

        central.extend_from_slice(&0x02014b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&time.to_le_bytes());
        central.extend_from_slice(&date.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(nb);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x06054b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[derive(Clone)]
enum Block {
    H(usize, String),
    Bullet(String),
    Num(String),
    Para(String),
    Table(Vec<Vec<String>>),
}

fn parse_blocks(text: &str) -> Vec<Block> {
    let norm = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut blocks: Vec<Block> = Vec::new();
    let mut para: Vec<String> = Vec::new();
    let mut table: Vec<Vec<String>> = Vec::new();
    for raw in norm.lines() {
        let line = raw.trim();
        if line.starts_with('|') && line.len() > 1 {
            if !para.is_empty() {
                blocks.push(Block::Para(para.join(" ")));
                para.clear();
            }
            let row: Vec<String> = line.trim_matches('|').split('|').map(|c| c.trim().to_string()).collect();
            let is_sep = !row.is_empty()
                && row.iter().all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':' || ch == ' '));
            if !is_sep {
                table.push(row);
            }
            continue;
        }
        if !table.is_empty() {
            blocks.push(Block::Table(std::mem::take(&mut table)));
        }
        if line.is_empty() {
            if !para.is_empty() {
                blocks.push(Block::Para(para.join(" ")));
                para.clear();
            }
            continue;
        }
        if line == "---" || line == "***" || line == "___" {
            if !para.is_empty() {
                blocks.push(Block::Para(para.join(" ")));
                para.clear();
            }
            continue;
        }
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if hashes >= 1 && hashes <= 6 && line.chars().nth(hashes) == Some(' ') {
            if !para.is_empty() {
                blocks.push(Block::Para(para.join(" ")));
                para.clear();
            }
            let lvl = hashes.min(3);
            blocks.push(Block::H(lvl, line[hashes..].trim().to_string()));
            continue;
        }
        if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")).or_else(|| line.strip_prefix("• ")) {
            if !para.is_empty() {
                blocks.push(Block::Para(para.join(" ")));
                para.clear();
            }
            blocks.push(Block::Bullet(rest.trim().to_string()));
            continue;
        }
        let mut num_rest: Option<String> = None;
        if let Some(pos) = line.find(". ") {
            if pos > 0 && pos <= 3 && line[..pos].chars().all(|c| c.is_ascii_digit()) {
                num_rest = Some(line[pos + 2..].trim().to_string());
            }
        }
        if let Some(r) = num_rest {
            if !para.is_empty() {
                blocks.push(Block::Para(para.join(" ")));
                para.clear();
            }
            blocks.push(Block::Num(r));
            continue;
        }
        para.push(line.to_string());
    }
    if !table.is_empty() {
        blocks.push(Block::Table(table));
    }
    if !para.is_empty() {
        blocks.push(Block::Para(para.join(" ")));
    }
    blocks
}

fn inline_runs(text: &str) -> Vec<(String, bool)> {
    let clean = text.replace('`', "");
    let parts: Vec<&str> = clean.split("**").collect();
    let mut out: Vec<(String, bool)> = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        if p.is_empty() {
            continue;
        }
        out.push((p.to_string(), i % 2 == 1));
    }
    if out.is_empty() {
        out.push((String::new(), false));
    }
    out
}

fn inline_html(text: &str) -> String {
    inline_runs(text)
        .into_iter()
        .map(|(t, b)| {
            if b {
                format!("<strong>{}</strong>", xesc(&t))
            } else {
                xesc(&t)
            }
        })
        .collect()
}

fn blocks_to_html(blocks: &[Block]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < blocks.len() {
        match &blocks[i] {
            Block::H(1, t) => {
                out.push_str(&format!("<h1>{}</h1>", inline_html(t)));
                i += 1;
            }
            Block::H(2, t) => {
                out.push_str(&format!("<h2>{}</h2>", inline_html(t)));
                i += 1;
            }
            Block::H(_, t) => {
                out.push_str(&format!("<h3>{}</h3>", inline_html(t)));
                i += 1;
            }
            Block::Para(t) => {
                out.push_str(&format!("<p>{}</p>", inline_html(t)));
                i += 1;
            }
            Block::Bullet(_) => {
                out.push_str("<ul>");
                while i < blocks.len() {
                    if let Block::Bullet(t) = &blocks[i] {
                        out.push_str(&format!("<li>{}</li>", inline_html(t)));
                        i += 1;
                    } else {
                        break;
                    }
                }
                out.push_str("</ul>");
            }
            Block::Num(_) => {
                out.push_str("<ol>");
                while i < blocks.len() {
                    if let Block::Num(t) = &blocks[i] {
                        out.push_str(&format!("<li>{}</li>", inline_html(t)));
                        i += 1;
                    } else {
                        break;
                    }
                }
                out.push_str("</ol>");
            }
            Block::Table(rows) => {
                out.push_str("<table>");
                for (ri, row) in rows.iter().enumerate() {
                    out.push_str("<tr>");
                    for cell in row {
                        if ri == 0 {
                            out.push_str(&format!("<th>{}</th>", inline_html(cell)));
                        } else {
                            out.push_str(&format!("<td>{}</td>", inline_html(cell)));
                        }
                    }
                    out.push_str("</tr>");
                }
                out.push_str("</table>");
                i += 1;
            }
        }
    }
    out
}

fn html_page(kind: &str, body: &str) -> String {
    let css = match kind {
        "xlsx" => XLSX_CSS,
        "pptx" => PPTX_CSS,
        _ => DOC_CSS,
    };
    format!(
        "<!doctype html><html lang=\"vi\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Dyllo Preview</title><style>{css}</style></head><body class=\"k-{kind}\">{body}</body></html>"
    )
}

const DOC_CSS: &str = r#"
*{box-sizing:border-box;-webkit-print-color-adjust:exact;print-color-adjust:exact}
html,body{margin:0;padding:0}
body{font-family:"Segoe UI",Arial,sans-serif;color:#1f2937;background:#eef1f6;line-height:1.6;font-size:15px}
.page{max-width:820px;width:100%;margin:0 auto;background:#fff;padding:48px 56px;min-height:100vh;box-shadow:0 2px 18px rgba(15,23,42,.12)}
h1{font-size:28px;line-height:1.25;color:#1f3864;margin:0 0 18px;padding-bottom:10px;border-bottom:3px solid #4472c4}
h2{font-size:21px;line-height:1.3;color:#2e5597;margin:24px 0 10px}
h3{font-size:17px;color:#334155;margin:18px 0 8px}
p{margin:0 0 12px}
ul,ol{margin:0 0 12px;padding-left:26px}
li{margin:4px 0}
strong{font-weight:700;color:#0f172a}
table{border-collapse:collapse;width:100%;margin:12px 0 18px;font-size:14px}
th,td{border:1px solid #b8c4d6;padding:7px 10px;text-align:left;vertical-align:top}
th{background:#dce6f5;font-weight:700;color:#1f3864}
tr:nth-child(even) td{background:#f7f9fc}
@media (max-width:560px){.page{padding:22px 18px}h1{font-size:22px}h2{font-size:18px}}
@media print{body{background:#fff}.page{box-shadow:none;max-width:none;padding:0;min-height:0}}
@page{size:A4;margin:18mm 16mm}
"#;

const XLSX_CSS: &str = r#"
*{box-sizing:border-box}
html,body{margin:0;padding:0}
body{font-family:"Segoe UI",Arial,sans-serif;background:#eef1f6;color:#1f2937;padding:12px}
.sheet{background:#fff;border:1px solid #cfd9e8;border-radius:9px;overflow:hidden;margin:0 0 14px;box-shadow:0 2px 10px rgba(15,23,42,.08)}
.sheet h2{margin:0;padding:9px 12px;font-size:13px;font-weight:700;color:#fff;background:linear-gradient(135deg,#1f3864,#2e5597)}
.grid-wrap{overflow-x:auto}
table{border-collapse:collapse;font-size:12.5px;min-width:100%}
th,td{border:1px solid #d5dce8;padding:6px 9px;text-align:left;white-space:nowrap;vertical-align:top}
tr:first-child th{background:#dce6f5;color:#1f3864;font-weight:700}
td.n,th.n{text-align:right;font-variant-numeric:tabular-nums}
td.f{font-family:Consolas,monospace;color:#2e5597}
.empty{padding:10px 12px;color:#64748b;font-size:12px}
"#;

const PPTX_CSS: &str = r#"
*{box-sizing:border-box}
html,body{margin:0;padding:0}
body{font-family:"Segoe UI",Arial,sans-serif;background:#e9edf4;padding:12px}
.slide{position:relative;aspect-ratio:16/9;width:100%;background:linear-gradient(135deg,#ffffff,#f4f8ff);border:1px solid #c9d6ea;border-radius:10px;box-shadow:0 4px 16px rgba(15,23,42,.12);padding:22px 26px;margin:0 0 14px;overflow:hidden;display:flex;flex-direction:column}
.slide .num{position:absolute;top:8px;right:12px;font-size:10px;color:#8a97ad;letter-spacing:.3px}
.slide h2{color:#1f3864;font-size:20px;line-height:1.25;margin:0 0 12px;padding-bottom:8px;border-bottom:3px solid #4472c4}
.slide ul{margin:0;padding-left:20px;overflow:hidden}
.slide li{font-size:14px;line-height:1.45;margin:5px 0;color:#25324a}
.slide.title{justify-content:center;text-align:center;background:linear-gradient(135deg,#1f3864,#2e5597);border-color:#16294a}
.slide.title h2{color:#fff;border:0;font-size:24px;padding:0;margin:0}
.slide.title .num{color:#b9cdf5}
"#;

// ---------------------------------------------------------------------------
// Word (.docx)
// ---------------------------------------------------------------------------

const CONTENT_TYPES_DOCX: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;

const ROOT_RELS_DOCX: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

fn docx_runs(text: &str, bold_all: bool, sz: u32, color: Option<&str>) -> String {
    let mut out = String::new();
    for (t, b) in inline_runs(text) {
        let mut rpr = String::new();
        if b || bold_all {
            rpr.push_str("<w:b/><w:bCs/>");
        }
        rpr.push_str(&format!("<w:sz w:val=\"{sz}\"/><w:szCs w:val=\"{sz}\"/>"));
        if let Some(c) = color {
            rpr.push_str(&format!("<w:color w:val=\"{c}\"/>"));
        }
        out.push_str(&format!("<w:r><w:rPr>{rpr}</w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>", xesc(&t)));
    }
    if out.is_empty() {
        out.push_str("<w:r><w:t xml:space=\"preserve\"></w:t></w:r>");
    }
    out
}

fn docx_prefix(text: &str, sz: u32) -> String {
    format!(
        "<w:r><w:rPr><w:sz w:val=\"{sz}\"/><w:szCs w:val=\"{sz}\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>",
        xesc(text)
    )
}

fn docx_heading(text: &str, sz: u32, color: &str) -> String {
    format!(
        "<w:p><w:pPr><w:keepNext/><w:spacing w:before=\"320\" w:after=\"140\"/></w:pPr>{}</w:p>",
        docx_runs(text, true, sz, Some(color))
    )
}

fn docx_table(rows: &[Vec<String>]) -> String {
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0).max(1);
    let width = 9638 / cols as i32;
    let border = "<w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"B8C4D6\"/><w:left w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"B8C4D6\"/><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"B8C4D6\"/><w:right w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"B8C4D6\"/><w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"B8C4D6\"/><w:insideV w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"B8C4D6\"/>";
    let mut xml = format!("<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders>{border}</w:tblBorders></w:tblPr>");
    for (ri, row) in rows.iter().enumerate() {
        xml.push_str("<w:tr>");
        for ci in 0..cols {
            let cell = row.get(ci).map(|s| s.as_str()).unwrap_or("");
            let shade = if ri == 0 { "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"DCE6F5\"/>" } else { "" };
            xml.push_str(&format!(
                "<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/>{shade}</w:tcPr><w:p><w:pPr><w:spacing w:after=\"40\"/></w:pPr>{}</w:p></w:tc>",
                docx_runs(cell, ri == 0, 20, None)
            ));
        }
        xml.push_str("</w:tr>");
    }
    xml.push_str("</w:tbl><w:p><w:pPr><w:spacing w:after=\"80\"/></w:pPr></w:p>");
    xml
}

fn docx_body(blocks: &[Block]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < blocks.len() {
        match &blocks[i] {
            Block::H(1, t) => {
                out.push_str(&docx_heading(t, 36, "1F3864"));
                i += 1;
            }
            Block::H(2, t) => {
                out.push_str(&docx_heading(t, 28, "2E5597"));
                i += 1;
            }
            Block::H(_, t) => {
                out.push_str(&docx_heading(t, 24, "334155"));
                i += 1;
            }
            Block::Para(t) => {
                out.push_str(&format!(
                    "<w:p><w:pPr><w:spacing w:after=\"140\" w:line=\"276\" w:lineRule=\"auto\"/></w:pPr>{}</w:p>",
                    docx_runs(t, false, 22, None)
                ));
                i += 1;
            }
            Block::Bullet(_) => {
                while i < blocks.len() {
                    if let Block::Bullet(t) = &blocks[i] {
                        out.push_str(&format!(
                            "<w:p><w:pPr><w:ind w:left=\"420\" w:hanging=\"250\"/><w:spacing w:after=\"80\" w:line=\"276\" w:lineRule=\"auto\"/></w:pPr>{}{}</w:p>",
                            docx_prefix("•  ", 22),
                            docx_runs(t, false, 22, None)
                        ));
                        i += 1;
                    } else {
                        break;
                    }
                }
            }
            Block::Num(_) => {
                let mut n = 0;
                while i < blocks.len() {
                    if let Block::Num(t) = &blocks[i] {
                        n += 1;
                        out.push_str(&format!(
                            "<w:p><w:pPr><w:ind w:left=\"420\" w:hanging=\"300\"/><w:spacing w:after=\"80\" w:line=\"276\" w:lineRule=\"auto\"/></w:pPr>{}{}</w:p>",
                            docx_prefix(&format!("{n}. "), 22),
                            docx_runs(t, false, 22, None)
                        ));
                        i += 1;
                    } else {
                        break;
                    }
                }
            }
            Block::Table(rows) => {
                out.push_str(&docx_table(rows));
                i += 1;
            }
        }
    }
    out
}

pub fn create_docx(full: &Path, title: &str, content: &str, preview_file: &Path) -> Result<String, String> {
    let mut blocks = parse_blocks(content);
    let t = title.trim();
    if !t.is_empty() {
        let first_same = matches!(blocks.first(), Some(Block::H(1, h)) if h.trim().eq_ignore_ascii_case(t));
        if !first_same {
            blocks.insert(0, Block::H(1, t.to_string()));
        }
    }
    if blocks.is_empty() {
        return Err("LỖI: nội dung tài liệu trống".into());
    }
    let body = docx_body(&blocks);
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1134\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>"
    );
    let files = vec![
        ("[Content_Types].xml".to_string(), CONTENT_TYPES_DOCX.as_bytes().to_vec()),
        ("_rels/.rels".to_string(), ROOT_RELS_DOCX.as_bytes().to_vec()),
        ("word/document.xml".to_string(), document.into_bytes()),
    ];
    fs::write(full, build_zip(&files)).map_err(|e| format!("LỖI: không ghi được tệp: {e}"))?;
    let html = html_page("docx", &format!("<div class=\"page\">{}</div>", blocks_to_html(&blocks)));
    save_preview(preview_file, &html)?;
    let _ = save_meta(preview_file, &json!({"kind":"docx","title":t,"content":content}));
    let heads = blocks.iter().filter(|b| matches!(b, Block::H(_, _))).count();
    let tables = blocks.iter().filter(|b| matches!(b, Block::Table(_))).count();
    let paras = blocks.iter().filter(|b| matches!(b, Block::Para(_))).count();
    Ok(format!("tài liệu Word ({heads} tiêu đề, {paras} đoạn, {tables} bảng)"))
}

// ---------------------------------------------------------------------------
// Excel (.xlsx)
// ---------------------------------------------------------------------------

const CONTENT_TYPES_XLSX_HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>"#;

const ROOT_RELS_XLSX: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;

const STYLES_XLSX: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/></cellXfs></styleSheet>"#;

struct SheetData {
    name: String,
    rows: Vec<Vec<Value>>,
}

fn parse_sheets(v: &Value) -> Result<Vec<SheetData>, String> {
    let arr = v.as_array().ok_or_else(|| "LỖI: sheets phải là mảng".to_string())?;
    if arr.is_empty() {
        return Err("LỖI: thiếu sheets (cần ít nhất 1 sheet)".into());
    }
    let mut out: Vec<SheetData> = Vec::new();
    let mut used: Vec<String> = Vec::new();
    for (si, sh) in arr.iter().take(30).enumerate() {
        let raw_name = sh.get("name").and_then(|x| x.as_str()).unwrap_or("").trim();
        let mut name: String = if raw_name.is_empty() { format!("Sheet{}", si + 1) } else { raw_name.to_string() };
        name = name.chars().filter(|c| !matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\')).collect();
        name = name.chars().take(31).collect::<String>().trim().to_string();
        if name.is_empty() {
            name = format!("Sheet{}", si + 1);
        }
        let base = name.clone();
        let mut n = 2;
        while used.iter().any(|u| u.eq_ignore_ascii_case(&name)) {
            let prefix: String = base.chars().take(27).collect();
            name = format!("{prefix}_{n}");
            n += 1;
        }
        used.push(name.clone());
        let rows_arr = sh.get("rows").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        let mut rows: Vec<Vec<Value>> = Vec::new();
        for r in rows_arr.iter().take(5000) {
            let cells = r.as_array().cloned().unwrap_or_default();
            rows.push(cells.into_iter().take(80).collect());
        }
        out.push(SheetData { name, rows });
    }
    Ok(out)
}

fn col_letter(mut ci: usize) -> String {
    let mut s = String::new();
    ci += 1;
    while ci > 0 {
        let rem = (ci - 1) % 26;
        s.insert(0, (b'A' + rem as u8) as char);
        ci = (ci - 1) / 26;
    }
    s
}

fn num_text(v: &Value) -> String {
    if let Some(i) = v.as_i64() {
        return i.to_string();
    }
    if let Some(u) = v.as_u64() {
        return u.to_string();
    }
    if let Some(f) = v.as_f64() {
        if f.fract() == 0.0 && f.abs() < 1e15 {
            return format!("{}", f as i64);
        }
        let s = format!("{f:.10}");
        return s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    v.to_string()
}

fn xlsx_cell(ci: usize, ri: usize, v: &Value, header: bool) -> String {
    if v.is_null() {
        return String::new();
    }
    let r = format!("{}{}", col_letter(ci), ri + 1);
    let s_attr = if header { " s=\"1\"" } else { "" };
    match v {
        Value::Number(_) => format!("<c r=\"{r}\"{s_attr}><v>{}</v></c>", num_text(v)),
        Value::Bool(b) => format!("<c r=\"{r}\"{s_attr} t=\"b\"><v>{}</v></c>", if *b { 1 } else { 0 }),
        Value::String(st) => {
            if let Some(f) = st.strip_prefix('=') {
                if !f.trim().is_empty() {
                    return format!("<c r=\"{r}\"{s_attr}><f>{}</f></c>", xesc(f.trim()));
                }
            }
            format!("<c r=\"{r}\"{s_attr} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", xesc(st))
        }
        other => format!(
            "<c r=\"{r}\"{s_attr} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
            xesc(&other.to_string())
        ),
    }
}

fn xlsx_sheet_xml(sheet: &SheetData) -> String {
    let ncols = sheet.rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let nrows = sheet.rows.len();
    let last = if ncols > 0 && nrows > 0 {
        format!("A1:{}{}", col_letter(ncols - 1), nrows)
    } else {
        "A1".to_string()
    };
    let mut cols_xml = String::new();
    if ncols > 0 {
        cols_xml.push_str("<cols>");
        for ci in 0..ncols {
            let mut maxw = 8usize;
            for row in sheet.rows.iter().take(60) {
                if let Some(cell) = row.get(ci) {
                    let text = match cell {
                        Value::String(s) => s.clone(),
                        Value::Number(_) => num_text(cell),
                        Value::Bool(_) => "TRUE".to_string(),
                        _ => String::new(),
                    };
                    maxw = maxw.max(text.chars().count() + 2);
                }
            }
            let w = maxw.min(50);
            cols_xml.push_str(&format!("<col min=\"{}\" max=\"{}\" width=\"{w}.0\" customWidth=\"1\"/>", ci + 1, ci + 1));
        }
        cols_xml.push_str("</cols>");
    }
    let mut rows_xml = String::new();
    for (ri, row) in sheet.rows.iter().enumerate() {
        let mut cells = String::new();
        for (ci, v) in row.iter().enumerate() {
            cells.push_str(&xlsx_cell(ci, ri, v, ri == 0));
        }
        if !cells.is_empty() {
            rows_xml.push_str(&format!("<row r=\"{}\">{cells}</row>", ri + 1));
        }
    }
    let data_xml = if rows_xml.is_empty() { "<sheetData/>".to_string() } else { format!("<sheetData>{rows_xml}</sheetData>") };
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><dimension ref=\"{last}\"/>{cols_xml}{data_xml}</worksheet>")
}

fn xlsx_preview_html(sheets: &[SheetData]) -> String {
    let mut out = String::new();
    for s in sheets {
        out.push_str(&format!("<div class=\"sheet\"><h2>{}</h2>", xesc(&s.name)));
        let has_cells = s.rows.iter().any(|r| r.iter().any(|c| !c.is_null() && !c.is_string() || c.as_str().map(|t| !t.is_empty()).unwrap_or(false)));
        if !has_cells {
            out.push_str("<div class=\"empty\">(sheet trống)</div></div>");
            continue;
        }
        out.push_str("<div class=\"grid-wrap\"><table>");
        for (ri, row) in s.rows.iter().enumerate() {
            if row.iter().all(|c| c.is_null()) && ri > 0 {
                continue;
            }
            out.push_str("<tr>");
            for v in row {
                let (text, cls) = match v {
                    Value::Null => (String::new(), ""),
                    Value::String(st) => {
                        if st.starts_with('=') {
                            (st.clone(), "f")
                        } else {
                            (st.clone(), "")
                        }
                    }
                    Value::Number(_) => (num_text(v), "n"),
                    Value::Bool(b) => (if *b { "TRUE".to_string() } else { "FALSE".to_string() }, ""),
                    other => (other.to_string(), ""),
                };
                let tag = if ri == 0 { "th" } else { "td" };
                out.push_str(&format!("<{tag} class=\"{cls}\">{}</{tag}>", xesc(&text)));
            }
            out.push_str("</tr>");
        }
        out.push_str("</table></div></div>");
    }
    out
}

pub fn create_xlsx(full: &Path, sheets_val: Value, preview_file: &Path) -> Result<String, String> {
    let sheets = parse_sheets(&sheets_val)?;
    let n = sheets.len();
    let mut workbook_sheets = String::new();
    let mut wb_rels = String::new();
    let mut ct_overrides = String::new();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for (i, s) in sheets.iter().enumerate() {
        let rid = i + 1;
        workbook_sheets.push_str(&format!(
            "<sheet name=\"{}\" sheetId=\"{rid}\" r:id=\"rId{rid}\"/>",
            xesc(&s.name)
        ));
        wb_rels.push_str(&format!(
            "<Relationship Id=\"rId{rid}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{rid}.xml\"/>"
        ));
        ct_overrides.push_str(&format!(
            "<Override PartName=\"/xl/worksheets/sheet{rid}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"
        ));
        files.push((format!("xl/worksheets/sheet{rid}.xml"), xlsx_sheet_xml(s).into_bytes()));
    }
    wb_rels.push_str(&format!(
        "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>",
        n + 1
    ));
    let content_types = format!("{CONTENT_TYPES_XLSX_HEAD}{ct_overrides}</Types>");
    let workbook = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>{workbook_sheets}</sheets><calcPr calcId=\"191029\" fullCalcOnLoad=\"1\"/></workbook>"
    );
    let workbook_rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{wb_rels}</Relationships>"
    );
    let mut all: Vec<(String, Vec<u8>)> = vec![
        ("[Content_Types].xml".to_string(), content_types.into_bytes()),
        ("_rels/.rels".to_string(), ROOT_RELS_XLSX.as_bytes().to_vec()),
        ("xl/workbook.xml".to_string(), workbook.into_bytes()),
        ("xl/_rels/workbook.xml.rels".to_string(), workbook_rels.into_bytes()),
        ("xl/styles.xml".to_string(), STYLES_XLSX.as_bytes().to_vec()),
    ];
    all.append(&mut files);
    fs::write(full, build_zip(&all)).map_err(|e| format!("LỖI: không ghi được tệp: {e}"))?;
    let html = html_page("xlsx", &xlsx_preview_html(&sheets));
    save_preview(preview_file, &html)?;
    let _ = save_meta(preview_file, &json!({"kind":"xlsx","sheets":sheets_val}));
    let total_rows: usize = sheets.iter().map(|s| s.rows.len()).sum();
    Ok(format!("bảng tính Excel ({n} sheet, {total_rows} dòng)"))
}

// ---------------------------------------------------------------------------
// Slide (.pptx)
// ---------------------------------------------------------------------------

struct SlideData {
    title: String,
    items: Vec<String>,
}

fn parse_slides(title: &str, v: &Value) -> Result<Vec<SlideData>, String> {
    let arr = v.as_array().cloned().unwrap_or_default();
    let mut out: Vec<SlideData> = Vec::new();
    let t = title.trim();
    let first_same = arr
        .first()
        .and_then(|s| s.get("title"))
        .and_then(|x| x.as_str())
        .map(|x| x.trim() == t)
        .unwrap_or(false);
    if !t.is_empty() && !first_same {
        out.push(SlideData { title: t.to_string(), items: Vec::new() });
    }
    for s in arr.iter().take(60) {
        let st: String = s.get("title").and_then(|x| x.as_str()).unwrap_or("").trim().chars().take(300).collect();
        let mut items: Vec<String> = Vec::new();
        if let Some(bs) = s.get("bullets").and_then(|x| x.as_array()) {
            for b in bs {
                if let Some(bt) = b.as_str() {
                    let bt = bt.trim();
                    if !bt.is_empty() {
                        items.push(bt.chars().take(500).collect());
                    }
                }
            }
        }
        if items.is_empty() {
            if let Some(c) = s.get("content").and_then(|x| x.as_str()) {
                for line in c.lines() {
                    let lt = line.trim();
                    let lt = lt.trim_start_matches('#').trim().trim_start_matches("- ").trim_start_matches("* ").trim();
                    if !lt.is_empty() {
                        items.push(lt.chars().take(500).collect());
                    }
                }
            }
        }
        items.truncate(14);
        if st.is_empty() && items.is_empty() {
            continue;
        }
        out.push(SlideData {
            title: if st.is_empty() { "(Không tiêu đề)".to_string() } else { st },
            items,
        });
    }
    if out.is_empty() {
        return Err("LỖI: thiếu slides (cần ít nhất 1 slide có title hoặc bullets)".into());
    }
    Ok(out)
}

fn pptx_textbox(id: u32, name: &str, x: i64, y: i64, cx: i64, cy: i64, paras: &str) -> String {
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap=\"square\" anchor=\"t\"><a:normAutofit/></a:bodyPr><a:lstStyle/>{paras}</p:txBody></p:sp>"
    )
}

fn pptx_slide_xml(s: &SlideData, title_only: bool) -> String {
    let mut shapes = String::new();
    let color = if title_only { "FFFFFF" } else { "1F3864" };
    let (off_y, ext_cy, sz, algn) = if title_only {
        (2011680i64, 1828800i64, 4000u32, "ctr")
    } else {
        (457200i64, 1143000i64, 3200u32, "l")
    };
    let title_par = format!(
        "<a:p><a:pPr algn=\"{algn}\"/><a:r><a:rPr lang=\"vi-VN\" sz=\"{sz}\" b=\"1\" dirty=\"0\"><a:solidFill><a:srgbClr val=\"{color}\"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p>",
        xesc(&s.title)
    );
    shapes.push_str(&pptx_textbox(2, "Title", 685800, off_y, 10820400, ext_cy, &title_par));
    if !s.items.is_empty() {
        let mut paras = String::new();
        for it in &s.items {
            paras.push_str(&format!(
                "<a:p><a:pPr marL=\"342900\" indent=\"-342900\"><a:buFont typeface=\"Arial\"/><a:buChar char=\"•\"/></a:pPr><a:r><a:rPr lang=\"vi-VN\" sz=\"2000\" dirty=\"0\"><a:solidFill><a:srgbClr val=\"25324A\"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p>",
                xesc(it)
            ));
        }
        shapes.push_str(&pptx_textbox(3, "Content", 685800, 1828800, 10820400, 4200000, &paras));
    }
    let bg = if title_only {
        "<p:bg><p:bgPr><a:solidFill><a:srgbClr val=\"1F3864\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>"
    } else {
        ""
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:sld xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"><p:cSld>{bg}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
    )
}

const PPTX_THEME: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Office Theme"><a:themeElements><a:clrScheme name="Office"><a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1><a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="44546A"/></a:dk2><a:lt2><a:srgbClr val="E7E6E6"/></a:lt2><a:accent1><a:srgbClr val="4472C4"/></a:accent1><a:accent2><a:srgbClr val="ED7D31"/></a:accent2><a:accent3><a:srgbClr val="A5A5A5"/></a:accent3><a:accent4><a:srgbClr val="FFC000"/></a:accent4><a:accent5><a:srgbClr val="5B9BD5"/></a:accent5><a:accent6><a:srgbClr val="70AD47"/></a:accent6><a:hlink><a:srgbClr val="0563C1"/></a:hlink><a:folHlink><a:srgbClr val="954F72"/></a:folHlink></a:clrScheme><a:fontScheme name="Office"><a:majorFont><a:latin typeface="Calibri Light"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme><a:fmtScheme name="Office"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="12700"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements><a:objectDefaults/><a:extraClrSchemeLst/></a:theme>"#;

const PPTX_MASTER: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr></p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst></p:sldMaster>"#;

const PPTX_MASTER_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/></Relationships>"#;

const PPTX_LAYOUT: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="blank" preserve="1"><p:cSld name="Blank"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"#;

const PPTX_LAYOUT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/></Relationships>"#;

const SLIDE_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/></Relationships>"#;

fn slides_to_html(slides: &[SlideData]) -> String {
    let mut out = String::new();
    for (i, s) in slides.iter().enumerate() {
        let title_only = s.items.is_empty();
        out.push_str(&format!(
            "<div class=\"slide{}\"><div class=\"num\">Slide {} / {}</div><h2>{}</h2>",
            if title_only { " title" } else { "" },
            i + 1,
            slides.len(),
            inline_html(&s.title)
        ));
        if !s.items.is_empty() {
            out.push_str("<ul>");
            for it in &s.items {
                out.push_str(&format!("<li>{}</li>", inline_html(it)));
            }
            out.push_str("</ul>");
        }
        out.push_str("</div>");
    }
    out
}

pub fn create_pptx(full: &Path, title: &str, slides_val: Value, preview_file: &Path) -> Result<String, String> {
    let slides = parse_slides(title, &slides_val)?;
    let n = slides.len();
    let mut ct_slides = String::new();
    let mut pres_slides = String::new();
    let mut pres_rels = String::from(
        "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster\" Target=\"slideMasters/slideMaster1.xml\"/>",
    );
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for (i, s) in slides.iter().enumerate() {
        let idx = i + 1;
        let rid = idx + 1;
        ct_slides.push_str(&format!(
            "<Override PartName=\"/ppt/slides/slide{idx}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>"
        ));
        pres_slides.push_str(&format!("<p:sldId id=\"{}\" r:id=\"rId{rid}\"/>", 255 + idx));
        pres_rels.push_str(&format!(
            "<Relationship Id=\"rId{rid}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide{idx}.xml\"/>"
        ));
        files.push((format!("ppt/slides/slide{idx}.xml"), pptx_slide_xml(s, s.items.is_empty()).into_bytes()));
        files.push((format!("ppt/slides/_rels/slide{idx}.xml.rels"), SLIDE_RELS.as_bytes().to_vec()));
    }
    let content_types = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/ppt/presentation.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml\"/><Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml\"/><Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml\"/><Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>{ct_slides}</Types>"
    );
    let root_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"ppt/presentation.xml\"/></Relationships>";
    let presentation = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:presentation xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" saveSubsetFonts=\"1\"><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldIdLst>{pres_slides}</p:sldIdLst><p:sldSz cx=\"12192000\" cy=\"6858000\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>"
    );
    let presentation_rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{pres_rels}</Relationships>"
    );
    let mut all: Vec<(String, Vec<u8>)> = vec![
        ("[Content_Types].xml".to_string(), content_types.into_bytes()),
        ("_rels/.rels".to_string(), root_rels.as_bytes().to_vec()),
        ("ppt/presentation.xml".to_string(), presentation.into_bytes()),
        ("ppt/_rels/presentation.xml.rels".to_string(), presentation_rels.into_bytes()),
        ("ppt/slideMasters/slideMaster1.xml".to_string(), PPTX_MASTER.as_bytes().to_vec()),
        ("ppt/slideMasters/_rels/slideMaster1.xml.rels".to_string(), PPTX_MASTER_RELS.as_bytes().to_vec()),
        ("ppt/slideLayouts/slideLayout1.xml".to_string(), PPTX_LAYOUT.as_bytes().to_vec()),
        ("ppt/slideLayouts/_rels/slideLayout1.xml.rels".to_string(), PPTX_LAYOUT_RELS.as_bytes().to_vec()),
        ("ppt/theme/theme1.xml".to_string(), PPTX_THEME.as_bytes().to_vec()),
    ];
    all.append(&mut files);
    fs::write(full, build_zip(&all)).map_err(|e| format!("LỖI: không ghi được tệp: {e}"))?;
    let html = html_page("pptx", &slides_to_html(&slides));
    save_preview(preview_file, &html)?;
    let _ = save_meta(preview_file, &json!({"kind":"pptx","title":title,"slides":slides_val}));
    Ok(format!("bài trình chiếu PowerPoint ({n} slide)"))
}

// ---------------------------------------------------------------------------
// PDF (in HTML bang Chrome/Edge headless)
// ---------------------------------------------------------------------------

fn file_url(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file:///");
    for b in s.bytes() {
        let keep = b.is_ascii_alphanumeric() || matches!(b, b'/' | b':' | b'-' | b'_' | b'.' | b'~');
        if keep {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Sua tai lieu da tao (.docx, .xlsx, .pptx, .pdf) dua tren metadata sidecar
// ---------------------------------------------------------------------------

fn replace_all_ci(hay: &str, find: &str, rep: &str) -> String {
    if find.is_empty() {
        return hay.to_string();
    }
    hay.replace(find, rep)
}

pub fn edit_document(full: &Path, preview_file: &Path, args: &Value) -> Result<String, String> {
    let kind = kind_of(full).ok_or_else(|| "LỖI: định dạng tài liệu không được hỗ trợ để sửa (chỉ .docx/.xlsx/.pptx/.pdf).".to_string())?;
    let op = args.get("op").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
    let meta = load_meta(preview_file).unwrap_or_else(|| json!({"kind": kind}));
    let changed_desc: String;
    match kind {
        "docx" | "pdf" => {
            let mut title = meta.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let mut content = meta.get("content").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if title.is_empty() && content.is_empty() {
                // Danh muc cu chua co meta: doc lai van ban tu tep de khoi phuc.
                content = crate::docread::extract_text(full).unwrap_or_default();
            }
            match op.as_str() {
                "replace" => {
                    let find = args.get("find").and_then(|v| v.as_str()).unwrap_or("");
                    let replace = args.get("replace").and_then(|v| v.as_str()).unwrap_or("");
                    if find.is_empty() {
                        return Err("LỖI: thiếu find (nội dung cần thay).".into());
                    }
                    let n = content.matches(find).count();
                    if n == 0 {
                        return Err(format!("LỖI: không tìm thấy '{find}' trong tài liệu. Hãy dùng replace with_empty_check hoặc đọc lại nội dung."));
                    }
                    content = replace_all_ci(&content, find, replace);
                    if !title.is_empty() {
                        title = replace_all_ci(&title, find, replace);
                    }
                    changed_desc = format!("đã thay {n} chỗ");
                }
                "append" => {
                    let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("").trim();
                    if text.is_empty() {
                        return Err("LỖI: thiếu text để thêm vào cuối.".into());
                    }
                    if !content.trim().is_empty() {
                        content.push_str("\n\n");
                    }
                    content.push_str(text);
                    changed_desc = "đã thêm nội dung vào cuối".into();
                }
                "prepend" => {
                    let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("").trim();
                    if text.is_empty() {
                        return Err("LỖI: thiếu text để chèn đầu.".into());
                    }
                    content = if content.trim().is_empty() { text.to_string() } else { format!("{text}\n\n{content}") };
                    changed_desc = "đã chèn nội dung vào đầu".into();
                }
                "set_title" => {
                    let t = args.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    if t.is_empty() {
                        return Err("LỖI: thiếu title.".into());
                    }
                    title = t;
                    changed_desc = format!("đã đổi tiêu đề thành '{title}'");
                }
                "set_content" => {
                    let text = args.get("text").or_else(|| args.get("content")).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    if text.is_empty() {
                        return Err("LỖI: thiếu text/content.".into());
                    }
                    content = text;
                    changed_desc = "đã ghi lại toàn bộ nội dung".into();
                }
                _ => return Err("LỖI: op phải là replace, append, prepend, set_title hoặc set_content.".into()),
            }
            if kind == "docx" {
                create_docx(full, &title, &content, preview_file)?;
            } else {
                create_pdf(full, &title, &content, preview_file)?;
            }
        }
        "xlsx" => {
            let mut sheets = meta.get("sheets").cloned().unwrap_or_else(|| json!([]));
            let arr = sheets.as_array_mut().ok_or_else(|| "LỖI: metadata bảng tính không hợp lệ.".to_string())?;
            match op.as_str() {
                "set_cell" => {
                    let sheet_name = args.get("sheet").and_then(|v| v.as_str()).unwrap_or("");
                    let row = args.get("row").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    let col = args.get("col").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    let val = args.get("value").cloned().unwrap_or(Value::Null);
                    if row == 0 || col == 0 {
                        return Err("LỖI: row và col tính từ 1 (ví dụ row=2, col=1 cho ô A2).".into());
                    }
                    let sh = if sheet_name.trim().is_empty() {
                        arr.first_mut().ok_or_else(|| "LỖI: bảng tính chưa có sheet nào.".to_string())?
                    } else {
                        arr.iter_mut()
                            .find(|s| s.get("name").and_then(|n| n.as_str()).map(|n| n.eq_ignore_ascii_case(sheet_name.trim())).unwrap_or(false))
                            .ok_or_else(|| format!("LỖI: không tìm thấy sheet '{sheet_name}'."))?
                    };
                    let rows = sh
                        .get_mut("rows")
                        .and_then(|r| r.as_array_mut())
                        .ok_or_else(|| "LỖI: sheet chưa có dữ liệu rows.".to_string())?;
                    while rows.len() < row {
                        rows.push(json!([]));
                    }
                    if let Some(rarr) = rows[row - 1].as_array_mut() {
                        while rarr.len() < col {
                            rarr.push(Value::Null);
                        }
                        rarr[col - 1] = val.clone();
                    } else {
                        return Err("LỖI: dòng không hợp lệ trong sheet.".into());
                    }
                    changed_desc = format!("đã đặt {:?} -> {:?} tại dòng {} cột {}", sh.get("name"), val, row, col);
                }
                "add_sheet" => {
                    let name = args.get("sheet").and_then(|v| v.as_str()).unwrap_or("Sheet mới").trim().to_string();
                    let rows = args.get("rows").cloned().unwrap_or_else(|| json!([]));
                    arr.push(json!({"name": name, "rows": rows}));
                    changed_desc = format!("đã thêm sheet '{name}'");
                }
                "replace" => {
                    let find = args.get("find").and_then(|v| v.as_str()).unwrap_or("");
                    let replace = args.get("replace").and_then(|v| v.as_str()).unwrap_or("");
                    if find.is_empty() {
                        return Err("LỖI: thiếu find.".into());
                    }
                    let mut n = 0usize;
                    for sh in arr.iter_mut() {
                        if let Some(rows) = sh.get_mut("rows").and_then(|r| r.as_array_mut()) {
                            for row in rows.iter_mut() {
                                if let Some(cells) = row.as_array_mut() {
                                    for cell in cells.iter_mut() {
                                        if let Some(s) = cell.as_str() {
                                            if s.contains(find) {
                                                *cell = json!(replace_all_ci(s, find, replace));
                                                n += 1;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(nm) = sh.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()) {
                            if nm.contains(find) {
                                sh["name"] = json!(replace_all_ci(&nm, find, replace));
                            }
                        }
                    }
                    if n == 0 {
                        return Err(format!("LỖI: không tìm thấy '{find}' trong bảng tính."));
                    }
                    changed_desc = format!("đã thay {n} ô");
                }
                _ => return Err("LỖI: op cho xlsx phải là set_cell, add_sheet hoặc replace.".into()),
            }
            create_xlsx(full, sheets, preview_file)?;
        }
        "pptx" => {
            let mut title = meta.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let mut slides = meta.get("slides").cloned().unwrap_or_else(|| json!([]));
            let arr = slides.as_array_mut().ok_or_else(|| "LỖI: metadata slide không hợp lệ.".to_string())?;
            match op.as_str() {
                "replace" => {
                    let find = args.get("find").and_then(|v| v.as_str()).unwrap_or("");
                    let replace = args.get("replace").and_then(|v| v.as_str()).unwrap_or("");
                    if find.is_empty() {
                        return Err("LỖI: thiếu find.".into());
                    }
                    let mut n = 0usize;
                    for sl in arr.iter_mut() {
                        if let Some(st) = sl.get("title").and_then(|x| x.as_str()).map(|s| s.to_string()) {
                            if st.contains(find) {
                                sl["title"] = json!(replace_all_ci(&st, find, replace));
                                n += 1;
                            }
                        }
                        if let Some(bs) = sl.get_mut("bullets").and_then(|x| x.as_array_mut()) {
                            for b in bs.iter_mut() {
                                if let Some(s) = b.as_str() {
                                    if s.contains(find) {
                                        *b = json!(replace_all_ci(s, find, replace));
                                        n += 1;
                                    }
                                }
                            }
                        }
                        if let Some(c) = sl.get("content").and_then(|x| x.as_str()).map(|s| s.to_string()) {
                            if c.contains(find) {
                                sl["content"] = json!(replace_all_ci(&c, find, replace));
                                n += 1;
                            }
                        }
                    }
                    if n == 0 {
                        return Err(format!("LỖI: không tìm thấy '{find}' trong slide."));
                    }
                    changed_desc = format!("đã thay {n} chỗ");
                }
                "set_slide" => {
                    let idx = args.get("slide").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    if idx == 0 || idx > arr.len() + 1 {
                        return Err(format!("LỖI: slide phải từ 1 đến {}.", arr.len() + 1));
                    }
                    let mut item = serde_json::Map::new();
                    if let Some(t) = args.get("title").and_then(|v| v.as_str()) {
                        item.insert("title".into(), json!(t));
                    }
                    if let Some(b) = args.get("bullets").and_then(|v| v.as_array()) {
                        item.insert("bullets".into(), Value::Array(b.clone()));
                    }
                    if let Some(c) = args.get("content").and_then(|v| v.as_str()) {
                        item.insert("content".into(), json!(c));
                    }
                    if item.is_empty() {
                        return Err("LỖI: cần title, bullets hoặc content cho slide.".into());
                    }
                    if idx <= arr.len() {
                        arr[idx - 1] = Value::Object(item);
                        changed_desc = format!("đã sửa slide {idx}");
                    } else {
                        if !item.contains_key("title") {
                            item.insert("title".into(), json!("(Không tiêu đề)"));
                        }
                        arr.push(Value::Object(item));
                        changed_desc = format!("đã thêm slide {}", arr.len());
                    }
                }
                "add_slide" => {
                    let title_s = args.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    let bullets = args.get("bullets").cloned().unwrap_or_else(|| json!([]));
                    let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
                    if title_s.is_empty() && bullets.as_array().map(|a| a.is_empty()).unwrap_or(true) && content.trim().is_empty() {
                        return Err("LỖI: cần title, bullets hoặc content cho slide mới.".into());
                    }
                    arr.push(json!({"title": title_s, "bullets": bullets, "content": content}));
                    changed_desc = format!("đã thêm slide {}", arr.len());
                }
                "delete_slide" => {
                    let idx = args.get("slide").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    if idx == 0 || idx > arr.len() {
                        return Err(format!("LỖI: slide phải từ 1 đến {}.", arr.len()));
                    }
                    if arr.len() <= 1 {
                        return Err("LỖI: không thể xoá slide duy nhất còn lại.".into());
                    }
                    arr.remove(idx - 1);
                    changed_desc = format!("đã xoá slide {idx}");
                }
                "set_title" => {
                    let t = args.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    if t.is_empty() {
                        return Err("LỖI: thiếu title.".into());
                    }
                    title = t;
                    changed_desc = format!("đã đổi tiêu đề bộ slide thành '{title}'");
                }
                _ => return Err("LỖI: op cho pptx phải là replace, set_slide, add_slide, delete_slide hoặc set_title.".into()),
            }
            create_pptx(full, &title, slides, preview_file)?;
        }
        _ => return Err("LỖI: định dạng không hỗ trợ sửa.".into()),
    }
    Ok(format!("Đã sửa tài liệu {kind} ({changed_desc}). Bản xem trước đã được cập nhật."))
}

pub fn create_pdf(full: &Path, title: &str, content: &str, preview_file: &Path) -> Result<String, String> {
    let mut blocks = parse_blocks(content);
    let t = title.trim();
    if !t.is_empty() {
        let first_same = matches!(blocks.first(), Some(Block::H(1, h)) if h.trim().eq_ignore_ascii_case(t));
        if !first_same {
            blocks.insert(0, Block::H(1, t.to_string()));
        }
    }
    if blocks.is_empty() {
        return Err("LỖI: nội dung PDF trống".into());
    }
    let html = html_page("pdf", &format!("<div class=\"page\">{}</div>", blocks_to_html(&blocks)));
    let _ = save_meta(preview_file, &json!({"kind":"pdf","title":t,"content":content}));
    let browser = crate::net::find_browser().ok_or_else(|| "LỖI: không tìm thấy Chrome/Edge trên máy để tạo PDF.".to_string())?;
    let stamp = now_ms();
    let tmp = std::env::temp_dir().join(format!("dyllo-pdf-{stamp}"));
    fs::create_dir_all(&tmp).map_err(|e| format!("LỖI: {e}"))?;
    let html_path = tmp.join("doc.html");
    fs::write(&html_path, html.as_bytes()).map_err(|e| format!("LỖI: {e}"))?;
    let profile = tmp.join("profile");
    let mut cmd = Command::new(&browser);
    cmd.args([
        "--headless=new",
        "--disable-gpu",
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-extensions",
        &format!("--user-data-dir={}", profile.display()),
        "--no-pdf-header-footer",
        "--print-to-pdf-no-header",
        &format!("--print-to-pdf={}", full.display()),
    ]);
    cmd.arg(file_url(&html_path));
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = fs::remove_dir_all(&tmp);
            return Err(format!("LỖI: không chạy được trình duyệt: {e}"));
        }
    };
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        thread::sleep(Duration::from_millis(80));
    }
    let mut err = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut err);
    }
    let _ = fs::remove_dir_all(&tmp);
    let size = fs::metadata(full).map(|m| m.len()).unwrap_or(0);
    if size < 400 {
        let tail: String = err.chars().rev().take(300).collect::<String>().chars().rev().collect();
        return Err(format!("LỖI: trình duyệt không tạo được PDF. {}", tail.trim()));
    }
    save_preview(preview_file, &html)?;
    let kb = (size + 1023) / 1024;
    Ok(format!("tài liệu PDF ({kb} KB)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_docx_replace_append() {
        let dir = std::env::temp_dir().join(format!("dyllo-docedit-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let full = dir.join("t.docx");
        let side = dir.join("t.preview.json");
        create_docx(&full, "Tiêu đề", "Xin chào thế giới\n\n- ý một", &side).unwrap();
        assert!(full.is_file());
        edit_document(&full, &side, &json!({"op":"replace","find":"thế giới","replace":"Dyllo"})).unwrap();
        let m = load_meta(&side).unwrap();
        assert!(m["content"].as_str().unwrap().contains("Xin chào Dyllo"));
        edit_document(&full, &side, &json!({"op":"append","text":"## Mục mới"})).unwrap();
        let m2 = load_meta(&side).unwrap();
        assert!(m2["content"].as_str().unwrap().contains("Mục mới"));
        let prev = load_preview(&side).unwrap();
        assert!(prev.contains("Dyllo"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn edit_xlsx_set_cell_and_sheet() {
        let dir = std::env::temp_dir().join(format!("dyllo-xlsedit-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let full = dir.join("s.xlsx");
        let side = dir.join("s.preview.json");
        create_xlsx(&full, json!([{"name":"DS","rows":[["Tên","Giá"],["A",1]]}]), &side).unwrap();
        edit_document(&full, &side, &json!({"op":"set_cell","row":2,"col":2,"value":99})).unwrap();
        let m = load_meta(&side).unwrap();
        assert_eq!(m["sheets"][0]["rows"][1][1], 99);
        edit_document(&full, &side, &json!({"op":"add_sheet","sheet":"Phụ","rows":[["x"]]})).unwrap();
        let m2 = load_meta(&side).unwrap();
        assert_eq!(m2["sheets"].as_array().unwrap().len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn edit_pptx_slide_ops() {
        let dir = std::env::temp_dir().join(format!("dyllo-pptxedit-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let full = dir.join("p.pptx");
        let side = dir.join("p.preview.json");
        create_pptx(&full, "Deck", json!([{"title":"S1","bullets":["a","b"]}]), &side).unwrap();
        edit_document(&full, &side, &json!({"op":"add_slide","title":"S2","bullets":["x"]})).unwrap();
        edit_document(&full, &side, &json!({"op":"replace","find":"S1","replace":"Slide 1"})).unwrap();
        let m = load_meta(&side).unwrap();
        let arr = m["slides"].as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["title"], "Slide 1");
        let _ = fs::remove_dir_all(&dir);
    }
}
