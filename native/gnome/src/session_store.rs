//! GTK section metadata without synthetic/selectable header rows or GTK sorting.
use crate::session_list::Section;
use gtk::{gio, glib, prelude::*, subclass::prelude::*};
use std::cell::RefCell;
mod imp {
    use super::*;
    #[derive(Default)]
    pub struct Store {
        pub rows: RefCell<Vec<glib::BoxedAnyObject>>,
        pub sections: RefCell<Vec<Section>>,
    }
    #[glib::object_subclass]
    impl ObjectSubclass for Store {
        const NAME: &'static str = "StudioSessionSections";
        type Type = super::Store;
        type Interfaces = (gio::ListModel, gtk::SectionModel);
    }
    impl ObjectImpl for Store {}
    impl ListModelImpl for Store {
        fn item_type(&self) -> glib::Type {
            glib::BoxedAnyObject::static_type()
        }
        fn n_items(&self) -> u32 {
            self.rows.borrow().len() as u32
        }
        fn item(&self, position: u32) -> Option<glib::Object> {
            self.rows
                .borrow()
                .get(position as usize)
                .map(|row| row.clone().upcast())
        }
    }
    impl SectionModelImpl for Store {
        fn section(&self, position: u32) -> (u32, u32) {
            let count = self.n_items();
            if position >= count {
                return (count, u32::MAX);
            }
            let sections = self.sections.borrow();
            let index = sections.partition_point(|section| section.end <= position);
            sections.get(index).map_or((0, count), |s| (s.start, s.end))
        }
    }
}
glib::wrapper! {
    pub struct Store(ObjectSubclass<imp::Store>)
        @implements gio::ListModel, gtk::SectionModel;
}
impl Store {
    pub fn new() -> Self {
        glib::Object::new()
    }
    pub fn replace(&self, rows: Vec<glib::BoxedAnyObject>, sections: Vec<Section>) {
        let removed = self.n_items();
        let added = rows.len() as u32;
        self.imp().sections.replace(sections);
        self.imp().rows.replace(rows);
        self.items_changed(0, removed, added);
        if added > 0 {
            self.sections_changed(0, added);
        }
    }
    pub fn same_sections(&self, sections: &[Section]) -> bool {
        self.imp().sections.borrow().as_slice() == sections
    }
    pub fn remove_all(&self) {
        self.replace(Vec::new(), Vec::new());
    }
    pub fn section_info(&self, position: u32) -> Option<Section> {
        let sections = self.imp().sections.borrow();
        let index = sections.partition_point(|section| section.end <= position);
        sections.get(index).cloned()
    }
    pub fn header_factory(&self) -> gtk::SignalListItemFactory {
        let factory = gtk::SignalListItemFactory::new();
        factory.connect_setup(|_, object| {
            let header = object.downcast_ref::<gtk::ListHeader>().unwrap();
            let row = gtk::Box::builder()
                .orientation(gtk::Orientation::Horizontal)
                .spacing(6)
                .margin_top(4)
                .margin_bottom(3)
                .margin_start(12)
                .margin_end(12)
                .accessible_role(gtk::AccessibleRole::Heading)
                .build();
            row.add_css_class("studio-session-section");
            let title = gtk::Label::builder()
                .xalign(0.)
                .hexpand(true)
                .ellipsize(gtk::pango::EllipsizeMode::Middle)
                .build();
            title.add_css_class("caption-heading");
            let count = gtk::Label::new(None);
            count.add_css_class("caption");
            count.add_css_class("dim-label");
            row.append(&title);
            row.append(&count);
            header.set_child(Some(&row));
        });
        let weak = self.downgrade();
        factory.connect_bind(move |_, object| {
            let header = object.downcast_ref::<gtk::ListHeader>().unwrap();
            let Some(section) = weak
                .upgrade()
                .and_then(|store| store.section_info(header.start()))
            else {
                return;
            };
            let row = header.child().unwrap();
            let title = row.first_child().and_downcast::<gtk::Label>().unwrap();
            if section.pinned || section.path.is_empty() {
                crate::i18n_ui::bind(&title, "label", &section.label);
            } else {
                crate::i18n_ui::literal(&title, "label", &section.label);
            }
            row.set_tooltip_text((!section.path.is_empty()).then_some(section.path.as_str()));
            title
                .next_sibling()
                .and_downcast::<gtk::Label>()
                .unwrap()
                .set_text(&(section.end - section.start).to_string());
        });
        factory
    }
}
