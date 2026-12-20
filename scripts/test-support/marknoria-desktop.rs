//! Optional consumer binary. Runs the real Studio shell and managed gateway.
//! Keep the GTK dependencies in the temporary SDK workspace.
mod pane;
use codex_thread_studio_gnome::sdk_host::{self, Input, Mounted};
use marknoria_gtk::{
    Lifecycle, ReaderEvent, ReaderOptions, ReaderWidget, Subscription,
    gtk::{self, glib, prelude::*},
    reader::{FileGrant, View},
};
use std::{cell::Cell, rc::Rc};

struct Document {
    pane: Rc<pane::Pane>,
    _bindings: [Subscription; 2],
    input: sdk_host::Input,
    settling: Cell<bool>,
    source_requested: Cell<bool>,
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
    if input.chinese {
        pane::translate_table(&reader);
    }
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
        let line = self.input.line;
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
