//! The search bar belongs to the browser page, not to the downloads view.
//! Only the selected tab may own a WebKit search or update its result count.
use super::*;
use gtk::gdk::{Key, ModifierType};

const MATCH_LIMIT: u32 = 1000;

impl Browser {
    pub(super) fn wire_find(self: &Rc<Self>, pane: &adw::ToolbarView) {
        let weak = Rc::downgrade(self);
        crate::workspace_header::bind_find(pane, move || {
            if let Some(browser) = weak.upgrade() {
                browser.open_find();
            }
        });
        let weak = Rc::downgrade(self);
        self.search.entry.connect_changed(move |_| {
            if let Some(browser) = weak.upgrade() {
                browser.finish_find();
            }
        });
        let weak = Rc::downgrade(self);
        self.search.entry.connect_search_changed(move |_| {
            if let Some(browser) = weak.upgrade() {
                browser.find();
            }
        });
        let weak = Rc::downgrade(self);
        self.search.case.connect_toggled(move |_| {
            if let Some(browser) = weak.upgrade() {
                browser.finish_find();
                browser.find();
            }
        });
        for (button, forward) in [(&self.search.previous, false), (&self.search.next, true)] {
            let weak = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                if let Some(browser) = weak.upgrade() {
                    browser.step_find(forward);
                }
            });
        }
        let weak = Rc::downgrade(self);
        self.search.close.connect_clicked(move |_| {
            if let Some(browser) = weak.upgrade() {
                browser.close_find();
            }
        });
        let weak = Rc::downgrade(self);
        self.search.entry.connect_activate(move |_| {
            if let Some(browser) = weak.upgrade() {
                browser.step_find(true);
            }
        });
        let preedit = crate::workspace_header::search_preedit(&self.search.entry);
        let weak = Rc::downgrade(self);
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            let Some(browser) = weak
                .upgrade()
                .filter(|b| b.search.bar.is_visible() && !preedit.get())
            else {
                return glib::Propagation::Proceed;
            };
            let mods = modifiers & gtk::accelerator_get_default_mod_mask();
            let shift = mods.contains(ModifierType::SHIFT_MASK);
            let base = mods - ModifierType::SHIFT_MASK;
            if key == Key::Escape && mods.is_empty() && !browser.editing_address() {
                browser.close_find();
            } else if key == Key::F3 && base.is_empty()
                || matches!(key, Key::g | Key::G) && base == ModifierType::CONTROL_MASK
                || matches!(key, Key::Return | Key::KP_Enter)
                    && base.is_empty()
                    && browser
                        .search
                        .entry
                        .state_flags()
                        .contains(gtk::StateFlags::FOCUS_WITHIN)
            {
                browser.step_find(!shift);
            } else {
                return glib::Propagation::Proceed;
            }
            glib::Propagation::Stop
        });
        pane.add_controller(keys);
    }

    pub(super) fn watch_find(self: &Rc<Self>, web: &webkit6::WebView) {
        let Some(controller) = web.find_controller() else {
            return;
        };
        let weak = Rc::downgrade(self);
        controller.connect_counted_matches(move |controller, count| {
            let Some(browser) = weak.upgrade() else {
                return;
            };
            if browser.find_owner.upgrade().as_ref() != Some(controller)
                || !browser.search.bar.is_visible()
                || controller.search_text().as_deref() != Some(browser.search.entry.text().as_str())
            {
                return;
            }
            let search = &browser.search;
            crate::reader_frame::bind_web_matches(&search.count, count, MATCH_LIMIT);
            search.previous.set_sensitive(count > 0);
            search.next.set_sensitive(count > 0);
        });
    }

    pub(super) fn open_find(&self) {
        self.search.bar.set_visible(true);
        self.search.entry.grab_focus();
        self.search.entry.select_region(0, -1);
        self.find();
    }

    fn close_find(&self) {
        self.search.bar.set_visible(false);
        self.finish_find();
        if let Some(web) = self.active().filter(|w| w.uri().is_some()) {
            web.grab_focus();
        } else {
            self.address.grab_focus();
        }
    }

    pub(super) fn finish_find(&self) {
        if let Some(controller) = self.find_owner.upgrade() {
            self.find_owner.set(None);
            controller.search_finish();
        }
        crate::i18n_ui::literal(&self.search.count, "label", "");
        self.search.previous.set_sensitive(false);
        self.search.next.set_sensitive(false);
    }

    pub(super) fn find(&self) {
        if !self.search.bar.is_visible() || self.find_owner.upgrade().is_some() {
            return;
        }
        let query = self.search.entry.text();
        if query.is_empty() {
            return;
        }
        let Some(controller) = self
            .active()
            .filter(|web| !web.is_loading() && web.uri().is_some())
            .and_then(|web| web.find_controller())
        else {
            return;
        };
        let mut options = webkit6::FindOptions::WRAP_AROUND;
        if !self.search.case.is_active() {
            options |= webkit6::FindOptions::CASE_INSENSITIVE;
        }
        self.find_owner.set(Some(&controller));
        controller.search(&query, options.bits(), MATCH_LIMIT);
        controller.count_matches(&query, options.bits(), MATCH_LIMIT);
    }

    fn step_find(&self, forward: bool) {
        let Some(controller) = self.find_owner.upgrade() else {
            // Enter may arrive before GtkSearchEntry's delayed search-changed.
            self.find();
            return;
        };
        if self.search.next.is_sensitive() {
            if forward {
                controller.search_next();
            } else {
                controller.search_previous();
            }
        }
    }
}
