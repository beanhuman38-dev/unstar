use crate::router::{self, Candidate, Hint};
use crate::state::AppState;
use crate::sync::record_live_failure;
use axum::body::Body;
use axum::extract::Json;
use axum::http::{header, HeaderMap, Response, StatusCode};
use axum::routing::{get, post};
use axum::Router;
use bytes::Bytes;
use serde_json::{json, Value};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;
use tracing::error;

/// Build the HTTP router. Handlers receive `&AppState` captured from the
/// `Arc<AppState>` passed in, so no `State` extractor is needed and the router
/// can be `Router<()>` (which `axum::serve` can serve directly).
pub fn router(state: Arc<AppState>) -> Router<()> {
    let models_state = state.clone();
    let chat_state = state.clone();
    let status_state = state;

    Router::<()>::new()
        .route("/v1/models", get(move || {
            let state = models_state.clone();
            async move { list_models(&state).await }
        }))
        .route(
            "/v1/chat/completions",
            post(move |Json(payload): Json<Value>| async move {
                chat_completions(&chat_state, payload).await
            }),
        )
        .route("/health", get(health))
        .route("/status", get(move || {
            let state = status_state.clone();
            async move { status(&state).await }
        }))
}

fn usable(m: &crate::state::ModelInfo, now: Instant) -> bool {
    m.active.load(Ordering::Relaxed)
        && m.cooldown_until.map(|t| t <= now).unwrap_or(true)
}

async fn list_models(state: &AppState) -> Json<Value> {
    let now = Instant::now();
    let mut data = Vec::new();
    for e in state.models.iter() {
        let m = e.value();
        if usable(m, now) {
            data.push(json!({
                "id": m.id,
                "object": "model",
                "provider": m.provider,
                "context_length": m.context_length,
                "capabilities": { "tools": m.supports_tools },
            }));
        }
    }
    Json(json!({ "object": "list", "data": data }))
}

async fn chat_completions(
    state: &AppState,
    mut payload: Value,
) -> Result<Response<Body>, StatusCode> {
    let model_hint: String = payload
        .get("model")
        .and_then(|v| v.as_str())
        .unwrap_or("auto")
        .to_string();
    let messages = payload
        .get("messages")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let payload_chars: usize = messages
        .iter()
        .filter_map(|m| {
            m.get("content")
                .and_then(|c| c.as_str())
                .map(|s| s.chars().count())
        })
        .sum();
    let has_tools = payload.get("tools").map(|t| t.is_array()).unwrap_or(false);
    let _stream = payload.get("stream").and_then(|v| v.as_bool()).unwrap_or(false);

    let hint = if model_hint == "auto" {
        Hint::Auto
    } else if model_hint.starts_with("role/") {
        Hint::Role(&model_hint[5..])
    } else {
        Hint::Direct(&model_hint)
    };

    let mut last_err = String::new();
    for _ in 0..8 {
        match router::select(state, &hint, payload_chars, has_tools) {
            Some(candidate) => {
                match forward(state, &candidate, &mut payload).await {
                    Ok(resp) => return Ok(resp),
                    Err(e) => {
                        last_err = e;
                        continue;
                    }
                }
            }
            None => break,
        }
    }

    error!("no usable model for {model_hint}: {last_err}");
    Err(StatusCode::BAD_GATEWAY)
}

/// Forward to one candidate, trying every key of its provider. Returns the
/// first successful upstream response. On a pre-first-byte failure (error
/// status, timeout, connect error) the model is cooldown/unstarred and we try
/// the next key or bubble up so the caller can select a different model.
async fn forward(
    state: &AppState,
    candidate: &Candidate,
    payload: &mut Value,
) -> Result<Response<Body>, String> {
    payload["model"] = json!(candidate.upstream_id);
    let body_bytes = serde_json::to_vec(payload).map_err(|e| e.to_string())?;

    let p = state
        .providers
        .get(&candidate.provider)
        .ok_or_else(|| format!("provider {} missing", candidate.provider))?;
    let n = p.config.keys.len();
    if n == 0 {
        return Err(format!("no keys for provider {}", candidate.provider));
    }

    let timeout_ms: u64 = p
        .config
        .ttft_timeout_ms
        .unwrap_or(state.config.constraints.default_ttft_timeout_ms);
    let base = p.config.base_url.trim_end_matches('/');

    let start = p.key_index.fetch_add(1, Ordering::Relaxed) % n;
    let mut last = String::new();
    for i in 0..n {
        let idx = (start + i) % n;
        let key = p.config.keys[idx].clone();

        let url = format!("{base}/chat/completions");
        let send_start = Instant::now();
        let result = state
            .http
            .post(&url)
            .bearer_auth(&key)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body_bytes.clone())
            .timeout(std::time::Duration::from_millis(timeout_ms))
            .send()
            .await;

        match result {
            Ok(resp) => {
                let status = resp.status();
                // TTFT ≈ time to receive response headers (first byte).
                let ttft = send_start.elapsed().as_millis() as f64;
                let headers = resp.headers().clone();

                if status.is_success() {
                    if let Some(mut m) = state.models.get_mut(&candidate.model_id) {
                        m.avg_ttft_ms = Some(ttft);
                        m.active.store(true, Ordering::Relaxed);
                        m.reason = None;
                        m.cooldown_until = None;
                    }
                    p.daily_usage.fetch_add(1, Ordering::Relaxed);
                    p.key_index.store((idx + 1) % n, Ordering::Relaxed);
                    return build_response(status, &headers, resp.bytes().await.ok());
                }

                // Error status: fail before returning anything to client.
                let is_fatal = matches!(
                    status,
                    StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::NOT_FOUND
                );
                if is_fatal {
                    last = format!("HTTP {status}");
                    continue; // try next key of this provider
                }
                // 429 / 5xx -> cooldown this model, stop trying this provider.
                record_live_failure(state, &candidate.model_id, false);
                last = format!("HTTP {status}");
                break;
            }
            Err(e) => {
                last = e.to_string();
                // Connect error / timeout -> cooldown this model.
                record_live_failure(state, &candidate.model_id, e.is_timeout());
                break;
            }
        }
    }

    Err(format!(
        "provider {} exhausted ({})",
        candidate.provider, last
    ))
}

fn build_response(
    status: StatusCode,
    headers: &HeaderMap,
    bytes: Option<Bytes>,
) -> Result<Response<Body>, String> {
    let bytes = bytes.unwrap_or_default();
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/json");
    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, ct)
        .header(header::CONTENT_LENGTH, bytes.len());
    // Forward a few useful headers, skipping hop-by-hop ones.
    for (k, v) in headers.iter() {
        let k = k.as_str();
        if k == "content-type"
            || k == "content-length"
            || k == "transfer-encoding"
            || k == "connection"
        {
            continue;
        }
        if let Ok(v) = v.to_str() {
            builder = builder.header(k, v);
        }
    }
    builder
        .body(Body::from(bytes))
        .map_err(|e| e.to_string())
}

async fn status(state: &AppState) -> Json<Value> {
    let now = Instant::now();
    let mut active = Vec::new();
    let mut unstarred = Vec::new();
    for e in state.models.iter() {
        let m = e.value();
        let entry = json!({
            "id": m.id,
            "provider": m.provider,
            "context_length": m.context_length,
            "tools": m.supports_tools,
            "avg_ttft_ms": m.avg_ttft_ms,
        });
        if usable(m, now) {
            active.push(entry);
        } else {
            unstarred.push(json!({
                "id": m.id,
                "reason": m.reason,
                "cooldown_ms": m.cooldown_until
                    .map(|t| t.saturating_duration_since(now).as_millis())
                    .unwrap_or(0),
            }));
        }
    }

    let mut providers = Vec::new();
    for e in state.providers.iter() {
        let p = e.value();
        providers.push(json!({
            "name": e.key(),
            "daily_usage": p.daily_usage.load(Ordering::Relaxed),
            "rpm": p.config.rpm,
            "rpd": p.config.rpd,
            "enabled": p.config.enabled,
        }));
    }

    Json(json!({
        "active": active,
        "unstarred": unstarred,
        "providers": providers,
    }))
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}
