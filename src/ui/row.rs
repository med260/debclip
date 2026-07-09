use std::sync::Arc;

use gtk4::prelude::*;
use gtk4::{self as gtk, Box as GtkBox, Button, Image, Label};

use crate::db::models::ClipboardEntryPreview;

pub fn new(
    item: ClipboardEntryPreview,
    on_delete: Option<Arc<dyn Fn() + 'static>>,
) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(true);
    row.set_focusable(true);

    let box_ = GtkBox::new(gtk::Orientation::Horizontal, 8);
    box_.set_margin_start(8);
    box_.set_margin_end(8);
    box_.set_margin_top(4);
    box_.set_margin_bottom(4);

    let icon = if item.content_type == "image" {
        Image::from_icon_name("image-x-generic-symbolic")
    } else {
        Image::from_icon_name("text-x-generic-symbolic")
    };
    icon.set_pixel_size(24);
    box_.append(&icon);

    let preview_box = GtkBox::new(gtk::Orientation::Vertical, 1);
    preview_box.set_hexpand(true);

    let preview_label = Label::new(Some(&item.preview));
    preview_label.set_xalign(0.0);
    preview_label.set_wrap(true);
    preview_label.set_max_width_chars(50);
    preview_label.add_css_class("debclip-preview");
    preview_box.append(&preview_label);

    if item.content_type == "image" {
        let subtitle = Label::new(Some("Image clipboard entry"));
        subtitle.set_xalign(0.0);
        subtitle.set_opacity(0.6);
        subtitle.add_css_class("dim-label");
        preview_box.append(&subtitle);
    }

    box_.append(&preview_box);

    let pin_icon = if item.pinned {
        "starred-symbolic"
    } else {
        "non-starred-symbolic"
    };
    let pin_button = Button::from_icon_name(pin_icon);
    pin_button.set_tooltip_text(Some(if item.pinned { "Unpin" } else { "Pin" }));

    let item_clone = item.clone();
    pin_button.connect_clicked(move |_btn| {
        log::info!("Toggle pin for item {}", item_clone.id);
    });

    box_.append(&pin_button);

    // Delete button
    let delete_btn = Button::from_icon_name("edit-delete-symbolic");
    delete_btn.set_tooltip_text(Some("Delete"));
    delete_btn.add_css_class("flat");
    if let Some(cb) = on_delete {
        delete_btn.connect_clicked(move |_| cb());
    }
    box_.append(&delete_btn);

    row.set_child(Some(&box_));
    row
}
