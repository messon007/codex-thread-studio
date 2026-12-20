//! Native bounded reader/editor. GTK handles widgets and interaction; document
//! I/O, Markdown parsing, column projection and edit composition run in document.rs.
#[cfg(debug_assertions)]
#[path = "reader_code_surface_acceptance.rs"]
mod code_surface_acceptance;
#[cfg(debug_assertions)]
#[path = "reader_comment_acceptance.rs"]
mod comment_acceptance;
#[cfg(debug_assertions)]
#[path = "reader_dense_acceptance.rs"]
mod dense_acceptance;
#[cfg(debug_assertions)]
#[path = "reader_diagram_style_acceptance.rs"]
mod diagram_style_acceptance;
#[cfg(debug_assertions)]
#[path = "reader_file_portal_acceptance.rs"]
mod file_portal_acceptance;
#[cfg(debug_assertions)]
#[path = "reader_flow_diagrams_acceptance.rs"]
mod flow_diagrams_acceptance;
#[cfg(debug_assertions)]
#[path = "reader_flow_input_acceptance.rs"]
mod flow_input_acceptance;
#[cfg(debug_assertions)]
#[path = "reader_flow_pipeline_acceptance.rs"]
mod flow_pipeline_acceptance;
#[cfg(debug_assertions)]
#[path = "reader_flow_tables_acceptance.rs"]
mod flow_tables_acceptance;
#[cfg(debug_assertions)]
#[path = "reader_gateway_loss_acceptance.rs"]
mod gateway_loss_acceptance;
#[cfg(debug_assertions)]
#[path = "reader_math_acceptance.rs"]
mod math_acceptance;
#[cfg(debug_assertions)]
#[path = "reader_translation_acceptance.rs"]
mod translation_acceptance;
#[cfg(debug_assertions)]
#[path = "reader_workspace_selection_acceptance.rs"]
mod workspace_selection_acceptance;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

#[path = "reader_outline.rs"]
mod reader_outline;
use crate::workspace_ui::button as icon;
use adw::prelude::*;
use gtk::{gio, glib};
use sourceview::prelude::*;
use studio_markdown_native::{Block, BlockKind, DisplayBlock, SourceWindow};
use tokio::sync::mpsc;

use crate::document::{EditPage, Index, Message, Reply, Request, Response, TablePage};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Preview,
    Source,
    Edit,
}

// Mirrors MarkNoria source::SOURCE_BYTES and source::SOURCE_LINES. The
// gateway enforces both and the reply handler checks the actual window.
fn single_source_page(index: &Index) -> bool {
    index.source_bytes <= 128 * 1024 && index.source_lines <= 200
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Self::Preview => "preview",
            Self::Source => "source",
            Self::Edit => "edit",
        }
    }
}

enum Navigation {
    Line(usize),
    Page(usize),
    Offset(usize, bool),
}

// A visit never owns a GTK widget, a model or any document text. Keep a
// bounded set of user-adjusted tables even for very long generated reports.
#[derive(Clone, Default)]
struct TableVisit {
    single_line: bool,
    first: usize,
    scroll: Option<(f64, f64)>,
    widths: HashMap<usize, i32>,
}

#[derive(Clone, Default)]
struct TableVisits {
    filters: Vec<(usize, Vec<usize>)>,
    positions: HashMap<usize, TableVisit>,
}

#[derive(Clone, Copy, PartialEq)]
enum Drawer {
    Contents,
    Search,
}

// Search results belong to a particular gateway lease. Remember the intent,
// never snippets or row widgets, and search again against the current index.
#[derive(Clone, Default)]
struct OutlineVisit {
    drawer: Option<Drawer>,
    filter: String,
    query: String,
    submitted: bool,
    heading: Option<usize>,
    folded: Vec<u32>,
    headings_y: f64,
    hits_y: f64,
    selected_hit: Option<i32>,
    table: Option<(usize, usize)>,
}

#[derive(Clone)]
pub(crate) struct Visit {
    outline: Box<OutlineVisit>,
    tables: TableVisits,
    root: PathBuf,
    path: PathBuf,
    revision: String,
    line: usize,
    mode: Mode,
}

enum Origin {
    Session(Visit),
    Host,
    Link,
    Reload,
    Back,
}

struct OpenTarget {
    origin: Origin,
    root: PathBuf,
    path: PathBuf,
    line: Option<usize>,
    heading: Option<String>,
    comment: Option<(
        studio_markdown_native::quote::Query,
        Option<crate::annotations::Passage>,
    )>,
}

// Only another Open can change the destination of a visible prompt.
// A desktop event must never change what a Close or Quit button means.
enum LeavePage {
    Open(Box<OpenTarget>),
    Close,
    Quit,
}

impl LeavePage {
    fn heading(&self) -> &'static str {
        match self {
            Self::Open(_) => "Save changes before opening another document?",
            Self::Close => "Save changes?",
            Self::Quit => "Save changes before closing?",
        }
    }

    fn destination(&self) -> Option<String> {
        let Self::Open(target) = self else {
            return None;
        };
        Some(target.path.file_name()?.to_string_lossy().into_owned())
    }
}

struct State {
    reader_id: Option<String>,
    generation: u64,
    serial: u64,
    latest: HashMap<&'static str, u64>,
    index: Option<Arc<Index>>,
    path: Option<PathBuf>,
    root: Option<PathBuf>,
    initial_heading: Option<String>,
    restore: Option<Visit>,
    target_mark: Option<crate::annotations::Passage>,
    initial_comment: Option<studio_markdown_native::quote::Query>,
    comment_notice: Option<&'static str>,
    service_notice: Option<&'static str>,
    preview_error: Option<String>,
    save_error: Option<String>,
    locating_quote: bool,
    comment_kind: studio_markdown_native::quote::Kind,
    line_reference: bool,
    mode: Mode,
    page: usize,
    line: usize,
    anchor_line: usize,
    exact_preview: bool,
    hits_y: f64,
    selected_hit: Option<i32>,
    search_submitted: bool,
    search_table: Option<(usize, crate::document::TableSearch)>,
    table_filters: lru::LruCache<usize, Vec<usize>>,
    returning_tables: HashMap<usize, TableVisit>,
    source: Option<SourceWindow>,
    source_caret: Option<usize>,
    editor: Option<EditPage>,
    read_only: bool,
    dirty: bool,
    busy: bool,
    saving: bool,
    loading_editor: bool,
    edit_bytes: usize,
    pending_navigation: Option<Navigation>,
    confirmation: Option<(adw::MessageDialog, LeavePage)>,
    after_save: Option<LeavePage>,
    tables: HashMap<usize, Rc<TableUi>>,
    paragraphs: lru::LruCache<usize, Rc<crate::content_widgets::ParagraphState>>,
    reset_paragraphs: bool,
    edit_marks: Vec<(usize, gtk::TextMark)>,
    diagrams: HashMap<usize, Rc<DiagramUi>>,
}

impl State {
    // An ordinary read may be superseded. Keep the existing confirmation
    // path for idle dirty pages and never bypass an in-flight edit or save.
    fn can_open_target(&self) -> bool {
        !self.saving
            && !self.loading_editor
            && (!self.busy
                || (!self.dirty && self.editor.is_none() && self.pending_navigation.is_none()))
    }
}

#[cfg(test)]
#[test]
fn a_new_open_only_supersedes_uncommitted_read_requests() {
    let mut state = State {
        busy: true,
        ..State::default()
    };
    assert!(state.can_open_target());
    state.dirty = true;
    assert!(!state.can_open_target());
    state.busy = false;
    assert!(state.can_open_target()); // confirm_unsaved handles unsaved changes
    state.saving = true;
    assert!(!state.can_open_target());
    state.saving = false;
    state.dirty = false;
    state.loading_editor = true;
    assert!(!state.can_open_target());
    state.loading_editor = false;
    state.busy = true;
    state.pending_navigation = Some(Navigation::Offset(7, false));
    assert!(!state.can_open_target());
}

impl Default for State {
    fn default() -> Self {
        Self {
            reader_id: None,
            generation: 0,
            serial: 0,
            latest: HashMap::new(),
            index: None,
            path: None,
            root: None,
            initial_heading: None,
            restore: None,
            initial_comment: None,
            target_mark: None,
            comment_notice: None,
            service_notice: None,
            preview_error: None,
            save_error: None,
            locating_quote: false,
            comment_kind: studio_markdown_native::quote::Kind::Auto,
            line_reference: false,
            mode: Mode::Preview,
            page: 0,
            line: 1,
            anchor_line: 1,
            exact_preview: false,
            hits_y: 0.0,
            selected_hit: None,
            search_submitted: false,
            search_table: None,
            returning_tables: HashMap::new(),
            table_filters: lru::LruCache::new(std::num::NonZeroUsize::new(128).unwrap()),
            source: None,
            source_caret: None,
            editor: None,
            read_only: true,
            dirty: false,
            busy: false,
            saving: false,
            loading_editor: false,
            edit_bytes: 0,
            pending_navigation: None,
            confirmation: None,
            after_save: None,
            tables: HashMap::new(),
            paragraphs: lru::LruCache::new(std::num::NonZeroUsize::new(512).unwrap()),
            reset_paragraphs: false,
            edit_marks: Vec::new(),
            diagrams: HashMap::new(),
        }
    }
}

#[derive(Clone)]
struct TrackedSelection {
    generation: u64,
    revision: String,
    widget: glib::WeakRef<gtk::Widget>,
    // Projected views dispatch their source-aware action instead of reading
    // synthetic GTK characters as if they were original document text.
    source: Option<studio_markdown_native::SourceRange>,
    changed: Rc<Cell<u64>>,
}

#[path = "reader_marks.rs"]
mod marks;

use crate::viewport::ListPosition;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Gateway {
    Starting,
    LaunchFailed,
    Ready,
    Disconnected,
}

impl Gateway {
    fn startup_status(self) -> Option<&'static str> {
        match self {
            Self::Starting => Some("Starting gateway…"),
            Self::LaunchFailed => Some("Gateway could not start. Use Reconnect to try again."),
            Self::Ready | Self::Disconnected => None,
        }
    }
}

#[cfg(feature = "reader-sdk-check")]
#[path = "reader_sdk.rs"]
pub(crate) mod sdk;

pub struct Reader {
    #[cfg(feature = "reader-sdk-check")]
    sdk: sdk::Dock,
    #[cfg(feature = "reader-sdk-check")]
    standard: gtk::Box,
    marks: marks::Marks,
    query_button: gtk::Button,
    query: RefCell<Option<Rc<crate::reader_query_ui::Jq>>>,
    sql_query: RefCell<Option<Rc<crate::reader_sql_ui::Sql>>>,
    gateway: Cell<Gateway>,
    session_valid: Cell<bool>,
    pub image_renderer: RefCell<Option<Rc<crate::images_ui::Renderer>>>,
    diagram_preferences: RefCell<Option<Rc<dyn Fn()>>>,
    flow_diagrams: Rc<crate::chat_diagrams::Renderer>,
    flow_tables: RefCell<HashMap<usize, Rc<TableUi>>>,
    flow_epoch: Cell<u64>,
    continuous_preview: Cell<bool>,
    flow_preview: RefCell<Option<crate::text_flow::View>>,
    flow_scroll: RefCell<Option<Rc<crate::viewport::FrameUpdate>>>,
    flow_cancel: RefCell<Option<std::sync::Arc<std::sync::atomic::AtomicBool>>>,
    content_styles: Rc<crate::content_widgets::Styles>,
    pub widget: gtk::Box,
    key: u64,
    window: adw::ApplicationWindow,
    sender: mpsc::Sender<Message>,
    toast: adw::ToastOverlay,
    title: gtk::Label,
    path_label: gtk::Label,
    back: gtk::Button,
    visits: RefCell<Vec<Visit>>,
    status: gtk::Label,
    pending_spinner: gtk::Spinner,
    reconnect: gtk::Button,
    reload: gtk::Button,
    footer_line: Cell<Option<usize>>,
    notice: gtk::Label,
    modes: [gtk::ToggleButton; 3],
    stack: gtk::Stack,
    blocks: gio::ListStore,
    preview_scroll: gtk::ScrolledWindow,
    preview: gtk::ListView,
    outline: gtk::Revealer,
    drawer: gtk::Stack,
    contents: gtk::Button,
    find: gtk::Button,
    filter: gtk::SearchEntry,
    headings: reader_outline::Outline,
    heading_selection: gtk::SingleSelection,
    heading_scroll: ListPosition,
    hits_scroll: ListPosition,
    search: gtk::SearchEntry,
    search_rows: gtk::ListBox,
    source_view: sourceview::View,
    source_scroll: gtk::ScrolledWindow,
    source_layout: Rc<crate::viewport::FrameUpdate>,
    // During reveal GTK may still report the previous page's viewport.
    source_revealing: Cell<bool>,
    saved_edit_lines: Cell<usize>,
    edit_view: sourceview::View,
    source_line: Rc<Cell<usize>>,
    edit_line: Rc<Cell<usize>>,
    open: gtk::Button,
    picker: crate::file_picker::Pending,
    save: gtk::Button,
    previous: gtk::Button,
    next: gtk::Button,
    state: RefCell<State>,
    force_read_only: Cell<bool>,
    pub on_changed: RefCell<Option<Box<dyn Fn()>>>,
    pub on_close: RefCell<Option<Box<dyn Fn()>>>,
    /// Parent navigation runs before GtkStack can choose a fallback for a hidden child.
    pub on_closing: RefCell<Option<Box<dyn Fn()>>>,
    pub on_open: RefCell<Option<Box<dyn Fn()>>>,
    pub on_file: RefCell<Option<Box<dyn Fn(&str, &str, Option<usize>)>>>,
    pub on_comment: RefCell<Option<Box<dyn Fn(crate::annotations::Capture)>>>,
    pub comments: RefCell<Option<Rc<crate::annotations_ui::CaptureTarget>>>,
    selection: RefCell<Vec<TrackedSelection>>,
    selection_clock: Rc<Cell<u64>>,
}

impl Reader {
    // Reader keys 1..=3 occupy independent document sessions. Keep continuous
    // diagram generations separate from those sessions and conversation lanes.
    fn flow_key(key: u64) -> u64 {
        100 + key
    }
    pub fn accepts_key(&self, key: u64) -> bool {
        key == self.key || key == Self::flow_key(self.key)
    }
    fn clear_flow_preview(&self) {
        self.marks.clear();
        if let Some(update) = self.flow_scroll.borrow_mut().take() {
            update.clear();
        }
        if let Some(cancel) = self.flow_cancel.borrow_mut().take() {
            cancel.store(true, std::sync::atomic::Ordering::Release);
        }
        self.flow_epoch.set(self.flow_epoch.get().wrapping_add(1));
        if self.gateway.get().startup_status().is_none() {
            self.flow_diagrams.reset();
        }
        for table in self
            .flow_tables
            .borrow_mut()
            .drain()
            .map(|(_, table)| table)
        {
            table.active.set(false);
            // TextView can validate its buffer after unrooting. Detach an
            // expired table anchor before GTK makes its ColumnView inert;
            // otherwise it can measure recycled cells with no factory child.
            let anchor = table
                .widget
                .parent()
                .filter(|parent| parent.is::<crate::anchored_text_view::NaturalHeightChild>())
                .unwrap_or_else(|| table.widget.clone().upcast());
            if let Some(parent) = anchor.parent().and_downcast::<gtk::TextView>() {
                parent.remove(&anchor);
            }
            table.rows.remove_all();
        }
        if self.preview_scroll.child().as_ref() != Some(self.preview.upcast_ref()) {
            self.preview_scroll.set_child(Some(&self.preview));
        }
        self.flow_preview.borrow_mut().take();
    }
    fn scroll_flow_after_layout(self: &Rc<Self>, view: &gtk::TextView) {
        let (owner, widget, epoch) = (Rc::downgrade(self), view.downgrade(), self.flow_epoch.get());
        let attempts = Cell::new(0);
        let previous = Cell::new(None);
        let update = crate::viewport::FrameUpdate::new(Rc::new(move |_| {
            if let Some(reader) = owner.upgrade() {
                if reader.flow_epoch.get() == epoch && reader.state.borrow().mode == Mode::Preview {
                    if let Some(view) = widget.upgrade().filter(|v| {
                        v.is_mapped()
                            && reader.preview_scroll.child().as_ref() == Some(v.upcast_ref())
                    }) {
                        let buffer = view.buffer();
                        // Anchored tables and diagrams change the text height
                        // during allocation. A pending animated scroll can then
                        // land below the requested paragraph. Position the
                        // settled buffer directly, keeping some context above.
                        let caret = buffer.iter_at_mark(&buffer.get_insert());
                        let y = view.iter_location(&caret).y() as f64;
                        let adjustment = reader.preview_scroll.vadjustment();
                        let context = Self::reading_inset(adjustment.page_size());
                        // GTK validates offscreen text lazily. On the first paint
                        // the adjustment can still describe only the first screen.
                        let bottom = (adjustment.upper() - adjustment.page_size()).max(0.0);
                        let target = (y - context).clamp(0.0, bottom);
                        // Only correct a moving layout. Never pull the user back
                        // if they moved the caret or scrolled a settled page.
                        let changed = match previous.replace(Some((caret.offset(), target))) {
                            Some((offset, last)) => {
                                offset == caret.offset() && (last - target).abs() > 1.0
                            }
                            None => true,
                        };
                        if changed && (adjustment.value() - target).abs() > 1.0 {
                            adjustment.set_value(target);
                        }
                        if caret.offset() > 0 && attempts.get() < 4 && changed {
                            attempts.set(attempts.get() + 1);
                            if let Some(update) = reader.flow_scroll.borrow().as_ref() {
                                update.queue(&view);
                                return;
                            }
                        }
                    }
                }
                if reader.flow_epoch.get() == epoch {
                    reader.flow_scroll.borrow_mut().take();
                }
            }
        }));
        let weak = Rc::downgrade(&update);
        view.connect_map(move |view| {
            if let Some(update) = weak.upgrade() {
                update.queue(view);
            }
        });
        let weak = Rc::downgrade(&update);
        view.connect_unmap(move |_| {
            if let Some(update) = weak.upgrade() {
                update.clear();
            }
        });
        self.flow_scroll.replace(Some(update.clone()));
        update.queue(view);
    }
    fn preview_request(&self, page: usize) -> Request {
        self.state.borrow_mut().preview_error = None;
        if let Some(cancel) = self.flow_cancel.borrow_mut().take() {
            cancel.store(true, std::sync::atomic::Ordering::Release);
        }
        if !self.continuous_preview.get() {
            return Request::Fragment(page);
        }
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.flow_cancel.replace(Some(cancel.clone()));
        Request::SelectableFragment {
            page,
            dark: adw::StyleManager::default().is_dark(),
            cancel,
        }
    }
    #[cfg(debug_assertions)]
    pub(crate) fn smoke_status_text(&self) -> String {
        self.status.text().to_string()
    }
    #[cfg(debug_assertions)]
    pub async fn smoke_images(self: &Rc<Self>) -> Result<serde_json::Value, String> {
        let start = std::time::Instant::now();
        while crate::images_ui::loaded_count(self.widget.upcast_ref(), true) < 2 {
            if start.elapsed() > Duration::from_secs(15) {
                return Err("Inline image previews did not load".into());
            }
            glib::timeout_future(Duration::from_millis(20)).await;
        }
        let count = crate::images_ui::loaded_count(self.widget.upcast_ref(), true);
        self.modes[1].set_active(true);
        glib::timeout_future(Duration::from_millis(50)).await;
        if crate::images_ui::loaded_count(self.widget.upcast_ref(), false) != 0 {
            return Err("Source mode retained mapped image textures".into());
        }
        self.modes[0].set_active(true);
        let start = std::time::Instant::now();
        while crate::images_ui::loaded_count(self.widget.upcast_ref(), true) < 2 {
            if start.elapsed() > Duration::from_secs(15) {
                return Err("Inline image previews did not restore".into());
            }
            glib::timeout_future(Duration::from_millis(20)).await;
        }
        Ok(serde_json::json!({"ok":true,"images":count,"sourceSwitch":true,"previewRestore":true}))
    }
    pub fn make_read_only(&self) {
        self.force_read_only.set(true);
        self.modes[2].set_visible(false);
        self.save.set_visible(false);
    }
    #[cfg(debug_assertions)]
    pub async fn smoke_shared_read_only(
        self: &Rc<Self>,
        root: &Path,
        path: &Path,
        capture: impl Fn(),
    ) -> Result<serde_json::Value, String> {
        let start = std::time::Instant::now();
        while self.state.borrow().busy || self.state.borrow().index.is_none() {
            if start.elapsed() > std::time::Duration::from_secs(12) {
                return Err(format!(
                    "Shared document did not open: {}",
                    self.status.text()
                ));
            }
            glib::timeout_future(std::time::Duration::from_millis(25)).await;
        }
        let state = self.state.borrow();
        if !state.read_only
            || self.modes[2].is_sensitive()
            || self.edit_view.is_editable()
            || state.root.as_deref() != Some(root)
            || state.path.as_deref() != Some(path)
        {
            return Err("Shared reader lost its project/read-only context".into());
        }
        drop(state);
        capture();
        Ok(
            serde_json::json!({"ok":true,"readOnly":true,"editDisabled":true,"projectContextPreserved":true}),
        )
    }

    pub fn location(&self) -> Option<(PathBuf, PathBuf)> {
        let state = self.state.borrow();
        Some((state.root.clone()?, state.path.clone()?))
    }

    pub fn snapshot(&self) -> Option<(String, String)> {
        let state = self.state.borrow();
        Some((
            state.reader_id.clone()?,
            state.index.as_ref()?.revision.clone(),
        ))
    }

    pub fn source_mode(&self) -> bool {
        self.state.borrow().mode == Mode::Source
    }

    pub fn is_ready(&self) -> bool {
        let state = self.state.borrow();
        state.index.is_some() && !state.busy
    }

    #[cfg(debug_assertions)]
    pub fn show_source(self: &Rc<Self>) {
        self.set_mode(Mode::Source);
    }

    #[cfg(debug_assertions)]
    pub fn show_preview(self: &Rc<Self>) {
        self.set_mode(Mode::Preview);
    }

    #[cfg(debug_assertions)]
    pub fn smoke_jump_to_first_line(self: &Rc<Self>) {
        self.navigate(Navigation::Line(1));
    }

    #[cfg(debug_assertions)]
    pub fn smoke_close(self: &Rc<Self>) {
        self.close();
    }
    #[cfg(debug_assertions)]
    pub fn smoke_comment_position(&self) -> (usize, bool, bool) {
        let state = self.state.borrow();
        (
            state.anchor_line,
            state.comment_notice.is_some(),
            state.mode == Mode::Source,
        )
    }
    #[cfg(debug_assertions)]
    pub fn smoke_comment_debug(&self) -> String {
        let state = self.state.borrow();
        format!(
            "ready={} busy={} locating={} line={} status={:?} notice={:?}",
            state.index.is_some(),
            state.busy,
            state.locating_quote,
            state.line,
            self.status.text(),
            state.comment_notice
        )
    }

    #[cfg(debug_assertions)]
    pub async fn smoke_link(self: &Rc<Self>, path: &Path) -> Result<serde_json::Value, String> {
        let started = std::time::Instant::now();
        while self.state.borrow().busy || self.state.borrow().index.is_none() {
            if started.elapsed() > Duration::from_secs(10) {
                return Err("Native conversation link timed out".into());
            }
            glib::timeout_future(Duration::from_millis(50)).await;
        }
        if self.state.borrow().path.as_deref() != Some(path)
            || self.state.borrow().mode != Mode::Preview
        {
            return Err("A Markdown line link did not open the mapped native Preview".into());
        }
        Ok(serde_json::json!({"ok":true,"nativeDocumentLink":true,"lineHintPreview":true}))
    }

    #[cfg(debug_assertions)]
    pub(crate) fn smoke_block_adapter(self: &Rc<Self>) -> impl Drop {
        struct Restore(std::rc::Weak<Reader>, bool);
        impl Drop for Restore {
            fn drop(&mut self) {
                if let Some(reader) = self.0.upgrade() {
                    reader.continuous_preview.set(self.1);
                }
            }
        }
        Restore(Rc::downgrade(self), self.continuous_preview.replace(false))
    }

    #[cfg(debug_assertions)]
    pub async fn smoke_test(
        self: &Rc<Self>,
        directory: &Path,
        capture: impl Fn(&Path),
    ) -> Result<serde_json::Value, String> {
        // Retained A/B probe of the old block adapter, including its original
        // row/diagram models. Normal reader acceptance uses the installed
        // controls and continuous pipeline fixtures, without this override.
        let _diagnostic = self.smoke_block_adapter();
        use std::time::Instant;
        async fn until(test: impl Fn() -> bool) -> Result<(), String> {
            let start = Instant::now();
            while !test() {
                if start.elapsed() > Duration::from_secs(25) {
                    return Err("Native document acceptance step timed out".into());
                }
                glib::timeout_future(Duration::from_millis(50)).await;
            }
            Ok(())
        }
        let started = Instant::now();
        let ticks = Rc::new(Cell::new(0));
        let counted = ticks.clone();
        let timer = glib::timeout_add_local(Duration::from_millis(16), move || {
            counted.set(counted.get() + 1);
            glib::ControlFlow::Continue
        });
        self.open_path(&directory.join("project/large.md"));
        until(|| {
            !self.state.borrow().busy
                && self.state.borrow().index.is_some()
                && self.blocks.n_items() > 0
        })
        .await?;
        let open_ms = started.elapsed().as_millis();
        let opening_ticks = ticks.get();
        timer.remove();
        let (bytes, headings, table_page) = {
            let state = self.state.borrow();
            let index = state.index.as_ref().unwrap();
            (
                index.source_bytes,
                index.toc.len(),
                index.tables.first().map(|table| table.first_page),
            )
        };
        let mut expired_table = None;
        if let Some(page) = table_page {
            self.navigate(Navigation::Page(page));
            until(|| !self.state.borrow().busy).await?;
            crate::window_capture::next_frame(&self.widget).await?;
            capture(&directory.join("reader.png"));
            until(|| {
                self.state
                    .borrow()
                    .tables
                    .values()
                    .any(|table| table.rows.n_items() > 0)
            })
            .await?;
            let table = self
                .state
                .borrow()
                .tables
                .get(&0)
                .cloned()
                .ok_or("Native table missing")?;
            expired_table = Some(table.clone());
            if table.columns.borrow().len() > 1 {
                fn checks(widget: &gtk::Widget) -> Vec<gtk::CheckButton> {
                    let mut values = widget
                        .clone()
                        .downcast::<gtk::CheckButton>()
                        .into_iter()
                        .collect::<Vec<_>>();
                    let mut child = widget.first_child();
                    while let Some(widget) = child {
                        child = widget.next_sibling();
                        values.extend(checks(&widget));
                    }
                    values
                }
                until(|| table.widget.is_mapped() && table.widget.width() > 0).await?;
                let original = table
                    .view
                    .columns()
                    .item(0)
                    .and_downcast::<gtk::ColumnViewColumn>()
                    .ok_or("First reader column missing")?;
                original.set_fixed_width(310);
                let old_count = table.columns.borrow().len();
                let popover = table.menu.popover().ok_or("Reader column menu missing")?;
                popover.popup();
                until(|| {
                    checks(popover.upcast_ref())
                        .iter()
                        .filter(|c| c.is_mapped())
                        .count()
                        >= 2
                })
                .await?;
                let options = checks(popover.upcast_ref());
                options[0].set_active(false);
                crate::table_columns_ui::activate_picker_button(&popover, "studio-column-apply")?;
                until(|| {
                    table
                        .rows
                        .item(0)
                        .and_downcast::<glib::BoxedAnyObject>()
                        .is_some_and(|row| {
                            row.borrow::<Vec<studio_markdown_native::Cell>>().len() == old_count - 1
                        })
                })
                .await?;
                let moved = table
                    .view
                    .columns()
                    .item(0)
                    .and_downcast::<gtk::ColumnViewColumn>()
                    .unwrap();
                if moved.fixed_width() != 210 {
                    return Err("Resized width moved to the wrong original column".into());
                }
                popover.popup();
                until(|| {
                    checks(popover.upcast_ref())
                        .iter()
                        .filter(|c| c.is_mapped())
                        .count()
                        >= 2
                })
                .await?;
                checks(popover.upcast_ref())[0].set_active(true);
                crate::table_columns_ui::activate_picker_button(&popover, "studio-column-apply")?;
                until(|| {
                    table
                        .view
                        .columns()
                        .item(0)
                        .and_downcast::<gtk::ColumnViewColumn>()
                        .is_some_and(|column| {
                            column.title() == original.title() && column.fixed_width() == 310
                        })
                })
                .await?;
                popover.popup();
                until(|| {
                    checks(popover.upcast_ref())
                        .iter()
                        .filter(|c| c.is_mapped())
                        .count()
                        >= 2
                })
                .await?;
                checks(popover.upcast_ref())[1].set_active(false);
                crate::table_columns_ui::activate_picker_button(&popover, "studio-column-apply")?;
                until(|| {
                    table.columns.borrow().len() == old_count - 1
                        && table
                            .rows
                            .item(0)
                            .and_downcast::<glib::BoxedAnyObject>()
                            .is_some_and(|r| {
                                r.borrow::<Vec<studio_markdown_native::Cell>>().len()
                                    == old_count - 1
                            })
                })
                .await?;
                popover.popdown();
            }
            let size = table.size.get();
            if table.total.get() > size {
                table.load(size);
                until(|| table.start.get() == size && table.rows.n_items() > 0).await?;
            }
            crate::window_capture::next_frame(&self.widget).await?;
            capture(&directory.join("reader.png"));
        } else {
            crate::window_capture::next_frame(&self.widget).await?;
            capture(&directory.join("reader.png"));
        }
        self.set_mode(Mode::Source);
        until(|| !self.state.borrow().busy && self.state.borrow().source.is_some()).await?;
        self.navigate(Navigation::Line(100));
        until(|| !self.state.borrow().busy && self.source_line.get() == 100).await?;
        if self.state.borrow().source.as_ref().unwrap().line != 100 {
            return Err("Source line mapping changed".into());
        }
        self.finish_close();
        self.open_path(&directory.join("project/diagrams.md"));
        until(|| !self.state.borrow().busy && self.blocks.n_items() > 0).await?;
        if let Some(table) = expired_table {
            let serial = table.serial.get();
            if table.current_reader().is_some() {
                return Err("Old table retained a live document snapshot".into());
            }
            table.load(0);
            if table.serial.get() != serial {
                return Err("Expired table requested rows from a replacement document".into());
            }
        }
        crate::window_capture::next_frame(&self.widget).await?;
        capture(&directory.join("diagrams.png"));
        until(|| {
            self.state.borrow().diagrams.len() == 3
                && self
                    .state
                    .borrow()
                    .diagrams
                    .values()
                    .all(|diagram| diagram.picture.paintable().is_some())
        })
        .await?;
        self.preview.queue_resize();
        self.preview_scroll.vadjustment().set_value(0.0);
        glib::timeout_future(Duration::from_millis(100)).await;
        crate::window_capture::next_frame(&self.widget).await?;
        capture(&directory.join("diagrams.png"));
        let geometry=self.state.borrow().diagrams.values().map(|diagram|{
            let bounds=diagram.picture.compute_bounds(&self.preview);
            serde_json::json!({"kind":diagram.kind,"width":diagram.picture.width(),"height":diagram.picture.height(),"visible":diagram.picture.is_visible(),"x":bounds.map(|value|value.x()),"y":bounds.map(|value|value.y())})
        }).collect::<Vec<_>>();
        let _ = std::fs::write(
            directory.join("diagram-geometry.json"),
            serde_json::to_vec_pretty(&geometry).unwrap(),
        );
        if self
            .state
            .borrow()
            .diagrams
            .values()
            .any(|diagram| diagram.picture.height() < 20)
        {
            return Err("Native diagram row collapsed to zero height".into());
        }
        self.finish_close();
        self.smoke_math(directory, &capture).await?;
        self.open_path(&directory.join("project/edit.md"));
        until(|| !self.state.borrow().busy && self.state.borrow().index.is_some()).await?;
        self.set_mode(Mode::Edit);
        until(|| !self.state.borrow().busy && self.state.borrow().editor.is_some()).await?;
        let buffer = self.edit_view.buffer();
        let original = buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), true)
            .to_string();
        buffer.begin_user_action();
        buffer.insert(&mut buffer.start_iter(), "Native 😀 edit\n");
        buffer.end_user_action();
        if !self.state.borrow().dirty {
            return Err("Native editor failed to track input".into());
        }
        self.navigate(Navigation::Line(1));
        if !self.state.borrow().dirty
            || self.state.borrow().busy
            || std::fs::read(directory.join("project/edit.md"))
                .map_err(|error| error.to_string())?
                != "# Native edit\r\n\r\n中文😀 before\r\n".as_bytes()
        {
            return Err("Navigating within the edited page unexpectedly saved it".into());
        }
        self.set_mode(Mode::Preview);
        until(|| !self.state.borrow().busy).await?;
        if !self.state.borrow().dirty || !self.notice.is_visible() {
            return Err("Switching to Preview discarded dirty edits".into());
        }
        self.set_mode(Mode::Edit);
        self.save_page();
        until(|| !self.state.borrow().busy && !self.state.borrow().dirty).await?;
        until(|| {
            self.state
                .borrow()
                .index
                .as_ref()
                .is_some_and(|index| index.source_lines >= 5)
        })
        .await?;
        let file = directory.join("project/edit.md");
        let saved = std::fs::read(&file).map_err(|e| e.to_string())?;
        if !saved.starts_with("Native 😀 edit\r\n".as_bytes()) {
            return Err("Native save lost Unicode or CRLF line endings".into());
        }
        buffer.undo();
        self.save_page();
        until(|| !self.state.borrow().busy && !self.state.borrow().dirty).await?;
        if buffer.text(&buffer.start_iter(), &buffer.end_iter(), true) != original {
            return Err("Undo across save failed".into());
        }
        buffer.redo();
        self.save_page();
        until(|| !self.state.borrow().busy && !self.state.borrow().dirty).await?;
        buffer.insert(&mut buffer.end_iter(), "Unsaved local edit\n");
        let replacement = directory.join("project/diagrams.md");
        self.open_path(&replacement);
        let find_guard = || {
            gtk::Window::list_toplevels()
                .into_iter()
                .filter_map(|window| window.downcast::<adw::MessageDialog>().ok())
                .find(|dialog| {
                    dialog.heading().as_deref()
                        == Some("Save changes before opening another document?")
                })
        };
        let guard = find_guard().ok_or("Document replacement did not offer a dirty-edit guard")?;
        guard.response("cancel");
        if !self.state.borrow().dirty || self.state.borrow().path.as_ref() != Some(&file) {
            return Err("Cancelling replacement lost the current edit page".into());
        }
        std::fs::write(&file, b"# External change\n").map_err(|e| e.to_string())?;
        self.save_page();
        until(|| !self.state.borrow().busy).await?;
        if !self.state.borrow().dirty
            || std::fs::read(&file).map_err(|e| e.to_string())? != b"# External change\n"
        {
            return Err("Native save conflict overwrote the file or lost edits".into());
        }
        crate::window_capture::next_frame(&self.widget).await?;
        capture(&directory.join("editor.png"));
        self.open_path(&replacement);
        let guard = find_guard().ok_or("Replacement discard guard was not shown")?;
        guard.response("discard");
        until(|| self.is_ready() && self.state.borrow().path.as_ref() == Some(&replacement))
            .await?;
        if std::fs::read(&file).map_err(|error| error.to_string())? != b"# External change\n" {
            return Err("Discarding a page changed the original file".into());
        }
        self.finish_close();
        let flow_comments = self.smoke_flow_comments(directory).await?;
        let flow_diagrams = self.smoke_flow_diagrams(directory).await?;
        let flow_tables = self.smoke_flow_tables(directory).await?;
        Ok(
            serde_json::json!({"ok":true,"sourceBytes":bytes,"openMs":open_ms,"openingMainLoopTicks":opening_ticks,"headings":headings,"tables":table_page.is_some(),"columnSelection":true,"columnWidths":true,"staleTableRejected":true,"tablePaging":true,"sourceLineMapping":true,"pagedEdit":true,"dirtyViewSwitch":true,"unicodeCrlfSave":true,"undoRedoAcrossSave":true,"saveConflict":true,"replacementGuard":true,"flowComments":flow_comments,"flowDiagrams":flow_diagrams,"flowTables":flow_tables}),
        )
    }

    pub fn new(
        key: u64,
        window: &adw::ApplicationWindow,
        sender: mpsc::Sender<Message>,
        toast: &adw::ToastOverlay,
    ) -> Rc<Self> {
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let crate::reader_frame::Header {
            title,
            path_label,
            modes,
            open,
            query_button,
            comment,
            contents,
            find,
            reload,
            save,
            close,
        } = crate::reader_frame::Header::append(&widget, crate::reader_frame::Access::Workspace);
        let notice = gtk::Label::builder()
            .label("Unsaved edits are kept in memory. Save to refresh Preview and Source.")
            .wrap(true)
            .xalign(0.0)
            .visible(false)
            .build();
        notice.set_margin_start(20);
        notice.set_margin_end(20);
        notice.set_margin_top(8);
        notice.set_margin_bottom(8);
        notice.add_css_class("warning");
        widget.append(&notice);

        let blocks = gio::ListStore::new::<glib::BoxedAnyObject>();
        let factory = gtk::SignalListItemFactory::new();
        let preview = gtk::ListView::new(
            Some(gtk::NoSelection::new(Some(blocks.clone()))),
            Some(factory.clone()),
        );
        preview.add_css_class("background");
        let preview_scroll = gtk::ScrolledWindow::builder()
            .child(&preview)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let (source_view, source_line) = text_view(false);
        let (edit_view, edit_line) = text_view(true);
        bind_source_names(&source_view, &edit_view);
        let stack = gtk::Stack::builder().vexpand(true).hexpand(true).build();
        stack.add_named(&preview_scroll, Some("preview"));
        // Keep the last document offscreen. The same localized status
        // moves into the empty body until there is something to read.
        let pending = gtk::Box::new(gtk::Orientation::Vertical, 12);
        pending.set_valign(gtk::Align::Center);
        pending.set_halign(gtk::Align::Center);
        pending.set_margin_start(18);
        pending.set_margin_end(18);
        let pending_spinner = gtk::Spinner::builder()
            .halign(gtk::Align::Center)
            .width_request(24)
            .height_request(24)
            .build();
        let message = gtk::Label::builder()
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .justify(gtk::Justification::Center)
            .max_width_chars(40)
            .lines(4)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        let reconnect = gtk::Button::builder()
            .action_name("win.reconnect")
            .halign(gtk::Align::Center)
            .css_classes(["pill"])
            .visible(false)
            .build();
        crate::i18n_ui::bind(&reconnect, "label", "Reconnect");
        pending.append(&pending_spinner);
        pending.append(&message);
        pending.append(&reconnect);
        stack.add_named(&pending, Some("pending"));
        let source_scroll = gtk::ScrolledWindow::builder().child(&source_view).build();
        // GTK 4.22 can change the estimated height of wrapped text during
        // the first snapshot, invalidating the scrollbar trough mid-paint.
        // Keep the same adjustment for scrolling and let GTK attach the
        // indicator once the new page has had a frame at its actual width.
        let source_layout = crate::viewport::FrameUpdate::new(Rc::new({
            let weak = source_scroll.downgrade();
            move |_| {
                if let Some(scroll) = weak.upgrade().filter(|s| s.is_mapped()) {
                    scroll.set_vscrollbar_policy(gtk::PolicyType::Automatic);
                }
            }
        }));
        source_scroll.connect_map({
            let layout = source_layout.clone();
            move |scroll| {
                if scroll.vscrollbar_policy() == gtk::PolicyType::External {
                    layout.queue(scroll);
                }
            }
        });
        stack.add_named(&source_scroll, Some("source"));
        stack.add_named(
            &gtk::ScrolledWindow::builder().child(&edit_view).build(),
            Some("edit"),
        );
        let search = drawer_entry("Search exact source text");
        let filter = drawer_entry("Filter sections…");
        let headings = reader_outline::Outline::new();
        let empty = gtk::Label::builder()
            .margin_top(12)
            .wrap(true)
            .css_classes(["dim-label"])
            .build();
        crate::i18n_ui::bind(&empty, "label", "No matching sections");
        headings.connect_items_changed({
            let empty = empty.clone();
            move |model, _, _, _| empty.set_visible(model.n_items() == 0)
        });
        let heading_selection = gtk::SingleSelection::new(Some(headings.clone()));
        heading_selection.set_autoselect(false);
        heading_selection.set_can_unselect(true);
        let heading_view = headings.view(&heading_selection);
        let search_rows = gtk::ListBox::new();
        search_rows.add_css_class("navigation-sidebar");
        let drawer = gtk::Stack::builder().width_request(300).build();
        let (sections, close_contents) =
            drawer_page("Table of contents", "Close contents", &filter);
        let (results, close_search) = drawer_page("Search document", "Close search", &search);
        let headings_window = gtk::ScrolledWindow::builder()
            .child(&heading_view)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let hits_window = gtk::ScrolledWindow::builder()
            .child(&search_rows)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        sections.append(&empty);
        sections.append(&headings_window);
        results.append(&hits_window);
        drawer.add_named(&sections, Some("contents"));
        drawer.add_named(&results, Some("search"));
        let outline = gtk::Revealer::builder()
            .child(&drawer)
            .transition_type(gtk::RevealerTransitionType::SlideRight)
            .build();
        let body = gtk::Overlay::new();
        body.set_vexpand(true);
        body.set_child(Some(&stack));
        outline.set_halign(gtk::Align::Start);
        drawer.add_css_class("background");
        drawer.add_css_class("studio-outline");
        body.add_overlay(&outline);
        widget.append(&body);
        let crate::reader_frame::Footer {
            status,
            previous,
            next,
        } = crate::reader_frame::Footer::append(&widget);
        status
            .bind_property("label", &message, "label")
            .sync_create()
            .build();
        #[cfg(feature = "reader-sdk-check")]
        let (widget, standard) = {
            let host = gtk::Box::new(gtk::Orientation::Vertical, 0);
            widget.set_vexpand(true);
            host.append(&widget);
            (host, widget)
        };
        let reader = Rc::new(Self {
            #[cfg(feature = "reader-sdk-check")]
            sdk: sdk::Dock::default(),
            #[cfg(feature = "reader-sdk-check")]
            standard,
            marks: marks::Marks::default(),
            query_button: query_button.clone(),
            query: RefCell::default(),
            sql_query: RefCell::default(),
            gateway: Cell::new(Gateway::Starting),
            session_valid: Cell::new(true),
            flow_diagrams: crate::chat_diagrams::Renderer::new_viewport_bounded(
                sender.clone(),
                Self::flow_key(key),
                32 * 1024 * 1024,
            ),
            flow_tables: RefCell::default(),
            flow_epoch: Cell::new(0),
            continuous_preview: Cell::new(
                std::env::var_os("STUDIO_GNOME_CONTINUOUS_PREVIEW").is_none_or(|v| v != "0"),
            ),
            flow_preview: RefCell::default(),
            flow_scroll: RefCell::default(),
            flow_cancel: RefCell::default(),
            content_styles: crate::content_widgets::Styles::new(),
            widget,
            key,
            window: window.clone(),
            sender,
            toast: toast.clone(),
            title,
            path_label,
            back: close.clone(),
            visits: RefCell::default(),
            status,
            pending_spinner,
            reconnect,
            reload: reload.clone(),
            footer_line: Cell::new(None),
            notice,
            modes,
            stack,
            blocks,
            preview_scroll,
            preview,
            outline,
            drawer,
            filter,
            contents: contents.clone(),
            find: find.clone(),
            headings,
            heading_selection,
            heading_scroll: ListPosition::new(&headings_window),
            hits_scroll: ListPosition::new(&hits_window),
            search,
            search_rows,
            source_view,
            source_scroll,
            source_layout,
            source_revealing: Cell::new(false),
            saved_edit_lines: Cell::new(1),
            edit_view,
            source_line,
            edit_line,
            open: open.clone(),
            picker: Default::default(),
            save: save.clone(),
            previous,
            next,
            state: RefCell::new(State::default()),
            force_read_only: Cell::new(false),
            image_renderer: RefCell::new(None),
            diagram_preferences: RefCell::new(None),
            on_changed: RefCell::new(None),
            on_close: RefCell::new(None),
            on_closing: RefCell::new(None),
            on_open: RefCell::new(None),
            on_file: RefCell::new(None),
            on_comment: RefCell::new(None),
            comments: RefCell::new(None),
            selection: RefCell::new(Vec::new()),
            selection_clock: Rc::new(Cell::new(0)),
        });
        reader.watch_reading_position();
        let weak = Rc::downgrade(&reader);
        query_button.connect_clicked(move |_| {
            if let Some(reader) = weak.upgrade() {
                reader.open_query();
            }
        });
        let weak = Rc::downgrade(&reader);
        comment.connect_clicked(move |_| {
            if let Some(reader) = weak.upgrade() {
                reader.comment_selection();
            }
        });
        let weak = Rc::downgrade(&reader);
        factory.connect_bind(move |_, item| {
            let Some(reader) = weak.upgrade() else { return };
            let item = item.downcast_ref::<gtk::ListItem>().unwrap();
            let object = item.item().and_downcast::<glib::BoxedAnyObject>().unwrap();
            let row = object.borrow::<DisplayBlock>();
            let content = reader.block(&row.block);
            // Clamp individual realized rows; the ListView must remain the scrollable child.
            let clamp = adw::Clamp::builder()
                .maximum_size(1000)
                .tightening_threshold(800)
                .build();
            crate::appearance_ui::watch_clamp(&clamp);
            content.set_margin_start(20 + row.indent as i32 * 16);
            if row.quote {
                content.add_css_class("dim-label");
            }
            if let Some(marker) = &row.marker {
                let outer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                let label = gtk::Label::builder()
                    .label(marker)
                    .valign(gtk::Align::Start)
                    .margin_top(8)
                    .margin_start(20 + (row.indent.saturating_sub(1)) as i32 * 16)
                    .build();
                content.set_margin_start(8);
                outer.append(&label);
                outer.append(&content);
                clamp.set_child(Some(&outer));
            } else {
                clamp.set_child(Some(&content));
            }
            item.set_child(Some(&clamp));
        });
        factory.connect_unbind(|_, item| {
            item.downcast_ref::<gtk::ListItem>()
                .unwrap()
                .set_child(gtk::Widget::NONE);
        });
        for (index, mode) in [Mode::Preview, Mode::Source, Mode::Edit]
            .into_iter()
            .enumerate()
        {
            let weak = Rc::downgrade(&reader);
            reader.modes[index].connect_toggled(move |button| {
                if button.is_active() {
                    if let Some(reader) = weak.upgrade() {
                        reader.set_mode(mode);
                    }
                }
            });
        }
        for (button, action) in [
            (&open, Self::choose as fn(&Rc<Self>)),
            (&contents, Self::toggle_outline),
            (&find, Self::toggle_search),
            (&close_contents, Self::close_drawer),
            (&close_search, Self::close_drawer),
            (&reload, Self::reload),
            (&save, Self::save_page),
            (&close, Self::back_or_close),
        ] {
            let weak = Rc::downgrade(&reader);
            button.connect_clicked(move |_| {
                if let Some(reader) = weak.upgrade() {
                    action(&reader);
                }
            });
        }
        let weak = Rc::downgrade(&reader);
        reader.previous.connect_clicked(move |_| {
            if let Some(reader) = weak.upgrade() {
                reader.page(false);
            }
        });
        let weak = Rc::downgrade(&reader);
        reader.next.connect_clicked(move |_| {
            if let Some(reader) = weak.upgrade() {
                reader.page(true);
            }
        });
        let weak = Rc::downgrade(&reader);
        // GTK can change selection when focus or the pointer enters the
        // revealed list. Navigate only on activation, including a second
        // click on the same heading or Enter from the keyboard.
        heading_view.connect_activate(move |_, position| {
            let Some(reader) = weak.upgrade() else { return };
            reader.activate_heading(position);
        });
        let weak = Rc::downgrade(&reader);
        reader.filter.connect_activate(move |_| {
            let Some(reader) = weak.upgrade() else { return };
            let first = reader.headings.first();
            if let Some(position) = first.filter(|&p| p < reader.heading_selection.n_items()) {
                reader.heading_selection.set_selected(position);
                heading_view.scroll_to(position, gtk::ListScrollFlags::NONE, None);
                reader.activate_heading(position);
            }
        });
        let weak = Rc::downgrade(&reader);
        reader.filter.connect_changed(move |entry| {
            let Some(reader) = weak.upgrade() else { return };
            let selected = reader.headings.source(reader.heading_selection.selected());
            reader.headings.filter(&entry.text());
            if let Some(position) = selected.and_then(|row| reader.headings.position(row)) {
                reader.heading_selection.set_selected(position);
            }
            reader.heading_scroll.reset();
        });
        let weak = Rc::downgrade(&reader);
        reader.search.connect_changed(move |_| {
            if let Some(reader) = weak.upgrade() {
                reader.invalidate_search();
            }
        });
        let weak = Rc::downgrade(&reader);
        reader.search.connect_activate(move |entry| {
            if let Some(reader) = weak.upgrade() {
                if let Some(button) = reader
                    .search_rows
                    .selected_row()
                    .and_then(|row| row.child())
                    .and_downcast::<gtk::Button>()
                {
                    button.emit_clicked();
                } else if !entry.text().is_empty() {
                    reader.state.borrow_mut().search_submitted = true;
                    if reader.state.borrow().index.is_some() {
                        reader.submit_search();
                    }
                }
            }
        });
        let composing = crate::workspace_header::search_preedit(&reader.search);
        let filtering = crate::workspace_header::search_preedit(&reader.filter);
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&reader);
        let preedit = composing.clone();
        keys.connect_key_pressed(move |_, key, _, state| {
            use gtk::gdk::Key;
            if matches!(key, Key::Up | Key::Down)
                && (state & gtk::accelerator_get_default_mod_mask()).is_empty()
                && !preedit.get()
            {
                // Don't let GTK move focus out of an empty or pending list.
                if let Some(reader) = weak.upgrade() {
                    reader.step_match(key == Key::Down);
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        reader.search.add_controller(keys);
        let weak = Rc::downgrade(&reader);
        let standard = reader.standard_frame();
        crate::workspace_header::bind_find(standard, move || {
            if let Some(reader) = weak.upgrade() {
                reader.show_drawer(Drawer::Search, true);
                reader.search.select_region(0, -1);
            }
        });
        connect_edits(&reader);
        let shortcuts = gtk::EventControllerKey::new();
        shortcuts.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&reader);
        shortcuts.connect_key_pressed(move |_, key, _, _| {
            let Some(reader) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if key == gtk::gdk::Key::Escape
                && reader.active_drawer().is_some()
                && !composing.get()
                && !filtering.get()
            {
                reader.close_drawer();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        standard.add_controller(shortcuts);
        let keys = gtk::EventControllerKey::new();
        let weak = Rc::downgrade(&reader);
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            if modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK) && key == gtk::gdk::Key::s {
                if let Some(reader) = weak.upgrade() {
                    reader.save_page();
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        standard.add_controller(keys);
        let weak = Rc::downgrade(&reader);
        reader.widget.connect_unmap(move |_| {
            if let Some(reader) = weak.upgrade() {
                reader.cancel_picker();
            }
        });
        let weak = Rc::downgrade(&reader);
        glib::timeout_add_local(Duration::from_secs(30), move || {
            let Some(reader) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            if reader.widget.is_visible()
                && reader.gateway_available()
                && reader.session_valid.get()
                && reader.state.borrow().reader_id.is_some()
            {
                reader.request("heartbeat", Request::Heartbeat);
            }
            glib::ControlFlow::Continue
        });
        reader.update_style();
        let weak = Rc::downgrade(&reader);
        let callback: Rc<dyn Fn()> = Rc::new(move || {
            if let Some(reader) = weak.upgrade() {
                reader.diagram_preferences_changed();
            }
        });
        crate::appearance_ui::watch_diagrams(&callback);
        reader.diagram_preferences.replace(Some(callback));
        let weak = Rc::downgrade(&reader);
        adw::StyleManager::default().connect_dark_notify(move |_| {
            if let Some(reader) = weak.upgrade() {
                reader.update_style();
            }
        });
        reader.update();
        reader
    }

    fn request(&self, kind: &'static str, request: Request) -> Option<u64> {
        let (serial, generation) = {
            let mut state = self.state.borrow_mut();
            state.serial += 1;
            (state.serial, state.generation)
        };
        let message = Message {
            key: self.key,
            generation,
            serial,
            request,
        };
        let local = matches!(
            &message.request,
            Request::Insert { .. }
                | Request::Delete { .. }
                | Request::Close
                | Request::CancelDiagram { .. }
                | Request::CancelDiagrams
        );
        let opening = matches!(
            &message.request,
            Request::Open { .. } | Request::Resume { .. }
        );
        let sent = if local || (self.gateway_available() && (opening || self.session_valid.get())) {
            self.sender.try_send(message)
        } else {
            Err(mpsc::error::TrySendError::Closed(message))
        };
        match sent {
            Ok(()) => {
                self.state.borrow_mut().latest.insert(kind, serial);
                Some(serial)
            }
            Err(_) => {
                let mut state = self.state.borrow_mut();
                if kind == "source" {
                    state.source_caret = None;
                }
                if matches!(
                    kind,
                    "open" | "resume" | "index" | "fragment" | "source" | "edit" | "save"
                ) {
                    state.busy = false;
                    if kind == "save" {
                        state.saving = false;
                    }
                    state.pending_navigation = None;
                    state.after_save = None;
                }
                drop(state);
                self.error("The document worker is busy; try again");
                None
            }
        }
    }

    pub fn choose(self: &Rc<Self>) {
        if !self.state.borrow().can_open_target() || self.picker.is_pending() {
            return;
        }
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("Markdown"));
        for pattern in ["*.md", "*.markdown", "*.MD", "*.mdown"] {
            filter.add_pattern(pattern);
        }
        let dialog = gtk::FileDialog::builder().title("Open Markdown").build();
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        dialog.set_filters(Some(&filters));
        let Some(cancel) = self.picker.begin(&self.window) else {
            return;
        };
        self.update();
        let weak = Rc::downgrade(self);
        let request = cancel.clone();
        dialog.open(Some(&self.window), Some(&cancel), move |result| {
            let Some(reader) = weak.upgrade() else { return };
            if !reader.picker.complete(&request) {
                return;
            }
            reader.update();
            match result {
                Ok(file) => match file.path().filter(|p| p.to_str().is_some()) {
                    Some(path) => reader.open_path(&path),
                    None => reader.error("Choose a local Markdown file with a UTF-8 path"),
                },
                Err(error)
                    if error.matches(gtk::DialogError::Dismissed)
                        || error.matches(gio::IOErrorEnum::Cancelled) => {}
                Err(error) => reader.error(&format!("Unable to open file chooser: {error}")),
            }
        });
    }

    fn cancel_picker(&self) {
        self.picker.cancel();
        self.open
            .set_sensitive(self.gateway_available() && self.state.borrow().can_open_target());
    }

    // Only group the first row of the frame with the other pane headers.
    pub(crate) fn standard_frame(&self) -> &gtk::Box {
        #[cfg(feature = "reader-sdk-check")]
        {
            &self.standard
        }
        #[cfg(not(feature = "reader-sdk-check"))]
        {
            &self.widget
        }
    }

    fn gateway_available(&self) -> bool {
        self.gateway.get() == Gateway::Ready
    }

    // The first document actor only exists after the managed handshake.
    // Keep the current target in State until then. Closing or replacing it
    // must not leave work in the actor queue, even across a failed launch.
    pub fn gateway_launch(self: &Rc<Self>, failed: bool) {
        if self.gateway.get().startup_status().is_none() {
            return;
        }
        self.gateway.set(if failed {
            Gateway::LaunchFailed
        } else {
            Gateway::Starting
        });
        if self.state.borrow().path.is_some() {
            self.open_when_ready();
            self.update();
        }
    }

    fn open_when_ready(self: &Rc<Self>) {
        if self.gateway.get() == Gateway::Disconnected {
            // A runtime restart revalidates existing edits, or opens this
            // new target if no snapshot was established before the stop.
            self.state.borrow_mut().busy = false;
            crate::i18n_ui::bind(
                &self.status,
                "label",
                "Gateway stopped. Use Reconnect to restart it.",
            );
            return;
        }
        if let Some(status) = self.gateway.get().startup_status() {
            crate::i18n_ui::bind(&self.status, "label", status);
            return;
        }
        let request = {
            let state = self.state.borrow();
            let (Some(root), Some(path)) = (&state.root, &state.path) else {
                return;
            };
            Request::Open {
                root: root.to_string_lossy().into_owned(),
                path: path.to_string_lossy().into_owned(),
                read_only: self.force_read_only.get(),
            }
        };
        crate::i18n_ui::bind(&self.status, "label", "Opening and indexing…");
        #[cfg(feature = "reader-sdk-check")]
        if self.open_sdk() {
            return;
        }
        self.request("open", request);
    }

    pub fn gateway_failed(&self, error: &str) {
        #[cfg(feature = "reader-sdk-check")]
        {
            if let Some(visit) = self.sdk_visit() {
                self.state.borrow_mut().restore = Some(visit);
            }
            self.retire_sdk();
            if self.sdk.factory.get().is_some() && self.state.borrow().index.is_none() {
                self.stack.set_visible_child_name("pending");
            }
        }
        self.gateway.set(Gateway::Disconnected);
        self.session_valid.set(false);
        let mut state = self.state.borrow_mut();
        // In particular, an old Save acknowledgement must not clear text typed
        // after failure releases the editor's saving lock.
        state.latest.clear();
        state.service_notice = Some(
            "Gateway disconnected. Edits are kept in memory. Use Reconnect to restore services.",
        );
        if state.locating_quote {
            state.locating_quote = false;
            state.comment_notice = Some("Comment lookup failed. The saved location is unverified.");
        }
        state.busy = false;
        state.saving = false;
        state.pending_navigation = None;
        state.after_save = None;
        drop(state);
        if self.widget.is_visible() {
            self.error(error);
            self.update();
        }
    }

    pub fn gateway_restored(self: &Rc<Self>) {
        let previous = self.gateway.replace(Gateway::Ready);
        if previous.startup_status().is_some() {
            self.open_when_ready();
            self.update();
            return;
        }
        if self.state.borrow().path.is_none() {
            self.session_valid.set(true);
            self.update();
            return;
        }
        if self.session_valid.get() || self.state.borrow().busy {
            self.update();
            return;
        }
        #[cfg(feature = "reader-sdk-check")]
        if self.sdk.factory.get().is_some() && self.state.borrow().index.is_none() {
            self.state.borrow_mut().busy = true;
            self.open_when_ready();
            self.update();
            return;
        }
        let request = {
            let mut state = self.state.borrow_mut();
            let revision = state
                .editor
                .as_ref()
                .map(|page| page.revision.clone())
                .or_else(|| state.index.as_ref().map(|index| index.revision.clone()));
            let request = if let Some(revision) = revision {
                let text = state.editor.as_ref().map(|_| {
                    let buffer = self.edit_view.buffer();
                    buffer
                        .text(&buffer.start_iter(), &buffer.end_iter(), true)
                        .to_string()
                });
                Request::Resume { revision, text }
            } else {
                Request::Open {
                    root: state.root.as_ref().unwrap().to_string_lossy().into_owned(),
                    path: state.path.as_ref().unwrap().to_string_lossy().into_owned(),
                    read_only: self.force_read_only.get(),
                }
            };
            state.generation += 1;
            state.latest.clear();
            state.busy = true;
            state.service_notice = Some("Revalidating the document snapshot…");
            request
        };
        let kind = if matches!(request, Request::Resume { .. }) {
            "resume"
        } else {
            crate::i18n_ui::bind(&self.status, "label", "Opening and indexing…");
            "open"
        };
        self.request(kind, request);
        self.update();
    }

    pub fn open_path(self: &Rc<Self>, path: &Path) {
        let Some(parent) = path.parent() else { return };
        self.open_project_path(parent, path, None, None);
    }

    pub fn open_project_path(
        self: &Rc<Self>,
        root: &Path,
        path: &Path,
        line: Option<usize>,
        heading: Option<String>,
    ) {
        self.open_target(OpenTarget {
            origin: Origin::Host,
            root: root.to_owned(),
            path: path.to_owned(),
            line,
            heading,
            comment: None,
        });
    }
    pub fn open_comment(
        self: &Rc<Self>,
        root: &Path,
        path: &Path,
        anchor: studio_markdown_native::quote::Anchor,
        excerpt: &str,
        source: Option<&serde_json::Value>,
    ) -> Result<(), String> {
        let line = anchor.start_line;
        let target = source
            .filter(|src| {
                matches!(
                    src["anchor"]["nativeRange"]["kind"].as_str(),
                    Some("sourceBytes" | "flowCharacters")
                ) && src["anchor"]["readerReference"].is_null()
            })
            .map(|source| crate::annotations::Passage {
                id: String::new(),
                text: excerpt.into(),
                source: source.clone(),
            });
        let query = studio_markdown_native::quote::Query {
            anchor,
            quote: excerpt.into(),
        };
        query.validate()?;
        self.open_target(OpenTarget {
            origin: Origin::Host,
            root: root.to_owned(),
            path: path.to_owned(),
            line,
            heading: None,
            comment: Some((query, target)),
        });
        Ok(())
    }
    pub(crate) fn focus_header(&self) {
        // The last header control stays available even during indexing.
        self.back.grab_focus();
    }

    pub fn clear_history(&self) {
        self.visits.borrow_mut().clear();
        self.sync_back();
    }

    fn sync_back(&self) {
        let visits = self.visits.borrow();
        if let Some(visit) = visits.last() {
            let file = visit.path.file_name().unwrap_or_default().to_string_lossy();
            crate::reader_frame::bind_back(&self.back, &file);
        } else {
            self.back.set_icon_name("window-close-symbolic");
            crate::i18n_ui::bind(&self.back, "tooltip-text", "Close document");
            crate::i18n_ui::accessible_label(&self.back, "Close document");
        }
    }

    fn back_or_close(self: &Rc<Self>) {
        let prior = self.visits.borrow().last().cloned();
        let Some(visit) = prior else {
            self.close();
            return;
        };
        self.open_target(OpenTarget {
            origin: Origin::Back,
            root: visit.root,
            path: visit.path,
            line: None,
            heading: None,
            comment: None,
        });
    }

    pub(crate) fn has_unsaved_work(&self) -> bool {
        let state = self.state.borrow();
        state.dirty || state.saving
    }

    // Only the current reading position belongs to session restoration.
    // Cross-file Back entries live for the active workspace visit.
    pub(crate) fn session_visit(&self) -> Option<Visit> {
        #[cfg(feature = "reader-sdk-check")]
        if let Some(visit) = self.sdk_visit() {
            return Some(visit);
        }
        let state = self.state.borrow();
        // A fast switch can interrupt indexing of an earlier restoration.
        // Keep the original anchor until a new index is available.
        if let Some(mut pending) = state.restore.clone() {
            pending.outline.drawer = self.active_drawer();
            if pending.outline.filter != self.filter.text().as_str() {
                pending.outline.filter = self.filter.text().to_string();
                pending.outline.heading = None;
                pending.outline.headings_y = 0.0;
            }
            let text = self.search.text();
            if pending.outline.query != text.as_str() || !state.search_submitted {
                pending.outline.query = text.to_string();
                pending.outline.hits_y = 0.0;
                pending.outline.selected_hit = None;
                pending.outline.table = None;
            }
            pending.outline.submitted = state.search_submitted;
            return Some(pending);
        }
        self.capture_visit().or_else(|| {
            Some(Visit {
                outline: self.capture_outline(&state, state.line),
                tables: TableVisits::default(),
                root: state.root.clone()?,
                path: state.path.clone()?,
                revision: String::new(),
                line: state.line,
                mode: state.mode,
            })
        })
    }

    pub(crate) fn leave_session(&self) {
        self.cancel_picker();
        if self.location().is_some() && !self.has_unsaved_work() {
            self.finish_close();
        }
    }

    pub(crate) fn resume_visit(self: &Rc<Self>, visit: Visit) {
        self.open_target(OpenTarget {
            root: visit.root.clone(),
            path: visit.path.clone(),
            origin: Origin::Session(visit),
            line: None,
            heading: None,
            comment: None,
        });
    }

    fn capture_tables(&self, state: &State) -> TableVisits {
        TableVisits {
            filters: state
                .table_filters
                .iter()
                .take(32)
                .map(|(&id, columns)| (id, columns.clone()))
                .collect(),
            positions: self.table_positions(state, state.returning_tables.clone()),
        }
    }

    fn table_positions(
        &self,
        state: &State,
        mut positions: HashMap<usize, TableVisit>,
    ) -> HashMap<usize, TableVisit> {
        let Some(index) = &state.index else {
            return positions;
        };
        for (&id, table) in state.tables.iter().chain(self.flow_tables.borrow().iter()) {
            if table.generation != state.generation || table.revision != index.revision {
                continue;
            }
            let widths = table.widths.borrow();
            let scroll = table.scroll_position();
            let single_line = table.actions.single_line();
            if table.start.get() == 0 && widths.is_empty() && scroll.is_none() && !single_line {
                positions.remove(&id);
                continue;
            }
            if positions.len() >= 32 && !positions.contains_key(&id) {
                continue;
            }
            positions.insert(
                id,
                TableVisit {
                    single_line,
                    first: table.start.get(),
                    scroll,
                    widths: widths.clone(),
                },
            );
        }
        positions
    }

    fn remember_tables(&self) {
        // A mode or fragment change also replaces the GTK table widgets.
        // Carry only adjustment values and settings across that boundary.
        let mut state = self.state.borrow_mut();
        let positions = std::mem::take(&mut state.returning_tables);
        state.returning_tables = self.table_positions(&state, positions);
    }

    fn capture_visit(&self) -> Option<Visit> {
        #[cfg(feature = "reader-sdk-check")]
        if let Some(visit) = self.sdk_visit() {
            return Some(visit);
        }
        let state = self.state.borrow();
        let line = self.position_line(true);
        Some(Visit {
            outline: self.capture_outline(&state, line),
            tables: self.capture_tables(&state),
            root: state.root.clone()?,
            path: state.path.clone()?,
            revision: state.index.as_ref()?.revision.clone(),
            line,
            mode: state.mode,
        })
    }

    fn open_target(self: &Rc<Self>, target: OpenTarget) {
        self.cancel_picker();
        if !self.state.borrow().can_open_target() {
            return;
        }
        if self.state.borrow().dirty {
            self.confirm_unsaved(LeavePage::Open(Box::new(target)));
            return;
        }
        // History belongs to this reader, never to a GTK row or a live lease.
        // Only consume a visit after the dirty and busy guards have succeeded.
        let restore = match target.origin {
            Origin::Host => {
                self.visits.borrow_mut().clear();
                None
            }
            Origin::Link => {
                if let Some(visit) = self
                    .capture_visit()
                    .filter(|v| v.path != target.path || v.root != target.root)
                {
                    let mut visits = self.visits.borrow_mut();
                    if visits.len() == 4 {
                        visits.remove(0);
                    }
                    visits.push(visit);
                }
                None
            }
            Origin::Session(visit) => {
                self.visits.borrow_mut().clear();
                Some(visit)
            }
            Origin::Reload => self.capture_visit(),
            Origin::Back => {
                let mut visits = self.visits.borrow_mut();
                if visits
                    .last()
                    .is_none_or(|v| v.root != target.root || v.path != target.path)
                {
                    return;
                }
                visits.pop()
            }
        };
        #[cfg(feature = "reader-sdk-check")]
        self.retire_sdk();
        self.sync_back();
        let close_old = self.state.borrow().busy;
        #[cfg(feature = "reader-sdk-check")]
        let close_old = close_old
            || (self.sdk.factory.get().is_some() && self.state.borrow().reader_id.is_some());
        if self.gateway.get().startup_status().is_none() && close_old {
            // Close is serialized behind the old Open, even if its reply
            // hasn't arrived yet. Retire the old reader even when the new
            // path is denied. The new generation rejects late UI replies.
            self.request("close", Request::Close);
        }
        self.clear_flow_preview();
        let OpenTarget {
            origin: _,
            root,
            path,
            line,
            heading,
            comment,
        } = target;
        let (comment, target_mark) = match comment {
            Some((query, target)) => (Some(query), target),
            None => (None, None),
        };
        let generation = self.state.borrow().generation + 1;
        *self.state.borrow_mut() = State {
            generation,
            busy: true,
            path: Some(path.to_owned()),
            root: Some(root.to_owned()),
            line: line.unwrap_or(1),
            line_reference: line.is_some() || heading.is_some(),
            initial_heading: heading,
            restore,
            comment_kind: comment
                .as_ref()
                .map_or(studio_markdown_native::quote::Kind::Auto, |q| {
                    q.anchor.text_kind
                }),
            initial_comment: comment,
            target_mark,
            ..State::default()
        };
        self.stack.set_visible_child_name("pending");
        self.widget.set_visible(true);
        if let Some(callback) = self.on_open.borrow().as_ref() {
            callback();
        }
        crate::i18n_ui::literal(
            &self.title,
            "label",
            &path.file_name().unwrap_or_default().to_string_lossy(),
        );
        let relative = path.strip_prefix(&root).unwrap_or(&path);
        let context = relative
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or(&root);
        crate::i18n_ui::literal(&self.path_label, "label", &context.to_string_lossy());
        self.blocks.remove_all();
        self.reset_outline();
        let saved = self
            .state
            .borrow()
            .restore
            .as_ref()
            .map(|visit| visit.outline.clone());
        if let Some(saved) = saved {
            self.search.set_text(&saved.query);
            self.state.borrow_mut().search_submitted = saved.submitted;
            self.filter.set_text(&saved.filter);
            if let Some(drawer) = saved.drawer {
                self.show_drawer(drawer, false);
            }
        }
        self.source_view.buffer().set_text("");
        self.open_when_ready();
        self.update();
    }

    pub fn event(self: &Rc<Self>, response: Response) {
        if response.key == Self::flow_key(self.key) {
            self.flow_diagrams.event(response);
            return;
        }
        if response.key != self.key || response.generation != self.state.borrow().generation {
            return;
        }
        if response.kind == "diagram"
            && !self
                .state
                .borrow()
                .diagrams
                .values()
                .any(|d| d.serial.get() == response.serial)
        {
            return;
        }
        if response.kind == "table"
            && !self
                .state
                .borrow()
                .tables
                .values()
                .chain(self.flow_tables.borrow().values())
                .any(|t| t.active.get() && t.serial.get() == response.serial)
        {
            return;
        }
        if response.kind != "table"
            && response.kind != "diagram"
            && response.kind != "mutation"
            && self.state.borrow().latest.get(response.kind) != Some(&response.serial)
        {
            return;
        }
        let result = match response.result {
            Ok(result) => result,
            Err(error) => {
                if response.kind == "fragment" {
                    self.state.borrow_mut().preview_error = Some(error.clone());
                }
                if response.kind == "resume" {
                    self.state.borrow_mut().service_notice = Some("Document recovery failed. Save is disabled; your edits are kept in memory.");
                }
                if response.kind == "locate-quote" {
                    self.state.borrow_mut().locating_quote = false;
                    self.state.borrow_mut().comment_notice =
                        Some("Comment lookup failed. The saved location is unverified.");
                    let line = self.state.borrow().line;
                    self.state.borrow_mut().busy = false;
                    self.state.borrow_mut().mode = Mode::Source;
                    self.load_line(line);
                    self.error(&error);
                    return;
                }
                if response.kind == "table" {
                    let table = self
                        .state
                        .borrow()
                        .tables
                        .values()
                        .chain(self.flow_tables.borrow().values())
                        .find(|t| t.active.get() && t.serial.get() == response.serial)
                        .cloned();
                    if let Some(table) = table {
                        table.update_pager();
                    }
                }
                let mut state = self.state.borrow_mut();
                if response.kind == "diagram" {
                    for diagram in state.diagrams.values() {
                        if diagram.serial.get() == response.serial {
                            diagram.label.set_text(&error);
                        }
                    }
                } else if matches!(
                    response.kind,
                    "open" | "resume" | "index" | "fragment" | "source" | "edit" | "save"
                ) {
                    state.busy = false;
                    if response.kind == "source" {
                        state.source_caret = None;
                    }
                    if response.kind == "save" {
                        state.saving = false;
                        state.save_error = Some(error.clone());
                    }
                    state.pending_navigation = None;
                    state.after_save = None;
                }
                drop(state);
                // Document notices must not outlive the file in a chat toast.
                if !matches!(response.kind, "fragment" | "save") {
                    self.error(&error);
                }
                self.update();
                return;
            }
        };
        match result {
            Reply::Resumed { reader_id, editor } => {
                self.session_valid.set(true);
                let (line, mode) = {
                    let mut state = self.state.borrow_mut();
                    state.reader_id = Some(reader_id);
                    state.editor = editor;
                    state.busy = false;
                    state.service_notice = None;
                    (state.line, state.mode)
                };
                if mode != Mode::Edit {
                    self.load_line(line);
                }
            }
            Reply::Open {
                read_only,
                reader_id,
            } => {
                self.session_valid.set(true);
                let mut state = self.state.borrow_mut();
                state.service_notice = None;
                state.read_only = read_only;
                state.reader_id = Some(reader_id);
                drop(state);
                self.request("index", Request::Index);
            }
            Reply::Index(None) => {
                let weak = Rc::downgrade(self);
                let generation = response.generation;
                glib::timeout_add_local_once(Duration::from_millis(120), move || {
                    if let Some(reader) = weak.upgrade() {
                        if reader.state.borrow().generation == generation {
                            reader.request("index", Request::Index);
                        }
                    }
                });
            }
            Reply::Index(Some(index)) => {
                let restore = self.state.borrow_mut().restore.take();
                let returning = restore.is_some();
                let mut tables = None;
                let mut outline = None;
                if let Some(visit) = restore {
                    let mut state = self.state.borrow_mut();
                    if visit.revision.is_empty() || visit.revision == index.revision {
                        state.line = visit.line.clamp(1, index.source_lines.max(1));
                        if !visit.revision.is_empty() {
                            tables = Some(visit.tables);
                            outline = Some(visit.outline);
                        }
                    }
                    state.mode = if visit.mode == Mode::Edit && state.read_only {
                        Mode::Source
                    } else {
                        visit.mode
                    };
                }
                let initial = self.state.borrow_mut().initial_heading.take();
                if let Some(initial) = initial {
                    if let Some(line) = index.fragment_line(&initial) {
                        self.state.borrow_mut().line = line;
                    } else if !initial.is_empty() {
                        self.missing_fragment();
                    }
                }
                {
                    let mut state = self.state.borrow_mut();
                    if state.line_reference {
                        if !index.toc.iter().any(|heading| heading.line <= state.line) {
                            state.mode = Mode::Source;
                        }
                        state.line_reference = false;
                    }
                }
                crate::i18n_ui::literal(&self.title, "label", &index.name);
                self.headings.load(
                    Some(index.clone()),
                    &self.filter.text(),
                    outline
                        .as_ref()
                        .map_or(&[][..], |visit| visit.folded.as_slice()),
                );
                self.contents.set_visible(!index.toc.is_empty());
                if index.toc.is_empty() && self.active_drawer() == Some(Drawer::Contents) {
                    self.hide_drawer();
                }
                let line = self.state.borrow().line;
                {
                    let mut state = self.state.borrow_mut();
                    if state
                        .index
                        .as_ref()
                        .is_none_or(|previous| previous.revision != index.revision)
                    {
                        state.paragraphs.clear();
                        state.table_filters.clear();
                        state.returning_tables.clear();
                    }
                    if let Some(tables) = tables {
                        state.returning_tables = tables.positions;
                        for (id, columns) in tables.filters.into_iter().rev() {
                            state.table_filters.put(id, columns);
                        }
                    }
                    state.index = Some(index);
                }
                self.state.borrow_mut().busy = false;
                let mut matched_table = None;
                if let Some(saved) = outline {
                    if self.filter.text().as_str() == saved.filter {
                        if let Some(position) =
                            saved.heading.and_then(|row| self.headings.position(row))
                        {
                            self.heading_selection.set_selected(position);
                        }
                        self.heading_scroll.restore(saved.headings_y);
                    }
                    if self.state.borrow().search_submitted
                        && self.search.text().as_str() == saved.query
                    {
                        let mut state = self.state.borrow_mut();
                        state.hits_y = saved.hits_y;
                        state.selected_hit = saved.selected_hit;
                        matched_table = saved.table;
                    }
                }
                self.rebuild_edit_marks();
                let comment = self.state.borrow_mut().initial_comment.take();
                if let Some(query) = comment {
                    let mut state = self.state.borrow_mut();
                    state.line = state
                        .line
                        .min(state.index.as_ref().unwrap().source_lines)
                        .max(1);
                    // An immutable native selection has a stronger identity
                    // than a literal search. Verify it against the loaded page.
                    if state.target_mark.is_some()
                        && !query.anchor.base_hash.is_empty()
                        && state
                            .index
                            .as_ref()
                            .is_some_and(|i| i.revision == query.anchor.base_hash)
                    {
                        state.mode = if query.anchor.text_kind
                            == studio_markdown_native::quote::Kind::Flow
                        {
                            Mode::Preview
                        } else {
                            Mode::Source
                        };
                        state.comment_notice =
                            Some("Comment lookup failed. The saved location is unverified.");
                        let line = state.line;
                        drop(state);
                        self.load_line_at(line, true);
                        return;
                    }
                    state.target_mark = None;
                    state.busy = true;
                    state.locating_quote = true;
                    drop(state);
                    crate::i18n_ui::bind(&self.status, "label", "Locating comment quote…");
                    if self
                        .request("locate-quote", Request::LocateQuote(query))
                        .is_none()
                    {
                        let line = self.state.borrow().line;
                        self.state.borrow_mut().busy = false;
                        self.state.borrow_mut().locating_quote = false;
                        self.state.borrow_mut().mode = Mode::Source;
                        self.state.borrow_mut().comment_notice =
                            Some("Comment lookup failed. The saved location is unverified.");
                        self.load_line(line);
                    }
                    self.update();
                    return;
                }
                let navigation = self.state.borrow_mut().pending_navigation.take();
                if let Some(navigation) = navigation {
                    self.navigate(navigation);
                } else {
                    self.load_target(line, returning, matched_table);
                }
                // Give loading the page priority over refreshing search hits.
                if self.state.borrow().search_submitted {
                    self.submit_search();
                }
            }
            Reply::LocatedQuote(located) => {
                use studio_markdown_native::quote::{Kind, Status};
                let mut state = self.state.borrow_mut();
                state.busy = false;
                state.locating_quote = false;
                state.comment_notice = match located.status {
                    Status::Unique => None,
                    Status::Missing => Some("Comment quote was not found. The saved location is unverified."),
                    Status::Ambiguous => Some("Comment quote matches multiple passages. The saved location is unverified."),
                    Status::Limited => Some("Comment lookup reached a rendering limit. The saved location is unverified."),
                };
                if let Some(position) = located.position {
                    state.line = position.line;
                }
                state.mode = if located.status != Status::Unique
                    || state.comment_kind == Kind::Source
                    || (state.comment_kind == Kind::Auto && located.text_kind == Some(Kind::Source))
                    || !state
                        .index
                        .as_ref()
                        .unwrap()
                        .toc
                        .iter()
                        .any(|h| h.line <= state.line)
                {
                    Mode::Source
                } else {
                    Mode::Preview
                };
                let line = state.line;
                drop(state);
                self.load_line_at(line, true);
            }
            Reply::SelectableFragment {
                page,
                line,
                prepared,
            } => {
                #[cfg(debug_assertions)]
                let mount_started = std::time::Instant::now();
                let anchor = {
                    let state = self.state.borrow();
                    if state.mode != Mode::Preview
                        || state
                            .index
                            .as_ref()
                            .is_none_or(|i| i.revision != prepared.revision)
                    {
                        return;
                    }
                    state.anchor_line
                };
                self.remember_tables();
                self.clear_flow_preview();
                {
                    let mut state = self.state.borrow_mut();
                    state.page = page;
                    state.line = if state.exact_preview { anchor } else { line };
                    state.busy = false;
                    state.tables.clear();
                    state.diagrams.clear();
                }
                self.blocks.remove_all();
                match self.flow_view(*prepared) {
                    Ok(view) => {
                        let target = self.state.borrow().search_table.as_ref().map(|(id, _)| *id);
                        let offset = target.and_then(|table| {
                            view.document.objects.iter().find_map(|object| {
                                matches!(object.kind, studio_markdown_native::flow::ObjectKind::Table {
                                    id: Some(id), ..
                                } if id == table).then_some(object.characters.start)
                            })
                        }).or_else(|| view.document.segments.iter()
                            .find(|s| s.source.end_line >= anchor)
                            .map(|s| s.characters.start)).unwrap_or(0);
                        let buffer = view.widget.buffer();
                        buffer.place_cursor(&buffer.iter_at_offset(offset as i32));
                        self.preview_scroll.set_child(Some(&view.widget));
                        #[cfg(debug_assertions)]
                        view.mount_us.set(mount_started.elapsed().as_micros());
                        let widget = view.widget.clone();
                        self.bind_mark_view(&widget);
                        self.flow_preview.replace(Some(view));
                        self.refresh_marks();
                        self.scroll_flow_after_layout(&widget);
                    }
                    Err(error) => self.state.borrow_mut().preview_error = Some(error),
                }
            }
            Reply::Fragment { page, line, blocks } => {
                self.remember_tables();
                self.clear_flow_preview();
                let anchor = self.state.borrow().anchor_line;
                let target = self.state.borrow().search_table.as_ref().map(|(id, _)| *id);
                let position = blocks
                    .iter()
                    .position(|row| match (target, &row.block.kind) {
                        (Some(table), BlockKind::Table { id: Some(id), .. }) => *id == table,
                        (Some(_), _) => false,
                        _ => row.block.source.end_line >= anchor,
                    })
                    .unwrap_or(0);
                let mut state = self.state.borrow_mut();
                state.page = page;
                state.line = if state.exact_preview { anchor } else { line };
                state.busy = false;
                state.tables.clear();
                if state.reset_paragraphs {
                    for row in &blocks {
                        state.paragraphs.pop(&row.block.source.start);
                    }
                    state.reset_paragraphs = false;
                }
                state.diagrams.clear();
                drop(state);
                let values = blocks
                    .into_iter()
                    .map(glib::BoxedAnyObject::new)
                    .collect::<Vec<_>>();
                self.blocks.splice(0, self.blocks.n_items(), &values);
                if self.blocks.n_items() > 0 {
                    let scroll = gtk::ScrollInfo::new();
                    scroll.set_enable_vertical(true);
                    self.preview.scroll_to(
                        position as u32,
                        gtk::ListScrollFlags::empty(),
                        Some(scroll),
                    );
                } else {
                    self.preview_scroll.vadjustment().set_value(0.0);
                }
            }
            Reply::Table(page) => {
                let table = self
                    .flow_tables
                    .borrow()
                    .get(&page.id)
                    .filter(|t| t.serial.get() == response.serial)
                    .cloned()
                    .or_else(|| self.state.borrow().tables.get(&page.id).cloned());
                if let Some(table) = table {
                    if table.active.get() && table.serial.get() == response.serial {
                        table.apply(page);
                    }
                }
            }
            Reply::Diagram { id, image } => {
                if let Some(diagram) = self.state.borrow().diagrams.get(&id) {
                    if diagram.serial.get() == response.serial {
                        diagram.picture.set_diagram(image);
                        diagram.picture.set_visible(true);
                        diagram.label.set_visible(false);
                    }
                }
            }
            Reply::Source(window) => {
                let target = self.state.borrow_mut().source_caret.take();
                let source_bytes = self
                    .state
                    .borrow()
                    .index
                    .as_ref()
                    .map_or(0, |i| i.source_bytes);
                let line = if let Some(line) = target {
                    if !window.contains_caret_line(line, source_bytes) {
                        // A saved edit may have grown beyond a source window's
                        // byte budget. Read the exact line once in that case.
                        self.request(
                            "source",
                            Request::Source {
                                line,
                                offset: None,
                                previous: false,
                            },
                        );
                        self.update();
                        return;
                    }
                    line
                } else {
                    window.line
                };
                self.apply_source_window(window, line);
            }
            Reply::Edit(page) => {
                self.edit_line.set(page.window.line);
                {
                    let mut state = self.state.borrow_mut();
                    state.loading_editor = true;
                    state.edit_bytes = page.window.text.len();
                }
                let buffer = self.edit_view.buffer();
                buffer.set_enable_undo(false);
                crate::source_surface::set_text(&buffer, &page.window.text);
                buffer.place_cursor(&buffer.start_iter());
                self.edit_view
                    .scroll_to_mark(&buffer.get_insert(), 0.0, true, 0.0, 0.0);
                self.saved_edit_lines.set(buffer.line_count() as usize);
                buffer.set_enable_undo(true);
                buffer.set_modified(false);
                let mut state = self.state.borrow_mut();
                state.line = page.window.line;
                state.editor = Some(page);
                state.loading_editor = false;
                state.dirty = false;
                state.busy = false;
                drop(state);
                self.rebuild_edit_marks();
            }
            Reply::Saved(page) => {
                self.saved_edit_lines
                    .set(self.edit_view.buffer().line_count() as usize);
                self.invalidate_search();
                let warning = page.warning.clone();
                let next = {
                    let mut state = self.state.borrow_mut();
                    state.busy = false;
                    state.saving = false;
                    state.save_error = None;
                    state.dirty = false;
                    state.source = None;
                    // Save statistics belong to the new snapshot; the old
                    // shared index remains immutable until refresh completes.
                    crate::i18n_ui::bind_format(
                        &self.status,
                        "label",
                        "Saved {lines} lines · {bytes} bytes",
                        &[
                            ("lines", &page.source_lines.to_string()),
                            ("bytes", &page.source_bytes.to_string()),
                        ],
                    );
                    let old_end = state.editor.as_ref().map(|old| old.window.end);
                    if let Some(Navigation::Offset(offset, previous)) =
                        state.pending_navigation.as_mut()
                    {
                        if !*previous && Some(*offset) == old_end {
                            *offset = page.window.end;
                        }
                    }
                    state.editor = Some(page);
                    state.after_save.take()
                };
                self.edit_view.buffer().set_modified(false);
                if let Some(warning) = warning {
                    self.error(&warning);
                }
                if let Some(action) = next {
                    self.leave_page(action);
                    return;
                }
                // Read the new source index before cross-page navigation. Keep
                // the current GTK buffer and its undo history while it indexes.
                self.state.borrow_mut().busy = true;
                self.request("index", Request::Index);
            }
            Reply::Search(hits) => {
                self.clear_search_results();
                if hits.is_empty() {
                    let empty = gtk::Label::builder()
                        .margin_top(8)
                        .margin_bottom(8)
                        .css_classes(["dim-label"])
                        .build();
                    crate::i18n_ui::bind(&empty, "label", "No matches found");
                    let row = gtk::ListBoxRow::builder()
                        .selectable(false)
                        .activatable(false)
                        .child(&empty)
                        .build();
                    self.search_rows.append(&row);
                }
                for hit in hits {
                    let button = gtk::Button::builder()
                        .child(
                            &gtk::Label::builder()
                                .label(format!(
                                    "{} · {}",
                                    hit.line,
                                    hit.preview.trim_end_matches(['\r', '\n'])
                                ))
                                .wrap(true)
                                .wrap_mode(gtk::pango::WrapMode::WordChar)
                                .lines(3)
                                .ellipsize(gtk::pango::EllipsizeMode::End)
                                .max_width_chars(28)
                                .xalign(0.0)
                                .build(),
                        )
                        .build();
                    button.add_css_class("flat");
                    let weak = Rc::downgrade(self);
                    button.connect_clicked(move |button| {
                        if let Some(reader) = weak.upgrade().filter(|r| {
                            button.is_ancestor(&r.search_rows)
                                && r.active_drawer() == Some(Drawer::Search)
                        }) {
                            reader.open_match(&hit);
                        }
                    });
                    self.search_rows.append(&button);
                }
                let (y, selected) = {
                    let mut state = self.state.borrow_mut();
                    (std::mem::take(&mut state.hits_y), state.selected_hit.take())
                };
                if let Some(row) = self
                    .search_rows
                    .row_at_index(selected.unwrap_or(0))
                    .filter(|r| r.is_selectable())
                {
                    self.search_rows.select_row(Some(&row));
                }
                self.hits_scroll.restore(y);
            }
            Reply::Ack => {}
        }
        self.update();
    }

    fn apply_source_window(self: &Rc<Self>, window: SourceWindow, line: usize) {
        self.marks.clear();
        self.source_layout.clear();
        self.source_revealing.set(true);
        self.source_scroll
            .set_vscrollbar_policy(gtk::PolicyType::External);
        self.source_line.set(window.line);
        let buffer = self.source_view.buffer();
        crate::source_surface::set_text(&buffer, &window.text);
        // Explicitly place the mark: set_text otherwise leaves it at EOF. A
        // retained window keeps context above the caret, including at EOF.
        let cursor = buffer
            .iter_at_line(line.saturating_sub(window.line).min(i32::MAX as usize) as i32)
            .unwrap_or_else(|| buffer.start_iter());
        buffer.place_cursor(&cursor);
        // A wrapped source window can change the scrollbar range by several
        // orders of magnitude. Install the buffer before mapping its scroll
        // view. At byte zero there is no mark to reveal offscreen.
        if cursor.is_start() {
            self.source_scroll.vadjustment().set_value(0.0);
        } else {
            self.source_view
                .scroll_to_mark(&buffer.get_insert(), 0.0, true, 0.0, 0.0);
        }
        self.stack.set_visible_child_name("source");
        // An in-place page turn does not produce a new map signal.
        self.source_layout.queue(&self.source_scroll);
        let mut state = self.state.borrow_mut();
        state.line = window.line + cursor.line() as usize;
        state.source_caret = None;
        state.source = Some(window);
        state.busy = false;
        drop(state);
        self.refresh_marks();
    }

    fn show_mode(&self, mode: Mode) {
        self.stack.set_visible_child_name(if mode == Mode::Source {
            "pending"
        } else {
            mode.name()
        });
    }

    fn set_mode(self: &Rc<Self>, mode: Mode) {
        if self.state.borrow().mode == mode {
            return;
        }
        if self.state.borrow().busy {
            self.sync_modes();
            return;
        }
        // Preserve a return to an existing edit buffer, including its undo
        // history. A fresh edit opens where the user is reading.
        let line =
            if mode == Mode::Edit && self.source_mode() && self.state.borrow().editor.is_some() {
                self.source_line.get() + Self::caret_line(&self.source_view)
            } else {
                self.current_line()
            };
        let (source, source_context) = if mode == Mode::Source {
            let state = self.state.borrow();
            state.index.as_ref().map_or((None, None), |index| {
                let line = line.clamp(1, index.source_lines.max(1));
                // A long physical line may span several byte windows. Its line
                // number alone cannot identify the current editor's context.
                let editing = (state.mode == Mode::Edit)
                    .then_some(state.editor.as_ref())
                    .flatten();
                let cached = state
                    .source
                    .as_ref()
                    .filter(|window| {
                        window.contains_caret_line(line, index.source_bytes)
                            && (!single_source_page(index)
                                || (window.start == 0 && window.end == index.source_bytes))
                            && (!window.text.is_empty() || index.source_bytes == 0)
                            && editing.is_none_or(|page| {
                                window.start < page.window.end && page.window.start < window.end
                            })
                    })
                    .map(|window| (window.clone(), line));
                // Edit text normalizes CRLF. Reuse its saved bounds, never its
                // text, when raw Source is absent. Require the same snapshot.
                let edited = editing
                    .filter(|page| page.revision == index.revision)
                    .map(|page| &page.window);
                let context = edited
                    .filter(|window| {
                        !single_source_page(index)
                            && window.contains_caret_line(line, index.source_bytes)
                    })
                    .map(|window| {
                        let previous =
                            line == index.source_lines && window.end == index.source_bytes;
                        (
                            if previous { window.end } else { window.start },
                            previous,
                            line,
                        )
                    });
                (cached, context)
            })
        } else {
            (None, None)
        };
        if mode != Mode::Preview {
            self.remember_tables();
            self.clear_flow_preview();
        }
        self.state.borrow_mut().mode = mode;
        if let Some(scroll) = self
            .stack
            .visible_child()
            .and_downcast::<gtk::ScrolledWindow>()
        {
            // End any in-flight scroll before unmapping the old mode. GTK
            // 4.22's animation teardown can reenter a value-changed handler
            // while detaching its frame clock and disconnect handler zero.
            // Setting the existing value uses GTK's public, nonanimated path;
            // normal scrolling and animations in the new mode remain enabled.
            for adjustment in [scroll.hadjustment(), scroll.vadjustment()] {
                adjustment.set_value(adjustment.value());
            }
        }
        self.show_mode(mode);
        let keep_editor = {
            let state = self.state.borrow();
            state.editor.as_ref().is_some_and(|page| {
                state.dirty
                    || state.index.as_ref().is_some_and(|index| {
                        page.revision == index.revision
                            && page.window.contains_caret_line(line, index.source_bytes)
                    })
            })
        };
        if let Some((window, line)) = source {
            self.apply_source_window(window, line);
        } else if let Some((offset, previous, line)) = source_context {
            let mut state = self.state.borrow_mut();
            state.busy = true;
            state.source_caret = Some(line);
            drop(state);
            crate::i18n_ui::bind(&self.status, "label", "Loading page…");
            self.request(
                "source",
                Request::Source {
                    line: 1,
                    offset: Some(offset),
                    previous,
                },
            );
        } else if mode != Mode::Edit || !keep_editor {
            self.load_line(line);
        }
        self.update();
    }

    fn unsaved_dialog(&self, heading: &str) -> adw::MessageDialog {
        let dialog = adw::MessageDialog::builder()
            .transient_for(&self.window)
            .modal(true)
            .destroy_with_parent(true)
            .build();
        crate::i18n_ui::bind(&dialog, "heading", heading);
        for (id, label) in [
            ("cancel", "Cancel"),
            ("discard", "Discard"),
            ("save", "Save"),
        ] {
            dialog.add_response(id, label);
            crate::i18n_ui::response(&dialog, id, label);
        }
        dialog.set_close_response("cancel");
        dialog.set_default_response(Some("save"));
        dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
        dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        dialog
    }

    fn confirm_unsaved(self: &Rc<Self>, action: LeavePage) {
        let mut state = self.state.borrow_mut();
        let (dialog, destination) = if let Some((dialog, pending)) = &mut state.confirmation {
            if matches!(pending, LeavePage::Open(_)) && matches!(action, LeavePage::Open(_)) {
                *pending = action;
            }
            (dialog.clone(), pending.destination())
        } else {
            drop(state);
            let dialog = self.unsaved_dialog(action.heading());
            let destination = action.destination();
            let weak = Rc::downgrade(self);
            dialog.connect_response(None, move |dialog, response| {
                let Some(reader) = weak.upgrade() else { return };
                let mut state = reader.state.borrow_mut();
                // Resume advances the worker generation for the same edited
                // page. Replacing or closing a file resets State, so dialog
                // identity rejects stale responses without stranding Resume.
                if state
                    .confirmation
                    .as_ref()
                    .is_none_or(|(current, _)| current != dialog)
                {
                    return;
                }
                let Some((_, action)) = state.confirmation.take() else {
                    return;
                };
                if state.saving || !state.dirty {
                    return;
                }
                drop(state);
                match response {
                    "discard" if dialog.is_response_enabled("discard") => {
                        reader.state.borrow_mut().dirty = false;
                        reader.leave_page(action);
                    }
                    "save" if dialog.is_response_enabled("save") => reader.save_then(Some(action)),
                    _ => {}
                }
            });
            state = self.state.borrow_mut();
            state.confirmation = Some((dialog.clone(), action));
            (dialog, destination)
        };
        drop(state);
        self.update_save_actions(&self.state.borrow());
        let mut body = vec![crate::i18n_ui::Part::message(
            "The current edit page has unsaved changes.",
            &[],
        )];
        if let Some(name) = destination {
            body.push(crate::i18n_ui::Part::message(
                "Continue to “{file}”.",
                &[("file", &name)],
            ));
        }
        crate::i18n_ui::bind_parts(&dialog, "body", body, "\n");
        dialog.present();
    }

    fn leave_page(self: &Rc<Self>, action: LeavePage) {
        match action {
            LeavePage::Open(target) => self.open_target(*target),
            LeavePage::Close => self.finish_close(),
            LeavePage::Quit => self.window.close(),
        }
    }

    // A wheel or scrollbar gesture moves the viewport without moving the
    // insertion mark. Prefer an intentional visible caret. Otherwise sample
    // the reading line with the same context inset used during restoration.
    fn reading_iter(view: &gtk::TextView) -> gtk::TextIter {
        let buffer = view.buffer();
        let cursor = buffer.iter_at_mark(&buffer.get_insert());
        let area = view.visible_rect();
        if !view.is_mapped() || area.height() <= 0 {
            return cursor;
        }
        let glyph = view.iter_location(&cursor);
        if glyph.y() < area.y() + area.height() && glyph.y() + glyph.height() > area.y() {
            return cursor;
        }
        let context = Self::reading_inset(f64::from(area.height())) as i32;
        view.line_at_y(area.y() + context).0
    }

    fn reading_inset(height: f64) -> f64 {
        (height * 0.12).min(96.0)
    }

    fn caret_line(view: &sourceview::View) -> usize {
        let buffer = view.buffer();
        buffer.iter_at_mark(&buffer.get_insert()).line() as usize
    }

    fn current_line(&self) -> usize {
        self.position_line(false)
    }

    fn position_line(&self, for_visit: bool) -> usize {
        let state = self.state.borrow();
        if state.mode == Mode::Preview {
            if let Some(view) = self.flow_preview.borrow().as_ref() {
                let buffer = view.widget.buffer();
                let cursor = if self.flow_scroll.borrow().is_some() {
                    buffer.iter_at_mark(&buffer.get_insert())
                } else {
                    Self::reading_iter(&view.widget)
                };
                let at = cursor.offset() as usize;
                if let Some((table, _)) = &state.search_table {
                    if view.document.objects.iter().any(|object| object.characters.start == at
                        && matches!(object.kind, studio_markdown_native::flow::ObjectKind::Table {
                            id: Some(id), ..
                        } if id == *table)) {
                        return state.anchor_line;
                    }
                }
                let index = view
                    .document
                    .segments
                    .partition_point(|s| s.characters.start <= at)
                    .saturating_sub(1);
                if let Some(segment) = view.document.segments.get(index) {
                    let start = buffer.iter_at_offset(segment.characters.start as i32);
                    return (segment.source.line + (cursor.line() - start.line()).max(0) as usize)
                        .min(segment.source.end_line.max(segment.source.line));
                }
            }
        }
        // A newly loaded page can still have the previous allocation. Edit
        // follows the insertion point except when recording a reading visit.
        let (view, base, sample) = match state.mode {
            Mode::Source => (
                &self.source_view,
                self.source_line.get(),
                !self.source_revealing.get(),
            ),
            Mode::Edit => (&self.edit_view, self.edit_line.get(), for_visit),
            Mode::Preview => return state.line,
        };
        base + if sample {
            Self::reading_iter(view.upcast_ref()).line() as usize
        } else {
            Self::caret_line(view)
        }
    }

    fn rebuild_edit_marks(&self) {
        let buffer = self.edit_view.buffer();
        let mut state = self.state.borrow_mut();
        if state.dirty {
            return;
        }
        for (_, mark) in state.edit_marks.drain(..) {
            if !mark.is_deleted() {
                buffer.delete_mark(&mark);
            }
        }
        let Some(page) = &state.editor else { return };
        let Some(index) = &state.index else { return };
        let marks = index
            .toc
            .iter()
            .filter(|heading| {
                heading.line >= page.window.line && heading.line <= page.window.end_line
            })
            .filter_map(|heading| {
                buffer
                    .iter_at_line((heading.line - page.window.line) as i32)
                    .map(|iter| (heading.line, buffer.create_mark(None, &iter, false)))
            })
            .collect();
        state.edit_marks = marks;
    }

    fn navigate(self: &Rc<Self>, navigation: Navigation) {
        if self.state.borrow().busy {
            return;
        }
        if let Navigation::Line(line) = &navigation {
            let state = self.state.borrow();
            if state.mode == Mode::Edit
                && state
                    .editor
                    .as_ref()
                    .is_some_and(|page| *line >= page.window.line && *line <= page.window.end_line)
            {
                let buffer = self.edit_view.buffer();
                let mut iter = state
                    .edit_marks
                    .iter()
                    .find(|(original, _)| original == line)
                    .map(|(_, mark)| buffer.iter_at_mark(mark))
                    .or_else(|| {
                        buffer.iter_at_line(line.saturating_sub(self.edit_line.get()) as i32)
                    });
                drop(state);
                self.state.borrow_mut().reset_paragraphs = true;
                if let Some(iter) = iter.as_mut() {
                    buffer.place_cursor(iter);
                    self.edit_view.scroll_to_iter(iter, 0.15, false, 0.0, 0.0);
                }
                return;
            }
        }
        if self.state.borrow().dirty {
            self.state.borrow_mut().pending_navigation = Some(navigation);
            self.save_page();
            return;
        }
        // An explicit outline/search/page jump starts its destination context;
        // an ordinary Source/Preview switch calls load_line directly and keeps
        // the same revision's per-paragraph reading positions.
        self.state.borrow_mut().reset_paragraphs = true;
        match navigation {
            Navigation::Page(page) => {
                let mut state = self.state.borrow_mut();
                state.busy = true;
                state.exact_preview = false;
                state.search_table = None;
                state.anchor_line = state
                    .index
                    .as_ref()
                    .and_then(|index| index.pages.get(page))
                    .map_or(1, |page| page.line);
                drop(state);
                self.request("fragment", self.preview_request(page));
                self.update();
            }
            Navigation::Line(line) => {
                // An existing edit page can use live GTK marks/line positions;
                // crossing its range goes through the save boundary above.
                let in_page = self.state.borrow().mode == Mode::Edit
                    && self.state.borrow().editor.as_ref().is_some_and(|page| {
                        line >= page.window.line && line <= page.window.end_line
                    });
                if in_page {
                    let offset = line - self.edit_line.get();
                    let buffer = self.edit_view.buffer();
                    if let Some(mut iter) = buffer.iter_at_line(offset as i32) {
                        buffer.place_cursor(&iter);
                        self.edit_view
                            .scroll_to_iter(&mut iter, 0.15, false, 0.0, 0.0);
                    }
                } else {
                    self.load_line(line);
                }
            }
            Navigation::Offset(offset, previous) => {
                let mode = self.state.borrow().mode;
                let request = if mode == Mode::Edit {
                    Request::Edit {
                        line: 1,
                        offset: Some(offset),
                        previous,
                    }
                } else {
                    Request::Source {
                        line: 1,
                        offset: Some(offset),
                        previous,
                    }
                };
                let kind = if mode == Mode::Edit { "edit" } else { "source" };
                self.state.borrow_mut().busy = true;
                self.request(kind, request);
                self.update();
            }
        }
    }

    fn load_line(self: &Rc<Self>, line: usize) {
        self.load_line_at(line, false);
    }
    fn load_line_at(self: &Rc<Self>, line: usize, exact_preview: bool) {
        self.load_target(line, exact_preview, None);
    }
    fn load_target(
        self: &Rc<Self>,
        line: usize,
        exact_preview: bool,
        table: Option<(usize, usize)>,
    ) {
        let (mode, line, page, anchor) = {
            let state = self.state.borrow();
            let Some(index) = &state.index else { return };
            let line = line.clamp(1, index.source_lines.max(1));
            let anchor = if state.mode == Mode::Preview && !exact_preview {
                index
                    .toc
                    .iter()
                    .rev()
                    .find(|heading| heading.line <= line)
                    .map_or(line, |heading| heading.line)
            } else {
                line
            };
            let page = index
                .pages
                .partition_point(|page| page.line <= anchor)
                .saturating_sub(1);
            (state.mode, line, page, anchor)
        };
        let keep_editor = mode == Mode::Edit && {
            let state = self.state.borrow();
            state
                .index
                .as_ref()
                .zip(state.editor.as_ref())
                .is_some_and(|(index, page)| {
                    page.revision == index.revision
                        && page.window.contains_caret_line(line, index.source_bytes)
                })
        };
        if keep_editor {
            self.stack.set_visible_child_name("edit");
            return;
        }
        {
            let mut state = self.state.borrow_mut();
            state.busy = true;
            state.exact_preview = exact_preview && mode == Mode::Preview;
            state.anchor_line = anchor;
            state.search_table = table.map(|(id, row)| {
                (
                    id,
                    crate::document::TableSearch {
                        row,
                        line,
                        query: self.search.text().to_string(),
                    },
                )
            });
        }
        crate::i18n_ui::bind(&self.status, "label", "Loading page…");
        match mode {
            Mode::Preview => {
                self.request("fragment", self.preview_request(page));
            }
            Mode::Source => {
                // Loading at an exact line starts the page there, hiding
                // earlier lines even for tiny documents. Load a complete
                // window on every short-file entry and restore the caret.
                let complete = self
                    .state
                    .borrow()
                    .index
                    .as_deref()
                    .is_some_and(single_source_page);
                self.state.borrow_mut().source_caret = (complete && line > 1).then_some(line);
                self.request(
                    "source",
                    Request::Source {
                        line: if complete { 1 } else { line },
                        offset: None,
                        previous: false,
                    },
                );
            }
            Mode::Edit => {
                self.request(
                    "edit",
                    Request::Edit {
                        line,
                        offset: None,
                        previous: false,
                    },
                );
            }
        }
        self.show_mode(mode);
        self.update();
    }

    fn page(self: &Rc<Self>, forward: bool) {
        let navigation = {
            let state = self.state.borrow();
            if state.busy {
                return;
            }
            if state.mode == Mode::Preview {
                let Some(index) = &state.index else { return };
                let Some(current) = index.pages.get(state.page) else {
                    return;
                };
                let page = if let Some(table) = current.table {
                    let table = &index.tables[table];
                    if forward {
                        table.end_page
                    } else {
                        table.first_page.saturating_sub(1)
                    }
                } else if forward {
                    state.page + 1
                } else {
                    state.page.saturating_sub(1)
                };
                let Some(target) = index.pages.get(page) else {
                    return;
                };
                let _ = target;
                Navigation::Page(page)
            } else {
                let window = if state.mode == Mode::Edit {
                    state.editor.as_ref().map(|page| &page.window)
                } else {
                    state.source.as_ref()
                };
                let Some(window) = window else { return };
                Navigation::Offset(if forward { window.end } else { window.start }, !forward)
            }
        };
        self.navigate(navigation);
    }

    fn save_page(self: &Rc<Self>) {
        self.save_then(None);
    }

    fn save_then(self: &Rc<Self>, next: Option<LeavePage>) {
        let state = self.state.borrow();
        if state.busy || state.editor.is_none() || state.confirmation.is_some() {
            return;
        }
        drop(state);
        let buffer = self.edit_view.buffer();
        let text = buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), true)
            .to_string();
        if self.request("save", Request::Save { text }).is_some() {
            let mut state = self.state.borrow_mut();
            state.busy = true;
            state.saving = true;
            state.after_save = next;
            drop(state);
            crate::i18n_ui::bind(&self.status, "label", "Saving current page…");
            self.update();
        }
    }

    fn close(self: &Rc<Self>) {
        if self.state.borrow().saving {
            return;
        }
        if !self.state.borrow().dirty {
            self.finish_close();
            return;
        }
        self.confirm_unsaved(LeavePage::Close);
    }

    pub fn allow_window_close(self: &Rc<Self>) -> bool {
        self.cancel_picker();
        if self.state.borrow().saving {
            self.error(&crate::language::tr(
                "Wait for the current document operation before closing",
            ));
            return false;
        }
        if !self.state.borrow().dirty {
            return true;
        }
        self.confirm_unsaved(LeavePage::Quit);
        false
    }

    fn finish_close(&self) {
        #[cfg(feature = "reader-sdk-check")]
        self.retire_sdk();
        self.clear_history();
        if let Some(query) = self.sql_query.borrow_mut().take() {
            query.close();
        }
        if let Some(query) = self.query.borrow_mut().take() {
            query.close();
        }
        self.clear_flow_preview();
        self.cancel_picker();
        if self.gateway.get().startup_status().is_none() {
            self.request("close", Request::Close);
        }
        if let Some(callback) = self.on_closing.borrow().as_ref() {
            callback();
        }
        self.widget.set_visible(false);
        self.pending_spinner.set_spinning(false);
        self.blocks.remove_all();
        self.reset_outline();
        let generation = self.state.borrow().generation + 1;
        *self.state.borrow_mut() = State {
            generation,
            ..State::default()
        };
        if let Some(callback) = self.on_close.borrow().as_ref() {
            callback();
        }
    }

    fn reload(self: &Rc<Self>) {
        if self.state.borrow().dirty {
            self.error(&crate::language::tr(
                "Save or discard the edit page before reloading",
            ));
            return;
        }
        if self.state.borrow().busy {
            return;
        }
        let path = self.state.borrow().path.clone();
        let root = self.state.borrow().root.clone();
        if let (Some(path), Some(root)) = (path, root) {
            self.open_target(OpenTarget {
                origin: Origin::Reload,
                root,
                path,
                line: None,
                heading: None,
                comment: None,
            });
        }
    }
    fn capture_outline(&self, state: &State, line: usize) -> Box<OutlineVisit> {
        let heading = self.heading_selection.selected();
        let query = self.search.text().to_string();
        let table = state.search_table.as_ref().and_then(|(id, hit)| {
            (state.mode == Mode::Preview && hit.line == line && hit.query == query)
                .then_some((*id, hit.row))
        });
        Box::new(OutlineVisit {
            drawer: self.active_drawer(),
            filter: self.filter.text().to_string(),
            query,
            submitted: state.search_submitted,
            heading: self.headings.source(heading),
            folded: self.headings.folds(),
            headings_y: self.heading_scroll.value(),
            selected_hit: state
                .selected_hit
                .or_else(|| self.search_rows.selected_row().map(|row| row.index())),
            hits_y: if state.hits_y > 0.0 {
                state.hits_y
            } else {
                self.hits_scroll.value()
            },
            table,
        })
    }

    fn reset_outline(&self) {
        self.hide_drawer();
        self.headings.load(None, "", &[]);
        self.contents.set_visible(true);
        self.filter.set_text("");
        self.search.set_text("");
        self.clear_search_results();
        self.heading_scroll.reset();
        self.hits_scroll.reset();
    }

    fn activate_heading(self: &Rc<Self>, position: u32) {
        let Some(row) = self.headings.source(position) else {
            return;
        };
        let line = self
            .state
            .borrow()
            .index
            .as_ref()
            .and_then(|i| i.toc.get(row))
            .map(|h| h.line);
        if let Some(line) = line {
            self.navigate(Navigation::Line(line));
        }
    }

    fn step_match(&self, forward: bool) {
        let rows = &self.search_rows;
        let Some(last) = rows.last_child().and_downcast::<gtk::ListBoxRow>() else {
            return;
        };
        if !last.is_selectable() {
            return;
        }
        let current = rows
            .selected_row()
            .map_or(gtk::INVALID_LIST_POSITION, |row| row.index() as u32);
        let Some(position) =
            crate::workspace_header::step_result(current, last.index() as u32 + 1, forward)
        else {
            return;
        };
        let Some(row) = rows.row_at_index(position as i32) else {
            return;
        };
        rows.select_row(Some(&row));
        if let Some(bounds) = row.compute_bounds(rows) {
            self.hits_scroll
                .reveal(bounds.y().into(), (bounds.y() + bounds.height()).into());
        }
    }

    fn invalidate_search(&self) {
        self.clear_search_results();
        self.hits_scroll.reset();
        let mut state = self.state.borrow_mut();
        state.hits_y = 0.0;
        state.selected_hit = None;
        state.search_submitted = false;
        state.search_table = None;
    }

    fn submit_search(&self) {
        let query = self.search.text().to_string();
        if !query.is_empty() {
            self.request("search", Request::Search(query));
        }
    }

    fn clear_search_results(&self) {
        self.state.borrow_mut().latest.remove("search");
        while let Some(row) = self.search_rows.first_child() {
            self.search_rows.remove(&row);
        }
    }

    fn open_match(self: &Rc<Self>, hit: &crate::document::SearchHit) {
        let state = self.state.borrow();
        if state.busy {
            return;
        }
        let preview = state.mode == Mode::Preview;
        let target = state
            .index
            .as_deref()
            .and_then(|index| hit.table_target(index));
        drop(state);
        self.close_drawer();
        if preview {
            // The indexed fragment can cover only the beginning of a table.
            // Use the gateway's original row number even on later fragments.
            self.state.borrow_mut().reset_paragraphs = true;
            self.load_target(hit.line, true, target);
        } else {
            self.navigate(Navigation::Line(hit.line));
        }
    }

    fn active_drawer(&self) -> Option<Drawer> {
        self.outline.reveals_child().then(|| {
            if self.drawer.visible_child_name().as_deref() == Some("search") {
                Drawer::Search
            } else {
                Drawer::Contents
            }
        })
    }

    fn show_drawer(&self, drawer: Drawer, focus: bool) {
        let search = drawer == Drawer::Search;
        self.drawer
            .set_visible_child_name(if search { "search" } else { "contents" });
        self.outline.set_reveal_child(true);
        self.contents
            .update_state(&[gtk::accessible::State::Expanded(Some(!search))]);
        self.find
            .update_state(&[gtk::accessible::State::Expanded(Some(search))]);
        if focus {
            if search {
                self.search.grab_focus();
            } else {
                self.filter.grab_focus();
            }
        }
    }

    fn hide_drawer(&self) {
        self.outline.set_reveal_child(false);
        for button in [&self.contents, &self.find] {
            button.update_state(&[gtk::accessible::State::Expanded(Some(false))]);
        }
    }

    fn close_drawer(self: &Rc<Self>) {
        let previous = self.active_drawer();
        self.hide_drawer();
        if let Some(drawer) = previous {
            if drawer == Drawer::Search {
                self.find.grab_focus();
            } else {
                self.contents.grab_focus();
            }
        }
    }

    fn toggle_outline(self: &Rc<Self>) {
        self.toggle_drawer(Drawer::Contents);
    }

    fn toggle_search(self: &Rc<Self>) {
        self.toggle_drawer(Drawer::Search);
    }

    fn toggle_drawer(self: &Rc<Self>, drawer: Drawer) {
        if self.state.borrow().index.is_none() {
            return;
        }
        if self.active_drawer() == Some(drawer) {
            self.close_drawer();
        } else {
            self.show_drawer(drawer, true);
        }
    }

    fn missing_fragment(&self) {
        let notice = adw::Toast::new(&crate::language::tr(
            "Document fragment target is unavailable",
        ));
        notice.set_timeout(2);
        self.toast.add_toast(notice);
    }

    fn local_anchor(self: &Rc<Self>, heading: Option<&str>, line: Option<usize>) {
        let state = self.state.borrow();
        if state.busy || state.mode != Mode::Preview {
            return;
        }
        let heading = heading.filter(|s| !s.is_empty());
        let destination = heading
            .and_then(|name| state.index.as_ref()?.fragment_line(name))
            .or(line);
        drop(state);
        #[cfg(feature = "reader-sdk-check")]
        if self.sdk.navigate(heading, line) {
            return;
        }
        if let Some(line) = destination {
            // Preview reads the saved revision even when Edit holds a draft.
            // A same-file link must never reopen the document or save that draft.
            self.state.borrow_mut().reset_paragraphs = true;
            self.load_line_at(line, true);
        } else if heading.is_some() {
            self.missing_fragment();
        }
    }

    pub fn activate_link(self: &Rc<Self>, reference: &str) {
        let (root, path) = {
            let state = self.state.borrow();
            (state.root.clone(), state.path.clone())
        };
        let Some(root) = root else { return };
        match crate::links::resolve(reference, &root, path.as_deref()) {
            Ok(crate::links::Target::Heading(fragment)) => self.local_anchor(Some(&fragment), None),
            Ok(crate::links::Target::Document {
                path,
                line,
                heading,
            }) => {
                if self.state.borrow().path.as_ref() == Some(&path) {
                    self.local_anchor(heading.as_deref(), line);
                } else if path
                    .extension()
                    .and_then(|value| value.to_str())
                    .is_some_and(|extension| {
                        matches!(
                            extension.to_ascii_lowercase().as_str(),
                            "md" | "markdown" | "mdown"
                        )
                    })
                {
                    self.open_target(OpenTarget {
                        origin: Origin::Link,
                        root,
                        path,
                        line,
                        heading,
                        comment: None,
                    });
                } else if let Some(callback) = self.on_file.borrow().as_ref() {
                    let line = if crate::pdf::supports(&path) {
                        heading
                            .as_deref()
                            .and_then(|value| value.strip_prefix("page="))
                            .and_then(|value| value.parse::<usize>().ok())
                            .or(line)
                    } else {
                        line
                    };
                    callback(&root.to_string_lossy(), &path.to_string_lossy(), line);
                }
            }
            Ok(crate::links::Target::External(uri)) => {
                if let Err(error) =
                    gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE)
                {
                    self.error(&error.to_string());
                }
            }
            Err(error) => self.error(&error),
        }
    }

    fn label_link(self: &Rc<Self>, label: &gtk::Label) {
        let weak = Rc::downgrade(self);
        label.connect_activate_link(move |_, uri| {
            if let Some(reader) = weak.upgrade() {
                reader.activate_link(uri);
            }
            glib::Propagation::Stop
        });
    }
    fn error(&self, error: &str) {
        self.toast.add_toast(adw::Toast::new(error));
        self.footer_line.set(None);
        crate::i18n_ui::literal(&self.status, "label", error);
    }
    fn sync_modes(&self) {
        let mode = self.state.borrow().mode;
        for (button, value) in self
            .modes
            .iter()
            .zip([Mode::Preview, Mode::Source, Mode::Edit])
        {
            button.set_active(mode == value);
        }
    }
    fn open_table_query(&self, table: usize) {
        let state = self.state.borrow();
        let Some(index) = state
            .index
            .as_ref()
            .filter(|index| table < index.tables.len())
        else {
            return;
        };
        if !self.gateway_available() || !self.session_valid.get() || state.busy || state.dirty {
            return;
        }
        let context = crate::reader_query::Context {
            key: self.key,
            generation: state.generation,
            revision: index.revision.clone(),
        };
        if let Some(query) =
            self.sql_query.borrow().as_ref().filter(|query| {
                query.context == context && query.table == table && !query.is_closed()
            })
        {
            query.present();
            return;
        }
        let name = index.name.clone();
        drop(state);
        if let Some(query) = self.sql_query.borrow_mut().take() {
            query.close();
        }
        self.sql_query.replace(Some(crate::reader_sql_ui::Sql::new(
            &self.window,
            self.sender.clone(),
            context,
            table,
            &name,
        )));
    }

    fn open_query(&self) {
        let state = self.state.borrow();
        let Some(index) = state
            .index
            .as_ref()
            .filter(|index| crate::reader_query::jq_supported(&index.name))
        else {
            return;
        };
        if !self.gateway_available() || !self.session_valid.get() || state.busy || state.dirty {
            return;
        }
        let context = crate::reader_query::Context {
            key: self.key,
            generation: state.generation,
            revision: index.revision.clone(),
        };
        if let Some(query) = self
            .query
            .borrow()
            .as_ref()
            .filter(|query| query.context == context && !query.is_closed())
        {
            query.present();
            return;
        }
        let name = index.name.clone();
        drop(state);
        if let Some(old) = self.query.borrow_mut().take() {
            old.close();
        }
        let query =
            crate::reader_query_ui::Jq::new(&self.window, self.sender.clone(), context, &name);
        self.query.replace(Some(query));
    }

    fn bind_position(&self, index: &Index, line: usize, state: &State) {
        // The editor only owns a bounded page. Use its logical line delta
        // without scanning the page or mutating the saved index.
        let lines = if state.mode == Mode::Edit && state.dirty {
            index
                .source_lines
                .saturating_add(self.edit_view.buffer().line_count() as usize)
                .saturating_sub(self.saved_edit_lines.get())
                .max(1)
        } else {
            index.source_lines
        };
        self.footer_line.set(Some(line));
        crate::reader_frame::bind_position(
            &self.status,
            lines,
            index.source_bytes,
            line,
            state.dirty,
        );
    }

    // Coalesce scroll events after GTK has laid out the text. Reuse the
    // same source mapping as Back without changing navigation or edit state.
    fn watch_reading_position(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        let frame = crate::viewport::FrameUpdate::new(Rc::new(move |_| {
            let Some(reader) = weak.upgrade() else { return };
            let state = reader.state.borrow();
            let Some(index) = state.index.as_ref() else {
                return;
            };
            if state.busy || state.locating_quote || reader.footer_line.get().is_none() {
                return;
            }
            let mapped = match state.mode {
                Mode::Preview => {
                    reader.flow_scroll.borrow().is_none()
                        && reader
                            .flow_preview
                            .borrow()
                            .as_ref()
                            .is_some_and(|v| v.widget.is_mapped())
                }
                Mode::Source => reader.source_view.is_mapped(),
                Mode::Edit => reader.edit_view.is_mapped(),
            };
            if !mapped {
                return;
            }
            if state.mode == Mode::Source {
                reader.source_revealing.set(false);
            }
            let line = reader.current_line();
            if reader.footer_line.get() != Some(line) {
                reader.bind_position(index, line, &state);
            }
        }));
        for scroll in [&self.preview_scroll, &self.source_scroll] {
            let widget = scroll.downgrade();
            let frame = frame.clone();
            scroll.vadjustment().connect_value_changed(move |_| {
                if let Some(widget) = widget.upgrade() {
                    frame.queue(&widget);
                }
            });
        }
        for view in [&self.source_view, &self.edit_view] {
            let widget = view.downgrade();
            let frame = frame.clone();
            view.buffer().connect_cursor_position_notify(move |_| {
                if let Some(widget) = widget.upgrade() {
                    frame.queue(&widget);
                }
            });
        }
        self.source_view.connect_map(move |view| frame.queue(view));
    }

    fn update_save_actions(&self, state: &State) {
        let can_save = self.gateway_available()
            && self.session_valid.get()
            && !state.busy
            && state.dirty
            && state.editor.is_some();
        self.save.set_sensitive(can_save);
        if let Some((dialog, action)) = &state.confirmation {
            dialog.set_response_enabled("save", can_save);
            // Do not drop the dirty flag while the destination cannot open.
            dialog.set_response_enabled(
                "discard",
                !matches!(action, LeavePage::Open(_)) || state.can_open_target(),
            );
        }
    }

    fn update(&self) {
        let state = self.state.borrow();
        let available = self.gateway_available() && self.session_valid.get();
        let close_sql = self.sql_query.borrow().as_ref().is_some_and(|query| {
            !available
                || state.dirty
                || query.context.generation != state.generation
                || state
                    .index
                    .as_ref()
                    .is_none_or(|index| query.context.revision != index.revision)
        });
        if close_sql {
            if let Some(query) = self.sql_query.borrow_mut().take() {
                query.close();
            }
        }
        let query_supported = state
            .index
            .as_ref()
            .is_some_and(|index| crate::reader_query::jq_supported(&index.name));
        self.query_button.set_visible(query_supported);
        self.query_button
            .set_sensitive(available && query_supported && !state.busy && !state.dirty);
        let close_query = self.query.borrow().as_ref().is_some_and(|query| {
            !available
                || state.dirty
                || query.context.generation != state.generation
                || state
                    .index
                    .as_ref()
                    .is_none_or(|index| query.context.revision != index.revision)
        });
        if close_query {
            if let Some(query) = self.query.borrow_mut().take() {
                query.close();
            }
        }
        self.open.set_sensitive(
            self.gateway_available() && state.can_open_target() && !self.picker.is_pending(),
        );
        let loaded = state.index.is_some();
        let pending =
            self.stack.visible_child_name().as_deref() == Some("pending") && state.path.is_some();
        let retry = pending
            && matches!(
                self.gateway.get(),
                Gateway::LaunchFailed | Gateway::Disconnected
            );
        self.pending_spinner
            .set_visible(pending && state.busy && !retry);
        self.pending_spinner
            .set_spinning(pending && state.busy && !retry);
        self.reconnect.set_visible(retry);
        self.status.set_visible(!pending);
        self.contents.set_sensitive(loaded);
        self.find.set_sensitive(loaded);
        self.reload
            .set_sensitive(self.gateway_available() && !state.busy && !state.dirty);
        self.save
            .set_visible(!self.force_read_only.get() && (state.mode == Mode::Edit || state.dirty));
        self.update_save_actions(&state);
        self.edit_view
            .set_editable(!state.busy && loaded && !state.read_only);
        let dirty_notice = state.dirty && state.mode != Mode::Edit;
        let preview_error = (state.mode == Mode::Preview)
            .then_some(state.preview_error.as_deref())
            .flatten();
        let save_error = state
            .save_error
            .as_deref()
            .filter(|_| state.dirty && !state.saving);
        let notice = if let Some(service) = state.service_notice {
            Some(crate::i18n_ui::Part::message(service, &[]))
        } else if let Some(error) = save_error {
            Some(save_notice(error))
        } else if let Some(error) = preview_error {
            Some(crate::i18n_ui::Part::literal(error))
        } else if dirty_notice {
            Some(crate::i18n_ui::Part::message(
                "Unsaved edits are kept in memory. Save to refresh Preview and Source.",
                &[],
            ))
        } else {
            state
                .comment_notice
                .map(|s| crate::i18n_ui::Part::message(s, &[]))
        };
        self.notice.set_visible(notice.is_some());
        if let Some(notice) = notice {
            crate::i18n_ui::bind_parts(&self.notice, "label", vec![notice], "");
        }
        for button in &self.modes {
            button.set_sensitive(available && loaded && !state.busy);
        }
        self.modes[2].set_sensitive(available && loaded && !state.busy && !state.read_only);
        let (before, after) = if let Some(index) = &state.index {
            if !state.busy {
                let line = if state.mode == Mode::Preview {
                    state.line
                } else {
                    self.current_line()
                };
                self.bind_position(index, line, &state);
            }
            if state.mode == Mode::Preview {
                if let Some(table) = index
                    .pages
                    .get(state.page)
                    .and_then(|page| page.table)
                    .and_then(|id| index.tables.get(id))
                {
                    (table.first_page > 0, table.end_page < index.pages.len())
                } else {
                    (state.page > 0, state.page + 1 < index.pages.len())
                }
            } else {
                let window = if state.mode == Mode::Edit {
                    state.editor.as_ref().map(|page| &page.window)
                } else {
                    state.source.as_ref()
                };
                window.map_or((false, false), |window| {
                    (window.start > 0, window.end < index.source_bytes)
                })
            }
        } else {
            (false, false)
        };
        self.previous
            .set_sensitive(available && before && !state.busy);
        self.next.set_sensitive(available && after && !state.busy);
        drop(state);
        self.sync_modes();
        if let Some(callback) = self.on_changed.borrow().as_ref() {
            callback();
        }
    }

    fn update_style(self: &Rc<Self>) {
        let id = if adw::StyleManager::default().is_dark() {
            "Adwaita-dark"
        } else {
            "Adwaita"
        };
        let scheme = sourceview::StyleSchemeManager::default().scheme(id);
        for view in [&self.source_view, &self.edit_view] {
            if let Ok(buffer) = view.buffer().downcast::<sourceview::Buffer>() {
                buffer.set_style_scheme(scheme.as_ref());
            }
        }
        let diagrams = self
            .state
            .borrow()
            .diagrams
            .values()
            .cloned()
            .collect::<Vec<_>>();
        for diagram in diagrams {
            diagram.load(self);
        }
    }
    fn diagram_preferences_changed(&self) {
        let diagrams = self
            .state
            .borrow()
            .diagrams
            .values()
            .filter(|d| d.kind == "mermaid")
            .cloned()
            .collect::<Vec<_>>();
        for diagram in diagrams {
            self.request("diagram-cancel", Request::CancelDiagram { id: diagram.id });
            diagram.serial.set(0);
            diagram.picture.clear_texture();
            if diagram.widget.is_mapped() {
                diagram.load(self);
            }
        }
    }

    #[cfg(debug_assertions)]
    pub async fn smoke_comment(self: &Rc<Self>, source: bool) -> Result<(), String> {
        let start = std::time::Instant::now();
        while !self.is_ready() {
            if start.elapsed() > Duration::from_secs(15) {
                return Err("Comment document did not open".into());
            }
            glib::timeout_future(Duration::from_millis(25)).await;
        }
        if source {
            self.set_mode(Mode::Source);
            let start = std::time::Instant::now();
            while !self
                .source_view
                .buffer()
                .text(
                    &self.source_view.buffer().start_iter(),
                    &self.source_view.buffer().end_iter(),
                    false,
                )
                .contains("Source **中文😀** selection.")
            {
                if start.elapsed() > Duration::from_secs(10) {
                    return Err("Source comment window did not load".into());
                }
                glib::timeout_future(Duration::from_millis(25)).await;
            }
            let buffer = self.source_view.buffer();
            let begin = buffer.iter_at_line(2).ok_or("Source line missing")?;
            let mut end = begin;
            end.forward_to_line_end();
            buffer.select_range(&begin, &end);
        } else {
            self.set_mode(Mode::Preview);
            let start = std::time::Instant::now();
            loop {
                fn selected(widget: &gtk::Widget) -> bool {
                    if let Some(label) = widget.downcast_ref::<gtk::Label>() {
                        if label.text() == "Source 中文😀 selection." {
                            label.select_region(0, -1);
                            return true;
                        }
                    }
                    let mut child = widget.first_child();
                    while let Some(c) = child {
                        if selected(&c) {
                            return true;
                        }
                        child = c.next_sibling();
                    }
                    false
                }
                let flow = self
                    .flow_preview
                    .borrow()
                    .as_ref()
                    .filter(|view| view.widget.is_mapped())
                    .map(|view| (view.widget.buffer(), view.commenting.clone()));
                if let Some((buffer, commenting)) = flow {
                    if let Some((a, b)) = buffer.start_iter().forward_search(
                        "Source 中文😀 selection.",
                        gtk::TextSearchFlags::TEXT_ONLY,
                        None,
                    ) {
                        buffer.select_range(&a, &b);
                        self.comment_selection();
                        crate::acceptance_wait::until("preview comment", || !commenting.get())
                            .await?;
                        return Ok(());
                    }
                } else if selected(self.preview.upcast_ref()) {
                    break;
                }
                if start.elapsed() > Duration::from_secs(10) {
                    return Err("Rendered comment paragraph missing".into());
                }
                glib::timeout_future(Duration::from_millis(25)).await;
            }
        }
        self.comment_selection();
        Ok(())
    }
    fn capture(
        &self,
        excerpt: String,
        line: usize,
        end: usize,
    ) -> Option<crate::annotations::Capture> {
        if excerpt.trim().is_empty() || excerpt.len() > 16384 {
            return None;
        }
        let state = self.state.borrow();
        let (root, path, index) = (
            state.root.as_ref()?,
            state.path.as_ref()?,
            state.index.as_ref()?,
        );
        Some(crate::annotations::Capture {
            excerpt,
            source: serde_json::json!({"provider":"document","version":1,"anchor":{"filePath":path,"root":root,"baseHash":index.revision,"startLine":line,"endLine":end,"textKind":if state.mode == Mode::Preview {"preview"} else {"source"}}}),
        })
    }
    /// Document-bound callbacks for the continuous-reader adapter. The current
    /// production renderer remains unchanged until the remaining parity gates.
    pub(super) fn flow_options(self: &Rc<Self>) -> Option<crate::text_flow::Options> {
        let epoch = self.flow_epoch.get();
        let (generation, revision) = {
            let state = self.state.borrow();
            (state.generation, state.index.as_ref()?.revision.clone())
        };
        let weak = Rc::downgrade(self);
        let expected = revision.clone();
        let current: Rc<dyn Fn() -> bool> = Rc::new(move || {
            weak.upgrade().is_some_and(|reader| {
                let state = reader.state.borrow();
                state.generation == generation
                    && reader.flow_epoch.get() == epoch
                    && state.mode == Mode::Preview
                    && !state.busy
                    && !state.dirty
                    && !state.saving
                    && state.index.as_ref().is_some_and(|i| i.revision == expected)
            })
        });
        let configure = {
            let (weak, current) = (Rc::downgrade(self), current.clone());
            Rc::new(
                move |widget: &gtk::Widget, source: &studio_markdown_native::SourceRange| {
                    if current() {
                        if let Some(reader) = weak.upgrade() {
                            reader.track_selection(widget, source);
                        }
                    }
                },
            ) as crate::text_flow::ConfigureSelection
        };
        let begin = {
            let (weak, current) = (Rc::downgrade(self), current.clone());
            Rc::new(move || {
                let reader = weak.upgrade()?;
                if !current() {
                    return None;
                }
                let target = reader.comments.borrow().clone()?;
                let Some(owner) = (target.owner)() else {
                    reader.error("Select a session before adding comments");
                    return None;
                };
                let (weak, current) = (weak.clone(), current.clone());
                Some(Rc::new(
                    move |selected: Result<studio_markdown_native::flow::Selection, String>| {
                        if !current() {
                            return;
                        }
                        let Some(reader) = weak.upgrade() else {
                            return;
                        };
                        if selected.as_ref().is_err_and(|s| {
                            s == "Selection workers are busy; try again"
                                || s == crate::text_flow::INDEXED_SELECTION
                        }) {
                            reader.error(&crate::language::tr(selected.as_ref().unwrap_err()));
                            return;
                        }
                        let capture = selected.ok().and_then(|s| {
                            let source = s.source?;
                            let mut capture =
                                reader.capture(s.text, source.line, source.end_line)?;
                            capture.source["anchor"]["textKind"] = "flow".into();
                            if let Some(range) = reader
                                .flow_preview
                                .borrow()
                                .as_ref()
                                .and_then(|v| marks::flow_range(&v.document, s.characters))
                            {
                                capture.source["anchor"]["nativeRange"] = range;
                            }
                            Some(capture)
                        });
                        if let Some(capture) = capture {
                            match (target.capture)(owner.clone(), capture) {
                                Ok(()) => reader.update(),
                                Err(error) => reader.error(&error),
                            }
                        } else {
                            reader.error("Select a passage of at most 16 KiB in Preview, Source or saved Edit before commenting");
                        }
                    },
                ) as crate::text_flow::SelectionSink)
            }) as Rc<dyn Fn() -> Option<crate::text_flow::SelectionSink>>
        };
        Some(crate::text_flow::Options {
            open: self.cell_link(),
            images: self.table_images(),
            indexed_tables: Some({
                let epoch = self.flow_epoch.get();
                let owner = Rc::downgrade(self);
                let snapshot = self.snapshot();
                Rc::new(move |id, row| {
                    let reader = owner
                        .upgrade()
                        .filter(|r| {
                            let state = r.state.borrow();
                            state.generation == generation
                                && r.flow_epoch.get() == epoch
                                && state.mode == Mode::Preview
                                && !state.busy
                                && r.snapshot() == snapshot
                                && state
                                    .index
                                    .as_ref()
                                    .and_then(|i| i.tables.get(id))
                                    .is_some_and(|t| row < t.rows || (row == 0 && t.rows == 0))
                        })
                        .ok_or("Document changed before table mounting")?;
                    if reader.flow_tables.borrow().contains_key(&id) {
                        return Err("Indexed table already belongs to another flow view".into());
                    }
                    let table = TableUi::new(&reader, id);
                    reader.flow_tables.borrow_mut().insert(id, table.clone());
                    table.defer_rows();
                    table.load_initial(row);
                    Ok(crate::anchored_text_view::NaturalHeightChild::new(&table.widget).upcast())
                })
            }),
            selection_tables: Some({
                let epoch = self.flow_epoch.get();
                let snapshot = self.snapshot();
                let owner = Rc::downgrade(self);
                let current = Rc::new(move || {
                    owner.upgrade().is_some_and(|r| {
                        let state = r.state.borrow();
                        state.generation == generation
                            && r.flow_epoch.get() == epoch
                            && state.mode == Mode::Preview
                            && !state.busy
                            && r.snapshot() == snapshot
                    })
                });
                let owner = Rc::downgrade(self);
                let snapshot = self.snapshot();
                let resolve = Rc::new(move |ids, limit| {
                    let (reply, receive) = tokio::sync::oneshot::channel();
                    let sent = owner.upgrade().zip(snapshot.clone()).is_some_and(
                        |(r, (reader, revision))| {
                            r.request(
                                "selection-tables",
                                Request::SelectionTables {
                                    reader,
                                    revision,
                                    ids,
                                    limit,
                                    reply,
                                },
                            )
                            .is_some()
                        },
                    );
                    Box::pin(async move {
                        if !sent {
                            return Err("Selection request queue is unavailable".into());
                        }
                        receive
                            .await
                            .map_err(|_| "Selection read stopped".to_owned())?
                    })
                        as futures_util::future::LocalBoxFuture<
                            'static,
                            Result<Vec<studio_markdown_native::flow::TableText>, String>,
                        >
                });
                crate::text_flow::SelectionTables {
                    prefix: Some({
                        let owner = Rc::downgrade(self);
                        let snapshot = self.snapshot();
                        Rc::new(move |id, characters| {
                            let (reply, receive) = tokio::sync::oneshot::channel();
                            let sent = owner.upgrade().zip(snapshot.clone()).is_some_and(
                                |(r, (reader, revision))| {
                                    r.request(
                                        "selection-prefix",
                                        Request::SelectionPrefix {
                                            reader,
                                            revision,
                                            id,
                                            characters,
                                            reply,
                                        },
                                    )
                                    .is_some()
                                },
                            );
                            Box::pin(async move {
                                if !sent {
                                    return Err("Selection request queue is unavailable".into());
                                }
                                receive
                                    .await
                                    .map_err(|_| "Selection read stopped".to_owned())?
                            })
                                as futures_util::future::LocalBoxFuture<
                                    'static,
                                    Result<studio_markdown_native::flow::TablePrefix, String>,
                                >
                        })
                    }),
                    current,
                    resolve,
                    cancel: gio::Cancellable::new(),
                }
            }),
            selection_error: Some({
                let owner = Rc::downgrade(self);
                Rc::new(move |error| {
                    if let Some(reader) = owner
                        .upgrade()
                        .filter(|r| r.state.borrow().generation == generation)
                    {
                        reader.error(&crate::language::tr(error));
                    }
                })
            }),
            diagrams: Some({
                let renderer = self.flow_diagrams.clone();
                let styles = self.content_styles.clone();
                let owner = Rc::downgrade(self);
                let snapshot = self.snapshot();
                Rc::new(move |kind, source| {
                    // Saved Preview remains readable while an Edit page is
                    // dirty. Diagram mounting needs snapshot identity, not the
                    // stricter comment-submission eligibility above.
                    if owner.upgrade().is_some_and(|r| {
                        r.state.borrow().generation == generation && r.snapshot() == snapshot
                    }) {
                        Ok(renderer.widget(kind, source, styles.clone()).upcast())
                    } else {
                        Err("Document changed before diagram mounting".into())
                    }
                })
            }),
            comments: Some(crate::text_flow::Comments {
                revision,
                current,
                begin,
                configure: Some(configure),
            }),
        })
    }
    /// Construct the native text adapter with the same toolbar/context targets.
    /// Preparation remains worker-owned; this only installs native widgets.
    pub(super) fn flow_view(
        self: &Rc<Self>,
        prepared: crate::text_flow::Prepared,
    ) -> Result<crate::text_flow::View, String> {
        let options = self.flow_options().ok_or("No flow document context")?;
        let view = match crate::text_flow::view_with_options(prepared, options) {
            Ok(view) => view,
            Err(error) => {
                // A later factory can fail after earlier anchors queued work.
                // Do not retain those partial rows/diagrams without a view.
                self.clear_flow_preview();
                return Err(error);
            }
        };
        self.remember_selection(view.widget.upcast_ref(), None);
        Ok(view)
    }
    fn remember_selection(
        &self,
        widget: &gtk::Widget,
        source: Option<studio_markdown_native::SourceRange>,
    ) {
        let label = widget
            .downcast_ref::<gtk::Label>()
            .filter(|l| l.is_selectable());
        let view = widget
            .downcast_ref::<gtk::TextView>()
            .filter(|v| !v.is_editable());
        if label.is_none() && view.is_none() {
            let mut child = widget.first_child();
            while let Some(widget) = child {
                child = widget.next_sibling();
                self.remember_selection(&widget, source.clone());
            }
            return;
        }
        let state = self.state.borrow();
        let Some(index) = &state.index else { return };
        let (generation, revision) = (state.generation, index.revision.clone());
        drop(state);
        let mut selections = self.selection.borrow_mut();
        selections.retain(|entry| {
            entry.generation == generation
                && entry.revision == revision
                && entry.widget.upgrade().is_some()
        });
        if let Some(entry) = selections
            .iter_mut()
            .find(|entry| entry.widget.upgrade().as_ref() == Some(widget))
        {
            entry.source = source;
            return;
        }
        if selections.len() >= 512 {
            selections.remove(0);
        }
        let changed = Rc::new(Cell::new(0));
        let update: Rc<dyn Fn()> = Rc::new({
            let (clock, changed) = (self.selection_clock.clone(), changed.clone());
            move || {
                let next = clock.get().saturating_add(1);
                clock.set(next);
                changed.set(next);
            }
        });
        if let Some(label) = label {
            // GTK4 Label has no selection-bound/cursor-position properties.
            // Observe native focus and input without claiming its gestures or
            // polling the label, while TextView exposes actual buffer marks.
            let focus = gtk::EventControllerFocus::new();
            let change = update.clone();
            focus.connect_enter(move |_| change());
            label.add_controller(focus);
            let input = gtk::EventControllerLegacy::new();
            input.set_propagation_phase(gtk::PropagationPhase::Capture);
            input.connect_event(move |_, event| {
                if matches!(
                    event.event_type(),
                    gtk::gdk::EventType::ButtonPress
                        | gtk::gdk::EventType::ButtonRelease
                        | gtk::gdk::EventType::KeyPress
                        | gtk::gdk::EventType::KeyRelease
                        | gtk::gdk::EventType::TouchBegin
                        | gtk::gdk::EventType::TouchEnd
                ) {
                    update();
                }
                glib::Propagation::Proceed
            });
            label.add_controller(input);
        } else if let Some(view) = view {
            view.buffer().connect_mark_set(move |buffer, _, mark| {
                if *mark == buffer.get_insert() || *mark == buffer.selection_bound() {
                    update();
                }
            });
        }
        selections.push(TrackedSelection {
            generation,
            revision,
            widget: widget.downgrade(),
            source,
            changed,
        });
    }
    fn track_selection(
        self: &Rc<Self>,
        label: &impl IsA<gtk::Widget>,
        source: &studio_markdown_native::SourceRange,
    ) {
        let (generation, revision) = {
            let state = self.state.borrow();
            let Some(index) = &state.index else { return };
            (state.generation, index.revision.clone())
        };
        let owner = Rc::downgrade(self);
        let range = source.clone();
        let expected = revision.clone();
        if crate::rich_paragraph::when_ready(
            label.as_ref(),
            Rc::new(move |child| {
                if let Some(reader) = owner.upgrade().filter(|r| {
                    r.state.borrow().generation == generation
                        && r.state
                            .borrow()
                            .index
                            .as_ref()
                            .is_some_and(|i| i.revision == expected)
                }) {
                    reader.track_selection(child, &range);
                }
            }),
        ) {
            return;
        }
        self.remember_selection(label.as_ref(), Some(source.clone()));
        let weak = Rc::downgrade(self);
        let source = source.clone();
        crate::selection_menu::bind(
            label.as_ref(),
            "reader-comment",
            Rc::new(move |text| {
                let Some(reader) = weak.upgrade() else { return };
                let valid = {
                    let state = reader.state.borrow();
                    state.generation == generation
                        && state.mode == Mode::Preview
                        && !state.dirty
                        && !state.busy
                        && !state.saving
                        && state
                            .index
                            .as_ref()
                            .is_some_and(|index| index.revision == revision)
                };
                if !valid {
                    return;
                }
                if let Some(capture) =
                    text.and_then(|text| reader.capture(text, source.line, source.end_line))
                {
                    if let Some(callback) = reader.on_comment.borrow().as_ref() {
                        callback(capture);
                    }
                } else {
                    reader.error("Select a passage of at most 16 KiB in Preview, Source or saved Edit before commenting");
                }
            }),
        );
    }
    fn comment_selection(&self) {
        let capture = {
            let state = self.state.borrow();
            if state.dirty {
                drop(state);
                self.error("Save document edits before adding a source-linked comment");
                return;
            }
            if state.busy || state.saving {
                return;
            }
            let mode = state.mode;
            let generation = state.generation;
            let revision = state.index.as_ref().map(|index| index.revision.clone());
            drop(state);
            match mode {
                Mode::Preview => {
                    let selected = self
                        .selection
                        .borrow()
                        .iter()
                        .filter(|entry| {
                            entry.generation == generation
                                && revision.as_ref() == Some(&entry.revision)
                        })
                        .filter_map(|entry| {
                            let widget = entry.widget.upgrade().filter(|w| w.is_mapped())?;
                            let selected = if let Some(label) = widget.downcast_ref::<gtk::Label>()
                            {
                                label.selection_bounds().is_some()
                            } else if let Some(view) = widget.downcast_ref::<gtk::TextView>() {
                                view.buffer().has_selection()
                            } else {
                                false
                            };
                            selected.then(|| (entry.clone(), widget))
                        })
                        .max_by_key(|(entry, widget)| (widget.has_focus(), entry.changed.get()));
                    if let Some((entry, widget)) = selected {
                        if let Some(source) = entry.source {
                            let text = crate::content_widgets::selection(&widget, 16384);
                            text.and_then(|text| self.capture(text, source.line, source.end_line))
                        } else {
                            // Dispatch outside the registry borrow: the action may
                            // synchronously open a dialog or update the document.
                            let _ = widget.activate_action("reader-comment.capture", None);
                            return;
                        }
                    } else {
                        None
                    }
                }
                Mode::Source | Mode::Edit => {
                    let (view, base) = if mode == Mode::Source {
                        (&self.source_view, self.source_line.get())
                    } else {
                        (&self.edit_view, self.edit_line.get())
                    };
                    let buffer = view.buffer();
                    buffer.selection_bounds().and_then(|(start, end)| {
                        let mut capture = self.capture(
                            buffer.text(&start, &end, false).to_string(),
                            base + start.line() as usize,
                            base + end.line() as usize
                                - usize::from(end.starts_line() && end.line() > start.line()),
                        )?;
                        if mode == Mode::Source {
                            if let Some(range) = self.state.borrow().source.as_ref().and_then(|w| {
                                marks::source_range(w, start.offset() as usize, &capture.excerpt)
                            }) {
                                capture.source["anchor"]["nativeRange"] = range;
                            }
                        }
                        Some(capture)
                    })
                }
            }
        };
        if let Some(capture) = capture {
            if let Some(callback) = self.on_comment.borrow().as_ref() {
                callback(capture);
            }
        } else {
            self.error("Select a passage of at most 16 KiB in Preview, Source or saved Edit before commenting");
        }
    }
    #[cfg(debug_assertions)]
    pub fn smoke_flow_guide(&self) -> Result<bool, String> {
        let Some((widget, document)) = self
            .flow_preview
            .borrow()
            .as_ref()
            .filter(|flow| flow.widget.is_mapped())
            .map(|flow| (flow.widget.clone(), flow.document.clone()))
        else {
            return Ok(false);
        };
        let link = document
            .links
            .iter()
            .find(|l| l.destination == "guide.md:5")
            .ok_or("Guide missing from continuous preview")?;
        let buffer = widget.buffer();
        buffer.place_cursor(&buffer.iter_at_offset(link.characters.start as i32));
        widget
            .activate_action("rich.open-link", None)
            .map_err(|e| e.to_string())?;
        Ok(true)
    }

    #[cfg(debug_assertions)]
    pub async fn smoke_flow_image_comment(
        &self,
        expected: &str,
        line: usize,
    ) -> Result<bool, String> {
        let Some((widget, document, busy)) = self
            .flow_preview
            .borrow()
            .as_ref()
            .filter(|flow| flow.widget.is_mapped())
            .map(|flow| {
                (
                    flow.widget.clone(),
                    flow.document.clone(),
                    flow.commenting.clone(),
                )
            })
        else {
            return Ok(false);
        };
        let object = document
            .objects
            .iter()
            .find(|o| {
                matches!(o.kind, studio_markdown_native::flow::ObjectKind::Image(_))
                    && o.alternative == expected
            })
            .ok_or("Image missing from continuous preview")?;
        let buffer = widget.buffer();
        buffer.select_range(
            &buffer.iter_at_offset(object.characters.start as i32),
            &buffer.iter_at_offset(object.characters.end as i32),
        );
        let captured = Rc::new(RefCell::new(None));
        let sink = captured.clone();
        let previous = self
            .comments
            .replace(Some(Rc::new(crate::annotations_ui::CaptureTarget {
                owner: Box::new(|| Some("image-fixture".into())),
                capture: Box::new(move |owner, capture| {
                    if owner != "image-fixture" {
                        return Err("Unexpected image comment owner".into());
                    }
                    sink.replace(Some(capture));
                    Ok(())
                }),
            })));
        self.comment_selection();
        let result = crate::acceptance_wait::until("image comment", || !busy.get()).await;
        self.comments.replace(previous);
        result?;
        let capture = captured.take().ok_or("Image comment was not dispatched")?;
        if capture.excerpt != expected
            || capture.source["anchor"]["startLine"] != line
            || capture.source["anchor"]["endLine"] != line
        {
            return Err(format!("Image comment lost its source line: {capture:?}"));
        }
        Ok(true)
    }

    #[cfg(debug_assertions)]
    pub fn smoke_inline_comment(
        &self,
        expected: &str,
        line: usize,
    ) -> Result<serde_json::Value, String> {
        self.smoke_inline_comment_range(expected, line, line)
    }
    #[cfg(debug_assertions)]
    pub fn smoke_inline_comment_range(
        &self,
        expected: &str,
        first_line: usize,
        last_line: usize,
    ) -> Result<serde_json::Value, String> {
        let captured = Rc::new(RefCell::new(None));
        let result = captured.clone();
        let previous = self.on_comment.replace(Some(Box::new(move |capture| {
            result.replace(Some(capture));
        })));
        self.comment_selection();
        self.on_comment.replace(previous);
        let capture = captured
            .borrow_mut()
            .take()
            .ok_or("Inline formula was not captured by the comment action")?;
        if capture.excerpt != expected
            || capture
                .source
                .pointer("/anchor/startLine")
                .and_then(serde_json::Value::as_u64)
                != Some(first_line as u64)
            || capture
                .source
                .pointer("/anchor/endLine")
                .and_then(serde_json::Value::as_u64)
                != Some(last_line as u64)
        {
            return Err(format!(
                "Inline formula comment lost source anchors: {capture:?}"
            ));
        }
        Ok(serde_json::json!({"quote":capture.excerpt,"sourceLines":true}))
    }
    #[cfg(debug_assertions)]
    pub fn smoke_rich_comment(&self) -> Result<serde_json::Value, String> {
        let widget = self
            .selection
            .borrow()
            .iter()
            .filter_map(|entry| entry.widget.upgrade())
            .find_map(|widget| {
                fn find(widget: &gtk::Widget) -> Option<gtk::TextView> {
                    if let Some(view) = widget
                        .downcast_ref::<gtk::TextView>()
                        .filter(|v| v.is_mapped())
                    {
                        return Some(view.clone());
                    }
                    let mut child = widget.first_child();
                    while let Some(widget) = child {
                        child = widget.next_sibling();
                        if let Some(view) = find(&widget) {
                            return Some(view);
                        }
                    }
                    None
                }
                find(&widget)
            });
        let Some(view) = widget else {
            return Ok(serde_json::json!({"legacyLabel":true}));
        };
        let buffer = view.buffer();
        let (start, end) = buffer
            .start_iter()
            .forward_search("bold 中文😀", gtk::TextSearchFlags::TEXT_ONLY, None)
            .ok_or("Rich comment quote missing")?;
        buffer.select_range(&start, &end);
        let captured = Rc::new(RefCell::new(None));
        let result = captured.clone();
        let previous = self.on_comment.replace(Some(Box::new(move |capture| {
            result.replace(Some(capture));
        })));
        self.comment_selection();
        self.on_comment.replace(previous);
        buffer.place_cursor(&buffer.start_iter());
        let capture = captured
            .borrow_mut()
            .take()
            .ok_or("Rich comment action did not capture selection")?;
        if capture.excerpt != "bold 中文😀"
            || capture
                .source
                .pointer("/anchor/startLine")
                .and_then(serde_json::Value::as_u64)
                != Some(1)
            || capture
                .source
                .pointer("/anchor/endLine")
                .and_then(serde_json::Value::as_u64)
                != Some(1)
        {
            return Err("Rich comment lost exact quote or original block lines".into());
        }
        Ok(serde_json::json!({"unicodeQuote":true,"sourceLines":true}))
    }
    fn paragraph_reading(
        &self,
        offset: usize,
        large: bool,
    ) -> Rc<crate::content_widgets::ParagraphState> {
        if !large {
            return Rc::new(crate::content_widgets::ParagraphState::default());
        }
        self.state
            .borrow_mut()
            .paragraphs
            .get_or_insert(offset, || {
                Rc::new(crate::content_widgets::ParagraphState::default())
            })
            .clone()
    }
    fn cell_link(self: &Rc<Self>) -> crate::content_widgets::OpenLink {
        let snapshot = self.snapshot();
        let generation = self.state.borrow().generation;
        let owner = Rc::downgrade(self);
        Rc::new(move |uri| {
            if let Some(reader) = owner
                .upgrade()
                .filter(|r| r.state.borrow().generation == generation && r.snapshot() == snapshot)
            {
                reader.activate_link(uri);
            }
        })
    }
    fn cell_selection(
        self: &Rc<Self>,
        cell: &studio_markdown_native::Cell,
    ) -> crate::table_cell::ConfigureText {
        let snapshot = self.snapshot();
        let generation = self.state.borrow().generation;
        let owner = Rc::downgrade(self);
        let source = cell.source.clone();
        Rc::new(move |widget| {
            if let Some(reader) = owner
                .upgrade()
                .filter(|r| r.state.borrow().generation == generation && r.snapshot() == snapshot)
            {
                reader.track_selection(widget, &source);
            }
        })
    }
    fn table_images(self: &Rc<Self>) -> Option<crate::table_cell::RenderImages> {
        let renderer = self.image_renderer.borrow().clone()?;
        let (root, path) = self.location()?;
        let (reader_id, revision) = self.snapshot()?;
        let generation = self.state.borrow().generation;
        let owner = Rc::downgrade(self);
        Some(Rc::new(move |container, content, compact| {
            let Some(reader) = owner.upgrade().filter(|r| {
                r.state.borrow().generation == generation
                    && r.snapshot()
                        .as_ref()
                        .is_some_and(|(id, rev)| id == &reader_id && rev == &revision)
            }) else {
                return;
            };
            let open = reader.cell_link();
            renderer.append_table_images(
                container,
                content,
                &root,
                Some(&path),
                open,
                Some((reader_id.clone(), revision.clone())),
                compact,
            );
        }))
    }
    fn block(self: &Rc<Self>, block: &Block) -> gtk::Widget {
        let container = gtk::Box::new(gtk::Orientation::Vertical, 8);
        container.set_margin_start(20);
        container.set_margin_end(20);
        container.set_margin_top(8);
        container.set_margin_bottom(8);
        crate::appearance_ui::watch_markdown_block(&container);
        container.set_tooltip_text(Some(&format!(
            "Source lines {}–{}",
            block.source.line, block.source.end_line
        )));
        match &block.kind {
            BlockKind::Paragraph(content) => {
                let weak = Rc::downgrade(self);
                let reading =
                    self.paragraph_reading(block.source.start, content.attributes.is_some());
                let label = crate::content_widgets::formatted_at(
                    content,
                    Rc::new(move |uri| {
                        if let Some(reader) = weak.upgrade() {
                            reader.activate_link(uri);
                        }
                    }),
                    reading,
                );
                self.track_selection(&label, &block.source);
                container.append(&label);
                if let (Some(renderer), Some((root, path))) =
                    (self.image_renderer.borrow().clone(), self.location())
                {
                    let weak = Rc::downgrade(self);
                    let context = {
                        let state = self.state.borrow();
                        state
                            .reader_id
                            .clone()
                            .zip(state.index.as_ref().map(|i| i.revision.clone()))
                    };
                    renderer.append_document_images(
                        &container,
                        content,
                        &root,
                        Some(&path),
                        Rc::new(move |reference| {
                            if let Some(reader) = weak.upgrade() {
                                reader.activate_link(reference);
                            }
                        }),
                        context,
                    );
                }
            }
            BlockKind::Heading { level, content } => {
                let weak = Rc::downgrade(self);
                let label = crate::content_widgets::heading_at(
                    content,
                    *level,
                    Rc::new(move |uri| {
                        if let Some(reader) = weak.upgrade() {
                            reader.activate_link(uri);
                        }
                    }),
                    self.paragraph_reading(block.source.start, content.attributes.is_some()),
                );
                self.track_selection(&label, &block.source);
                container.append(&label);
            }
            BlockKind::Code { language, text } => {
                let widget = self.content_styles.code(language, text);
                self.track_selection(&widget, &block.source);
                container.append(&widget);
            }
            BlockKind::Diagram { kind, source } => {
                let id = block.source.start;
                let existing = self.state.borrow().diagrams.get(&id).cloned();
                let diagram = existing.unwrap_or_else(|| {
                    let widget = gtk::Box::new(gtk::Orientation::Vertical, 8);
                    let alternative = if kind == "math" {
                        format!("Math formula: {source}")
                    } else {
                        format!("{kind} diagram")
                    };
                    let picture = crate::scaled_picture::ScaledPicture::new(&alternative);
                    picture.set_hexpand(true);
                    picture.set_visible(false);
                    let label = gtk::Label::builder()
                        .label(format!("Rendering {kind}…"))
                        .wrap(true)
                        .xalign(0.0)
                        .build();
                    let controls = crate::adaptive::toolbar(6);
                    label.set_hexpand(true);
                    controls.append(&label);
                    controls.append(&picture.inspect_button(kind));
                    widget.append(&controls);
                    widget.append(&picture);
                    let diagram = Rc::new(DiagramUi {
                        widget,
                        picture,
                        label,
                        serial: Cell::new(0),
                        id,
                        kind: kind.clone(),
                        source: source.clone(),
                    });
                    let owner = Rc::downgrade(self);
                    let pending = Rc::downgrade(&diagram);
                    diagram.widget.connect_map(move |_| {
                        if let (Some(reader), Some(diagram)) = (owner.upgrade(), pending.upgrade())
                        {
                            if diagram.serial.get() == 0 {
                                diagram.load(&reader);
                            }
                        }
                    });
                    self.state.borrow_mut().diagrams.insert(id, diagram.clone());
                    diagram.load(self);
                    diagram
                });
                if let Some(parent) = diagram.widget.parent().and_downcast::<gtk::Box>() {
                    parent.remove(&diagram.widget);
                }
                container.append(&diagram.widget);
                if diagram.serial.get() == 0 {
                    diagram.load(self);
                }
            }
            BlockKind::Table { id: Some(id), .. } => {
                let existing = self.state.borrow().tables.get(id).cloned();
                let table = existing.unwrap_or_else(|| {
                    let table = TableUi::new(self, *id);
                    self.state.borrow_mut().tables.insert(*id, table.clone());
                    table.load_initial(0);
                    table
                });
                // Virtualized rows may be rebound; reparent the stable table to
                // retain the current page, selected columns and focus.
                if let Some(parent) = table.widget.parent().and_downcast::<gtk::Box>() {
                    parent.remove(&table.widget);
                }
                container.append(&table.widget);
            }
            BlockKind::Table { header, rows, .. } => {
                for row in std::iter::once(header).chain(rows.iter().map(|row| &row.cells)) {
                    let label = rich(
                        &row.iter()
                            .map(|cell| cell.content.markup.as_str())
                            .collect::<Vec<_>>()
                            .join("   │   "),
                    );
                    self.label_link(&label);
                    container.append(&label);
                }
            }
            BlockKind::List { children, .. }
            | BlockKind::Item(children)
            | BlockKind::Quote(children)
            | BlockKind::Group(children) => {
                for child in children {
                    container.append(&self.block(child));
                }
            }
            BlockKind::Rule => container.append(&gtk::Separator::new(gtk::Orientation::Horizontal)),
        }
        container.upcast()
    }
}

fn drawer_entry(label: &str) -> gtk::SearchEntry {
    let entry = gtk::SearchEntry::new();
    crate::i18n_ui::bind(&entry, "placeholder-text", label);
    crate::i18n_ui::accessible_label(&entry, label);
    entry.set_margin_start(12);
    entry.set_margin_end(12);
    entry.set_margin_bottom(8);
    entry
}

fn drawer_page(
    title: &str,
    close_label: &str,
    entry: &gtk::SearchEntry,
) -> (gtk::Box, gtk::Button) {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let row = gtk::Box::builder()
        .spacing(6)
        .margin_start(16)
        .margin_end(8)
        .margin_top(8)
        .margin_bottom(8)
        .build();
    let label = gtk::Label::builder()
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .css_classes(["heading"])
        .build();
    crate::i18n_ui::bind(&label, "label", title);
    let close = icon("window-close-symbolic", close_label);
    close.add_css_class("flat");
    row.append(&label);
    row.append(&close);
    page.append(&row);
    page.append(entry);
    (page, close)
}

fn rich(markup: &str) -> gtk::Label {
    let label = gtk::Label::builder()
        .xalign(0.0)
        .yalign(0.0)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .selectable(true)
        .width_chars(1)
        .hexpand(true)
        .build();
    label.add_css_class("studio-content");
    label.add_css_class("studio-markdown");
    label.set_markup(markup);
    crate::appearance_ui::watch_inline_label(&label);
    label
}

// Only the document pair shares these names. Query inputs, results and
// structured previews also use GtkSourceView and have their own labels.
pub(crate) fn bind_source_names(source: &sourceview::View, editor: &sourceview::View) {
    crate::i18n_ui::accessible_label(source, "Document source");
    crate::i18n_ui::accessible_label(editor, "Source editor");
}

pub(crate) fn text_view(editable: bool) -> (sourceview::View, Rc<Cell<usize>>) {
    text_view_with_labels(editable, None)
}

pub(crate) fn text_view_with_labels(
    editable: bool,
    labels: Option<Rc<dyn Fn(usize) -> String>>,
) -> (sourceview::View, Rc<Cell<usize>>) {
    let buffer = sourceview::Buffer::new(None::<&gtk::TextTagTable>);
    buffer.set_language(
        sourceview::LanguageManager::default()
            .language("markdown")
            .as_ref(),
    );
    buffer.set_highlight_syntax(true);
    crate::source_surface::bind(buffer.upcast_ref());
    buffer.set_max_undo_levels(200);
    let view = sourceview::View::with_buffer(&buffer);
    view.add_css_class("studio-code");
    view.set_editable(editable);
    view.set_monospace(true);
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.set_left_margin(8);
    view.set_right_margin(16);
    view.set_top_margin(12);
    view.set_bottom_margin(12);
    view.set_tab_width(4);
    view.set_auto_indent(editable);
    let base = Rc::new(Cell::new(1));
    let line_base = base.clone();
    let gutter = sourceview::GutterRendererText::new();
    gutter.set_width_request(60);
    gutter.set_xalign(1.0);
    gutter.connect_query_data(move |gutter, _, line| {
        let physical = line_base.get() + line as usize;
        gutter.set_text(
            &labels
                .as_ref()
                .map_or_else(|| physical.to_string(), |labels| labels(physical)),
        );
    });
    sourceview::prelude::ViewExt::gutter(&view, gtk::TextWindowType::Left).insert(&gutter, 0);
    crate::translation_ui::bind(&view);
    (view, base)
}

// The pinned reader wraps edit failures with an additional page-retention
// sentence. Translate only the known conflict and preserve other diagnostics.
fn save_notice(error: &str) -> crate::i18n_ui::Part {
    use crate::i18n_ui::Part;
    let detail = error
        .strip_suffix(". The current page has not been discarded.")
        .unwrap_or(error);
    match detail {
        "The file changed outside MarkNoria; your unsaved page has been kept" => Part::message(
            "The file changed on disk. Your edits are still here. Copy them before reloading.",
            &[],
        ),
        _ => Part::literal(error),
    }
}

fn connect_edits(reader: &Rc<Reader>) {
    let weak = Rc::downgrade(reader);
    reader
        .edit_view
        .buffer()
        .connect_modified_changed(move |buffer| {
            if let Some(reader) = weak.upgrade() {
                if !reader.state.borrow().loading_editor {
                    reader.state.borrow_mut().dirty = buffer.is_modified();
                    reader.update();
                }
            }
        });
    let weak = Rc::downgrade(reader);
    reader
        .edit_view
        .buffer()
        .connect_insert_text(move |buffer, iter, text| {
            let Some(reader) = weak.upgrade() else { return };
            if reader.state.borrow().loading_editor {
                return;
            }
            let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
            if normalized != text {
                buffer.stop_signal_emission_by_name("insert-text");
                let mut iter = *iter;
                buffer.insert(&mut iter, &normalized);
                return;
            }
            if text.contains('\0')
                || reader.state.borrow().busy
                || reader.state.borrow().edit_bytes.saturating_add(text.len())
                    > studio_markdown_native::edit_buffer::MAX_PAGE_BYTES
            {
                buffer.stop_signal_emission_by_name("insert-text");
                reader.error("The edit page is busy or would exceed 512 KiB");
                return;
            }
            if reader
                .request(
                    "mutation",
                    Request::Insert {
                        offset: iter.offset() as usize,
                        text: text.into(),
                    },
                )
                .is_none()
            {
                buffer.stop_signal_emission_by_name("insert-text");
                return;
            }
            let mut state = reader.state.borrow_mut();
            state.edit_bytes += text.len();
            state.dirty = true;
        });
    let weak = Rc::downgrade(reader);
    reader
        .edit_view
        .buffer()
        .connect_delete_range(move |buffer, start, end| {
            let Some(reader) = weak.upgrade() else { return };
            if reader.state.borrow().loading_editor {
                return;
            }
            if reader.state.borrow().busy {
                buffer.stop_signal_emission_by_name("delete-range");
                return;
            }
            if reader
                .request(
                    "mutation",
                    Request::Delete {
                        from: start.offset() as usize,
                        to: end.offset() as usize,
                    },
                )
                .is_none()
            {
                buffer.stop_signal_emission_by_name("delete-range");
                return;
            }
            let bytes = buffer.text(start, end, true).len();
            let mut state = reader.state.borrow_mut();
            state.edit_bytes = state.edit_bytes.saturating_sub(bytes);
            state.dirty = true;
        });
    let weak = Rc::downgrade(reader);
    reader.edit_view.buffer().connect_changed(move |_| {
        if let Some(reader) = weak.upgrade() {
            if !reader.state.borrow().loading_editor {
                reader.update();
            }
        }
    });
}

struct DiagramUi {
    widget: gtk::Box,
    picture: crate::scaled_picture::ScaledPicture,
    label: gtk::Label,
    serial: Cell<u64>,
    id: usize,
    kind: String,
    source: String,
}

impl DiagramUi {
    fn load(&self, reader: &Reader) {
        self.serial.set(0);
        self.picture.clear_texture();
        self.label.set_text(&format!("Rendering {}…", self.kind));
        self.label.set_visible(true);
        if let Some(serial) = reader.request(
            "diagram",
            Request::Diagram {
                id: self.id,
                kind: self.kind.clone(),
                source: self.source.clone(),
                dark: adw::StyleManager::default().is_dark(),
                style: crate::appearance_ui::diagram_style(),
            },
        ) {
            self.serial.set(serial);
        }
    }
}

use crate::table_layout::{
    viewport_height as table_viewport_height, MAX_HEIGHT as TABLE_MAX_HEIGHT,
};
const TABLE_PAGE_SIZE: usize = 50;

fn table_page_start(input: &str, size: usize, total: usize) -> Option<usize> {
    let text = input.trim();
    if size == 0 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let number = text.parse::<usize>().ok()?;
    let start = number.checked_sub(1)?.checked_mul(size)?;
    (start < total).then_some(start)
}

#[path = "reader_table_actions.rs"]
mod table_actions;

struct TableUi {
    actions: table_actions::Actions,
    widget: gtk::Box,
    view: gtk::ColumnView,
    rows: gio::ListStore,
    model: gtk::NoSelection,
    #[cfg(debug_assertions)]
    bindings: Rc<Cell<usize>>,
    scroll: gtk::ScrolledWindow,
    layout: Rc<crate::table_layout::Layout>,
    visibility: RefCell<Option<Rc<crate::viewport::Visibility>>>,
    restore: RefCell<Option<Rc<crate::viewport::FrameUpdate>>>,
    scroll_memory: Cell<Option<(f64, f64)>>,
    label: gtk::Label,
    pager: gtk::Box,
    number: gtk::Entry,
    count: gtk::Label,
    previous: gtk::Button,
    next: gtk::Button,
    menu: gtk::MenuButton,
    active: Cell<bool>,
    serial: Cell<u64>,
    start: Cell<usize>,
    reveal_row: Cell<Option<usize>>,
    chart: Rc<crate::table_chart_ui::View>,
    matched_cell: Rc<RefCell<Option<crate::document::TableMatch>>>,
    size: Cell<usize>,
    total: Cell<usize>,
    page_height: Cell<Option<i32>>,
    columns: RefCell<Vec<usize>>,
    // The requested projection can change while the old page is on screen.
    rendered_columns: RefCell<Vec<usize>>,
    widths: Rc<RefCell<HashMap<usize, i32>>>,
    reader: std::rc::Weak<Reader>,
    generation: u64,
    revision: String,
    id: usize,
}

impl TableUi {
    fn defer_rows(self: &Rc<Self>) {
        // Multi-page tables start detached: measuring every offscreen table's
        // first page would eagerly bind factories throughout a report. Reserve
        // only the bounded viewport until the table is actually visible.
        if self.page_height.get().is_some() && self.rows.n_items() == 0 {
            self.view.set_model(None::<&gtk::SelectionModel>);
        }
        // Small tables need their first natural layout before detaching; an
        // empty model cannot reserve the intrinsic height of a text anchor.
        let weak = Rc::downgrade(self);
        let visibility = crate::viewport::Visibility::new(
            &self.scroll,
            Rc::new(move |visible| {
                if let Some(table) = weak.upgrade().filter(|t| t.current_reader().is_some()) {
                    table.admit_rows(visible);
                }
            }),
        );
        self.visibility.replace(Some(visibility));
    }
    // A detached model may report zero even though it has a saved viewport.
    fn scroll_position(&self) -> Option<(f64, f64)> {
        self.scroll_memory.get().or_else(|| {
            let x = self.scroll.hadjustment().value();
            let y = self.scroll.vadjustment().value();
            (x > 0.0 || y > 0.0).then_some((x, y))
        })
    }

    fn admit_rows(self: &Rc<Self>, visible: bool) {
        if visible == self.view.model().is_some() {
            return;
        }
        if !visible {
            if self.view.columns().n_items() == 0 || self.scroll.height() <= 0 {
                return;
            }
            // Preserve the actual viewport, including its header/scrollbar,
            // while offscreen factories are detached. Only single-page tables
            // return to intrinsic sizing; paged anchors keep a stable viewport.
            self.scroll
                .set_height_request(self.page_height.get().unwrap_or(self.scroll.height()));
            self.scroll.set_propagate_natural_height(false);
            let restoring = self.restore.borrow_mut().take();
            if restoring.is_none() {
                self.scroll_memory.set(self.scroll_position());
            }
            if let Some(update) = restoring {
                update.clear();
            }
            self.view.set_model(None::<&gtk::SelectionModel>);
            return;
        }
        self.view.set_model(Some(&self.model));
        self.scroll
            .set_height_request(self.page_height.get().unwrap_or(-1));
        self.scroll
            .set_propagate_natural_height(self.page_height.get().is_none());
        self.queue_position();
    }
    // Rows, mapping and offscreen admission can arrive in any order.
    fn queue_position(self: &Rc<Self>) {
        if self.reveal_row.get().is_some() {
            self.queue_match();
            return;
        }
        if self.rows.n_items() == 0 || self.view.model().is_none() || !self.view.is_mapped() {
            return;
        }
        let Some((horizontal, vertical)) = self.scroll_memory.get() else {
            return;
        };
        let weak = Rc::downgrade(self);
        let attempts = Cell::new(0);
        let update = crate::viewport::FrameUpdate::new(Rc::new(move |_| {
            let Some(table) = weak.upgrade() else { return };
            if table.current_reader().is_none() || table.view.model().is_none() {
                table.restore.borrow_mut().take();
                return;
            }
            let h = table.scroll.hadjustment();
            let v = table.scroll.vadjustment();
            if (h.upper() - h.page_size() + 1. >= horizontal
                && v.upper() - v.page_size() + 1. >= vertical)
                || attempts.get() >= 3
            {
                h.set_value(
                    horizontal
                        .min((h.upper() - h.page_size()).max(h.lower()))
                        .max(h.lower()),
                );
                v.set_value(
                    vertical
                        .min((v.upper() - v.page_size()).max(v.lower()))
                        .max(v.lower()),
                );
                table.scroll_memory.set(None);
                table.restore.borrow_mut().take();
            } else {
                attempts.set(attempts.get() + 1);
                if let Some(update) = table.restore.borrow().as_ref() {
                    update.queue(&table.scroll);
                }
            }
        }));
        self.restore.replace(Some(update.clone()));
        update.queue(&self.scroll);
    }
    fn new(reader: &Rc<Reader>, id: usize) -> Rc<Self> {
        let saved_table = reader
            .state
            .borrow_mut()
            .returning_tables
            .remove(&id)
            .unwrap_or_default();
        let (columns, total, generation, revision) = {
            let state = reader.state.borrow();
            let columns =
                state
                    .index
                    .as_ref()
                    .and_then(|index| index.tables.get(id))
                    .map(|table| {
                        state.table_filters.peek(&id).cloned().unwrap_or_else(|| {
                            (0..table.columns.len().min(512)).collect::<Vec<_>>()
                        })
                    })
                    .unwrap_or_default();
            (
                columns,
                state
                    .index
                    .as_ref()
                    .and_then(|index| index.tables.get(id))
                    .map_or(0, |table| table.rows),
                state.generation,
                state
                    .index
                    .as_ref()
                    .map(|index| index.revision.clone())
                    .unwrap_or_default(),
            )
        };
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
        widget.add_css_class("card");
        let toolbar = crate::table_columns_ui::toolbar();
        toolbar.add_css_class("studio-reader-table-tools");
        toolbar.set_margin_start(10);
        toolbar.set_margin_end(10);
        toolbar.set_margin_top(6);
        toolbar.set_margin_bottom(6);
        let label = gtk::Label::builder()
            .label("Loading table…")
            .xalign(0.0)
            .hexpand(true)
            .build();
        label.add_css_class("caption");
        let previous = icon("go-previous-symbolic", "Previous table page");
        let next = icon("go-next-symbolic", "Next table page");
        let menu = gtk::MenuButton::builder().label("Columns").build();
        let sql = gtk::Button::with_label("SQL");
        sql.set_valign(gtk::Align::Center);
        crate::i18n_ui::bind(&sql, "tooltip-text", "Query table with SQL");
        crate::i18n_ui::accessible_label(&sql, "Query table with SQL");
        // Keep the page field and both arrows in a single adaptive toolbar item.
        let pager = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let number = gtk::Entry::builder()
            .width_chars(2)
            .max_width_chars(2)
            .max_length(10)
            .input_purpose(gtk::InputPurpose::Digits)
            .valign(gtk::Align::Center)
            .build();
        gtk::prelude::EntryExt::set_alignment(&number, 0.5);
        crate::i18n_ui::bind(&number, "tooltip-text", "Go to page (Enter)");
        crate::i18n_ui::accessible_label(&number, "Go to page (Enter)");
        let count = gtk::Label::new(None);
        count.add_css_class("caption");
        pager.append(&previous);
        pager.append(&number);
        pager.append(&count);
        pager.append(&next);
        pager.set_visible(false);
        toolbar.append(&label);
        toolbar.append(&pager);
        toolbar.append(&menu);
        let tools = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let query = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        query.append(&sql);
        toolbar.append(&query);
        toolbar.append(&tools);
        widget.append(&toolbar);
        let rows = gio::ListStore::new::<glib::BoxedAnyObject>();
        let model = gtk::NoSelection::new(Some(rows.clone()));
        let view = gtk::ColumnView::new(Some(model.clone()));
        view.add_css_class("studio-workspace");
        view.set_show_column_separators(true);
        view.set_show_row_separators(true);
        view.set_reorderable(false);
        let page_height = table_viewport_height(total, TABLE_PAGE_SIZE);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&view)
            .height_request(page_height.unwrap_or(-1))
            .max_content_height(TABLE_MAX_HEIGHT)
            .propagate_natural_height(page_height.is_none())
            .build();
        let chart = crate::table_chart_ui::View::new(&scroll, true);
        tools.append(&chart.button);
        let actions = table_actions::Actions::append(&tools, saved_table.single_line);
        widget.append(&chart.stack);
        let layout = crate::table_layout::Layout::new(&view, &scroll);
        let table = Rc::new(Self {
            actions,
            widget,
            view,
            rows,
            model,
            #[cfg(debug_assertions)]
            bindings: Rc::new(Cell::new(0)),
            scroll,
            layout,
            visibility: RefCell::new(None),
            restore: RefCell::new(None),
            scroll_memory: Cell::new(saved_table.scroll),
            label,
            pager,
            number,
            count,
            previous,
            next,
            menu,
            active: Cell::new(true),
            serial: Cell::new(0),
            start: Cell::new(saved_table.first),
            reveal_row: Cell::new(None),
            chart,
            matched_cell: Rc::default(),
            size: Cell::new(TABLE_PAGE_SIZE),
            total: Cell::new(0),
            page_height: Cell::new(page_height),
            columns: RefCell::new(columns),
            rendered_columns: RefCell::default(),
            widths: Rc::new(RefCell::new(saved_table.widths)),
            reader: Rc::downgrade(reader),
            generation,
            revision,
            id,
        });
        let weak = Rc::downgrade(&table);
        table.view.connect_map(move |_| {
            if let Some(table) = weak.upgrade() {
                table.queue_position();
            }
        });
        let weak = Rc::downgrade(&table);
        table.number.connect_activate(move |entry| {
            let Some(table) = weak.upgrade() else { return };
            if table.current_reader().is_none() || !entry.is_editable() {
                return;
            }
            match table_page_start(&entry.text(), table.size.get(), table.total.get()) {
                Some(start) if start != table.start.get() => table.load(start),
                _ => {
                    table.restore_number();
                    entry.select_region(0, -1);
                }
            }
        });
        let weak = Rc::downgrade(&table);
        let focus = gtk::EventControllerFocus::new();
        focus.connect_leave(move |_| {
            if let Some(table) = weak.upgrade().filter(|table| table.number.is_editable()) {
                table.restore_number();
            }
        });
        table.number.add_controller(focus);
        let weak = Rc::downgrade(&table);
        table.previous.connect_clicked(move |_| {
            if let Some(table) = weak.upgrade() {
                table.load(table.start.get().saturating_sub(table.size.get()));
            }
        });
        let weak = Rc::downgrade(&table);
        table.next.connect_clicked(move |_| {
            if let Some(table) = weak.upgrade() {
                table.load(table.start.get() + table.size.get());
            }
        });
        let weak = Rc::downgrade(&table);
        sql.connect_clicked(move |_| {
            if let Some(table) = weak.upgrade() {
                if let Some(reader) = table.current_reader() {
                    reader.open_table_query(table.id);
                }
            }
        });
        let weak = Rc::downgrade(&table);
        table.chart.connect(move |selection| {
            let Some(table) = weak.upgrade().filter(|t| t.current_reader().is_some()) else {
                return;
            };
            if table.chart.active() && selection.is_none() {
                table.chart.reset();
                return;
            }
            let columns = table.view.columns();
            let headers: Vec<_> = (0..columns.n_items())
                .filter_map(|i| {
                    columns
                        .item(i)
                        .and_downcast::<gtk::ColumnViewColumn>()
                        .map(|c| c.title().unwrap_or_default().to_string())
                })
                .collect();
            // Share the original cell text, including content beyond the GTK excerpt.
            let rows: Vec<Vec<_>> = (0..table.rows.n_items())
                .filter_map(|i| {
                    table
                        .rows
                        .item(i)
                        .and_downcast::<glib::BoxedAnyObject>()
                        .map(|row| {
                            row.borrow::<Vec<studio_markdown_native::Cell>>()
                                .iter()
                                .map(|c| c.content.clone())
                                .collect()
                        })
                })
                .collect();
            let offset = table.start.get();
            table.chart.project(move || {
                crate::table_chart::project(
                    headers.len(),
                    rows.len(),
                    offset,
                    |col| &headers[col],
                    |row, col| rows[row].get(col).map(|text| text.plain.as_str()),
                    selection,
                )
            });
        });
        table.actions.connect(&table);
        table.install_picker(reader);
        table
    }

    fn install_picker(self: &Rc<Self>, reader: &Reader) {
        let names = reader
            .state
            .borrow()
            .index
            .as_ref()
            .and_then(|index| index.tables.get(self.id))
            .map(|table| table.columns.clone())
            .unwrap_or_default();
        let weak = Rc::downgrade(self);
        let reset = weak.clone();
        crate::table_columns_ui::install_reader(
            &self.menu,
            names,
            self.columns.borrow().clone(),
            512,
            Rc::new(move |columns| {
                let Some(table) = weak.upgrade() else {
                    return false;
                };
                let Some(reader) = table.current_reader() else {
                    return false;
                };
                let original = table.columns.replace(columns.to_vec());
                if !table.load_page(table.start.get(), None) {
                    table.columns.replace(original);
                    return false;
                }
                reader
                    .state
                    .borrow_mut()
                    .table_filters
                    .put(table.id, columns.to_vec());
                true
            }),
            Rc::new(move || {
                if let Some(table) = reset
                    .upgrade()
                    .filter(|table| table.current_reader().is_some())
                {
                    table.widths.borrow_mut().clear();
                    table.layout.reset_widths();
                }
            }),
        );
    }

    fn current_reader(&self) -> Option<Rc<Reader>> {
        self.reader.upgrade().filter(|reader| {
            let state = reader.state.borrow();
            self.active.get()
                && state.generation == self.generation
                && state
                    .index
                    .as_ref()
                    .is_some_and(|index| index.revision == self.revision)
        })
    }
    fn restore_number(&self) {
        let current = self.start.get() / self.size.get().max(1) + 1;
        self.number.set_text(&current.to_string());
    }
    fn update_pager(&self) {
        let size = self.size.get().max(1);
        let pages = self.total.get().div_ceil(size);
        self.pager.set_visible(pages > 1);
        let width = pages.to_string().len().max(2) as i32;
        self.number.set_max_width_chars(width);
        self.number.set_width_chars(width);
        self.number.set_editable(true);
        self.chart.button.set_sensitive(self.rows.n_items() > 0);
        self.restore_number();
        self.count.set_text(&format!("/ {pages}"));
        self.previous.set_sensitive(self.start.get() > 0);
        self.next
            .set_sensitive(self.start.get().saturating_add(size) < self.total.get());
    }
    fn load_initial(&self, default_row: usize) {
        let target = self.current_reader().and_then(|reader| {
            let state = reader.state.borrow();
            let (id, search) = state.search_table.as_ref()?;
            (*id == self.id).then(|| search.clone())
        });
        // Search and explicit source-line destinations take precedence.
        let first = if default_row == 0 {
            self.start.get()
        } else {
            default_row
        };
        if target.is_some() || first != self.start.get() {
            self.scroll_memory.set(None);
        }
        self.load_page(target.as_ref().map_or(first, |hit| hit.row), target);
    }
    // A newly attached ColumnView can have the previous (or zero) horizontal
    // extent. Reveal after allocation and supersede any offscreen scroll restore.
    fn queue_match(self: &Rc<Self>) {
        if self.reveal_row.get().is_none() || self.rows.n_items() == 0 {
            return;
        }
        self.scroll_memory.set(None);
        self.restore.borrow_mut().take();
        if self.view.model().is_none() || !self.view.is_mapped() {
            return;
        }
        let weak = Rc::downgrade(self);
        let update = crate::viewport::FrameUpdate::new(Rc::new(move |_| {
            let Some(table) = weak.upgrade() else { return };
            table.restore.borrow_mut().take();
            if table.current_reader().is_some() && table.view.is_mapped() {
                table.reveal_match();
            }
        }));
        self.restore.replace(Some(update.clone()));
        update.queue(&self.view);
    }
    fn reveal_match(&self) {
        if self.view.model().is_none() || self.rows.n_items() == 0 {
            return;
        }
        if let Some(offset) = self
            .reveal_row
            .take()
            .and_then(|row| row.checked_sub(self.start.get()))
        {
            if offset < self.rows.n_items() as usize {
                let column = self
                    .matched_cell
                    .borrow()
                    .as_ref()
                    .and_then(|hit| self.columns.borrow().binary_search(&hit.column).ok())
                    .and_then(|i| self.view.columns().item(i as u32))
                    .and_downcast::<gtk::ColumnViewColumn>();
                self.view.scroll_to(
                    offset as u32,
                    column.as_ref(),
                    gtk::ListScrollFlags::NONE,
                    None,
                );
            }
        }
    }
    fn load(&self, row: usize) {
        self.load_page(row, None);
    }
    fn load_page(&self, row: usize, search: Option<crate::document::TableSearch>) -> bool {
        // A new request invalidates any pending reveal on the previous page.
        if self.rows.n_items() > 0 {
            self.restore.borrow_mut().take();
            self.scroll_memory.set(None);
        }
        self.reveal_row.set(None);
        self.matched_cell.take();
        self.chart.reset();
        if let Some(reader) = self.current_reader() {
            if search.is_none() {
                // User paging supersedes the old search destination.
                let mut state = reader.state.borrow_mut();
                if state
                    .search_table
                    .as_ref()
                    .is_some_and(|(id, _)| *id == self.id)
                {
                    state.search_table = None;
                }
            }
            let request = Request::Table {
                id: self.id,
                row,
                search,
                columns: self.columns.borrow().clone(),
            };
            if let Some(serial) = reader.request("table", request) {
                self.serial.set(serial);
                self.chart.button.set_sensitive(false);
                self.number.set_editable(false);
                self.previous.set_sensitive(false);
                self.next.set_sensitive(false);
                return true;
            } else {
                self.update_pager();
            }
        }
        false
    }
    fn apply(self: &Rc<Self>, page: TablePage) {
        self.actions.clear();
        if let Some(hit) = page.matched {
            let column = hit.column;
            if let Err(position) = page.columns.binary_search(&column) {
                // The extra column can shrink the page. Ask the existing source
                // cursor API for its bounded window without changing preferences.
                if let Some(reader) = self.current_reader().filter(|_| page.columns.len() < 512) {
                    let mut visible = page.columns.clone();
                    visible.insert(position, column);
                    self.columns.replace(visible);
                    self.install_picker(&reader);
                    self.load_initial(page.start);
                    return;
                }
            }
            self.matched_cell.replace(Some(hit));
        }
        self.reveal_row
            .set(self.current_reader().and_then(|reader| {
                let state = reader.state.borrow();
                let (id, hit) = state.search_table.as_ref()?;
                (*id == self.id).then_some(hit.row)
            }));
        let first_deferred_page =
            self.view.columns().n_items() == 0 && self.visibility.borrow().is_some();
        self.start.set(page.start);
        self.size.set(page.page_size);
        self.total.set(page.total);
        self.page_height
            .set(table_viewport_height(page.total, page.page_size));
        if self.view.model().is_some() || self.page_height.get().is_some() {
            self.scroll
                .set_height_request(self.page_height.get().unwrap_or(-1));
            self.scroll
                .set_propagate_natural_height(self.page_height.get().is_none());
        }
        crate::table_columns_ui::row_status(
            &self.label,
            if page.total == 0 { 0 } else { page.start + 1 },
            page.end,
            page.total,
        );
        // Keep the table widget and scroller stable while replacing row data.
        // Rebuild columns only when selection changes, not on every page.
        let current = self.view.columns();
        let same = current.n_items() as usize == page.columns.len()
            && page.columns == *self.rendered_columns.borrow()
            && current.n_items() > 0
            && current
                .item(0)
                .and_downcast::<gtk::ColumnViewColumn>()
                .is_some_and(|column| {
                    column.title().as_deref() == page.header.first().map(|cell| cell.title())
                });
        let model = self.view.model();
        if !same {
            // Appending columns may synchronously bind to existing rows. Do
            // not expose the previous column schema to the new factories or
            // retain GTK's recycled row cells while changing that schema.
            self.view.set_model(None::<&gtk::SelectionModel>);
            self.rows.remove_all();
            while let Some(column) = self
                .view
                .columns()
                .item(0)
                .and_downcast::<gtk::ColumnViewColumn>()
            {
                self.view.remove_column(&column);
            }
            for (position, cell) in page.header.iter().enumerate() {
                let original = page.columns[position];
                let matched_cell = self.matched_cell.clone();
                let factory = gtk::SignalListItemFactory::new();
                let table = Rc::downgrade(self);
                let setup = table.clone();
                factory.connect_setup(move |_, item| {
                    let item = item.downcast_ref::<gtk::ListItem>().unwrap();
                    // GTK may measure a fixed-width cell between bindings.
                    // Keep its child alive even while its contents change.
                    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
                    if let Some(table) = setup.upgrade() {
                        table_actions::Actions::setup(&table, item, position, &container);
                    }
                    item.set_child(Some(&container));
                });
                factory.connect_unbind(|_, item| {
                    let item = item.downcast_ref::<gtk::ListItem>().unwrap();
                    let container = item.child().and_downcast::<gtk::Box>().unwrap();
                    while let Some(child) = container.first_child() {
                        container.remove(&child);
                    }
                });
                let reader = self.reader.clone();
                let snapshot = reader.upgrade().and_then(|reader| {
                    let state = reader.state.borrow();
                    Some((state.generation, state.index.as_ref()?.revision.clone()))
                });
                #[cfg(debug_assertions)]
                let bindings = self.bindings.clone();
                factory.connect_bind(move |_, item| {
                    #[cfg(debug_assertions)]
                    bindings.set(bindings.get() + 1);
                    let item = item.downcast_ref::<gtk::ListItem>().unwrap();
                    let object = item.item().and_downcast::<glib::BoxedAnyObject>().unwrap();
                    let row = object.borrow::<Vec<studio_markdown_native::Cell>>();
                    let container = item.child().and_downcast::<gtk::Box>().unwrap();
                    while let Some(child) = container.first_child() {
                        container.remove(&child);
                    }
                    // GTK recycles the cell container across rows and page changes.
                    container.remove_css_class("studio-table-match");
                    container.remove_css_class("studio-cell-selected");
                    if let Some(cell) = row.get(position) {
                        let selection = matched_cell
                            .borrow()
                            .as_ref()
                            .filter(|hit| hit.line == cell.source.line && hit.column == original)
                            .and_then(|hit| {
                                container.add_css_class("studio-table-match");
                                hit.selection.clone()
                            });
                        let images = if cell.content.images.is_empty() {
                            None
                        } else {
                            reader
                                .upgrade()
                                .filter(|r| {
                                    snapshot.as_ref().is_some_and(|(generation, revision)| {
                                        let state = r.state.borrow();
                                        state.generation == *generation
                                            && state
                                                .index
                                                .as_ref()
                                                .is_some_and(|i| i.revision == *revision)
                                    })
                                })
                                .and_then(|r| r.table_images())
                        };
                        let owner = reader.clone();
                        let source = cell.source.clone();
                        let link_snapshot = snapshot.clone();
                        let snapshot = snapshot.clone();
                        let configure = Rc::new(move |widget: &gtk::Widget| {
                            if let Some(reader) = owner.upgrade() {
                                let valid = {
                                    let state = reader.state.borrow();
                                    snapshot.as_ref().is_some_and(|(generation, revision)| {
                                        state.generation == *generation
                                            && state
                                                .index
                                                .as_ref()
                                                .is_some_and(|index| index.revision == *revision)
                                    })
                                };
                                if valid {
                                    reader.track_selection(widget, &source);
                                }
                            }
                        });
                        let reader = reader.clone();
                        let open = Rc::new(move |uri: &str| {
                            if let Some(reader) = reader.upgrade().filter(|r| {
                                link_snapshot
                                    .as_ref()
                                    .is_some_and(|(generation, revision)| {
                                        let state = r.state.borrow();
                                        state.generation == *generation
                                            && state
                                                .index
                                                .as_ref()
                                                .is_some_and(|i| i.revision == *revision)
                                    })
                            }) {
                                reader.activate_link(uri);
                            }
                        });
                        let (widget, label) = crate::table_cell::widget_at(
                            cell,
                            open,
                            Some(configure),
                            images,
                            selection,
                        );
                        if let Some(table) = table.upgrade() {
                            table
                                .actions
                                .bind(item.position(), position, &container, &label);
                        }
                        container.append(&widget);
                    }
                });
                let column = gtk::ColumnViewColumn::new(Some(cell.title()), Some(factory));
                if let Some(reader) = self.reader.upgrade() {
                    let configure = reader.cell_selection(cell);
                    let open = reader.cell_link();
                    crate::table_cell::header(
                        &column,
                        &self.view,
                        cell,
                        &format!("cell-header-{position}"),
                        open,
                        Some(configure),
                        if cell.content.images.is_empty() {
                            None
                        } else {
                            reader.table_images()
                        },
                    );
                }
                let width = self.widths.borrow().get(&original).copied();
                let widths = self.widths.clone();
                self.layout.configure_column(&column, width, move |width| {
                    widths.borrow_mut().insert(original, width);
                });
                self.view.append_column(&column);
            }
            self.rendered_columns.replace(page.columns.clone());
        }
        let rows = page
            .rows
            .into_iter()
            .map(glib::BoxedAnyObject::new)
            .collect::<Vec<_>>();
        self.rows.splice(0, self.rows.n_items(), &rows);
        if !same {
            self.view.set_model(model.as_ref());
        }
        self.update_pager();
        self.queue_position();
        if first_deferred_page {
            // Initial visibility may have been observed before rows arrived.
            // Recheck after GTK lays out this page, including offscreen tables.
            self.defer_rows();
        }
    }
}

#[cfg(test)]
mod table_height_tests {
    use super::{table_viewport_height, TABLE_MAX_HEIGHT, TABLE_PAGE_SIZE};

    #[test]
    fn typed_table_page_uses_current_capacity_and_rejects_invalid_input() {
        use super::table_page_start;
        assert_eq!(table_page_start(" 339 ", 1, 348), Some(338));
        assert_eq!(table_page_start("2", 50, 51), Some(50));
        assert_eq!(table_page_start("2", 42, 51), Some(42));
        for input in ["", "0", "-1", "3", "1.1", "+2", "2x"] {
            assert_eq!(table_page_start(input, 50, 51), None);
        }
        assert_eq!(table_page_start("3", usize::MAX, 1), None);
        assert_eq!(table_page_start("1", 0, 51), None);
        assert_eq!(table_page_start("1", 50, 0), None);
    }

    #[test]
    fn viewport_classification_uses_total_rows_at_the_page_boundary() {
        // Policy boundaries only: rendered anchor/scroll stability requires GTK.
        for total in [0, 3, 50] {
            assert_eq!(table_viewport_height(total, TABLE_PAGE_SIZE), None);
        }
        for total in [51, 1000] {
            assert_eq!(
                table_viewport_height(total, TABLE_PAGE_SIZE),
                Some(TABLE_MAX_HEIGHT)
            );
        }
    }
}
