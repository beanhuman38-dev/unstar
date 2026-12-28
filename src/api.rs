use crate::opencode::wire_opencode;
use crate::state::AppState;
use axum::extract::{Json, Path, State};
use axum::http::StatusCode;
use chrono::Utc;
use axum::response::sse::{Event, Sse};
use axum::routing::{delete, get, post};
use axum::Router;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tracing::error;

pub fn router(state: Arc<AppState>) -> Router<()> {
    let list_state = state.clone();
    let add_state = state.clone();
    let del_state = state.clone();
    let models_state = state.clone();
    let detect_state = state.clone();
    let bulk_state = state.clone();
    let events_state = state.clone();
    let diagnose_state = state;

    Router::<()>::new()
        .route(
            "/api/providers",
            get(move || {
                let state = list_state.clone();
                async move { list_providers(&state).await }
            })
            .post(move |Json(payload): Json<Value>| {
                let state = add_state.clone();
                async move { add_provider(&state, payload).await }
            }),
        )
        .route(
            "/api/providers/detect",
            post(move |Json(payload): Json<Value>| {
                let state = detect_state.clone();
                async move { detect_provider(&state, payload).await }
            }),
        )
        .route(
            "/api/providers/bulk",
            post(move |Json(payload): Json<Value>| {
                let state = bulk_state.clone();
                async move { bulk_import_providers(state, payload).await }
            }),
        )
        .route(
            "/api/providers/:name",
            delete(move |Path(name): Path<String>| {
                let state = del_state.clone();
                async move { remove_provider(&state, &name).await }
            }),
        )
        .route(
            "/api/models",
            get(move || {
                let state = models_state.clone();
                async move { list_models(&state).await }
            }),
        )
        .route("/api/status", get(|| async { status().await }))
        .route("/api/diagnose-error", post(move |Json(payload): Json<Value>| {
            let state = diagnose_state.clone();
            async move { diagnose_error(&state, payload).await }
        }))
        .route("/api/wire-opencode", post(wire_opencode_endpoint))
        .route("/api/events", get(move || {
            let state = events_state.clone();
            async move { event_stream(State(state)).await }
        }))
        .route("/api/providers/usable", get(usable_providers))
        .route("/api/models/removed", get(removed_models))
        .route("/api/models/historical", get(historical_metrics))
        .route("/api/cost-comparison", get(cost_comparison))
}

/// GET /api/providers — list all configured providers.
async fn list_providers(state: &AppState) -> impl axum::response::IntoResponse {
    Json(json!(state.providers_list()))
}

/// POST /api/providers — add a new provider at runtime.
async fn add_provider(state: &AppState, payload: Value) -> Result<Json<Value>, StatusCode> {
    let name = payload
        .get("name")
        .and_then(|v| v.as_str())
        .ok_or(StatusCode::BAD_REQUEST)?
        .to_string();
    let base_url = payload
        .get("base_url")
        .and_then(|v| v.as_str())
        .ok_or(StatusCode::BAD_REQUEST)?
        .to_string();
    let keys: Vec<String> = payload
        .get("keys")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let free_suffix: Option<String> = payload
        .get("free_suffix")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let ephemeral = payload.get("ephemeral").and_then(|v| v.as_bool()).unwrap_or(false);
    let expires_at: Option<i64> = payload.get("expires_at").and_then(|v| v.as_i64());
    let enabled = payload.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
    let ttft_timeout_ms: Option<u64> = payload.get("ttft_timeout_ms").and_then(|v| v.as_u64());

    if let Err(_e) = state.add_provider(&name, base_url, keys, free_suffix, ephemeral, expires_at, enabled, ttft_timeout_ms) {
        return Err(StatusCode::BAD_REQUEST);
    }

    Ok(Json(json!({ "ok": true, "name": name })))
}

/// Detect a single line of input (API key or URL) and return provider config.
fn detect_line(input: &str) -> Result<Value, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("empty line".to_string());
    }

    // Handle "Name: value" format
    let (name_prefix, value) = if let Some(colon_idx) = trimmed.find(':') {
        let before = trimmed[..colon_idx].trim();
        let after = trimmed[colon_idx + 1..].trim();
        // If before looks like a name (no slashes, not a known prefix), treat as name:value
        if !before.contains('/') && !before.starts_with("sk-or-v1-") && !before.starts_with("gsk_") && !before.starts_with("nvapi-") && !before.starts_with("http") {
            (Some(before.to_string()), after.to_string())
        } else {
            (None, trimmed.to_string())
        }
    } else {
        (None, trimmed.to_string())
    };

    let result = if value.starts_with("sk-or-v1-") {
        let provider_name = name_prefix.unwrap_or_else(|| "openrouter".to_string());
        serde_json::json!({
            "name": provider_name,
            "provider": "openrouter",
            "base_url": "https://openrouter.ai/api/v1",
            "free_suffix": ":free",
            "keys": [value.clone()],
            "detection": "key_prefix",
        })
    } else if value.starts_with("gsk_") {
        let provider_name = name_prefix.unwrap_or_else(|| "groq".to_string());
        serde_json::json!({
            "name": provider_name,
            "provider": "groq",
            "base_url": "https://api.groq.com/openai/v1",
            "free_suffix": None::<String>,
            "keys": [value.clone()],
            "detection": "key_prefix",
        })
    } else if value.starts_with("nvapi-") {
        let provider_name = name_prefix.unwrap_or_else(|| "nvidia_nim".to_string());
        serde_json::json!({
            "name": provider_name,
            "provider": "nvidia_nim",
            "base_url": "https://integrate.api.nvidia.com/v1",
            "free_suffix": None::<String>,
            "keys": [value.clone()],
            "detection": "key_prefix",
        })
    } else if value.starts_with("http://") || value.starts_with("https://") {
        let is_local = value.contains("localhost") || value.contains("127.0.0.1");
        let provider_name = name_prefix.unwrap_or_else(|| if is_local { "local".to_string() } else { "sandbox".to_string() });
        serde_json::json!({
            "name": provider_name,
            "provider": provider_name,
            "base_url": value.clone(),
            "free_suffix": None::<String>,
            "keys": [],
            "detection": "url_pattern",
            "ephemeral": !is_local,
        })
    } else {
        return Err(format!("unrecognized input: {}", value));
    };

    Ok(result)
}

/// POST /api/providers/detect — smart key/URL auto-detector.
async fn detect_provider(_state: &AppState, payload: Value) -> Result<Json<Value>, StatusCode> {
    let input = payload
        .get("input")
        .and_then(|v| v.as_str())
        .ok_or(StatusCode::BAD_REQUEST)?
        .trim();

    if input.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    match detect_line(input) {
        Ok(result) => Ok(Json(result)),
        Err(_) => Err(StatusCode::BAD_REQUEST),
    }
}

/// POST /api/providers/bulk — import multiple providers from pasted lines.
/// Accepts JSON { lines: ["sk-or-v1-...", "gsk_...", "http://..."] }
/// Returns per-line results: added, skipped (duplicate), or error.
async fn bulk_import_providers(state: Arc<AppState>, payload: Value) -> Result<Json<Value>, StatusCode> {
    let lines: Vec<String> = payload
        .get("lines")
        .and_then(|v| v.as_array())
        .ok_or(StatusCode::BAD_REQUEST)?
        .iter()
        .filter_map(|v| v.as_str().map(|s| s.to_string()))
        .collect();

    if lines.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut results: Vec<Value> = Vec::new();
    let mut added = 0usize;
    let mut skipped = 0usize;
    let mut errors = 0usize;

    for line in &lines {
        let trimmed = line.trim();
        // Skip blank lines and comments
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        match detect_line(trimmed) {
            Ok(det) => {
                let name = det.get("name").and_then(|v| v.as_str()).unwrap_or("unknown").to_string();
                let base_url = det.get("base_url").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let keys: Vec<String> = det.get("keys")
                    .and_then(|v| v.as_array())
                    .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
                    .unwrap_or_default();
                let free_suffix: Option<String> = det.get("free_suffix")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string());
                let ephemeral = det.get("ephemeral").and_then(|v| v.as_bool()).unwrap_or(false);

                match state.add_provider(&name, base_url, keys, free_suffix, ephemeral, None, true, None) {
                    Ok(()) => {
                        added += 1;
                        results.push(json!({
                            "line": trimmed,
                            "status": "added",
                            "name": name,
                            "provider": det.get("provider").and_then(|v| v.as_str()).unwrap_or(""),
                        }));
                    }
                    Err(_) => {
                        skipped += 1;
                        results.push(json!({
                            "line": trimmed,
                            "status": "skipped",
                            "reason": "provider already exists",
                            "name": name,
                        }));
                    }
                }
            }
            Err(e) => {
                errors += 1;
                results.push(json!({
                    "line": trimmed,
                    "status": "error",
                    "reason": e,
                }));
            }
        }
    }

    // Trigger background sync to verify all newly added models
    let state_clone = state.clone();
    tokio::spawn(async move {
        let _ = crate::sync::sync_once(state_clone).await;
    });

    Ok(Json(json!({
        "ok": true,
        "summary": {
            "total": lines.len(),
            "added": added,
            "skipped": skipped,
            "errors": errors,
        },
        "results": results,
    })))
}

/// DELETE /api/providers/:name — remove a provider and its models.
async fn remove_provider(state: &AppState, name: &str) -> Result<Json<Value>, StatusCode> {
    if state.remove_provider(name) {
        Ok(Json(json!({ "ok": true })))
    } else {
        Err(StatusCode::NOT_FOUND)
    }
}

/// GET /api/models — list all models with provider info and status.
async fn list_models(state: &AppState) -> impl axum::response::IntoResponse {
    Json(json!(state.models_list()))
}

/// GET /api/status — overall daemon status.
async fn status() -> impl axum::response::IntoResponse {
    Json(json!({ "ok": true }))
}

/// GET /v1/fleet/status — brain telemetry snapshot (fast <2ms).
pub async fn fleet_status(state: &AppState) -> impl axum::response::IntoResponse {
    Json(state.fleet_status())
}

/// POST /api/diagnose-error — translate errors to plain English.
async fn diagnose_error(_state: &AppState, payload: Value) -> Result<Json<Value>, StatusCode> {
    let error_msg = payload
        .get("error")
        .and_then(|v| v.as_str())
        .ok_or(StatusCode::BAD_REQUEST)?;

    let diagnosis = translate_error(error_msg);
    Ok(Json(json!({
        "error": error_msg,
        "diagnosis": diagnosis,
        "suggested_action": suggested_action(error_msg),
    })))
}

/// Translate raw HTTP/JSON errors into plain English.
fn translate_error(error_msg: &str) -> String {
    let lower = error_msg.to_lowercase();
    if lower.contains("429") || lower.contains("rate limit") {
        return "Free rate limit hit. unstar auto-routed to the next available model.".to_string();
    }
    if lower.contains("404") || lower.contains("not found") {
        return "Model retired or renamed. Click re-sync to refresh the free catalog.".to_string();
    }
    if lower.contains("401") || lower.contains("403") || lower.contains("unauthorized") {
        return "API key invalid or missing. Check your key in the dashboard.".to_string();
    }
    if lower.contains("502") || lower.contains("503") || lower.contains("bad gateway") {
        return "Provider temporarily overloaded. Failover to backup model attempted.".to_string();
    }
    if lower.contains("connection refused") || lower.contains("connect error") {
        return "Local server offline. Check if Ollama/LM Studio is running.".to_string();
    }
    if lower.contains("timeout") {
        return "Request timed out. Model may be slow or overloaded.".to_string();
    }
    format!("Unknown error: {error_msg}")
}

/// Suggest an actionable fix.
fn suggested_action(error_msg: &str) -> String {
    let lower = error_msg.to_lowercase();
    if lower.contains("429") || lower.contains("rate limit") {
        "Wait a moment or switch to a different free provider.".to_string()
    } else if lower.contains("404") {
        "Re-sync provider catalog to refresh available models.".to_string()
    } else if lower.contains("401") || lower.contains("403") {
        "Update your API key in the provider settings.".to_string()
    } else if lower.contains("connection refused") {
        "Start Ollama or LM Studio locally.".to_string()
    } else {
        "Check the dashboard for provider status and alternatives.".to_string()
    }
}

/// POST /api/wire-opencode — wire unstar into OpenCode config from the dashboard.
async fn wire_opencode_endpoint() -> Result<Json<Value>, StatusCode> {
    // wire_opencode() does file I/O; run on blocking thread pool to avoid
    // stalling the async runtime.
    match tokio::task::spawn_blocking(|| wire_opencode()).await {
        Ok(Ok(())) => Ok(Json(json!({
            "ok": true,
            "message": "OpenCode wired successfully. Check ~/.config/opencode/opencode.json"
        }))),
        Ok(Err(e)) => {
            error!("wire opencode failed: {e}");
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
        Err(e) => {
            error!("wire opencode task failed: {e}");
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

/// GET /api/events — SSE stream of live routing events.
async fn event_stream(
    _state: State<Arc<AppState>>,
) -> Result<Sse<impl futures::stream::Stream<Item = Result<Event, axum::Error>>>, StatusCode> {
    // Simple SSE: send a heartbeat every 5 seconds.
    let stream = futures::stream::unfold((), move |()| async {
        tokio::time::sleep(Duration::from_secs(5)).await;
        let payload = serde_json::to_string(&json!({ "ts": Utc::now().timestamp_millis() })).unwrap();
        Some((Ok(Event::default().data(payload)), ()))
    });
    Ok(Sse::new(stream).keep_alive(
        axum::response::sse::KeepAlive::new().interval(Duration::from_secs(5)),
    ))
}

/// GET /api/providers/usable — list only currently usable (live/cooldown) providers.
async fn usable_providers() -> Json<Value> {
    // Placeholder returning empty usable providers
    Json(json!({ "providers": [] }))
}

/// GET /api/models/removed — list auto-removed models with reasons.
async fn removed_models() -> Json<Value> {
    // Placeholder - in full impl would track removed models in state
    Json(json!({ "removed": [], "note": "Auto-removed models tracked in future version" }))
}

/// GET /api/models/historical — historical metrics (TTFT/TPS/quota over time).
async fn historical_metrics() -> Json<Value> {
    // Placeholder - in full impl would return rolling windows from state
    Json(json!({ "note": "Historical metrics available in future version" }))
}

/// GET /api/cost-comparison — compare estimated costs across models.
async fn cost_comparison() -> Json<Value> {
    // Placeholder - in full impl would use models.dev pricing data
    Json(json!({ "note": "Cost comparison available in future version" }))
}
