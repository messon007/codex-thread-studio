//! Visible primary navigation; archived and pinned-only views stay secondary.
use crate::session_list::Counts;
use gtk::{prelude::*, Orientation};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

type Changed = Rc<dyn Fn(&Scope)>;
pub struct Scope {
    pub widget: gtk::Box,
    pub menu: gtk::MenuButton,
    pub archive_header: gtk::Box,
    pub archive_footer: adw::Clamp,
    pub archive_empty: adw::StatusPage,
    pub missing_cli: adw::StatusPage,
    pub archive_status: gtk::Label,
    pub retry: gtk::Button,
    previous_scope: Cell<u32>,
    other_query: RefCell<String>,
    pub providers: gtk::Box,
    buttons: Vec<(u32, gtk::ToggleButton)>,
    counts: Vec<gtk::Label>,
    secondary: gtk::Label,
    selected: Cell<u32>,
    changed: RefCell<Option<Changed>>,
}
impl Scope {
    pub fn new() -> Rc<Self> {
        let widget = gtk::Box::new(Orientation::Vertical, 4);
        let primary = gtk::Box::new(Orientation::Horizontal, 3);
        primary.add_css_class("studio-session-scopes");
        let mut buttons = Vec::new();
        let mut counts = Vec::new();
        for (index, name) in [(0, "All"), (3, "Active"), (4, "Attention")] {
            let button = gtk::ToggleButton::builder().hexpand(true).build();
            button.add_css_class("flat");
            crate::i18n_ui::accessible_label(&button, name);
            let content = gtk::Box::new(Orientation::Horizontal, 4);
            content.set_halign(gtk::Align::Center);
            let label = gtk::Label::new(None);
            crate::i18n_ui::bind(&label, "label", name);
            let count = gtk::Label::new(Some("0"));
            count.add_css_class("dim-label");
            content.append(&label);
            content.append(&count);
            button.set_child(Some(&content));
            primary.append(&button);
            counts.push(count);
            buttons.push((index, button));
        }
        widget.append(&primary);
        let secondary = gtk::Label::builder().xalign(0.).visible(false).build();
        secondary.add_css_class("caption");
        secondary.add_css_class("dim-label");
        widget.append(&secondary);
        let menu = gtk::MenuButton::builder()
            .icon_name("view-more-symbolic")
            .build();
        menu.add_css_class("flat");
        crate::i18n_ui::bind(&menu, "tooltip-text", "Session views");
        crate::i18n_ui::accessible_label(&menu, "Session views");
        let popup = gtk::Popover::new();
        let options = gtk::Box::new(Orientation::Vertical, 2);
        for (index, name) in [(1, "Pinned sessions"), (2, "Archived sessions")] {
            let button = gtk::ToggleButton::new();
            button.add_css_class("flat");
            crate::i18n_ui::bind(&button, "label", name);
            options.append(&button);
            buttons.push((index, button));
        }
        let providers = gtk::Box::new(Orientation::Vertical, 2);
        options.append(&providers);
        popup.set_child(Some(&options));
        menu.set_popover(Some(&popup));
        let archive_header = gtk::Box::new(Orientation::Horizontal, 6);
        let back = gtk::Button::builder().css_classes(["flat"]).build();
        let caption = adw::ButtonContent::builder()
            .icon_name("go-previous-symbolic")
            .build();
        crate::i18n_ui::bind(&caption, "label", "Back to sessions");
        crate::i18n_ui::accessible_label(&back, "Back to sessions");
        back.set_child(Some(&caption));
        archive_header.append(&back);
        let archived = gtk::Label::builder()
            .hexpand(true)
            .xalign(1.)
            .css_classes(["caption", "dim-label"])
            .build();
        crate::i18n_ui::bind(&archived, "label", "Archived");
        archive_header.append(&archived);
        let archive_empty = adw::StatusPage::builder()
            .icon_name("document-open-recent-symbolic")
            .vexpand(true)
            .visible(false)
            .css_classes(["compact"])
            .build();
        crate::i18n_ui::bind(&archive_empty, "title", "Read-only history");
        crate::i18n_ui::bind(
            &archive_empty,
            "description",
            "Select an archived session to read it here.",
        );
        let reconnect = gtk::Button::builder()
            .action_name("win.reconnect")
            .halign(gtk::Align::Center)
            .css_classes(["pill"])
            .build();
        crate::i18n_ui::bind(&reconnect, "label", "Reconnect");
        let missing_cli = adw::StatusPage::builder()
            .icon_name("utilities-terminal-symbolic")
            .vexpand(true)
            .visible(false)
            .css_classes(["compact"])
            .child(&reconnect)
            .build();
        crate::i18n_ui::bind(
            &missing_cli,
            "description",
            "Install the CLI or check its path, then reconnect. You can still open local files.",
        );
        let archive_status = gtk::Label::builder()
            .wrap(true)
            .justify(gtk::Justification::Center)
            .margin_top(12)
            .visible(false)
            .css_classes(["dim-label"])
            .build();
        let retry = gtk::Button::builder()
            .halign(gtk::Align::Center)
            .visible(false)
            .build();
        crate::i18n_ui::bind(&retry, "label", "Retry");
        let footer = gtk::Box::builder()
            .spacing(12)
            .margin_top(12)
            .margin_bottom(12)
            .build();
        let description = gtk::Box::new(Orientation::Vertical, 3);
        description.set_hexpand(true);
        for (text, class) in [
            ("This session is archived", "heading"),
            ("Restore it to continue the conversation.", "dim-label"),
        ] {
            let line = gtk::Label::builder().wrap(true).xalign(0.).build();
            line.add_css_class(class);
            crate::i18n_ui::bind(&line, "label", text);
            description.append(&line);
        }
        footer.append(&description);
        let restore = gtk::Button::builder()
            .action_name("win.restore-session")
            .valign(gtk::Align::Center)
            .css_classes(["suggested-action"])
            .build();
        crate::i18n_ui::bind(&restore, "label", "Restore session");
        footer.append(&restore);
        let archive_footer = crate::appearance_ui::reading_clamp(&footer);
        archive_footer.set_visible(false);
        let scope = Rc::new(Self {
            archive_header,
            archive_status,
            archive_footer,
            archive_empty,
            missing_cli,
            retry,
            previous_scope: Cell::new(0),
            other_query: RefCell::default(),
            widget,
            menu,
            providers,
            buttons,
            counts,
            secondary,
            selected: Cell::new(0),
            changed: RefCell::default(),
        });
        let weak = Rc::downgrade(&scope);
        back.connect_clicked(move |_| {
            if let Some(scope) = weak.upgrade() {
                scope.set_selected(scope.previous_scope.get());
            }
        });
        for (index, button) in &scope.buttons {
            let index = *index;
            let weak = Rc::downgrade(&scope);
            button.connect_clicked(move |_| {
                if let Some(scope) = weak.upgrade() {
                    scope.set_selected(index);
                    if matches!(index, 1 | 2) {
                        scope.menu.popdown();
                    }
                }
            });
        }
        scope.sync();
        scope
    }
    pub fn selected(&self) -> u32 {
        self.selected.get()
    }
    pub fn cancel_archive_switch(&self) {
        self.selected.set(if self.selected() == 2 {
            self.previous_scope.get()
        } else {
            2
        });
        self.sync();
    }
    pub fn set_selected(&self, selected: u32) {
        if selected > 4 {
            return;
        }
        let previous = self.selected.replace(selected);
        if selected == 2 && previous != 2 {
            self.previous_scope.set(previous);
        }
        self.sync();
        if previous != selected {
            if let Some(changed) = self.changed.borrow().as_ref() {
                changed(self);
            }
        }
    }
    fn sync(&self) {
        let selected = self.selected();
        for (index, button) in &self.buttons {
            button.set_active(*index == selected);
        }
        self.secondary.set_visible(selected == 1);
        if selected == 1 {
            crate::i18n_ui::bind(&self.secondary, "label", "Pinned sessions");
        }
        self.widget.set_visible(selected != 2);
        self.menu.set_visible(selected != 2);
        self.archive_header.set_visible(selected == 2);
    }
    pub fn switch_search(&self, search: &gtk::SearchEntry) {
        let text = self.other_query.replace(search.text().to_string());
        let label = if self.selected() == 2 {
            "Search archived sessions"
        } else {
            "Search sessions or paths"
        };
        crate::i18n_ui::bind(search, "placeholder-text", label);
        crate::i18n_ui::accessible_label(search, label);
        search.set_text(&text);
        self.archive_status.set_visible(false);
        self.archive_status.set_tooltip_text(None);
        self.retry.set_visible(false);
    }
    pub fn archive_result(
        &self,
        empty: bool,
        searching: bool,
        busy: bool,
        more: bool,
        stopped: Option<&'static str>,
        errors: &std::collections::HashMap<String, String>,
    ) {
        let failed = !errors.is_empty();
        let details = failed.then(|| {
            let mut lines = errors
                .iter()
                .map(|(id, error)| format!("{id} · {error}"))
                .collect::<Vec<_>>();
            lines.sort();
            lines.join("\n")
        });
        self.archive_status.set_tooltip_text(details.as_deref());
        if let Some(reason) = stopped.filter(|_| !failed) {
            crate::i18n_ui::bind(&self.archive_status, "tooltip-text", reason);
        }
        self.archive_status
            .set_visible(failed || stopped.is_some() || empty);
        self.retry
            .set_visible((failed || stopped.is_some()) && !busy);
        crate::i18n_ui::bind(
            &self.archive_status,
            "label",
            if failed {
                "Unable to load archived sessions"
            } else if stopped.is_some() {
                "Incomplete session list"
            } else if busy {
                "Loading archived sessions…"
            } else if more {
                "No matches on loaded pages"
            } else if searching {
                "No matching archived sessions"
            } else {
                "No archived sessions"
            },
        );
    }
    pub fn set_counts(&self, counts: &Counts) {
        for (label, count) in self
            .counts
            .iter()
            .zip([counts.all, counts.active, counts.attention])
        {
            label.set_text(&count.to_string());
        }
    }
    pub fn set_sensitive(&self, sensitive: bool) {
        self.widget.set_sensitive(sensitive);
        self.menu.set_sensitive(sensitive);
        self.archive_header.set_sensitive(sensitive);
        self.retry.set_sensitive(sensitive);
    }
    pub fn connect_selected_notify(&self, changed: impl Fn(&Self) + 'static) {
        self.changed.replace(Some(Rc::new(changed)));
    }
}
