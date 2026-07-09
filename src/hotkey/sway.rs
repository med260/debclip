use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};

const BIND: &str = "bindsym $mod+v exec debclip --show";

pub fn register_sway_hotkey() -> Result<(bool, String)> {
    let config_path = {
        let home = dirs::home_dir().context("failed to find home directory")?;
        let xdg = std::env::var("XDG_CONFIG_HOME").unwrap_or_default();
        let base = if xdg.is_empty() {
            home.join(".config")
        } else {
            PathBuf::from(xdg)
        };
        base.join("sway").join("config")
    };

    // Create parent dir if needed
    if let Some(parent) = config_path.parent() {
        fs::create_dir_all(parent).context("failed to create sway config directory")?;
    }

    // Read existing config
    let existing = fs::read_to_string(&config_path).unwrap_or_default();

    // Check if already registered
    if existing.contains(BIND) {
        return Ok((true, "Sway hotkey already registered".into()));
    }

    // Append before any modes or at end
    let mut new_config = existing.trim_end().to_string();
    new_config.push('\n');
    new_config.push('\n');
    new_config.push_str("# DebClip clipboard history\n");
    new_config.push_str(BIND);
    new_config.push('\n');

    fs::write(&config_path, &new_config).context("failed to write sway config")?;

    Ok((
        true,
        "Sway hotkey Super+V → debclip --show registered in sway config (reload with Mod+Shift+C)"
            .into(),
    ))
}
