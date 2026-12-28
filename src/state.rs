use crate::config::{AppConfig, ProviderConfig, RoleConfig};
use dashmap::DashMap;
use reqwest::Client;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub struct ProviderState {
    pub config: ProviderConfig,
    /// Round-robin index into `keys`.
    pub key_index: AtomicUsize,
    /// Requests made today (resets at UTC midnight).
    pub daily_usage: AtomicU64,
    /// Instant at which `daily_usage` should reset (next UTC midnight).
    pub daily_reset: Mutex<Instant>,
    /// Last successful request timestamp (for passive piggybacking health).
    pub last_success: Mutex<Option<Instant>>,
    /// Remaining requests from x-ratelimit-remaining-requests header.
    pub remaining_requests: AtomicU64,
    /// Remaining tokens from x-ratelimit-remaining-tokens header.
    pub remaining_tokens: AtomicU64,
}

pub struct ModelInfo {
    pub id: String,            // canonical "provider/upstream_id"
    pub provider: String,
    pub upstream_id: String,
    pub base_url: String,
    pub active: AtomicBool,
    /// Why the model was unstarred (set when active == false).
    pub reason: Option<String>,
    /// If set, the model is hidden until this instant expires.
    pub cooldown_until: Option<Instant>,
    /// Outage reported from external status feed.
    pub outage_reported: Option<String>,
    pub context_length: u32,
    pub supports_tools: bool,
    /// Time-to-first-token in milliseconds (from last successful probe/request).
    pub avg_ttft_ms: Option<f64>,
    /// Tokens per second (from last successful streaming request).
    pub avg_tps: Option<f64>,
    /// Remaining quota (requests) from x-ratelimit headers.
    pub remaining_requests: AtomicU64,
    /// Remaining quota (tokens) from x-ratelimit headers.
    pub remaining_tokens: AtomicU64,
    /// In-flight requests for this model (used for parallel subagent spreading).
    pub in_flight: AtomicUsize,
    /// Total successful requests served.
    pub success_count: AtomicU64,
    /// Total failed requests.
    pub failure_count: AtomicU64,
}

pub struct AppState {
    pub config: AppConfig,
    pub http: Client,
    pub providers: DashMap<String, ProviderState>,
    pub models: DashMap<String, ModelInfo>,
    pub roles: DashMap<String, RoleConfig>,
    /// Recent request ticker for the live UI (most recent first).
    pub request_ticker: DashMap<String, Value>,
    /// Max ticker entries to keep.
    pub ticker_max: usize,
}

impl AppState {
    pub fn new(config: AppConfig) -> Self {
        Self {
            http: Client::new(),
            config,
            providers: DashMap::new(),
            models: DashMap::new(),
            roles: DashMap::new(),
            request_ticker: DashMap::new(),
            ticker_max: 200,
        }
    }

    /// Round-robin pick the next API key for a provider.
    pub fn next_key(&self, provider: &str) -> Option<String> {
        let p = self.providers.get(provider)?;
        let n = p.config.keys.len();
        if n == 0 {
            return None;
        }
        let idx = p.key_index.fetch_add(1, Ordering::Relaxed) % n;
        Some(p.config.keys[idx].clone())
    }

    /// List all providers as simple JSON-friendly summaries.
    pub fn providers_list(&self) -> Vec<Value> {
        let mut out = Vec::new();
        for e in self.providers.iter() {
            let p = e.value();
            out.push(serde_json::json!({
                "name": e.key(),
                "nickname": p.config.nickname,
                "tags": p.config.tags,
                "base_url": p.config.base_url,
                "keys_count": p.config.keys.len(),
                "rpm": p.config.rpm,
                "rpd": p.config.rpd,
                "free_suffix": p.config.free_suffix,
                "ephemeral": p.config.ephemeral,
                "expires_at": p.config.expires_at,
                "ttft_timeout_ms": p.config.ttft_timeout_ms,
                "enabled": p.config.enabled,
                "daily_usage": p.daily_usage.load(Ordering::Relaxed),
                "remaining_requests": p.remaining_requests.load(Ordering::Relaxed),
                "remaining_tokens": p.remaining_tokens.load(Ordering::Relaxed),
                "last_success": p.last_success.lock().unwrap().map(|t| t.elapsed().as_secs_f64()),
                "last_verified": p.config.last_verified,
            }));
        }
        out
    }

    /// Add a new provider at runtime (from the dashboard "Add API" button).
    pub fn add_provider(
        &self,
        name: &str,
        base_url: String,
        keys: Vec<String>,
        free_suffix: Option<String>,
        ephemeral: bool,
        expires_at: Option<i64>,
        enabled: bool,
        ttft_timeout_ms: Option<u64>,
    ) -> Result<(), String> {
        if self.providers.contains_key(name) {
            return Err(format!("provider '{name}' already exists"));
        }
        self.providers.insert(
            name.to_string(),
            ProviderState {
                config: crate::config::ProviderConfig {
                    base_url,
                    keys,
                    nickname: None,
                    tags: Vec::new(),
                    rpm: None,
                    rpd: None,
                    free_suffix,
                    ephemeral,
                    expires_at,
                    ttft_timeout_ms,
                    enabled,
                    last_verified: None,
                },
                key_index: AtomicUsize::new(0),
                daily_usage: AtomicU64::new(0),
                daily_reset: Mutex::new(Instant::now()),
                last_success: Mutex::new(None),
                remaining_requests: AtomicU64::new(0),
                remaining_tokens: AtomicU64::new(0),
            },
        );
        Ok(())
    }

    /// Remove a provider by name (and its models).
    pub fn remove_provider(&self, name: &str) -> bool {
        let removed = self.providers.remove(name).is_some();
        if removed {
            let to_remove: Vec<String> = self
                .models
                .iter()
                .filter(|e| e.value().provider == name)
                .map(|e| e.key().clone())
                .collect();
            for id in to_remove {
                self.models.remove(&id);
            }
        }
        removed
    }

    /// List all models with provider info and status, ready for the dashboard table.
    pub fn models_list(&self) -> Vec<Value> {
        let now = Instant::now();
        let mut out = Vec::new();
        for e in self.models.iter() {
            let m = e.value();
            let live = m.active.load(Ordering::Relaxed)
                && m.cooldown_until.map(|t| t <= now).unwrap_or(true)
                && m.outage_reported.is_none();
            let status = if m.outage_reported.is_some() {
                "outage"
            } else if live {
                "live"
            } else if m.cooldown_until.map(|t| t > now).unwrap_or(false) {
                "cooldown"
            } else {
                "down"
            };
            let provider = self.providers.get(&m.provider);
            out.push(serde_json::json!({
                "id": m.id,
                "provider": m.provider,
                "upstream_id": m.upstream_id,
                "base_url": provider.map(|p| p.config.base_url.clone()).unwrap_or_default(),
                "status": status,
                "context_length": m.context_length,
                "supports_tools": m.supports_tools,
                "avg_ttft_ms": m.avg_ttft_ms,
                "avg_tps": m.avg_tps,
                "remaining_requests": m.remaining_requests.load(Ordering::Relaxed),
                "remaining_tokens": m.remaining_tokens.load(Ordering::Relaxed),
                "reason": m.reason,
                "outage_reported": m.outage_reported,
                "success_count": m.success_count.load(Ordering::Relaxed),
                "failure_count": m.failure_count.load(Ordering::Relaxed),
                "in_flight": m.in_flight.load(Ordering::Relaxed),
            }));
        }
        out
    }

    /// Fast fleet status snapshot for /v1/fleet/status.
    pub fn fleet_status(&self) -> Value {
        let now = Instant::now();
        let mut models = Vec::new();
        let mut role_picks: HashMap<String, Value> = HashMap::new();

        for e in self.models.iter() {
            let m = e.value();
            let live = m.active.load(Ordering::Relaxed)
                && m.cooldown_until.map(|t| t <= now).unwrap_or(true)
                && m.outage_reported.is_none();
            models.push(serde_json::json!({
                "id": m.id,
                "provider": m.provider,
                "status": if live { "live" } else { "down" },
                "avg_ttft_ms": m.avg_ttft_ms,
                "avg_tps": m.avg_tps,
                "remaining_requests": m.remaining_requests.load(Ordering::Relaxed),
                "remaining_tokens": m.remaining_tokens.load(Ordering::Relaxed),
                "supports_tools": m.supports_tools,
                "context_length": m.context_length,
            }));
        }

        // Recommended model per role (simple pick: first live model matching constraints).
        for role_name in ["boss", "manager", "specialist", "worker", "auto"] {
            let min_context = self
                .roles
                .get(role_name)
                .map(|r| r.min_context)
                .unwrap_or(0);
            let preferred: Vec<String> = self
                .roles
                .get(role_name)
                .map(|r| r.preferred_providers.clone())
                .unwrap_or_default();
            let pick = self.models.iter().find_map(|e| {
                let m = e.value();
                if !live_condition(m, now) {
                    return None;
                }
                if m.context_length < min_context {
                    return None;
                }
                if !preferred.is_empty() && !preferred.contains(&m.provider) {
                    return None;
                }
                Some(serde_json::json!({
                    "id": m.id,
                    "provider": m.provider,
                    "avg_ttft_ms": m.avg_ttft_ms,
                    "avg_tps": m.avg_tps,
                }))
            });
            if let Some(p) = pick {
                role_picks.insert(role_name.to_string(), p);
            }
        }

        serde_json::json!({
            "models": models,
            "live_count": models.iter().filter(|m| m.get("status").and_then(|s| s.as_str()) == Some("live")).count(),
            "total_count": models.len(),
            "recommended_by_role": role_picks,
            "timestamp_ms": SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis(),
        })
    }

    /// Add an entry to the live request ticker.
    pub fn ticker_push(&self, entry: Value) {
        let mut count = 0;
        for _ in self.request_ticker.iter() {
            count += 1;
        }
        if count >= self.ticker_max {
            // Remove oldest entry.
            if let Some(oldest) = self.request_ticker.iter().next() {
                let key = oldest.key().clone();
                self.request_ticker.remove(&key);
            }
        }
        let key = format!("{:x}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos());
        self.request_ticker.insert(key, entry);
    }

    #[allow(dead_code)]
    /// Get recent ticker entries (newest first).
    pub fn ticker_list(&self) -> Vec<Value> {
        let mut entries: Vec<Value> = self.request_ticker.iter().map(|e| e.value().clone()).collect();
        entries.sort_by(|a, b| {
            let ta = a.get("ts").and_then(|v| v.as_u64()).unwrap_or(0);
            let tb = b.get("ts").and_then(|v| v.as_u64()).unwrap_or(0);
            tb.cmp(&ta)
        });
        entries
    }
}

fn live_condition(m: &ModelInfo, now: Instant) -> bool {
    m.active.load(Ordering::Relaxed)
        && m.cooldown_until.map(|t| t <= now).unwrap_or(true)
        && m.outage_reported.is_none()
}
