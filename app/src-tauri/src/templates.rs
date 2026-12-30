// Dyllo Agent - mau du an co san de tao nhanh.
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

pub fn list_json() -> Value {
    json!([
        {
            "id": "static",
            "name": "Trang web tĩnh",
            "desc": "HTML, CSS, JavaScript thuần. Mở là chạy, không cần cài gì.",
            "hint": "Mở trực tiếp index.html hoặc đưa lên GitHub Pages."
        },
        {
            "id": "react-vite",
            "name": "React + Vite",
            "desc": "Ứng dụng React chạy bằng Vite, có sẵn trang mẫu và CSS.",
            "hint": "Chạy: npm install → npm run dev"
        },
        {
            "id": "tauri",
            "name": "Ứng dụng Tauri 2",
            "desc": "Khung app desktop Windows bằng Rust + WebView2.",
            "hint": "Chạy: npm install → npm run tauri dev"
        },
        {
            "id": "python",
            "name": "Python",
            "desc": "Script Python có sẵn argparse, hàm mẫu và README.",
            "hint": "Chạy: python main.py"
        }
    ])
}

pub fn valid_name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err("Nhập tên dự án.".into());
    }
    if name.chars().count() > 60 {
        return Err("Tên dự án tối đa 60 ký tự.".into());
    }
    if name == "." || name == ".." || name.ends_with('.') || name.ends_with(' ') {
        return Err("Tên dự án không hợp lệ.".into());
    }
    if name.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')) {
        return Err("Tên dự án không được chứa các ký tự < > : \" / \\ | ? *.".into());
    }
    let upper = name.to_uppercase();
    let stem = upper.split('.').next().unwrap_or("");
    let reserved = ["CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9"];
    if reserved.contains(&stem) {
        return Err("Tên dự án trùng tên hệ thống Windows, hãy chọn tên khác.".into());
    }
    Ok(name.to_string())
}

fn lib_name(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let out = out.trim_matches('_').to_string();
    let out = if out.is_empty() { "app".to_string() } else { out };
    if out.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        format!("app_{out}")
    } else {
        out
    }
}

fn ident_name(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        }
    }
    if out.is_empty() { "app".to_string() } else { out }
}

fn files_for(template: &str, name: &str) -> Result<Vec<(&'static str, String)>, String> {
    let title = name.replace('-', " ").replace('_', " ");
    let lib = lib_name(name);
    let ident = ident_name(name);
    let fill = |raw: &str| raw.replace("{{name}}", name).replace("{{title}}", &title).replace("{{lib_name}}", &lib).replace("{{ident}}", &ident);
    let mut out: Vec<(&'static str, String)> = Vec::new();
    match template {
        "static" => {
            out.push(("index.html", fill(r###"<!doctype html>
<html lang="vi">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{{title}}</title>
  <link rel="stylesheet" href="styles.css">
</head>
<body>
  <header class="top">
    <div class="brand">{{title}}</div>
    <nav>
      <a href="#features">Tính năng</a>
      <a href="#contact">Liên hệ</a>
    </nav>
  </header>
  <main>
    <section class="hero">
      <span class="tag">Dự án mới</span>
      <h1>{{title}}</h1>
      <p>Trang web tĩnh chạy ngay trong trình duyệt, không cần cài đặt gì thêm.</p>
      <div class="actions">
        <button id="cta" class="btn">Bấm thử</button>
        <a class="btn ghost" href="#features">Xem tiếp</a>
      </div>
      <div id="cta-count" class="count"></div>
    </section>
    <section id="features" class="grid">
      <article class="card"><h2>Nhanh</h2><p>Chỉ gồm HTML, CSS và JavaScript thuần, mở là chạy.</p></article>
      <article class="card"><h2>Gọn</h2><p>Dễ sửa, dễ đưa lên mạng bằng GitHub Pages.</p></article>
      <article class="card"><h2>Đẹp</h2><p>Giao diện tối, tự co giãn trên điện thoại.</p></article>
    </section>
    <section id="contact" class="contact">
      <h2>Bắt đầu</h2>
      <p>Sửa nội dung trong <code>index.html</code>, đổi màu trong <code>styles.css</code>.</p>
    </section>
  </main>
  <footer>© <span id="year"></span> {{title}}</footer>
  <script src="app.js"></script>
</body>
</html>
"###)));
            out.push(("styles.css", fill(r###":root {
  --bg: #080d1a;
  --surface: #101a30;
  --line: rgba(255, 255, 255, 0.09);
  --text: #eef4ff;
  --muted: #9fb0cf;
  --accent: #4f9bff;
  --accent2: #2fd8ff;
}
* { box-sizing: border-box; }
html { scroll-behavior: smooth; }
body {
  margin: 0;
  font-family: "Segoe UI", system-ui, -apple-system, sans-serif;
  color: var(--text);
  background: radial-gradient(900px 500px at 15% 0%, rgba(79, 155, 255, 0.25), transparent 60%), var(--bg);
  line-height: 1.6;
}
a { color: inherit; text-decoration: none; }
.top {
  display: flex; align-items: center; justify-content: space-between;
  padding: 18px clamp(18px, 5vw, 64px);
  border-bottom: 1px solid var(--line);
  background: rgba(8, 13, 26, 0.72); backdrop-filter: blur(10px);
  position: sticky; top: 0; z-index: 5;
}
.brand { font-weight: 800; letter-spacing: 0.2px; }
.top nav { display: flex; gap: 22px; color: var(--muted); font-size: 14px; }
.top nav a:hover { color: var(--text); }
main { max-width: 1080px; margin: 0 auto; padding: 0 clamp(18px, 5vw, 48px); }
.hero { padding: clamp(64px, 11vw, 132px) 0 56px; text-align: center; }
.tag {
  display: inline-block; padding: 4px 12px; border-radius: 999px;
  border: 1px solid rgba(79, 155, 255, 0.45); color: #9cc6ff; font-size: 12.5px;
  background: rgba(79, 155, 255, 0.12);
}
.hero h1 { font-size: clamp(36px, 6vw, 64px); line-height: 1.08; margin: 18px 0 14px; }
.hero p { color: var(--muted); font-size: clamp(16px, 2vw, 19px); max-width: 620px; margin: 0 auto; }
.actions { display: flex; gap: 12px; justify-content: center; flex-wrap: wrap; margin-top: 28px; }
.btn {
  display: inline-block; padding: 11px 22px; border-radius: 12px; border: 1px solid transparent;
  font: inherit; font-weight: 650; color: #fff; cursor: pointer;
  background: linear-gradient(135deg, var(--accent), #2466e8);
  box-shadow: 0 10px 26px rgba(36, 102, 232, 0.35);
}
.btn:hover { filter: brightness(1.08); }
.btn.ghost { background: transparent; border-color: var(--line); color: var(--text); box-shadow: none; }
.count { margin-top: 16px; color: var(--muted); font-size: 14px; min-height: 22px; }
.grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(230px, 1fr)); gap: 16px; padding: 12px 0 40px; }
.card {
  background: var(--surface); border: 1px solid var(--line); border-radius: 16px; padding: 22px;
}
.card h2 { margin: 0 0 8px; font-size: 19px; }
.card p { margin: 0; color: var(--muted); font-size: 14.5px; }
.contact { padding: 26px 0 64px; }
.contact h2 { margin-bottom: 8px; }
.contact p { color: var(--muted); }
code { background: rgba(255, 255, 255, 0.08); padding: 1px 6px; border-radius: 6px; font-family: Consolas, monospace; font-size: 13px; }
footer { text-align: center; color: var(--muted); font-size: 13px; padding: 26px 16px; border-top: 1px solid var(--line); }
"###)));
            out.push(("app.js", fill(r###"// {{title}} - logic trang
(function () {
  var year = document.getElementById('year');
  if (year) year.textContent = String(new Date().getFullYear());

  var count = 0;
  var btn = document.getElementById('cta');
  var label = document.getElementById('cta-count');
  if (btn) {
    btn.addEventListener('click', function () {
      count += 1;
      if (label) label.textContent = 'Bạn đã bấm ' + count + ' lần.';
      btn.textContent = count === 1 ? 'Đã bấm 1 lần' : 'Đã bấm ' + count + ' lần';
    });
  }
})();
"###)));
            out.push(("README.md", fill(r###"# {{title}}

Trang web tĩnh tạo từ mẫu của Dyllo Agent.

## Cách xem
- Mở trực tiếp `index.html` trong trình duyệt, hoặc
- Chạy `python -m http.server 8000` rồi mở http://localhost:8000

## Tệp chính
- `index.html`: nội dung trang
- `styles.css`: giao diện
- `app.js`: tương tác
"###)));
        }
        "react-vite" => {
            out.push(("package.json", fill(r###"{
  "name": "{{name}}",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "vite build",
    "preview": "vite preview"
  },
  "dependencies": {
    "react": "^18.3.1",
    "react-dom": "^18.3.1"
  },
  "devDependencies": {
    "@vitejs/plugin-react": "^4.3.1",
    "vite": "^5.4.8"
  }
}
"###)));
            out.push(("vite.config.js", fill(r###"import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

export default defineConfig({
  plugins: [react()],
});
"###)));
            out.push(("index.html", fill(r###"<!doctype html>
<html lang="vi">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>{{title}}</title>
  </head>
  <body>
    <div id="root"></div>
    <script type="module" src="/src/main.jsx"></script>
  </body>
</html>
"###)));
            out.push(("src/main.jsx", fill(r###"import React from 'react';
import { createRoot } from 'react-dom/client';
import App from './App.jsx';
import './styles.css';

createRoot(document.getElementById('root')).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);
"###)));
            out.push(("src/App.jsx", fill(r###"import { useState } from 'react';

export default function App() {
  const [count, setCount] = useState(0);

  return (
    <main className="app">
      <span className="tag">React + Vite</span>
      <h1>{{title}}</h1>
      <p>Dự án React chạy bằng Vite. Sửa nội dung trong src/App.jsx.</p>
      <button className="btn" onClick={() => setCount((c) => c + 1)}>
        Bạn đã bấm {count} lần
      </button>
      <p className="hint">Chạy: npm install rồi npm run dev</p>
    </main>
  );
}
"###)));
            out.push(("src/styles.css", fill(r###":root { color-scheme: dark; }
* { box-sizing: border-box; }
body {
  margin: 0;
  font-family: "Segoe UI", system-ui, sans-serif;
  background: radial-gradient(900px 500px at 20% 0%, rgba(79, 155, 255, 0.28), transparent 60%), #080d1a;
  color: #eef4ff;
}
.app {
  min-height: 100vh;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
  padding: 28px;
}
.tag {
  padding: 4px 12px;
  border-radius: 999px;
  border: 1px solid rgba(79, 155, 255, 0.45);
  background: rgba(79, 155, 255, 0.12);
  color: #9cc6ff;
  font-size: 13px;
}
h1 { font-size: clamp(34px, 6vw, 58px); margin: 16px 0 10px; }
p { color: #9fb0cf; max-width: 560px; }
.btn {
  margin-top: 12px;
  padding: 11px 22px;
  border-radius: 12px;
  border: 0;
  font: inherit;
  font-weight: 650;
  color: #fff;
  cursor: pointer;
  background: linear-gradient(135deg, #4f9bff, #2466e8);
  box-shadow: 0 10px 26px rgba(36, 102, 232, 0.35);
}
.btn:hover { filter: brightness(1.08); }
.hint { margin-top: 22px; font-size: 13px; color: #6f83a6; }
"###)));
            out.push((".gitignore", "node_modules\ndist\n.env\n*.local\n".to_string()));
            out.push(("README.md", fill(r###"# {{title}}

Ứng dụng React tạo bằng Vite, từ mẫu của Dyllo Agent.

## Chạy thử
```
npm install
npm run dev
```

## Build
```
npm run build
```
Tệp build nằm trong thư mục `dist/`.
"###)));
        }
        "tauri" => {
            out.push(("package.json", fill(r###"{
  "name": "{{name}}",
  "private": true,
  "version": "0.1.0",
  "scripts": {
    "tauri": "tauri"
  },
  "devDependencies": {
    "@tauri-apps/cli": "^2.0.0"
  }
}
"###)));
            out.push((".gitignore", "node_modules\ndist\nsrc-tauri/target\nsrc-tauri/gen\n".to_string()));
            out.push(("ui/index.html", fill(r###"<!doctype html>
<html lang="vi">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{{title}}</title>
  <link rel="stylesheet" href="styles.css">
</head>
<body>
  <main>
    <span class="tag">Tauri 2 + WebView2</span>
    <h1>{{title}}</h1>
    <p>Ứng dụng desktop đầu tiên của bạn. Sửa giao diện trong thư mục <code>ui/</code>.</p>
    <button id="btn">Bấm thử</button>
    <p id="out" class="out"></p>
  </main>
  <script src="main.js"></script>
</body>
</html>
"###)));
            out.push(("ui/styles.css", fill(r###":root { color-scheme: dark; }
* { box-sizing: border-box; }
body {
  margin: 0;
  min-height: 100vh;
  display: flex;
  align-items: center;
  justify-content: center;
  font-family: "Segoe UI", system-ui, sans-serif;
  background: radial-gradient(800px 480px at 20% 0%, rgba(79, 155, 255, 0.28), transparent 60%), #080d1a;
  color: #eef4ff;
}
main { text-align: center; padding: 30px; max-width: 620px; }
.tag {
  padding: 4px 12px; border-radius: 999px; font-size: 13px;
  border: 1px solid rgba(79, 155, 255, 0.45); background: rgba(79, 155, 255, 0.12); color: #9cc6ff;
}
h1 { font-size: clamp(30px, 5vw, 50px); margin: 16px 0 10px; }
p { color: #9fb0cf; }
code { background: rgba(255, 255, 255, 0.08); padding: 1px 6px; border-radius: 6px; }
button {
  margin-top: 14px; padding: 11px 22px; border: 0; border-radius: 12px;
  font: inherit; font-weight: 650; color: #fff; cursor: pointer;
  background: linear-gradient(135deg, #4f9bff, #2466e8);
}
.out { min-height: 22px; font-size: 14px; }
"###)));
            out.push(("ui/main.js", fill(r###"let count = 0;
const btn = document.getElementById('btn');
const out = document.getElementById('out');
if (btn) {
  btn.addEventListener('click', () => {
    count += 1;
    if (out) out.textContent = 'Bạn đã bấm ' + count + ' lần.';
  });
}
"###)));
            out.push(("src-tauri/Cargo.toml", fill(r###"[package]
name = "{{name}}"
version = "0.1.0"
description = "{{title}} - tao bang Dyllo Agent"
authors = ["you"]
edition = "2021"

[lib]
name = "{{lib_name}}"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = [] }
"###)));
            out.push(("src-tauri/build.rs", "fn main() {\n    tauri_build::build()\n}\n".to_string()));
            out.push(("src-tauri/src/main.rs", fill(r###"// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    {{lib_name}}::run();
}
"###)));
            out.push(("src-tauri/src/lib.rs", fill(r###"#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
"###)));
            out.push(("src-tauri/tauri.conf.json", fill(r###"{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "{{title}}",
  "version": "0.1.0",
  "identifier": "com.example.{{ident}}",
  "build": {
    "frontendDist": "../ui"
  },
  "app": {
    "windows": [
      {
        "title": "{{title}}",
        "width": 960,
        "height": 680,
        "resizable": true
      }
    ],
    "security": {
      "csp": null
    }
  },
  "bundle": {
    "active": false,
    "targets": "all"
  }
}
"###)));
            out.push(("src-tauri/capabilities/default.json", fill(r###"{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "Quyen mac dinh",
  "windows": ["main"],
  "permissions": ["core:default"]
}
"###)));
            out.push(("README.md", fill(r###"# {{title}}

Ứng dụng desktop Tauri 2 tạo từ mẫu của Dyllo Agent.

## Yêu cầu
- Node.js (để chạy CLI Tauri)
- Rust (cargo)
- WebView2 (có sẵn trên Windows 10/11)

## Chạy thử
```
npm install
npm run tauri dev
```

## Đóng gói bản cài đặt
Thêm icon vào `src-tauri/icons/` và đổi `bundle.active` thành `true` trong `src-tauri/tauri.conf.json`, sau đó chạy:
```
npm run tauri build
```
"###)));
        }
        "python" => {
            out.push(("main.py", fill(r###""""{{title}} - script Python tao tu mau Dyllo Agent."""
import argparse


def greet(name: str) -> str:
    return f"Xin chao {name}!"


def main() -> None:
    parser = argparse.ArgumentParser(description="{{title}}")
    parser.add_argument("--name", default="ban", help="Ten nguoi can chao")
    args = parser.parse_args()
    print(greet(args.name))


if __name__ == "__main__":
    main()
"###)));
            out.push(("requirements.txt", "# Them thu vien can dung, moi dong mot goi.\n".to_string()));
            out.push((".gitignore", "__pycache__/\n*.pyc\n.venv/\nvenv/\n.env\n".to_string()));
            out.push(("README.md", fill(r###"# {{title}}

Script Python tạo từ mẫu của Dyllo Agent.

## Chạy
```
python main.py
python main.py --name Dyllo
```
"###)));
        }
        other => return Err(format!("LỖI: không có mẫu dự án '{other}'. Các mẫu hiện có: static, react-vite, tauri, python.")),
    }
    Ok(out)
}

// Tao cac tep mau vao thu muc dest (dest phai chua ton tai hoac dang trong).
pub fn scaffold(template: &str, raw_name: &str, dest: &Path) -> Result<Vec<String>, String> {
    let name = valid_name(raw_name)?;
    let files = files_for(template.trim().to_lowercase().as_str(), &name)?;
    if dest.exists() {
        if !dest.is_dir() {
            return Err("Đường dẫn đã tồn tại và không phải thư mục.".into());
        }
        if fs::read_dir(dest).map(|mut it| it.next().is_some()).unwrap_or(false) {
            return Err("Thư mục dự án đã có tệp. Hãy chọn tên khác.".into());
        }
    }
    fs::create_dir_all(dest).map_err(|e| format!("Không tạo được thư mục dự án: {e}"))?;
    let mut created: Vec<String> = Vec::new();
    for (rel, content) in &files {
        let full = dest.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Không tạo được thư mục con: {e}"))?;
        }
        fs::write(&full, content.as_bytes()).map_err(|e| format!("Không ghi được tệp {rel}: {e}"))?;
        created.push((*rel).to_string());
    }
    Ok(created)
}
