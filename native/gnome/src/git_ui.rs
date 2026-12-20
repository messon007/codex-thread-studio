//! Native Git status/history/staging. Mutations occur only on explicit clicks.
use crate::{
    git_review::{Diff, Mode},
    i18n_ui::UiText,
    protocol::Command,
    workspace::{self, Reply, Request, Response},
    workspace_ui::{self, Source},
};
use adw::prelude::*;
use gtk::{gio, glib};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::Arc,
};
use tokio::sync::mpsc;

/// A visit never retains repository data, a diff or a pending write.
/// Rebuild selections by identity against the newly filtered models.
#[derive(Clone, Default)]
pub(crate) struct Visit {
    root: String,
    mode: Mode,
    scope: Mode,
    filter: String,
    loaded: usize,
    commit: Option<String>,
    selected: Option<String>,
    split: i32,
    history_split: i32,
    history_scroll: f64,
    file_scroll: f64,
    line: usize,
}

impl Visit {
    fn load_more(&self, previous: usize, current: usize, has_more: bool, pages: usize) -> bool {
        // Five pages at most on an automatic return. A changing branch
        // can also yield a page consisting entirely of duplicate hashes.
        self.mode == Mode::History
            && has_more
            && current > previous
            && pages < 5
            && current < self.loaded
    }
}

#[derive(Default)]
struct State {
    pending: Option<Visit>,
    root: String,
    generation: u64,
    serial: u64,
    latest: HashMap<&'static str, u64>,
    files: Arc<[workspace::ChangedFile]>,
    commits: Arc<[workspace::Commit]>,
    commit: Option<String>,
    selected: Option<String>,
    has_more: bool,
    mutation: bool,
    mode: Mode,
    truncated: bool,
    status_loaded: bool,
    diff_ready: bool,
    diff: Option<Diff>,
    history_busy: bool,
    pages: usize,
    diff_line: usize,
}

pub struct Git {
    pub widget: gtk::Box,
    branch: gtk::Label,
    status: gtk::Label,
    modes: gtk::Box,
    changes: gtk::ToggleButton,
    history_mode: gtk::ToggleButton,
    scopes: gtk::Box,
    all: gtk::ToggleButton,
    staged: gtk::ToggleButton,
    unstaged: gtk::ToggleButton,
    detail: gtk::Paned,
    body: gtk::Paned,
    history_position: crate::viewport::ListPosition,
    file_position: crate::viewport::ListPosition,
    filter: gtk::SearchEntry,
    files: gio::ListStore,
    selection: gtk::SingleSelection,
    history: gio::ListStore,
    history_selection: gtk::SingleSelection,
    history_panel: gtk::Box,
    review: gtk::Stack,
    prompt: gtk::Label,
    history_status: gtk::Label,
    more: gtk::Button,
    stage: gtk::Button,
    open_file: gtk::Button,
    source: Rc<Source>,
    sender: mpsc::Sender<Command>,
    toast: adw::ToastOverlay,
    state: RefCell<State>,
    updating: Cell<bool>,
    pub on_open: RefCell<Option<Box<dyn Fn(&str, &str)>>>,
    pub on_close: RefCell<Option<Box<dyn Fn()>>>,
}

impl Git {
    #[cfg(debug_assertions)]
    pub fn smoke_close(&self) {
        self.close();
    }
    #[cfg(debug_assertions)]
    pub async fn smoke_test(
        &self,
        root: &std::path::Path,
        capture: impl Fn(),
    ) -> Result<serde_json::Value, String> {
        async fn until(phase: &str, test: impl Fn() -> bool) -> Result<(), String> {
            let start = std::time::Instant::now();
            while !test() {
                if start.elapsed() > std::time::Duration::from_secs(10) {
                    return Err(format!("Native Git acceptance timed out: {phase}"));
                }
                glib::timeout_future(std::time::Duration::from_millis(50)).await;
            }
            Ok(())
        }
        self.open(&root.to_string_lossy());
        until("initial changed files", || self.files.n_items() == 2).await?;
        let position = (0..self.files.n_items())
            .find(|index| {
                self.files
                    .item(*index)
                    .and_downcast::<glib::BoxedAnyObject>()
                    .unwrap()
                    .borrow::<workspace::ChangedFile>()
                    .path
                    == "README.md"
            })
            .ok_or("Git fixture file missing")?;
        self.selection.set_selected(position);
        if self.stage.is_sensitive()
            || self.open_file.is_sensitive()
            || !self.source.visible_text().is_empty()
        {
            return Err(
                "Selecting a file left old text or actions active while loading its diff".into(),
            );
        }
        // Programmatic activation must also obey the busy guard.
        self.stage.emit_clicked();
        until("initial diff", || {
            self.source.visible_text().contains("+Modified.")
        })
        .await?;
        if self.source.smoke_diff_origin("-Original.")
            != Some(studio_markdown_native::unified_diff::Line { old: 3, new: 0 })
            || self.source.smoke_diff_origin("+Modified.")
                != Some(studio_markdown_native::unified_diff::Line { old: 0, new: 3 })
        {
            return Err("Native Git diff old/new gutter origins changed".into());
        }
        self.filter.set_text("no file should match this");
        until("hide selected file", || self.files.n_items() == 0).await?;
        if self.stage.is_sensitive()
            || self.open_file.is_sensitive()
            || !self.source.visible_text().is_empty()
        {
            return Err("A hidden Git selection retained stale diff/actions".into());
        }
        self.filter.set_text(" readme.MD ");
        until("matching file filter", || self.files.n_items() == 1).await?;
        self.selection.set_selected(0);
        until("filtered file diff", || {
            self.stage.is_sensitive() && self.source.visible_text().contains("+Modified.")
        })
        .await?;
        self.filter.set_text("");
        until("clear file filter", || {
            self.files.n_items() == 2 && self.stage.is_sensitive()
        })
        .await?;
        if !self.source.visible_text().contains("+Modified.") {
            return Err("Filtering discarded a still-visible selection".into());
        }
        self.stage.emit_clicked();
        until("stage acknowledgement in All", || {
            !self.state.borrow().mutation
                && self.files.n_items() == 2
                && self
                    .state
                    .borrow()
                    .files
                    .iter()
                    .any(|file| file.path == "README.md" && file.staged)
        })
        .await?;
        self.staged.set_active(true);
        until("staged file scope", || {
            self.files.n_items() == 1
                && self
                    .files
                    .item(0)
                    .and_downcast::<glib::BoxedAnyObject>()
                    .unwrap()
                    .borrow::<workspace::ChangedFile>()
                    .path
                    == "README.md"
        })
        .await?;
        self.selection.set_selected(0);
        until("staged diff", || {
            self.stage.is_sensitive() && self.source.visible_text().contains("+Modified.")
        })
        .await?;
        self.stage.emit_clicked();
        until("unstage acknowledgement", || {
            !self.state.borrow().mutation && self.files.n_items() == 0
        })
        .await?;
        self.history_mode.set_active(true);
        until("first history page", || self.history.n_items() == 100).await?;
        self.history_selection.set_selected(0);
        until("commit files", || self.files.n_items() == 1).await?;
        self.selection.set_selected(0);
        until("commit diff", || {
            self.source.visible_text().contains("+fn main()")
        })
        .await?;
        if self.stage.is_visible() || self.open_file.is_visible() {
            return Err("History exposed working-tree actions".into());
        }
        self.filter.set_text("ADD CODE FOR HISTORY");
        until("matching commit filter", || self.history.n_items() == 1).await?;
        if self.files.n_items() != 1 || !self.source.visible_text().contains("+fn main()") {
            return Err("Commit filtering discarded the visible selected commit".into());
        }
        self.filter.set_text("no matching commit");
        until("hide selected commit", || self.history.n_items() == 0).await?;
        if self.files.n_items() != 0 || !self.source.visible_text().is_empty() {
            return Err("A filtered-out commit retained its old files or diff".into());
        }
        self.filter.set_text("");
        until("clear commit filter", || self.history.n_items() == 100).await?;
        self.history_selection.set_selected(0);
        until("restored commit files", || self.files.n_items() == 1).await?;
        self.selection.set_selected(0);
        until("restored commit diff", || {
            self.source.visible_text().contains("+fn main()")
        })
        .await?;
        let first = self.history.item(0).ok_or("First history item missing")?;
        self.more.emit_clicked();
        if self.more.is_sensitive() {
            return Err("History paging remained enabled while a page was pending".into());
        }
        // A commit switch must not invalidate the unrelated history page request.
        self.history_selection.set_selected(1);
        self.history_selection.set_selected(0);
        until("concurrent history page and commit switch", || {
            self.history.n_items() == 103
                && !self.state.borrow().history_busy
                && self.files.n_items() == 1
        })
        .await
        .map_err(|error| {
            format!(
                "{error}; loaded={}, visible={}, files={}, status={}",
                self.state.borrow().commits.len(),
                self.history.n_items(),
                self.files.n_items(),
                self.status.text()
            )
        })?;
        // Changing commits deliberately clears its file selection. Choose the
        // file again, just as in the ordinary review workflow.
        self.selection.set_selected(0);
        until("diff after concurrent history paging", || {
            self.source.visible_text().contains("+fn main()")
        })
        .await?;
        if self.history.item(0).as_ref() != Some(&first) || self.more.is_visible() {
            return Err(
                "History paging replaced stable rows or retained an exhausted page action".into(),
            );
        }
        capture();
        let generation = self.state.borrow().generation;
        self.event(Response {
            panel: 2,
            generation: generation.saturating_sub(1),
            serial: 0,
            kind: "status",
            result: Err("Stale Git response".into()),
        });
        if !self.source.visible_text().contains("+fn main()") {
            return Err("A stale Git response changed the view".into());
        }
        self.smoke_open_working_file("README.md").await?;
        Ok(
            serde_json::json!({"ok":true,"status":true,"stage":true,"unstage":true,"history":true,"commitFiles":true,"commitDiff":true,"generationIsolation":true,"oldNewGutters":true,"fileFilter":true,"commitFilter":true,"hiddenSelectionGuard":true,"loadingActionGuard":true,"historyPaging":true,"stableHistoryRows":true,"concurrentCommitPage":true}),
        )
    }

    #[cfg(debug_assertions)]
    pub async fn smoke_open_working_file(&self, path: &str) -> Result<(), String> {
        self.all.set_active(true);
        self.changes.set_active(true);
        let start = std::time::Instant::now();
        loop {
            let position = (0..self.files.n_items()).find(|position| {
                self.files
                    .item(*position)
                    .and_downcast::<glib::BoxedAnyObject>()
                    .is_some_and(|object| object.borrow::<workspace::ChangedFile>().path == path)
            });
            if let Some(position) = position {
                self.selection.set_selected(position);
                if self.open_file.is_sensitive() {
                    self.open_file.emit_clicked();
                    return Ok(());
                }
            }
            if start.elapsed() > std::time::Duration::from_secs(10) {
                return Err("Git Open file did not become ready".into());
            }
            glib::timeout_future(std::time::Duration::from_millis(25)).await;
        }
    }

    pub fn new(sender: mpsc::Sender<Command>, toast: &adw::ToastOverlay) -> Rc<Self> {
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let toolbar = crate::workspace_header::row();
        let title = crate::workspace_header::label();
        crate::i18n_ui::bind(&title, "label", "Git Review");
        let branch = crate::workspace_header::path_label();
        toolbar.append(&crate::workspace_header::labels(&title, &branch));
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 3);
        let toggle = |key: &'static str| gtk::ToggleButton::new().ui_text("label", key);
        let modes = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        modes.add_css_class("linked");
        crate::i18n_ui::accessible_label(&modes, "Git Review mode");
        let changes = toggle("Changes");
        let history_mode = toggle("History");
        history_mode.set_group(Some(&changes));
        changes.set_active(true);
        modes.append(&changes);
        modes.append(&history_mode);
        let scopes = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        scopes.add_css_class("linked");
        let all = toggle("All");
        let unstaged = toggle("Unstaged");
        let staged = toggle("Staged");
        unstaged.set_group(Some(&all));
        staged.set_group(Some(&all));
        all.set_active(true);
        scopes.append(&all);
        scopes.append(&unstaged);
        scopes.append(&staged);
        let stage = gtk::Button::new().ui_text("label", "Stage file");
        stage.set_sensitive(false);
        actions.append(&stage);
        let open_file = gtk::Button::builder()
            .icon_name("document-open-symbolic")
            .sensitive(false)
            .build()
            .ui_text("tooltip-text", "Open file");
        actions.append(&open_file);
        let refresh = workspace_ui::button("view-refresh-symbolic", "Refresh Git")
            .ui_text("tooltip-text", "Refresh Git");
        toolbar.append(&refresh);
        let close = workspace_ui::button("window-close-symbolic", "Close Git Review")
            .ui_text("tooltip-text", "Close Git Review");
        toolbar.append(&close);
        widget.append(&crate::workspace_header::finish(&toolbar));
        widget.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let filter = gtk::SearchEntry::builder()
            .search_delay(150)
            .hexpand(true)
            .width_chars(1)
            .build()
            .ui_text("placeholder-text", "Filter files");
        let controls = crate::adaptive::toolbar(10);
        controls.set_align(0.);
        controls.set_margin_start(12);
        controls.set_margin_end(12);
        controls.set_margin_top(8);
        controls.set_margin_bottom(8);
        controls.append(&modes);
        controls.append(&filter);
        widget.append(&controls);
        let counts = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        scopes.set_margin_start(12);
        counts.append(&scopes);
        let status = workspace_ui::footer();
        status.set_hexpand(true);
        status.set_xalign(1.);
        status
            .bind_property("label", &status, "tooltip-text")
            .sync_create()
            .build();
        counts.append(&status);
        widget.append(&counts);
        crate::i18n_ui::accessible_label(&filter, "Filter files");
        let files = gio::ListStore::new::<glib::BoxedAnyObject>();
        let selection = gtk::SingleSelection::new(Some(files.clone()));
        selection.set_autoselect(false);
        let factory = gtk::SignalListItemFactory::new();
        factory.connect_setup(|_, item| {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            row.set_margin_start(12);
            row.set_margin_end(12);
            row.set_margin_top(5);
            row.set_margin_bottom(5);
            row.append(
                &gtk::Label::builder()
                    .xalign(0.0)
                    .ellipsize(gtk::pango::EllipsizeMode::Middle)
                    .width_chars(1)
                    .hexpand(true)
                    .build(),
            );
            let detail = gtk::Label::builder().xalign(0.0).build();
            detail.add_css_class("caption");
            detail.add_css_class("dim-label");
            row.append(&detail);
            item.downcast_ref::<gtk::ListItem>()
                .unwrap()
                .set_child(Some(&row));
        });
        factory.connect_bind(|_, item| {
            let item = item.downcast_ref::<gtk::ListItem>().unwrap();
            let object = item.item().and_downcast::<glib::BoxedAnyObject>().unwrap();
            let file = object.borrow::<workspace::ChangedFile>();
            crate::i18n_ui::literal(item, "accessible-label", &file.path);
            let row = item.child().unwrap();
            let label = row.first_child().and_downcast::<gtk::Label>().unwrap();
            crate::i18n_ui::literal(&label, "label", &file.path);
            let detail = if file.conflicted {
                "Conflict"
            } else if file.untracked {
                "Untracked"
            } else if !file.status.is_empty() {
                &file.status
            } else if file.staged && file.unstaged {
                "Staged + unstaged"
            } else if file.staged {
                "Staged"
            } else {
                "Unstaged"
            };
            let detail_label = label.next_sibling().and_downcast::<gtk::Label>().unwrap();
            if !file.status.is_empty() && !file.conflicted && !file.untracked {
                crate::i18n_ui::literal(&detail_label, "label", detail);
                crate::i18n_ui::literal(item, "accessible-description", detail);
            } else {
                crate::i18n_ui::bind(&detail_label, "label", detail);
                crate::i18n_ui::bind(item, "accessible-description", detail);
            }
            label.set_tooltip_text(Some(&file.path));
        });
        let list = gtk::ListView::new(Some(selection.clone()), Some(factory));
        list.set_single_click_activate(true);
        list.add_css_class("navigation-sidebar");
        let history = gio::ListStore::new::<glib::BoxedAnyObject>();
        let history_selection = gtk::SingleSelection::new(Some(history.clone()));
        history_selection.set_autoselect(false);
        let factory = gtk::SignalListItemFactory::new();
        factory.connect_setup(|_, item| {
            let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
            row.set_margin_start(12);
            row.set_margin_end(12);
            row.set_margin_top(5);
            row.set_margin_bottom(5);
            row.append(
                &gtk::Label::builder()
                    .xalign(0.0)
                    .ellipsize(gtk::pango::EllipsizeMode::End)
                    .wrap(true)
                    .wrap_mode(gtk::pango::WrapMode::WordChar)
                    .lines(2)
                    .width_chars(1)
                    .hexpand(true)
                    .build(),
            );
            let detail = gtk::Label::builder()
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build();
            detail.add_css_class("caption");
            detail.add_css_class("dim-label");
            row.append(&detail);
            item.downcast_ref::<gtk::ListItem>()
                .unwrap()
                .set_child(Some(&row));
        });
        factory.connect_bind(|_, item| {
            let item = item.downcast_ref::<gtk::ListItem>().unwrap();
            let object = item.item().and_downcast::<glib::BoxedAnyObject>().unwrap();
            let commit = object.borrow::<workspace::Commit>();
            crate::i18n_ui::literal(
                item,
                "accessible-label",
                &format!("{} · {}", commit.short_hash, commit.subject),
            );
            crate::i18n_ui::literal(
                item,
                "accessible-description",
                &format!("{} · {}", commit.author_name, commit.authored_at),
            );
            let row = item.child().unwrap();
            let title = row.first_child().and_downcast::<gtk::Label>().unwrap();
            title.set_text(&commit.subject);
            title.set_tooltip_text(Some(&commit.subject));
            title
                .next_sibling()
                .and_downcast::<gtk::Label>()
                .unwrap()
                .set_text(&format!(
                    "{} · {} · {}",
                    commit.short_hash,
                    commit.author_name,
                    commit.authored_at.get(..10).unwrap_or(&commit.authored_at)
                ));
        });
        let history_list = gtk::ListView::new(Some(history_selection.clone()), Some(factory));
        history_list.set_single_click_activate(true);
        history_list.add_css_class("navigation-sidebar");
        let history_panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
        history_panel.set_height_request(94);
        let history_scroll = gtk::ScrolledWindow::builder()
            .child(&history_list)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        history_panel.append(&history_scroll);
        let more = gtk::Button::new().ui_text("label", "Load more commits");
        let history_status = workspace_ui::footer();
        let history_footer = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        history_status.set_hexpand(true);
        history_footer.append(&history_status);
        more.set_visible(false);
        history_footer.append(&more);
        history_panel.append(&history_footer);
        history_panel.set_visible(false);
        let sidebar = gtk::ScrolledWindow::builder()
            .child(&list)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        sidebar.set_height_request(52);
        let source = Source::embedded(sender.clone(), toast, &actions);
        source.set_close_visible(false);
        // Stack commits, files and the shared diff at the full workspace width.
        let detail = gtk::Paned::new(gtk::Orientation::Vertical);
        detail.set_start_child(Some(&sidebar));
        let review = gtk::Stack::new();
        let prompt = gtk::Label::builder()
            .wrap(true)
            .justify(gtk::Justification::Center)
            .margin_start(12)
            .margin_end(12)
            .css_classes(["dim-label"])
            .build();
        review.add_named(&prompt, Some("empty"));
        review.add_named(&source.widget, Some("diff"));
        detail.set_end_child(Some(&review));
        detail.set_position(195);
        detail.set_resize_start_child(false);
        detail.set_shrink_start_child(false);
        detail.set_shrink_end_child(false);
        detail.set_vexpand(true);
        let body = gtk::Paned::new(gtk::Orientation::Vertical);
        body.set_start_child(Some(&history_panel));
        body.set_end_child(Some(&detail));
        body.set_position(184);
        body.set_resize_start_child(false);
        body.set_shrink_start_child(false);
        body.set_shrink_end_child(false);
        body.set_vexpand(true);
        widget.append(&body);
        let git = Rc::new(Self {
            widget,
            branch,
            status,
            modes,
            changes: changes.clone(),
            history_mode,
            scopes,
            all,
            unstaged,
            staged,
            detail,
            body,
            history_position: crate::viewport::ListPosition::new(&history_scroll),
            file_position: crate::viewport::ListPosition::new(&sidebar),
            filter,
            files,
            selection,
            history,
            history_selection,
            history_panel,
            review,
            prompt,
            history_status,
            more,
            stage,
            open_file,
            source,
            sender,
            toast: toast.clone(),
            state: RefCell::new(State::default()),
            updating: Cell::new(false),
            on_open: RefCell::new(None),
            on_close: RefCell::new(None),
        });
        let weak = Rc::downgrade(&git);
        git.filter.connect_search_changed(move |_| {
            if let Some(git) = weak.upgrade().filter(|git| !git.updating.get()) {
                let mut state = git.state.borrow_mut();
                if state
                    .pending
                    .as_ref()
                    .is_some_and(|v| v.filter != git.filter.text().as_str())
                {
                    state.pending = None;
                }
                drop(state);
                git.project();
            }
        });
        let weak = Rc::downgrade(&git);
        git.open_file.connect_clicked(move |_| {
            if let Some(git) = weak.upgrade() {
                let state = git.state.borrow();
                if state.mode == Mode::History
                    || !state.diff_ready
                    || state.mutation
                    || !git.open_file.is_sensitive()
                {
                    return;
                }
                let Some(path) = state.selected.clone() else {
                    return;
                };
                let root = state.root.clone();
                drop(state);
                if let Some(open) = git.on_open.borrow().as_ref() {
                    open(&root, &path);
                }
            }
        });
        for button in [
            &changes,
            &git.history_mode,
            &git.all,
            &git.unstaged,
            &git.staged,
        ] {
            let weak = Rc::downgrade(&git);
            button.connect_toggled(move |button| {
                if button.is_active() {
                    if let Some(git) = weak.upgrade().filter(|g| !g.updating.get()) {
                        git.refresh();
                    }
                }
            });
        }
        let weak = Rc::downgrade(&git);
        refresh.connect_clicked(move |_| {
            if let Some(git) = weak.upgrade() {
                git.refresh();
            }
        });
        let weak = Rc::downgrade(&git);
        git.more.connect_clicked(move |_| {
            if let Some(git) = weak.upgrade() {
                git.more_history();
            }
        });
        let weak = Rc::downgrade(&git);
        list.connect_activate(move |_, position| {
            if let Some(git) = weak.upgrade() {
                git.selection.set_selected(position);
            }
        });
        let weak = Rc::downgrade(&git);
        history_list.connect_activate(move |_, position| {
            if let Some(git) = weak.upgrade() {
                git.history_selection.set_selected(position);
            }
        });
        let weak = Rc::downgrade(&git);
        git.selection
            .connect_selected_item_notify(move |selection| {
                if let Some(git) = weak.upgrade() {
                    if git.updating.get() {
                        return;
                    }
                    if let Some(object) = selection
                        .selected_item()
                        .and_downcast::<glib::BoxedAnyObject>()
                    {
                        git.state.borrow_mut().pending = None;
                        let file = object.borrow::<workspace::ChangedFile>().clone();
                        git.select(&file.path, 1);
                    } else {
                        git.clear_selection();
                    }
                }
            });
        let weak = Rc::downgrade(&git);
        git.history_selection
            .connect_selected_item_notify(move |selection| {
                if let Some(git) = weak.upgrade() {
                    if git.updating.get() {
                        return;
                    }
                    if let Some(object) = selection
                        .selected_item()
                        .and_downcast::<glib::BoxedAnyObject>()
                    {
                        let commit = object.borrow::<workspace::Commit>().hash.clone();
                        git.state.borrow_mut().pending = None;
                        git.read_commit(commit);
                    } else {
                        git.clear_commit();
                    }
                }
            });
        let weak = Rc::downgrade(&git);
        git.stage.connect_clicked(move |_| {
            if let Some(git) = weak.upgrade() {
                let (root, path, stage) = {
                    let state = git.state.borrow();
                    if state.mutation {
                        return;
                    }
                    if !state.diff_ready || state.mode == Mode::History || !git.stage.is_sensitive()
                    {
                        return;
                    }
                    let Some(path) = &state.selected else { return };
                    let Some(diff) = state.diff else {
                        return;
                    };
                    (state.root.clone(), path.clone(), diff == Diff::Working)
                };
                git.state.borrow_mut().mutation = true;
                git.stage.set_sensitive(false);
                git.open_file.set_sensitive(false);
                git.request(Request::Stage { root, path, stage });
            }
        });
        let weak = Rc::downgrade(&git);
        close.connect_clicked(move |_| {
            if let Some(git) = weak.upgrade() {
                git.close();
            }
        });
        let weak = Rc::downgrade(&git);
        *git.source.on_close.borrow_mut() = Some(Box::new(move || {
            if let Some(git) = weak.upgrade() {
                git.close();
            }
        }));
        git
    }
    fn more_history(&self) {
        let mut state = self.state.borrow_mut();
        if state.history_busy || !state.has_more {
            return;
        }
        state.history_busy = true;
        let request = Request::History {
            root: state.root.clone(),
            offset: state.commits.len(),
            previous: state.commits.clone(),
        };
        drop(state);
        self.request(request);
    }
    fn read_commit(&self, commit: String) {
        self.clear_commit();
        let root = {
            let mut state = self.state.borrow_mut();
            state.latest.remove("review-filter");
            state.commit = Some(commit.clone());
            state.root.clone()
        };
        crate::i18n_ui::bind(&self.status, "label", "Reading commit files…");
        self.request(Request::Commit { root, commit });
    }
    fn scope(&self) -> Mode {
        if self.staged.is_active() {
            Mode::Staged
        } else if self.unstaged.is_active() {
            Mode::Unstaged
        } else {
            Mode::All
        }
    }
    pub(crate) fn session_visit(&self) -> Visit {
        let state = self.state.borrow();
        if let Some(visit) = &state.pending {
            return visit.clone();
        }
        let filter = self.filter.text();
        Visit {
            root: state.root.clone(),
            mode: state.mode,
            scope: self.scope(),
            filter: if filter.len() <= 4096 {
                filter.to_string()
            } else {
                String::new()
            },
            loaded: state.commits.len(),
            commit: state.commit.clone(),
            selected: state.selected.clone(),
            split: self.detail.position(),
            history_split: self.body.position(),
            history_scroll: self.history_position.value(),
            file_scroll: self.file_position.value(),
            line: if state.diff_ready {
                self.source.diff_page_line()
            } else {
                state.diff_line
            },
        }
    }
    pub(crate) fn leave_session(&self) {
        if !self.state.borrow().root.is_empty() && !self.state.borrow().mutation {
            self.open("");
        }
    }
    pub fn open(&self, root: &str) {
        self.resume_visit(Visit {
            root: root.into(),
            split: 195,
            history_split: 184,
            ..Default::default()
        });
    }
    pub(crate) fn resume_visit(&self, visit: Visit) {
        if self.state.borrow().mutation {
            self.error("Wait for the Git operation before switching projects");
            return;
        }
        let generation = self.state.borrow().generation;
        *self.state.borrow_mut() = State {
            generation,
            root: visit.root.clone(),
            mode: visit.mode,
            ..State::default()
        };
        self.updating.set(true);
        self.history_position.reset();
        self.file_position.reset();
        if visit.mode == Mode::History {
            self.history_mode.set_active(true)
        } else {
            self.changes.set_active(true)
        }
        match visit.scope {
            Mode::Staged => self.staged.set_active(true),
            Mode::Unstaged => self.unstaged.set_active(true),
            _ => self.all.set_active(true),
        }
        self.branch.set_text("");
        self.history_status.set_text("");
        self.status.set_text("");
        self.detail.set_position(visit.split);
        self.body.set_position(visit.history_split);
        self.filter.set_text(&visit.filter);
        self.updating.set(false);
        self.refresh();
        if visit.mode == Mode::History && !visit.root.is_empty() {
            // History does not carry the branch. Read its current name, but
            // never project status files into the commit list.
            self.request(Request::Status {
                root: visit.root.clone(),
            });
        }
        let mut state = self.state.borrow_mut();
        if !state.latest.is_empty() {
            state.pending = Some(visit);
        }
    }
    fn controls(&self) {
        let state = self.state.borrow();
        let ready = state.diff_ready
            && state.selected.is_some()
            && !state.mutation
            && !state.latest.contains_key("review-filter")
            && state.mode != Mode::History;
        if state.selected.is_some() {
            self.review.set_visible_child_name("diff");
        } else {
            let prompt = match state.mode {
                Mode::History
                    if state.commit.is_none()
                        && self.history.n_items() == 0
                        && !state.commits.is_empty() =>
                {
                    "No commits match this filter"
                }
                Mode::History if state.commit.is_none() => "Select a commit to view changed files",
                Mode::History => "Select a commit file to view its diff",
                _ if state.latest.contains_key("status")
                    || state.latest.contains_key("review-filter") =>
                {
                    "Loading Git…"
                }
                _ if state.files.is_empty() && state.status_loaded => {
                    "The working tree has no uncommitted changes"
                }
                _ if self.files.n_items() == 0 => "No changes match this filter",
                _ => "Select a file to view its diff",
            };
            crate::i18n_ui::bind(&self.prompt, "label", prompt);
            self.review.set_visible_child_name("empty");
        }
        self.stage.set_visible(state.mode != Mode::History);
        self.modes.set_sensitive(!state.mutation);
        self.scopes.set_sensitive(!state.mutation);
        self.scopes.set_visible(state.mode != Mode::History);
        self.status
            .set_xalign(if state.mode == Mode::History { 0. } else { 1. });
        self.open_file.set_visible(state.mode != Mode::History);
        self.stage.set_sensitive(ready && state.diff.is_some());
        self.open_file.set_sensitive(ready);
        self.more
            .set_visible(state.mode == Mode::History && state.has_more);
        self.more.set_sensitive(!state.history_busy);
    }
    fn request(&self, request: Request) {
        let kind = request.kind();
        let (serial, generation) = {
            let mut state = self.state.borrow_mut();
            state.serial = state.serial.wrapping_add(1);
            let serial = state.serial;
            state.latest.insert(kind, serial);
            (serial, state.generation)
        };
        if self
            .sender
            .try_send(Command::Workspace {
                panel: 2,
                generation,
                serial,
                request,
            })
            .is_err()
        {
            let mut state = self.state.borrow_mut();
            state.latest.remove(kind);
            state.pending = None;
            if kind == "stage" {
                state.mutation = false;
            }
            if kind == "history" {
                state.history_busy = false;
            }
            drop(state);
            self.error("The workspace is busy; try again");
        }
        self.controls();
    }
    fn refresh(&self) {
        if self.state.borrow().mutation {
            return;
        }
        let mode = if self.history_mode.is_active() {
            Mode::History
        } else {
            self.scope()
        };
        let clear_filter = {
            let state = self.state.borrow();
            state.mode != mode && (state.mode == Mode::History || mode == Mode::History)
        };
        self.updating.set(true);
        if clear_filter {
            self.detail
                .set_position(if mode == Mode::History { 114 } else { 195 });
            self.filter.set_text("");
        }
        self.files.remove_all();
        self.history.remove_all();
        self.updating.set(false);
        let root = {
            let mut state = self.state.borrow_mut();
            state.generation = state.generation.wrapping_add(1);
            state.latest.clear();
            state.pending = None;
            state.mode = mode;
            state.status_loaded = false;
            state.diff = None;
            state.selected = None;
            state.commit = None;
            state.diff_ready = false;
            state.files = Arc::from([]);
            state.commits = Arc::from([]);
            state.truncated = false;
            state.has_more = false;
            state.history_busy = mode == Mode::History;
            state.pages = 0;
            state.root.clone()
        };
        self.source.clear();
        self.controls();
        self.history_panel.set_visible(mode == Mode::History);
        crate::i18n_ui::bind(
            &self.filter,
            "placeholder-text",
            if mode == Mode::History {
                "Filter loaded commits"
            } else {
                "Filter files"
            },
        );
        crate::i18n_ui::accessible_label(
            &self.filter,
            if mode == Mode::History {
                "Filter loaded commits"
            } else {
                "Filter files"
            },
        );
        self.stage_caption(None);
        if root.is_empty() {
            return;
        }
        crate::i18n_ui::bind(&self.status, "label", "Loading Git…");
        self.request(if mode == Mode::History {
            Request::History {
                root,
                offset: 0,
                previous: Arc::from([]),
            }
        } else {
            Request::Status { root }
        });
    }
    fn stage_caption(&self, diff: Option<Diff>) {
        let index = diff == Some(Diff::Index)
            || (diff.is_none() && self.state.borrow().mode == Mode::Staged);
        crate::i18n_ui::bind(
            &self.stage,
            "label",
            if index { "Unstage file" } else { "Stage file" },
        );
    }
    fn clear_selection(&self) {
        let mut state = self.state.borrow_mut();
        state.selected = None;
        state.diff = None;
        state.diff_ready = false;
        state.latest.remove("diff");
        drop(state);
        self.stage_caption(None);
        self.source.clear();
        self.controls();
    }
    fn clear_commit(&self) {
        let mut state = self.state.borrow_mut();
        state.commit = None;
        state.files = Arc::from([]);
        state.truncated = false;
        state.latest.remove("commit");
        drop(state);
        self.updating.set(true);
        self.files.remove_all();
        self.updating.set(false);
        self.clear_selection();
    }
    fn project(&self) {
        let state = self.state.borrow();
        if state.latest.contains_key("commit")
            || state.history_busy
            || (state.mode != Mode::History && state.latest.contains_key("status"))
        {
            return;
        }
        if state.root.is_empty() {
            return;
        }
        let request = Request::ReviewFilter {
            files: state.files.clone(),
            commits: state.commits.clone(),
            mode: state.mode,
            query: self.filter.text().to_string(),
        };
        drop(state);
        self.request(request);
    }
    fn apply_rows(&self, rows: crate::git_review::Rows) {
        let lost_commit = {
            let state = self.state.borrow();
            state.mode == Mode::History
                && state.commit.as_ref().is_some_and(|hash| {
                    !rows
                        .commits
                        .iter()
                        .any(|index| state.commits.get(*index).is_some_and(|c| &c.hash == hash))
                })
        };
        if lost_commit {
            self.clear_commit();
        }
        let state = self.state.borrow();
        let files = rows
            .files
            .iter()
            .filter_map(|index| state.files.get(*index))
            .collect::<Vec<_>>();
        let commits = rows
            .commits
            .iter()
            .filter_map(|index| state.commits.get(*index))
            .collect::<Vec<_>>();
        let selected = state
            .selected
            .as_ref()
            .and_then(|path| files.iter().position(|file| &file.path == path));
        let commit = state
            .commit
            .as_ref()
            .and_then(|hash| commits.iter().position(|commit| &commit.hash == hash));
        self.updating.set(true);
        crate::list_store::reconcile(&self.files, &files);
        crate::list_store::reconcile(&self.history, &commits);
        self.selection
            .set_selected(selected.map_or(gtk::INVALID_LIST_POSITION, |position| position as u32));
        self.history_selection
            .set_selected(commit.map_or(gtk::INVALID_LIST_POSITION, |position| position as u32));
        self.updating.set(false);
        if state.mode == Mode::History {
            crate::i18n_ui::bind_format(
                &self.history_status,
                "label",
                "{shown} of {total} loaded commits",
                &[
                    ("shown", &commits.len().to_string()),
                    ("total", &state.commits.len().to_string()),
                ],
            );
            if state.commit.is_some() {
                crate::i18n_ui::bind_format(
                    &self.status,
                    "label",
                    if state.truncated {
                        "{count} commit files · Truncated"
                    } else if files.len() == 1 {
                        "1 commit file"
                    } else {
                        "{count} commit files"
                    },
                    &[("count", &files.len().to_string())],
                );
            } else {
                crate::i18n_ui::bind(
                    &self.status,
                    "label",
                    "Select a commit to view changed files",
                );
            }
        } else {
            crate::i18n_ui::bind_format(
                &self.status,
                "label",
                if state.truncated {
                    "{shown} of {total} changed files · Truncated"
                } else {
                    "{shown} of {total} changed files"
                },
                &[
                    ("shown", &files.len().to_string()),
                    ("total", &rows.total_files.to_string()),
                ],
            );
        }
        drop(state);
        if selected.is_none() {
            self.clear_selection();
        }
        self.restore_rows();
        self.controls();
    }
    fn restore_rows(&self) {
        let mut state = self.state.borrow_mut();
        let Some(visit) = state.pending.take() else {
            return;
        };
        if visit.filter != self.filter.text().as_str() {
            return;
        }
        if state.mode == Mode::History && state.commit.is_none() {
            self.history_position.restore(visit.history_scroll);
            let Some(hash) = visit.commit.clone() else {
                return;
            };
            let position = (0..self.history.n_items()).find(|i| {
                self.history
                    .item(*i)
                    .and_downcast::<glib::BoxedAnyObject>()
                    .is_some_and(|obj| obj.borrow::<workspace::Commit>().hash == hash)
            });
            let Some(position) = position else { return };

            state.pending = Some(visit);
            drop(state);
            self.updating.set(true);
            self.history_selection.set_selected(position);
            self.updating.set(false);
            self.read_commit(hash);
            return;
        }
        self.file_position.restore(visit.file_scroll);
        let Some(path) = visit.selected.clone() else {
            return;
        };
        let position = (0..self.files.n_items()).find(|i| {
            self.files
                .item(*i)
                .and_downcast::<glib::BoxedAnyObject>()
                .is_some_and(|obj| obj.borrow::<workspace::ChangedFile>().path == path)
        });
        let Some(position) = position else { return };
        drop(state);
        self.updating.set(true);
        self.selection.set_selected(position);
        self.updating.set(false);
        self.select(&path, visit.line);
    }
    fn select(&self, path: &str, line: usize) {
        let (root, commit, diff) = {
            let mut state = self.state.borrow_mut();
            let Some(file) = state.files.iter().find(|file| file.path == path) else {
                return;
            };
            let diff = state.mode.diff(file);
            if diff.is_none() && (state.mode != Mode::History || state.commit.is_none()) {
                return;
            }
            state.selected = Some(path.into());
            state.diff_line = line;
            state.diff_ready = false;
            state.diff = diff;
            (state.root.clone(), state.commit.clone(), diff)
        };
        self.source.clear();
        self.stage_caption(diff);
        self.controls();
        self.request(Request::Diff {
            root,
            path: path.into(),
            scope: if diff == Some(Diff::Working) {
                "unstaged"
            } else {
                "staged"
            }
            .into(),
            commit,
        });
    }
    pub fn event(&self, response: Response) {
        let state = self.state.borrow();
        if response.generation != state.generation
            || state.latest.get(response.kind) != Some(&response.serial)
        {
            return;
        }
        drop(state);
        self.state.borrow_mut().latest.remove(response.kind);
        match response.result {
            Ok(Reply::Status(status)) => {
                crate::i18n_ui::literal(&self.branch, "label", &status.branch);
                let mut state = self.state.borrow_mut();
                if state.mode == Mode::History {
                    return;
                }
                state.status_loaded = true;
                state.files = status.files.into();
                state.truncated = status.truncated;
                drop(state);
                self.project();
            }
            Ok(Reply::History(history)) => {
                let mut state = self.state.borrow_mut();
                state.pages += 1;
                let more = state.pending.as_ref().is_some_and(|visit| {
                    visit.load_more(
                        state.commits.len(),
                        history.commits.len(),
                        history.has_more,
                        state.pages,
                    )
                });
                state.commits = history.commits;
                state.has_more = history.has_more;
                state.history_busy = false;
                drop(state);
                if more {
                    self.more_history();
                } else {
                    self.project();
                }
            }
            Ok(Reply::Commit(files, truncated)) => {
                let mut state = self.state.borrow_mut();
                state.files = files.into();
                state.truncated = truncated;
                drop(state);
                self.project();
            }
            Ok(Reply::ReviewRows(rows)) => self.apply_rows(rows),
            Ok(Reply::Text(text)) => {
                if self.state.borrow().selected.as_deref() == Some(text.path.as_str()) {
                    let line = self.state.borrow().diff_line;
                    self.source.set_diff_page(text, line);
                    self.state.borrow_mut().diff_ready = true;
                }
            }
            Ok(Reply::Staged) => {
                self.state.borrow_mut().mutation = false;
                self.refresh();
            }
            Err(error) => {
                let mut state = self.state.borrow_mut();
                if response.kind == "status" && state.mode == Mode::History {
                    drop(state);
                    self.error(&error);
                    return;
                }
                state.pending = None;
                if response.kind == "stage" {
                    state.mutation = false;
                }
                if response.kind == "history" {
                    state.history_busy = false;
                }
                drop(state);
                self.error(&error);
            }
            _ => {}
        }
        self.controls();
    }
    fn error(&self, error: &str) {
        crate::i18n_ui::literal(&self.status, "label", error);
        self.toast.add_toast(adw::Toast::new(error));
    }
    pub fn allow_window_close(&self) -> bool {
        if self.state.borrow().mutation {
            self.error("Wait for the Git operation before closing");
            false
        } else {
            true
        }
    }
    fn close(&self) {
        if let Some(callback) = self.on_close.borrow().as_ref() {
            callback();
        }
    }
}

#[cfg(test)]
mod visit_tests {
    use super::*;
    #[test]
    fn automatic_paging_stops_on_no_progress_end_or_budget() {
        let visit = Visit {
            mode: Mode::History,
            loaded: 103,
            ..Visit::default()
        };
        assert!(visit.load_more(0, 100, true, 1));
        assert!(!visit.load_more(100, 103, true, 2));
        assert!(!visit.load_more(100, 100, true, 2));
        assert!(!visit.load_more(0, 50, false, 1));
        assert!(!visit.load_more(98, 99, true, 5));
        assert!(!Visit {
            mode: Mode::Staged,
            ..visit
        }
        .load_more(0, 100, true, 1));
    }
}
