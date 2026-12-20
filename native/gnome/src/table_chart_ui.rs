//! In-place native bar charts. The grid stays mounted with its column widths,
//! scroll adjustments, selections and source identity intact.
use crate::{
    adaptive, i18n_ui, language,
    table_chart::{Chart, Selection},
    table_chart_export as export,
};
use adw::prelude::*;
use gtk::{gio, glib};
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
    sync::Arc,
};
type Request = Box<dyn Fn(Option<Selection>)>;

pub(crate) struct View {
    pub stack: gtk::Stack,
    pub button: gtk::Button,
    grid: gtk::ScrolledWindow,
    generation: Cell<u64>,
    page: bool,
    request: OnceCell<Request>,
    selection: Cell<Option<Selection>>,
    vertical: Cell<bool>,
    picker: RefCell<Option<gio::Cancellable>>,
}

impl View {
    pub fn new(grid: &gtk::ScrolledWindow, page: bool) -> Rc<Self> {
        let stack = gtk::Stack::builder()
            .hhomogeneous(false)
            .vhomogeneous(false)
            .vexpand(grid.vexpands())
            .hexpand(true)
            .build();
        stack.add_named(grid, Some("grid"));
        let button = gtk::Button::builder()
            .valign(gtk::Align::Center)
            .sensitive(false)
            .build();
        button.add_css_class("studio-chart-switch");
        let view = Rc::new(Self {
            stack,
            button,
            grid: grid.clone(),
            generation: Cell::new(0),
            page,
            request: OnceCell::new(),
            selection: Cell::new(None),
            vertical: Cell::new(false),
            picker: RefCell::new(None),
        });
        view.reset();
        view
    }

    pub fn connect(self: &Rc<Self>, request: impl Fn(Option<Selection>) + 'static) {
        assert!(self.request.set(Box::new(request)).is_ok());
        let weak = Rc::downgrade(self);
        self.button.connect_clicked(move |_| {
            if let Some(view) = weak.upgrade() {
                if !view.active() {
                    view.vertical.set(false);
                }
                (view.request.get().unwrap())(None);
            }
        });
    }

    pub fn active(&self) -> bool {
        self.stack.visible_child_name().as_deref() == Some("chart")
    }

    pub(super) fn settings(&self) -> Option<(Selection, bool)> {
        self.selection
            .get()
            .map(|selection| (selection, self.vertical.get()))
    }

    pub(super) fn set_vertical(&self, vertical: bool) {
        self.vertical.set(vertical);
    }

    pub fn reset(&self) {
        self.selection.set(None);
        self.cancel_picker();
        self.generation.set(self.generation.get().wrapping_add(1));
        if let Some(child) = self.stack.child_by_name("chart") {
            self.stack.set_visible_child(&self.grid);
            self.stack.remove(&child);
        }
        i18n_ui::bind(&self.button, "label", "Chart");
        if self.page {
            i18n_ui::bind(
                &self.button,
                "tooltip-text",
                "Chart visible columns on this page",
            );
        }
    }

    /// The worker owns only immutable page data. A filter, source or page
    /// change invalidates an in-flight result even if the host stays alive.
    pub fn project(self: &Rc<Self>, work: impl FnOnce() -> Option<Chart> + Send + 'static) {
        let weak = Rc::downgrade(self);
        let generation = self.generation.get();
        self.button.set_sensitive(false);
        glib::MainContext::default().spawn_local(async move {
            let result = gio::spawn_blocking(work).await;
            let Some(view) = weak.upgrade().filter(|v| v.generation.get() == generation) else {
                return;
            };
            view.button.set_sensitive(true);
            if let Ok(chart) = result {
                view.show(chart);
            }
        });
    }

    pub fn show(self: &Rc<Self>, chart: Option<Chart>) {
        self.reset();
        let frame = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let rows = gtk::Box::new(gtk::Orientation::Vertical, 10);
        rows.set_margin_start(14);
        rows.set_margin_end(14);
        rows.set_margin_top(4);
        rows.set_margin_bottom(12);
        if let Some(chart) = chart {
            self.selection.set(Some(chart.selection));
            let chart = Arc::new(chart);
            let heading = gtk::Label::builder()
                .xalign(0.)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .css_classes(["heading"])
                .build();
            let title = single_line(&chart.column);
            let scope = if self.page {
                "{column} · Current page"
            } else if chart.points.len() == 100 {
                "{column} · First 100 values"
            } else if chart.points.len() == 1 {
                "{column} · 1 value"
            } else {
                "{column} · {count} values"
            };
            i18n_ui::bind_format(
                &heading,
                "label",
                scope,
                &[
                    ("column", &title),
                    ("count", &chart.points.len().to_string()),
                ],
            );
            self.tools(&frame, &heading, &chart);
            if chart.points.is_empty() {
                no_data(&rows);
            }
            let vertical = self.vertical.get();
            let plot = gtk::Box::new(
                if vertical {
                    gtk::Orientation::Horizontal
                } else {
                    gtk::Orientation::Vertical
                },
                10,
            );
            rows.append(&plot);
            let signed = chart.points.iter().any(|p| p.value < 0.);
            let labels = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
            let values = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
            for point in &chart.points {
                let row = gtk::Box::new(
                    if vertical {
                        gtk::Orientation::Vertical
                    } else {
                        gtk::Orientation::Horizontal
                    },
                    8,
                );
                let label = gtk::Label::builder()
                    .label(single_line(&point.label))
                    .xalign(0.)
                    .max_width_chars(19)
                    .ellipsize(gtk::pango::EllipsizeMode::End)
                    .build();
                label.set_tooltip_text(Some(&point.label));
                if vertical {
                    label.set_xalign(0.5);
                    label.set_max_width_chars(10);
                    row.set_width_request(58);
                    row.set_hexpand(true);
                } else {
                    labels.add_widget(&label);
                    row.append(&label);
                }
                let ratio = point.value / chart.max_abs;
                if vertical {
                    row.append(&column(ratio, signed));
                } else {
                    let bars = gtk::Box::builder()
                        .homogeneous(true)
                        .hexpand(true)
                        .valign(gtk::Align::Center)
                        .width_request(68)
                        .build();
                    for negative in [true, false] {
                        if negative && !signed {
                            continue;
                        }
                        let bar = gtk::ProgressBar::builder()
                            .inverted(negative)
                            .accessible_role(gtk::AccessibleRole::Presentation)
                            .build();
                        if negative == (ratio < 0.) {
                            bar.set_fraction(ratio.abs().min(1.));
                        }
                        bars.append(&bar);
                    }
                    row.append(&bars);
                }
                let raw = point.value.to_string();
                let number = export::number(point.value);
                let value = gtk::Label::builder()
                    .label(&number)
                    .xalign(1.)
                    .selectable(true)
                    .css_classes(["numeric"])
                    .build();
                value.set_tooltip_text(Some(&raw));
                if vertical {
                    value.set_xalign(0.5);
                    row.prepend(&value);
                    row.append(&label);
                } else {
                    values.add_widget(&value);
                    row.append(&value);
                }
                plot.append(&row);
            }
        } else {
            no_data(&rows);
        }
        let scroll = gtk::ScrolledWindow::builder()
            .child(&rows)
            .vexpand(true)
            .build();
        frame.append(&scroll);
        if !self.grid.vexpands() {
            frame.set_height_request(
                self.grid
                    .height()
                    .clamp(92, crate::table_layout::MAX_HEIGHT),
            );
        }
        self.stack.add_named(&frame, Some("chart"));
        self.stack.set_visible_child(&frame);
        i18n_ui::bind(&self.button, "label", "Grid");
        if self.page {
            i18n_ui::bind(&self.button, "tooltip-text", "Grid");
        }
    }
}

// The native vertical progress trough has a large minimum length. A chart
// column instead follows its viewport, leaving the value and label visible.
fn column(ratio: f64, signed: bool) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_height(54)
        .vexpand(true)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .css_classes(["studio-chart-column"])
        .build();
    area.set_draw_func(move |widget, cr, w, h| {
        let ink = widget.color();
        let width = (w as f64 * 0.54).clamp(6., 42.).round();
        let middle = if signed { (h / 2) as f64 } else { h as f64 };
        let extent = ratio.clamp(-1., 1.) * middle;
        cr.set_source_rgba(
            ink.red() as f64,
            ink.green() as f64,
            ink.blue() as f64,
            0.42,
        );
        cr.rectangle(0., middle - 1., w as f64, 1.);
        let _ = cr.fill();
        cr.set_source_rgba(
            ink.red() as f64,
            ink.green() as f64,
            ink.blue() as f64,
            ink.alpha() as f64,
        );
        cr.rectangle(
            ((w as f64 - width) / 2.).round(),
            middle - extent.max(0.),
            width,
            extent.abs(),
        );
        let _ = cr.fill();
    });
    area
}

fn single_line(text: &str) -> String {
    text.chars()
        .take(160)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn no_data(rows: &gtk::Box) {
    let hint = gtk::Label::builder().wrap(true).xalign(0.).build();
    i18n_ui::bind(
        &hint,
        "label",
        "No numeric column is available for a chart.",
    );
    rows.append(&hint);
}

fn action(button: &impl IsA<gtk::Widget>, name: &str) {
    button.add_css_class("flat");
    i18n_ui::bind(button.as_ref(), "tooltip-text", name);
    i18n_ui::accessible_label(button, name);
}

impl View {
    fn tools(self: &Rc<Self>, rows: &gtk::Box, heading: &gtk::Label, chart: &Arc<Chart>) {
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        heading.set_hexpand(true);
        bar.set_margin_start(14);
        bar.set_margin_end(10);
        bar.set_margin_top(6);
        bar.append(heading);
        let menu = gtk::MenuButton::builder()
            .icon_name("preferences-system-symbolic")
            .build();
        action(&menu, "Chart settings");
        bar.append(&menu);
        let enabled = !chart.points.is_empty();
        let copy = gtk::Button::from_icon_name("edit-copy-symbolic");
        action(&copy, "Copy chart data");
        copy.set_sensitive(enabled);
        let data = chart.clone();
        copy.connect_clicked(move |button| {
            button
                .clipboard()
                .set_text(&export::tsv(&data, &language::tr("Row number")));
        });
        bar.append(&copy);
        let save = gtk::Button::from_icon_name("document-save-symbolic");
        action(&save, "Export chart as SVG…");
        save.set_sensitive(enabled);
        let data = chart.clone();
        let weak = Rc::downgrade(self);
        save.connect_clicked(move |button| {
            if let (Some(view), Some(parent)) =
                (weak.upgrade(), button.root().and_downcast::<gtk::Window>())
            {
                view.save(&parent, data.clone());
            }
        });
        bar.append(&save);
        rows.append(&bar);
        let fields = gtk::Box::new(gtk::Orientation::Vertical, 10);
        fields.set_margin_top(10);
        fields.set_margin_bottom(10);
        fields.set_margin_start(10);
        fields.set_margin_end(10);
        let pop = gtk::Popover::builder().child(&fields).build();
        menu.set_popover(Some(&pop));
        let types = gtk::DropDown::from_strings(&["Horizontal bars", "Vertical columns"]);
        adaptive::ui_string_selector(&types, 18, None);
        let names: Vec<_> = chart
            .fields
            .iter()
            .enumerate()
            .map(|(i, s)| format!("{} · {}", i + 1, single_line(s)))
            .collect();
        let mut refs: Vec<_> = names.iter().map(String::as_str).collect();
        let value = gtk::DropDown::from_strings(&refs);
        let row_name = language::tr("Row number");
        refs.insert(0, &row_name);
        let label = gtk::DropDown::from_strings(&refs);
        for item in [&label, &value] {
            adaptive::string_selector(item, 18);
        }
        for (title, item) in [
            ("Chart type", &types),
            ("Label field", &label),
            ("Value field", &value),
        ] {
            let group = gtk::Box::new(gtk::Orientation::Vertical, 4);
            let text = gtk::Label::builder()
                .xalign(0.)
                .css_classes(["caption", "dim-label"])
                .build();
            i18n_ui::bind(&text, "label", title);
            i18n_ui::accessible_label(item, title);
            group.append(&text);
            group.append(item);
            fields.append(&group);
        }
        let apply = gtk::Button::builder()
            .halign(gtk::Align::End)
            .css_classes(["suggested-action"])
            .build();
        i18n_ui::bind(&apply, "label", "Update chart");
        fields.append(&apply);
        let weak = Rc::downgrade(self);
        let generation = self.generation.get();
        let selection = chart.selection;
        let vertical = self.vertical.get();
        let initial = (types.clone(), label.clone(), value.clone());
        pop.connect_show(move |_| {
            initial.0.set_selected(vertical as u32);
            initial
                .1
                .set_selected(selection.label.map_or(0, |i| i as u32 + 1));
            initial.2.set_selected(selection.value as u32);
        });
        let popup = pop.downgrade();
        apply.connect_clicked(move |_| {
            if let Some(pop) = popup.upgrade() {
                pop.popdown();
            }
            if let Some(view) = weak
                .upgrade()
                .filter(|v| v.generation.get() == generation && v.button.is_sensitive())
            {
                let choice = Selection {
                    value: value.selected() as usize,
                    label: (label.selected() as usize).checked_sub(1),
                };
                view.vertical.set(types.selected() == 1);
                view.button.grab_focus();
                (view.request.get().unwrap())(Some(choice));
            }
        });
    }

    fn cancel_picker(&self) {
        if let Some(picker) = self.picker.take() {
            picker.cancel();
        }
    }

    fn save(self: &Rc<Self>, parent: &gtk::Window, chart: Arc<Chart>) {
        if self.picker.borrow().is_some() {
            return;
        }
        let chooser = gtk::FileDialog::builder().initial_name("chart.svg").build();
        i18n_ui::bind(&chooser, "title", "Export chart as SVG");
        let cancel = gio::Cancellable::new();
        self.picker.replace(Some(cancel.clone()));
        let weak = Rc::downgrade(self);
        let generation = self.generation.get();
        let window = parent.downgrade();
        let vertical = self.vertical.get();
        chooser.save(Some(parent), Some(&cancel), move |result| {
            let Some(view) = weak.upgrade().filter(|v| v.generation.get() == generation) else {
                return;
            };
            view.picker.take();
            let Some(parent) = window.upgrade() else {
                return;
            };
            let path = match result {
                Ok(file) => file.path(),
                Err(e)
                    if e.matches(gtk::DialogError::Dismissed)
                        || e.matches(gtk::DialogError::Cancelled)
                        || e.matches(gio::IOErrorEnum::Cancelled) =>
                {
                    return
                }
                Err(_) => None,
            };
            let Some(path) = path else {
                failure(&parent);
                return;
            };
            let hold = parent.application().map(|app| app.hold());
            glib::MainContext::default().spawn_local(async move {
                let _hold = hold;
                let result =
                    gio::spawn_blocking(move || export::save(&chart, vertical, &path)).await;
                if !matches!(result, Ok(Ok(()))) && parent.is_visible() {
                    failure(&parent);
                }
            });
        });
    }
}
impl Drop for View {
    fn drop(&mut self) {
        self.cancel_picker();
    }
}
fn failure(parent: &gtk::Window) {
    let dialog = adw::AlertDialog::builder().build();
    i18n_ui::bind(&dialog, "heading", "Could not export chart");
    i18n_ui::bind(
        &dialog,
        "body",
        "Choose a new .svg filename in a writable local folder.",
    );
    dialog.add_response("close", "Close");
    i18n_ui::response(&dialog, "close", "Close");
    dialog.present(Some(parent));
}
