use crate::state::{AppState, ModelInfo, ProviderState};
use futures::future::join_all;
use reqwest::header::{HeaderMap, RETRY_AFTER};
use reqwest::StatusCode;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use chrono::TimeZone;
use tracing::{debug, error, info, warn};

const MODELS_DEV_URL: &str = "https://models.dev/api.json";
const COOLDOWN_MS: u64 = 60_000;

/// Run the background truth-engine loop. The first sync happens immediately.
pub async fn background_sync(state: Arc<AppState>) {
    // Auto-discover local Ollama / LM Studio on first startup.
    let _ = auto_discover_local_runtimes(&state).await;

    loop {
        if let Err(e) = sync_once(state.clone()).await {
            error!("background sync failed: {e}");
        }
        let interval = Duration::from_secs(state.config.sync_interval_mins * 60);
        tokio::time::sleep(interval).await;
    }
}

/// One full sync: ingest metadata, statically prune, micro-probe, cleanup expired ephemeral.
pub async fn sync_once(state: Arc<AppState>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let http = &state.http;
    let constraints = &state.config.constraints;

    // Step 1a — models.dev registry metadata (used for cost / context / tools).
    let registry: Value = match http.get(MODELS_DEV_URL).send().await {
        Ok(resp) => resp.json().await.unwrap_or_default(),
        Err(_) => serde_json::json!({}),
    };
    let registry_models = registry
        .get("models")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    // Snapshot which models we already knew about.
    let known_before: Vec<String> = state.models.iter().map(|e| e.key().clone()).collect();

    // Step 1b — ingest each enabled provider that has at least one key (or Ollama with no keys).
    let providers: Vec<(String, String, Vec<String>, Option<String>, bool, Option<i64>, Option<u64>)> = state
        .providers
        .iter()
        .filter(|e| e.value().config.enabled)
        .map(|e| {
            let c = &e.value().config;
            (
                e.key().clone(),
                c.base_url.clone(),
                c.keys.clone(),
                c.free_suffix.clone(),
                c.ephemeral,
                c.expires_at,
                c.ttft_timeout_ms,
            )
        })
        .collect();

    // Cleanup expired ephemeral providers.
    for (name, _, _, _, ephemeral, expires_at, _) in &providers {
        if *ephemeral {
            if let Some(exp) = expires_at {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs() as i64;
                if now > *exp {
                    warn!("ephemeral provider {name} expired, removing");
                    state.remove_provider(name);
                    continue;
                }
            }
        }
    }

    for (provider, base_url, _keys, free_suffix, _ephemeral, _expires_at, _ttft) in providers {
        let url = format!("{}/models", base_url.trim_end_matches('/'));
        let Ok(resp) = http.get(&url).send().await else {
            warn!("provider {provider}: /models unavailable");
            continue;
        };
        let Ok(data) = resp.json::<Value>().await else {
            warn!("provider {provider}: /models not JSON");
            continue;
        };
        let models = data
            .get("data")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        for m in models {
            let upstream = match m.get("id").and_then(|v| v.as_str()) {
                Some(s) if !s.is_empty() => s.to_string(),
                _ => continue,
            };
            let canonical = format!("{provider}/{upstream}");

            // Enrich with models.dev metadata.
            let meta = find_meta(&registry_models, &provider, &upstream);
            let context_length = meta_context(meta).unwrap_or_else(|| {
                m.get("context_length")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32
            });
            let supports_tools = meta_tools(meta).unwrap_or(false);

            // Step 2 — static constraint pruning.
            let free = is_free(constraints, &free_suffix, &canonical, meta);
            if constraints.strict_free_only && !free {
                continue;
            }
            if context_length < constraints.min_context {
                continue;
            }
            if constraints.require_tools && !supports_tools {
                continue;
            }

            let entry = state.models.entry(canonical.clone()).or_insert(ModelInfo {
                id: canonical.clone(),
                provider: provider.clone(),
                upstream_id: upstream.clone(),
                base_url: base_url.clone(),
                active: AtomicBool::new(false),
                reason: None,
                cooldown_until: None,
                outage_reported: None,
                context_length,
                supports_tools,
                avg_ttft_ms: None,
                avg_tps: None,
                remaining_requests: AtomicU64::new(0),
                remaining_tokens: AtomicU64::new(0),
                in_flight: AtomicUsize::new(0),
                success_count: AtomicU64::new(0),
                failure_count: AtomicU64::new(0),
            });
            let mut e = entry;
            e.context_length = context_length;
            e.supports_tools = supports_tools;
            e.base_url = base_url.clone();
        }
    }

    // Step 3 — micro-probe newly discovered or recovering models.
    let to_probe: Vec<String> = state
        .models
        .iter()
        .filter(|e| {
            let m = e.value();
            let known = known_before.iter().any(|k| k == e.key());
            let recovering = m.cooldown_until.map(|t| t <= Instant::now()).unwrap_or(true);
            (!known || (!m.active.load(Ordering::Relaxed) && recovering))
                && !m.active.load(Ordering::Relaxed)
        })
        .map(|e| e.key().clone())
        .collect();

    if !to_probe.is_empty() {
        let sem = Arc::new(Semaphore::new(constraints.probe_concurrency));
        let mut tasks = Vec::new();
        for canonical in to_probe {
            let state = state.clone();
            let sem = sem.clone();
            let canonical = canonical.clone();
            tasks.push(tokio::spawn(async move {
                let _permit = sem.acquire().await.ok();
                probe_model(&state, &canonical).await;
            }));
        }
        join_all(tasks).await;
    }

    // Reset daily usage at UTC midnight.
    for e in state.providers.iter() {
        maybe_reset_daily(e.value());
    }

    // Sync OpenCode whenever the active set changes.
    if state.config.sync_opencode {
        crate::opencode::sync_opencode_best_effort(&state);
    }

    Ok(())
}

/// Metadata-first probe: check /v1/models first (0 tokens), then 1-token micro-probe.
async fn probe_model(state: &AppState, canonical: &str) {
    let (provider, upstream) = split_canonical(canonical);
    let p = match state.providers.get(provider) {
        Some(p) => p,
        None => return,
    };

    // Metadata-first: confirm model exists in /v1/models (0 tokens used).
    let model_exists = {
        let url = format!("{}/models", p.config.base_url.trim_end_matches('/'));
        match state.http.get(&url).send().await {
            Ok(resp) => {
                if let Ok(data) = resp.json::<serde_json::Value>().await {
                    data.get("data")
                        .and_then(|v| v.as_array())
                        .map(|arr| arr.iter().any(|m| m.get("id").and_then(|v| v.as_str()) == Some(upstream)))
                        .unwrap_or(false)
                } else {
                    false
                }
            }
            _ => false,
        }
    };
    if !model_exists {
        mark_inactive(state, canonical, "model not found in /v1/models".into());
        warn!("[UNSTARRED] {canonical} -> model not in /v1/models");
        return;
    }

    let key = match state.next_key(provider) {
        Some(k) => k,
        None => return,
    };
    let timeout_ms: u64 = p
        .config
        .ttft_timeout_ms
        .unwrap_or(state.config.constraints.default_ttft_timeout_ms);
    let url = format!("{}/chat/completions", p.config.base_url.trim_end_matches('/'));
    let body = json!({
        "model": upstream,
        "messages": [{"role": "user", "content": "hi"}],
        "max_tokens": 1,
        "stream": true,
    });

    let start = Instant::now();
    let result = state
        .http
        .post(&url)
        .bearer_auth(&key)
        .json(&body)
        .timeout(Duration::from_millis(timeout_ms))
        .send()
        .await;
    let elapsed = start.elapsed();

    match result {
        Ok(mut resp) if resp.status().is_success() => {
            // 1-token micro-probe: read first chunk, then disconnect.
            let ttft_ms = elapsed.as_millis() as f64;
            let mut tps: Option<f64> = None;
            let mut bytes_read = 0u64;
            let mut first_chunk_time: Option<Instant> = None;

            while let Ok(Some(chunk)) = resp.chunk().await {
                if first_chunk_time.is_none() {
                    first_chunk_time = Some(Instant::now());
                }
                bytes_read += chunk.len() as u64;
                // Disconnect after first meaningful chunk (zero-waste).
                if chunk.len() > 0 {
                    let tps_elapsed = first_chunk_time.unwrap().elapsed().as_secs_f64();
                    if tps_elapsed > 0.0 {
                        // Estimate tokens: roughly 4 bytes per token for SSE JSON.
                        let est_tokens = (bytes_read as f64) / 4.0;
                        tps = Some(est_tokens / tps_elapsed);
                    }
                    break;
                }
            }

            // Update provider last_success for passive piggybacking.
            {
                let mut ls = p.last_success.lock().unwrap();
                *ls = Some(Instant::now());
            }

            mark_active(state, canonical, Some(ttft_ms), tps);
            info!("[STARRED] {canonical} (TTFT {:.0}ms)", ttft_ms);
        }
        Ok(resp) => {
            let status = resp.status();
            let headers = resp.headers().clone();
            if matches!(
                status,
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::NOT_FOUND
            ) {
                mark_inactive(state, canonical, format!("HTTP {status}"));
                warn!("[UNSTARRED] {canonical} -> HTTP {status}");
            } else {
                // 429 / 5xx -> circuit breaker cooldown.
                let cooldown_ms = parse_retry_after(&headers).unwrap_or(COOLDOWN_MS);
                mark_cooldown(state, canonical, cooldown_ms);
                update_quota_from_headers(state, canonical, &headers);
                warn!("[COOLDOWN] {canonical} -> HTTP {status} (retry in {cooldown_ms}ms)");
            }
        }
        Err(e) if e.is_timeout() => {
            let timeout_ms = p
                .config
                .ttft_timeout_ms
                .unwrap_or(state.config.constraints.default_ttft_timeout_ms);
            mark_cooldown(state, canonical, timeout_ms);
            warn!("[UNSTARRED] {canonical} -> TTFT timeout > {timeout_ms}ms");
        }
        Err(e) => {
            mark_cooldown(state, canonical, COOLDOWN_MS);
            warn!("[UNSTARRED] {canonical} -> {e}");
        }
    }
}

/// Record a live request success: passive piggybacking (reset health timer, update metrics).
pub fn record_live_success(
    state: &AppState,
    canonical: &str,
    ttft_ms: f64,
    tps: Option<f64>,
    headers: &HeaderMap,
) {
    mark_active(state, canonical, Some(ttft_ms), tps);
    update_quota_from_headers(state, canonical, headers);
    // Provider last_success.
    let (provider, _) = split_canonical_prov(canonical);
    if let Some(p) = state.providers.get(&provider) {
        let mut ls = p.last_success.lock().unwrap();
        *ls = Some(Instant::now());
        parse_provider_quota_headers(&p, headers);
    }
    info!("[PIGGYBACK] {canonical} healthy (TTFT {ttft_ms:.0}ms)");
}

/// Record a live request failure: circuit breaker cooldown, then failover.
pub fn record_live_failure(state: &AppState, canonical: &str, headers: Option<&HeaderMap>) {
    if let Some(h) = headers {
        let cooldown_ms = parse_retry_after(h).unwrap_or(COOLDOWN_MS);
        mark_cooldown(state, canonical, cooldown_ms);
        update_quota_from_headers(state, canonical, h);
        warn!("[COOLDOWN] {canonical} -> live failure (retry in {cooldown_ms}ms)");
    } else {
        mark_cooldown(state, canonical, COOLDOWN_MS);
        warn!("[COOLDOWN] {canonical} -> live failure");
    }
}

#[allow(dead_code)]
/// Mark a provider/key as outage (from external status feed).
pub fn report_outage(state: &AppState, provider: &str, reason: String) {
    for e in state.models.iter() {
        if e.value().provider == provider {
            if let Some(mut m) = state.models.get_mut(e.key()) {
                m.outage_reported = Some(reason.clone());
                m.active.store(false, Ordering::Relaxed);
            }
        }
    }
    warn!("[OUTAGE] {provider} -> {reason}");
}

#[allow(dead_code)]
/// Clear an outage report for a provider.
pub fn clear_outage(state: &AppState, provider: &str) {
    for e in state.models.iter() {
        if e.value().provider == provider {
            if let Some(mut m) = state.models.get_mut(e.key()) {
                m.outage_reported = None;
                // Re-evaluate: if cooldown expired, can become active again.
                if m.cooldown_until.map(|t| t <= Instant::now()).unwrap_or(true) {
                    m.active.store(true, Ordering::Relaxed);
                    m.reason = None;
                }
            }
        }
    }
    info!("[OUTAGE CLEARED] {provider}");
}

#[allow(unused_mut)]
pub fn mark_active(state: &AppState, canonical: &str, ttft: Option<f64>, tps: Option<f64>) {
    if let Some(mut m) = state.models.get_mut(canonical) {
        m.active.store(true, Ordering::Relaxed);
        m.reason = None;
        m.cooldown_until = None;
        m.outage_reported = None;
        m.avg_ttft_ms = ttft;
        m.avg_tps = tps;
        m.success_count.fetch_add(1, Ordering::Relaxed);
    }
}

#[allow(unused_mut)]
pub fn mark_inactive(state: &AppState, canonical: &str, reason: String) {
    if let Some(mut m) = state.models.get_mut(canonical) {
        m.active.store(false, Ordering::Relaxed);
        m.reason = Some(reason);
        m.cooldown_until = None;
        m.outage_reported = None;
        m.failure_count.fetch_add(1, Ordering::Relaxed);
    }
}

#[allow(unused_mut)]
pub fn mark_cooldown(state: &AppState, canonical: &str, for_ms: u64) {
    if let Some(mut m) = state.models.get_mut(canonical) {
        m.active.store(false, Ordering::Relaxed);
        m.cooldown_until = Some(Instant::now() + Duration::from_millis(for_ms));
        m.failure_count.fetch_add(1, Ordering::Relaxed);
    }
}

#[allow(unused_mut)]
fn update_quota_from_headers(state: &AppState, canonical: &str, headers: &HeaderMap) {
    if let Some(mut m) = state.models.get_mut(canonical) {
        if let Some(v) = headers.get("x-ratelimit-remaining-requests")
            .and_then(|h| h.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
        {
            m.remaining_requests.store(v, Ordering::Relaxed);
        }
        if let Some(v) = headers.get("x-ratelimit-remaining-tokens")
            .and_then(|h| h.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
        {
            m.remaining_tokens.store(v, Ordering::Relaxed);
        }
    }
}

fn parse_provider_quota_headers(p: &ProviderState, headers: &HeaderMap) {
    if let Some(v) = headers.get("x-ratelimit-remaining-requests")
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
    {
        p.remaining_requests.store(v, Ordering::Relaxed);
    }
    if let Some(v) = headers.get("x-ratelimit-remaining-tokens")
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
    {
        p.remaining_tokens.store(v, Ordering::Relaxed);
    }
}

fn parse_retry_after(headers: &HeaderMap) -> Option<u64> {
    headers
        .get(RETRY_AFTER)
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|s| s * 1000) // seconds -> ms
}

/// Split canonical "provider/upstream" into (provider, upstream).
fn split_canonical(canonical: &str) -> (&str, &str) {
    if let Some(i) = canonical.find('/') {
        (&canonical[..i], &canonical[i + 1..])
    } else {
        (canonical, "")
    }
}

/// Split canonical returning provider as String for lookup.
fn split_canonical_prov(canonical: &str) -> (String, String) {
    if let Some(i) = canonical.find('/') {
        (canonical[..i].to_string(), canonical[i + 1..].to_string())
    } else {
        (canonical.to_string(), String::new())
    }
}

fn find_meta<'a>(models: &'a [Value], provider: &str, upstream: &str) -> Option<&'a Value> {
    let canonical = format!("{provider}/{upstream}");
    models.iter().find(|m| {
        m.get("id").and_then(|v| v.as_str()) == Some(&canonical)
            || m.get("id").and_then(|v| v.as_str()) == Some(upstream)
            || m.get("id")
                .and_then(|v| v.as_str())
                .map(|s| s == upstream || s.ends_with(&format!("/{upstream}")))
                .unwrap_or(false)
    })
}

fn meta_context(meta: Option<&Value>) -> Option<u32> {
    let m = meta?;
    m.get("context_length")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32)
        .or_else(|| m.get("context_window").and_then(|v| v.as_u64()).map(|v| v as u32))
}

fn meta_tools(meta: Option<&Value>) -> Option<bool> {
    let m = meta?;
    m.get("capabilities")
        .and_then(|c| c.get("tools"))
        .and_then(|v| v.as_bool())
        .or_else(|| m.get("tools").and_then(|v| v.as_bool()))
}

fn is_free(
    constraints: &crate::config::Constraints,
    free_suffix: &Option<String>,
    canonical: &str,
    meta: Option<&Value>,
) -> bool {
    if !constraints.strict_free_only {
        return true;
    }
    let cost_zero = meta
        .and_then(|m| m.get("pricing"))
        .and_then(|p| {
            let input = p.get("input").and_then(|v| v.as_f64()).unwrap_or(f64::INFINITY);
            let output = p
                .get("completion")
                .or_else(|| p.get("output"))
                .and_then(|v| v.as_f64())
                .unwrap_or(f64::INFINITY);
            Some(input == 0.0 && output == 0.0)
        })
        .unwrap_or(false);
    let suffix_match = free_suffix
        .as_ref()
        .map(|s| !s.is_empty() && canonical.ends_with(s))
        .unwrap_or(false);
    cost_zero || suffix_match
}

fn maybe_reset_daily(p: &ProviderState) {
    let mut reset = p.daily_reset.lock().unwrap();
    if Instant::now() >= *reset {
        p.daily_usage.store(0, Ordering::Relaxed);
        *reset = Instant::now() + Duration::from_secs(seconds_until_utc_midnight());
    }
}

fn seconds_until_utc_midnight() -> u64 {
    let now = chrono::Utc::now();
    let tomorrow = (now + chrono::Duration::days(1)).date_naive();
    let midnight = tomorrow.and_hms_milli_opt(0, 0, 0, 0).unwrap();
    let next_midnight = chrono::Utc.from_utc_datetime(&midnight);
    let dur = next_midnight.signed_duration_since(now);
    dur.num_seconds().max(60) as u64
}

/// Auto-discover local Ollama (11434) and LM Studio (1234) on startup.
async fn auto_discover_local_runtimes(state: &AppState) {
    let candidates = [
        ("ollama", "http://localhost:11434/v1"),
        ("lm_studio", "http://localhost:1234/v1"),
    ];
    for (name, base_url) in candidates {
        if state.providers.contains_key(name) {
            continue;
        }
        // Quick probe: does /v1/models respond?
        let url = format!("{base_url}/models");
        match state.http.get(&url).send().await {
            Ok(resp) if resp.status().is_success() => {
                if let Err(e) = state.add_provider(
                    name,
                    base_url.to_string(),
                    vec![],
                    None,
                    false,
                    None,
                    true,
                    Some(5000),
                ) {
                    debug!("auto-discover {name}: {e}");
                } else {
                    info!("[AUTO-DISCOVER] {name} at {base_url}");
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_free_logic() {
        let c = crate::config::Constraints {
            strict_free_only: true,
            ..Default::default()
        };
        let meta = serde_json::json!({"pricing": {"input": 0.0, "completion": 0.0}});
        assert!(is_free(&c, &None, "p/m", Some(&meta)));
        let meta = serde_json::json!({"pricing": {"input": 0.5, "completion": 1.0}});
        assert!(!is_free(&c, &None, "p/m", Some(&meta)));
        assert!(is_free(&c, &Some(":free".into()), "openrouter/m:free", Some(&meta)));
        let c2 = crate::config::Constraints {
            strict_free_only: false,
            ..Default::default()
        };
        assert!(is_free(&c2, &None, "p/m", Some(&meta)));
    }
}
