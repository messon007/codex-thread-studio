//! Native terminal transport reuses the gateway's PTY, environment and cleanup.
use crate::{gateway::Api, protocol::Event};
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio::sync::mpsc;
use tokio_tungstenite::{
    connect_async_with_config,
    tungstenite::{protocol::WebSocketConfig, Message},
};

#[derive(Debug)]
pub enum Control {
    Open {
        previous: u64,
        root: String,
        generation: u64,
        cols: u16,
        rows: u16,
    },
    Input {
        generation: u64,
        bytes: Vec<u8>,
    },
    Resize {
        generation: u64,
        cols: u16,
        rows: u16,
    },
    Close {
        generation: u64,
    },
}

#[derive(Debug)]
pub enum Update {
    Bytes(Vec<u8>),
    Ready { shell: String, cwd: String },
    Exit(String),
    Error(String),
    Warning(String),
}

pub async fn connect(
    api: Api,
    root: String,
    generation: u64,
    cols: u16,
    rows: u16,
    mut commands: mpsc::Receiver<Control>,
    events: async_channel::Sender<Event>,
) -> Result<(), String> {
    let request = api.socket_request("/ws/terminal")?;
    let config = WebSocketConfig::default().max_message_size(Some(1024 * 1024));
    let (socket, _) = tokio::time::timeout(
        std::time::Duration::from_secs(15),
        connect_async_with_config(request, Some(config), false),
    )
    .await
    .map_err(|_| "Terminal connection timed out")?
    .map_err(|e| e.to_string())?;
    let (mut output, mut input) = socket.split();
    output
        .send(Message::text(
            json!({"type":"start","root":root,"cols":cols,"rows":rows}).to_string(),
        ))
        .await
        .map_err(|e| e.to_string())?;
    let mut exited = false;
    let mut connected = false;
    loop {
        tokio::select! {
            command=commands.recv()=>match command {
                Some(Control::Input{generation:current,bytes}) if current==generation=>{
                    if bytes.len()>1024*1024{return Err("Terminal input exceeds 1 MiB".into());}
                    output.send(Message::Binary(bytes.into())).await.map_err(|e|e.to_string())?;
                },
                Some(Control::Resize{generation:current,cols,rows}) if current==generation=>{
                    output.send(Message::text(json!({"type":"resize","cols":cols,"rows":rows}).to_string())).await.map_err(|e|e.to_string())?;
                },
                Some(Control::Close{..})|None=>{let _=output.close().await;return Ok(());},
                _=>{},
            },
            message=input.next()=>{
                let update=match message {
                    Some(Ok(Message::Binary(bytes)))=>Update::Bytes(bytes.to_vec()),
                    Some(Ok(Message::Text(text)))=>{
                        let value:serde_json::Value=serde_json::from_str(&text).map_err(|_|"Terminal sent invalid JSON")?;
                        match value["type"].as_str(){
                            Some("ready")=>{connected=true;Update::Ready{shell:value["shell"].as_str().unwrap_or("Shell").into(),cwd:value["cwd"].as_str().unwrap_or("").into()}},
                            Some("exit")=>{exited=true;Update::Exit(format!("Shell exited ({})",value["code"]))},
                            Some("error")=>{
                                // A rejected resize or input frame does not end the gateway PTY.
                                let message=value["message"].as_str().unwrap_or("Terminal error").into();
                                if connected {Update::Warning(message)}else{Update::Error(message)}
                            },
                            _=>continue,
                        }
                    },
                    Some(Ok(Message::Ping(bytes)))=>{output.send(Message::Pong(bytes)).await.map_err(|e|e.to_string())?;continue;},
                    Some(Ok(Message::Close(_)))|None=>{
                        if !exited{let _=events.send(Event::Terminal{generation,update:Update::Exit("Terminal connection closed".into())}).await;}
                        return Ok(());
                    },
                    Some(Err(error))=>return Err(error.to_string()),
                    _=>continue,
                };
                if events.send(Event::Terminal{generation,update}).await.is_err(){return Ok(());}
            }
        }
    }
}

#[cfg(target_os = "linux")]
pub use widget::Terminals;

#[cfg(target_os = "linux")]
mod widget {
    use super::*;
    use crate::{
        i18n_ui::{self, UiText},
        protocol::Command,
        workspace_header,
        workspace_ui::{button, footer},
    };
    #[derive(Clone, Copy, PartialEq)]
    enum Intent {
        Restart,
        Stop,
        Quit,
    }

    use adw::prelude::*;
    use gtk::{gdk, glib};
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };
    use vte::prelude::*;

    // A panel owns a VTE scrollback as well as a PTY. Never move either
    // between conversations, including two conversations in the same cwd.
    pub struct Terminals {
        pub widget: gtk::Stack,
        panels: RefCell<std::collections::HashMap<String, Rc<Terminal>>>,
        window: glib::WeakRef<adw::ApplicationWindow>,
        sender: mpsc::Sender<Command>,
        toast: adw::ToastOverlay,
        pub headers: gtk::SizeGroup,
        pub on_close: RefCell<Option<Box<dyn Fn()>>>,
        quit: RefCell<Option<adw::AlertDialog>>,
    }

    impl Terminals {
        pub fn new(
            window: &adw::ApplicationWindow,
            sender: mpsc::Sender<Command>,
            toast: &adw::ToastOverlay,
        ) -> Rc<Self> {
            Rc::new(Self {
                widget: gtk::Stack::builder()
                    .hhomogeneous(false)
                    .vhomogeneous(false)
                    .build(),
                panels: RefCell::default(),
                window: window.downgrade(),
                sender,
                toast: toast.clone(),
                headers: gtk::SizeGroup::new(gtk::SizeGroupMode::Vertical),
                on_close: RefCell::default(),
                quit: RefCell::default(),
            })
        }
        pub fn live(&self, key: &str) -> bool {
            self.panels.borrow().get(key).is_some_and(|t| t.live.get())
        }
        pub fn forget(&self, key: &str) {
            if !self.live(key) {
                if let Some(panel) = self.panels.borrow_mut().remove(key) {
                    self.widget.remove(&panel.widget);
                }
            }
        }
        pub fn restore(&self, key: &str) -> bool {
            let panel = self.panels.borrow().get(key).cloned();
            if let Some(panel) = panel.filter(|p| p.is_started()) {
                self.widget.set_visible_child(&panel.widget);
                return true;
            }
            false
        }
        pub fn activate(self: &Rc<Self>, key: &str) -> Option<Rc<Terminal>> {
            if self.restore(key) {
                return self.panels.borrow().get(key).cloned();
            }
            let window = self.window.upgrade()?;
            let mut panels = self.panels.borrow_mut();
            panels.retain(|_, p| {
                if !p.is_started() {
                    self.widget.remove(&p.widget);
                    return false;
                }
                true
            });
            // Bound native scrollbacks. Only reclaim an exited shell when full.
            if panels.len() >= 16 {
                let stale = panels
                    .iter()
                    .find(|(_, p)| !p.live.get())
                    .map(|(k, _)| k.clone());
                if let Some(key) = stale {
                    let old = panels.remove(&key).unwrap();
                    self.widget.remove(&old.widget);
                } else {
                    self.toast.add_toast(adw::Toast::new(&crate::language::tr(
                        "Stop a terminal before opening another (limit 16)",
                    )));
                    return None;
                }
            }
            let panel = Terminal::new(&window, self.sender.clone(), &self.toast);
            if let Some(header) = panel.widget.first_child() {
                self.headers.add_widget(&header);
            }
            let weak = Rc::downgrade(self);
            let owner = Rc::downgrade(&panel);
            panel.on_close.replace(Some(Box::new(move || {
                if let (Some(bank), Some(panel)) = (weak.upgrade(), owner.upgrade()) {
                    if bank.widget.visible_child().as_ref() == Some(panel.widget.upcast_ref()) {
                        if let Some(close) = bank.on_close.borrow().as_ref() {
                            close();
                        }
                    }
                }
            })));
            self.widget.add_child(&panel.widget);
            self.widget.set_visible_child(&panel.widget);
            panels.insert(key.to_owned(), panel.clone());
            Some(panel)
        }
        pub fn event(&self, generation: u64, update: Update) {
            if generation == 0 {
                return;
            }
            let panel = self
                .panels
                .borrow()
                .values()
                .find(|p| p.generation.get() == generation)
                .cloned();
            if let Some(panel) = panel {
                panel.event(generation, update);
            }
        }
        pub fn gateway_failed(&self, error: &str) {
            for panel in self.panels.borrow().values().filter(|p| p.live.get()) {
                panel.gateway_failed(error);
            }
        }
        #[cfg(debug_assertions)]
        pub(crate) fn smoke_ready(&self) -> bool {
            self.panels.borrow().values().any(|p| p.smoke_ready())
        }
        pub fn allow_window_close(self: &Rc<Self>) -> bool {
            let live: Vec<_> = self
                .panels
                .borrow()
                .values()
                .filter(|p| p.live.get())
                .cloned()
                .collect();
            if live.is_empty() {
                return true;
            }
            if live.len() == 1 {
                return live[0].allow_window_close();
            }
            let Some(window) = self.window.upgrade() else {
                return false;
            };
            if let Some(dialog) = self.quit.borrow().as_ref() {
                dialog.present(Some(&window));
                return false;
            }
            let dialog = adw::AlertDialog::new(None, None);
            i18n_ui::bind(&dialog, "heading", "Quit Studio and stop all terminals?");
            i18n_ui::bind_format(
                &dialog,
                "body",
                "This will end {count} shells across sessions and may interrupt running commands.",
                &[("count", &live.len().to_string())],
            );
            dialog.add_responses(&[("cancel", "Cancel"), ("accept", "Quit Studio")]);
            i18n_ui::response(&dialog, "cancel", "Cancel");
            i18n_ui::response(&dialog, "accept", "Quit Studio");
            dialog.set_default_response(Some("cancel"));
            dialog.set_close_response("cancel");
            dialog.set_response_appearance("accept", adw::ResponseAppearance::Destructive);
            let weak = Rc::downgrade(self);
            let expected: Vec<_> = live.into_iter().map(|p| (p.generation.get(), p)).collect();
            dialog.connect_response(None, move |_, response| {
                let Some(bank) = weak.upgrade() else {
                    return;
                };
                bank.quit.borrow_mut().take();
                if response != "accept" {
                    return;
                }
                for (generation, panel) in &expected {
                    if *generation == panel.generation.get() && panel.live.get() && !panel.stop() {
                        return;
                    }
                }
                if let Some(window) = bank.window.upgrade() {
                    glib::idle_add_local_once(move || window.close());
                }
            });
            self.quit.replace(Some(dialog.clone()));
            dialog.present(Some(&window));
            false
        }
    }

    pub struct Terminal {
        pub widget: gtk::Box,
        view: vte::Terminal,
        status: gtk::Label,
        path: gtk::Label,
        live: Cell<bool>,
        guard: RefCell<Option<adw::AlertDialog>>,
        window: glib::WeakRef<adw::ApplicationWindow>,
        sender: mpsc::Sender<Command>,
        generation: Cell<u64>,
        ready: Cell<bool>,
        root: RefCell<String>,
        size: Cell<(u16, u16)>,
        toast: adw::ToastOverlay,
        pub on_close: RefCell<Option<Box<dyn Fn()>>>,
    }

    impl Terminal {
        #[cfg(debug_assertions)]
        pub(crate) fn smoke_ready(&self) -> bool {
            self.ready.get()
        }
        #[cfg(debug_assertions)]
        pub async fn smoke_test(
            &self,
            directory: &std::path::Path,
            capture: impl Fn(),
        ) -> Result<serde_json::Value, String> {
            async fn until(test: impl Fn() -> bool) -> Result<(), String> {
                let start = std::time::Instant::now();
                while !test() {
                    if start.elapsed() > std::time::Duration::from_secs(10) {
                        return Err("Native terminal acceptance timed out".into());
                    }
                    glib::timeout_future(std::time::Duration::from_millis(50)).await;
                }
                Ok(())
            }
            self.open(&directory.join("project").to_string_lossy());
            capture();
            until(|| self.ready.get())
                .await
                .map_err(|error| format!("{error}: {}", self.status.text()))?;
            let generation = self.generation.get();
            self.event(
                generation.saturating_sub(1),
                Update::Error("Stale terminal event".into()),
            );
            if !self.ready.get() {
                return Err("Stale terminal event changed the current session".into());
            }
            fn child_pid(text: &str) -> Option<u32> {
                text.lines().find_map(|line| {
                    line.trim()
                        .strip_prefix("NATIVE_TERMINAL_PID=")?
                        .parse()
                        .ok()
                })
            }
            // Use VTE's actual paste/commit path, not a test-only transport write.
            self.view.paste_text("printf '\\033[32mNATIVE_TERMINAL_READY\\033[0m\\n原生终端\\n'; printf 'NATIVE_TERMINAL_PID=%s\\n' \"$$\"\n");
            until(|| {
                self.view
                    .text_format(vte::Format::Text)
                    .is_some_and(|text| {
                        text.lines()
                            .any(|line| line.trim() == "NATIVE_TERMINAL_READY")
                            && text.lines().any(|line| line.trim() == "原生终端")
                            && child_pid(&text).is_some()
                    })
            })
            .await
            .map_err(|error| {
                format!(
                    "{error}: status={}, columns={}, rows={}, text={:?}",
                    self.status.text(),
                    self.view.column_count(),
                    self.view.row_count(),
                    self.view.text_format(vte::Format::Text)
                )
            })?;
            let text = self
                .view
                .text_format(vte::Format::Text)
                .ok_or("Terminal text missing")?;
            let pid = child_pid(&text).ok_or("Terminal child PID missing")?;
            capture();
            self.close();
            until(|| !std::path::Path::new(&format!("/proc/{pid}")).exists()).await?;
            Ok(
                serde_json::json!({"ok":true,"nativeVte":true,"pasteCommit":true,"ansi":true,"unicode":true,"generationIsolation":true,"ptyChildReaped":true}),
            )
        }

        pub fn new(
            window: &adw::ApplicationWindow,
            sender: mpsc::Sender<Command>,
            toast: &adw::ToastOverlay,
        ) -> Rc<Self> {
            let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
            let toolbar = workspace_header::row();
            let title = workspace_header::label().ui_text("label", "Terminal");
            let path = workspace_header::path_label();
            toolbar.append(&workspace_header::labels(&title, &path));
            let copy = button("edit-copy-symbolic", "Copy selection (Ctrl+Shift+C)");
            let paste = button("edit-paste-symbolic", "Paste (Ctrl+Shift+V)");
            let clear = crate::action_menu::action("Clear scrollback");
            let restart = crate::action_menu::action("Restart terminal");
            let stop = crate::action_menu::action("Stop terminal");
            let menu =
                crate::action_menu::menu("Terminal actions", &[&[&clear], &[&restart, &stop]]);
            let hide = button("window-close-symbolic", "Hide terminal");
            toolbar.append(&copy);
            toolbar.append(&paste);
            toolbar.append(&menu);
            toolbar.append(&hide);
            widget.append(&crate::workspace_header::finish(&toolbar));
            widget.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            let view = vte::Terminal::new();
            crate::appearance_ui::watch_terminal(&view);
            view.set_size(80, 24);
            crate::i18n_ui::accessible_label(&view, "Project terminal");
            view.set_scrollback_lines(10_000);
            view.set_mouse_autohide(true);
            view.set_audible_bell(false);
            view.set_input_enabled(false);
            view.set_font(Some(&gtk::pango::FontDescription::from_string(
                "Monospace 11",
            )));
            view.set_margin_start(8);
            view.set_margin_end(8);
            view.set_margin_top(8);
            view.set_margin_bottom(8);
            let scroll = gtk::ScrolledWindow::builder()
                .child(&view)
                .vexpand(true)
                .hexpand(true)
                .hscrollbar_policy(gtk::PolicyType::Never)
                .build();
            widget.append(&scroll);
            let status = footer().ui_text("label", "Open a project terminal");
            widget.append(&status);
            let terminal = Rc::new(Self {
                widget,
                view,
                status,
                path,
                live: Cell::new(false),
                guard: RefCell::new(None),
                window: window.downgrade(),
                sender,
                generation: Cell::new(0),
                ready: Cell::new(false),
                root: RefCell::new(String::new()),
                size: Cell::new((80, 24)),
                toast: toast.clone(),
                on_close: RefCell::new(None),
            });
            let weak = Rc::downgrade(&terminal);
            terminal.view.connect_commit(move |_, text, length| {
                if let Some(terminal) = weak.upgrade() {
                    let bytes = if length == 1 && text.is_empty() {
                        vec![0]
                    } else {
                        text.as_bytes().to_vec()
                    };
                    terminal.write(bytes);
                }
            });
            let weak = Rc::downgrade(&terminal);
            copy.connect_clicked(move |_| {
                if let Some(terminal) = weak.upgrade() {
                    terminal.view.copy_clipboard_format(vte::Format::Text);
                }
            });
            let weak = Rc::downgrade(&terminal);
            paste.connect_clicked(move |_| {
                if let Some(terminal) = weak.upgrade() {
                    terminal.view.paste_clipboard();
                }
            });
            let weak = Rc::downgrade(&terminal);
            clear.connect_clicked(move |_| {
                if let Some(terminal) = weak.upgrade() {
                    // VTE clears only saved lines, preserving the active prompt and input.
                    let saved = terminal.view.scrollback_lines();
                    terminal.view.set_scrollback_lines(0);
                    terminal.view.set_scrollback_lines(saved);
                    terminal.focus();
                }
            });
            for (button, intent) in [(restart, Intent::Restart), (stop, Intent::Stop)] {
                let weak = Rc::downgrade(&terminal);
                button.connect_clicked(move |_| {
                    if let Some(terminal) = weak.upgrade() {
                        terminal.request(intent);
                    }
                });
            }
            let weak = Rc::downgrade(&terminal);
            hide.connect_clicked(move |_| {
                if let Some(terminal) = weak.upgrade() {
                    terminal.hide();
                }
            });
            let keys = gtk::EventControllerKey::new();
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            let weak = Rc::downgrade(&terminal);
            keys.connect_key_pressed(move |_, key, _, modifiers| {
                if modifiers
                    .contains(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK)
                {
                    if let Some(terminal) = weak.upgrade() {
                        if key == gdk::Key::C || key == gdk::Key::c {
                            terminal.view.copy_clipboard_format(vte::Format::Text);
                            return glib::Propagation::Stop;
                        }
                        if key == gdk::Key::V || key == gdk::Key::v {
                            terminal.view.paste_clipboard();
                            return glib::Propagation::Stop;
                        }
                    }
                }
                glib::Propagation::Proceed
            });
            terminal.view.add_controller(keys);
            let weak = Rc::downgrade(&terminal);
            terminal.view.add_tick_callback(move |_, _| {
                let Some(terminal) = weak.upgrade() else {
                    return glib::ControlFlow::Break;
                };
                if terminal.ready.get() {
                    let size = (
                        terminal.view.column_count().clamp(2, 1000) as u16,
                        terminal.view.row_count().clamp(1, 1000) as u16,
                    );
                    if terminal.size.get() != size {
                        if terminal.send(Control::Resize {
                            generation: terminal.generation.get(),
                            cols: size.0,
                            rows: size.1,
                        }) {
                            terminal.size.set(size);
                        }
                    }
                }
                glib::ControlFlow::Continue
            });
            terminal.theme();
            let weak = Rc::downgrade(&terminal);
            adw::StyleManager::default().connect_dark_notify(move |_| {
                if let Some(terminal) = weak.upgrade() {
                    terminal.theme();
                }
            });
            terminal
        }

        pub fn open(&self, root: &str) {
            use std::sync::atomic::{AtomicU64, Ordering};
            static NEXT: AtomicU64 = AtomicU64::new(1);
            let generation = NEXT.fetch_add(1, Ordering::Relaxed);
            // Do not discard the running PTY or its scrollback on a full channel.
            if !self.send(Control::Open {
                previous: self.generation.get(),
                root: root.into(),
                generation,
                cols: self.size.get().0,
                rows: self.size.get().1,
            }) {
                return;
            }
            self.generation.set(generation);
            self.live.set(true);
            self.ready.set(false);
            self.view.set_input_enabled(false);
            self.view.reset(true, true);
            *self.root.borrow_mut() = root.into();
            i18n_ui::literal(&self.path, "label", root);
            i18n_ui::bind(&self.status, "label", "Starting terminal…");
            self.focus();
        }
        pub fn focus(&self) {
            self.view.grab_focus();
        }

        pub fn allow_window_close(self: &Rc<Self>) -> bool {
            if !self.live.get() {
                return true;
            }
            self.request(Intent::Quit);
            false
        }

        fn request(self: &Rc<Self>, intent: Intent) {
            let Some(window) = self.window.upgrade() else {
                return;
            };
            if let Some(dialog) = self.guard.borrow().as_ref() {
                dialog.present(Some(&window));
                return;
            }
            if !self.live.get() {
                self.perform(intent);
                return;
            }
            let (title, action) = match intent {
                Intent::Restart => ("Restart terminal?", "Restart terminal"),
                Intent::Stop => ("Stop terminal?", "Stop terminal"),
                Intent::Quit => ("Quit Studio and stop the terminal?", "Quit Studio"),
            };
            let dialog = adw::AlertDialog::new(None, None);
            i18n_ui::bind(&dialog, "heading", title);
            i18n_ui::bind(
                &dialog,
                "body",
                "This will end the current shell and may interrupt running commands.",
            );
            dialog.add_responses(&[("cancel", "Cancel"), ("accept", action)]);
            i18n_ui::response(&dialog, "cancel", "Cancel");
            i18n_ui::response(&dialog, "accept", action);
            dialog.set_default_response(Some("cancel"));
            dialog.set_close_response("cancel");
            dialog.set_response_appearance("accept", adw::ResponseAppearance::Destructive);
            let generation = self.generation.get();
            let weak = Rc::downgrade(self);
            dialog.connect_response(None, move |_, response| {
                let Some(terminal) = weak.upgrade() else {
                    return;
                };
                terminal.guard.borrow_mut().take();
                if response == "accept" && terminal.generation.get() == generation {
                    terminal.perform(intent);
                } else if terminal.widget.is_mapped() {
                    terminal.focus();
                }
            });
            self.guard.replace(Some(dialog.clone()));
            dialog.present(Some(&window));
        }

        fn perform(&self, intent: Intent) {
            match intent {
                Intent::Restart => {
                    let root = self.root.borrow().clone();
                    if !root.is_empty() {
                        self.open(&root);
                    }
                }
                Intent::Stop => self.close(),
                Intent::Quit => {
                    // Re-enter the window's existing write and shutdown guards.
                    if !self.stop() {
                        return;
                    }
                    if let Some(window) = self.window.upgrade() {
                        glib::idle_add_local_once(move || window.close());
                    }
                }
            }
        }

        fn send(&self, control: Control) -> bool {
            if self.sender.try_send(Command::Terminal(control)).is_err() {
                self.error("The terminal is busy or disconnected; input was not sent");
                false
            } else {
                true
            }
        }
        fn write(&self, bytes: Vec<u8>) {
            if self.ready.get() && !bytes.is_empty() {
                if bytes.len() > 1024 * 1024 {
                    self.error("Paste is limited to 1 MiB");
                    return;
                }
                self.send(Control::Input {
                    generation: self.generation.get(),
                    bytes,
                });
            }
        }
        pub fn event(&self, generation: u64, update: Update) {
            if generation != self.generation.get() {
                return;
            }
            match update {
                Update::Bytes(bytes) => self.view.feed(&bytes),
                Update::Ready { shell, cwd } => {
                    self.ready.set(true);
                    self.view.set_input_enabled(true);
                    i18n_ui::literal(&self.path, "label", &cwd);
                    i18n_ui::bind_format(
                        &self.status,
                        "label",
                        "{shell} · Connected",
                        &[("shell", &shell)],
                    );
                }
                Update::Exit(message) => {
                    self.live.set(false);
                    self.ready.set(false);
                    self.view.set_input_enabled(false);
                    crate::i18n_ui::literal(&self.status, "label", &message);
                }
                Update::Error(error) => {
                    self.live.set(false);
                    self.ready.set(false);
                    self.view.set_input_enabled(false);
                    self.error(&error);
                }
                Update::Warning(error) => self.error(&error),
            }
        }
        pub fn is_started(&self) -> bool {
            !self.root.borrow().is_empty()
        }
        pub fn gateway_failed(&self, error: &str) {
            self.event(self.generation.get(), Update::Error(error.into()));
        }
        fn close(&self) {
            if self.stop() {
                self.hide();
            }
        }
        fn stop(&self) -> bool {
            if !self.send(Control::Close {
                generation: self.generation.get(),
            }) && self.live.get()
            {
                return false;
            }
            self.live.set(false);
            self.generation.set(0);
            self.ready.set(false);
            self.root.borrow_mut().clear();
            self.view.set_input_enabled(false);
            true
        }
        fn hide(&self) {
            if let Some(callback) = self.on_close.borrow().as_ref() {
                callback();
            }
        }
        fn error(&self, error: &str) {
            crate::i18n_ui::literal(&self.status, "label", error);
            let toast = adw::Toast::new(error);
            toast.set_use_markup(false);
            self.toast.add_toast(toast);
        }
        fn theme(&self) {
            let dark = adw::StyleManager::default().is_dark();
            let foreground = gdk::RGBA::parse(if dark { "#deddda" } else { "#202020" }).unwrap();
            let background = gdk::RGBA::parse(if dark { "#202020" } else { "#ffffff" }).unwrap();
            self.view
                .set_colors(Some(&foreground), Some(&background), &[]);
        }
    }
}
