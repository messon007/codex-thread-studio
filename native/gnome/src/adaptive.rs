//! Shared native layout primitives. Leave measuring/wrapping to libadwaita.
use adw::prelude::*;

/// A toolbar retains its order and wraps before squeezing labels to ellipses.
/// Flexible labels/selectors consume spare space; short action-only lines align right.
pub fn toolbar(spacing: i32) -> adw::WrapBox {
    adw::WrapBox::builder()
        .child_spacing(spacing)
        .line_spacing(6)
        .wrap_policy(adw::WrapPolicy::Natural)
        .justify(adw::JustifyMode::None)
        .align(1.0)
        .build()
}

/// Keep all four navigation buttons on one row. Let a localized page
/// notice wrap within the remaining space, or move the group as a whole.
pub fn text_pager() -> (adw::WrapBox, gtk::Label, gtk::Box) {
    let bar = toolbar(4);
    bar.set_wrap_policy(adw::WrapPolicy::Minimum);
    let label = gtk::Label::builder()
        .xalign(0.0)
        .hexpand(true)
        .wrap(true)
        .width_chars(10)
        .build();
    label.add_css_class("caption");
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    buttons.set_valign(gtk::Align::Center);
    bar.append(&label);
    bar.append(&buttons);
    (bar, label, buttons)
}

/// Keep the selected value compact without truncating model IDs or popup text.
pub fn string_selector(dropdown: &gtk::DropDown, characters: i32) {
    string_selector_impl(dropdown, characters, SelectorLabels::Literal);
}

#[derive(Clone, Copy)]
enum SelectorLabels {
    Literal,
    Ui(Option<&'static str>),
    DefaultFirst(&'static str),
}

impl SelectorLabels {
    fn key(self, position: u32, text: &str) -> Option<String> {
        match self {
            Self::Literal => None,
            Self::DefaultFirst(default) => {
                (position == 0 && text.is_empty()).then(|| default.to_owned())
            }
            Self::Ui(None) => Some(text.to_owned()),
            Self::Ui(Some(context)) => Some(format!("{context}\u{4}{text}")),
        }
    }
}

/// Row zero inherits a value. Display its literal ID on the closed control,
/// but identify inheritance in the menu so it differs from an explicit pick.
pub fn provider_selector(dropdown: &gtk::DropDown, characters: i32, default: &'static str) {
    string_selector_impl(dropdown, characters, SelectorLabels::DefaultFirst(default));
}
/// UI-owned choices keep the same bounded/wrapped popup and selection marker.
/// Use provider_selector for a UI default followed by provider identifiers.
pub fn ui_string_selector(
    dropdown: &gtk::DropDown,
    characters: i32,
    context: Option<&'static str>,
) {
    string_selector_impl(dropdown, characters, SelectorLabels::Ui(context));
}
fn string_selector_impl(dropdown: &gtk::DropDown, characters: i32, labels: SelectorLabels) {
    fn factory(characters: i32, popup: bool, labels: SelectorLabels) -> gtk::SignalListItemFactory {
        let factory = gtk::SignalListItemFactory::new();
        factory.connect_setup(move |_, object| {
            let item = object.downcast_ref::<gtk::ListItem>().unwrap();
            let label = gtk::Label::builder()
                .xalign(0.0)
                .width_chars(if popup {
                    1
                } else if characters >= 20 {
                    8
                } else {
                    4
                })
                .max_width_chars(characters)
                .wrap(popup)
                .wrap_mode(gtk::pango::WrapMode::WordChar)
                .ellipsize(if popup {
                    gtk::pango::EllipsizeMode::None
                } else {
                    gtk::pango::EllipsizeMode::End
                })
                .build();
            if popup {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                label.set_hexpand(true);
                row.append(&label);
                let selected = gtk::Image::from_icon_name("object-select-symbolic");
                selected.set_valign(gtk::Align::Start);
                selected.set_margin_top(3);
                selected.set_opacity(if item.is_selected() { 1.0 } else { 0.0 });
                row.append(&selected);
                let weak = selected.downgrade();
                item.connect_selected_notify(move |item| {
                    if let Some(selected) = weak.upgrade() {
                        selected.set_opacity(if item.is_selected() { 1.0 } else { 0.0 });
                    }
                });
                item.set_child(Some(&row));
            } else {
                item.set_child(Some(&label));
            }
        });
        factory.connect_bind(move |_, object| {
            let item = object.downcast_ref::<gtk::ListItem>().unwrap();
            let child = item.child().unwrap();
            let label = child
                .clone()
                .downcast::<gtk::Label>()
                .ok()
                .or_else(|| child.first_child().and_downcast::<gtk::Label>())
                .unwrap();
            let text = item
                .item()
                .and_downcast::<gtk::StringObject>()
                .map(|s| s.string())
                .unwrap_or_default();
            let key = labels.key(item.position(), &text);
            let inherited = match labels {
                SelectorLabels::DefaultFirst(default)
                    if item.position() == 0 && !text.is_empty() =>
                {
                    Some(default)
                }
                _ => None,
            };
            if popup && matches!(labels, SelectorLabels::DefaultFirst(_)) {
                // GtkDropDown can size its popover from the compact selection
                // alone. Give the menu its own font-relative minimum, bounded
                // for narrow screens. Longer identifiers can still wrap.
                let prefix = inherited.map_or(0, |s| s.len() + 3);
                let width = prefix + text.chars().take(32).count();
                label.set_width_chars(width.clamp(16, 32) as i32);
            }
            for property in ["label", "tooltip-text"] {
                if let Some(default) = inherited.filter(|_| popup || property == "tooltip-text") {
                    use crate::i18n_ui::{bind_parts, Part};
                    bind_parts(
                        &label,
                        property,
                        vec![Part::message(default, &[]), Part::literal(text.as_str())],
                        " · ",
                    );
                } else if let Some(key) = key.as_deref() {
                    crate::i18n_ui::bind(&label, property, key);
                } else {
                    crate::i18n_ui::literal(&label, property, &text);
                }
            }
        });
        factory
    }
    dropdown.set_factory(Some(&factory(characters, false, labels)));
    dropdown.set_list_factory(Some(&factory(64, true, labels)));
    dropdown.set_valign(gtk::Align::Center);
}

#[test]
fn provider_identifiers_stay_literal_even_when_they_match_a_label() {
    let labels = SelectorLabels::DefaultFirst("Default model");
    assert_eq!(labels.key(0, "").as_deref(), Some("Default model"));
    assert_eq!(labels.key(0, "High"), None);
    assert_eq!(labels.key(1, "Default model"), None);
    assert_eq!(labels.key(1, "High"), None);
    assert_eq!(labels.key(2, "Search results {count} 中文"), None);
}

/// Keep linked mode buttons usable with large fonts in a narrow document pane.
pub fn compact_button(button: &impl IsA<gtk::Button>) {
    let button = button.as_ref();
    if let Some(label) = button.child().and_downcast::<gtk::Label>() {
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_width_chars(1);
        button.set_tooltip_text(button.label().as_deref());
    }
}
