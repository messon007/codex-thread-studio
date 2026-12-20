//! Shared first row for the auxiliary pane. Panel Close belongs to the tool,
//! while the window's decoration buttons always live at the outer edge.
use crate::i18n_ui;
use adw::prelude::*;
use gtk::glib;

// Keyboard and accessibility activation normally queues a delayed GtkButton
// click for animation. This pane can already belong to a different session
// when it fires. Close synchronously, just like pointer release.
mod close_button {
    use super::*;
    use gtk::subclass::prelude::*;

    #[derive(Default)]
    pub struct CloseButton;
    #[glib::object_subclass]
    impl ObjectSubclass for CloseButton {
        const NAME: &'static str = "StudioWorkspaceCloseButton";
        type Type = super::WorkspaceCloseButton;
        type ParentType = gtk::Button;
    }
    impl ObjectImpl for CloseButton {}
    impl WidgetImpl for CloseButton {}
    impl ButtonImpl for CloseButton {
        fn activate(&self) {
            self.obj().emit_clicked();
        }
    }
}
glib::wrapper! {
    pub struct WorkspaceCloseButton(ObjectSubclass<close_button::CloseButton>)
        @extends gtk::Button, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Actionable;
}

pub fn close_button() -> gtk::Button {
    glib::Object::builder::<WorkspaceCloseButton>()
        .property("icon-name", "window-close-symbolic")
        .build()
        .upcast()
}

/// Capture handlers must leave candidate navigation to the input method.
pub fn search_preedit(entry: &gtk::SearchEntry) -> std::rc::Rc<std::cell::Cell<bool>> {
    let composing = std::rc::Rc::new(std::cell::Cell::new(false));
    if let Some(text) = entry.delegate().and_downcast::<gtk::Text>() {
        let active = composing.clone();
        text.connect_preedit_changed(move |_, s| active.set(!s.is_empty()));
    }
    composing
}

pub fn step_result(current: u32, count: u32, forward: bool) -> Option<u32> {
    if count == 0 {
        return None;
    }
    Some(if current >= count {
        if forward {
            0
        } else {
            count - 1
        }
    } else if forward {
        (current + 1) % count
    } else if current == 0 {
        count - 1
    } else {
        current - 1
    })
}

#[test]
fn keyboard_result_navigation_wraps_without_a_selection() {
    let none = gtk::INVALID_LIST_POSITION;
    assert_eq!(step_result(none, 0, true), None);
    assert_eq!(step_result(none, 3, true), Some(0));
    assert_eq!(step_result(none, 3, false), Some(2));
    assert_eq!(step_result(0, 3, false), Some(2));
    assert_eq!(step_result(2, 3, true), Some(0));
    assert_eq!(step_result(0, 1, true), Some(0));
    assert_eq!(step_result(1, 3, false), Some(0));
}

/// The focused pane owns Ctrl+F. Leave combinations such as the global
/// Ctrl+Shift+F and unrelated accelerators to the window.
pub fn bind_find(pane: &impl IsA<gtk::Widget>, open: impl Fn() + 'static) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, modifiers| {
        if matches!(key, gtk::gdk::Key::f | gtk::gdk::Key::F)
            && modifiers & gtk::accelerator_get_default_mod_mask()
                == gtk::gdk::ModifierType::CONTROL_MASK
        {
            open();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    pane.add_controller(keys);
}

// GtkBox distributes spare width across children incrementally. A selector
// between its compact and full sizes cannot use that space. Give each
// collapsible group either its compact or its entire measured size.
mod layout {
    use super::*;
    use gtk::subclass::prelude::*;

    #[derive(Default)]
    pub struct HeaderLayout;

    #[glib::object_subclass]
    impl ObjectSubclass for HeaderLayout {
        const NAME: &'static str = "StudioWorkspaceHeaderLayout";
        type Type = super::HeaderLayout;
        type ParentType = gtk::LayoutManager;
    }
    impl ObjectImpl for HeaderLayout {}

    fn children(widget: &gtk::Widget) -> Vec<gtk::Widget> {
        let mut current = widget.first_child();
        std::iter::from_fn(|| {
            let child = current.take()?;
            current = child.next_sibling();
            Some(child)
        })
        .filter(|w| w.should_layout())
        .collect()
    }

    impl LayoutManagerImpl for HeaderLayout {
        fn measure(
            &self,
            widget: &gtk::Widget,
            orientation: gtk::Orientation,
            _: i32,
        ) -> (i32, i32, i32, i32) {
            let children = children(widget);
            let horizontal = orientation == gtk::Orientation::Horizontal;
            let gaps = GAP * (children.len() as i32 - 1).max(0);
            let mut min = if horizontal { gaps } else { 0 };
            let mut natural = min;
            for child in children {
                let (a, b, _, _) = child.measure(orientation, -1);
                if horizontal {
                    min += a;
                    natural += b;
                } else {
                    min = min.max(a);
                    natural = natural.max(b);
                }
            }
            (min, natural, -1, -1)
        }
        fn allocate(&self, widget: &gtk::Widget, width: i32, height: i32, _: i32) {
            let children = children(widget);
            let sizes: Vec<_> = children
                .iter()
                .map(|child| {
                    let (min, natural, _, _) = child.measure(gtk::Orientation::Horizontal, -1);
                    let role = if child.has_css_class("studio-pane-modes") {
                        Role::Modes
                    } else if child.has_css_class("studio-pane-actions") {
                        Role::Actions
                    } else if child.has_css_class("studio-pane-identity")
                        || child.is::<gtk::Label>()
                    {
                        Role::Title
                    } else {
                        Role::Fixed
                    };
                    (role, min, natural)
                })
                .collect();
            let rtl = widget.direction() == gtk::TextDirection::Rtl;
            let mut x = 0;
            for (child, w) in children.iter().zip(widths(&sizes, width)) {
                let start = if rtl { width - x - w } else { x };
                child.size_allocate(&gtk::Allocation::new(start, 0, w, height), -1);
                x += w + GAP;
            }
        }
    }

    const GAP: i32 = 2;
    #[derive(PartialEq, Clone, Copy)]
    enum Role {
        Title,
        Fixed,
        Modes,
        Actions,
    }

    fn widths(items: &[(Role, i32, i32)], width: i32) -> Vec<i32> {
        let mut values: Vec<_> = items.iter().map(|&(_, min, _)| min).collect();
        let mut free = width - GAP * (items.len() as i32 - 1).max(0) - values.iter().sum::<i32>();
        let title = items.iter().position(|v| v.0 == Role::Title);
        for role in [Role::Fixed, Role::Title, Role::Modes, Role::Actions] {
            for (i, &(kind, min, natural)) in items.iter().enumerate() {
                if kind != role {
                    continue;
                }
                let extra = natural - min;
                if matches!(role, Role::Modes | Role::Actions) && extra > free {
                    continue;
                }
                let delta = free.clamp(0, extra);
                values[i] += delta;
                free -= delta;
            }
        }
        if let Some(i) = title {
            values[i] += free.max(0);
        }
        values
    }

    #[test]
    fn spare_width_returns_to_the_title_until_a_whole_group_fits() {
        use Role::*;
        let items = [
            (Title, 20, 50),
            (Modes, 32, 120),
            (Actions, 32, 250),
            (Fixed, 32, 32),
        ];
        assert_eq!(widths(&items, 200), [98, 32, 32, 32]);
        assert_eq!(widths(&items, 310), [120, 120, 32, 32]);
        assert_eq!(widths(&items, 500), [92, 120, 250, 32]);
    }
}
glib::wrapper! {
    pub struct HeaderLayout(ObjectSubclass<layout::HeaderLayout>) @extends gtk::LayoutManager;
}

pub fn label() -> gtk::Label {
    gtk::Label::builder()
        .xalign(0.0)
        .hexpand(true)
        .max_width_chars(6)
        .ellipsize(gtk::pango::EllipsizeMode::Middle)
        .css_classes(["heading"])
        .build()
}

pub fn row() -> gtk::Box {
    gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(2)
        .valign(gtk::Align::Center)
        .hexpand(true)
        .css_classes(["studio-pane-row"])
        .build()
}

/// Keep the model title object used by the viewer and its translation bindings.
/// A left-aligned label pair avoids the symmetric blank rails of a window title.
pub fn identity(model: &adw::WindowTitle) -> gtk::Box {
    let title = label();
    let subtitle = path_label();
    model
        .bind_property("title", &title, "label")
        .sync_create()
        .build();
    model
        .bind_property("subtitle", &subtitle, "label")
        .sync_create()
        .build();
    labels(&title, &subtitle)
}

// Keep the containing directory distinct from the file name. This is
// display-only. Never canonicalize paths on GTK or alter the request path.
pub(crate) fn file_identity<'a>(
    path: &'a str,
    root: Option<&'a str>,
) -> (&'a str, &'a str, String) {
    use std::path::Path;
    let file = Path::new(path);
    let root = root.map(Path::new);
    let parent = file.parent().unwrap_or(Path::new(""));
    let directory = root
        .and_then(|base| parent.strip_prefix(base).ok())
        .unwrap_or(parent);
    let directory = if directory.as_os_str().is_empty() {
        root.and_then(Path::file_name)
            .and_then(|v| v.to_str())
            .unwrap_or("")
    } else {
        directory.to_str().unwrap_or("")
    };
    let name = file.file_name().and_then(|v| v.to_str()).unwrap_or(path);
    let full = root.map_or_else(
        || path.to_owned(),
        |base| base.join(file).display().to_string(),
    );
    (name, directory, full)
}

/// Shared native file identity. Keep complete paths out of the visible
/// second line and expose them on both labels for hover and assistive tools.
pub(crate) struct FileHeading {
    pub widget: gtk::Box,
    pub name: gtk::Label,
    pub detail: gtk::Label,
}
impl FileHeading {
    pub fn new(initial: &str) -> Self {
        let name = label();
        let detail = path_label();
        name.set_label(initial);
        let widget = labels(&name, &detail);
        Self {
            widget,
            name,
            detail,
        }
    }
    pub fn file(&self, root: Option<&str>, path: &str, display_name: Option<&str>) {
        let (name, directory, full) = file_identity(path, root);
        i18n_ui::literal(&self.name, "label", display_name.unwrap_or(name));
        i18n_ui::literal(&self.detail, "label", directory);
        for label in [&self.name, &self.detail] {
            label.set_tooltip_text(Some(&full));
        }
    }
    pub fn metadata(
        &self,
        title: &str,
        subtitle: &str,
        title_key: Option<&str>,
        subtitle_key: Option<&str>,
    ) {
        for (label, text, key) in [
            (&self.name, title, title_key),
            (&self.detail, subtitle, subtitle_key),
        ] {
            if let Some(key) = key {
                i18n_ui::bind(label, "label", key);
            } else {
                i18n_ui::literal(label, "label", text);
            }
            // The previous file's name may equal the incoming title.
            label.set_tooltip_text(Some(&label.text()));
        }
    }
}

pub fn path_label() -> gtk::Label {
    let path = label();
    path.set_css_classes(&["caption", "dim-label"]);
    path
}

pub fn labels(title: &gtk::Label, path: &gtk::Label) -> gtk::Box {
    let column = gtk::Box::new(gtk::Orientation::Vertical, 1);
    column.add_css_class("studio-pane-identity");
    column.set_margin_end(3);
    column.set_hexpand(true);
    for text in [title, path] {
        text.bind_property("label", text, "tooltip-text")
            .sync_create()
            .build();
        column.append(text);
    }
    column
}

pub fn finish(row: &gtk::Box) -> gtk::WindowHandle {
    let controls = gtk::WindowControls::new(gtk::PackType::End);
    controls.add_css_class("studio-window-controls");
    controls.set_margin_start(3);
    row.append(&controls);
    embedded(row)
}

pub fn embedded(row: &gtk::Box) -> gtk::WindowHandle {
    // Only inspect our own row and identity column. Share the first line
    // with controls and leave system decoration buttons centered vertically.
    let mut child = row.first_child();
    let first = gtk::SizeGroup::new(gtk::SizeGroupMode::Vertical);
    let mut buttons = Vec::new();
    let mut paired = false;
    while let Some(item) = child {
        child = item.next_sibling();
        if item.has_css_class("studio-pane-identity") {
            if let Some(title) = item.first_child() {
                first.add_widget(&title);
                paired = true;
            }
        } else if !item.is::<gtk::WindowControls>() {
            buttons.push(item);
        }
    }
    if buttons
        .iter()
        .any(|w| w.has_css_class("studio-pane-actions") || w.has_css_class("studio-pane-modes"))
    {
        row.set_layout_manager(Some(glib::Object::new::<HeaderLayout>()));
    }
    if paired {
        for control in buttons {
            first.add_widget(&control);
            control.set_valign(gtk::Align::Start);
        }
    }
    let handle = gtk::WindowHandle::new();
    handle.add_css_class("studio-header");
    handle.add_css_class("studio-pane-header");
    handle.set_child(Some(row));
    handle
}

/// Let GTK compare localized natural widths to the actual allocation, including
/// the system decoration layout and enlarged fonts. The compact menu invokes
/// the same controls, never a second implementation of a viewer command.
#[allow(deprecated)]
pub fn actions(full: &gtk::Box) -> adw::Squeezer {
    overflow(full, "view-more-symbolic", "More actions")
}
#[allow(deprecated)]
pub fn mode_selector(full: &gtk::Box) -> adw::Squeezer {
    overflow(full, "view-dual-symbolic", "Reading mode")
}
#[allow(deprecated)]
fn overflow(full: &gtk::Box, icon: &str, name: &str) -> adw::Squeezer {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let popover = gtk::Popover::builder().child(&body).build();
    let more = gtk::MenuButton::builder()
        .icon_name(icon)
        .popover(&popover)
        .css_classes(["flat"])
        .build();
    i18n_ui::bind(&more, "tooltip-text", name);
    i18n_ui::accessible_label(&more, name);
    fn add(body: &gtk::Box, popover: &gtk::Popover, group: &gtk::Widget) {
        let mut child = group.first_child();
        while let Some(item) = child {
            child = item.next_sibling();
            if item.is::<gtk::Box>() {
                let nested = gtk::Box::new(gtk::Orientation::Vertical, 2);
                item.bind_property("visible", &nested, "visible")
                    .sync_create()
                    .build();
                add(&nested, popover, &item);
                body.append(&nested);
            } else if let Some(button) = item.downcast_ref::<gtk::Button>() {
                // Mirror the source control's state for assistive technology too.
                // A one-way binding keeps activation in the original viewer.
                let toggle = button.downcast_ref::<gtk::ToggleButton>();
                let proxy = if let Some(toggle) = toggle {
                    let proxy = gtk::ToggleButton::new();
                    toggle
                        .bind_property("active", &proxy, "active")
                        .sync_create()
                        .build();
                    proxy.upcast::<gtk::Button>()
                } else {
                    gtk::Button::new()
                };
                proxy.add_css_class("flat");
                let label = gtk::Label::builder().xalign(0.0).build();
                let property = if button.label().is_some() {
                    "label"
                } else {
                    "tooltip-text"
                };
                button
                    .bind_property(property, &label, "label")
                    .sync_create()
                    .build();
                let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                if let Some(toggle) = toggle {
                    // Keep a stable icon column when the selection changes.
                    let check = gtk::Image::from_icon_name("object-select-symbolic");
                    toggle
                        .bind_property("active", &check, "opacity")
                        .transform_to(|_, active: bool| Some(if active { 1.0_f64 } else { 0.0 }))
                        .sync_create()
                        .build();
                    line.append(&check);
                } else if button.icon_name().is_some() {
                    let icon = gtk::Image::new();
                    button
                        .bind_property("icon-name", &icon, "icon-name")
                        .sync_create()
                        .build();
                    line.append(&icon);
                }
                line.append(&label);
                proxy.set_child(Some(&line));
                let weak = proxy.downgrade();
                label.connect_label_notify(move |label| {
                    if let Some(proxy) = weak.upgrade() {
                        i18n_ui::literal_accessible_label(&proxy, &label.label());
                    }
                });
                i18n_ui::literal_accessible_label(&proxy, &label.label());
                for prop in ["visible", "sensitive"] {
                    button
                        .bind_property(prop, &proxy, prop)
                        .sync_create()
                        .build();
                }
                let source = button.downgrade();
                let popup = popover.downgrade();
                proxy.connect_clicked(move |proxy| {
                    if let Some(popup) = popup.upgrade() {
                        popup.popdown();
                    }
                    if let Some(source) = source.upgrade() {
                        if source.is_sensitive() {
                            source.emit_clicked();
                        }
                        // Reselecting a grouped mode or vetoing a change leaves
                        // the source unchanged, so no notify signal is sent.
                        if let (Some(source), Some(proxy)) = (
                            source.downcast_ref::<gtk::ToggleButton>(),
                            proxy.downcast_ref::<gtk::ToggleButton>(),
                        ) {
                            proxy.set_active(source.is_active());
                        }
                    }
                });
                body.append(&proxy);
            }
        }
    }
    add(&body, &popover, full.upcast_ref());
    let squeezer = adw::Squeezer::new();
    squeezer.add_css_class(if name == "Reading mode" {
        "studio-pane-modes"
    } else {
        "studio-pane-actions"
    });
    squeezer.set_halign(gtk::Align::End);
    squeezer.set_hexpand(false);
    squeezer.set_xalign(1.0);
    squeezer.set_switch_threshold_policy(if name == "Reading mode" {
        adw::FoldThresholdPolicy::Minimum
    } else {
        adw::FoldThresholdPolicy::Natural
    });
    squeezer.set_valign(gtk::Align::Center);
    squeezer.add(full);
    squeezer.add(&more);
    squeezer
}

/// A lazily mounted workspace, kept alive across tool switches. Hosts provide
/// teardown, while each editor owns its busy/dirty and discard decisions.
pub struct Panel {
    pub widget: adw::BreakpointBin,
    pub heading: adw::WindowTitle,
    pub on_close: std::cell::RefCell<Option<Box<dyn Fn()>>>,
    can_close: std::cell::Cell<bool>,
    guard: std::cell::RefCell<Option<Box<dyn Fn()>>>,
}

impl Panel {
    pub fn new(heading: &adw::WindowTitle) -> Self {
        let widget = adw::BreakpointBin::builder()
            .width_request(310)
            .height_request(320)
            .build();
        widget
            .upcast_ref::<gtk::Widget>()
            .set_accessible_role(gtk::AccessibleRole::Region);
        let weak = widget.downgrade();
        heading.connect_title_notify(move |title| {
            if let Some(widget) = weak.upgrade() {
                crate::i18n_ui::literal_accessible_label(&widget, &title.title());
            }
        });
        crate::i18n_ui::literal_accessible_label(&widget, &heading.title());
        Self {
            widget,
            heading: heading.clone(),
            on_close: Default::default(),
            can_close: true.into(),
            guard: Default::default(),
        }
    }
    pub fn guard(&self, f: impl Fn() + 'static) {
        self.guard.replace(Some(Box::new(f)));
    }
    pub fn set_can_close(&self, close: bool) {
        self.can_close.set(close);
    }
    pub fn can_close(&self) -> bool {
        self.can_close.get()
    }
    pub fn close(&self) {
        if self.can_close() {
            self.force_close();
        } else if let Some(guard) = self.guard.borrow().as_ref() {
            guard();
        }
    }
    pub fn force_close(&self) {
        // Dropping the focused GtkText along with its stack page loses IM
        // preedit/focus-out events. Relinquish focus before the page is removed.
        if let Some(root) = self.widget.root() {
            if root
                .focus()
                .is_some_and(|focus| focus.is_ancestor(&self.widget))
            {
                root.set_focus(gtk::Widget::NONE);
            }
        }
        let close = self.on_close.take();
        if let Some(close) = close {
            close();
        }
    }
}
