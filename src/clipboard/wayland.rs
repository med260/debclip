use std::time::Duration;

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};

use super::{ClipboardBackend, ContentType};

const TIMEOUT_SECS: u64 = 2;

pub struct WaylandClipboard;

impl WaylandClipboard {
    pub fn new() -> Result<Self> {
        if std::process::Command::new("wl-paste")
            .arg("--version")
            .output()
            .is_err()
        {
            anyhow::bail!(
                "wl-paste not found. Install wl-clipboard: sudo apt install wl-clipboard"
            );
        }
        if std::process::Command::new("wl-copy")
            .arg("--help")
            .output()
            .is_err()
        {
            anyhow::bail!("wl-copy not found. Install wl-clipboard: sudo apt install wl-clipboard");
        }
        Ok(Self)
    }

    fn run_cmd_with_timeout(
        cmd: &mut std::process::Command,
        timeout_secs: u64,
    ) -> Result<std::process::Output> {
        let mut child = cmd
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .context("Failed to spawn process")?;

        let start = std::time::Instant::now();
        loop {
            if start.elapsed() > Duration::from_secs(timeout_secs) {
                let _ = child.kill();
                let _ = child.wait();
                anyhow::bail!("Process timed out after {timeout_secs}s");
            }

            match child.try_wait() {
                Ok(Some(_status)) => {
                    let output = child.wait_with_output()?;
                    if !output.status.success() {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        anyhow::bail!("Process failed: {stderr}");
                    }
                    return Ok(output);
                }
                Ok(None) => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => {
                    anyhow::bail!("Process error: {e}");
                }
            }
        }
    }

    fn list_types(&self) -> Result<Vec<String>> {
        let mut cmd = std::process::Command::new("wl-paste");
        cmd.arg("--list-types");
        let output = Self::run_cmd_with_timeout(&mut cmd, TIMEOUT_SECS)?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(stdout
            .lines()
            .map(|l| l.trim().to_lowercase())
            .filter(|l| !l.is_empty())
            .collect())
    }
}

impl ClipboardBackend for WaylandClipboard {
    fn get_text(&self) -> Result<String> {
        let mut cmd = std::process::Command::new("wl-paste");
        cmd.arg("--no-newline");
        let output = Self::run_cmd_with_timeout(&mut cmd, TIMEOUT_SECS)?;
        let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(s)
    }

    fn get_image(&self) -> Result<Option<Vec<u8>>> {
        let types = self.list_types()?;
        let has_image = types.iter().any(|t| t.contains("image/png"));
        if !has_image {
            return Ok(None);
        }

        let output =
            Self::run_cmd_with_timeout(&mut std::process::Command::new("wl-paste"), TIMEOUT_SECS)?;
        let data = output.stdout;
        if data.is_empty() {
            return Ok(None);
        }
        Ok(Some(data))
    }

    fn set_text(&self, text: &str) -> Result<()> {
        let mut child = std::process::Command::new("wl-copy")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .context("Failed to spawn wl-copy")?;

        use std::io::Write;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(text.as_bytes())?;
        }
        child.wait()?;
        Ok(())
    }

    fn set_image(&self, data: &[u8]) -> Result<()> {
        let mut child = std::process::Command::new("wl-copy")
            .arg("--type")
            .arg("image/png")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .context("Failed to spawn wl-copy")?;

        use std::io::Write;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(data)?;
        }
        child.wait()?;
        Ok(())
    }

    fn content_type(&self) -> Result<ContentType> {
        let types = self.list_types()?;
        if types.is_empty() {
            return Ok(ContentType::Empty);
        }

        if types.iter().any(|t| t.contains("image/")) {
            return Ok(ContentType::Image);
        }

        if types.iter().any(|t| t.contains("text/")) {
            return Ok(ContentType::Text);
        }

        Ok(ContentType::Empty)
    }

    fn content_hash(&self) -> Result<Option<String>> {
        let ct = self.content_type()?;
        let bytes = match ct {
            ContentType::Text => self.get_text()?.into_bytes(),
            ContentType::Image => match self.get_image()? {
                Some(d) => d,
                None => return Ok(None),
            },
            ContentType::Empty => return Ok(None),
        };
        let hash = Sha256::digest(&bytes);
        Ok(Some(hex::encode(hash)))
    }
}
