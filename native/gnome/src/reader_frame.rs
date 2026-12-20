//! Studio owns the shared right pane. Keep document commands and storage
//! in the active reader, independently of which widget renders the body.
use crate::workspace_ui::button as icon;
use gtk::{glib, prelude::*};

#[derive(Clone, Copy)]
pub enum Access {
    Workspace,
    /// External read-only copy. No chooser, editing or original-file actions.
    #[cfg(feature = "reader-sdk-check")]
    Snapshot,
}

pub struct Header {
    pub title: gtk::Label,
    pub path_label: gtk::Label,
    pub modes: [gtk::ToggleButton; 3],
    pub open: gtk::Button,
    pub query_button: gtk::Button,
    pub comment: gtk::Button,
    pub contents: gtk::Button,
    pub find: gtk::Button,
    pub reload: gtk::Button,
    pub save: gtk::Button,
    pub close: gtk::Button,
}

impl Header {
    pub fn append(widget: &gtk::Box, access: Access) -> Self {
        let header = crate::workspace_header::row();
        let title = crate::workspace_header::label();
        title.set_max_width_chars(15);
        let path_label = crate::workspace_header::path_label();
        let open = icon("document-open-symbolic", "Open Markdown");
        let workspace = matches!(access, Access::Workspace);
        if !workspace {
            let file = gtk::Image::from_icon_name("text-x-generic-symbolic");
            file.set_margin_start(6);
            file.set_margin_end(6);
            header.append(&file);
        } else {
            header.append(&open);
        }
        header.append(&crate::workspace_header::labels(&title, &path_label));
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 3);
        let modes = [
            gtk::ToggleButton::with_label("Preview"),
            gtk::ToggleButton::with_label("Source"),
            gtk::ToggleButton::with_label("Edit"),
        ];
        for (button, key) in modes
            .iter()
            .zip(["Preview", "markdown-mode\u{4}Source", "Edit"])
        {
            crate::i18n_ui::bind(button, "label", key);
        }
        let mode_group = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        mode_group.add_css_class("linked");
        modes[1].set_group(Some(&modes[0]));
        modes[2].set_group(Some(&modes[0]));
        modes[0].set_active(true);
        for mode in &modes {
            mode.set_valign(gtk::Align::Center);
            mode_group.append(mode);
        }
        mode_group.set_homogeneous(true);

        let query_button = icon("system-search-symbolic", "Query JSON with jq");
        query_button.set_visible(false);
        actions.append(&query_button);
        let comment = icon("insert-text-symbolic", "Comment on selected text");
        comment.set_widget_name("studio-reader-comment");
        comment.set_focus_on_click(false);
        actions.append(&comment);
        let contents = icon("view-list-symbolic", "Table of contents");
        let find = icon("system-search-symbolic", "Search document");
        let reload = icon("view-refresh-symbolic", "Reload saved document");
        let save = icon("document-save-symbolic", "Save current page (Ctrl+S)");
        let close = icon("window-close-symbolic", "Close document");
        for button in [&reload, &save] {
            actions.append(button);
        }
        header.append(&contents);
        header.append(&find);
        modes[2].set_visible(workspace);
        header.append(&crate::workspace_header::mode_selector(&mode_group));
        if workspace {
            header.append(&crate::workspace_header::actions(&actions));
        }
        header.append(&close);
        widget.append(&crate::workspace_header::finish(&header));
        widget.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        Self {
            title,
            path_label,
            modes,
            open,
            query_button,
            comment,
            contents,
            find,
            reload,
            save,
            close,
        }
    }
}

pub struct Footer {
    pub status: gtk::Label,
    pub previous: gtk::Button,
    pub next: gtk::Button,
}

impl Footer {
    pub fn append(widget: &gtk::Box) -> Self {
        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        footer.set_margin_top(6);
        footer.set_margin_bottom(6);
        footer.set_margin_start(12);
        footer.set_margin_end(12);
        let status = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        status.add_css_class("caption");
        let previous = icon("go-previous-symbolic", "Previous page");
        let next = icon("go-next-symbolic", "Next page");
        let status_slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        status_slot.set_hexpand(true);
        status_slot.append(&status);
        footer.append(&status_slot);
        footer.append(&previous);
        footer.append(&next);
        widget.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        widget.append(&footer);
        Self {
            status,
            previous,
            next,
        }
    }
}

pub fn bind_position(status: &gtk::Label, lines: usize, bytes: usize, line: usize, dirty: bool) {
    // Match Files at kB and above. The byte symbol also stays
    // correct when Studio's language differs from the OS locale.
    let size = if bytes < 1000 {
        format!("{} B", bytes)
    } else {
        glib::format_size(bytes as u64).to_string()
    };
    crate::i18n_ui::bind_summary(
        status,
        "label",
        "{lines} lines · {size} · Line {line}",
        &[
            ("lines", &lines.to_string()),
            ("size", &size),
            ("line", &line.to_string()),
        ],
        if dirty { &["Unsaved"] } else { &[] },
    );
}

pub struct FindBar {
    pub bar: adw::WrapBox,
    pub entry: gtk::SearchEntry,
    pub case: gtk::ToggleButton,
    pub previous: gtk::Button,
    pub next: gtk::Button,
    pub close: gtk::Button,
    pub count: gtk::Label,
}

/// WebKit reports u32::MAX when the match budget is exceeded.
pub fn bind_web_matches(label: &gtk::Label, count: u32, limit: u32) {
    crate::i18n_ui::bind_format(
        label,
        "label",
        match count {
            0 => "No matches found",
            1 => "1 match",
            _ => "{count} matches",
        },
        &[(
            "count",
            &if count == u32::MAX {
                format!("{limit}+")
            } else {
                count.to_string()
            },
        )],
    );
}

impl FindBar {
    pub fn new(placeholder: &str, limit: i32) -> Self {
        let bar = crate::adaptive::toolbar(6);
        bar.set_visible(false);
        bar.set_margin_start(12);
        bar.set_margin_end(12);
        bar.set_margin_top(6);
        bar.set_margin_bottom(6);
        let entry = gtk::SearchEntry::builder()
            .hexpand(true)
            .width_chars(10)
            .build();
        // Width stays adaptive; the query byte budget is enforced before dispatch.
        entry.set_max_width_chars(28);
        if let Some(text) = entry.delegate().and_downcast::<gtk::Text>() {
            text.set_max_length(limit);
        }
        crate::i18n_ui::bind(&entry, "placeholder-text", placeholder);
        crate::i18n_ui::accessible_label(&entry, placeholder);
        let case = gtk::ToggleButton::with_label("Aa");
        crate::i18n_ui::bind(&case, "tooltip-text", "Match case");
        crate::i18n_ui::accessible_label(&case, "Match case");
        let previous = icon("go-up-symbolic", "Previous match");
        let next = icon("go-down-symbolic", "Next match");
        let close = icon("window-close-symbolic", "Close search");
        for (widget, label) in [
            (&previous, "Previous match"),
            (&next, "Next match"),
            (&close, "Close search"),
        ] {
            crate::i18n_ui::bind(widget, "tooltip-text", label);
            crate::i18n_ui::accessible_label(widget, label);
        }
        previous.set_sensitive(false);
        next.set_sensitive(false);
        let count = gtk::Label::new(None);
        count.set_wrap(true);
        count.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        count.set_max_width_chars(24);
        count.add_css_class("caption");
        // Keep the query and its case modifier together. In a narrow pane
        // the navigation group can move below them without clipping counts.
        let input = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        input.append(&entry);
        input.append(&case);
        input.set_hexpand(true);
        let results = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        results.append(&previous);
        results.append(&next);
        results.append(&count);
        results.append(&close);
        bar.append(&input);
        bar.append(&results);
        Self {
            bar,
            entry,
            case,
            previous,
            next,
            close,
            count,
        }
    }
}

pub fn bind_back(button: &gtk::Button, file: &str) {
    button.set_icon_name("go-previous-symbolic");
    let vars = [("file", file)];
    crate::i18n_ui::bind_format(button, "tooltip-text", "Back to {file}", &vars);
    crate::i18n_ui::accessible_parts(
        button,
        vec![crate::i18n_ui::Part::message("Back to {file}", &vars)],
        "",
    );
}
