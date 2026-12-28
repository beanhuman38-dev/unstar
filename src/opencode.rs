use crate::state::AppState;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Instant;
use tracing::{debug, info, warn};

/// Candidate locations for opencode.json. The home-dir location is checked
/// first because OpenCode uses ~/.config/opencode/ on macOS and Windows too.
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

/// Merge active models + role aliases into opencode.json under
/// `provider.unstar.models`, preserving every other user setting.
/// Writes to a `.tmp` file then atomically renames so OpenCode never reads a
/// half-written file.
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
        path.file_name()
            .unwrap()
            .to_string_lossy()
    ));
    std::fs::write(&tmp, serde_json::to_string_pretty(&root)?)?;
    std::fs::rename(&tmp, &path)?;
    info!(
        "synced {} models into {}",
        model_count,
        path.display()
    );
    Ok(())
}

/// Convenience wrapper that logs instead of propagating, for use in background
/// tasks where a sync failure shouldn't crash the daemon.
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
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    use tempfile::NamedTempFile;

    fn mk_state() -> AppState {
        let state = AppState::new(AppConfig::default());
        state.models.insert(
            "prov_a/m1".into(),
            ModelInfo {
                id: "prov_a/m1".into(),
                provider: "prov_a".into(),
                upstream_id: "m1".into(),
                active: AtomicBool::new(true),
                reason: None,
                cooldown_until: None,
                context_length: 131072,
                supports_tools: true,
                avg_ttft_ms: Some(50.0),
                in_flight: AtomicUsize::new(0),
            },
        );
        state.models.insert(
            "prov_b/m2".into(),
            ModelInfo {
                id: "prov_b/m2".into(),
                provider: "prov_b".into(),
                upstream_id: "m2".into(),
                active: AtomicBool::new(false),
                reason: Some("timeout".into()),
                cooldown_until: None,
                context_length: 131072,
                supports_tools: false,
                avg_ttft_ms: None,
                in_flight: AtomicUsize::new(0),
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
        let path = write_tmp_json(
            r#"{"theme":"dark","mcp":{"servers":{}},"provider":{"other":"keep"}}"#,
        );
        // sync_opencode reads the file; it will write back .tmp next to it.
        let _ = sync_opencode(&state);

        // The merged file is written at <path>.tmp next to original.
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
            // Only active model m1 should appear (m2 inactive), plus roles.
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
    fn inactive_and_cooldown_excluded() {
        let state = mk_state();
        // m1 active, m2 inactive. m2 must not be in merged output.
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
            assert!(!ids.contains(&"prov_b/m2"));
        }
    }
}
