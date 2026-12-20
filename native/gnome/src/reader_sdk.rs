//! Host side of the optional GTK consumer. The application owns navigation,
//! cancellation and permissions. The adapter receives only an immutable copy.
use super::*;
use crate::document::sdk_snapshot::{self, Snapshot};

/// Match Studio's slug and heading-id aliases in document order. Only the
/// possible repeated base needs a counter, even for a many-page outline.
pub struct Fragment {
    name: String,
    repeat: Option<(String, usize)>,
    seen: usize,
}

impl Fragment {
    pub fn new(name: &str) -> Self {
        let repeat = name.rsplit_once('-').and_then(|(base, suffix)| {
            let n = suffix.parse::<usize>().ok()?;
            (n > 0 && n.to_string() == suffix).then(|| (base.to_owned(), n))
        });
        Self {
            name: name.into(),
            repeat,
            seen: 0,
        }
    }

    pub fn matches(&mut self, id: usize, label: &str) -> bool {
        let slug = crate::links::heading_slug(label);
        if self.name == slug || self.name == format!("heading-{id}") {
            return true;
        }
        if let Some((base, n)) = &self.repeat {
            if base == &slug {
                let matched = self.seen == *n;
                self.seen += 1;
                return matched;
            }
        }
        false
    }
}

pub struct Input {
    pub snapshot: Snapshot,
    pub name: String,
    pub folder: String,
    pub line: usize,
    pub heading: Option<String>,
    pub missing_fragment: Box<dyn Fn()>,
    pub source: bool,
    pub back_to: Option<String>,
    pub close: Box<dyn Fn()>,
    pub link: Box<dyn Fn(String)>,
}

pub trait Mounted {
    fn widget(&self) -> &gtk::Box;
    /// Replace only the SDK's UI messages. Keep the grant and document state.
    fn set_language(&self, locale: &str) -> Result<(), String>;
    /// Navigate within the active read-only grant, even on a missing fragment.
    fn navigate(&self, heading: Option<&str>, line: Option<usize>);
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
    pub(super) fn navigate(&self, heading: Option<&str>, line: Option<usize>) -> bool {
        let active = self.active.borrow();
        let Some(view) = active.as_ref() else {
            return false;
        };
        if heading.is_some() || line.is_some() {
            view.navigate(heading, line);
        }
        true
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

    pub(crate) fn refresh_sdk_language(&self) {
        let result = self
            .sdk
            .active
            .borrow()
            .as_ref()
            .map(|view| view.set_language(crate::language::current_locale()));
        if let Some(Err(error)) = result {
            self.error(&error);
        }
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

    // Saved comments need Studio's precise mapping.
    // Secondary readers (e.g. Git Review) never register this factory.
    pub(super) fn open_sdk(self: &Rc<Self>) -> bool {
        let Some(factory) = self.sdk.factory.get() else {
            return false;
        };
        let (root, path, generation) = {
            let state = self.state.borrow();
            if state.initial_comment.is_some()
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
        let heading = state.initial_heading.clone();
        drop(state);
        let weak = Rc::downgrade(self);
        let close = weak.clone();
        let missing = weak.clone();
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
            heading,
            missing_fragment: Box::new(move || {
                if let Some(r) = missing
                    .upgrade()
                    .filter(|r| r.state.borrow().generation == generation)
                {
                    r.missing_fragment();
                }
            }),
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
        view.set_language(crate::language::current_locale())?;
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

#[cfg(test)]
mod tests {
    use super::Fragment;

    #[test]
    fn lookup_across_outline_pages_retains_only_matching_duplicates() {
        let mut target = Fragment::new("验证-steps-1");
        assert!(!target.matches(1, "验证 Steps!"));
        for i in 2..300 {
            assert!(!target.matches(i, "Other heading"));
        }
        assert!(target.matches(300, "验证 Steps"));
        assert!(Fragment::new("heading-300").matches(300, "Other"));
        assert!(Fragment::new("part-1").matches(1, "Part-1"));
        let mut literal = Fragment::new("part-01");
        assert!(!literal.matches(1, "Part"));
        assert!(!literal.matches(2, "Part"));
    }
}
