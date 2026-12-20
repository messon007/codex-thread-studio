//! The foreground still owns the conversation and the provider-specific tools.
//! Other connections request only catalog pages. No background row is resumed.
use super::*;
#[derive(Default)]
pub(super) struct Catalog {
    pub rows: Vec<Thread>,
    pub pages: crate::session_list::Pagination,
    pub(super) pending: Option<u64>,
}
#[derive(PartialEq)]
pub(super) struct Entry {
    pub archived: bool,
    pub thread: Thread,
    pub backend: String,
    pub badge: String,
    pub name: String,
    pub router: bool,
}
impl State {
    pub(super) fn catalog_rows(&self) -> Vec<crate::session_list::Row> {
        let mut result = Vec::new();
        for backend in &self.backends {
            if self.archived && backend.kind == "opencode" {
                continue;
            }
            let threads = if self.backend == backend.id {
                &self.threads
            } else if let Some(other) = self.other_catalogs.get(&backend.id) {
                &other.rows
            } else {
                continue;
            };
            for thread in threads {
                let key = format!("{}:{}", backend.id, thread.id);
                result.push(crate::session_list::Row {
                    backend: backend.id.clone(),
                    thread: thread.clone(),
                    loaded: self.loaded_sessions.contains(&key),
                    status: self
                        .activity
                        .get(&key)
                        .map(|a| crate::session_list::Status {
                            active: a.active,
                            attention: a.attention,
                            stale: a.stale,
                        }),
                });
            }
        }
        result
    }
    pub(super) fn rotate_catalog(&mut self, next: &str) {
        if self.backend == next {
            return;
        }
        let old = std::mem::take(&mut self.threads);
        let pages = std::mem::take(&mut self.pages);
        if !self.backend.is_empty() {
            self.other_catalogs.insert(
                self.backend.clone(),
                Catalog {
                    rows: old,
                    pages,
                    pending: None,
                },
            );
        }
        let catalog = self.other_catalogs.remove(next).unwrap_or_default();
        self.threads = catalog.rows;
        self.pages = catalog.pages;
        self.catalog_generation += 1;
        self.catalog_loading = false;
    }
}
impl Ui {
    // Built-in services supply the initial mixed catalog. A configured
    // command runs only after the user selects it or restores its session.
    pub(super) fn populate_provider_menu(self: &Rc<Self>) {
        let container = &self.scope.providers;
        while let Some(child) = container.first_child() {
            container.remove(&child);
        }
        for provider in self
            .state
            .borrow()
            .backends
            .iter()
            .filter(|b| !matches!(b.id.as_str(), "codex" | "opencode"))
        {
            if container.first_child().is_none() {
                container.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            }
            let button = gtk::Button::builder().css_classes(["flat"]).build();
            let label = gtk::Label::builder()
                .xalign(0.)
                .max_width_chars(28)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build();
            crate::i18n_ui::bind_format(
                &label,
                "label",
                "Connect {backend}",
                &[("backend", &provider.name)],
            );
            button.set_tooltip_text(Some(&provider.name));
            button.set_widget_name(&format!("connect:{}", provider.id));
            button.set_child(Some(&label));
            let weak = Rc::downgrade(self);
            let provider = provider.clone();
            button.connect_clicked(move |button| {
                let Some(ui) = weak.upgrade() else { return };
                ui.scope.menu.popdown();
                if ui.gateway_stopped.get() {
                    return;
                }
                if ui.state.borrow().backend_ready.contains(&provider.id) {
                    if ui.state.borrow().backend == provider.id {
                        ui.catalog(false);
                    } else {
                        ui.other_page(&provider.id, false);
                    }
                } else if ui.state.borrow().backend == provider.id {
                    ui.reconnect();
                } else {
                    button.set_sensitive(false);
                    ui.connect_catalog(provider.clone());
                }
            });
            container.append(&button);
        }
    }
    pub(super) fn provider_available(&self, id: &str, connected: bool) {
        let mut child = self.scope.providers.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            if widget.widget_name() == format!("connect:{id}") {
                widget.set_sensitive(true);
                if let Some(label) = widget.first_child().and_downcast::<gtk::Label>() {
                    let name = widget.tooltip_text().unwrap_or_default();
                    crate::i18n_ui::bind_format(
                        &label,
                        "label",
                        if connected {
                            "Refresh {backend}"
                        } else {
                            "Connect {backend}"
                        },
                        &[("backend", &name)],
                    );
                }
            }
        }
    }
    pub(super) fn start_other_catalogs(&self) {
        let backends = {
            let s = self.state.borrow();
            s.backends
                .iter()
                .filter(|b| {
                    matches!(b.id.as_str(), "codex" | "opencode")
                        && b.id != s.backend
                        && !s.backend_generations.contains_key(&b.id)
                })
                .cloned()
                .collect::<Vec<_>>()
        };
        for backend in backends {
            self.connect_catalog(backend);
        }
    }
    fn connect_catalog(&self, backend: Backend) {
        let generation = {
            let mut s = self.state.borrow_mut();
            s.connection_sequence += 1;
            let generation = s.connection_sequence;
            s.backend_generations.insert(backend.id.clone(), generation);
            generation
        };
        self.begin_backend_connection(&backend.id, generation, None);
        let id = backend.id.clone();
        if !self.command(Command::Connect {
            backend,
            generation,
        }) {
            self.provider_available(&id, false);
        }
    }
    pub(super) fn other_page(&self, backend: &str, append: bool) {
        let (generation, id, params) = {
            let mut s = self.state.borrow_mut();
            if s.backend == backend
                || !s.backend_ready.contains(backend)
                || (s.archived
                    && s.backends
                        .iter()
                        .any(|b| b.id == backend && b.kind == "opencode"))
            {
                return;
            }
            let Some(&generation) = s.backend_generations.get(backend) else {
                return;
            };
            let mut params = json!({"limit":100,"sortKey":"updated_at","archived":s.archived});
            let catalog = s.other_catalogs.entry(backend.into()).or_default();
            if catalog.pending.is_some() {
                return;
            }
            if append {
                let Some(cursor) = &catalog.pages.next else {
                    return;
                };
                params["cursor"] = cursor.clone().into();
            }
            s.sequence += 1;
            let id = s.sequence;
            s.other_catalogs.get_mut(backend).unwrap().pending = Some(id);
            (generation, id, params)
        };
        if self.command(Command::Rpc {
            backend: backend.into(),
            generation,
            id,
            method: "thread/list".into(),
            params,
            images: vec![],
            root: None,
        }) {
            self.state.borrow_mut().pending.insert(
                id,
                PendingRequest {
                    backend: backend.into(),
                    generation,
                    action: Pending::OtherPage { append, id },
                },
            );
        } else if let Some(c) = self.state.borrow_mut().other_catalogs.get_mut(backend) {
            c.pending = None;
        }
    }
    pub(super) fn other_result(
        self: &Rc<Self>,
        backend: &str,
        id: u64,
        append: bool,
        payload: &Value,
        prepared: protocol::Prepared,
    ) {
        let mut s = self.state.borrow_mut();
        if s.backend == backend {
            return;
        }
        let Some(c) = s
            .other_catalogs
            .get_mut(backend)
            .filter(|c| c.pending == Some(id))
        else {
            return;
        };
        c.pending = None;
        let result = prepared.catalog.unwrap_or_else(|| {
            Err(payload
                .pointer("/error/message")
                .and_then(Value::as_str)
                .unwrap_or("Invalid session catalog response")
                .to_string())
        });
        match result {
            Ok(page) => {
                c.pages.merge(&mut c.rows, page, append);
                let stopped = c.pages.stopped;
                let archived = s.archived;
                s.archive_errors.remove(backend);
                drop(s);
                self.return_from_archives(backend);
                if let Some(message) = stopped.filter(|_| !archived) {
                    self.notice(message);
                }
            }
            Err(error) => {
                if s.archived {
                    s.archive_errors.insert(backend.into(), error);
                    drop(s);
                    self.render_sessions();
                    return;
                } else if s
                    .before_archives
                    .as_ref()
                    .is_some_and(|(id, _)| id == backend)
                {
                    s.before_archives = None;
                }
                drop(s);
                self.toast_error(&format!("{backend} · {error}"));
            }
        }
        self.render_sessions();
    }
    // Both the active and background catalogs can finish first. Consume
    // this visit only on the original backend's fresh result, never on an
    // archive response or a stale page. choose_entry rechecks visibility.
    pub(super) fn return_from_archives(self: &Rc<Self>, backend: &str) {
        let target = {
            let mut state = self.state.borrow_mut();
            if state.archived
                || !state
                    .before_archives
                    .as_ref()
                    .is_some_and(|(id, _)| id == backend)
            {
                return;
            }
            if state.selected.is_some() || state.restore_selection.is_some() {
                state.before_archives = None;
                return;
            }
            let (_, id) = state.before_archives.as_ref().unwrap();
            let current = backend == state.backend;
            let (rows, cursor) = if current {
                (&state.threads, &state.pages.next)
            } else if let Some(page) = state.other_catalogs.get(backend) {
                (&page.rows, &page.pages.next)
            } else {
                return;
            };
            let target = rows.iter().find(|thread| thread.id == *id).cloned();
            // Pagination checks the provider's cursor history and page budget.
            if target.is_none() && cursor.is_some() {
                drop(state);
                if current {
                    self.catalog_current(true);
                } else {
                    self.other_page(backend, true);
                }
                return;
            }
            state.before_archives = None;
            target
        };
        if let Some(thread) = target {
            self.choose_entry(backend, thread);
            self.render_sessions();
        }
    }
    pub(super) fn choose_entry(self: &Rc<Self>, backend: &str, thread: Thread) {
        let target = {
            let s = self.state.borrow();
            if s.session_mutation
                || !s
                    .visibility
                    .as_ref()
                    .is_some_and(|f| !f.hidden(&thread.cwd))
            {
                return;
            }
            s.backends.iter().find(|b| b.id == backend).cloned()
        };
        let Some(target) = target else {
            return;
        };
        if self.state.borrow().backend == backend {
            self.select(thread);
        } else {
            self.connect_backend_to(target, false, Some(thread));
        }
    }
    pub(super) fn switch_backend(self: &Rc<Self>, backend: Backend) {
        self.connect_backend(backend, false);
    }

    #[cfg(debug_assertions)]
    pub(super) fn switch_registered(self: &Rc<Self>, index: usize) {
        let backend = self.state.borrow().backends.get(index).cloned();
        if let Some(backend) = backend {
            self.connect_backend(backend, false);
        }
    }
}

pub(super) fn badge() -> gtk::Label {
    gtk::Label::builder()
        .css_classes(["studio-backend", "caption"])
        .valign(gtk::Align::Center)
        .build()
}
pub(super) fn factory() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, object| {
        let item = object.downcast_ref::<gtk::ListItem>().unwrap();
        let row = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(6)
            .margin_top(6)
            .margin_bottom(6)
            .margin_start(6)
            .margin_end(6)
            .build();
        row.add_css_class("studio-session-row");
        let activity = gtk::Image::builder()
            .pixel_size(12)
            .valign(gtk::Align::Start)
            .margin_top(3)
            .build();
        let labels = gtk::Box::new(gtk::Orientation::Vertical, 3);
        let title = gtk::Label::builder()
            .xalign(0.)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        title.add_css_class("studio-session-title");
        let path = gtk::Label::builder()
            .xalign(0.)
            .ellipsize(gtk::pango::EllipsizeMode::Middle)
            .build();
        path.add_css_class("caption");
        path.add_css_class("dim-label");
        labels.append(&title);
        labels.append(&path);
        let date = gtk::Label::builder()
            .xalign(0.)
            .visible(false)
            .css_classes(["caption", "dim-label"])
            .build();
        labels.append(&date);
        let pin = gtk::Image::from_icon_name("view-pin-symbolic");
        pin.set_pixel_size(12);
        pin.add_css_class("dim-label");
        crate::i18n_ui::bind(&pin, "tooltip-text", "Pinned");
        let router = gtk::Label::new(Some("RT"));
        router.add_css_class("caption");
        router.add_css_class("accent");
        crate::i18n_ui::bind(&router, "tooltip-text", "Thread Router");
        row.append(&activity);
        let archive = crate::studio_icons::glyph("archive");
        archive.set_valign(gtk::Align::Start);
        archive.set_margin_top(2);
        archive.add_css_class("dim-label");
        crate::i18n_ui::accessible_label(&archive, "Archived");
        row.append(&archive);
        row.append(&labels);
        row.append(&pin);
        row.append(&router);
        row.append(&badge());
        item.set_child(Some(&row));
    });
    factory.connect_bind(|_, object| {
        let item = object.downcast_ref::<gtk::ListItem>().unwrap();
        let data = item.item().and_downcast::<glib::BoxedAnyObject>().unwrap();
        let entry = data.borrow::<Entry>();
        let t = &entry.thread;
        let row = item.child().unwrap();
        let activity = row.first_child().and_downcast::<gtk::Image>().unwrap();
        let archive = activity.next_sibling().unwrap();
        archive.set_visible(entry.archived);
        activity.set_visible(!entry.archived);
        let labels = archive.next_sibling().unwrap();
        let title = labels.first_child().and_downcast::<gtk::Label>().unwrap();
        let path = title.next_sibling().and_downcast::<gtk::Label>().unwrap();
        let date = path.next_sibling().and_downcast::<gtk::Label>().unwrap();
        let stamp = (entry.archived && t.updated_ms > 0)
            .then(|| {
                glib::DateTime::from_unix_local((t.updated_ms / 1000) as i64)
                    .ok()?
                    .format("%x")
                    .ok()
            })
            .flatten();
        date.set_visible(stamp.is_some());
        if let Some(stamp) = stamp {
            crate::i18n_ui::bind_format(&date, "label", "Archived {date}", &[("date", &stamp)]);
        }
        let pin = labels.next_sibling().unwrap();
        let router = pin.next_sibling().unwrap();
        let badge = router.next_sibling().and_downcast::<gtk::Label>().unwrap();
        crate::i18n_ui::literal(&title, "label", &t.title);
        crate::i18n_ui::literal(&path, "label", &t.cwd);
        labels.set_tooltip_text(Some(&format!("{}\n{}", t.title, t.cwd)));
        pin.set_visible(t.pinned);
        router.set_visible(!entry.archived && entry.router);
        crate::i18n_ui::literal(&badge, "label", &entry.badge);
        badge.set_tooltip_text(Some(&entry.name));
        let (icon, label, class) = match t.activity.as_str() {
            "attention" => ("mail-unread-symbolic", "Unread activity", "accent"),
            "active" => ("media-playback-start-symbolic", "Working", "success"),
            "unknown" => ("dialog-question-symbolic", "Unknown", "dim-label"),
            _ if entry.thread.activity == "idle" || !entry.thread.activity.is_empty() => {
                ("media-record-symbolic", "Idle", "success")
            }
            _ => ("media-record-symbolic", "Idle", "dim-label"),
        };
        activity.set_css_classes(&[class]);
        activity.set_icon_name(Some(icon));
        activity.set_pixel_size(if icon == "media-record-symbolic" {
            9
        } else {
            12
        });
        activity.set_width_request(12);
        crate::i18n_ui::bind(&activity, "tooltip-text", label);
        crate::i18n_ui::accessible_label(&activity, label);
    });
    factory
}
