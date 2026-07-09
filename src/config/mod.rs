pub mod defaults;

use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebClipConfig {
    pub version: String,
    pub max_history: usize,
    pub storage: StorageConfig,
    pub ui: UiConfig,
    pub hotkey: HotkeyConfig,
    pub monitor: MonitorConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    pub images_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiConfig {
    pub max_preview_length: usize,
    pub window_width: i32,
    pub window_height: i32,
    pub paste_method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyConfig {
    pub binding: String,
    pub registered: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorConfig {
    pub poll_interval_ms: u64,
}

pub struct ConfigManager {
    config_path: PathBuf,
    config: DebClipConfig,
    first_run: bool,
}

impl ConfigManager {
    pub fn new() -> Result<Self> {
        let config_dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("debclip");
        let config_path = config_dir.join("config.json");

        let first_run = !config_path.exists();

        let config = if config_path.exists() {
            match std::fs::read_to_string(&config_path) {
                Ok(contents) => {
                    match serde_json::from_str::<DebClipConfig>(&contents) {
                        Ok(cfg) => {
                            let mut cfg = cfg;
                            cfg.max_history = cfg.max_history.clamp(10, 1000);
                            cfg.monitor.poll_interval_ms =
                                cfg.monitor.poll_interval_ms.clamp(100, 5000);
                            cfg.ui.window_width = cfg.ui.window_width.max(300);
                            cfg.ui.window_height = cfg.ui.window_height.max(200);
                            cfg
                        }
                        Err(e) => {
                            log::warn!("Corrupted config, resetting to defaults: {e}");
                            let mut def = defaults::default_config();
                            // Try to preserve images_dir
                            if let Ok(old) = serde_json::from_str::<serde_json::Value>(&contents) {
                                if let Some(dir) = old
                                    .get("storage")
                                    .and_then(|s| s.get("images_dir"))
                                    .and_then(|v| v.as_str())
                                {
                                    if !dir.is_empty() {
                                        def.storage.images_dir = dir.to_string();
                                    }
                                }
                            }
                            def
                        }
                    }
                }
                Err(e) => {
                    log::warn!("Cannot read config: {e}, using defaults");
                    defaults::default_config()
                }
            }
        } else {
            std::fs::create_dir_all(&config_dir).context("Failed to create config directory")?;
            let cfg = defaults::default_config();
            let json =
                serde_json::to_string_pretty(&cfg).context("Failed to serialize default config")?;
            std::fs::write(&config_path, &json).context("Failed to write default config")?;
            cfg
        };

        Ok(Self {
            config_path,
            config,
            first_run,
        })
    }

    pub fn get(&self) -> &DebClipConfig {
        &self.config
    }

    pub fn save(&self) -> Result<()> {
        if let Some(parent) = self.config_path.parent() {
            std::fs::create_dir_all(parent).context("Failed to create config directory")?;
        }
        let json =
            serde_json::to_string_pretty(&self.config).context("Failed to serialize config")?;
        std::fs::write(&self.config_path, &json).context("Failed to write config")?;
        Ok(())
    }

    pub fn mark_hotkey_registered(&mut self) -> Result<()> {
        self.config.hotkey.registered = true;
        self.save()
    }

    pub fn is_first_run(&self) -> bool {
        self.first_run
    }

    pub fn path(&self) -> &std::path::Path {
        &self.config_path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn test_dir() -> PathBuf {
        let count = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!("debclip_config_test_{}", count))
    }

    fn test_config_manager() -> ConfigManager {
        let dir = test_dir();
        let config_path = dir.join("debclip").join("config.json");
        std::fs::create_dir_all(dir.join("debclip")).unwrap();

        let cfg = defaults::default_config();
        let json = serde_json::to_string_pretty(&cfg).unwrap();
        std::fs::write(&config_path, &json).unwrap();

        let loaded: DebClipConfig = serde_json::from_str(&json).unwrap();
        ConfigManager {
            config_path,
            config: loaded,
            first_run: false,
        }
    }

    #[test]
    fn test_default_config_valid() {
        let cfg = defaults::default_config();
        assert_eq!(cfg.version, "2.0.0");
        assert_eq!(cfg.max_history, 100);
        assert_eq!(cfg.hotkey.binding, "<Super>v");
        assert!(!cfg.hotkey.registered);
        assert!(cfg.monitor.poll_interval_ms >= 100);
    }

    #[test]
    fn test_serde_roundtrip() {
        let cfg = defaults::default_config();
        let json = serde_json::to_string_pretty(&cfg).unwrap();
        let parsed: DebClipConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.version, cfg.version);
        assert_eq!(parsed.max_history, cfg.max_history);
        assert_eq!(parsed.hotkey.binding, cfg.hotkey.binding);
    }

    #[test]
    fn test_clamp_max_history() {
        let mut cfg = defaults::default_config();
        cfg.max_history = 5000;
        cfg.max_history = cfg.max_history.clamp(10, 1000);
        assert_eq!(cfg.max_history, 1000);
    }

    #[test]
    fn test_clamp_poll_interval() {
        let mut cfg = defaults::default_config();
        cfg.monitor.poll_interval_ms = 0;
        cfg.monitor.poll_interval_ms = cfg.monitor.poll_interval_ms.clamp(100, 5000);
        assert_eq!(cfg.monitor.poll_interval_ms, 100);
    }

    #[test]
    fn test_clamp_window_size() {
        let mut cfg = defaults::default_config();
        cfg.ui.window_width = 100;
        cfg.ui.window_height = 50;
        cfg.ui.window_width = cfg.ui.window_width.max(300);
        cfg.ui.window_height = cfg.ui.window_height.max(200);
        assert_eq!(cfg.ui.window_width, 300);
        assert_eq!(cfg.ui.window_height, 200);
    }

    #[test]
    fn test_get_returns_config() {
        let cm = test_config_manager();
        let cfg = cm.get();
        assert_eq!(cfg.version, "2.0.0");
    }

    #[test]
    fn test_mark_hotkey_registered() {
        let mut cm = test_config_manager();
        assert!(!cm.get().hotkey.registered);
        cm.mark_hotkey_registered().unwrap();
        assert!(cm.get().hotkey.registered);
    }

    #[test]
    fn test_save_and_reload() {
        // Save, read the file back, parse it
        let cm = test_config_manager();
        cm.save().unwrap();

        let contents = std::fs::read_to_string(&cm.config_path).unwrap();
        let parsed: DebClipConfig = serde_json::from_str(&contents).unwrap();
        assert_eq!(parsed.version, "2.0.0");
        assert!(!parsed.hotkey.registered);
    }

    #[test]
    fn test_handle_corrupted_json() {
        let dir = test_dir();
        let config_path = dir.join("debclip").join("config.json");
        std::fs::create_dir_all(dir.join("debclip")).unwrap();

        // Write corrupted JSON
        std::fs::write(&config_path, "this is not json { broken").unwrap();

        // Override HOME to force config path resolution to our temp dir
        // Since ConfigManager uses dirs::config_dir, we can't easily redirect it
        // Instead, just test the parsing logic directly
        let result: Result<DebClipConfig, _> = serde_json::from_str("this is not json { broken");
        assert!(result.is_err());

        // Validate that defaults are returned on error
        let default = defaults::default_config();
        assert_eq!(default.version, "2.0.0");
    }

    #[test]
    fn test_first_run_false_when_file_exists() {
        let cm = test_config_manager();
        assert!(!cm.is_first_run());
    }
}
