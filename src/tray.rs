use std::sync::Arc;
use tray_icon::{TrayIconBuilder, Icon};
use wry::WebViewBuilder;

/// Generate a simple 16x16 green circle icon as RGBA bytes.
fn make_icon_rgba() -> (Vec<u8>, u32, u32) {
    let size: u32 = 16;
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let dx = x as i32 - (size as i32 / 2);
            let dy = y as i32 - (size as i32 / 2);
            if dx * dx + dy * dy <= (size as i32 * size as i32 / 4) {
                pixels.extend_from_slice(&[0, 255, 136, 255]); // green
            } else {
                pixels.extend_from_slice(&[5, 5, 8, 255]); // dark bg
            }
        }
    }
    (pixels, size, size)
}

/// Run the native Windows system tray + WebView2 window.
pub async fn run_tray(port: u16) {
    let (rgba, width, height) = make_icon_rgba();
    let icon = Icon::from_rgba(rgba, width, height).expect("failed to create tray icon");

    let url = format!("http://127.0.0.1:{}/dashboard", port);

    let _tray = TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("unstar — AI Control Tower")
        .build()
        .expect("Failed to create tray icon");

    // Open WebView2 window pointing at the dashboard
    let _window = WebViewBuilder::new()
        .expect("failed to create WebView builder")
        .with_url(&url)
        .expect("failed to set URL")
        .with_title("unstar — Control Tower")
        .expect("failed to set title")
        .build()
        .expect("Failed to create WebView window");

    // Keep runtime alive
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
    }
}
