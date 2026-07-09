use std::fs;
use std::process::Command;

use anyhow::{Context, Result};

pub fn register_kde_hotkey() -> Result<(bool, String)> {
    let config_dir = dirs::config_dir()
        .context("failed to find config directory")?
        .join("khotkeysrc");
    let path = config_dir;

    // Read existing file or start fresh
    let existing = fs::read_to_string(&path).unwrap_or_default();

    // Check if already registered
    if existing.contains("debclip") {
        return Ok((true, "KDE hotkey already registered".into()));
    }

    // Find the next available data index
    let data_count = existing.matches("[Data_").count();
    let data_idx = data_count + 1;

    // Find the next available trigger index
    let trigger_count = existing.matches("[Trigger_").count();
    let trigger_idx = trigger_count + 1;

    let entry = format!(
        r#"
[Data_{data_idx}]
Comment=DebClip History
Enabled=true
Name=DebClip History
Type=simple_action

[Data_{data_idx}Actions]
Action_0_type=command_url
Action_0_command=debclip --show
Action_0_remote=0
Action_0_window_title=

[Data_{data_idx}Conditions]
Comment=

[Data_{data_idx}Triggers]
Trigger_0_key=Super+V
Trigger_0_modifiers=0
Trigger_0_type=simple_action

[Trigger_{trigger_idx}]
Comment=DebClip History
DataIdx={data_idx}
Enabled=true
Name=DebClip History
Type=simple_action
"#
    );

    fs::write(&path, format!("{existing}{entry}")).context("failed to write khotkeysrc")?;

    // Restart khotkeys
    let _ = Command::new("kquitapp5").arg("khotkeys").output();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let _ = Command::new("kstart5").arg("khotkeys").output();

    Ok((
        true,
        "KDE hotkey Super+V → debclip --show registered successfully (khotkeys restarted)".into(),
    ))
}
