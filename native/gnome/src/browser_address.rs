//! Address edits belong to one open page. Never feed them into saved tabs,
//! comments, downloads or Copy address, which use the actual page URI.
use super::*;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Addresses {
    owner: glib::WeakRef<webkit6::WebView>,
    editing: Cell<bool>,
    updating: Cell<bool>,
    // Only inactive tabs need a copy. The active entry owns its text and selection.
    drafts: RefCell<HashMap<usize, Draft>>,
}

struct Draft {
    text: glib::GString,
    anchor: i32,
    cursor: i32,
}

impl Browser {
    pub(super) fn wire_address(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.address.connect_changed(move |_| {
            if let Some(b) = weak.upgrade().filter(|b| !b.addresses.updating.get()) {
                b.addresses.editing.set(true);
            }
        });
        let weak = Rc::downgrade(self);
        self.address.connect_activate(move |entry| {
            if let Some(b) = weak.upgrade() {
                b.navigate(&entry.text());
            }
        });
        let weak = Rc::downgrade(self);
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(move |_, key, _, mods| {
            if key == gtk::gdk::Key::Escape
                && (mods & gtk::accelerator_get_default_mod_mask()).is_empty()
            {
                if let Some(b) = weak.upgrade().filter(|b| b.addresses.editing.get()) {
                    b.addresses.editing.set(false);
                    b.replace_address(b.active().and_then(|w| w.uri()).as_deref().unwrap_or(""));
                    b.address.select_region(0, -1);
                    b.sync();
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        });
        self.address.add_controller(keys);
    }

    fn replace_address(&self, text: &str) {
        // GTK keeps the undo stack on the shared editable, even across tabs.
        self.addresses.updating.set(true);
        let undo = self.address.enables_undo();
        self.address.set_enable_undo(false);
        self.address.set_text(text);
        self.address.set_enable_undo(undo);
        self.addresses.updating.set(false);
    }

    pub(super) fn editing_address(&self) -> bool {
        self.addresses.editing.get()
            && self
                .address
                .state_flags()
                .contains(gtk::StateFlags::FOCUS_WITHIN)
    }

    pub(super) fn switch_address(&self) {
        let state = &self.addresses;
        if self.exiting.get() {
            state.drafts.borrow_mut().clear();
        }
        let current = self.active();
        let previous = state.owner.upgrade();
        if current == previous && current.is_some() {
            return;
        }
        if state.editing.replace(false) && !self.exiting.get() {
            if let Some(web) = previous {
                // GtkEntry reports sorted endpoints on GTK 4.22. Read both
                // offsets from its text delegate to preserve selection direction.
                let entry = self
                    .address
                    .delegate()
                    .unwrap_or_else(|| self.address.clone().upcast());
                state.drafts.borrow_mut().insert(
                    web.as_ptr() as usize,
                    Draft {
                        text: self.address.text(),
                        anchor: entry.selection_bound(),
                        cursor: entry.position(),
                    },
                );
            }
        }
        state.owner.set(current.as_ref());
        let draft = current
            .as_ref()
            .and_then(|web| state.drafts.borrow_mut().remove(&(web.as_ptr() as usize)));
        if let Some(draft) = draft {
            self.replace_address(&draft.text);
            self.address.select_region(draft.anchor, draft.cursor);
            state.editing.set(true);
        } else {
            self.replace_address(current.and_then(|web| web.uri()).as_deref().unwrap_or(""));
        }
    }

    pub(super) fn forget_address(&self, web: &webkit6::WebView) {
        let state = &self.addresses;
        if state.owner.upgrade().as_ref() == Some(web) {
            state.editing.set(false);
        }
        state.drafts.borrow_mut().remove(&(web.as_ptr() as usize));
    }

    pub(super) fn refresh_address(&self, web: &webkit6::WebView) {
        if self.addresses.editing.get() || self.addresses.owner.upgrade().as_ref() != Some(web) {
            return;
        }
        let url = web.uri().unwrap_or_default();
        if self.address.text() != url {
            self.replace_address(&url);
        }
    }

    pub(super) fn resume_address(&self) -> bool {
        self.addresses.editing.get() && self.address.grab_focus_without_selecting()
    }
}
