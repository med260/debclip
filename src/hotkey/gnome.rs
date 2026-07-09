use std::process::Command;

use anyhow::{Context, Result};

pub fn register_gnome_hotkey() -> Result<(bool, String)> {
    if Command::new("which")
        .arg("gsettings")
        .output()
        .is_ok_and(|o| !o.status.success())
    {
        return Ok((
            false,
            "gsettings not found — cannot register GNOME hotkey".into(),
        ));
    }

    let binding = "<Super>v";
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/mosalah260".into());
    let cmd = format!("{home}/.local/bin/debclip show");

    // Schema for relocatable custom keybinding
    let schema = "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding";
    let base = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings";
    let debclip_path = format!("{base}/debclip/");
    let debclip_schema = format!("{schema}:{debclip_path}");

    // Get current custom keybindings list
    let existing = String::from_utf8_lossy(
        &Command::new("gsettings")
            .args([
                "get",
                "org.gnome.settings-daemon.plugins.media-keys",
                "custom-keybindings",
            ])
            .output()
            .context("failed to read current keybindings")?
            .stdout,
    )
    .trim()
    .to_string();

    // Scan all custom entries and clear any that conflict with our binding
    for entry in existing.matches("'/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/custom").filter_map(|m| {
        let rest = &m[1..m.len()-1];
        let num = rest.rsplit('/').nth(1)?.rsplit("custom").next()?;
        num.parse::<u32>().ok()
    }) {
        let entry_path = format!("{base}/custom{entry}/");
        let entry_schema = format!("{schema}:{entry_path}");
        let existing_binding = String::from_utf8_lossy(
            &Command::new("gsettings")
                .args(["get", &entry_schema, "binding"])
                .output()
                .context("failed to read entry binding")?
                .stdout,
        )
        .trim()
        .to_string();
        if existing_binding.trim_matches('\'') == binding {
            log::info!("Clearing conflicting keybinding custom{entry} (same binding {binding})");
            Command::new("gsettings")
                .args(["set", &entry_schema, "binding", "''"])
                .output()
                .with_context(|| format!("failed to clear custom{entry} binding"))?;
        }
    }

    // Always update name/command/binding values (in case they changed)
    for (key, value) in [
        ("name", "DebClip History"),
        ("command", &cmd),
        ("binding", binding),
    ] {
        Command::new("gsettings")
            .args(["set", &debclip_schema, key, value])
            .output()
            .with_context(|| format!("failed to set keybinding {key}"))?;
    }

    // Add to the custom-keybindings list only if not already present
    let already_registered = existing.contains(&debclip_path);
    if !already_registered {
        let new_list = if existing == "@as []" || existing == "[]" {
            format!("['{debclip_path}']")
        } else {
            let trimmed = existing
                .trim_start_matches('[')
                .trim_end_matches(']')
                .trim();
            if trimmed.is_empty() {
                format!("['{debclip_path}']")
            } else {
                format!("[{trimmed}, '{debclip_path}']")
            }
        };

        Command::new("gsettings")
            .args([
                "set",
                "org.gnome.settings-daemon.plugins.media-keys",
                "custom-keybindings",
                &new_list,
            ])
            .output()
            .context("failed to update custom-keybindings list")?;
    }

    Ok((
        true,
        format!("GNOME hotkey {binding} → {cmd} registered successfully"),
    ))
}
