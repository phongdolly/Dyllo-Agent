// Dyllo Agent - app desktop (Tauri + WebView2).
// Loi agent, cong cu va goi API nam trong lib.rs; file nay chi mo cua so.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    dyllo_agent_lib::run()
}
