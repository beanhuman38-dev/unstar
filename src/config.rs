use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

fn default_port() -> u16 {
    8080
}

fn default_sync_interval() -> u64 {
    30
}

fn default_true() -> bool {
    true
}

fn default_min_context() -> u32 {
    32768
}

fn default_ttft() -> u64 {
    5000
}

fn default_probe_concurrency() -> usize {
    4
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_sync_interval")]
    pub sync_interval_mins: u64,
    #[serde(default = "default_true")]
    pub sync_opencode: bool,
    #[serde(default)]
    pub constraints: Constraints,
    #[serde(default)]
    pub providers: HashMap<String, ProviderConfig>,
    #[serde(default)]
    pub roles: HashMap<String, RoleConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            port: default_port(),
            sync_interval_mins: default_sync_interval(),
            sync_opencode: default_true(),
            constraints: Constraints::default(),
            providers: HashMap::new(),
            roles: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Constraints {
    #[serde(default = "default_true")]
    pub strict_free_only: bool,
    #[serde(default = "default_true")]
    pub require_tools: bool,
    #[serde(default = "default_min_context")]
    pub min_context: u32,
    #[serde(default = "default_ttft")]
    pub default_ttft_timeout_ms: u64,
    #[serde(default = "default_probe_concurrency")]
    pub probe_concurrency: usize,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ProviderConfig {
    pub base_url: String,
    #[serde(default)]
    pub keys: Vec<String>,
    /// User-friendly nickname/label (e.g. "My OpenRouter", "Work NVIDIA").
    #[serde(default)]
    pub nickname: Option<String>,
    /// Tags/groups for organizing keys (e.g. "personal", "work").
    #[serde(default)]
    pub tags: Vec<String>,
    pub rpm: Option<u32>,
    pub rpd: Option<u32>,
    pub free_suffix: Option<String>,
    /// Is this a temporary sandbox URL (Colab/ngrok tunnel) that should auto-clean?
    #[serde(default)]
    pub ephemeral: bool,
    /// Unix timestamp when this provider expires (ephemeral only).
    pub expires_at: Option<i64>,
    /// Per-provider TTFT timeout override in ms.
    pub ttft_timeout_ms: Option<u64>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Unix timestamp of last successful probe (passive piggybacking).
    #[serde(default)]
    pub last_verified: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct RoleConfig {
    #[serde(default)]
    pub min_context: u32,
    #[serde(default)]
    pub preferred_providers: Vec<String>,
    pub require_reasoning: Option<bool>,
}

impl AppConfig {
    pub fn load(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(path)?;
        let config: AppConfig = toml::from_str(&content)?;
        Ok(config)
    }

    /// Load config from `path`. If missing, copy `config.example.toml` (next to
    /// the binary or cwd) into place, print setup instructions, and fall back
    /// to defaults so the binary still starts.
    pub fn ensure_and_load(path: &Path) -> Self {
        let candidates = [path, Path::new("config.toml")];
        let found = candidates.iter().find(|p| p.exists());

        let config_path = match found {
            Some(p) => p.to_path_buf(),
            None => {
                let target = path.to_path_buf();
                if let Some(parent) = target.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let example = Path::new("config.example.toml");
                if example.exists() {
                    if let Err(e) = std::fs::copy(example, &target) {
                        eprintln!("warn: could not copy config.example.toml: {e}");
                    } else {
                        println!(
                            "created {:?} from config.example.toml — paste your free API keys and restart",
                            target
                        );
                    }
                } else {
                    println!("no config.toml found; running with defaults");
                }
                target
            }
        };

        AppConfig::load(&config_path).unwrap_or_default()
    }
}
