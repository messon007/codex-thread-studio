//! Keep a rejected deletion local to its dialog. The lookup cannot mutate sessions.
use super::*;
use crate::language::tr;

#[derive(Default)]
pub(super) struct Lookup {
    serial: Cell<u64>,
    rows: glib::WeakRef<gtk::Box>,
}

fn copy_row(text: &str, action: &'static str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let label = gtk::Label::builder()
        .xalign(0.0)
        .hexpand(true)
        .selectable(true)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .max_width_chars(50)
        .build();
    crate::i18n_ui::literal(&label, "label", text);
    let copy = gtk::Button::builder()
        .icon_name("edit-copy-symbolic")
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .build()
        .ui_text("tooltip-text", action);
    crate::i18n_ui::accessible_label(&copy, action);
    copy.connect_clicked({
        let value = text.to_owned();
        move |button| {
            button.clipboard().set_text(&value);
            button.set_icon_name("object-select-symbolic");
            let weak = button.downgrade();
            glib::timeout_add_local_once(Duration::from_secs(2), move || {
                if let Some(b) = weak.upgrade() {
                    b.set_icon_name("edit-copy-symbolic");
                }
            });
        }
    });
    row.append(&label);
    row.append(&copy);
    row
}

fn caption(text: &'static str) -> gtk::Label {
    gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .max_width_chars(50)
        .css_classes(["caption"])
        .build()
        .ui_text("label", text)
}

impl Ui {
    pub(super) fn delete_failed(&self, thread: &str, message: &str) {
        let state = self.state.borrow();
        let backend = state.backend.clone();
        let codex = state
            .backends
            .iter()
            .any(|b| b.id == backend && b.kind == "codex");
        drop(state);
        let dialog = adw::AlertDialog::builder()
            .heading(tr("Could not delete session"))
            .build();
        dialog.add_response("close", &tr("Close"));
        dialog.set_close_response("close");
        dialog.set_default_response(Some("close"));
        let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let error_row = copy_row(message, "Copy error");
        // Initial focus belongs to an action. Keep selectable error text
        // unhighlighted until the user chooses to select it.
        body.append(&error_row);
        body.append(&caption("Session ID"));
        body.append(&copy_row(thread, "Copy session ID"));
        let rows = gtk::Box::new(gtk::Orientation::Vertical, 6);
        body.append(&rows);
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_width(true)
            .max_content_width(450)
            .propagate_natural_height(true)
            .max_content_height(340)
            .child(&body)
            .build();
        dialog.set_extra_child(Some(&scroll));
        dialog.set_focus(error_row.last_child().as_ref());
        let lookup = &self.delete_lookup;
        lookup.rows.set(Some(&rows));
        let serial = lookup.serial.get() + 1;
        lookup.serial.set(serial);
        let lower = message.to_ascii_lowercase();
        if codex
            && [
                "forked history",
                "dependent fork",
                "forked thread",
                "forked session",
                "saved side chat",
                "attached thread",
            ]
            .iter()
            .any(|pattern| lower.contains(pattern))
        {
            rows.append(&caption("Looking for dependent sessions…"));
            let encode = |s: &str| {
                percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC)
                    .to_string()
            };
            let tag = format!("delete-dependencies-{serial}");
            if self
                .sender
                .try_send(Command::Http {
                    tag: tag.clone(),
                    method: reqwest::Method::GET,
                    path: format!(
                        "/studio/session-dependencies/{}/{}",
                        encode(&backend),
                        encode(thread)
                    ),
                    body: None,
                    document: None,
                })
                .is_err()
            {
                self.show_dependencies(&tag, &Value::Null);
            }
        }
        dialog.present(Some(&self.window));
    }

    pub(super) fn show_dependencies(&self, tag: &str, report: &Value) {
        let lookup = &self.delete_lookup;
        if tag != format!("delete-dependencies-{}", lookup.serial.get()) {
            return;
        }
        let Some(rows) = lookup.rows.upgrade() else {
            return;
        };
        while let Some(child) = rows.first_child() {
            rows.remove(&child);
        }
        let ids = report["ids"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        rows.append(&caption(if ids.is_empty() {
            "Codex reported a dependency but Studio could not identify it."
        } else if report["partial"] != false {
            "Related sessions · Verify these links before deleting anything."
        } else {
            "Dependent sessions · Listed deepest first"
        }));
        for id in ids.iter().filter_map(Value::as_str) {
            rows.append(&copy_row(id, "Copy session ID"));
        }
    }
}
