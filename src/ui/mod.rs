pub mod row;
pub mod window;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gtk4::prelude::*;
use gtk4::Application;

use crate::clipboard;
use crate::config::ConfigManager;
use crate::db::ClipboardDB;

const APP_ID: &str = "com.debclip.debclip";

pub fn run_ui() {
    let app = Application::builder().application_id(APP_ID).build();
    let has_hold = Arc::new(AtomicBool::new(false));

    app.connect_activate(move |app| {
        // Single-window: if a window is already open, just focus it
        if let Some(existing) = app.windows().first() {
            existing.present();
            return;
        }

        let config = match ConfigManager::new() {
            Ok(c) => c,
            Err(e) => {
                log::error!("Failed to load config: {e}");
                return;
            }
        };

        let db = match ClipboardDB::new(config.get().max_history) {
            Ok(d) => Arc::new(std::sync::Mutex::new(d)),
            Err(e) => {
                log::error!("Failed to open database: {e}");
                return;
            }
        };

        let clipboard: Box<dyn clipboard::ClipboardBackend + Send + Sync> =
            match clipboard::detect_backend() {
                Ok(c) => c,
                Err(e) => {
                    log::error!("Failed to detect clipboard: {e}");
                    return;
                }
            };
        let clipboard = Arc::from(clipboard);

        let win = window::ClipboardWindow::new(app, db, clipboard);
        win.present();
        // Keep the application alive while the window is shown
        if !has_hold.load(Ordering::SeqCst) {
            std::mem::forget(app.hold());
            has_hold.store(true, Ordering::SeqCst);
        }
    });

    app.run_with_args(&[] as &[&str]);
}
