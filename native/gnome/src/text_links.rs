//! Shared read-only TextView link input. Callers retain routing/source policy.
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use std::rc::Rc;

pub type Resolve = Rc<dyn Fn(&gtk::TextView, usize) -> Option<String>>;
pub type Open = Rc<dyn Fn(&str)>;

pub(crate) fn hit(view: &gtk::TextView, x: f64, y: f64) -> Option<usize> {
    let (x, y) = view.window_to_buffer_coords(gtk::TextWindowType::Widget, x as i32, y as i32);
    // Resolve the character, not its nearest cursor (including the last glyph).
    let (iter, _) = view.iter_at_position(x, y)?;
    let rect = view.iter_location(&iter);
    let (left, right) = (rect.x(), rect.x() + rect.width());
    (x >= left.min(right) && x < left.max(right) && y >= rect.y() && y < rect.y() + rect.height())
        .then_some(iter.offset() as usize)
}

fn copied(overlay: &adw::ToastOverlay) {
    let notice = adw::Toast::new(&crate::language::tr("Link address copied"));
    notice.set_timeout(1);
    overlay.add_toast(notice);
}

// The reader is a sibling of the chat feedback area. Keep standalone
// surfaces with their own toast overlay local to that surface.
pub fn connect_feedback(window: &adw::ApplicationWindow, overlay: &adw::ToastOverlay) {
    let action = gio::SimpleAction::new("link-copied", None);
    let overlay = overlay.downgrade();
    action.connect_activate(move |_, _| {
        if let Some(overlay) = overlay.upgrade() {
            copied(&overlay);
        }
    });
    window.add_action(&action);
}

fn copyable(address: &str) -> bool {
    !address.is_empty() && address.len() <= 8192 && !address.chars().any(char::is_control)
}

// Only use this menu on a link. Ordinary text selections keep GTK's Copy,
// translation and comment commands. No pointer action moves the text cursor.
fn context(view: &gtk::TextView, offset: usize, resolve: &Resolve, open: &Open) -> bool {
    if !view.is_mapped() || view.buffer().has_selection() {
        return false;
    }
    let Some(address) = resolve(view, offset).filter(|s| copyable(s)) else {
        return false;
    };
    let rect = view.iter_location(&view.buffer().iter_at_offset(offset as i32));
    let (x, y) = view.buffer_to_window_coords(gtk::TextWindowType::Widget, rect.x(), rect.y());
    let model = gio::Menu::new();
    let group = gio::SimpleActionGroup::new();
    for (name, title) in [("copy", "Copy link address"), ("open", "Open link")] {
        let action = gio::SimpleAction::new(name, None);
        let (weak, resolve, open, address) = (
            view.downgrade(),
            resolve.clone(),
            open.clone(),
            address.clone(),
        );
        action.connect_activate(move |_, _| {
            let Some(view) = weak.upgrade().filter(|v| v.is_mapped()) else {
                return;
            };
            // Long paragraphs can page in place while the popup is open.
            if resolve(&view, offset).as_ref() != Some(&address) {
                return;
            }
            if name == "copy" {
                view.clipboard().set_text(&address);
                if let Some(toast) = view
                    .ancestor(adw::ToastOverlay::static_type())
                    .and_downcast::<adw::ToastOverlay>()
                {
                    copied(&toast);
                } else {
                    let _ = view.activate_action("win.link-copied", None);
                }
            } else {
                open(&address);
            }
        });
        group.add_action(&action);
        model.append(
            Some(&crate::language::tr(title)),
            Some(&format!("link.{name}")),
        );
    }
    let popup = crate::action_menu::popover(&model);
    popup.insert_action_group("link", Some(&group));
    popup.set_has_arrow(false);
    popup.set_parent(view);
    popup.set_pointing_to(Some(&gdk::Rectangle::new(x, y, 1, rect.height())));
    popup.connect_closed(|popup| {
        // As in Files, preserve action ancestry until GTK has dispatched the item.
        let popup = popup.clone();
        glib::idle_add_local_once(move || {
            if popup.parent().is_some() {
                popup.unparent();
            }
        });
    });
    popup.popup();
    true
}

pub fn bind(
    view: &gtk::TextView,
    actions: &gio::SimpleActionGroup,
    enabled: bool,
    resolve: Resolve,
    open: Open,
) {
    let action = gio::SimpleAction::new("open-link", None);
    action.set_enabled(enabled);
    let weak = view.downgrade();
    let (find, follow) = (resolve.clone(), open.clone());
    action.connect_activate(move |_, _| {
        if let Some(view) = weak.upgrade().filter(|v| v.is_mapped()) {
            if let Some(destination) = find(&view, view.buffer().cursor_position() as usize) {
                follow(&destination);
            }
        }
    });
    actions.add_action(&action);
    let menu = gio::Menu::new();
    menu.append(Some("Open link at cursor"), Some("rich.open-link"));
    crate::i18n_ui::menu_label(&menu, 0, "Open link at cursor");
    view.set_extra_menu(Some(&menu));
    if !enabled {
        return;
    }
    let secondary = gtk::GestureClick::new();
    secondary.set_button(gdk::BUTTON_SECONDARY);
    secondary.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = view.downgrade();
    let (find, follow) = (resolve.clone(), open.clone());
    secondary.connect_pressed(move |gesture, presses, x, y| {
        let Some(view) = weak.upgrade() else { return };
        if presses == 1 && hit(&view, x, y).is_some_and(|i| context(&view, i, &find, &follow)) {
            gesture.set_state(gtk::EventSequenceState::Claimed);
        }
    });
    view.add_controller(secondary);
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let (find, follow) = (resolve.clone(), open.clone());
    let weak = view.downgrade();
    keys.connect_key_pressed(move |controller, key, _, modifiers| {
        if key == gdk::Key::Menu
            || (key == gdk::Key::F10 && modifiers.contains(gdk::ModifierType::SHIFT_MASK))
        {
            if let Some(view) = weak.upgrade().filter(|v| v.has_focus()) {
                if context(
                    &view,
                    view.buffer().cursor_position() as usize,
                    &find,
                    &follow,
                ) {
                    return glib::Propagation::Stop;
                }
            }
        }
        // Nested controls in an anchored table or diagram handle their own keys.
        if controller.widget().is_none_or(|v| !v.has_focus()) {
            return glib::Propagation::Proceed;
        }
        if modifiers.contains(gdk::ModifierType::CONTROL_MASK)
            && matches!(key, gdk::Key::Return | gdk::Key::KP_Enter)
        {
            if let Some(view) = weak.upgrade().filter(|v| v.is_mapped()) {
                let _ = view.activate_action("rich.open-link", None);
            }
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    view.add_controller(keys);
    let click = gtk::GestureClick::new();
    click.set_button(1);
    let weak = view.downgrade();
    click.connect_released(move |gesture, presses, x, y| {
        if presses != 1
            || !gesture
                .current_event_state()
                .contains(gdk::ModifierType::CONTROL_MASK)
        {
            return;
        }
        let Some(view) = weak.upgrade().filter(|v| v.is_mapped()) else {
            return;
        };
        if view.buffer().has_selection() {
            return;
        }
        if let Some(destination) = hit(&view, x, y).and_then(|offset| resolve(&view, offset)) {
            open(&destination);
        }
    });
    view.add_controller(click);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipboard_retains_original_targets_with_a_byte_limit() {
        for address in [
            "../目录/a%20b.md#示例",
            "https://example.org/?a=1&b=2",
            "#section",
            &"é".repeat(4096),
        ] {
            assert!(copyable(address));
        }
        for invalid in ["", "a\tb", "a\nb", "a\0b", "a\u{7f}", &"é".repeat(4097)] {
            assert!(!copyable(invalid));
        }
    }
}
