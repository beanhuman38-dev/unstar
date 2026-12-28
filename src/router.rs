use crate::state::AppState;
use std::sync::atomic::Ordering;
use std::time::Instant;

pub enum Hint<'a> {
    Direct(&'a str),
    Role(&'a str),
    Auto,
}

pub struct Candidate {
    pub provider: String,
    pub model_id: String,    // canonical "provider/upstream"
    pub upstream_id: String, // passed straight to upstream
}

pub fn select(
    state: &AppState,
    hint: &Hint,
    payload_chars: usize,
    has_tools: bool,
) -> Option<Candidate> {
    match hint {
        Hint::Direct(id) => select_direct(state, id),
        Hint::Role(name) => select_role(state, name),
        Hint::Auto => {
            // boss (>32K chars), specialist (has tools), worker (short/no tools).
            let role = if payload_chars > 32768 {
                "boss"
            } else if has_tools {
                "specialist"
            } else {
                "worker"
            };
            select_role(state, role)
        }
    }
}

fn select_direct(state: &AppState, id: &str) -> Option<Candidate> {
    let m = state.models.get(id)?;
    if !usable(&*m, Instant::now()) {
        return None;
    }
    let provider = m.provider.clone();
    let upstream = m.upstream_id.clone();
    Some(Candidate {
        provider,
        model_id: id.to_string(),
        upstream_id: upstream,
    })
}

fn select_role(state: &AppState, name: &str) -> Option<Candidate> {
    let role = state.roles.get(name);
    let min_context = role.as_ref().map(|r| r.min_context).unwrap_or(0);
    let preferred: Vec<String> = role
        .as_ref()
        .map(|r| r.preferred_providers.clone())
        .unwrap_or_default();
    let _require_reasoning = role.as_ref().and_then(|r| r.require_reasoning).unwrap_or(false);

    let now = Instant::now();
    let mut best: Option<Candidate> = None;
    let mut best_score: Option<(usize, usize, f64)> = None;

    for entry in state.models.iter() {
        let m = entry.value();
        if !usable(&*m, now) {
            continue;
        }
        if m.context_length < min_context {
            continue;
        }

        let rank = preferred
            .iter()
            .position(|p| p == &m.provider)
            .unwrap_or(usize::MAX);
        let in_flight = m.in_flight.load(Ordering::Relaxed);
        let ttft = m.avg_ttft_ms.unwrap_or(f64::INFINITY);
        let score = (rank, in_flight, ttft);

        let better = match &best_score {
            None => true,
            Some(s) => score_lt(&score, s),
        };
        if better {
            best_score = Some(score);
            best = Some(Candidate {
                provider: m.provider.clone(),
                model_id: m.id.clone(),
                upstream_id: m.upstream_id.clone(),
            });
        }
    }
    best
}

/// Lower score is better. Compares (provider_rank, in_flight, ttft).
fn score_lt(a: &(usize, usize, f64), b: &(usize, usize, f64)) -> bool {
    if a.0 != b.0 {
        return a.0 < b.0;
    }
    if a.1 != b.1 {
        return a.1 < b.1;
    }
    a.2 < b.2
}

fn usable(m: &crate::state::ModelInfo, now: Instant) -> bool {
    m.active.load(Ordering::Relaxed)
        && m.cooldown_until.map(|t| t <= now).unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AppConfig, ProviderConfig, RoleConfig};
    use crate::state::{AppState, ModelInfo, ProviderState};
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize};
    use std::time::Instant;

    fn mk_state() -> AppState {
        let config = AppConfig::default();
        let state = AppState::new(config);
        // Provider with two keys.
        state.providers.insert(
            "prov_a".into(),
            ProviderState {
                config: ProviderConfig {
                    base_url: "http://a".into(),
                    keys: vec!["key-a1".into(), "key-a2".into()],
                    ..Default::default()
                },
                key_index: AtomicUsize::new(0),
                daily_usage: Default::default(),
                daily_reset: std::sync::Mutex::new(Instant::now()),
                last_success: std::sync::Mutex::new(None),
                remaining_requests: AtomicU64::new(0),
                remaining_tokens: AtomicU64::new(0),
            },
        );
        state.providers.insert(
            "prov_b".into(),
            ProviderState {
                config: ProviderConfig {
                    base_url: "http://b".into(),
                    keys: vec!["key-b1".into()],
                    ..Default::default()
                },
                key_index: AtomicUsize::new(0),
                daily_usage: Default::default(),
                daily_reset: std::sync::Mutex::new(Instant::now()),
                last_success: std::sync::Mutex::new(None),
                remaining_requests: AtomicU64::new(0),
                remaining_tokens: AtomicU64::new(0),
            },
        );
        state
    }

    fn add_model(state: &AppState, id: &str, provider: &str, active: bool, ttft: Option<f64>, inflight: usize) {
        state.models.insert(
            id.into(),
            ModelInfo {
                id: id.into(),
                provider: provider.into(),
                upstream_id: id.into(),
                base_url: "http://test".into(),
                active: AtomicBool::new(active),
                reason: None,
                cooldown_until: None,
                outage_reported: None,
                context_length: 131072,
                supports_tools: true,
                avg_ttft_ms: ttft,
                avg_tps: None,
                remaining_requests: AtomicU64::new(0),
                remaining_tokens: AtomicU64::new(0),
                in_flight: AtomicUsize::new(inflight),
                success_count: AtomicU64::new(0),
                failure_count: AtomicU64::new(0),
            },
        );
    }

    fn role(state: &AppState, name: &str, min_context: u32, preferred: Vec<String>) {
        state.roles.insert(
            name.into(),
            RoleConfig {
                min_context,
                preferred_providers: preferred,
                require_reasoning: None,
            },
        );
    }

    #[test]
    fn role_prefers_ranked_provider() {
        let state = mk_state();
        add_model(&state, "prov_a/good", "prov_a", true, Some(100.0), 0);
        add_model(&state, "prov_b/good", "prov_b", true, Some(10.0), 0);
        role(&state, "boss", 0, vec!["prov_a".into(), "prov_b".into()]);
        let c = select(&state, &Hint::Role("boss"), 100, false).unwrap();
        assert_eq!(c.provider, "prov_a"); // preferred provider beats lower ttft
    }

    #[test]
    fn role_spreads_by_inflight() {
        let state = mk_state();
        add_model(&state, "prov_a/x", "prov_a", true, Some(100.0), 10);
        add_model(&state, "prov_b/y", "prov_b", true, Some(200.0), 1);
        role(&state, "boss", 0, vec![]); // no preference -> inflight decides
        let c = select(&state, &Hint::Role("boss"), 100, false).unwrap();
        assert_eq!(c.provider, "prov_b"); // lower in-flight wins despite higher ttft
    }

    #[test]
    fn role_spreads_by_ttft() {
        let state = mk_state();
        add_model(&state, "prov_a/x", "prov_a", true, Some(100.0), 0);
        add_model(&state, "prov_b/y", "prov_b", true, Some(50.0), 0);
        role(&state, "boss", 0, vec![]);
        let c = select(&state, &Hint::Role("boss"), 100, false).unwrap();
        assert_eq!(c.provider, "prov_b"); // same rank/inflight -> lower ttft
    }

    #[test]
    fn auto_picks_worker_for_short_prompt() {
        let state = mk_state();
        add_model(&state, "prov_a/w", "prov_a", true, Some(10.0), 0);
        role(&state, "worker", 0, vec!["prov_a".into()]);
        let c = select(&state, &Hint::Auto, 100, false).unwrap();
        assert_eq!(c.provider, "prov_a");
    }

    #[test]
    fn cooldown_model_is_skipped() {
        let state = mk_state();
        let now = Instant::now();
        state.models.insert(
            "prov_a/cold".into(),
            ModelInfo {
                id: "prov_a/cold".into(),
                provider: "prov_a".into(),
                upstream_id: "cold".into(),
                base_url: "http://test".into(),
                active: AtomicBool::new(false),
                reason: Some("timeout".into()),
                cooldown_until: Some(now + std::time::Duration::from_secs(60)),
                outage_reported: None,
                context_length: 131072,
                supports_tools: true,
                avg_ttft_ms: Some(10.0),
                avg_tps: None,
                remaining_requests: AtomicU64::new(0),
                remaining_tokens: AtomicU64::new(0),
                in_flight: AtomicUsize::new(0),
                success_count: AtomicU64::new(0),
                failure_count: AtomicU64::new(0),
            },
        );
        role(&state, "boss", 0, vec!["prov_a".into()]);
        assert!(select(&state, &Hint::Role("boss"), 100, false).is_none());
    }

    #[test]
    fn inactive_model_is_skipped() {
        let state = mk_state();
        add_model(&state, "prov_a/dead", "prov_a", false, Some(10.0), 0);
        role(&state, "boss", 0, vec!["prov_a".into()]);
        assert!(select(&state, &Hint::Role("boss"), 100, false).is_none());
    }

    #[test]
    fn min_context_filters() {
        let state = mk_state();
        add_model(&state, "prov_a/small", "prov_a", true, Some(10.0), 0);
        // context_length default 131072 in add_model; override by inserting small context manually:
        state
            .models
            .get_mut("prov_a/small")
            .unwrap()
            .context_length = 4096;
        role(&state, "boss", 32768, vec!["prov_a".into()]);
        assert!(select(&state, &Hint::Role("boss"), 100, false).is_none());
    }
}
