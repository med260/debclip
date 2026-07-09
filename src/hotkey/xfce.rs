use std::process::Command;

use anyhow::{Context, Result};

pub fn register_xfce_hotkey() -> Result<(bool, String)> {
    if Command::new("which")
        .arg("xfconf-query")
        .output()
        .map_or(true, |o| !o.status.success())
    {
        return Ok((
            false,
            "xfconf-query not found — cannot register Xfce hotkey".into(),
        ));
    }

    let channel = "xfce4-keyboard-shortcuts";
    let property = "/commands/custom/<Super>v";

    // Check if already registered
    let check = Command::new("xfconf-query")
        .args(["-c", channel, "-p", property])
        .output();
    if let Ok(output) = check {
        let val = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if val == "debclip --show" {
            return Ok((true, "Xfce hotkey already registered".into()));
        }
    }

    Command::new("xfconf-query")
        .args([
            "-c",
            channel,
            "-n",
            "-p",
            property,
            "-t",
            "string",
            "-s",
            "debclip --show",
        ])
        .output()
        .context("failed to register Xfce hotkey via xfconf-query")?;

    Ok((
        true,
        "Xfce hotkey Super+V → debclip --show registered successfully".into(),
    ))
}
