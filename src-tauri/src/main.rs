#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // WebKitGTK: matikan renderer DMABUF (artefak noise di sebagian
    // GPU/driver Linux Mint) sebelum webview dibuat.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    pengatur_opencode_lib::run();
}
