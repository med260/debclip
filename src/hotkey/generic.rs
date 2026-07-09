use std::fs;
use std::process::Command;

use anyhow::{Context, Result};

pub fn register_generic_hotkey() -> Result<(bool, String)> {
    // Check if xbindkeys is available
    let has_xbindkeys = Command::new("which")
        .arg("xbindkeys")
        .output()
        .is_ok_and(|o| o.status.success());

    let xbindkeysrc_path = dirs::home_dir()
        .context("failed to find home directory")?
        .join(".xbindkeysrc");

    let existing = fs::read_to_string(&xbindkeysrc_path).unwrap_or_default();

    // Use Ctrl+Alt+V for generic (avoiding conflicts with Super which is WM-managed)
    let bind_line = "\"debclip --show\"\n  Control+Alt+v\n";

    if existing.contains("debclip --show") {
        return Ok((true, "Generic hotkey already registered".into()));
    }

    let mut new_config = existing.trim_end().to_string();
    new_config.push('\n');
    new_config.push('\n');
    new_config.push_str("# DebClip clipboard history\n");
    new_config.push_str(bind_line);

    fs::write(&xbindkeysrc_path, &new_config).context("failed to write .xbindkeysrc")?;

    let mut msg =
        "Generic hotkey Ctrl+Alt+V → debclip --show registered in ~/.xbindkeysrc".to_string();

    if has_xbindkeys {
        // Kill existing xbindkeys and restart
        let _ = Command::new("pkill").arg("-x").arg("xbindkeys").output();
        std::thread::sleep(std::time::Duration::from_millis(300));
        match Command::new("xbindkeys").output() {
            Ok(_) => {
                msg.push_str(" (xbindkeys started)");
            }
            Err(e) => {
                msg.push_str(&format!(" (warning: failed to start xbindkeys: {e})"));
            }
        }
    } else {
        msg.push_str("\n  Install xbindkeys to activate: sudo apt install xbindkeys");
    }

    Ok((true, msg))
}
