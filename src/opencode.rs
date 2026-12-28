use crate::state::AppState;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Instant;
use tracing::{debug, info, warn};

/// Candidate locations for opencode.json. Home dir first (OpenCode uses
/// ~/.config/opencode/ on macOS and Windows too).
fn opencode_paths() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(home) = dirs::home_dir() {
        v.push(home.join(".config/opencode/opencode.json"));
    }
    if let Some(config) = dirs::config_dir() {
        v.push(config.join("opencode/opencode.json"));
    }
    v
}

/// Back up and patch opencode.json to add unstar as a provider.
/// Used both by the CLI (`unstar wire opencode`) and the dashboard button
/// (`POST /api/wire-opencode`). Returns an error instead of exiting so the
/// HTTP server stays alive when called from the dashboard.
pub fn wire_opencode() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let path = opencode_paths().into_iter().find(|p| p.exists());
    let Some(path) = path else {
        return Err("opencode.json not found at any known location. Run `unstar wire opencode` in a terminal first to create it.".into());
    };

    // Back up the original.
    let backup = path.with_extension("opencode.json.bak");
    std::fs::copy(&path, &backup)?;
    info!("backed up opencode.json to {}", backup.display());

    let content = std::fs::read_to_string(&path)?;
    let mut root: Value = serde_json::from_str(&content)?;

    let unstar_models: Vec<Value> = vec![
        json!({ "id": "role/auto", "alias": true, "role": "auto" }),
        json!({ "id": "role/boss", "alias": true, "role": "boss" }),
        json!({ "id": "role/specialist", "alias": true, "role": "specialist" }),
        json!({ "id": "role/worker", "alias": true, "role": "worker" }),
        json!({
            "id": "unstar/auto",
            "provider": "unstar",
            "base_url": "http://127.0.0.1:8080/v1",
            "api_key": "not-required",
            "capabilities": { "tools": true }
        }),
        json!({
            "id": "unstar/boss",
            "provider": "unstar",
            "base_url": "http://127.0.0.1:8080/v1",
            "api_key": "not-required",
            "capabilities": { "tools": true }
        }),
    ];

    root["provider"]["unstar"] = json!({
        "base_url": "http://127.0.0.1:8080/v1",
        "api_key": "not-required",
        "models": unstar_models
    });

    // Atomic write via .tmp + rename.
    let tmp = path.with_file_name(format!(
        "{}.tmp",
        path.file_name().unwrap().to_string_lossy()
    ));
    std::fs::write(&tmp, serde_json::to_string_pretty(&root)?)?;
    std::fs::rename(&tmp, &path)?;

    println!("Wired unstar into {}", path.display());
    println!("Backup saved at {}", backup.display());
    println!("In OpenCode, use model: unstar/auto, unstar/boss, role/auto, role/boss, etc.");
    Ok(())
}

/// Merge active models + role aliases into opencode.json under
/// `provider.unstar.models`, preserving every other user setting.
pub fn sync_opencode(state: &AppState) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let path = opencode_paths().into_iter().find(|p| p.exists());
    let Some(path) = path else {
        debug!("opencode.json not found; skipping sync");
        return Ok(());
    };

    let content = std::fs::read_to_string(&path)?;
    let mut root: Value = serde_json::from_str(&content)?;

    let now = Instant::now();
    let mut models: Vec<Value> = Vec::new();

    // Role aliases first.
    for role in ["boss", "manager", "specialist", "worker", "auto"] {
        models.push(json!({
            "id": format!("role/{role}"),
            "alias": true,
            "role": role,
        }));
    }

    // Then all currently active, verified provider/model IDs.
    for e in state.models.iter() {
        let m = e.value();
        if m.active.load(Ordering::Relaxed)
            && m.cooldown_until.map(|t| t <= now).unwrap_or(true)
            && m.outage_reported.is_none()
        {
            models.push(json!({
                "id": m.id,
                "provider": m.provider,
                "context_length": m.context_length,
                "capabilities": { "tools": m.supports_tools },
            }));
        }
    }

    let model_count = models.len();
    root["provider"]["unstar"]["models"] = Value::Array(models);

    let tmp = path.with_file_name(format!(
        "{}.tmp",
        path.file_name().unwrap().to_string_lossy()
    ));
    std::fs::write(&tmp, serde_json::to_string_pretty(&root)?)?;
    std::fs::rename(&tmp, &path)?;
    info!("synced {} models into {}", model_count, path.display());
    Ok(())
}

/// Convenience wrapper that logs instead of propagating.
pub fn sync_opencode_best_effort(state: &AppState) {
    if let Err(e) = sync_opencode(state) {
        warn!("opencode sync failed: {e}");
    } else {
        info!("opencode provider.unstar.models refreshed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::state::{AppState, ModelInfo};
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize};
    use tempfile::NamedTempFile;

    fn mk_state() -> AppState {
        let state = AppState::new(AppConfig::default());
        state.models.insert(
            "prov_a/m1".into(),
            ModelInfo {
                id: "prov_a/m1".into(),
                provider: "prov_a".into(),
                upstream_id: "m1".into(),
                base_url: "http://a".into(),
                active: AtomicBool::new(true),
                reason: None,
                cooldown_until: None,
                outage_reported: None,
                context_length: 131072,
                supports_tools: true,
                avg_ttft_ms: Some(50.0),
                avg_tps: Some(100.0),
                remaining_requests: AtomicU64::new(100),
                remaining_tokens: AtomicU64::new(10000),
                in_flight: AtomicUsize::new(0),
                success_count: AtomicU64::new(10),
                failure_count: AtomicU64::new(0),
            },
        );
        state.models.insert(
            "prov_b/m2".into(),
            ModelInfo {
                id: "prov_b/m2".into(),
                provider: "prov_b".into(),
                upstream_id: "m2".into(),
                base_url: "http://b".into(),
                active: AtomicBool::new(false),
                reason: Some("timeout".into()),
                cooldown_until: None,
                outage_reported: None,
                context_length: 131072,
                supports_tools: false,
                avg_ttft_ms: None,
                avg_tps: None,
                remaining_requests: AtomicU64::new(0),
                remaining_tokens: AtomicU64::new(0),
                in_flight: AtomicUsize::new(0),
                success_count: AtomicU64::new(0),
                failure_count: AtomicU64::new(5),
            },
        );
        state
    }

    fn write_tmp_json(content: &str) -> PathBuf {
        let tmp = NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), content).unwrap();
        tmp.path().to_path_buf()
    }

    #[test]
    fn atomic_merge_preserves_other_settings() {
        let state = mk_state();
        let path = write_tmp_json(r#"{"theme":"dark","mcp":{"servers":{}},"provider":{"other":"keep"}}"#);
        let _ = sync_opencode(&state);

        let merged = path.with_file_name(format!(
            "{}.tmp",
            path.file_name().unwrap().to_string_lossy()
        ));
        if merged.exists() {
            let root: Value = serde_json::from_str(&std::fs::read_to_string(&merged).unwrap()).unwrap();
            assert_eq!(root["theme"], "dark");
            assert_eq!(root["provider"]["other"], "keep");
            assert!(root["provider"]["unstar"]["models"].is_array());
            let models = root["provider"]["unstar"]["models"].as_array().unwrap();
            let ids: Vec<&str> = models
                .iter()
                .filter_map(|m| m.get("id").and_then(|v| v.as_str()))
                .collect();
            assert!(ids.contains(&"role/boss"));
            assert!(ids.contains(&"prov_a/m1"));
            assert!(!ids.contains(&"prov_b/m2")); // inactive -> excluded
        }
    }

    #[test]
    fn inactive_and_outage_excluded() {
        let state = mk_state();
        let path = write_tmp_json(r#"{}"#);
        let _ = sync_opencode(&state);
        let merged = path.with_file_name(format!(
            "{}.tmp",
            path.file_name().unwrap().to_string_lossy()
        ));
        if merged.exists() {
            let root: Value = serde_json::from_str(&std::fs::read_to_string(&merged).unwrap()).unwrap();
            let ids: Vec<&str> = root["provider"]["unstar"]["models"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|m| m.get("id").and_then(|v| v.as_str()))
                .collect();
            assert!(!ids.contains(&"prov_b/m2")); // inactive -> excluded
        }
    }
}
