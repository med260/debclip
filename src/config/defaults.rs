use super::DebClipConfig;

pub fn default_config() -> DebClipConfig {
    DebClipConfig {
        version: "2.0.0".to_string(),
        max_history: 100,
        storage: super::StorageConfig {
            images_dir: dirs::data_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
                .join("debclip")
                .join("images")
                .to_string_lossy()
                .to_string(),
        },
        ui: super::UiConfig {
            max_preview_length: 80,
            window_width: 600,
            window_height: 450,
            paste_method: "inject_ctrl_v".to_string(),
        },
        hotkey: super::HotkeyConfig {
            binding: "<Super>v".to_string(),
            registered: false,
        },
        monitor: super::MonitorConfig {
            poll_interval_ms: 300,
        },
    }
}
