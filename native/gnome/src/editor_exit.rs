//! Discard on Quit is consent for this attempt only. A different editor
//! or a later shutdown check can still cancel the window close.
#[derive(Clone, Default)]
pub(crate) struct Attempt {
    pub source: Option<u64>,
    pub markdown: Option<u64>,
    pub terminals: Vec<u64>,
}

pub(crate) enum Decision {
    Saved,
    Discard,
}

pub(crate) type Continue = Box<dyn FnOnce(Decision)>;

use adw::prelude::*;

pub(crate) fn dialog(heading: &str, conflict: bool) -> adw::AlertDialog {
    let dialog = adw::AlertDialog::new(None, None);
    crate::i18n_ui::bind(&dialog, "heading", heading);
    let responses = if conflict {
        vec![("cancel", "Cancel"), ("overwrite", "Overwrite")]
    } else {
        vec![
            ("cancel", "Cancel"),
            ("discard", "Discard"),
            ("save", "Save"),
        ]
    };
    for (id, label) in responses {
        dialog.add_response(id, label);
        crate::i18n_ui::response(&dialog, id, label);
    }
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    dialog.set_response_appearance(
        if conflict { "overwrite" } else { "discard" },
        adw::ResponseAppearance::Destructive,
    );

    if !conflict {
        dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    }
    dialog
}

// A quit question can refer to a background editor. Identify both
// files, keeping path strings out of the translation catalog.
pub(crate) fn bind_body(
    dialog: &adw::AlertDialog,
    current: &str,
    next: Option<&std::path::Path>,
    conflict: bool,
) {
    use crate::i18n_ui::Part;
    let file = std::path::Path::new(current);
    let display = |path: &std::path::Path| {
        if next.is_some_and(|other| other.file_name() == file.file_name()) {
            path.to_string_lossy().into_owned()
        } else {
            path.file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned()
        }
    };
    let name = display(file);
    let mut body = vec![Part::message(
        if conflict {
            "Overwrite “{file}” on disk with your edited version?"
        } else {
            "“{file}” has unsaved changes."
        },
        &[("file", &name)],
    )];
    if let Some(next) = next {
        body.push(Part::message(
            "Continue to “{file}”.",
            &[("file", &display(next))],
        ));
    }
    crate::i18n_ui::bind_parts(dialog, "body", body, "\n");
}

#[cfg(debug_assertions)]
pub(crate) async fn click(dialog: &adw::AlertDialog, id: &str) -> Result<(), String> {
    fn button(widget: &gtk::Widget, label: &str) -> Option<gtk::Button> {
        if let Some(b) = widget.downcast_ref::<gtk::Button>() {
            if b.label().as_deref() == Some(label) {
                return Some(b.clone());
            }
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            child = current.next_sibling();
            if let Some(b) = button(&current, label) {
                return Some(b);
            }
        }
        None
    }
    if !dialog.has_response(id) || !dialog.is_response_enabled(id) {
        return Err(format!("Missing or disabled editor response {id}"));
    }
    let label = dialog.response_label(id);
    for _ in 0..300 {
        if dialog.is_mapped() {
            if let Some(b) = button(dialog.upcast_ref(), &label) {
                b.emit_clicked();
                return Ok(());
            }
        }
        gtk::glib::timeout_future(std::time::Duration::from_millis(10)).await;
    }
    Err(format!("Editor response {id} did not appear"))
}
