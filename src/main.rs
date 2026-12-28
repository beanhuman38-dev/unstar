mod api;
mod config;
mod opencode;
mod proxy;
mod router;
mod state;
mod sync;
mod ui;

use std::sync::Arc;
use axum::response::Html;
use axum::routing::get;
use crate::state::AppState;
use tracing::{error, info};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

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

    // Build the HTTP router: dashboard UI + OpenAI-compatible proxy + provider API.
    let proxy_app = proxy::router(state.clone());
    let api_app = api::router(state.clone());
    let app = proxy_app
        .merge(api_app)
        .route("/", get(dashboard))
        .route("/dashboard", get(dashboard));

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", config.port))
        .await
        .expect("failed to bind");

    // Auto-open the dashboard in the default browser.
    let url = format!("http://127.0.0.1:{}/dashboard", config.port);
    let _ = webbrowser::open(&url);
    info!("dashboard opened at {url}");

    info!("unstar listening on http://127.0.0.1:{}", config.port);

    if let Err(e) = axum::serve(listener, app.into_make_service())
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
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
