//! Presentation for recycled Files rows; model values stay literal.
use super::*;
pub(super) fn present(
    data: &Data,
    root: bool,
    icon: &gtk::Image,
    label: &gtk::Label,
    size: &gtk::Label,
) {
    match data {
        Data::Entry(e) => {
            use crate::workspace_navigation::FileView;
            use i18n_ui::Part;
            let mut details = Vec::new();
            let glyph = if e.kind == "directory" {
                "folder-symbolic"
            } else {
                let path = std::path::Path::new(&e.name);
                let (icon, kind) = match FileView::for_path(path) {
                    FileView::Markdown => ("x-office-document-symbolic", Part::literal("Markdown")),
                    FileView::Pdf => ("x-office-document-symbolic", Part::literal("PDF")),
                    FileView::Epub => ("x-office-document-symbolic", Part::literal("EPUB")),
                    FileView::Image => ("image-x-generic-symbolic", Part::message("Image", &[])),
                    FileView::Table => (
                        "x-office-spreadsheet-symbolic",
                        Part::literal(
                            path.extension()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_ascii_uppercase(),
                        ),
                    ),
                    FileView::Source => {
                        ("text-x-generic-symbolic", Part::message("Source code", &[]))
                    }
                };
                details.push(kind);
                icon
            };
            icon.set_icon_name(Some(glyph));
            if root && e.path.is_empty() {
                i18n_ui::bind(label, "label", "Project");
            } else if root && e.read_only {
                // Only synthetic shared roots have this prefix;
                // ordinary files with the same name stay literal.
                if let Some(name) = e.name.strip_prefix("Shared · ") {
                    i18n_ui::bind_format(label, "label", "Shared · {name}", &[("name", name)]);
                } else {
                    i18n_ui::literal(label, "label", &e.name);
                }
            } else {
                i18n_ui::literal(label, "label", &e.name);
            }
            i18n_ui::literal(label, "tooltip-text", &e.path);
            if let Some(bytes) = e.size {
                details.push(Part::literal(if bytes < 1000 {
                    format!("{bytes} B")
                } else {
                    glib::format_size(bytes).to_string()
                }));
            }
            if e.read_only {
                details.push(Part::message("Read only", &[]));
            }
            if details.is_empty() {
                i18n_ui::literal(size, "label", "");
            } else {
                i18n_ui::bind_parts(size, "label", details, " · ");
            }
        }
        Data::More { .. } => {
            icon.set_icon_name(Some("view-more-symbolic"));
            i18n_ui::bind(label, "label", "Load more files");
            i18n_ui::literal(label, "tooltip-text", "");
            i18n_ui::literal(size, "label", "");
        }
        Data::Notice { message, error, .. } => {
            icon.set_icon_name(Some("dialog-information-symbolic"));
            for property in ["label", "tooltip-text"] {
                if let Some(error) = error {
                    i18n_ui::bind_format(label, property, message, &[("error", error)]);
                } else {
                    i18n_ui::bind(label, property, message);
                }
            }
            i18n_ui::literal(size, "label", "");
        }
    }
}
