pub mod monitor;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use log::info;

use crate::clipboard::{self, ClipboardBackend};
use crate::config::ConfigManager;
use crate::daemon::monitor::ClipboardMonitor;
use crate::db::ClipboardDB;

pub struct ClipboardDaemon {
    config: ConfigManager,
    clipboard: Option<Box<dyn ClipboardBackend + Send + Sync>>,
    db: Arc<Mutex<ClipboardDB>>,
    monitor: Option<ClipboardMonitor>,
    running: Arc<AtomicBool>,
}

impl ClipboardDaemon {
    pub fn new() -> Result<Self> {
        let config = ConfigManager::new().context("Failed to load config")?;
        let clipboard =
            clipboard::detect_backend().context("Failed to detect clipboard backend")?;

        info!(
            "Using {} clipboard backend",
            if std::env::var("XDG_SESSION_TYPE").unwrap_or_default() == "wayland" {
                "Wayland"
            } else {
                "X11"
            }
        );

        let db =
            ClipboardDB::new(config.get().max_history).context("Failed to initialize database")?;
        let db = Arc::new(Mutex::new(db));

        Ok(Self {
            config,
            clipboard: Some(clipboard),
            db,
            monitor: None,
            running: Arc::new(AtomicBool::new(true)),
        })
    }

    fn pid_path() -> PathBuf {
        dirs::runtime_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("debclip.pid")
    }

    fn write_pid() -> Result<()> {
        let path = Self::pid_path();
        fs::write(&path, format!("{}", std::process::id()))
            .with_context(|| format!("Failed to write PID file: {}", path.display()))
    }

    fn remove_pid() {
        let path = Self::pid_path();
        let _ = fs::remove_file(&path);
    }

    pub fn run(&mut self) -> Result<()> {
        Self::write_pid()?;
        info!("DebClip daemon starting... (pid {})", std::process::id());
        info!("Max history: {}", self.config.get().max_history);
        info!(
            "Poll interval: {}ms",
            self.config.get().monitor.poll_interval_ms
        );

        // Start the clipboard monitor
        let clipboard = self
            .clipboard
            .take()
            .expect("clipboard already consumed — run() called twice");
        let poll_ms = self.config.get().monitor.poll_interval_ms;
        let mut monitor = ClipboardMonitor::new(Arc::from(clipboard), self.db.clone(), poll_ms);
        monitor.start();
        self.monitor = Some(monitor);

        // Notify systemd that we're ready (if running under systemd)
        match sd_notify::notify(false, &[sd_notify::NotifyState::Ready]) {
            Ok(_) => info!("systemd readiness notification sent"),
            Err(e) => info!("Not running under systemd (sd_notify: {e})"),
        }

        // Set up signal handlers
        let running = self.running.clone();
        let mut signals = signal_hook::iterator::Signals::new([
            signal_hook::consts::SIGTERM,
            signal_hook::consts::SIGINT,
        ])
        .context("Failed to register signal handlers")?;

        std::thread::spawn(move || {
            if let Some(sig) = signals.forever().next() {
                info!("Received signal {sig}, shutting down...");
                running.store(false, Ordering::SeqCst);
            }
        });

        // Main loop — wait for shutdown signal
        info!("Daemon running. Waiting for signals...");
        while self.running.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(500));
        }

        // ── Clean shutdown ──
        if let Some(ref mut monitor) = self.monitor {
            monitor.stop();
        }
        if let Ok(db_lock) = self.db.lock() {
            db_lock.close();
        }
        Self::remove_pid();
        info!("DebClip daemon stopped.");
        Ok(())
    }
}
