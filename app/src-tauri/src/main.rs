// Dyllo Agent - app desktop (Tauri + WebView2) va CLI.
// Loi agent, cong cu va goi API nam trong lib.rs; CLI nam trong cli.rs.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    dyllo_agent_lib::run()
}
