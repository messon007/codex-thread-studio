//! Layout observations only: never infer a read from model presence or selection.
use crate::{
    chat_ui::{self, Part},
    model::Item,
};
use adw::prelude::*;
use gtk::glib;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};
struct Bound {
    widget: glib::WeakRef<gtk::Widget>,
    object: glib::WeakRef<glib::Object>,
    item: String,
    turn: String,
    last: bool,
    part: Part,
}
#[derive(Clone)]
pub struct ReadingPoint {
    pub item: String,
    pub turn: String,
    pub part: Part,
    pub y: f64,
}
impl ReadingPoint {
    pub fn position(&self, rows: &gtk::gio::ListStore) -> Option<u32> {
        (0..rows.n_items()).find(|&index| {
            rows.item(index)
                .and_downcast::<glib::BoxedAnyObject>()
                .is_some_and(|obj| {
                    let row = obj.borrow::<chat_ui::Row>();
                    row.part == self.part
                        && row.item.id == self.item
                        && row.item.turn_id == self.turn
                })
        })
    }
}
#[derive(Default)]
pub struct Visibility {
    rows: RefCell<HashMap<usize, Bound>>,
    target: glib::WeakRef<glib::Object>,
    pub on_change: RefCell<Option<Box<dyn Fn()>>>,
}
impl Visibility {
    #[cfg(debug_assertions)]
    pub fn smoke_visible(&self, item: &str, viewport: &gtk::Widget) -> bool {
        self.rows.borrow().values().any(|row| {
            row.item == item
                && row.widget.upgrade().is_some_and(|widget| {
                    widget.is_mapped()
                        && widget.compute_bounds(viewport).is_some_and(|bounds| {
                            bounds.width() > 0.0
                                && bounds.height() > 0.0
                                && bounds.y() + bounds.height() > 12.0
                                && bounds.y() < viewport.height() as f32 - 12.0
                        })
                })
        })
    }
    pub fn new() -> Rc<Self> {
        Rc::new(Self::default())
    }
    // Track the exact model object, never the recycled GTK row or its index.
    // An unrelated session can have identical item and turn IDs.
    pub fn set_search_target(&self, target: Option<&glib::Object>) {
        if let Some(old) = self.search_target() {
            old.remove_css_class("studio-search-target");
        }
        self.target.set(target);
        if let Some(new) = self.search_target() {
            new.add_css_class("studio-search-target");
        }
    }
    pub fn search_target(&self) -> Option<gtk::Widget> {
        let target = self.target.upgrade()?;
        self.rows.borrow().values().find_map(|row| {
            (row.object.upgrade().as_ref() == Some(&target))
                .then(|| row.widget.upgrade())
                .flatten()
        })
    }
    pub fn bind(&self, widget: &gtk::Widget, object: &glib::Object, item: &Item, part: Part) {
        if self.target.upgrade().as_ref() == Some(object) {
            widget.add_css_class("studio-search-target");
        } else {
            widget.remove_css_class("studio-search-target");
        }
        self.rows.borrow_mut().insert(
            widget.as_ptr() as usize,
            Bound {
                widget: widget.downgrade(),
                object: object.downgrade(),
                item: item.id.clone(),
                turn: item.turn_id.clone(),
                last: chat_ui::parts(item).last() == Some(part),
                part,
            },
        );
        if let Some(changed) = self.on_change.borrow().as_ref() {
            changed();
        }
    }
    pub fn unbind(&self, widget: &gtk::Widget) {
        widget.remove_css_class("studio-search-target");
        self.rows.borrow_mut().remove(&(widget.as_ptr() as usize));
        if let Some(changed) = self.on_change.borrow().as_ref() {
            changed();
        }
    }
    pub fn turn_at_marker(
        &self,
        viewport: &gtk::Widget,
        turns: &HashMap<String, u32>,
    ) -> Option<u32> {
        let marker = (viewport.height() as f32 * 0.28).min(160.0);
        let mut before: Option<(f32, u32)> = None;
        let mut after: Option<(f32, u32)> = None;
        let mut rows = self.rows.borrow_mut();
        rows.retain(|_, row| row.widget.upgrade().is_some());
        for row in rows.values() {
            let Some(index) = turns.get(&row.turn) else {
                continue;
            };
            let Some(widget) = row.widget.upgrade() else {
                continue;
            };
            if !widget.is_mapped() || !widget.is_visible() {
                continue;
            }
            let Some(bounds) = widget.compute_bounds(viewport) else {
                continue;
            };
            let top = bounds.y();
            if bounds.width() <= 0.0
                || bounds.height() <= 0.0
                || top + bounds.height() <= 0.0
                || top >= viewport.height() as f32
            {
                continue;
            }
            if top <= marker {
                if before.is_none_or(|(y, _)| top > y) {
                    before = Some((top, *index));
                }
            } else if after.is_none_or(|(y, _)| top < y) {
                after = Some((top, *index));
            }
        }
        before.or(after).map(|(_, index)| index)
    }
    pub fn header(&self, item: &str, turn: &str) -> Option<gtk::Widget> {
        self.rows.borrow().values().find_map(|row| {
            (row.part == Part::Header && row.item == item && row.turn == turn)
                .then(|| row.widget.upgrade())
                .flatten()
        })
    }
    /// Capture a logical row and its allocation. A list adjustment alone can
    /// drift when GTK realizes a different set of variable-height blocks.
    pub fn reading_point(&self, viewport: &gtk::Widget) -> Option<ReadingPoint> {
        self.rows
            .borrow()
            .values()
            .filter_map(|row| {
                let widget = row.widget.upgrade()?;
                if !widget.is_mapped() || !widget.is_visible() {
                    return None;
                }
                let rect = widget.compute_bounds(viewport)?;
                let y = rect.y();
                if rect.width() <= 0.
                    || rect.height() <= 0.
                    || y + rect.height() <= 0.
                    || y >= viewport.height() as f32
                {
                    return None;
                }
                Some((row, y))
            })
            .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map(|(row, y)| ReadingPoint {
                item: row.item.clone(),
                turn: row.turn.clone(),
                part: row.part,
                y: y as f64,
            })
    }
    pub fn at_point(&self, point: &ReadingPoint) -> Option<gtk::Widget> {
        self.rows.borrow().values().find_map(|row| {
            (row.part == point.part && row.item == point.item && row.turn == point.turn)
                .then(|| row.widget.upgrade())
                .flatten()
        })
    }
    pub fn visible_ends(&self, viewport: &gtk::Widget) -> HashSet<(String, String)> {
        let mut rows = self.rows.borrow_mut();
        rows.retain(|_, row| row.widget.upgrade().is_some());
        rows.values()
            .filter(|row| row.last)
            .filter_map(|row| {
                let widget = row.widget.upgrade()?;
                if !widget.is_mapped() || !widget.is_visible() {
                    return None;
                }
                let bounds = widget.compute_bounds(viewport)?;
                (bounds.width() > 0.0
                    && bounds.height() > 0.0
                    && bounds.y() + bounds.height() > 0.0
                    && bounds.y() + bounds.height() <= viewport.height() as f32 + 1.0)
                    .then(|| (row.item.clone(), row.turn.clone()))
            })
            .collect()
    }
}
