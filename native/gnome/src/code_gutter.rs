//! Line numbers are painted inside each fence in buffer coordinates. The
//! selectable projection (including child anchors) stays byte-for-byte intact.
use gtk::{pango, prelude::*};
use studio_markdown_native::syntax::{Block, Page};

const PAD: i32 = 10;

pub struct Inset {
    font: gtk::TextTag,
    margin: gtk::TextTag,
}

impl Inset {
    pub fn attach(view: &gtk::TextView, page: &Page, font: gtk::TextTag) -> Option<Self> {
        let count = page
            .blocks
            .iter()
            .map(|b| b.lines.len())
            .max()
            .filter(|n| *n != 0)?;
        let buffer = view.buffer();
        // This tag accumulates with any existing list/quote indentation.
        // Only the source range receives it. The control above keeps the
        // same width and position as surrounding text and tables.
        let margin = gtk::TextTag::builder().accumulative_margin(true).build();
        buffer.tag_table().add(&margin);
        for block in &page.blocks {
            if !block.characters.is_empty() {
                buffer.apply_tag(
                    &margin,
                    &buffer.iter_at_offset(block.characters.start as i32),
                    &buffer.iter_at_offset(block.characters.end as i32),
                );
            }
        }
        let view_ref = view.downgrade();
        let digits = count.to_string().len();
        let inset = margin.clone();
        let measure = move |tag: &gtk::TextTag| {
            let Some(view) = view_ref.upgrade() else {
                return;
            };
            let layout = number_layout(&view, tag);
            // Use tabular digits and allow fallback fonts with wider glyphs.
            let digit = (0..=9)
                .map(|n| {
                    layout.set_text(&n.to_string());
                    layout.pixel_size().0
                })
                .max()
                .unwrap();
            let width = 2 * PAD + digit * digits as i32;
            if inset.left_margin() != width {
                inset.set_left_margin(width);
            }
        };
        measure(&font);
        font.connect_font_desc_notify(measure);
        Some(Self { font, margin })
    }

    pub fn width(&self) -> i32 {
        self.margin.left_margin()
    }

    pub fn paint(
        &self,
        view: &gtk::TextView,
        snapshot: &gtk::Snapshot,
        block: &Block,
        left: i32,
        visible: std::ops::RangeInclusive<usize>,
        mut ink: gtk::gdk::RGBA,
    ) {
        let label = number_layout(view, &self.font);
        let buffer = view.buffer();
        let area = view.visible_rect();
        ink.set_alpha(ink.alpha() * 0.68);
        let skip = block
            .lines
            .partition_point(|offset| offset < visible.start())
            .saturating_sub(1);
        for (number, offset) in block.lines.iter().enumerate().skip(skip) {
            if offset > visible.end() {
                break;
            }
            let r = view.iter_location(&buffer.iter_at_offset(*offset as i32));
            if r.y() + r.height() <= area.y() || r.y() >= area.y() + area.height() {
                continue;
            }
            label.set_text(&(number + 1).to_string());
            let (w, h) = label.pixel_size();
            let x = left + self.width() - PAD - w;
            let y = r.y() + (r.height() - h) / 2;
            snapshot.save();
            snapshot.translate(&gtk::graphene::Point::new(x as f32, y as f32));
            snapshot.append_layout(&label, &ink);
            snapshot.restore();
        }
    }
}

fn number_layout(view: &gtk::TextView, tag: &gtk::TextTag) -> pango::Layout {
    let layout = view.create_pango_layout(None);
    layout.set_font_description(tag.font_desc().as_ref());
    let attrs = pango::AttrList::new();
    attrs.insert(pango::AttrFontFeatures::new("tnum"));
    layout.set_attributes(Some(&attrs));
    layout
}
