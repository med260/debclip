use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};

const BIND: &str = "bindsym $mod+v exec debclip --show";

pub fn register_i3_hotkey() -> Result<(bool, String)> {
    let config_path = {
        let home = dirs::home_dir().context("failed to find home directory")?;
        let base = std::env::var("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| home.join(".config"));
        std::env::var("I3_CONFIG")
            .map(PathBuf::from)
            .unwrap_or_else(|_| base.join("i3").join("config"))
    };

    // Create parent dir if needed
    if let Some(parent) = config_path.parent() {
        fs::create_dir_all(parent).context("failed to create i3 config directory")?;
    }

    // Read existing config
    let existing = fs::read_to_string(&config_path).unwrap_or_default();

    // Check if already registered
    if existing.contains(BIND) {
        return Ok((true, "i3 hotkey already registered".into()));
    }

    // Append at end
    let mut new_config = existing.trim_end().to_string();
    new_config.push('\n');
    new_config.push('\n');
    new_config.push_str("# DebClip clipboard history\n");
    new_config.push_str(BIND);
    new_config.push('\n');

    fs::write(&config_path, &new_config).context("failed to write i3 config")?;

    Ok((
        true,
        "i3 hotkey Super+V → debclip --show registered in i3 config (reload with Mod+Shift+C)"
            .into(),
    ))
}
