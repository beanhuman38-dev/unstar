use crate::state::{AppState, ModelInfo, ProviderState};
use futures::future::join_all;
use reqwest::StatusCode;
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use chrono::TimeZone;
use tracing::{error, info, warn};

const MODELS_DEV_URL: &str = "https://models.dev/api.json";
const COOLDOWN_MS: u64 = 60_000;

/// Run the background truth-engine loop. The first sync happens immediately.
pub async fn background_sync(state: Arc<AppState>) {
    loop {
        if let Err(e) = sync_once(state.clone()).await {
            error!("background sync failed: {e}");
        }
        let interval = Duration::from_secs(state.config.sync_interval_mins * 60);
        tokio::time::sleep(interval).await;
    }
}

/// One full sync: ingest metadata, statically prune, canary-probe, then sync
/// OpenCode if the active set changed.
pub async fn sync_once(state: Arc<AppState>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let http = &state.http;
    let constraints = &state.config.constraints;

    // Step 1a — models.dev registry metadata (used for cost / context / tools).
    let registry: serde_json::Value = http
        .get(MODELS_DEV_URL)
        .send()
        .await?
        .json()
        .await
        .unwrap_or_default();
    let registry_models = registry
        .get("models")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    // Snapshot which models we already knew about, to detect new ones.
    let known_before: Vec<String> = state
        .models
        .iter()
        .map(|e| e.key().clone())
        .collect();

    // Step 1b — ingest each enabled provider that has at least one key.
    let providers: Vec<(String, String, Vec<String>, Option<String>)> = state
        .providers
        .iter()
        .filter(|e| e.value().config.enabled && !e.value().config.keys.is_empty())
        .map(|e| {
            let c = &e.value().config;
            (
                e.key().clone(),
                c.base_url.clone(),
                c.keys.clone(),
                c.free_suffix.clone(),
            )
        })
        .collect();

    for (provider, base_url, _keys, free_suffix) in providers {
        let url = format!("{}/models", base_url.trim_end_matches('/'));
        let Ok(resp) = http.get(&url).send().await else {
            warn!("provider {provider}: /models unavailable");
            continue;
        };
        let Ok(data) = resp.json::<serde_json::Value>().await else {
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

            let entry = state
                .models
                .entry(canonical.clone())
                .or_insert(ModelInfo {
                    id: canonical.clone(),
                    provider: provider.clone(),
                    upstream_id: upstream.clone(),
                    active: AtomicBool::new(false),
                    reason: None,
                    cooldown_until: None,
                    context_length,
                    supports_tools,
                    avg_ttft_ms: None,
                    in_flight: AtomicUsize::new(0),
                });
            let mut e = entry;
            e.context_length = context_length;
            e.supports_tools = supports_tools;
        }
    }

    // Step 3 — canary probe newly discovered or recovering models.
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

fn find_meta<'a>(
    models: &'a [serde_json::Value],
    provider: &str,
    upstream: &str,
) -> Option<&'a serde_json::Value> {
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

fn meta_context(meta: Option<&serde_json::Value>) -> Option<u32> {
    let m = meta?;
    m.get("context_length")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32)
        .or_else(|| {
            m.get("context_window").and_then(|v| v.as_u64()).map(|v| v as u32)
        })
}

fn meta_tools(meta: Option<&serde_json::Value>) -> Option<bool> {
    let m = meta?;
    m.get("capabilities")
        .and_then(|c| c.get("tools"))
        .and_then(|v| v.as_bool())
        .or_else(|| m.get("tools").and_then(|v| v.as_bool()))
}

/// Is a model free according to constraints?
fn is_free(
    constraints: &crate::config::Constraints,
    free_suffix: &Option<String>,
    canonical: &str,
    meta: Option<&serde_json::Value>,
) -> bool {
    if !constraints.strict_free_only {
        return true;
    }
    // Pricing == 0 from models.dev.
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
    // Or the configured free suffix matches the model id.
    let suffix_match = free_suffix
        .as_ref()
        .map(|s| !s.is_empty() && canonical.ends_with(s))
        .unwrap_or(false);
    cost_zero || suffix_match
}

async fn probe_model(state: &AppState, canonical: &str) {
    let (provider, upstream) = split_canonical(canonical);
    let p = match state.providers.get(provider) {
        Some(p) => p,
        None => return,
    };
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
        Ok(resp) if resp.status().is_success() => {
            let ms = elapsed.as_millis() as f64;
            mark_active(state, canonical, Some(ms));
            info!("[STARRED] {canonical} ({:.0}ms)", ms);
        }
        Ok(resp) => {
            let status = resp.status();
            if matches!(
                status,
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::NOT_FOUND
            ) {
                mark_inactive(state, canonical, format!("HTTP {status}"));
                warn!("[UNSTARRED] {canonical} -> HTTP {status}");
            } else {
                mark_cooldown(state, canonical, COOLDOWN_MS);
                warn!("[COOLDOWN] {canonical} -> HTTP {status}");
            }
        }
        Err(e) if e.is_timeout() => {
            mark_cooldown(state, canonical, timeout_ms);
            warn!("[UNSTARRED] {canonical} -> TTFT timeout > {timeout_ms}ms");
        }
        Err(e) => {
            mark_cooldown(state, canonical, COOLDOWN_MS);
            warn!("[UNSTARRED] {canonical} -> {e}");
        }
    }
}

/// Record a failure on a live request: cooldown or unstar, then the router
/// will fail over to the next candidate.
pub fn record_live_failure(state: &AppState, canonical: &str, is_key_error: bool) {
    if is_key_error {
        mark_inactive(state, canonical, "live request key error".into());
        warn!("[UNSTARRED] {canonical} -> live request key error");
    } else {
        mark_cooldown(state, canonical, COOLDOWN_MS);
        warn!("[COOLDOWN] {canonical} -> live request failure");
    }
}

pub fn mark_active(state: &AppState, canonical: &str, ttft: Option<f64>) {
    if let Some(mut m) = state.models.get_mut(canonical) {
        m.active.store(true, Ordering::Relaxed);
        m.reason = None;
        m.cooldown_until = None;
        m.avg_ttft_ms = ttft;
    }
}

pub fn mark_inactive(state: &AppState, canonical: &str, reason: String) {
    if let Some(mut m) = state.models.get_mut(canonical) {
        m.active.store(false, Ordering::Relaxed);
        m.reason = Some(reason);
        m.cooldown_until = None;
    }
}

pub fn mark_cooldown(state: &AppState, canonical: &str, for_ms: u64) {
    if let Some(mut m) = state.models.get_mut(canonical) {
        m.active.store(false, Ordering::Relaxed);
        m.cooldown_until = Some(Instant::now() + Duration::from_millis(for_ms));
    }
}

fn split_canonical(canonical: &str) -> (&str, &str) {
    if let Some(i) = canonical.find('/') {
        (&canonical[..i], &canonical[i + 1..])
    } else {
        (canonical, "")
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_free_logic() {
        let c = crate::config::Constraints {
            strict_free_only: true,
            ..Default::default()
        };
        // Zero cost => free.
        let meta = serde_json::json!({"pricing": {"input": 0.0, "completion": 0.0}});
        assert!(is_free(&c, &None, "p/m", Some(&meta)));
        // Non-zero cost, no suffix => not free.
        let meta = serde_json::json!({"pricing": {"input": 0.5, "completion": 1.0}});
        assert!(!is_free(&c, &None, "p/m", Some(&meta)));
        // Non-zero cost but suffix matches => free.
        assert!(is_free(&c, &Some(":free".into()), "openrouter/m:free", Some(&meta)));
        // strict_free_only false => always free.
        let c2 = crate::config::Constraints {
            strict_free_only: false,
            ..Default::default()
        };
        assert!(is_free(&c2, &None, "p/m", Some(&meta)));
    }
}
