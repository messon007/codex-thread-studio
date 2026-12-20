//! Ownership for an asynchronous native chooser. Invalidate before cancellation:
//! a late response must neither open a file nor clear a newer pending chooser.
use gtk::{gio, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

// Typing a location in Nautilus can take PRIMARY and collapse the selection
// in the parent GtkTextView even when the user cancels. Track only character
// offsets and invalidate them on any edit, including a same-size reload.
struct EditSelection {
    view: glib::WeakRef<gtk::TextView>,
    buffer: glib::WeakRef<gtk::TextBuffer>,
    cursor: i32,
    bound: i32,
    changed: Rc<Cell<bool>>,
    handler: Option<glib::SignalHandlerId>,
}

impl EditSelection {
    fn capture(window: &impl IsA<gtk::Window>) -> Option<Self> {
        let view = GtkWindowExt::focus(window)?
            .downcast::<gtk::TextView>()
            .ok()?;
        let buffer = view.buffer();
        if !view.is_editable() || !buffer.has_selection() {
            return None;
        }
        let changed = Rc::new(Cell::new(false));
        let flag = changed.clone();
        let handler = buffer.connect_changed(move |_| flag.set(true));
        Some(Self {
            view: view.downgrade(),
            buffer: buffer.downgrade(),
            cursor: buffer.cursor_position(),
            bound: buffer.iter_at_mark(&buffer.selection_bound()).offset(),
            changed,
            handler: Some(handler),
        })
    }

    fn restore(self) {
        let (Some(view), Some(buffer)) = (self.view.upgrade(), self.buffer.upgrade()) else {
            return;
        };
        if self.changed.get()
            || !view.is_mapped()
            || !view.is_focus()
            || !view.is_editable()
            || view.buffer() != buffer
            || buffer.has_selection()
            || buffer.cursor_position() != self.cursor
        {
            return;
        }
        // As in projected_selection, balance GtkTextView's registration
        // synchronously. Returning to an edit must not reclaim PRIMARY.
        let primary = view.primary_clipboard();
        buffer.remove_selection_clipboard(&primary);
        buffer.select_range(
            &buffer.iter_at_offset(self.cursor),
            &buffer.iter_at_offset(self.bound),
        );
        buffer.add_selection_clipboard(&primary);
    }
}

impl Drop for EditSelection {
    fn drop(&mut self) {
        if let (Some(buffer), Some(handler)) = (self.buffer.upgrade(), self.handler.take()) {
            buffer.disconnect(handler);
        }
    }
}

struct Request {
    token: gio::Cancellable,
    selection: Option<EditSelection>,
}

#[derive(Default)]
pub struct Pending(RefCell<Option<Request>>);

impl Pending {
    pub fn is_pending(&self) -> bool {
        self.0.borrow().is_some()
    }
    pub fn begin(&self, window: &impl IsA<gtk::Window>) -> Option<gio::Cancellable> {
        if self.is_pending() {
            return None;
        }
        let request = gio::Cancellable::new();
        self.0.replace(Some(Request {
            token: request.clone(),
            selection: EditSelection::capture(window),
        }));
        Some(request)
    }
    pub fn complete(&self, request: &gio::Cancellable) -> bool {
        if self.0.borrow().as_ref().map(|r| &r.token) != Some(request) {
            return false;
        }
        let pending = self.0.borrow_mut().take();
        if let Some(selection) = pending.and_then(|r| r.selection) {
            selection.restore();
        }
        true
    }
    pub fn cancel(&self) {
        let pending = self.0.borrow_mut().take();
        if let Some(request) = pending {
            request.token.cancel();
        }
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some(request) = self.0.get_mut().take() {
            request.token.cancel();
        }
    }
}
