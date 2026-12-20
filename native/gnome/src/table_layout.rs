//! Shared native table sizing for document and conversation surfaces.
pub const MAX_HEIGHT: i32 = 440;
const BASE_WIDTH: i32 = 210;

/// Classify the whole table, so a short last page retains a stable viewport.
pub fn viewport_height(total: usize, page_size: usize) -> Option<i32> {
    (total > page_size.max(1)).then_some(MAX_HEIGHT)
}

fn widths(available: i32, stored: &[Option<i32>]) -> Vec<i32> {
    let base = stored.iter().fold(0i32, |sum, width| {
        sum.saturating_add(width.unwrap_or(BASE_WIDTH).max(1))
    });
    let automatic = stored.iter().filter(|width| width.is_none()).count() as i32;
    let extra = available.saturating_sub(base).max(0);
    let mut remainder = if automatic > 0 { extra % automatic } else { 0 };
    stored
        .iter()
        .map(|width| {
            if let Some(width) = width {
                return (*width).max(1);
            }
            let bonus = i32::from(remainder > 0);
            remainder = remainder.saturating_sub(1);
            BASE_WIDTH
                + if automatic > 0 {
                    extra / automatic + bonus
                } else {
                    0
                }
        })
        .collect()
}

#[cfg(target_os = "linux")]
mod native {
    use super::*;
    use gtk::{glib, prelude::*};
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    struct Column {
        widget: glib::WeakRef<gtk::ColumnViewColumn>,
        automatic: Rc<Cell<bool>>,
    }
    /// Let GTK measure wrapped cells with their *allocated* column widths.
    /// `expand` alone leaves the fixed width used for row measurement stale.
    /// Observe real viewport changes, coalesce after layout, and never poll.
    pub struct Layout {
        view: glib::WeakRef<gtk::ColumnView>,
        scroll: glib::WeakRef<gtk::ScrolledWindow>,
        columns: RefCell<Vec<Column>>,
        updating: Cell<bool>,
        frame: Rc<crate::viewport::FrameUpdate>,
    }
    impl Layout {
        pub fn new(view: &gtk::ColumnView, scroll: &gtk::ScrolledWindow) -> Rc<Self> {
            view.add_css_class("studio-markdown-table");
            // Arrow keys navigate cells. Tab should exit even a multi-page table.
            view.set_tab_behavior(gtk::ListTabBehavior::Cell);
            let layout = Rc::new_cyclic(|weak: &std::rc::Weak<Self>| {
                let weak = weak.clone();
                Self {
                    view: view.downgrade(),
                    scroll: scroll.downgrade(),
                    columns: RefCell::default(),
                    updating: Cell::new(false),
                    frame: crate::viewport::FrameUpdate::new(Rc::new(move |_| {
                        if let Some(layout) = weak.upgrade() {
                            layout.apply();
                        }
                    })),
                }
            });
            let weak = Rc::downgrade(&layout);
            scroll.hadjustment().connect_changed(move |_| {
                if let Some(layout) = weak.upgrade() {
                    layout.queue();
                }
            });
            let weak = Rc::downgrade(&layout);
            view.connect_map(move |_| {
                if let Some(layout) = weak.upgrade() {
                    layout.queue();
                }
            });
            let weak = Rc::downgrade(&layout);
            view.columns().connect_items_changed(move |_, _, _, _| {
                if let Some(layout) = weak.upgrade() {
                    layout.queue();
                }
            });
            layout
        }
        fn queue(&self) {
            if let Some(view) = self.view.upgrade() {
                self.frame.queue(&view);
            }
        }
        fn apply(&self) {
            let (Some(view), Some(scroll)) = (self.view.upgrade(), self.scroll.upgrade()) else {
                return;
            };
            let available = scroll.hadjustment().page_size().floor() as i32;
            if available <= 0 {
                return;
            }
            let mut columns = self.columns.borrow_mut();
            columns.retain(|column| {
                column
                    .widget
                    .upgrade()
                    .is_some_and(|c| c.column_view().as_ref() == Some(&view))
            });
            let active = columns
                .iter()
                .filter_map(|column| {
                    column
                        .widget
                        .upgrade()
                        .filter(|c| c.is_visible())
                        .map(|c| (c, column.automatic.get()))
                })
                .collect::<Vec<_>>();
            let stored = active
                .iter()
                .map(|(c, auto)| if *auto { None } else { Some(c.fixed_width()) })
                .collect::<Vec<_>>();
            let sizes = widths(available, &stored);
            self.updating.set(true);
            for ((column, _), width) in active.iter().zip(sizes) {
                if column.fixed_width() != width {
                    column.set_fixed_width(width);
                }
            }
            self.updating.set(false);
        }
        pub fn reset_widths(&self) {
            for column in self.columns.borrow().iter() {
                column.automatic.set(true);
            }
            self.queue();
        }
        pub fn configure_column(
            self: &Rc<Self>,
            column: &gtk::ColumnViewColumn,
            stored_width: Option<i32>,
            on_resize: impl Fn(i32) + 'static,
        ) {
            column.set_resizable(true);
            column.set_expand(false);
            column.set_fixed_width(stored_width.unwrap_or(BASE_WIDTH));
            let automatic = Rc::new(Cell::new(stored_width.is_none()));
            self.columns.borrow_mut().push(Column {
                widget: column.downgrade(),
                automatic: automatic.clone(),
            });
            let weak = Rc::downgrade(self);
            column.connect_fixed_width_notify(move |column| {
                let Some(layout) = weak.upgrade() else { return };
                if layout.updating.get() {
                    return;
                }
                automatic.set(false);
                on_resize(column.fixed_width());
                layout.queue();
            });
            self.queue();
        }
    }
}
#[cfg(target_os = "linux")]
pub use native::Layout;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn viewport_classification_uses_whole_table_at_dynamic_page_boundaries() {
        for page_size in [1, 2, 10, 50] {
            assert_eq!(viewport_height(0, page_size), None);
            assert_eq!(viewport_height(page_size, page_size), None);
            assert_eq!(viewport_height(page_size + 1, page_size), Some(MAX_HEIGHT));
        }
    }
    #[test]
    fn automatic_widths_share_space_but_preserve_user_widths_and_horizontal_overflow() {
        assert_eq!(widths(961, &[None, None]), [481, 480]);
        assert_eq!(widths(961, &[Some(315), None]), [315, 646]);
        assert_eq!(widths(300, &[Some(315), None]), [315, 210]);
        assert_eq!(widths(961, &[Some(315), Some(200)]), [315, 200]);
        assert_eq!(widths(961, &[]), Vec::<i32>::new());
    }
}
