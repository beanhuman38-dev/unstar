#![cfg_attr(all(feature = "tray", target_os = "windows"), windows_subsystem = "windows")]

mod api;
mod config;
mod opencode;
mod proxy;
mod router;
mod state;
mod sync;
mod ui;
#[cfg(feature = "tray")]
mod tray;

use std::sync::Arc;
use axum::response::Html;
use axum::routing::get;
use crate::state::AppState;
use serde_json::Value;
use tracing::{error, info};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    // CLI subcommands
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        // Handle tray mode before config load (needs no config yet).
        if args[1] == "tray" {
            #[cfg(feature = "tray")]
            {
                return run_tray_mode(8080).await;
            }
            #[cfg(not(feature = "tray"))]
            {
                eprintln!("tray mode requires --features tray. Rebuild with: cargo build --release --features tray");
                std::process::exit(1);
            }
        }

        match args[1].as_str() {
            "wire" => {
                if args.len() > 2 && args[2] == "opencode" {
                    if let Err(e) = opencode::wire_opencode() {
                        eprintln!("wire opencode failed: {e}");
                        std::process::exit(1);
                    }
                    return Ok(());
                }
                eprintln!("Usage: unstar wire opencode");
                std::process::exit(1);
            }
            "setup" => {
                eprintln!("Interactive setup coming soon. Edit ~/.config/unstar/config.toml manually.");
                std::process::exit(0);
            }
            "import" => {
                if args.len() > 2 && args[2] == "--file" && args.len() > 3 {
                    let path = std::path::Path::new(&args[3]);
                    return import_from_file(path);
                } else {
                    eprintln!("Usage: unstar import --file <path>");
                    std::process::exit(1);
                }
            }
            _ => {
                eprintln!("Unknown command: {}", args[1]);
                eprintln!("Usage: unstar [wire opencode | import --file <path> | tray]");
                std::process::exit(1);
            }
        }
    }

    let config_path = dirs::config_dir()
        .map(|d| d.join("unstar/config.toml"))
        .unwrap_or_else(|| std::path::PathBuf::from("config.toml"));
    let config = config::AppConfig::ensure_and_load(&config_path);
    info!(
        "config loaded: port={} sync_interval={}m sync_opencode={}",
        config.port, config.sync_interval_mins, config.sync_opencode
    );

    let state = Arc::new(AppState::new(config.clone()));

    // Seed default roles if none are configured.
    if state.roles.is_empty() {
        for (name, min_ctx) in [
            ("boss", 32768u32),
            ("manager", 32768),
            ("specialist", 8192),
            ("worker", 4096),
            ("auto", 0),
        ] {
            state.roles.insert(
                name.to_string(),
                crate::config::RoleConfig {
                    min_context: min_ctx,
                    preferred_providers: Vec::new(),
                    require_reasoning: Some(name == "boss"),
                },
            );
        }
        info!("seeded default roles");
    }

    // Start the background truth engine (first sync runs immediately).
    let sync_state = state.clone();
    tokio::spawn(async move {
        sync::background_sync(sync_state).await;
    });

    // Initial OpenCode sync (best-effort; refreshed after every sync cycle).
    if config.sync_opencode {
        opencode::sync_opencode_best_effort(&state);
    }

    // Build the HTTP router: dashboard UI + OpenAI-compatible proxy + provider API + fleet status.
    let proxy_app = proxy::router(state.clone());
    let api_app = api::router(state.clone());
    let app = proxy_app
        .merge(api_app)
        .route("/", get(dashboard))
        .route("/dashboard", get(dashboard))
        .route("/v1/fleet/status", get(move || {
            let state = state.clone();
            async move { api::fleet_status(&state).await }
        }));

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", config.port))
        .await
        .expect("failed to bind");

    // Auto-open the dashboard in the default browser.
    let url = format!("http://127.0.0.1:{}/dashboard", config.port);
    let _ = webbrowser::open(&url);
    info!("dashboard opened at {url}");

    info!("unstar listening on http://127.0.0.1:{}", config.port);

    let result = axum::serve(listener, app.into_make_service())
        .with_graceful_shutdown(shutdown_signal())
        .await;
    if let Err(e) = result {
        error!("server error: {e}");
    }
    Ok(())
}

/// Serve the embedded single-page dashboard.
async fn dashboard() -> Html<&'static str> {
    Html(ui::DASHBOARD_HTML)
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    info!("shutting down");
}

/// CLI subcommand: import providers from a file (one key/URL per line).
fn import_from_file(path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let content = std::fs::read_to_string(path)?;
    let lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();

    let client = reqwest::blocking::Client::new();
    let resp = client
        .post("http://127.0.0.1:8080/api/providers/bulk")
        .json(&serde_json::json!({ "lines": lines }))
        .send()?;

    if resp.status().is_success() {
        let summary: Value = resp.json()?;
        let s = summary.get("summary").unwrap();
        println!(
            "Bulk import complete: {} total, {} added, {} skipped, {} errors",
            s.get("total").and_then(|v| v.as_u64()).unwrap_or(0),
            s.get("added").and_then(|v| v.as_u64()).unwrap_or(0),
            s.get("skipped").and_then(|v| v.as_u64()).unwrap_or(0),
            s.get("errors").and_then(|v| v.as_u64()).unwrap_or(0),
        );
        Ok(())
    } else {
        eprintln!("Bulk import failed: HTTP {}", resp.status());
        std::process::exit(1);
    }
}

/// CLI subcommand: run in system tray mode (Windows).
#[cfg(feature = "tray")]
#[allow(dead_code)]
async fn run_tray_mode(port: u16) -> Result<(), Box<dyn std::error::Error>> {
    tray::run_tray(port).await;
    Ok(())
}

/// CLI subcommand: run in system tray mode (Windows).
#[cfg(not(feature = "tray"))]
#[allow(dead_code)]
async fn run_tray_mode(_port: u16) -> Result<(), Box<dyn std::error::Error>> {
    eprintln!("tray mode requires --features tray. Rebuild with: cargo build --release --features tray");
    std::process::exit(1);
}
