//! Global workspace actions share the chat menu's keyboard and activation
//! behavior. Status updates never replace the focused row.
use super::*;
use crate::i18n_ui;

pub(super) struct Menu {
    pub footer: gtk::Box,
    popup: gtk::Popover,
    favorites: Counter,
    session: std::cell::OnceCell<Counter>,
    owner: RefCell<Option<crate::favorites::Session>>,
    session_revision: Cell<u64>,
    archives: Counter,
    browser: gtk::Button,
    indicator: gtk::Box,
    revision: Cell<u64>,
}

struct Counter {
    button: gtk::Button,
    label: gtk::Label,
    count: Cell<Option<u64>>,
}

fn action(name: &str, id: &str) -> (gtk::Button, gtk::Box) {
    let button = gtk::Button::builder()
        .accessible_role(gtk::AccessibleRole::MenuItem)
        .action_name(id)
        .css_classes(["flat"])
        .build();
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    let text = gtk::Label::builder().xalign(0.).hexpand(true).build();
    i18n_ui::bind(&text, "label", name);
    i18n_ui::accessible_label(&button, name);
    row.append(&text);
    button.set_child(Some(&row));
    (button, row)
}
fn badge(count: Option<u64>, cap: bool) -> String {
    match count {
        None | Some(0) => String::new(),
        Some(n) if cap && n > 99 => "99+".into(),
        Some(n) => n.to_string(),
    }
}
impl Counter {
    fn new(name: &str, id: &str, style: &str) -> Self {
        let (button, row) = action(name, id);
        let label = gtk::Label::builder()
            .visible(false)
            .valign(gtk::Align::Center)
            .css_classes(["studio-menu-count", style])
            .build();
        row.append(&label);
        Self {
            button,
            label,
            count: Cell::new(None),
        }
    }
    fn set(&self, count: Option<u64>, cap: bool) {
        // Screen readers need the current total even while the badge stays at 99+.
        let count = count.filter(|n| *n > 0);
        if self.count.replace(count) == count {
            return;
        }
        let text = badge(count, cap);
        let full = count.map(|n| n.to_string()).unwrap_or_default();
        self.button
            .update_property(&[gtk::accessible::Property::Description(&full)]);
        self.label.set_text(&text);
        self.label.set_visible(!text.is_empty());
    }
}
impl Menu {
    pub(super) fn new() -> Self {
        let favorites = Counter::new("Global favorites", "win.favorites", "favorites");
        let archives = Counter::new("Archived sessions", "win.archived-sessions", "archives");
        let (browser, row) = action("Browser", "win.browser");
        let indicator = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        indicator.set_valign(gtk::Align::Center);
        let dot = gtk::Image::from_icon_name("media-record-symbolic");
        dot.set_pixel_size(9);
        indicator.append(&dot);
        let engine = gtk::Label::new(Some("embedded"));
        engine.add_css_class("studio-browser-engine");
        indicator.append(&engine);
        row.append(&indicator);
        let popup = crate::action_menu::grouped(&[
            &[&favorites.button, &archives.button, &browser],
            &[
                &action("Connections & accounts", "win.connections").0,
                &action("Settings…", "win.settings").0,
                &action("About", "win.about").0,
            ],
        ]);
        let button = gtk::MenuButton::builder().popover(&popup).build();
        button.set_direction(gtk::ArrowType::Up);
        button.add_css_class("flat");
        crate::i18n_ui::accessible_label(&button, "Local workspace");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.append(&crate::studio_icons::glyph("workspace-home"));
        let title = gtk::Label::builder()
            .xalign(0.)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        crate::i18n_ui::bind(&title, "label", "Local workspace");
        row.append(&title);
        row.append(&crate::studio_icons::glyph("chevron-right"));
        button.set_child(Some(&row));
        let footer = gtk::Box::new(gtk::Orientation::Vertical, 0);
        footer.set_margin_start(8);
        footer.set_margin_end(8);
        footer.set_margin_top(6);
        footer.set_margin_bottom(6);
        footer.append(&button);

        Self {
            footer,
            popup,
            favorites,
            session: Default::default(),
            session_revision: Default::default(),
            owner: Default::default(),
            archives,
            browser,
            indicator,
            revision: Cell::new(0),
        }
    }
    pub(super) fn archive_count(&self, count: Option<usize>) {
        self.archives.set(count.map(|n| n as u64), false);
    }
    pub(super) fn attach_session_count(&self, button: &gtk::Button) {
        let icon = button.child().unwrap();
        button.set_child(gtk::Widget::NONE);
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&icon));
        let label = gtk::Label::builder()
            .visible(false)
            .can_target(false)
            .halign(gtk::Align::End)
            .valign(gtk::Align::Start)
            .css_classes(["studio-session-star-count"])
            .build();
        overlay.add_overlay(&label);
        button.set_child(Some(&overlay));
        self.session.get_or_init(|| Counter {
            button: button.clone(),
            label,
            count: Cell::new(None),
        });
    }
    fn session_counter(&self) -> &Counter {
        self.session.get().expect("session toolbar initialized")
    }
    pub(super) fn session_reply(&self, tag: &str, result: Option<&Value>) {
        if tag == format!("session-favorites:{}", self.session_revision.get()) {
            self.session_counter()
                .set(result.and_then(|v| v["count"].as_u64()), true);
        }
    }
    fn next_request(&self) -> u64 {
        let revision = self.revision.get().wrapping_add(1);
        self.revision.set(revision);
        revision
    }
    pub(super) fn clear(&self) {
        self.next_request();
        self.owner.take();
        self.session_revision
            .set(self.session_revision.get().wrapping_add(1));
        self.session_counter().set(None, true);
        self.favorites.set(None, true);
        self.archive_count(None);
    }
    pub(super) fn favorite_reply(&self, tag: &str, result: Option<&Value>) {
        if tag == format!("workspace-favorites:{}", self.revision.get()) {
            self.favorites
                .set(result.and_then(|v| v["count"].as_u64()), true);
        }
    }
}
impl Ui {
    pub(super) fn connect_workspace_menu(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.local_menu.popup.connect_show(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.workspace_browser_status();
                ui.refresh_workspace_count();
            }
        });
    }
    pub(super) fn update_session_favorite_count(&self, force: bool) {
        let menu = &self.local_menu;
        let scope = self
            .favorite_session()
            .filter(|_| !self.gateway_stopped.get());
        let counter = menu.session_counter();
        counter.button.set_sensitive(scope.is_some());
        let changed = *menu.owner.borrow() != scope;
        if !force && !changed {
            return;
        }
        let revision = menu.session_revision.get().wrapping_add(1);
        menu.session_revision.set(revision);
        if changed {
            counter.set(None, true);
            menu.owner.replace(scope.clone());
        }
        let Some(session) = scope else {
            return;
        };
        if self
            .sender
            .try_send(Command::Http {
                tag: format!("session-favorites:{revision}"),
                method: reqwest::Method::GET,
                path: format!("/studio/favorites/count?{}", session.query()),
                body: None,
                document: None,
            })
            .is_err()
        {
            counter.set(None, true);
        }
    }
    pub(super) fn refresh_workspace_count(&self) {
        if self.gateway_stopped.get() {
            return;
        }
        let revision = self.local_menu.next_request();
        if self
            .sender
            .try_send(Command::Http {
                tag: format!("workspace-favorites:{revision}"),
                method: reqwest::Method::GET,
                path: "/studio/favorites/count".into(),
                body: None,
                document: None,
            })
            .is_err()
        {
            self.local_menu.favorites.set(None, true);
        }
    }
    pub(super) fn workspace_browser_status(&self) {
        let menu = &self.local_menu;
        let visible = self.current_tool() == Some(crate::workspace_navigation::Pane::Browser);
        let status = if visible {
            "Visible"
        } else if self.browser.launched() {
            "Hidden"
        } else {
            "Not launched"
        };
        menu.indicator.set_css_classes(if visible {
            &["success"]
        } else {
            &["dim-label"]
        });
        let description = format!("{} · embedded", crate::language::tr(status));
        menu.browser.set_tooltip_text(Some(&format!(
            "{} · {description}",
            crate::language::tr("Browser")
        )));
        menu.browser
            .update_property(&[gtk::accessible::Property::Description(&description)]);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_favorites_are_capped_and_unavailable_counts_stay_hidden() {
        for value in [None, Some(0)] {
            assert_eq!(badge(value, true), "");
            assert_eq!(badge(value, false), "");
        }
        assert_eq!(badge(Some(99), true), "99");
        assert_eq!(badge(Some(100), true), "99+");
        assert_eq!(badge(Some(100), false), "100");
    }
}
