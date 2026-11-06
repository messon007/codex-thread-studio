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
        popup.set_child(Some(&options));
        menu.set_popover(Some(&popup));
        let scope = Rc::new(Self {
            widget,
            menu,
            buttons,
            counts,
            secondary,
            selected: Cell::new(0),
            changed: RefCell::default(),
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
    pub fn set_selected(&self, selected: u32) {
        if selected > 4 {
            return;
        }
        let previous = self.selected.replace(selected);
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
        self.secondary.set_visible(matches!(selected, 1 | 2));
        if matches!(selected, 1 | 2) {
            crate::i18n_ui::bind(
                &self.secondary,
                "label",
                if selected == 1 {
                    "Pinned sessions"
                } else {
                    "Archived sessions"
                },
            );
        }
        // Archived catalog counts must not masquerade as active-catalog counts.
        for count in &self.counts {
            count.set_visible(selected != 2);
        }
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
    }
    pub fn connect_selected_notify(&self, changed: impl Fn(&Self) + 'static) {
        self.changed.replace(Some(Rc::new(changed)));
    }
}
