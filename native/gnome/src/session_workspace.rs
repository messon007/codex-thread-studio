//! Session changes reuse the same workspace and viewers. Only small reopen
//! descriptors survive a switch. Never retain GTK documents or reader leases.
use super::*;
use crate::chat_visibility::ReadingPoint;
use crate::workspace_navigation::Pane;

enum View {
    Document((crate::reader::Visit, Vec<crate::reader::Visit>)),
    Source(crate::source_reload::Target, crate::source_reload::Context),
    Image(Box<crate::images_ui::Visit>),
    Pdf(Box<crate::pdf_ui::Visit>),
    Table(Box<crate::tables_ui::Visit>),
    Epub(Box<crate::epub_ui::Visit>),
    Files(crate::files_ui::TreeLocation),
    Git(Box<crate::git_ui::Visit>),
    Terminal,
    Browser,
    Favorites(crate::favorites_ui::Visit),
    Comments,
    Map,
    Resources,
}

pub(super) struct Memory {
    entries: lru::LruCache<String, Vec<View>>,
    follow: Option<Pane>,
    positions: lru::LruCache<String, ReadingPoint>,
}

impl Default for Memory {
    fn default() -> Self {
        Self {
            entries: lru::LruCache::new(128.try_into().unwrap()),
            follow: None,
            positions: lru::LruCache::new(128.try_into().unwrap()),
        }
    }
}

impl Memory {
    pub(super) fn forget(&mut self, key: &str) {
        self.entries.pop(key);
        self.positions.pop(key);
        self.follow = None;
    }
    fn remember(&mut self, key: String, path: Vec<View>) {
        self.follow = match path.last() {
            Some(View::Map) => Some(Pane::Map),
            Some(View::Resources) => Some(Pane::Resources),
            _ => None,
        };
        // An empty path records an explicit dismissal. In particular it
        // suppresses automatic Map/Resources follow on the next return.
        self.entries.put(key, path);
    }
    fn take(&mut self, key: &str) -> Vec<View> {
        let follow = self.follow.take();
        self.entries.pop(key).unwrap_or_else(|| match follow {
            Some(Pane::Map) => vec![View::Map],
            Some(Pane::Resources) => vec![View::Resources],
            _ => Vec::new(),
        })
    }
}

impl Ui {
    pub(super) fn workspace_owner(&self) -> Option<String> {
        let state = self.state.borrow();
        let id = state
            .selected
            .as_ref()
            .map(|t| &t.id)
            .or(state.reconnecting.as_ref())?;
        Some(format!("{}:{id}", state.backend))
    }

    pub(super) fn can_leave_workspace(&self) -> bool {
        let blocked = if self.reader.has_unsaved_work() {
            Some("document")
        } else if self.source.has_unsaved_work() {
            Some("source")
        } else if self.favorites.borrow().as_ref().is_some_and(|f| f.busy()) {
            Some("favorites")
        } else if self
            .annotations
            .borrow()
            .as_ref()
            .is_some_and(|a| !a.panel.can_close())
        {
            Some("comments")
        } else {
            None
        };
        if let Some(name) = blocked {
            if !self.tools.is_visible() || self.tools.visible_child_name().as_deref() != Some(name)
            {
                self.present_viewer(name);
            }
            self.transient_notice("Save or discard changes before switching sessions");
            self.render_sessions();
            return false;
        }
        if !self.tables.can_suspend() {
            self.present_viewer("table");
            self.transient_notice("SQL drafts exceed 256 KiB. Shorten them or close the table before switching sessions.");
            self.render_sessions();
            return false;
        }
        if !self.git.allow_window_close() {
            self.render_sessions();
            return false;
        }
        true
    }

    fn session_view(&self, pane: Pane) -> Option<View> {
        Some(match pane {
            Pane::Document => View::Document(self.reader.session_visit()?),
            Pane::Source => {
                let (target, context) = self.source.session_visit()?;
                View::Source(target, context)
            }
            Pane::Pdf => View::Pdf(self.pdf.session_visit()),
            Pane::Image => View::Image(Box::new(self.image_viewer.session_visit()?)),
            Pane::Table => View::Table(self.tables.session_visit()?),
            Pane::Epub => View::Epub(self.epub.session_visit()),
            Pane::Files => View::Files(self.files.session_location()),
            Pane::Git => View::Git(Box::new(self.git.session_visit())),
            Pane::Terminal => View::Terminal,
            Pane::Browser => View::Browser,
            Pane::Favorites => View::Favorites(self.favorites.borrow().as_ref()?.visit()),
            Pane::Comments => View::Comments,
            Pane::Resources => View::Resources,
            Pane::Map => View::Map,
        })
    }

    // The logical point survives message cache eviction. No model, widget or
    // message text is retained. Historical pages and Router have their own
    // navigation and must not supply an anchor for the live transcript.
    fn remember_chat_position(&self, key: &str) {
        if self.history_pages.active()
            || self.router_selected()
            || !self.transcript_view.is_mapped()
        {
            return;
        }
        if self.transcript_navigation.returning() || self.transcript.n_items() == 0 {
            return;
        }
        let mut memory = self.session_workspaces.borrow_mut();
        if self.turn_navigation.follow_on_return() {
            memory.positions.pop(key);
        } else if let Some(point) = self
            .chat_visibility
            .reading_point(self.transcript_scroll.upcast_ref())
        {
            if point.turn.len() + point.item.len() <= 8192 && !point.item.is_empty() {
                memory.positions.put(key.to_owned(), point);
            }
        }
    }

    pub(super) fn prepare_chat_return(&self) {
        if let Some(key) = self.composer_key() {
            let point = self
                .session_workspaces
                .borrow_mut()
                .positions
                .get(&key)
                .cloned();
            self.transcript_navigation.prepare_return(point);
        }
    }

    pub(super) fn restore_chat_position(&self, first: bool) -> bool {
        let navigation = &self.transcript_navigation;
        let Some(point) = navigation.take_return() else {
            return false;
        };
        let refreshed = self.state.borrow().history_verified;
        if !first && !refreshed {
            navigation.prepare_return(Some(point));
            return true;
        }
        let Some(position) = point.position(&self.transcript) else {
            if !refreshed {
                navigation.prepare_return(Some(point));
                return true;
            }
            // The source row was removed or is outside the current history.
            if let Some(key) = self.composer_key() {
                self.session_workspaces.borrow_mut().positions.pop(&key);
            }
            navigation.defer_edge(&self.transcript_view, &self.transcript_scroll, true);
            return true;
        };
        let visibility = Rc::downgrade(&self.chat_visibility);
        let pending = (!refreshed).then(|| point.clone());
        navigation.jump_at(
            &self.transcript_view,
            &self.transcript_scroll,
            position,
            point.y,
            move || visibility.upgrade()?.at_point(&point),
        );
        navigation.prepare_return(pending);
        true
    }

    pub(super) fn leave_workspace(&self) {
        let Some(key) = self.workspace_owner() else {
            return;
        };
        self.remember_chat_position(&key);
        let mut path = Vec::new();
        if self.current_tool().is_some() {
            for pane in self.tool_navigation.borrow().path() {
                if let Some(view) = self.session_view(*pane) {
                    path.push(view);
                }
            }
        }
        self.session_workspaces.borrow_mut().remember(key, path);
        self.hide_tools();
        // Invalidate requests before the next session can attach comments,
        // use the global Open shortcut or navigate back into this viewer.
        self.reader.leave_session();
        if self.source.has_document() {
            self.source.clear();
        }
        if self.pdf.has_document() {
            self.pdf.close();
        }
        if self.tables.has_document() {
            self.tables.close();
        }
        if self.image_viewer.has_document() {
            self.image_viewer.close();
        }
        if self.epub.has_document() {
            self.epub.close();
        }
        let comments = self.annotations.borrow().clone();
        if let Some(panel) = comments.filter(|p| p.panel.can_close()) {
            panel.panel.force_close();
        }
        let favorites = self.favorites.borrow().clone();
        if let Some(panel) = favorites.filter(|p| !p.busy()) {
            panel.panel.force_close();
        }
        self.git.leave_session();
        self.files.leave_session();
    }

    pub(super) fn restore_workspace(self: &Rc<Self>) {
        let Some(key) = self.workspace_owner() else {
            return;
        };
        let path = self.session_workspaces.borrow_mut().take(&key);
        // The user may have explicitly opened a file during backend discovery.
        if self.current_tool().is_some() {
            return;
        }
        for view in path {
            match view {
                View::Document(visit) => self.reader.resume_visit(visit),
                View::Source(target, context) => self.source.resume_visit(target, context),
                View::Image(visit) => self.image_viewer.resume_visit(*visit),
                View::Pdf(visit) => self.pdf.reopen(visit),
                View::Table(visit) => self.tables.resume_visit(visit),
                View::Epub(visit) => self.epub.resume_visit(visit),
                View::Files(location) => {
                    self.files.resume_session(location);
                    self.show_tool("files");
                }
                View::Git(visit) => {
                    self.git.resume_visit(*visit);
                    self.show_tool("git");
                }
                View::Terminal => {
                    if self.terminal.restore(&key) {
                        self.show_tool("terminal");
                    }
                }
                View::Browser => self.open_browser(),
                View::Favorites(visit) => {
                    if visit.session.is_none() || self.favorite_session() == visit.session {
                        self.library_for(visit);
                    }
                }
                View::Comments => self.open_annotations(),
                View::Map => self.open_session_map(),
                View::Resources => self.show_tool("resources"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reading_points_stay_scoped_and_expire_without_removing_workspace_history() {
        let mut memory = Memory::default();
        let point = ReadingPoint {
            turn: "turn".into(),
            item: "message".into(),
            part: crate::chat_ui::Part::Block(2),
            y: -19.0,
        };
        memory.positions.put("codex:a".into(), point.clone());
        memory.remember("codex:a".into(), vec![View::Browser]);
        assert!(memory.positions.get("opencode:a").is_none());
        for i in 0..128 {
            memory.positions.put(format!("opencode:{i}"), point.clone());
        }
        assert!(memory.positions.get("codex:a").is_none());
        assert!(matches!(memory.take("codex:a").as_slice(), [View::Browser]));
        memory.forget("opencode:127");
        assert!(memory.positions.get("opencode:127").is_none());
    }
    #[test]
    fn same_id_different_backend_and_explicit_close() {
        let mut m = Memory::default();
        m.remember(
            "codex:a".into(),
            vec![View::Files(Default::default()), View::Pdf(Box::default())],
        );
        assert!(m.take("opencode:a").is_empty());
        m.remember("opencode:a".into(), vec![View::Resources]);
        assert!(matches!(
            m.take("codex:a").as_slice(),
            [View::Files(_), View::Pdf(_)]
        ));
        m.remember("codex:a".into(), vec![]);
        assert!(matches!(m.take("opencode:a").as_slice(), [View::Resources]));
        m.remember("opencode:a".into(), vec![View::Map]);
        assert!(m.take("codex:a").is_empty());
        m.forget("opencode:a");
        assert!(m.take("opencode:a").is_empty());
    }
    #[test]
    fn bounded_and_live_panels_can_follow_to_unvisited_sessions() {
        let mut m = Memory::default();
        for i in 0..256 {
            m.remember(i.to_string(), vec![View::Browser]);
        }
        assert_eq!(m.entries.len(), 128);
        assert!(m.take("0").is_empty());
        m.remember("source".into(), vec![View::Map]);
        assert!(matches!(m.take("new").as_slice(), [View::Map]));
        assert!(m.take("other").is_empty());
    }
}
