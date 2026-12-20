//! Browser-owned subpage. Transfers outlive an individual visit, never the session.
use super::{button, Browser};
use crate::{i18n_ui, workspace_header};
use adw::prelude::*;
use gtk::{gio, glib};
use std::{path::Path, rc::Rc};
use webkit6::prelude::WebViewExt;

pub(super) struct Downloads {
    pub page: adw::ToolbarView,
    pub back: gtk::Button,
    pub hide: gtk::Button,
    pub clear: gtk::Button,
    list: gtk::ListBox,
    content: gtk::Stack,
    toast: adw::ToastOverlay,
}

impl Downloads {
    pub(super) fn remove(&self, row: &gtk::ListBoxRow) {
        self.list.remove(row);
        if self.list.row_at_index(0).is_none() {
            self.content.set_visible_child_name("empty");
        }
    }
    pub fn new() -> Self {
        let page = adw::ToolbarView::new();
        let header = workspace_header::row();
        let title = workspace_header::label();
        i18n_ui::bind(&title, "label", "Browser · Downloads");
        let icon = crate::studio_icons::glyph("download");
        icon.set_margin_end(6);
        header.append(&icon);
        header.append(&title);
        let hide = button("window-close-symbolic", "Hide browser workspace");
        header.append(&hide);
        page.add_top_bar(&workspace_header::finish(&header));

        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        bar.set_margin_start(12);
        bar.set_margin_end(12);
        bar.set_margin_top(8);
        bar.set_margin_bottom(8);
        let back_content = adw::ButtonContent::builder()
            .icon_name("go-previous-symbolic")
            .build();
        i18n_ui::bind(&back_content, "label", "Back to page");
        let back = gtk::Button::builder()
            .child(&back_content)
            .css_classes(["flat"])
            .build();
        i18n_ui::accessible_label(&back, "Back to page");
        bar.append(&back);
        let space = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        space.set_hexpand(true);
        bar.append(&space);
        let clear = button("edit-clear-all-symbolic", "Clear completed downloads");
        clear.set_sensitive(false);
        bar.append(&clear);
        page.add_top_bar(&bar);

        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .show_separators(true)
            .css_classes(["boxed-list"])
            .margin_start(12)
            .margin_end(12)
            .margin_bottom(12)
            .valign(gtk::Align::Start)
            .build();
        let empty = gtk::Box::new(gtk::Orientation::Vertical, 10);
        empty.set_valign(gtk::Align::Center);
        empty.set_halign(gtk::Align::Center);
        empty.add_css_class("dim-label");
        empty.append(&crate::studio_icons::glyph("download"));
        let message = gtk::Label::builder()
            .css_classes(["heading"])
            .wrap(true)
            .build();
        i18n_ui::bind(&message, "label", "No downloads yet");
        empty.append(&message);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&list)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();
        let toast = adw::ToastOverlay::new();
        let content = gtk::Stack::new();
        content.add_named(&empty, Some("empty"));
        content.add_named(&scroll, Some("records"));
        toast.set_child(Some(&content));
        page.set_content(Some(&toast));
        Self {
            page,
            back,
            hide,
            list,
            content,
            clear,
            toast,
        }
    }
}

#[derive(Clone)]
pub(super) struct Record {
    pub row: gtk::ListBoxRow,
    pub name: gtk::Label,
    pub detail: gtk::Label,
    pub cancel: gtk::Button,
    pub reveal: gtk::Button,
    pub remove: gtk::Button,
}
impl Record {
    pub fn new(owner: &Rc<Browser>) -> Self {
        let row = gtk::ListBoxRow::builder()
            .activatable(false)
            .selectable(false)
            .build();
        let body = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        body.set_margin_start(12);
        body.set_margin_end(8);
        body.set_margin_top(10);
        body.set_margin_bottom(10);
        let name = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::Middle)
            .single_line_mode(true)
            .build();
        name.set_text(&crate::language::tr("Download"));
        let detail = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .css_classes(["caption", "dim-label"])
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .single_line_mode(true)
            .build();
        i18n_ui::bind(&detail, "label", "Choose a download destination…");
        let identity = gtk::Box::new(gtk::Orientation::Vertical, 3);
        for label in [&name, &detail] {
            label
                .bind_property("label", label, "tooltip-text")
                .sync_create()
                .build();
            identity.append(label);
        }
        body.append(&identity);
        let cancel = button("process-stop-symbolic", "Cancel download");
        let action = |icon, label: &str| {
            let button = gtk::Button::builder()
                .child(&crate::studio_icons::glyph(icon))
                .css_classes(["flat", "studio-icon"])
                .valign(gtk::Align::Center)
                .build();
            i18n_ui::bind(&button, "tooltip-text", label);
            i18n_ui::accessible_label(&button, label);
            button
        };
        let reveal = action("session-files", "Show in Files");
        let remove = action("remove", "Remove download record");
        for b in [&cancel, &reveal, &remove] {
            body.append(b);
        }
        reveal.set_visible(false);
        remove.set_visible(false);
        let weak = Rc::downgrade(owner);
        let item = row.downgrade();
        remove.connect_clicked(move |_| {
            if let (Some(browser), Some(row)) = (weak.upgrade(), item.upgrade()) {
                browser.clear_downloads(Some(&row));
            }
        });
        row.set_child(Some(&body));
        owner.download_page.list.prepend(&row);
        owner
            .download_page
            .content
            .set_visible_child_name("records");
        Self {
            row,
            name,
            detail,
            cancel,
            reveal,
            remove,
        }
    }

    pub fn finish(&self, browser: &Browser, result: Result<(std::path::PathBuf, u64), String>) {
        self.cancel.set_visible(false);
        self.remove.set_visible(true);
        match result {
            Ok((path, bytes)) => {
                i18n_ui::bind_format(
                    &self.detail,
                    "label",
                    "Saved · {size}",
                    &[("size", &glib::format_size(bytes))],
                );
                self.reveal.set_visible(true);
                let parent = browser.parent.clone();
                let overlay = browser.download_page.toast.downgrade();
                self.reveal.connect_clicked(move |button| {
                    if let Some(window) = parent.upgrade() {
                        reveal_file(&window, &path, button, &overlay);
                    }
                });
            }
            Err(error)
                if matches!(
                    error.as_str(),
                    "Download cancelled"
                        | "The download destination already exists"
                        | "Choose an absolute local download path"
                ) =>
            {
                i18n_ui::bind(&self.detail, "label", &error)
            }
            Err(error) => i18n_ui::bind_format(
                &self.detail,
                "label",
                "Download stopped: {error}",
                &[("error", &error)],
            ),
        }
        if self.row.parent().is_some() {
            browser.download_page.clear.set_sensitive(true);
        }
    }
}

fn reveal_file(
    window: &adw::ApplicationWindow,
    path: &Path,
    button: &gtk::Button,
    overlay: &glib::WeakRef<adw::ToastOverlay>,
) {
    let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(path)));
    launcher.set_writable(false);
    button.set_sensitive(false);
    let weak = button.downgrade();
    let toast = overlay.clone();
    launcher.open_containing_folder(Some(window), gio::Cancellable::NONE, move |result| {
        if let Some(button) = weak.upgrade() {
            button.set_sensitive(true);
            if let (Err(error), Some(overlay)) = (result, toast.upgrade()) {
                let message = crate::language::format(
                    "Could not show file: {error}",
                    &[("error", &error.to_string())],
                );
                let notice = adw::Toast::new(&message);
                notice.set_use_markup(false);
                overlay.add_toast(notice);
            }
        }
    });
}

impl Browser {
    pub(super) fn show_downloads(&self) {
        self.widget.set_visible_child_name("downloads");
        self.download_page.back.grab_focus();
    }
    pub(super) fn return_to_page(&self) {
        self.widget.set_visible_child_name("page");
        if self.resume_address() {
            return;
        }
        if let Some(web) = self.active().filter(|w| w.uri().is_some()) {
            web.grab_focus();
        } else {
            self.address.grab_focus();
        }
    }
    fn clear_downloads(&self, only: Option<&gtk::ListBoxRow>) {
        let mut removed = Vec::new();
        self.downloads.borrow_mut().retain(|t| {
            let discard = t.complete.get() && only.is_none_or(|row| *row == t.record.row);
            if discard {
                removed.push(t.record.row.clone());
            }
            !discard
        });
        for row in removed {
            self.download_page.remove(&row);
        }
        self.download_page
            .clear
            .set_sensitive(self.downloads.borrow().iter().any(|t| t.complete.get()));
        self.download_page.back.grab_focus();
    }
    pub(super) fn connect_downloads(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.download_page.back.connect_clicked(move |_| {
            if let Some(browser) = weak.upgrade() {
                browser.return_to_page();
            }
        });
        let weak = Rc::downgrade(self);
        self.download_page.clear.connect_clicked(move |_| {
            if let Some(browser) = weak.upgrade() {
                browser.clear_downloads(None);
            }
        });
    }
}
