//! Flat, virtual outline over the gateway's source-ordered heading index.
//! Only realized rows need GObjects. Position changes never change source identity.
use crate::{
    document::{HeadingFilter, Index},
    i18n_ui::{self, Part},
};
use gtk::{gio, glib, prelude::*, subclass::prelude::*};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

mod imp {
    use super::*;
    #[derive(Default)]
    pub struct Outline {
        pub index: RefCell<Option<Arc<Index>>>,
        pub filtered: RefCell<HeadingFilter>,
        pub folded: RefCell<Vec<bool>>,
        pub cache: RefCell<HashMap<usize, glib::WeakRef<glib::BoxedAnyObject>>>,
    }
    #[glib::object_subclass]
    impl ObjectSubclass for Outline {
        const NAME: &'static str = "StudioReaderOutline";
        type Type = super::Outline;
        type Interfaces = (gio::ListModel,);
    }
    impl ObjectImpl for Outline {}
    impl ListModelImpl for Outline {
        fn item_type(&self) -> glib::Type {
            glib::BoxedAnyObject::static_type()
        }
        fn n_items(&self) -> u32 {
            self.filtered.borrow().rows.len() as u32
        }
        fn item(&self, position: u32) -> Option<glib::Object> {
            let row = self.obj().source(position)?;
            let mut cache = self.cache.borrow_mut();
            let slot = cache.entry(row).or_default();
            let item = slot.upgrade().unwrap_or_else(|| {
                let item = glib::BoxedAnyObject::new(row);
                slot.set(Some(&item));
                item
            });
            Some(item.upcast())
        }
    }
}

glib::wrapper! {
    pub struct Outline(ObjectSubclass<imp::Outline>) @implements gio::ListModel;
}

impl Outline {
    pub fn new() -> Self {
        glib::Object::new()
    }

    pub fn source(&self, position: u32) -> Option<usize> {
        self.imp()
            .filtered
            .borrow()
            .rows
            .get(position as usize)
            .copied()
    }

    pub fn position(&self, row: usize) -> Option<u32> {
        self.imp()
            .filtered
            .borrow()
            .rows
            .binary_search(&row)
            .ok()
            .map(|p| p as u32)
    }

    pub fn first(&self) -> Option<u32> {
        self.imp().filtered.borrow().first
    }

    // Visits can outlive the open document. Save only explicitly folded
    // source rows, never a copy of the full mask per session.
    pub fn folds(&self) -> Vec<u32> {
        self.imp()
            .folded
            .borrow()
            .iter()
            .enumerate()
            .filter_map(|(i, &folded)| folded.then_some(i as u32))
            .collect()
    }

    pub fn load(&self, index: Option<Arc<Index>>, query: &str, folds: &[u32]) {
        let imp = self.imp();
        let len = index.as_ref().map_or(0, |i| i.toc.len());
        let mut folded = vec![false; len];
        for &row in folds {
            if let Some(value) = folded.get_mut(row as usize) {
                *value = true;
            }
        }
        imp.index.replace(index);
        imp.folded.replace(folded);
        imp.cache.borrow_mut().clear();
        self.filter(query);
    }

    pub fn filter(&self, query: &str) {
        let imp = self.imp();
        let next = imp
            .index
            .borrow()
            .as_ref()
            .map(|i| i.filter_headings(query, &imp.folded.borrow()))
            .unwrap_or_default();
        let old = imp.filtered.replace(next);
        if old.searching != imp.filtered.borrow().searching {
            imp.cache.borrow_mut().clear();
        }
        if !old.rows.is_empty() || self.n_items() > 0 {
            self.items_changed(0, old.rows.len() as u32, self.n_items());
        }
    }

    fn set_folded(&self, position: u32, folded: bool) -> bool {
        let Some(row) = self.source(position) else {
            return false;
        };
        let imp = self.imp();
        let (old_len, new_len) = {
            let Some(index) = imp.index.borrow().clone() else {
                return false;
            };
            let mut filter = imp.filtered.borrow_mut();
            let mut folds = imp.folded.borrow_mut();
            if filter.searching || !index.has_children(row) || folds[row] == folded {
                return false;
            }
            folds[row] = folded;
            let old_len = filter.rows.len();
            *filter = index.filter_headings("", &folds);
            (old_len, filter.rows.len())
        };
        // Only the parent glyph and the visible descendants change.
        // GtkListView reuses bindings when the replacement is the same
        // object, which would leave the previous icon and accessible state.
        imp.cache.borrow_mut().remove(&row);
        self.items_changed(
            position,
            1 + old_len.saturating_sub(new_len) as u32,
            1 + new_len.saturating_sub(old_len) as u32,
        );
        true
    }

    pub fn view(&self, selection: &gtk::SingleSelection) -> gtk::ListView {
        let factory = gtk::SignalListItemFactory::new();
        let model = self.clone();
        factory.connect_setup(move |_, object| {
            let item = object.downcast_ref::<gtk::ListItem>().unwrap();
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 2);
            let arrow = crate::workspace_ui::button("pan-down-symbolic", "Collapse section");
            arrow.add_css_class("flat");
            arrow.set_focusable(false);
            let weak = item.downgrade();
            let outline = model.clone();
            arrow.connect_clicked(move |_| {
                let Some(item) = weak.upgrade() else { return };
                let position = item.position();
                if let Some(row) = outline.source(position) {
                    let folded = outline.imp().folded.borrow()[row];
                    outline.set_folded(position, !folded);
                }
            });
            let slot = gtk::Stack::new();
            slot.add_named(&arrow, Some("action"));
            slot.add_named(
                &gtk::Box::new(gtk::Orientation::Horizontal, 0),
                Some("spacer"),
            );
            line.append(&slot);
            line.append(
                &gtk::Label::builder()
                    .xalign(0.0)
                    .hexpand(true)
                    .wrap(true)
                    .wrap_mode(gtk::pango::WrapMode::WordChar)
                    .lines(3)
                    .ellipsize(gtk::pango::EllipsizeMode::End)
                    .margin_top(7)
                    .margin_bottom(7)
                    .margin_end(8)
                    .build(),
            );
            item.set_child(Some(&line));
        });
        let model = self.clone();
        factory.connect_bind(move |_, object| {
            let item = object.downcast_ref::<gtk::ListItem>().unwrap();
            let Some(row) = model.source(item.position()) else {
                return;
            };
            let imp = model.imp();
            let index = imp.index.borrow();
            let Some(index) = index.as_ref() else { return };
            let heading = &index.toc[row];
            let line = item.child().and_downcast::<gtk::Box>().unwrap();
            let slot = line.first_child().and_downcast::<gtk::Stack>().unwrap();
            let label = line.last_child().and_downcast::<gtk::Label>().unwrap();
            line.set_margin_start(i32::from(heading.level.saturating_sub(1).min(5)) * 12);
            label.set_text(&heading.label);
            i18n_ui::bind_format(
                &label,
                "tooltip-text",
                "Line {line}",
                &[("line", &heading.line.to_string())],
            );
            let branch = index.has_children(row) && !imp.filtered.borrow().searching;
            // Keep the same label gutter for leaves, with no phantom hit target.
            slot.set_visible_child_name(if branch { "action" } else { "spacer" });
            if branch {
                let arrow = slot
                    .child_by_name("action")
                    .and_downcast::<gtk::Button>()
                    .unwrap();
                let folded = imp.folded.borrow()[row];
                let (icon, action) = if folded {
                    ("pan-end-symbolic", "Expand section")
                } else {
                    ("pan-down-symbolic", "Collapse section")
                };
                arrow.set_icon_name(icon);
                arrow.update_state(&[gtk::accessible::State::Expanded(Some(!folded))]);
                i18n_ui::bind(&arrow, "tooltip-text", action);
                i18n_ui::accessible_parts(
                    &arrow,
                    vec![Part::message(action, &[]), Part::literal(&heading.label)],
                    " · ",
                );
            }
        });
        let view = gtk::ListView::new(Some(selection.clone()), Some(factory));
        view.set_single_click_activate(true);
        view.add_css_class("navigation-sidebar");
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let model = self.clone();
        let selection = selection.clone();
        let weak = view.downgrade();
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            use gtk::gdk::Key;
            let Some(view) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if !matches!(key, Key::Left | Key::Right)
                || !(modifiers & gtk::accelerator_get_default_mod_mask()).is_empty()
                || model.imp().filtered.borrow().searching
            {
                return glib::Propagation::Proceed;
            }
            let pos = selection.selected();
            let Some(row) = model.source(pos) else {
                return glib::Propagation::Proceed;
            };
            let left = key == Key::Left;
            let target = if model.set_folded(pos, left) {
                Some(pos)
            } else {
                model.imp().index.borrow().as_ref().and_then(|index| {
                    if left {
                        index.heading_parent(row).and_then(|p| model.position(p))
                    } else {
                        index.has_children(row).then_some(pos + 1)
                    }
                })
            };
            if let Some(target) = target {
                selection.set_selected(target);
                view.scroll_to(target, gtk::ListScrollFlags::FOCUS, None);
            }
            glib::Propagation::Stop
        });
        view.add_controller(keys);
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Heading;
    use serde_json::json;

    #[test]
    fn large_outline_only_materializes_requested_rows() {
        let mut index: Index = serde_json::from_value(json!({
            "name":"large.md", "revision":"r", "sourceBytes":2000000, "sourceLines":100000,
            "pages":[{"start":0,"end":2000000,"line":1,"rows":0,"rowStart":0,"table":null}],
            "toc":[], "tables":[]
        }))
        .unwrap();
        index.toc = (0..100_000)
            .map(|i| Heading {
                id: i,
                level: if i % 100 == 0 { 1 } else { 2 },
                page: 0,
                line: i + 1,
                label: format!("Section {i}"),
            })
            .collect();
        let index = Arc::new(index.validate().unwrap());
        let model = Outline::new();
        model.load(Some(index.clone()), "", &[]);
        assert_eq!(model.n_items(), 100_000);
        assert!(model.imp().cache.borrow().is_empty());
        let parent = model.item(0).unwrap();
        let tail = model.item(99_999).unwrap();
        assert_eq!(model.imp().cache.borrow().len(), 2);
        assert!(model.set_folded(0, true));
        assert_eq!(model.n_items(), 99_901);
        assert_ne!(model.item(0).unwrap(), parent);
        assert_eq!(model.item(99_900).unwrap(), tail);
        let folded = model.folds();
        model.filter("Section 99");
        assert_eq!(model.source(model.first().unwrap()), Some(99));
        assert!(!model.set_folded(0, false));
        model.filter("");
        assert_eq!(model.source(1), Some(100));
        model.load(None, "", &[]);
        assert_eq!(model.n_items(), 0);
        assert!(model.imp().cache.borrow().is_empty());
        assert_eq!(folded, [0]);
        model.load(Some(index), "", &folded);
        assert_eq!(model.position(99_999), Some(99_900));
        assert!(model.set_folded(0, false));
        assert_eq!(model.n_items(), 100_000);
    }
}
