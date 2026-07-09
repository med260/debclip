use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gtk4::prelude::*;
use gtk4::{
    self as gtk, gdk, glib, Application, CssProvider, PolicyType, ScrolledWindow, SearchEntry,
    Separator,
};

use crate::clipboard::ClipboardBackend;
use crate::db::ClipboardDB;

const WINDOW_WIDTH: i32 = 600;
const WINDOW_HEIGHT: i32 = 450;

pub struct ClipboardWindow {
    pub window: gtk::Window,
    db: Arc<Mutex<ClipboardDB>>,
    _clipboard: Arc<dyn ClipboardBackend + Send + Sync>,
    list_box: gtk::ListBox,
    items: Arc<Mutex<Vec<crate::db::models::ClipboardEntryPreview>>>,
}

impl ClipboardWindow {
    pub fn new(
        app: &Application,
        db: Arc<Mutex<ClipboardDB>>,
        clipboard: Arc<dyn ClipboardBackend + Send + Sync>,
    ) -> Self {
        let items: Arc<Mutex<Vec<crate::db::models::ClipboardEntryPreview>>> =
            Arc::new(Mutex::new(vec![]));
        let closed = Arc::new(AtomicBool::new(false));

        let window = gtk::Window::builder()
            .decorated(false)
            .default_width(WINDOW_WIDTH)
            .default_height(WINDOW_HEIGHT)
            .resizable(true)
            .title("DebClip")
            .build();
        window.set_application(Some(app));

        // Dark theme
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_application_prefer_dark_theme(true);
        }

        // CSS
        let css = CssProvider::new();
        css.load_from_data(
            "window { border-radius: 12px; background-color: #1e1e1e; border: 1px solid rgba(255,255,255,0.1); }
             .debclip-preview { font-size: 14px; }
             .debclip-search { font-size: 16px; border-radius: 8px; padding: 8px 12px; }
             row { padding: 6px 12px; border-radius: 8px; margin: 2px 8px; }
             row:hover { background-color: rgba(255,255,255,0.06); }
             row:selected { background-color: rgba(96,205,255,0.15); }
             .debclip-footer { font-size: 11px; color: rgba(255,255,255,0.35); }
             .debclip-footer:hover { color: rgba(96,205,255,0.7); }",
        );
        gtk::style_context_add_provider_for_display(
            &gdk::Display::default().expect("no display"),
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );

        // Widget hierarchy
        let outer_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        outer_box.set_margin_start(4);
        outer_box.set_margin_end(4);
        outer_box.set_margin_top(4);
        outer_box.set_margin_bottom(4);
        window.set_child(Some(&outer_box));

        // Search entry
        let search_entry = SearchEntry::builder()
            .placeholder_text("Search clipboard history...")
            .hexpand(true)
            .build();
        search_entry.add_css_class("debclip-search");

        let clear_all_btn = gtk::Button::with_label("Clear All");
        clear_all_btn.set_tooltip_text(Some("Clear all clipboard history"));

        let close_btn = gtk::Button::from_icon_name("window-close-symbolic");
        close_btn.set_tooltip_text(Some("Close (Esc)"));

        let header_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        header_box.set_hexpand(true);
        header_box.append(&search_entry);
        header_box.append(&clear_all_btn);
        header_box.append(&close_btn);
        outer_box.append(&header_box);
        outer_box.append(&Separator::new(gtk::Orientation::Horizontal));

        // List
        let scrolled = ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::Never)
            .vscrollbar_policy(PolicyType::Automatic)
            .vexpand(true)
            .build();
        let list_box = gtk::ListBox::builder()
            .activate_on_single_click(true)
            .build();
        scrolled.set_child(Some(&list_box));
        outer_box.append(&scrolled);

        // Footer
        outer_box.append(&Separator::new(gtk::Orientation::Horizontal));
        let footer_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        footer_box.set_halign(gtk::Align::Center);
        footer_box.set_margin_top(2);
        footer_box.set_margin_bottom(4);
        let footer_link = gtk::LinkButton::new("https://github.com/med260");
        footer_link.set_label("github.com/med260");
        footer_link.add_css_class("debclip-footer");
        footer_link.set_halign(gtk::Align::Center);
        footer_box.append(&footer_link);
        outer_box.append(&footer_box);

        let win = Self {
            window,
            db: db.clone(),
            _clipboard: clipboard,
            list_box: list_box.clone(),
            items: items.clone(),
        };

        // Load initial data
        win.rebuild_list();

        // ── Event controllers (GTK4 style) ──

        // Key events
        let win_keys = win.window.clone();
        let list_keys = list_box.clone();
        let search_keys = search_entry.clone();
        let key_db = db.clone();
        let key_items = items.clone();
        let key_list = list_box.clone();
        let key_ctrl = gtk::EventControllerKey::new();
        key_ctrl.connect_key_pressed(move |_, keyval, _code, state| {
            if state.is_empty() || state.contains(gdk::ModifierType::SHIFT_MASK) {
                if keyval == gdk::Key::Escape {
                    win_keys.close();
                    return glib::Propagation::Stop;
                }
                if keyval == gdk::Key::Return {
                    if list_keys.selected_row().is_some() {
                        log::info!("Paste selected row");
                    }
                    return glib::Propagation::Stop;
                }
                if keyval == gdk::Key::Down {
                    if let Some(current) = list_keys.selected_row() {
                        if let Some(next) = current.next_sibling() {
                            if let Some(row) = next.downcast_ref::<gtk::ListBoxRow>() {
                                list_keys.select_row(Some(row));
                            }
                        }
                    }
                    return glib::Propagation::Stop;
                }
                if keyval == gdk::Key::Up {
                    if let Some(current) = list_keys.selected_row() {
                        if let Some(prev) = current.prev_sibling() {
                            if let Some(row) = prev.downcast_ref::<gtk::ListBoxRow>() {
                                list_keys.select_row(Some(row));
                            }
                        }
                    }
                    return glib::Propagation::Stop;
                }
                if keyval == gdk::Key::Delete || keyval == gdk::Key::BackSpace {
                    if let Some(row) = list_keys.selected_row() {
                        let idx = row.index();
                        if idx >= 0 {
                            let id = key_items.lock().unwrap().get(idx as usize).map(|i| i.id);
                            if let Some(id) = id {
                                if let Ok(d) = key_db.lock() {
                                    let _ = d.delete_entry(id);
                                }
                                key_items.lock().unwrap().remove(idx as usize);
                                key_list.remove(&row);
                            }
                        }
                    }
                    return glib::Propagation::Stop;
                }
                if keyval == gdk::Key::slash {
                    search_keys.grab_focus();
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        });
        win.window.add_controller(key_ctrl);

        // Focus controller — close when window loses focus (click outside)
        let focus_win = win.window.clone();
        let focus_ctrl = gtk::EventControllerFocus::new();
        focus_ctrl.connect_leave(move |_| {
            focus_win.close();
        });
        win.window.add_controller(focus_ctrl);

        // Search changed
        let search_items = items.clone();
        let search_db = db.clone();
        let search_list = list_box.clone();
        search_entry.connect_search_changed(move |entry| {
            let text = entry.text().to_string();
            let history = match search_db.lock() {
                Ok(db_lock) => db_lock.get_history(&text).unwrap_or_default(),
                _ => vec![],
            };
            *search_items.lock().unwrap() = history.clone();

            // Clear list
            while let Some(child) = search_list.first_child() {
                search_list.remove(&child);
            }

            if history.is_empty() {
                let label = gtk::Label::new(Some(if text.is_empty() {
                    "No clipboard history yet.\nCopy something to get started!"
                } else {
                    "No results"
                }));
                label.set_opacity(0.6);
                label.set_margin_top(40);
                label.set_justify(gtk::Justification::Center);
                search_list.append(&label);
            } else {
                for item in &history {
                    let s_db = search_db.clone();
                    let s_items = search_items.clone();
                    let s_list = search_list.clone();
                    let item_id = item.id;
                    let on_delete: Arc<dyn Fn() + 'static> = Arc::new(move || {
                        if let Ok(d) = s_db.lock() {
                            let _ = d.delete_entry(item_id);
                        }
                        s_items.lock().unwrap().retain(|i| i.id != item_id);
                        if let Some(child) = s_list.first_child() {
                            // Find and remove the row for this item
                            let mut next = Some(child);
                            while let Some(c) = next {
                                if let Some(r) = c.downcast_ref::<gtk::ListBoxRow>() {
                                    if r.index() as usize >= s_items.lock().unwrap().len()
                                        || s_items.lock().unwrap().get(r.index() as usize).map(|i| i.id) == Some(item_id)
                                    {
                                        s_list.remove(&c);
                                        break;
                                    }
                                }
                                next = c.next_sibling();
                            }
                        }
                    });
                    let item_row = super::row::new(item.clone(), Some(on_delete));
                    search_list.append(&item_row);
                }
            }

            search_list.show();

            // Select first
            if let Some(first) = search_list.first_child() {
                if let Some(r) = first.downcast_ref::<gtk::ListBoxRow>() {
                    search_list.select_row(Some(r));
                }
            }
        });

        // Row activated
        let act_db = db.clone();
        let act_items = items.clone();
        let act_win = win.window.clone();
        list_box.connect_row_activated(move |_list, row| {
            let idx = row.index() as usize;
            let item_id = {
                let items = act_items.lock().unwrap();
                items.get(idx).map(|item| item.id)
            };

            if let Some(id) = item_id {
                if let Ok(db_lock) = act_db.lock() {
                    if let Ok(Some(entry)) = db_lock.get_entry(id) {
                        log::info!("Paste item {}", entry.id);

                        // Close window first so focus returns to previous app
                        act_win.close();

                        if entry.content_type == "text" {
                            if let Some(ref text) = entry.text_content {
                                let content = text.clone();
                                // Schedule paste after 100ms — WM needs time to refocus
                                glib::timeout_add_local(
                                    std::time::Duration::from_millis(100),
                                    move || {
                                        if let Err(e) = std::process::Command::new("xclip")
                                            .args(["-selection", "clipboard"])
                                            .stdin(std::process::Stdio::piped())
                                            .spawn()
                                            .and_then(|mut c| {
                                                use std::io::Write;
                                                if let Some(mut s) = c.stdin.take() {
                                                    let _ = s.write_all(content.as_bytes());
                                                }
                                                c.wait()
                                            })
                                        {
                                            log::error!("xclip failed: {e}");
                                        }
                                        if let Err(e) = std::process::Command::new("xdotool")
                                            .args(["key", "ctrl+v"])
                                            .output()
                                        {
                                            log::error!("xdotool failed: {e}");
                                        }
                                        glib::ControlFlow::Break
                                    },
                                );
                            }
                        }
                    }
                }
            }
        });

        // Clear All button
        let clear_db = db.clone();
        let clear_items = items.clone();
        let clear_list = list_box.clone();
        clear_all_btn.connect_clicked(move |_| {
            if let Ok(d) = clear_db.lock() {
                let _ = d.clear_all();
            }
            clear_items.lock().unwrap().clear();
            while let Some(child) = clear_list.first_child() {
                clear_list.remove(&child);
            }
            let label = gtk::Label::new(Some(
                "No clipboard history yet.\nCopy something to get started!",
            ));
            label.set_opacity(0.6);
            label.set_margin_top(40);
            label.set_justify(gtk::Justification::Center);
            clear_list.append(&label);
            clear_list.show();
        });

        // Close button
        let closed_btn = closed.clone();
        let win_btn = win.window.clone();
        close_btn.connect_clicked(move |_| {
            closed_btn.store(true, Ordering::SeqCst);
            win_btn.close();
        });

        // Position at cursor
        win.position_at_cursor();

        // Focus search
        search_entry.grab_focus();

        win
    }

    fn rebuild_list(&self) {
        let history = match self.db.lock() {
            Ok(db_lock) => db_lock.get_history("").unwrap_or_default(),
            _ => vec![],
        };
        *self.items.lock().unwrap() = history.clone();

        while let Some(child) = self.list_box.first_child() {
            self.list_box.remove(&child);
        }

        if history.is_empty() {
            let label = gtk::Label::new(Some(
                "No clipboard history yet.\nCopy something to get started!",
            ));
            label.set_opacity(0.6);
            label.set_margin_top(40);
            label.set_justify(gtk::Justification::Center);
            self.list_box.append(&label);
        } else {
            for item in &history {
                let db = self.db.clone();
                let items = self.items.clone();
                let list_box = self.list_box.clone();
                let item_id = item.id;
                let on_delete: Arc<dyn Fn() + 'static> = Arc::new(move || {
                    if let Ok(d) = db.lock() {
                        let _ = d.delete_entry(item_id);
                    }
                    items.lock().unwrap().retain(|i| i.id != item_id);
                    if let Some(child) = list_box.first_child() {
                        let mut next = Some(child);
                        while let Some(c) = next {
                            if let Some(r) = c.downcast_ref::<gtk::ListBoxRow>() {
                                if r.index() as usize >= items.lock().unwrap().len()
                                    || items.lock().unwrap().get(r.index() as usize).map(|i| i.id) == Some(item_id)
                                {
                                    list_box.remove(&c);
                                    break;
                                }
                            }
                            next = c.next_sibling();
                        }
                    }
                });
                let row = super::row::new(item.clone(), Some(on_delete));
                self.list_box.append(&row);
            }
        }

        self.list_box.show();

        if let Some(first) = self.list_box.first_child() {
            if let Some(r) = first.downcast_ref::<gtk::ListBoxRow>() {
                self.list_box.select_row(Some(r));
            }
        }
    }

    fn position_at_cursor(&self) {
        self.window.set_default_size(WINDOW_WIDTH, WINDOW_HEIGHT);
        self.window.present();
        glib::timeout_add_local(std::time::Duration::from_millis(50), || {
            let output = std::process::Command::new("xdotool")
                .args(["getmouselocation", "--shell"])
                .output();
            if let Ok(output) = output {
                let stdout = String::from_utf8_lossy(&output.stdout);
                let mut x = 0i32;
                let mut y = 0i32;
                for line in stdout.lines() {
                    if let Some(val) = line.strip_prefix("X=") {
                        x = val.trim().parse().unwrap_or(0);
                    } else if let Some(val) = line.strip_prefix("Y=") {
                        y = val.trim().parse().unwrap_or(0);
                    }
                }
                if let Err(e) = std::process::Command::new("xdotool")
                    .args([
                        "search",
                        "--name",
                        "DebClip",
                        "windowmove",
                        &x.to_string(),
                        &y.to_string(),
                    ])
                    .output()
                {
                    log::error!("xdotool position failed: {e}");
                }
            }
            glib::ControlFlow::Break
        });
    }

    pub fn present(&self) {
        self.window.present();
    }
}
