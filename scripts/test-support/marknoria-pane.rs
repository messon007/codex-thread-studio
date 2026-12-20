//! Exercise Studio's native document frame with the pinned, separately
//! compiled GTK widget. Only public SDK events and commands cross this seam.
use codex_thread_studio_gnome::sdk_host::{self, Access, FindBar, Footer, Header};
use marknoria_gtk::{
    Lifecycle, ReaderChrome, ReaderEvent, ReaderState, ReaderWidget, Subscription,
    gtk::{self, prelude::*},
    reader::View,
};
use std::{cell::Cell, rc::Rc};

// Translate owned controls via the public SDK. Restoring its default
// messages also removes every translation from the previous locale.
pub fn set_language(reader: &ReaderWidget, locale: &str) -> Result<(), String> {
    let mut messages = marknoria_gtk::UiMessages::default();
    if locale != "zh-CN" {
        return reader.set_ui_messages(messages).map_err(|e| e.to_string());
    }
    messages.locale = locale.into();
    for (key, source) in [
        ("Previous table rows", "Previous table page"),
        ("Next table rows", "Next table page"),
        ("Chart", "Chart"),
        ("Full width", "Full width"),
        ("Wrap table cell text", "Wrap table cells"),
        ("Visible columns", "Visible columns"),
        ("Search columns", "Find column…"),
        ("Select all", "Select all"),
        ("Clear", "Clear selection"),
        ("Reset widths", "Reset column widths"),
        ("Apply", "Apply"),
        ("Contents", "Table of contents"),
        ("Close Contents", "Close document outline"),
        ("No headings match this filter", "No matching sections"),
    ] {
        messages.messages.insert(key.into(), sdk_host::tr(source));
    }
    for (key, text) in [
        ("Columns", "列"),
        ("{count} columns selected", "已选 {count} 列"),
        (
            "{count} columns selected · not applied",
            "已选 {count} 列 · 尚未应用",
        ),
        ("Filter all headings…", "筛选所有标题…"),
        (
            "Filter headings throughout the document",
            "在整篇文档中筛选标题",
        ),
        ("Loading headings…", "正在加载标题…"),
        ("Filtering headings…", "正在筛选标题…"),
        ("Open a document to view its headings", "打开文档后查看目录"),
        ("This document has no headings", "此文档没有标题"),
        (
            "Use at most 256 UTF-8 bytes on one line",
            "请输入单行文本，限 256 个 UTF-8 字节",
        ),
        ("Copy cell", "复制单元格"),
        ("Table {table}", "表格 {table}"),
        (
            "{first}–{last} of {total} rows",
            "{first}–{last} / {total} 行",
        ),
        ("Table page · press Enter to go", "表格页码，按回车跳转"),
        ("Query the complete table with SQL", "使用 SQL 查询整个表格"),
    ] {
        messages.messages.insert(key.into(), text.into());
    }
    reader.set_ui_messages(messages).map_err(|e| e.to_string())
}

pub struct Pane {
    pub widget: gtk::Box,
    pub header: Header,
    pub footer: Footer,
    pub search: FindBar,
    pub chrome: ReaderChrome,
    pub(crate) reader: ReaderWidget,
    syncing: Cell<bool>,
    pending_view: Cell<Option<marknoria_gtk::RequestId>>,
}

impl Pane {
    pub fn mount(reader: &ReaderWidget, name: &str, folder: &str) -> (Rc<Self>, Subscription) {
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
        widget.add_css_class("studio-sdk-reader");
        let header = Header::append(&widget, Access::Snapshot);
        // Only display the host's file identity. The worker sees a random
        // private filename for the lifetime of the snapshot.
        header.title.set_label(name);
        header.path_label.set_label(folder);
        let search = FindBar::new("Search document", 256);
        widget.append(&search.bar);
        let chrome = ReaderChrome::new(reader);
        chrome.set_identity_visible(false);
        reader.widget().set_vexpand(true);
        widget.append(reader.widget());
        let footer = Footer::append(&widget);
        let pane = Rc::new(Self {
            widget,
            header,
            footer,
            search,
            chrome,
            reader: reader.clone(),
            syncing: Cell::new(false),
            pending_view: Cell::new(None),
        });
        pane.wire();
        pane.sync(&reader.state());
        let weak = Rc::downgrade(&pane);
        let sub = reader.subscribe(move |event| {
            let Some(pane) = weak.upgrade() else { return };
            match event {
                ReaderEvent::StateChanged(state) => {
                    if state.lifecycle != Lifecycle::Ready {
                        pane.pending_view.set(None);
                    }
                    pane.sync(&state);
                }
                // A source cell is restored by a component operation. It
                // can paint Preview without publishing a new busy state.
                // Acknowledge only our own request, then read live state:
                // late replies must never restore an obsolete view.
                ReaderEvent::Completed { context, .. }
                | ReaderEvent::CellRevealed { context, .. } => {
                    if pane.pending_view.get() == Some(context.request) {
                        pane.pending_view.set(None);
                    }
                    pane.sync(&pane.reader.state());
                }
                ReaderEvent::PositionChanged { .. } => pane.position(&pane.reader.state()),
                _ => {}
            }
        });
        (pane, sub)
    }

    fn position(&self, state: &ReaderState) {
        if let Some(doc) = state.descriptor.as_ref() {
            sdk_host::bind_position(
                &self.footer.status,
                doc.source_lines,
                doc.source_bytes,
                state.source_line.max(1),
                false,
            );
        }
    }

    fn sync(&self, state: &ReaderState) {
        let ready =
            state.lifecycle == Lifecycle::Ready && !state.busy && self.pending_view.get().is_none();
        let caps = &state.capabilities;
        self.syncing.set(true);
        for (button, view, enabled) in [
            (&self.header.modes[0], View::Preview, caps.preview),
            (&self.header.modes[1], View::Source, caps.source),
        ] {
            button.set_active(state.view == view);
            button.set_sensitive(ready && enabled);
        }
        self.syncing.set(false);
        self.header.contents.set_sensitive(ready && caps.outline);
        self.header.find.set_sensitive(ready && caps.search);
        self.header.close.set_sensitive(!matches!(
            state.lifecycle,
            Lifecycle::Closing | Lifecycle::Closed | Lifecycle::Disposed
        ));
        self.position(state);
        let (previous, next) = match (state.view, state.descriptor.as_ref()) {
            (View::Source, Some(d)) => state
                .source_window
                .as_ref()
                .map(|w| (w.start_byte > 0, w.end_byte < d.source_bytes)),
            (View::Preview, Some(d)) => state
                .preview_window
                .as_ref()
                .map(|w| (w.first_page > 0, w.end_page < d.projection_pages)),
            _ => None,
        }
        .unwrap_or_default();
        self.footer.previous.set_sensitive(ready && previous);
        self.footer.next.set_sensitive(ready && next);
        let hits = &state.search;
        self.search.count.set_label(&match hits.current {
            Some(i) => format!("{} / {}", i + 1, hits.total),
            None if hits.complete && !hits.query.is_empty() => "0".to_owned(),
            None => String::new(),
        });
        for button in [&self.search.previous, &self.search.next] {
            button.set_sensitive(ready && hits.total > 1);
        }
        if let Some(error) = &state.error {
            self.footer.status.set_label(&format!("{error:?}"));
        }
    }

    fn hide_search(&self) {
        if self.search.bar.is_visible() {
            self.search.bar.set_visible(false);
            if let Err(error) = self.reader.clear_search() {
                self.footer.status.set_label(&format!("{error:?}"));
            }
        }
    }

    fn show_search(&self) {
        self.chrome.set_outline_visible(false);
        self.search.bar.set_visible(true);
        self.search.entry.grab_focus();
        if !self.search.entry.text().is_empty() {
            self.search(None);
        }
    }

    fn search(&self, advance: Option<bool>) {
        let text = self.search.entry.text();
        let case = self.search.case.is_active();
        let state = self.reader.state().search;
        let result = if text.is_empty() {
            self.reader.clear_search()
        } else if let Some(previous) = advance
            .filter(|_| state.query == text.as_str() && state.match_case == case && state.total > 0)
        {
            self.reader.search_next(previous).map(|_| ())
        } else {
            self.reader
                .clear_search()
                .and_then(|_| self.reader.search(text.as_str(), case).map(|_| ()))
        };
        if let Err(error) = result {
            self.search.count.set_label(&format!("{error:?}"));
        }
    }

    fn wire(self: &Rc<Self>) {
        for (i, view) in [View::Preview, View::Source].into_iter().enumerate() {
            let weak = Rc::downgrade(self);
            self.header.modes[i].connect_toggled(move |button| {
                let Some(pane) = weak.upgrade() else { return };
                if !pane.syncing.get() && button.is_active() {
                    pane.hide_search();
                    // SDK accepts the request before the new surface can be
                    // painted. Do not leave the newly clicked item actionable
                    // while the previous surface is still being replaced.
                    let result = pane.reader.set_view(view);
                    let state = pane.reader.state();
                    if let Ok(id) = result {
                        if id != 0 && state.view != view {
                            pane.pending_view.set(Some(id));
                        }
                    }
                    pane.sync(&state);
                    if let Err(error) = result {
                        pane.footer.status.set_label(&format!("{error:?}"));
                    }
                }
            });
        }
        for (button, previous) in [(&self.footer.previous, true), (&self.footer.next, false)] {
            let weak = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                if let Some(pane) = weak.upgrade() {
                    if let Err(error) = pane.reader.turn_page(previous) {
                        pane.footer.status.set_label(&format!("{error:?}"));
                    }
                }
            });
        }
        let weak = Rc::downgrade(self);
        self.header.contents.connect_clicked(move |_| {
            if let Some(pane) = weak.upgrade() {
                pane.hide_search();
                pane.chrome
                    .set_outline_visible(!pane.chrome.outline_visible());
            }
        });
        let weak = Rc::downgrade(self);
        self.header.find.connect_clicked(move |_| {
            if let Some(pane) = weak.upgrade() {
                if pane.search.bar.is_visible() {
                    pane.hide_search();
                } else {
                    pane.show_search();
                }
            }
        });
        let weak = Rc::downgrade(self);
        sdk_host::bind_find(&self.widget, move || {
            if let Some(pane) = weak.upgrade().filter(|p| p.header.find.is_sensitive()) {
                pane.show_search();
            }
        });
        let weak = Rc::downgrade(self);
        self.search.close.connect_clicked(move |_| {
            if let Some(pane) = weak.upgrade() {
                pane.hide_search();
                pane.header.find.grab_focus();
            }
        });
        let weak = Rc::downgrade(self);
        self.search.entry.connect_stop_search(move |_| {
            if let Some(pane) = weak.upgrade() {
                pane.search.close.emit_clicked();
            }
        });
        for (button, previous) in [(&self.search.previous, true), (&self.search.next, false)] {
            let weak = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                if let Some(pane) = weak.upgrade() {
                    pane.search(Some(previous));
                }
            });
        }
        let weak = Rc::downgrade(self);
        self.search.entry.connect_activate(move |_| {
            if let Some(pane) = weak.upgrade() {
                pane.search(Some(false));
            }
        });
        let weak = Rc::downgrade(self);
        self.search.entry.connect_search_changed(move |_| {
            if let Some(pane) = weak.upgrade().filter(|p| p.search.bar.is_visible()) {
                pane.search(None);
            }
        });
        let weak = Rc::downgrade(self);
        self.search.case.connect_toggled(move |_| {
            if let Some(pane) = weak.upgrade() {
                pane.search(None);
            }
        });
    }
}
