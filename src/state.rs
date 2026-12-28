use crate::config::{AppConfig, ProviderConfig, RoleConfig};
use dashmap::DashMap;
use reqwest::Client;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

pub struct ProviderState {
    pub config: ProviderConfig,
    /// Round-robin index into `keys`.
    pub key_index: AtomicUsize,
    /// Requests made today (resets at UTC midnight).
    pub daily_usage: AtomicU64,
    /// Instant at which `daily_usage` should reset (next UTC midnight).
    pub daily_reset: Mutex<Instant>,
}

pub struct ModelInfo {
    pub id: String,            // canonical "provider/upstream_id"
    pub provider: String,
    pub upstream_id: String,
    pub active: AtomicBool,
    /// Why the model was unstarred (set when active == false).
    pub reason: Option<String>,
    /// If set, the model is hidden until this instant expires.
    pub cooldown_until: Option<Instant>,
    pub context_length: u32,
    pub supports_tools: bool,
    pub avg_ttft_ms: Option<f64>,
    /// In-flight requests for this model (used for parallel subagent spreading).
    pub in_flight: AtomicUsize,
}

pub struct AppState {
    pub config: AppConfig,
    pub http: Client,
    pub providers: DashMap<String, ProviderState>,
    pub models: DashMap<String, ModelInfo>,
    pub roles: DashMap<String, RoleConfig>,
}

impl AppState {
    pub fn new(config: AppConfig) -> Self {
        Self {
            http: Client::new(),
            config,
            providers: DashMap::new(),
            models: DashMap::new(),
            roles: DashMap::new(),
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
    pub fn providers_list(&self) -> Vec<serde_json::Value> {
        let mut out = Vec::new();
        for e in self.providers.iter() {
            let p = e.value();
            out.push(serde_json::json!({
                "name": e.key(),
                "base_url": p.config.base_url,
                "keys_count": p.config.keys.len(),
                "rpm": p.config.rpm,
                "rpd": p.config.rpd,
                "free_suffix": p.config.free_suffix,
                "enabled": p.config.enabled,
                "daily_usage": p.daily_usage.load(Ordering::Relaxed),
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
        enabled: bool,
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
                    rpm: None,
                    rpd: None,
                    free_suffix,
                    ttft_timeout_ms: None,
                    enabled,
                },
                key_index: AtomicUsize::new(0),
                daily_usage: AtomicU64::new(0),
                daily_reset: Mutex::new(Instant::now()),
            },
        );
        Ok(())
    }

    /// Remove a provider by name (and its models).
    pub fn remove_provider(&self, name: &str) -> bool {
        let removed = self.providers.remove(name).is_some();
        if removed {
            // Drop all models belonging to this provider.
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
    pub fn models_list(&self) -> Vec<serde_json::Value> {
        let now = Instant::now();
        let mut out = Vec::new();
        for e in self.models.iter() {
            let m = e.value();
            let live = m.active.load(Ordering::Relaxed)
                && m.cooldown_until.map(|t| t <= now).unwrap_or(true);
            let status = if live {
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
                "reason": m.reason,
            }));
        }
        out
    }
}
