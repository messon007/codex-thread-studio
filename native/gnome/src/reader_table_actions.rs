//! Per-table actions. Keep selection independent of recycled GTK list items.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Address {
    row: u32,
    column: usize,
}

pub(super) struct Actions {
    copy: gtk::Button,
    wrap: gtk::ToggleButton,
    selected: Cell<Option<Address>>,
    highlight: RefCell<glib::WeakRef<gtk::Box>>,
}

impl Actions {
    pub(super) fn append(tools: &gtk::Box, single_line: bool) -> Self {
        let copy = icon("edit-copy-symbolic", "Copy full selected cell");
        crate::i18n_ui::accessible_label(&copy, "Copy full selected cell");
        copy.set_sensitive(false);
        let wrap = crate::table_columns_ui::wrap_button(!single_line);
        tools.append(&copy);
        tools.append(&wrap);
        Self {
            copy,
            wrap,
            selected: Cell::new(None),
            highlight: RefCell::default(),
        }
    }

    pub(super) fn single_line(&self) -> bool {
        !self.wrap.is_active()
    }

    pub(super) fn clear(&self) {
        if let Some(old) = self.highlight.take().upgrade() {
            old.remove_css_class("studio-cell-selected");
        }
        self.selected.set(None);
        self.copy.set_sensitive(false);
    }

    pub(super) fn connect(&self, table: &Rc<TableUi>) {
        let weak = Rc::downgrade(table);
        self.copy.connect_clicked(move |button| {
            let Some(table) = weak
                .upgrade()
                .filter(|t| t.current_reader().is_some() && !t.chart.active())
            else {
                return;
            };
            let Some(at) = table.actions.selected.get() else {
                return;
            };
            let Some(row) = table
                .rows
                .item(at.row)
                .and_downcast::<glib::BoxedAnyObject>()
            else {
                return;
            };
            let cells = row.borrow::<Vec<studio_markdown_native::Cell>>();
            if let Some(cell) = cells.get(at.column) {
                button.clipboard().set_text(&cell.content.plain);
            }
        });
        let weak = Rc::downgrade(table);
        table.chart.stack.connect_visible_child_notify(move |_| {
            if let Some(t) = weak.upgrade() {
                let grid = !t.chart.active();
                t.actions
                    .copy
                    .set_sensitive(grid && t.actions.selected.get().is_some());
                t.actions.wrap.set_sensitive(grid);
            }
        });
    }

    fn mark(&self, at: Address, container: &gtk::Box) {
        self.clear();
        self.selected.set(Some(at));
        container.add_css_class("studio-cell-selected");
        self.highlight.replace(container.downgrade());
        self.copy.set_sensitive(true);
    }

    pub(super) fn setup(
        table: &Rc<TableUi>,
        item: &gtk::ListItem,
        column: usize,
        container: &gtk::Box,
    ) {
        // Observe without claiming the event. GTK still owns selection, links
        // and the Read full cell button, including a drag across text.
        let weak = Rc::downgrade(table);
        let target = item.downgrade();
        let pick = Rc::new(move || {
            let Some(table) = weak
                .upgrade()
                .filter(|t| t.current_reader().is_some() && !t.chart.active())
            else {
                return;
            };
            let Some(item) = target.upgrade() else { return };
            let row = item.position();
            if row == gtk::INVALID_LIST_POSITION || item.item() != table.rows.item(row) {
                return;
            }
            if let Some(container) = item.child().and_downcast::<gtk::Box>() {
                table.actions.mark(Address { row, column }, &container);
            }
        });
        let click = gtk::GestureClick::new();
        click.set_button(1);
        click.set_propagation_phase(gtk::PropagationPhase::Capture);
        let pointer = pick.clone();
        click.connect_pressed(move |_, _, _, _| pointer());
        container.add_controller(click);
        let focus = gtk::EventControllerFocus::new();
        focus.connect_enter(move |_| pick());
        container.add_controller(focus);
    }

    pub(super) fn bind(&self, row: u32, column: usize, container: &gtk::Box, label: &gtk::Label) {
        let at = Address { row, column };
        if self.selected.get() == Some(at) {
            self.mark(at, container);
        }
        // GTK automatically drops these bindings when it recycles the label.
        // Preserve the worker's line budget and ellipsis for long excerpts.
        if label.wraps() {
            self.wrap
                .bind_property("active", label, "wrap")
                .sync_create()
                .build();
        }
        self.wrap
            .bind_property("active", label, "single-line-mode")
            .invert_boolean()
            .sync_create()
            .build();
        if label.ellipsize() == gtk::pango::EllipsizeMode::None {
            self.wrap
                .bind_property("active", label, "ellipsize")
                .transform_to(|_, wrap: bool| {
                    Some(if wrap {
                        gtk::pango::EllipsizeMode::None
                    } else {
                        gtk::pango::EllipsizeMode::End
                    })
                })
                .sync_create()
                .build();
        }
    }
}
