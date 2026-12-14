//! Paiku native — Rust + AppKit entry (no Tauri / WKWebView).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "macos")]
mod app;
mod drop_paths;
#[cfg(all(target_os = "macos", ghostty_vt))]
mod ghostty_vt;
#[cfg(target_os = "macos")]
mod launch_ping;
#[cfg(target_os = "macos")]
mod link_token;
#[cfg(target_os = "macos")]
mod pty_term;
#[cfg(target_os = "macos")]
mod term_view;
#[cfg(target_os = "macos")]
mod state;
#[cfg(target_os = "macos")]
mod ui;
#[cfg(target_os = "macos")]
mod updater;
#[cfg(target_os = "macos")]
mod update_flow;
#[cfg(target_os = "macos")]
mod wheel;

#[cfg(target_os = "macos")]
fn main() {
    app::run();
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("paiku-native is macOS-only in this rewrite. Use apps/desktop on other platforms for now.");
    std::process::exit(1);
}
