//! Host side of the optional GTK consumer. The application owns navigation,
//! cancellation and permissions. The adapter receives only an immutable copy.
use super::*;
use crate::document::sdk_snapshot::{self, Snapshot};

pub struct Input {
    pub snapshot: Snapshot,
    pub name: String,
    pub folder: String,
    pub line: usize,
    pub source: bool,
    pub chinese: bool,
    pub back_to: Option<String>,
    pub close: Box<dyn Fn()>,
    pub link: Box<dyn Fn(String)>,
}

pub trait Mounted {
    fn widget(&self) -> &gtk::Box;
    /// None while opening, so a second session switch retains the original target.
    fn position(&self) -> Option<(usize, bool)>;
}

pub type Factory = fn(Input) -> Result<Box<dyn Mounted>, String>;

#[derive(Default)]
pub(super) struct Dock {
    pub factory: Cell<Option<Factory>>,
    headers: std::cell::OnceCell<gtk::SizeGroup>,
    revision: RefCell<String>,
    active: RefCell<Option<Box<dyn Mounted>>>,
    pending: RefCell<Option<glib::JoinHandle<()>>>,
}

impl Dock {
    pub(super) fn is_mounted(&self) -> bool {
        self.active.borrow().is_some()
    }

    fn cancel(&self) {
        if let Some(job) = self.pending.take() {
            job.abort();
        }
    }
}

impl Drop for Dock {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Reader {
    pub(crate) fn install_sdk(&self, factory: Factory, headers: &gtk::SizeGroup) {
        self.sdk.headers.get_or_init(|| headers.clone());
        self.sdk.factory.set(Some(factory));
    }

    pub(crate) fn retire_sdk(&self) {
        self.sdk.cancel();
        if let Some(view) = self.sdk.active.take() {
            self.widget.remove(view.widget());
            self.standard.set_visible(true);
        }
    }

    pub(super) fn sdk_visit(&self) -> Option<Visit> {
        let view = self.sdk.active.borrow();
        let view = view.as_ref()?;
        let state = self.state.borrow();
        let (line, source) = view.position().unwrap_or_else(|| Self::sdk_target(&state));
        Some(Visit {
            root: state.root.clone()?,
            path: state.path.clone()?,
            line,
            mode: if source { Mode::Source } else { Mode::Preview },
            revision: self.sdk.revision.borrow().clone(),
            outline: self.capture_outline(&state, line),
            tables: TableVisits::default(),
        })
    }

    fn sdk_target(state: &State) -> (usize, bool) {
        state
            .restore
            .as_ref()
            .map_or((state.line.max(1), false), |v| {
                (v.line.max(1), v.mode == Mode::Source)
            })
    }

    // Heading fragments and saved comments need Studio's precise mapping.
    // Secondary readers (e.g. Git Review) never register this factory.
    pub(super) fn open_sdk(self: &Rc<Self>) -> bool {
        let Some(factory) = self.sdk.factory.get() else {
            return false;
        };
        let (root, path, generation) = {
            let state = self.state.borrow();
            if state.initial_comment.is_some()
                || state.initial_heading.is_some()
                || state.restore.as_ref().is_some_and(|v| v.mode == Mode::Edit)
            {
                return false;
            }
            let (Some(root), Some(path)) = (&state.root, &state.path) else {
                return false;
            };
            (root.clone(), path.clone(), state.generation)
        };
        self.sdk.cancel();
        let (request, rx) = sdk_snapshot::request(root, path);
        if self
            .sender
            .try_send(Message {
                key: self.key,
                generation,
                serial: 0,
                request: Request::Snapshot(request),
            })
            .is_err()
        {
            self.state.borrow_mut().busy = false;
            self.error("The document worker is busy; try again");
            return true;
        }
        let weak = Rc::downgrade(self);
        let job = glib::MainContext::default().spawn_local(async move {
            let result = rx
                .await
                .unwrap_or_else(|_| Err("Snapshot worker stopped".into()));
            let Some(host) = weak
                .upgrade()
                .filter(|r| r.state.borrow().generation == generation)
            else {
                return;
            };
            host.sdk.pending.take();
            host.state.borrow_mut().busy = false;
            match result.and_then(|s| host.mount_sdk(factory, s)) {
                Ok(()) => host.session_valid.set(true),
                Err(error) => host.error(&error),
            }
            host.update();
        });
        self.sdk.pending.replace(Some(job));
        true
    }

    fn mount_sdk(self: &Rc<Self>, factory: Factory, snapshot: Snapshot) -> Result<(), String> {
        let state = self.state.borrow();
        let generation = state.generation;
        let (mut line, mut source) = Self::sdk_target(&state);
        if state
            .restore
            .as_ref()
            .is_some_and(|v| !v.revision.is_empty() && v.revision != snapshot.revision)
        {
            (line, source) = (1, false);
        }
        drop(state);
        let weak = Rc::downgrade(self);
        let close = weak.clone();
        let back_to = self
            .visits
            .borrow()
            .last()
            .and_then(|v| v.path.file_name())
            .map(|s| s.to_string_lossy().into_owned());
        let revision = snapshot.revision.clone();
        let view = factory(Input {
            snapshot,
            name: self.title.label().into(),
            folder: self.path_label.label().into(),
            line,
            source,
            chinese: crate::language::current_locale() == "zh-CN",
            back_to,
            close: Box::new(move || {
                if let Some(r) = close
                    .upgrade()
                    .filter(|r| r.state.borrow().generation == generation)
                {
                    r.back_or_close();
                }
            }),
            link: Box::new(move |uri| {
                if let Some(r) = weak
                    .upgrade()
                    .filter(|r| r.state.borrow().generation == generation)
                {
                    r.activate_link(&uri);
                }
            }),
        })?;
        if let (Some(group), Some(header)) = (self.sdk.headers.get(), view.widget().first_child()) {
            group.add_widget(&header);
        }
        self.pending_spinner.set_spinning(false);
        self.standard.set_visible(false);
        self.widget.append(view.widget());
        self.sdk.revision.replace(revision);
        self.sdk.active.replace(Some(view));
        Ok(())
    }
}
