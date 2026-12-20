//! Embedded Web Studio geometry. Render each monochrome mask once at device
//! scale and tint it with the current GTK foreground, including hover/contrast.
use gtk::{cairo, prelude::*};
use std::{cell::RefCell, collections::HashMap};
thread_local! {
    static MASKS: RefCell<HashMap<(&'static str,i32),cairo::ImageSurface>>=RefCell::new(HashMap::new());
}
fn svg(name: &str) -> &'static [u8] {
    match name {
        "activity-completed" => {
            include_bytes!("../data/studio-icons/activity-completed-symbolic.svg")
        }
        "activity-failed" => include_bytes!("../data/studio-icons/activity-failed-symbolic.svg"),
        "map-current" => br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><circle cx="8" cy="8" r="5"/></svg>"#,
        "chevron-down" => include_bytes!("../data/studio-icons/chevron-down-symbolic.svg"),
        "chevron-right" => include_bytes!("../data/studio-icons/chevron-right-symbolic.svg"),
        "conversation-question-arrow" => {
            include_bytes!("../data/studio-icons/conversation-question-arrow-symbolic.svg")
        }
        "conversation-response-circle" => {
            include_bytes!("../data/studio-icons/conversation-response-circle-symbolic.svg")
        }
        "archive" => include_bytes!("../data/studio-icons/archive-symbolic.svg"),
        "download" => include_bytes!("../data/studio-icons/download-symbolic.svg"),
        "remove" => include_bytes!("../data/studio-icons/remove-symbolic.svg"),
        "message-copy" => include_bytes!("../data/studio-icons/message-copy-symbolic.svg"),
        "message-favorite" => include_bytes!("../data/studio-icons/message-favorite-symbolic.svg"),
        "message-fork" => include_bytes!("../data/studio-icons/message-fork-symbolic.svg"),
        "session-comments" => include_bytes!("../data/studio-icons/session-comments-symbolic.svg"),
        "session-favorites" => {
            include_bytes!("../data/studio-icons/session-favorites-symbolic.svg")
        }
        "session-files" => include_bytes!("../data/studio-icons/session-files-symbolic.svg"),
        "session-git-review" => {
            include_bytes!("../data/studio-icons/session-git-review-symbolic.svg")
        }
        "session-more" => include_bytes!("../data/studio-icons/session-more-symbolic.svg"),
        "session-resources" => {
            include_bytes!("../data/studio-icons/session-resources-symbolic.svg")
        }
        "session-search" => include_bytes!("../data/studio-icons/session-search-symbolic.svg"),
        "session-terminal" => include_bytes!("../data/studio-icons/session-terminal-symbolic.svg"),

        "workspace-home" => include_bytes!("../data/studio-icons/workspace-home-symbolic.svg"),
        _ => unreachable!("unknown built-in icon"),
    }
}
pub fn glyph(name: &'static str) -> gtk::DrawingArea {
    draw_glyph(name, None)
}

/// The message may wrap, start with a large heading or use a different font
/// from the shell. Place the existing mask at the first Pango line's ink center
/// without measuring, resizing or invalidating a virtualized transcript row.
pub fn message_glyph(name: &'static str, label: &gtk::Label) -> gtk::DrawingArea {
    let marker = draw_glyph(name, Some(label.downgrade()));
    marker.set_valign(gtk::Align::Fill);
    marker
}

fn draw_glyph(
    name: &'static str,
    first_line: Option<gtk::glib::WeakRef<gtk::Label>>,
) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(16)
        .content_height(16)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .can_target(false)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    // Moving to a HiDPI monitor can keep the same logical allocation.
    // Invalidate GTK's cached drawing node so it requests the new mask.
    area.connect_scale_factor_notify(|area| area.queue_draw());
    area.set_draw_func(move |area, cr, width, height| {
        let scale = area.scale_factor().clamp(1, 4);
        MASKS.with_borrow_mut(|masks| {
            let mask = masks.entry((name, scale)).or_insert_with(|| {
                let tree = resvg::usvg::Tree::from_data(svg(name), &Default::default())
                    .expect("static SVG");
                let size = 16 * scale;
                let mut pixels = resvg::tiny_skia::Pixmap::new(size as u32, size as u32).unwrap();
                resvg::render(
                    &tree,
                    resvg::tiny_skia::Transform::from_scale(scale as f32, scale as f32),
                    &mut pixels.as_mut(),
                );
                let alpha = pixels
                    .data()
                    .chunks_exact(4)
                    .map(|p| p[3])
                    .collect::<Vec<_>>();
                let mask = cairo::ImageSurface::create_for_data(
                    alpha,
                    cairo::Format::A8,
                    size,
                    size,
                    size,
                )
                .unwrap();
                mask.set_device_scale(scale.into(), scale.into());
                mask
            });
            let ink = area.color();
            cr.set_source_rgba(
                ink.red().into(),
                ink.green().into(),
                ink.blue().into(),
                ink.alpha().into(),
            );
            let top = first_line
                .as_ref()
                .and_then(|weak| {
                    let label = weak.upgrade()?;
                    let (ink, logical) = label.layout().iter().line_extents();
                    let rect = if ink.height() > 0 { ink } else { logical };
                    let center = label.layout_offsets().1 as f32
                        + (rect.y() as f32 + 0.5 * rect.height() as f32) / gtk::pango::SCALE as f32;
                    let point =
                        label.compute_point(area, &gtk::graphene::Point::new(0., center))?;
                    Some((point.y().round() as i32 - 8).clamp(0, (height - 16).max(0)))
                })
                .unwrap_or((height - 16) / 2);
            let _ = cr.mask_surface(&*mask, ((width - 16) / 2).into(), top.into());
        });
    });
    area
}
pub fn button(name: &'static str, label: &str, action: &str) -> gtk::Button {
    let button = gtk::Button::builder()
        .child(&glyph(name))
        .action_name(action)
        .css_classes(["flat", "studio-icon"])
        .build();
    crate::i18n_ui::bind(&button, "tooltip-text", label);
    crate::i18n_ui::accessible_label(&button, label);
    button
}
