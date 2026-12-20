//! Only materialized rows own widgets. Menu actions belong to one snapshot.
use super::*;
use crate::i18n_ui;

pub(super) use crate::action_menu::{action, menu};

fn label(value: &str, lines: i32) -> gtk::Label {
    let label = gtk::Label::builder()
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .lines(lines)
        .xalign(0.0)
        .hexpand(true)
        .build();
    literal(&label, value);
    label
}

impl Panel {
    pub(super) fn bind_row(self: &Rc<Self>, object: &glib::Object) {
        let item = object.downcast_ref::<gtk::ListItem>().unwrap();
        let snapshot = self.snapshot.borrow();
        let Some(s) = snapshot.as_ref() else { return };
        let Some(row) = item
            .item()
            .and_downcast::<gtk::StringObject>()
            .and_then(|v| v.string().parse::<usize>().ok())
            .and_then(|i| s.rows.get(i))
        else {
            return;
        };
        let data = &s.map.items[row.index];
        let current = s.map.current_item_id.as_deref() == Some(&data.id);
        let completed = data.state == "done";

        let container = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        container.add_css_class("studio-map-topic");
        let select = gtk::Button::builder()
            .has_frame(false)
            .hexpand(true)
            .build();
        select.add_css_class("studio-map-select");
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        line.set_margin_start((row.depth.min(8) * 16) as i32);
        let title = label(&data.title, 2);
        let marker = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        marker.set_valign(gtk::Align::Start);
        let status = if completed {
            marker.add_css_class("success");
            marker.append(&crate::studio_icons::message_glyph(
                "activity-completed",
                &title,
            ));
            "Done"
        } else if current {
            let dot = crate::studio_icons::message_glyph("map-current", &title);
            marker.add_css_class("accent");
            marker.append(&dot);
            "Current"
        } else {
            marker.add_css_class("dim-label");
            marker.append(&crate::studio_icons::message_glyph(
                "conversation-response-circle",
                &title,
            ));
            "Incomplete"
        };
        i18n_ui::bind(&marker, "tooltip-text", status);
        i18n_ui::accessible_label(&marker, status);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 3);
        if current {
            container.add_css_class("current");
            title.add_css_class("heading");
            title.add_css_class("accent");
        }
        let first = gtk::SizeGroup::new(gtk::SizeGroupMode::Vertical);
        first.add_widget(&marker);
        first.add_widget(&title);
        body.append(&title);
        if !data.summary.is_empty() {
            let summary = label(&data.summary, 2);
            summary.add_css_class("caption");
            summary.add_css_class("studio-map-summary");
            body.append(&summary);
        }
        line.append(&marker);
        line.append(&body);
        select.set_child(Some(&line));
        i18n_ui::literal_accessible_label(&select, &data.title.replace('\0', "�"));
        let tooltip = format!("{}\n{}", data.title, data.summary);
        select.set_tooltip_text(Some(&tooltip.trim_end().replace('\0', "�")));
        select.update_state(&[gtk::accessible::State::Pressed(if current {
            gtk::AccessibleTristate::True
        } else {
            gtk::AccessibleTristate::False
        })]);
        let activate = action("Set current");
        activate.set_sensitive(!current);
        let done = action("Done");
        done.set_sensitive(!completed);
        let more = menu("Item actions", &[&[&activate, &done]]);
        container.append(&select);
        container.append(&more);
        for (button, complete) in [(&select, false), (&activate, false), (&done, true)] {
            let expected = Arc::downgrade(s);
            let index = row.index;
            let weak = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                if let (Some(panel), Some(snapshot)) = (weak.upgrade(), expected.upgrade()) {
                    panel.change_item(&snapshot, index, complete);
                }
            });
        }
        item.set_child(Some(&container));
    }
}
