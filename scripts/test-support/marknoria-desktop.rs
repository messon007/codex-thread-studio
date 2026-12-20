//! Optional consumer binary. Runs the real Studio shell and managed gateway.
//! Keep the GTK dependencies in the temporary SDK workspace.
mod pane;
use codex_thread_studio_gnome::sdk_host::{self, Input, Mounted};
use marknoria_gtk::{
    Lifecycle, ReaderEvent, ReaderOptions, ReaderWidget, Subscription,
    gtk::{self, glib, prelude::*},
    reader::{FileGrant, View},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

struct Lookup {
    target: sdk_host::Fragment,
    offset: usize,
    restore: (String, usize),
}

struct Document {
    pane: Rc<pane::Pane>,
    _bindings: [Subscription; 2],
    input: sdk_host::Input,
    settling: Cell<bool>,
    source_requested: Cell<bool>,
    pending: RefCell<Option<(u64, Lookup)>>,
}

impl Drop for Document {
    fn drop(&mut self) {
        self.pane.reader.dispose();
    }
}

struct Handle(Rc<Document>);
impl Mounted for Handle {
    fn widget(&self) -> &gtk::Box {
        &self.0.pane.widget
    }
    fn set_language(&self, locale: &str) -> Result<(), String> {
        pane::set_language(&self.0.pane.reader, locale)
    }
    fn navigate(&self, heading: Option<&str>, line: Option<usize>) {
        self.0.navigate(heading, line);
    }
    fn position(&self) -> Option<(usize, bool)> {
        let state = self.0.pane.reader.state();
        (state.lifecycle == Lifecycle::Ready && !self.0.settling.get())
            .then_some((state.source_line.max(1), state.view == View::Source))
    }
}

fn mount(input: Input) -> Result<Box<dyn Mounted>, String> {
    let worker = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("marknoria-native-worker");
    let mut options = ReaderOptions::new(worker);
    options.cache_root = Some(input.snapshot.path().parent().unwrap().join("cache"));
    let grant = FileGrant::read_only(input.snapshot.path()).map_err(|e| e.to_string())?;
    let reader = ReaderWidget::new(options);
    let (pane, bindings) = pane::Pane::mount(&reader, &input.name, &input.folder);
    if let Some(file) = &input.back_to {
        sdk_host::bind_back(&pane.header.close, file);
    }
    pane.widget.set_vexpand(true);
    let doc = Rc::new_cyclic(|weak: &std::rc::Weak<Document>| {
        let listener = weak.clone();
        let subscription = reader.subscribe(move |event| {
            // Leave the SDK's dispatch stack before invoking host navigation,
            // which may dispose the source widget.
            match event {
                ReaderEvent::LinkRequested { uri, .. } => {
                    let weak = listener.clone();
                    glib::idle_add_local_once(move || {
                        if let Some(doc) = weak.upgrade() {
                            (doc.input.link)(uri);
                        }
                    });
                }
                ReaderEvent::Completed { context, result } => {
                    let request = context.request;
                    if listener.upgrade().is_some_and(|d| d.waiting_for(request)) {
                        let weak = listener.clone();
                        glib::idle_add_local_once(move || {
                            if let Some(doc) = weak.upgrade().filter(|d| d.waiting_for(request))
                                && let Some((_, lookup)) = doc.pending.take()
                            {
                                match result {
                                    Ok(()) => doc.scan(lookup),
                                    Err(e) => doc.pane.footer.status.set_label(&e.to_string()),
                                }
                            }
                        });
                    }
                }
                ReaderEvent::StateChanged(state)
                    if state.lifecycle == Lifecycle::Ready
                        && !state.busy
                        && listener.upgrade().is_some_and(|doc| doc.settling.get()) =>
                {
                    let weak = listener.clone();
                    glib::idle_add_local_once(move || {
                        if let Some(doc) = weak.upgrade() {
                            doc.resume();
                        }
                    });
                }
                _ => {}
            }
        });
        let close = weak.clone();
        pane.header.close.connect_clicked(move |_| {
            if let Some(doc) = close.upgrade() {
                (doc.input.close)();
            }
        });
        Document {
            pane,
            input,
            _bindings: [bindings, subscription],
            settling: Cell::new(true),
            source_requested: Cell::new(false),
            pending: RefCell::new(None),
        }
    });
    reader.open(grant).map_err(|e| e.to_string())?;
    Ok(Box::new(Handle(doc)))
}

impl Document {
    fn resume(&self) {
        let reader = &self.pane.reader;
        let state = reader.state();
        if !self.settling.get() || state.lifecycle != Lifecycle::Ready || state.busy {
            return;
        }
        if self.input.source && state.view != View::Source {
            if self.source_requested.replace(true) {
                // A failed asynchronous request must not trigger a retry loop.
                self.settling.set(false);
                return;
            }
            match reader.set_view(View::Source) {
                Ok(_) => return,
                Err(e) => {
                    self.settling.set(false);
                    self.pane.footer.status.set_label(&e.to_string());
                    return;
                }
            }
        }
        self.settling.set(false);
        self.navigate(self.input.heading.as_deref(), Some(self.input.line));
    }

    fn waiting_for(&self, request: u64) -> bool {
        self.pending
            .borrow()
            .as_ref()
            .is_some_and(|(id, _)| *id == request)
    }

    fn navigate(&self, heading: Option<&str>, line: Option<usize>) {
        let state = self.pane.reader.state();
        self.pending.take();
        if let Some(name) = heading {
            // Heading slugs are lowercase. An uppercase L followed by a
            // number is Studio's source-line notation, independent of the TOC.
            if let Some(number) = name.strip_prefix('L').and_then(|n| n.parse().ok()) {
                self.jump(Some(number));
                return;
            }
            let lookup = Lookup {
                target: sdk_host::Fragment::new(name),
                offset: 0,
                restore: (state.outline_query.clone(), state.outline_offset),
            };
            if state.outline_query.is_empty() && state.outline_offset == 0 {
                self.scan(lookup);
            } else {
                self.fetch(lookup);
            }
        } else {
            self.jump(line);
        }
    }

    fn fetch(&self, lookup: Lookup) {
        match self.pane.reader.filter_outline("", lookup.offset) {
            Ok(id) => {
                self.pending.replace(Some((id, lookup)));
            }
            Err(e) => self.pane.footer.status.set_label(&e.to_string()),
        }
    }

    // Reuse the SDK worker's index one page at a time. Never parse the
    // document again, hand out another grant, or touch the file on disk.
    fn scan(&self, mut lookup: Lookup) {
        let reader = &self.pane.reader;
        let state = reader.state();
        if state.lifecycle != Lifecycle::Ready
            || !state.outline_query.is_empty()
            || state.outline_offset != lookup.offset
            || state.view != View::Preview
        {
            return;
        }
        let target = state
            .outline
            .iter()
            .find(|h| lookup.target.matches(h.id, &h.label));
        let next = lookup.offset + state.outline.len();
        if target.is_none() && next > lookup.offset && next < state.outline_total {
            lookup.offset = next;
            self.fetch(lookup);
            return;
        }
        let (query, offset) = lookup.restore;
        if (!query.is_empty() || offset != state.outline_offset)
            && let Err(e) = reader.filter_outline(&query, offset)
        {
            self.pane.footer.status.set_label(&e.to_string());
        }
        self.jump(target.map(|h| h.line));
    }

    fn jump(&self, line: Option<usize>) {
        let reader = &self.pane.reader;
        let state = reader.state();
        let Some(line) = line.filter(|n| {
            *n > 0
                && state
                    .descriptor
                    .as_ref()
                    .is_some_and(|d| *n <= d.source_lines)
        }) else {
            (self.input.missing_fragment)();
            return;
        };
        if line != state.source_line
            && let Err(e) = reader.go_to_source_line(line)
        {
            self.pane.footer.status.set_label(&e.to_string());
        }
    }
}

fn main() -> glib::ExitCode {
    sdk_host::run(mount)
}
