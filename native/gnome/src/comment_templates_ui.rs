//! One explicit edit transaction for a language, independent of project settings.
use super::*;
use crate::{
    annotations::{default_template, template_from, TEMPLATE_PATH},
    i18n_ui,
};

pub(super) struct Templates {
    language: adw::ComboRow,
    editor: gtk::TextView,
    cancel: gtk::Button,
    save: gtk::Button,
    restore: gtk::Button,
    reload: gtk::Button,
    status: gtk::Label,
    saved: RefCell<Option<Value>>,
    dirty: Cell<bool>,
    pending: RefCell<Option<String>>,
    serial: Cell<u64>,
}
impl Templates {
    pub(super) fn new(stack: &gtk::Stack) -> Self {
        let page = adw::PreferencesPage::builder()
            .name("comments")
            .icon_name("edit-paste-symbolic")
            .build()
            .ui_text("title", "Comments");
        let group=adw::PreferencesGroup::new().ui_text("title","Comment prompt template")
            .ui_text("description","Choose which language to edit. Studio uses the saved template for the interface language.");
        let language = adw::ComboRow::builder()
            .model(&gtk::StringList::new(&["简体中文", "English"]))
            .build()
            .ui_text("title", "Template language");
        language.set_selected(u32::from(crate::language::current_locale() == "en-US"));
        group.add(&language);
        page.add(&group);
        let body = adw::PreferencesGroup::new();
        let editor = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .accepts_tab(false)
            .left_margin(14)
            .right_margin(14)
            .top_margin(12)
            .bottom_margin(12)
            .build();
        i18n_ui::accessible_label(&editor, "Comment prompt template");
        let scroll = gtk::ScrolledWindow::builder()
            .min_content_height(190)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .css_classes(["card"])
            .child(&editor)
            .build();
        let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
        content.append(&scroll);
        let hint=gtk::Label::builder().wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).xalign(0.0).css_classes(["caption","dim-label"]).build()
            .ui_text("label","Include {{annotations}} for comments and {{additional}} for the optional overall note.");
        content.append(&hint);
        let status = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .build();
        content.append(&status);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let restore = gtk::Button::new().ui_text("label", "Restore defaults");
        let reload = crate::workspace_ui::button("view-refresh-symbolic", "Reload saved template");
        let save = gtk::Button::new().ui_text("label", "Save");
        save.add_css_class("suggested-action");
        let cancel = gtk::Button::new().ui_text("label", "Cancel");
        buttons.append(&restore);
        buttons.append(&reload);
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        buttons.append(&spacer);
        buttons.append(&cancel);
        buttons.append(&save);
        content.append(&buttons);
        body.add(&content);
        page.add(&body);
        stack.add_named(&page, Some("comments"));
        Self {
            language,
            editor,
            cancel,
            save,
            restore,
            reload,
            status,
            saved: RefCell::default(),
            dirty: Cell::new(false),
            pending: RefCell::default(),
            serial: Cell::new(0),
        }
    }

    pub(super) fn dirty(&self) -> bool {
        self.dirty.get()
    }
    pub(super) fn saving(&self) -> bool {
        self.pending.borrow().is_some() && self.dirty()
    }
    fn locale(&self) -> &'static str {
        if self.language.selected() == 0 {
            "zh-CN"
        } else {
            "en-US"
        }
    }
    fn text(&self) -> String {
        let buffer = self.editor.buffer();
        let (start, end) = buffer.bounds();
        buffer.text(&start, &end, true).into()
    }
    fn baseline(&self) -> Option<String> {
        template_from(self.saved.borrow().as_ref()?, self.locale()).ok()
    }
    fn restore_saved(&self) {
        if let Some(saved) = self.baseline() {
            self.editor.buffer().set_text(&saved);
            self.editor.buffer().set_enable_undo(false);
            self.editor.buffer().set_enable_undo(true);
        }
    }
    fn refresh(&self) {
        let pending = self.pending.borrow().is_some();
        let text = self.text();
        let original = self.baseline();
        let loaded = original.is_some();
        let dirty = original.is_some_and(|saved| saved != text);
        self.dirty.set(dirty);
        let invalid = if text.len() > 32768 {
            Some("The template exceeds 32 KiB.")
        } else if !text.contains("{{annotations}}") {
            Some("The comment template must contain {{annotations}}.")
        } else {
            None
        };
        self.language.set_sensitive(!pending && !dirty && loaded);
        self.editor.set_editable(loaded && !pending);
        self.save
            .set_sensitive(!pending && dirty && invalid.is_none());
        self.restore
            .set_sensitive(!pending && loaded && text != default_template(self.locale()));
        self.cancel.set_sensitive(!pending && dirty);
        self.reload.set_sensitive(!pending && !dirty);
        if let Some(error) = invalid.filter(|_| dirty) {
            i18n_ui::bind(&self.status, "label", error);
            self.status.add_css_class("error");
        } else {
            self.status.remove_css_class("error");
            if pending {
                i18n_ui::bind(
                    &self.status,
                    "label",
                    if dirty { "Saving…" } else { "Loading…" },
                );
            } else if dirty {
                i18n_ui::bind(&self.status, "label", "Unsaved changes");
            } else {
                i18n_ui::literal(&self.status, "label", "");
            }
        }
        self.status.set_visible(!self.status.text().is_empty());
    }
    fn error(&self, error: &str) {
        self.status.add_css_class("error");
        self.status.set_visible(true);
        if error.contains("The comment template changed in another client") {
            i18n_ui::bind(
                &self.status,
                "label",
                "The saved template changed. Copy your edits before choosing Cancel and reloading.",
            );
        } else {
            i18n_ui::literal(&self.status, "label", error);
        }
    }
}
impl Settings {
    pub(super) fn connect_templates(self: &Rc<Self>) {
        for (button, action) in [
            (&self.templates.save, 0),
            (&self.templates.restore, 1),
            (&self.templates.cancel, 2),
            (&self.templates.reload, 3),
        ] {
            let weak = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                let Some(ui) = weak.upgrade() else {
                    return;
                };
                let panel = &ui.templates;
                match action {
                    0 => ui.request_templates(true),
                    1 => panel
                        .editor
                        .buffer()
                        .set_text(default_template(panel.locale())),
                    2 => panel.restore_saved(),
                    _ => ui.request_templates(false),
                }
            });
        }
        let weak = Rc::downgrade(self);
        self.templates.language.connect_selected_notify(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.templates.restore_saved();
                ui.templates.refresh();
                ui.update_controls();
            }
        });
        let weak = Rc::downgrade(self);
        self.templates.editor.buffer().connect_changed(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.templates.refresh();
                ui.update_controls();
            }
        });
        self.templates.refresh();
        let weak = Rc::downgrade(self);
        self.stack.connect_visible_child_notify(move |stack| {
            if stack.visible_child_name().as_deref() == Some("comments") {
                if let Some(ui) = weak.upgrade() {
                    if !ui.templates.dirty() {
                        ui.templates
                            .language
                            .set_selected(u32::from(crate::language::current_locale() == "en-US"));
                        ui.request_templates(false);
                    }
                }
            }
        });
    }
    fn request_templates(&self, save: bool) {
        let panel = &self.templates;
        if panel.pending.borrow().is_some() || save != panel.dirty() {
            return;
        }
        let locale = panel.locale();
        let (method, body) = if save {
            let saved = panel.saved.borrow();
            let Some(value) = saved.as_ref() else {
                return;
            };
            (
                reqwest::Method::PATCH,
                Some(
                    json!({"locale":locale,"template":panel.text(),"expectedRevision":value["revisions"][locale]}),
                ),
            )
        } else {
            (reqwest::Method::GET, None)
        };
        panel.serial.set(panel.serial.get().wrapping_add(1));
        let tag = format!("comment-template:{}:{}", self.id, panel.serial.get());
        if self
            .sender
            .try_send(Command::Http {
                tag: tag.clone(),
                method,
                path: TEMPLATE_PATH.into(),
                body,
                document: None,
            })
            .is_err()
        {
            panel.error(&crate::language::tr(
                "Settings request queue is unavailable",
            ));
            return;
        }
        panel.pending.replace(Some(tag));
        panel.refresh();
        self.update_controls();
    }
    pub(crate) fn template_event(&self, tag: &str, result: Result<Value, String>) {
        let panel = &self.templates;
        if panel.pending.borrow().as_deref() != Some(tag) {
            return;
        }
        let saving = panel.saving();
        panel.pending.borrow_mut().take();
        let checked = result.and_then(|value| {
            for locale in ["en-US", "zh-CN"] {
                template_from(&value, locale)?;
                if !value["revisions"][locale]
                    .as_str()
                    .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                {
                    return Err("Invalid template revision".into());
                }
            }
            Ok(value)
        });
        match checked {
            Ok(value) => {
                panel.saved.replace(Some(value));
                panel.restore_saved();
                panel.refresh();
                if saving {
                    i18n_ui::bind(&panel.status, "label", "Saved");
                    panel.status.set_visible(true);
                }
            }
            Err(error) => {
                panel.refresh();
                panel.error(&error);
            }
        }
        self.update_controls();
    }
    pub(crate) fn templates_failed(&self, error: &str) {
        let tag = self.templates.pending.borrow().clone();
        if let Some(tag) = tag {
            self.template_event(&tag, Err(error.into()));
        }
    }
}
