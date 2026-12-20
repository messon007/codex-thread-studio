//! Shared virtual column picker. Source labels stay literal; UI labels bind live.
use crate::{
    i18n_ui,
    table_columns::{Draft, Selection},
};
use adw::prelude::*;
use gtk::{gio, glib};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
type Changed = Rc<dyn Fn(&[usize]) -> bool>;
/// Base wrapping on a stable minimum for the range, rather than the
/// changing natural width of "1–50" vs "51–51". The label takes spare
/// space, and the controls still wrap together in a narrow workspace.
pub fn toolbar() -> adw::WrapBox {
    let toolbar = crate::adaptive::toolbar(6);
    toolbar.add_css_class("studio-table-toolbar");
    toolbar.set_wrap_policy(adw::WrapPolicy::Minimum);
    toolbar
}

pub fn wrap_button(active: bool) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::builder()
        .icon_name("format-justify-left-symbolic")
        .valign(gtk::Align::Center)
        .active(active)
        .build();
    i18n_ui::bind(&button, "tooltip-text", "Wrap table cells");
    i18n_ui::accessible_label(&button, "Wrap table cells");
    button
}

pub fn row_status(label: &gtk::Label, start: usize, end: usize, total: usize) {
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_width_chars(11);
    let format = match (start, end, total) {
        (_, _, 0) => "0 rows",
        (1, 1, 1) => "1 row",
        (first, last, _) if first == last => "{start} of {total} rows",
        _ => "{start}–{end} of {total} rows",
    };
    let range = [
        ("start", start.to_string()),
        ("end", end.to_string()),
        ("total", total.to_string()),
    ];
    let values = range.each_ref().map(|(key, value)| (*key, value.as_str()));
    for property in ["label", "tooltip-text"] {
        crate::i18n_ui::bind_format(label, property, format, &values);
    }
}
struct Choice {
    index: usize,
    title: String,
    // Allocate search keys only when the reader actually filters the list.
    folded: std::cell::OnceCell<String>,
}
impl Choice {
    fn matches(&self, folded_query: &str) -> bool {
        folded_query.is_empty()
            || self
                .folded
                .get_or_init(|| self.title.to_lowercase())
                .contains(folded_query)
    }
}
struct Editor {
    draft: RefCell<Draft>,
    count: gtk::Label,
    apply: gtk::Button,
}

impl Editor {
    fn new(live: &Selection) -> Self {
        let apply = gtk::Button::new();
        apply.set_widget_name("studio-column-apply");
        apply.add_css_class("suggested-action");
        i18n_ui::bind(&apply, "label", "Apply");
        let count = gtk::Label::builder()
            .hexpand(true)
            .xalign(0.0)
            .wrap(true)
            .build();
        count.add_css_class("caption");
        Self {
            draft: RefCell::new(Draft::new(live)),
            count,
            apply,
        }
    }
    fn refresh(&self, total: usize) {
        let draft = self.draft.borrow();
        self.apply.set_sensitive(draft.valid());
        if draft.count() > draft.limit {
            self.count.add_css_class("warning");
            i18n_ui::bind_format(
                &self.count,
                "label",
                "{selected} selected · maximum {limit}",
                &[
                    ("selected", &draft.count().to_string()),
                    ("limit", &draft.limit.to_string()),
                ],
            );
        } else {
            self.count.remove_css_class("warning");
            i18n_ui::bind_format(
                &self.count,
                "label",
                "{selected} of {total} selected",
                &[
                    ("selected", &draft.count().to_string()),
                    ("total", &total.to_string()),
                ],
            );
        }
    }
}

struct Picker {
    editor: Option<Editor>,
    selection: RefCell<Selection>,
    binding: Cell<bool>,
    button: glib::WeakRef<gtk::MenuButton>,
    total: usize,
    changed: Changed,
}
impl Picker {
    fn summary(&self) {
        if let Some(button) = self.button.upgrade() {
            crate::i18n_ui::bind_format(
                &button,
                "label",
                "Columns {visible}/{total}",
                &[
                    (
                        "visible",
                        &self.selection.borrow().selected().len().to_string(),
                    ),
                    ("total", &self.total.to_string()),
                ],
            );
        }
    }
    fn bind(&self, check: &gtk::CheckButton, index: usize) {
        self.binding.set(true);
        let active = match &self.editor {
            Some(editor) => editor.draft.borrow().contains(index),
            None => self.selection.borrow().selected().contains(&index),
        };
        check.set_active(active);
        self.binding.set(false);
    }
    fn toggle(&self, check: &gtk::CheckButton, index: usize) {
        if self.binding.get() {
            return;
        }
        if !check.is_mapped() {
            self.bind(check, index);
            return;
        }
        if let Some(editor) = &self.editor {
            editor.draft.borrow_mut().set(index, check.is_active());
            editor.refresh(self.total);
            return;
        }
        let old = self.selection.borrow().clone();
        if let Some(next) = old.propose(index, check.is_active()) {
            let proposal = next.selected().to_vec();
            *self.selection.borrow_mut() = next;
            if !(self.changed)(&proposal) {
                *self.selection.borrow_mut() = old;
            }
        }
        self.bind(check, index);
        self.summary();
    }
}
/// Caller retains its own table state and returns false if its source expired.
/// Recycled list items resolve their current choice; setup never captures an old
/// column index. This component owns no document/table widgets or source leases.
pub fn install(
    button: &gtk::MenuButton,
    names: Vec<String>,
    selected: Vec<usize>,
    limit: usize,
    changed: Changed,
) {
    install_picker(button, names, selected, limit, changed, None)
}

pub fn install_reader(
    button: &gtk::MenuButton,
    names: Vec<String>,
    selected: Vec<usize>,
    limit: usize,
    changed: Changed,
    reset: Rc<dyn Fn()>,
) {
    install_picker(button, names, selected, limit, changed, Some(reset))
}

fn install_picker(
    button: &gtk::MenuButton,
    names: Vec<String>,
    selected: Vec<usize>,
    limit: usize,
    changed: Changed,
    reset: Option<Rc<dyn Fn()>>,
) {
    let total = names.len();
    let live = Selection::new(total, selected, limit);
    let picker = Rc::new(Picker {
        editor: reset.as_ref().map(|_| Editor::new(&live)),
        selection: RefCell::new(live),
        binding: Cell::new(false),
        button: button.downgrade(),
        total,
        changed,
    });
    button.set_widget_name("studio-table-columns");
    button.set_sensitive(total > 0);
    crate::i18n_ui::bind(button, "tooltip-text", "Choose visible table columns");
    picker.summary();
    let model = gio::ListStore::new::<glib::BoxedAnyObject>();
    model.extend_from_slice(
        &names
            .into_iter()
            .enumerate()
            .map(|(index, title)| {
                glib::BoxedAnyObject::new(Choice {
                    index,
                    title,
                    folded: Default::default(),
                })
            })
            .collect::<Vec<_>>(),
    );
    let factory = gtk::SignalListItemFactory::new();
    let current = picker.clone();
    factory.connect_setup(move |_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let check = gtk::CheckButton::with_label("");
        check.set_margin_start(12);
        check.set_margin_end(12);
        check.set_margin_top(4);
        check.set_margin_bottom(4);
        if let Some(label) = check.child().and_downcast::<gtk::Label>() {
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label.set_max_width_chars(42);
            label.set_xalign(0.0);
        }
        let numbered = current.editor.is_some();
        let weak_item = item.downgrade();
        let current = current.clone();
        check.connect_toggled(move |check| {
            let Some(item) = weak_item.upgrade() else {
                return;
            };
            let Some(value) = item.item().and_downcast::<glib::BoxedAnyObject>() else {
                return;
            };
            let index = value.borrow::<Choice>().index;
            current.toggle(check, index);
        });
        if numbered {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let number = gtk::Label::builder()
                .xalign(1.0)
                .width_chars(total.to_string().len() as i32)
                .margin_start(8)
                .build();
            number.add_css_class("dim-label");
            number.add_css_class("caption");
            row.append(&number);
            check.set_margin_start(0);
            check.set_margin_end(8);
            check.set_hexpand(true);
            row.append(&check);
            item.set_child(Some(&row));
        } else {
            item.set_child(Some(&check));
        }
    });
    let current = picker.clone();
    factory.connect_bind(move |_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let value = item.item().and_downcast::<glib::BoxedAnyObject>().unwrap();
        let choice = value.borrow::<Choice>();
        let child = item.child().unwrap();
        let check = if current.editor.is_some() {
            let number = child.first_child().and_downcast::<gtk::Label>().unwrap();
            number.set_label(&(choice.index + 1).to_string());
            child
                .last_child()
                .and_downcast::<gtk::CheckButton>()
                .unwrap()
        } else {
            child.downcast::<gtk::CheckButton>().unwrap()
        };
        if choice.title.is_empty() {
            i18n_ui::bind(&check, "label", "(unnamed)");
            i18n_ui::bind(&check, "tooltip-text", "(unnamed)");
        } else {
            i18n_ui::literal(&check, "label", &choice.title);
            i18n_ui::literal(&check, "tooltip-text", &choice.title);
        }
        current.bind(&check, choice.index);
    });
    let search = reset.as_ref().map(|_| gtk::SearchEntry::new());
    let choices = if let Some(search) = &search {
        let query = Rc::new(RefCell::new(String::new()));
        let needle = query.clone();
        let filter = gtk::CustomFilter::new(move |object| {
            let query = needle.borrow();
            object
                .downcast_ref::<glib::BoxedAnyObject>()
                .unwrap()
                .borrow::<Choice>()
                .matches(query.as_str())
        });
        let filtered = gtk::FilterListModel::new(Some(model.clone()), Some(filter.clone()));
        search.connect_changed(move |field| {
            query.replace(field.text().to_lowercase());
            filter.changed(gtk::FilterChange::Different);
        });
        gtk::NoSelection::new(Some(filtered))
    } else {
        gtk::NoSelection::new(Some(model.clone()))
    };
    let list = gtk::ListView::new(Some(choices.clone()), Some(factory));
    list.set_widget_name("studio-column-choices");
    let scroll = gtk::ScrolledWindow::builder()
        .child(&list)
        .min_content_height((total.min(if reset.is_some() { 6 } else { 8 }) * 40).max(40) as i32)
        .max_content_height(if reset.is_some() { 240 } else { 360 })
        .propagate_natural_height(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .width_request(320)
        .build();
    let popover = gtk::Popover::new();
    if let (Some(reset), Some(editor), Some(search)) = (reset, &picker.editor, search) {
        let body = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .margin_start(6)
            .margin_end(6)
            .margin_top(6)
            .margin_bottom(6)
            .build();
        let heading = gtk::Label::builder().xalign(0.0).build();
        heading.add_css_class("heading");
        i18n_ui::bind(&heading, "label", "Visible columns");
        body.append(&heading);
        i18n_ui::bind(&search, "placeholder-text", "Find column…");
        i18n_ui::accessible_label(&search, "Find column");
        body.append(&search);
        let bulk = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        bulk.set_homogeneous(true);
        for (label, active) in [("Select all", true), ("Clear", false)] {
            let action = gtk::Button::new();
            i18n_ui::bind(&action, "label", label);
            let picker = Rc::downgrade(&picker);
            let model = model.clone();
            action.connect_clicked(move |_| {
                let Some(picker) = picker.upgrade() else {
                    return;
                };
                let editor = picker.editor.as_ref().unwrap();
                editor.draft.borrow_mut().set_all(active);
                editor.refresh(picker.total);
                let n = model.n_items();
                model.items_changed(0, n, n);
            });
            bulk.append(&action);
        }
        body.append(&bulk);
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&scroll));
        let empty = gtk::Label::new(None);
        empty.add_css_class("dim-label");
        empty.set_can_target(false);
        i18n_ui::bind(&empty, "label", "No matching columns");
        overlay.add_overlay(&empty);
        empty.set_visible(choices.n_items() == 0);
        choices
            .connect_items_changed(move |model, _, _, _| empty.set_visible(model.n_items() == 0));
        body.append(&overlay);
        body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        editor.refresh(total);
        footer.append(&editor.count);
        footer.append(&editor.apply);
        body.append(&footer);
        let widths = gtk::Button::new();
        widths.add_css_class("flat");
        widths.set_widget_name("studio-column-reset-widths");
        i18n_ui::bind(&widths, "label", "Reset column widths");
        widths.connect_clicked(move |_| reset());
        body.append(&widths);
        let weak = Rc::downgrade(&picker);
        editor.apply.connect_clicked(move |_| {
            let Some(picker) = weak.upgrade() else { return };
            let Some(next) = picker.editor.as_ref().unwrap().draft.borrow().proposal() else {
                return;
            };
            let changed = *picker.selection.borrow() != next;
            if changed {
                if !(picker.changed)(next.selected()) {
                    return;
                }
                picker.selection.replace(next);
                picker.summary();
            }
            if let Some(menu) = picker.button.upgrade() {
                menu.popdown();
                menu.grab_focus();
            }
        });
        let escape = gtk::EventControllerKey::new();
        escape.set_propagation_phase(gtk::PropagationPhase::Capture);
        let menu = button.downgrade();
        escape.connect_key_pressed(move |_, key, _, _| {
            if key != gtk::gdk::Key::Escape {
                return glib::Propagation::Proceed;
            }
            if let Some(menu) = menu.upgrade() {
                menu.popdown();
                menu.grab_focus();
            }
            glib::Propagation::Stop
        });
        popover.add_controller(escape);
        popover.set_child(Some(&body));
    } else {
        popover.set_child(Some(&scroll));
    }
    button.set_popover(Some(&popover));
}

#[cfg(debug_assertions)]
pub fn activate_picker_button(popup: &gtk::Popover, name: &str) -> Result<(), String> {
    let mut child = popup.child().and_then(|body| body.first_child());
    while let Some(widget) = child {
        child = widget.next_sibling();
        for item in [Some(widget.clone()), widget.last_child()]
            .into_iter()
            .flatten()
        {
            if item.widget_name() == name && item.is_sensitive() && item.is_mapped() {
                item.downcast::<gtk::Button>().unwrap().emit_clicked();
                return Ok(());
            }
        }
    }
    Err(format!("Missing active column control {name}"))
}

#[cfg(test)]
mod tests {
    use super::Choice;
    #[test]
    fn literal_filter_preserves_spaces_and_duplicate_source_identity() {
        let choices = ["温度 Å", "温度 Å min", "温度 Å", "压力"]
            .into_iter()
            .enumerate()
            .map(|(index, title)| Choice {
                index,
                title: title.into(),
                folded: Default::default(),
            })
            .collect::<Vec<_>>();
        assert!(choices
            .iter()
            .all(|c| c.matches("") && c.folded.get().is_none()));
        let hits = |query: &str| {
            choices
                .iter()
                .filter(|c| c.matches(query))
                .map(|c| c.index)
                .collect::<Vec<_>>()
        };
        assert_eq!(hits("温度 å"), [0, 1, 2]);
        assert_eq!(hits("å "), [1]);
        assert!(hits("å  ").is_empty());
    }
}
