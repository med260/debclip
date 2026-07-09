use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use log::{error, info, warn};

use crate::clipboard::{ClipboardBackend, ContentType};
use crate::db::ClipboardDB;

pub struct ClipboardMonitor {
    clipboard: Arc<dyn ClipboardBackend + Send + Sync>,
    db: Arc<Mutex<ClipboardDB>>,
    poll_interval: Duration,
    running: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl ClipboardMonitor {
    pub fn new(
        clipboard: Arc<dyn ClipboardBackend + Send + Sync>,
        db: Arc<Mutex<ClipboardDB>>,
        poll_interval_ms: u64,
    ) -> Self {
        Self {
            clipboard,
            db,
            poll_interval: Duration::from_millis(poll_interval_ms),
            running: Arc::new(AtomicBool::new(false)),
            thread: None,
        }
    }

    pub fn start(&mut self) {
        if self.running.load(Ordering::SeqCst) {
            warn!("Monitor already running");
            return;
        }

        self.running.store(true, Ordering::SeqCst);
        let running = self.running.clone();
        let clipboard = self.clipboard.clone();
        let db = self.db.clone();
        let interval = self.poll_interval;

        info!(
            "Clipboard monitor starting (poll interval: {}ms)",
            interval.as_millis()
        );

        self.thread = Some(thread::spawn(move || {
            let mut last_hash: Option<String> = None;
            let mut first_poll = true;

            // Initialize with current clipboard state
            match clipboard.content_hash() {
                Ok(hash) => last_hash = hash,
                Err(e) => warn!("Failed to get initial clipboard hash: {e}"),
            }

            while running.load(Ordering::SeqCst) {
                thread::sleep(interval);

                let current_hash = match clipboard.content_hash() {
                    Ok(Some(h)) => h,
                    Ok(None) => {
                        last_hash = None;
                        continue;
                    }
                    Err(e) => {
                        error!("Clipboard polling error: {e}");
                        continue;
                    }
                };

                // On first poll, always store (don't skip even if hash matches)
                if first_poll {
                    first_poll = false;
                } else if Some(&current_hash) == last_hash.as_ref() {
                    continue;
                }

                last_hash = Some(current_hash);

                // Content changed — fetch and store
                match clipboard.content_type() {
                    Ok(ContentType::Text) => match clipboard.get_text() {
                        Ok(text) => {
                            let bytes = text.into_bytes();
                            match db.lock() {
                                Ok(db_lock) => {
                                    if let Err(e) = db_lock.add_entry(&bytes, "text") {
                                        error!("Failed to store text: {e}");
                                    }
                                }
                                Err(e) => error!("DB mutex poisoned: {e}"),
                            }
                        }
                        Err(e) => error!("Failed to read clipboard text: {e}"),
                    },
                    Ok(ContentType::Image) => {
                        match clipboard.get_image() {
                            Ok(Some(img_data)) => match db.lock() {
                                Ok(db_lock) => {
                                    if let Err(e) = db_lock.add_entry(&img_data, "image") {
                                        error!("Failed to store image: {e}");
                                    }
                                }
                                Err(e) => error!("DB mutex poisoned: {e}"),
                            },
                            Ok(None) => {} // Image was removed by the time we read it
                            Err(e) => error!("Failed to read clipboard image: {e}"),
                        }
                    }
                    Ok(ContentType::Empty) => {}
                    Err(e) => error!("Failed to determine content type: {e}"),
                }
            }

            info!("Clipboard monitor stopped");
        }));
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
            info!("Monitor thread joined");
        }
    }
}

impl Default for ClipboardMonitor {
    fn default() -> Self {
        panic!("ClipboardMonitor requires explicit construction with clipboard and db");
    }
}
