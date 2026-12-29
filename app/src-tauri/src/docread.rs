// Doc noi dung tep dinh kem: PDF, Word (.docx), Excel (.xlsx), PowerPoint (.pptx).

use std::fs;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

const MAX_TEXT: usize = 30_000;

pub fn extract_text(path: &Path) -> Result<String, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "pdf" => extract_pdf(path),
        "docx" => extract_docx(path),
        "xlsx" => extract_xlsx(path),
        "pptx" => extract_pptx(path),
        _ => Err(format!("chưa hỗ trợ định dạng .{ext}")),
    }
}

fn limit_text(s: &str) -> String {
    let count = s.chars().count();
    if count <= MAX_TEXT {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(MAX_TEXT).collect();
        out.push_str("\n... (đã cắt bớt)");
        out
    }
}

fn tidy(s: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut blanks = 0usize;
    for line in s.replace("\r\n", "\n").replace('\r', "\n").lines() {
        let l = line.trim_end().to_string();
        if l.trim().is_empty() {
            blanks += 1;
            if blanks <= 1 && !out.is_empty() {
                out.push(String::new());
            }
        } else {
            blanks = 0;
            out.push(l);
        }
    }
    while out.last().map(|l| l.is_empty()).unwrap_or(false) {
        out.pop();
    }
    out.join("\n")
}

fn xml_unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let after = &rest[i..];
        if let Some(j) = after.find(';') {
            let ent = &after[1..j];
            let rep: Option<String> = match ent {
                "amp" => Some("&".to_string()),
                "lt" => Some("<".to_string()),
                "gt" => Some(">".to_string()),
                "quot" => Some("\"".to_string()),
                "apos" => Some("'".to_string()),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => u32::from_str_radix(&ent[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
                    .map(|c| c.to_string()),
                _ if ent.starts_with('#') => ent[1..]
                    .parse::<u32>()
                    .ok()
                    .and_then(char::from_u32)
                    .map(|c| c.to_string()),
                _ => None,
            };
            if let Some(r) = rep {
                out.push_str(&r);
                rest = &after[j + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &after[1..];
    }
    out.push_str(rest);
    out
}

fn get_attr(tag: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=");
    let mut from = 0usize;
    while from < tag.len() {
        let rel = tag[from..].find(&needle)?;
        let pos = from + rel;
        let prev_ok = tag[..pos]
            .chars()
            .last()
            .map(|c| c.is_whitespace())
            .unwrap_or(false);
        if prev_ok {
            let v = &tag[pos + needle.len()..];
            let q = match v.chars().next() {
                Some(c) if c == '"' || c == '\'' => c,
                _ => {
                    from = pos + needle.len();
                    continue;
                }
            };
            if let Some(end) = v[1..].find(q) {
                return Some(xml_unescape(&v[1..1 + end]));
            }
            return None;
        }
        from = pos + needle.len();
    }
    None
}

// Lay text trong cac the <tag ...>...</tag> don gian (khong long nhau).
fn collect_tag_text(xml: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = String::new();
    let mut i = 0usize;
    while i < xml.len() {
        let Some(rel) = xml[i..].find(&open) else { break };
        let st = i + rel;
        if st + open.len() > xml.len() {
            break;
        }
        let next = xml[st + open.len()..].chars().next();
        if !(next == Some('>') || next.map(|c| c.is_whitespace()).unwrap_or(false)) {
            i = st + open.len();
            continue;
        }
        let Some(gt_rel) = xml[st..].find('>') else { break };
        let gt = st + gt_rel;
        if xml[st..gt].ends_with('/') {
            i = gt + 1;
            continue;
        }
        let content_start = gt + 1;
        let Some(end_rel) = xml[content_start..].find(&close) else { break };
        let end = content_start + end_rel;
        out.push_str(&xml_unescape(&xml[content_start..end]));
        i = end + close.len();
    }
    out
}

fn zip_text(zip: &mut ZipArchive<fs::File>, name: &str) -> Option<String> {
    let mut f = zip.by_name(name).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

fn open_zip(path: &Path) -> Result<ZipArchive<fs::File>, String> {
    let file = fs::File::open(path).map_err(|e| format!("không mở được tệp: {e}"))?;
    ZipArchive::new(file).map_err(|e| format!("tệp không phải định dạng nén hợp lệ: {e}"))
}

fn extract_pdf(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("không đọc được tệp: {e}"))?;
    let text = pdf_extract::extract_text_from_mem(&bytes)
        .map_err(|e| format!("không trích được chữ từ PDF: {e}"))?;
    let t = tidy(&text);
    if t.is_empty() {
        return Err("PDF không có lớp chữ (có thể là ảnh chụp). Hãy gửi ảnh trang hoặc PDF có chữ.".to_string());
    }
    Ok(limit_text(&t))
}

fn docx_text(xml: &str) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    while i < xml.len() {
        let Some(rel) = xml[i..].find('<') else { break };
        let lt = i + rel;
        let Some(gt_rel) = xml[lt..].find('>') else { break };
        let gt = lt + gt_rel;
        let tag = &xml[lt + 1..gt];
        let closing = tag.starts_with('/');
        let self_closing = tag.ends_with('/');
        let name = tag
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        if !closing && !self_closing && name == "w:t" {
            let start = gt + 1;
            if let Some(nlt_rel) = xml[start..].find('<') {
                let nlt = start + nlt_rel;
                out.push_str(&xml_unescape(&xml[start..nlt]));
                i = nlt;
                continue;
            }
        }
        match (name, closing) {
            ("w:tab", false) => out.push('\t'),
            ("w:br", false) | ("w:cr", false) => out.push('\n'),
            ("w:p", true) => out.push('\n'),
            ("w:tc", true) => {
                while out.ends_with('\n') {
                    out.pop();
                }
                out.push('\t');
            }
            ("w:tr", true) => out.push('\n'),
            _ => {}
        }
        i = gt + 1;
    }
    tidy(&out)
}

fn extract_docx(path: &Path) -> Result<String, String> {
    let mut zip = open_zip(path)?;
    let xml = zip_text(&mut zip, "word/document.xml")
        .ok_or_else(|| "không tìm thấy word/document.xml trong tệp .docx".to_string())?;
    let text = docx_text(&xml);
    if text.trim().is_empty() {
        return Err("tệp Word không có chữ".to_string());
    }
    Ok(limit_text(&text))
}

fn blocks<'a>(xml: &'a str, open: &str, close: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < xml.len() {
        let Some(rel) = xml[i..].find(open) else { break };
        let st = i + rel;
        let Some(gt_rel) = xml[st..].find('>') else { break };
        let gt = st + gt_rel;
        if xml[st..gt].ends_with('/') {
            i = gt + 1;
            continue;
        }
        let start = gt + 1;
        let Some(end_rel) = xml[start..].find(close) else { break };
        let end = start + end_rel;
        out.push(&xml[start..end]);
        i = end + close.len();
    }
    out
}

fn col_index(cell_ref: &str) -> Option<usize> {
    let mut col = 0usize;
    let mut any = false;
    for c in cell_ref.chars() {
        if c.is_ascii_alphabetic() {
            any = true;
            col = col * 26 + (c.to_ascii_uppercase() as usize - 'A' as usize + 1);
        } else {
            break;
        }
    }
    if any {
        Some(col - 1)
    } else {
        None
    }
}

fn xlsx_sheet_text(xml: &str, shared: &[String]) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    while i < xml.len() {
        let Some(rel) = xml[i..].find("<row") else { break };
        let rs = i + rel;
        let next = xml[rs + 4..].chars().next();
        if !(next == Some('>') || next.map(|c| c.is_whitespace() || c == '/').unwrap_or(false)) {
            i = rs + 4;
            continue;
        }
        let Some(gt_rel) = xml[rs..].find('>') else { break };
        let gt = rs + gt_rel;
        if xml[rs..gt].ends_with('/') {
            i = gt + 1;
            continue;
        }
        let Some(end_rel) = xml[gt..].find("</row>") else { break };
        let end = gt + end_rel;
        let row_xml = &xml[gt + 1..end];
        let mut cells: Vec<(usize, String)> = Vec::new();
        let mut j = 0usize;
        while j < row_xml.len() {
            let Some(c_rel) = row_xml[j..].find("<c") else { break };
            let cs = j + c_rel;
            let after = &row_xml[cs + 2..];
            let nc = after.chars().next();
            if !(nc == Some('>') || nc == Some('/') || nc.map(|c| c.is_whitespace()).unwrap_or(false)) {
                j = cs + 2;
                continue;
            }
            let Some(cgt_rel) = row_xml[cs..].find('>') else { break };
            let cgt = cs + cgt_rel;
            let tag = &row_xml[cs + 1..cgt];
            let self_close = tag.ends_with('/');
            let r_attr = get_attr(tag, "r").unwrap_or_default();
            let t_attr = get_attr(tag, "t").unwrap_or_default();
            let (inner, next_j) = if self_close {
                ("", cgt + 1)
            } else {
                let Some(ce_rel) = row_xml[cgt..].find("</c>") else { break };
                let ce = cgt + ce_rel;
                (&row_xml[cgt + 1..ce], ce + 4)
            };
            let val = if t_attr == "inlineStr" {
                collect_tag_text(inner, "t")
            } else {
                let v = collect_tag_text(inner, "v");
                if t_attr == "s" {
                    v.trim()
                        .parse::<usize>()
                        .ok()
                        .and_then(|idx| shared.get(idx).cloned())
                        .unwrap_or_default()
                } else if t_attr == "b" {
                    if v.trim() == "1" { "TRUE".to_string() } else { "FALSE".to_string() }
                } else {
                    xml_unescape(&v)
                }
            };
            let col = col_index(&r_attr).unwrap_or(cells.len());
            cells.push((col, val.trim().to_string()));
            j = next_j;
        }
        cells.sort_by_key(|(c, _)| *c);
        let maxc = cells.iter().map(|(c, _)| *c).max().unwrap_or(0);
        let mut row: Vec<String> = vec![String::new(); maxc + 1];
        for (c, v) in cells {
            if c < row.len() {
                row[c] = v;
            }
        }
        let line = row.join("\t").trim_end().to_string();
        if !line.is_empty() {
            out.push_str(&line);
            out.push('\n');
        }
        i = end + 6;
    }
    out
}

fn extract_xlsx(path: &Path) -> Result<String, String> {
    let mut zip = open_zip(path)?;
    let shared: Vec<String> = match zip_text(&mut zip, "xl/sharedStrings.xml") {
        Some(xml) => blocks(&xml, "<si", "</si>")
            .iter()
            .map(|b| collect_tag_text(b, "t"))
            .collect(),
        None => Vec::new(),
    };
    // Bang do ten sheet va duong dan file.
    let mut rels: Vec<(String, String)> = Vec::new();
    if let Some(xml) = zip_text(&mut zip, "xl/_rels/workbook.xml.rels") {
        for b in blocks(&xml, "<Relationship", "</Relationship>") {
            let _ = b;
        }
        // Relationship la the tu dong, khong co the dong.
        let mut k = 0usize;
        while let Some(rel) = xml[k..].find("<Relationship") {
            let st = k + rel;
            let Some(gt_rel) = xml[st..].find('>') else { break };
            let gt = st + gt_rel;
            let tag = &xml[st + 1..gt];
            if let (Some(id), Some(target)) = (get_attr(tag, "Id"), get_attr(tag, "Target")) {
                rels.push((id, target));
            }
            k = gt + 1;
        }
    }
    let mut sheets: Vec<(String, String)> = Vec::new();
    if let Some(xml) = zip_text(&mut zip, "xl/workbook.xml") {
        let mut k = 0usize;
        // Tim trong phan <sheets>...</sheets>.
        if let (Some(a), Some(b)) = (xml.find("<sheets"), xml.find("</sheets>")) {
            let part = &xml[a..b];
            while let Some(rel) = part[k..].find("<sheet") {
                let st = k + rel;
                let Some(gt_rel) = part[st..].find('>') else { break };
                let gt = st + gt_rel;
                let tag = &part[st + 1..gt];
                let name = get_attr(tag, "name").unwrap_or_default();
                let rid = get_attr(tag, "r:id").unwrap_or_default();
                let target = rels
                    .iter()
                    .find(|(id, _)| *id == rid)
                    .map(|(_, t)| t.clone())
                    .unwrap_or_default();
                let entry = if target.is_empty() {
                    String::new()
                } else if let Some(stripped) = target.strip_prefix('/') {
                    stripped.to_string()
                } else if target.starts_with("xl/") {
                    target.clone()
                } else {
                    format!("xl/{}", target.trim_start_matches("./"))
                };
                if !name.is_empty() {
                    sheets.push((name, entry));
                }
                k = gt + 1;
            }
        }
    }
    if sheets.is_empty() {
        for k in 1..=20 {
            let entry = format!("xl/worksheets/sheet{k}.xml");
            if zip.by_name(&entry).is_ok() {
                sheets.push((format!("Sheet{k}"), entry));
            }
        }
    }
    let mut out = String::new();
    for (idx, (name, entry)) in sheets.iter().enumerate() {
        let xml = if !entry.is_empty() {
            zip_text(&mut zip, entry)
        } else {
            None
        };
        let xml = match xml {
            Some(x) => x,
            None => match zip_text(&mut zip, &format!("xl/worksheets/sheet{}.xml", idx + 1)) {
                Some(x) => x,
                None => continue,
            },
        };
        let body = xlsx_sheet_text(&xml, &shared);
        if body.trim().is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&format!("=== {} ===\n{}", name, body));
    }
    if out.trim().is_empty() {
        return Err("bảng tính Excel trống hoặc không đọc được ô nào".to_string());
    }
    Ok(limit_text(&out))
}

fn pptx_slide_text(xml: &str) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    while i < xml.len() {
        let Some(rel) = xml[i..].find('<') else { break };
        let lt = i + rel;
        let Some(gt_rel) = xml[lt..].find('>') else { break };
        let gt = lt + gt_rel;
        let tag = &xml[lt + 1..gt];
        let closing = tag.starts_with('/');
        let self_closing = tag.ends_with('/');
        let name = tag
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        if !closing && !self_closing && name == "a:t" {
            let start = gt + 1;
            if let Some(nlt_rel) = xml[start..].find('<') {
                let nlt = start + nlt_rel;
                out.push_str(&xml_unescape(&xml[start..nlt]));
                i = nlt;
                continue;
            }
        }
        if name == "a:p" && closing {
            out.push('\n');
        }
        i = gt + 1;
    }
    tidy(&out)
}

fn extract_pptx(path: &Path) -> Result<String, String> {
    let mut zip = open_zip(path)?;
    let mut slides: Vec<(u32, String)> = Vec::new();
    for idx in 0..zip.len() {
        if let Ok(f) = zip.by_index(idx) {
            let n = f.name().to_string();
            if n.starts_with("ppt/slides/slide") && n.ends_with(".xml") {
                let num: u32 = n
                    .trim_start_matches("ppt/slides/slide")
                    .trim_end_matches(".xml")
                    .parse()
                    .unwrap_or(9999);
                slides.push((num, n));
            }
        }
    }
    slides.sort_by_key(|(n, _)| *n);
    let mut out = String::new();
    for (num, name) in slides {
        if let Some(xml) = zip_text(&mut zip, &name) {
            let text = pptx_slide_text(&xml);
            if !text.trim().is_empty() {
                out.push_str(&format!("--- Slide {} ---\n{}\n\n", num, text));
            }
        }
    }
    if out.trim().is_empty() {
        return Err("bài trình chiếu không có chữ".to_string());
    }
    Ok(limit_text(&out))
}
