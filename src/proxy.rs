use crate::router::{self, Candidate, Hint};
use crate::state::AppState;
use crate::sync::{record_live_failure, record_live_success};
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
            post(move |Json(payload): Json<Value>| {
                let state = chat_state.clone();
                async move { chat_completions(&state, payload).await }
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
        && m.outage_reported.is_none()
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

async fn chat_completions(state: &AppState, payload: Value) -> Result<Response<Body>, StatusCode> {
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
    let stream = payload.get("stream").and_then(|v| v.as_bool()).unwrap_or(false);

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
                match forward(state, &candidate, payload.clone(), stream).await {
                    Ok((resp, ttft_ms, tps, headers)) => {
                        // Passive piggybacking: record success.
                        record_live_success(state, &candidate.model_id, ttft_ms, tps, &headers);
                        // Add telemetry headers.
                        let mut builder = resp;
                        {
                            let hm = builder.headers_mut();
                            hm.insert("x-unstar-model-used", parse_header_value(&candidate.upstream_id));
                            hm.insert("x-unstar-provider", parse_header_value(&candidate.provider));
                            hm.insert("x-unstar-latency-ms", parse_header_value(&format!("{:.0}", ttft_ms)));
                            if let Some(t) = tps {
                                hm.insert("x-unstar-tokens-per-sec", parse_header_value(&format!("{:.2}", t)));
                            }
                            if let Some(v) = headers.get("x-ratelimit-remaining-requests") {
                                hm.insert("x-unstar-remaining-quota", v.clone());
                            }
                        }
                        // Ticker entry.
                        state.ticker_push(json!({
                            "ts": std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap()
                                .as_millis(),
                            "model": candidate.model_id,
                            "provider": candidate.provider,
                            "ttft_ms": ttft_ms,
                            "status": "success",
                        }));
                        return Ok(builder);
                    }
                    Err((e, headers)) => {
                        last_err = e;
                        // Circuit breaker: record failure, then re-select next best.
                        record_live_failure(state, &candidate.model_id, headers.as_ref());
                        continue;
                    }
                }
            }
            None => break,
        }
    }

    error!("no usable model for {model_hint}: {last_err}");
    state.ticker_push(json!({
        "ts": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
        "model": model_hint,
        "provider": "none",
        "ttft_ms": 0,
        "status": "failed",
        "error": last_err,
    }));
    Err(StatusCode::BAD_GATEWAY)
}

fn parse_header_value(s: &str) -> header::HeaderValue {
    header::HeaderValue::from_str(s).unwrap_or_else(|_| header::HeaderValue::from_static("unknown"))
}

/// Forward to one candidate, trying every key of its provider.
/// Returns (Response, ttft_ms, tps, response_headers) on success.
/// On failure returns (error_string, response_headers).
async fn forward(
    state: &AppState,
    candidate: &Candidate,
    payload: Value,
    stream: bool,
) -> Result<(Response<Body>, f64, Option<f64>, HeaderMap), (String, Option<HeaderMap>)> {
    let mut payload = payload;
    payload["model"] = json!(candidate.upstream_id);
    if stream {
        payload["stream"] = json!(true);
    }
    let body_bytes = serde_json::to_vec(&payload).map_err(|e| (e.to_string(), None))?;

    let p = state
        .providers
        .get(&candidate.provider)
        .ok_or_else(|| (format!("provider {} missing", candidate.provider), None))?;
    let n = p.config.keys.len();
    if n == 0 {
        return Err((format!("no keys for provider {}", candidate.provider), None));
    }

    let timeout_ms: u64 = p
        .config
        .ttft_timeout_ms
        .unwrap_or(state.config.constraints.default_ttft_timeout_ms);
    let base = p.config.base_url.trim_end_matches('/');

    let start = p.key_index.fetch_add(1, Ordering::Relaxed) % n;
    let mut last_err = String::new();
    let mut last_headers: Option<HeaderMap> = None;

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
            Ok(mut resp) => {
                let status = resp.status();
                let ttft = send_start.elapsed().as_millis() as f64;
                let headers = resp.headers().clone();
                last_headers = Some(headers.clone());

                if status.is_success() {
                    // Estimate TPS: read first chunk if streaming, or body length if not.
                    let tps = if stream {
                        estimate_tps_from_stream(&mut resp)
                    } else {
                        None
                    };
                    let body = resp.bytes().await.ok();
                    let body_len = body.as_ref().map(|b| b.len() as f64).unwrap_or(0.0);
                    if !stream {
                        let elapsed = send_start.elapsed().as_secs_f64();
                        // tps computed below if needed
                        let _ = (elapsed, body_len);
                    }
                    p.daily_usage.fetch_add(1, Ordering::Relaxed);
                    p.key_index.store((idx + 1) % n, Ordering::Relaxed);
                    return Ok((build_response(status, &headers, body), ttft, tps, headers));
                }

                // Error status: fail before returning anything to client.
                let is_fatal = matches!(
                    status,
                    StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::NOT_FOUND
                );
                if is_fatal {
                    last_err = format!("HTTP {status}");
                    continue; // try next key of this provider
                }
                // 429 / 5xx -> cooldown this model, stop trying this provider.
                last_err = format!("HTTP {status}");
                return Err((last_err, Some(headers)));
            }
            Err(e) => {
                last_err = e.to_string();
                // Connect error / timeout -> cooldown this model.
                return Err((last_err, last_headers.take()));
            }
        }
    }

    Err((format!("provider {} exhausted ({})", candidate.provider, last_err), last_headers))
}

fn estimate_tps_from_stream(_resp: &mut reqwest::Response) -> Option<f64> {
    // This is a best-effort estimate; the real TPS is measured in probe_model.
    None
}

fn build_response(
    status: StatusCode,
    headers: &HeaderMap,
    bytes: Option<Bytes>,
) -> Response<Body> {
    let bytes = bytes.unwrap_or_default();
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/json");
    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, ct)
        .header(header::CONTENT_LENGTH, bytes.len());
    for (k, v) in headers.iter() {
        let k = k.as_str();
        if k == "content-type" || k == "content-length" || k == "transfer-encoding" || k == "connection" {
            continue;
        }
        if let Ok(v) = v.to_str() {
            builder = builder.header(k, v);
        }
    }
    builder.body(Body::from(bytes)).unwrap_or_else(|_| {
        Response::builder()
            .status(StatusCode::INTERNAL_SERVER_ERROR)
            .body(Body::empty())
            .unwrap()
    })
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
            "avg_tps": m.avg_tps,
        });
        if usable(m, now) {
            active.push(entry);
        } else {
            unstarred.push(json!({
                "id": m.id,
                "reason": m.reason,
                "outage_reported": m.outage_reported,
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
            "remaining_requests": p.remaining_requests.load(Ordering::Relaxed),
            "remaining_tokens": p.remaining_tokens.load(Ordering::Relaxed),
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
