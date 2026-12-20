//! Inline document comments share the session store and the Comments editor.
//! Native coordinates are separate from Web UTF-16 offsets.
use super::{Mode, Reader};
use crate::{
    annotations::{self, Passage},
    protocol::Command,
};
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use serde_json::{json, Value};
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
    sync::Arc,
};
use studio_markdown_native::{flow::Projection, SourceWindow};
use tokio::sync::mpsc;

type Edit = Box<dyn Fn(&str, Passage)>;
type Span = (Range<usize>, Passage);

#[derive(Default)]
pub(super) struct Marks {
    owner: RefCell<String>,
    sender: RefCell<Option<mpsc::Sender<Command>>>,
    edit: RefCell<Option<Edit>>,
    serial: Cell<u64>,
    epoch: Cell<u64>,
    saved: RefCell<Vec<Passage>>,
    view: glib::WeakRef<gtk::TextView>,
    spans: RefCell<Vec<Span>>,
}

const TAG: &str = "studio-document-comment";

impl Marks {
    pub(super) fn clear(&self) {
        self.epoch.set(self.epoch.get().wrapping_add(1));
        self.spans.borrow_mut().clear();
        if let Some(view) = self.view.upgrade() {
            let buffer = view.buffer();
            if let Some(tag) = buffer.tag_table().lookup(TAG) {
                buffer.remove_tag(&tag, &buffer.start_iter(), &buffer.end_iter());
            }
        }
        self.view.set(None);
    }
    fn install(&self, view: &gtk::TextView, spans: Vec<Span>) {
        if spans.is_empty() {
            return;
        }
        let buffer = view.buffer();
        let tag = buffer.tag_table().lookup(TAG).unwrap_or_else(|| {
            let tag = gtk::TextTag::builder()
                .name(TAG)
                .background_rgba(&gdk::RGBA::new(0.98, 0.69, 0.04, 0.24))
                .underline(gtk::pango::Underline::Single)
                .build();
            buffer.tag_table().add(&tag);
            tag
        });
        for (range, _) in &spans {
            buffer.apply_tag(
                &tag,
                &buffer.iter_at_offset(range.start as i32),
                &buffer.iter_at_offset(range.end as i32),
            );
        }
        self.view.set(Some(view));
        self.spans.replace(spans);
    }
}

enum Page {
    Source(SourceWindow, usize),
    Flow(Arc<Projection>),
}

fn number(v: &Value) -> Option<usize> {
    usize::try_from(v.as_u64()?).ok()
}

pub(super) fn source_range(window: &SourceWindow, start: usize, text: &str) -> Option<Value> {
    if !window.projection.is_empty() {
        return None;
    }
    let local = window.text.char_indices().nth(start)?.0;
    if !window.text.get(local..)?.starts_with(text) {
        return None;
    }
    let offset = window.start.checked_add(local)?;
    Some(json!({"kind":"sourceBytes","start":offset,"end":offset.checked_add(text.len())?}))
}

pub(super) fn flow_range(doc: &Projection, range: Range<usize>) -> Option<Value> {
    let first = doc.segments.get(
        doc.segments
            .partition_point(|s| s.characters.end <= range.start),
    )?;
    let base = first.characters.start;
    Some(
        json!({"kind":"flowCharacters","block":first.source.start,"start":range.start.checked_sub(base)?,"end":range.end.checked_sub(base)?}),
    )
}

impl Page {
    fn locate(&self, mark: &Passage) -> Option<Range<usize>> {
        let a = &mark.source["anchor"];
        if !a["readerReference"].is_null() {
            return None;
        }
        let first = number(&a["startLine"]).filter(|&n| n > 0)?;
        let last = number(&a["endLine"]).unwrap_or(first);
        if last < first {
            return None;
        }
        let r = &a["nativeRange"];
        match self {
            Self::Source(w, size) => {
                if !w.projection.is_empty() {
                    return None;
                }
                let bytes = if r["kind"] == "sourceBytes" {
                    number(&r["start"])?.checked_sub(w.start)?
                        ..number(&r["end"])?.checked_sub(w.start)?
                } else {
                    // Legacy line-only records are safe only when the complete
                    // lines are present and the literal occurs exactly once.
                    if !r.is_null()
                        || w.start != 0
                        || w.end != *size
                        || !a["startOffset"].is_null()
                        || !a["endOffset"].is_null()
                    {
                        return None;
                    }
                    let mut lines = w.text.split_inclusive('\n');
                    let start: usize = lines.by_ref().take(first - 1).map(str::len).sum();
                    let len: usize = lines.take(last - first + 1).map(str::len).sum();
                    let block = w.text.get(start..start + len)?;
                    let pos = block.find(&mark.text)?;
                    if block.rfind(&mark.text)? != pos {
                        return None;
                    }
                    start + pos..start + pos + mark.text.len()
                };
                if w.text.get(bytes.clone())? != mark.text {
                    return None;
                }
                let prefix = &w.text[..bytes.start];
                let line = w.line + prefix.bytes().filter(|&b| b == b'\n').count();
                if first != line
                    || last
                        != line
                            + mark
                                .text
                                .strip_suffix('\n')
                                .unwrap_or(&mark.text)
                                .bytes()
                                .filter(|&b| b == b'\n')
                                .count()
                {
                    return None;
                }
                let start = prefix.chars().count();
                Some(start..start + mark.text.chars().count())
            }
            Self::Flow(doc) => {
                if r["kind"] != "flowCharacters" {
                    return None;
                }
                let block = number(&r["block"])?;
                let seg = doc
                    .segments
                    .iter()
                    .find(|s| s.source.start == block && s.source.line == first)?;
                let start = seg.characters.start.checked_add(number(&r["start"])?)?;
                let end = seg.characters.start.checked_add(number(&r["end"])?)?;
                if start >= seg.characters.end
                    || end > doc.characters
                    || end <= start
                    || end - start != mark.text.chars().count()
                {
                    return None;
                }
                let tail = doc
                    .segments
                    .get(doc.segments.partition_point(|s| s.characters.end < end))?;
                if tail.source.end_line != last
                    || !doc
                        .buffer
                        .chars()
                        .skip(start)
                        .take(end - start)
                        .eq(mark.text.chars())
                {
                    return None;
                }
                Some(start..end)
            }
        }
    }
}

impl Reader {
    pub(crate) fn bind_marks(self: &Rc<Self>, sender: mpsc::Sender<Command>, edit: Edit) {
        self.marks.sender.replace(Some(sender));
        self.marks.edit.replace(Some(edit));
        self.bind_mark_view(self.source_view.upcast_ref());
        let weak = Rc::downgrade(self);
        self.widget.connect_map(move |_| {
            if let Some(reader) = weak.upgrade() {
                reader.read_marks()
            }
        });
        let weak = Rc::downgrade(self);
        self.widget.connect_unmap(move |_| {
            if let Some(reader) = weak.upgrade() {
                reader.invalidate_marks()
            }
        });
    }
    fn invalidate_marks(&self) {
        self.marks
            .serial
            .set(self.marks.serial.get().wrapping_add(1));
        self.marks.saved.borrow_mut().clear();
        self.marks.clear();
    }
    pub(crate) fn comment_owner(&self, key: &str) {
        if *self.marks.owner.borrow() != key {
            self.marks.owner.replace(key.to_owned());
            self.read_marks();
        }
    }
    fn read_marks(&self) {
        self.invalidate_marks();
        if !self.widget.is_mapped() || self.marks.owner.borrow().is_empty() {
            return;
        }
        if let Some(sender) = self.marks.sender.borrow().as_ref() {
            // Dialog ids start at one. Zero belongs to the background reader.
            let _ = sender.try_send(Command::Annotations {
                dialog: 0,
                serial: self.marks.serial.get(),
                request: annotations::Request::Read(self.marks.owner.borrow().clone()),
            });
        }
    }
    pub(crate) fn receive_marks(
        self: &Rc<Self>,
        serial: u64,
        reply: Result<annotations::Reply, String>,
    ) {
        if serial != self.marks.serial.get() {
            return;
        }
        if let Ok(annotations::Reply::Snapshot(s)) = reply {
            self.marks
                .saved
                .replace(s.drafts.iter().filter_map(Passage::from_draft).collect());
            self.refresh_marks();
        }
    }

    pub(super) fn refresh_marks(self: &Rc<Self>) {
        self.marks.clear();
        if self.marks.saved.borrow().is_empty() && self.state.borrow().target_mark.is_none() {
            return;
        }
        let state = self.state.borrow();
        let (Some(index), Some(root), Some(path)) = (&state.index, &state.root, &state.path) else {
            return;
        };
        let marks: Vec<_> = self
            .marks
            .saved
            .borrow()
            .iter()
            .filter(|mark| {
                let a = &mark.source["anchor"];
                !index.revision.is_empty()
                    && a["baseHash"] == index.revision
                    && a["root"].as_str() == root.to_str()
                    && a["filePath"].as_str() == path.to_str()
            })
            .cloned()
            .collect();
        if marks.is_empty() && state.target_mark.is_none() {
            return;
        }
        let (view, page) = match state.mode {
            Mode::Preview => {
                let flow = self.flow_preview.borrow();
                let Some(flow) = flow.as_ref() else { return };
                (flow.widget.downgrade(), Page::Flow(flow.document.clone()))
            }
            Mode::Source => {
                let Some(window) = &state.source else { return };
                (
                    self.source_view.upcast_ref::<gtk::TextView>().downgrade(),
                    Page::Source(window.clone(), index.source_bytes),
                )
            }
            Mode::Edit => return,
        };
        let target = state.target_mark.clone();
        let cursor = view.upgrade().map(|v| v.buffer().cursor_position());
        let weak = Rc::downgrade(self);
        let epoch = self.marks.epoch.get();
        glib::MainContext::default().spawn_local(async move {
            let Ok((spans, position)) = gio::spawn_blocking(move || {
                let position = target.as_ref().and_then(|mark| page.locate(mark));
                let spans = marks
                    .into_iter()
                    .filter_map(|mark| Some((page.locate(&mark)?, mark)))
                    .collect::<Vec<_>>();
                (spans, position)
            })
            .await
            else {
                return;
            };
            let (Some(reader), Some(view)) = (weak.upgrade(), view.upgrade()) else {
                return;
            };
            if reader.marks.epoch.get() == epoch {
                reader.marks.install(&view, spans);
                if reader.state.borrow_mut().target_mark.take().is_some() {
                    if let Some(range) = position {
                        reader.state.borrow_mut().comment_notice = None;
                        let buffer = view.buffer();
                        if !buffer.has_selection() && Some(buffer.cursor_position()) == cursor {
                            buffer.place_cursor(&buffer.iter_at_offset(range.start as i32));
                            if reader.state.borrow().mode == Mode::Preview {
                                reader.scroll_flow_after_layout(&view);
                            } else {
                                view.scroll_to_mark(&buffer.get_insert(), 0.1, false, 0.0, 0.0);
                            }
                        }
                    }
                    reader.update();
                }
            }
        });
    }
    fn activate_mark(&self, view: &gtk::TextView, pos: usize) -> bool {
        if self.marks.view.upgrade().as_ref() != Some(view)
            || !view.is_mapped()
            || view.buffer().has_selection()
        {
            return false;
        }
        {
            let s = self.state.borrow();
            if s.busy || s.saving || s.dirty || s.mode == Mode::Edit {
                return false;
            }
        }
        let Some(mark) = self
            .marks
            .spans
            .borrow()
            .iter()
            .filter(|(r, _)| r.contains(&pos))
            .min_by_key(|(r, _)| r.len())
            .map(|(_, mark)| mark.clone())
        else {
            return false;
        };
        let owner = self.marks.owner.borrow().clone();
        if let Some(edit) = self.marks.edit.borrow().as_ref() {
            edit(&owner, mark);
            return true;
        }
        false
    }
    pub(super) fn bind_mark_view(self: &Rc<Self>, view: &gtk::TextView) {
        let click = gtk::GestureClick::new();
        click.set_button(1);
        click.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(self);
        let target = view.downgrade();
        click.connect_released(move |gesture, count, x, y| {
            if count != 1
                || gesture
                    .current_event_state()
                    .intersects(gtk::accelerator_get_default_mod_mask())
            {
                return;
            }
            let (Some(reader), Some(view)) = (weak.upgrade(), target.upgrade()) else {
                return;
            };
            if let Some(i) = crate::text_links::hit(&view, x, y) {
                reader.activate_mark(&view, i);
            }
        });
        view.add_controller(click);
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(self);
        let target = view.downgrade();
        keys.connect_key_pressed(move |_, key, _, state| {
            if matches!(key, gdk::Key::Return | gdk::Key::KP_Enter)
                && !state.intersects(gtk::accelerator_get_default_mod_mask())
            {
                if let (Some(reader), Some(view)) = (weak.upgrade(), target.upgrade()) {
                    if view.has_focus()
                        && reader.activate_mark(&view, view.buffer().cursor_position() as usize)
                    {
                        return glib::Propagation::Stop;
                    }
                }
            }
            glib::Propagation::Proceed
        });
        view.add_controller(keys);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_markdown_native::{flow::Segment, SourceRange};
    fn draft(range: Value) -> Value {
        json!({"id":"one","excerpt":"重复😀","source":{"provider":"document","version":1,
            "anchor":{"root":"/project","filePath":"/project/a.md","baseHash":"rev","startLine":3,"endLine":3,"nativeRange":range}}})
    }
    fn passage(range: Value) -> Passage {
        Passage::from_draft(&draft(range)).unwrap()
    }
    fn window(start: usize) -> SourceWindow {
        let text = "重复😀 and 重复😀\r\n".to_owned();
        SourceWindow {
            start,
            end: start + text.len(),
            line: 3,
            end_line: 3,
            text,
            projection: vec![],
            references: vec![],
        }
    }
    #[test]
    fn source_byte_identity_is_stable_when_a_window_moves() {
        let w = window(100);
        let r = source_range(&w, 8, "重复😀").unwrap();
        assert_eq!(r["start"], 115);
        let mark = passage(r);
        assert_eq!(Page::Source(w.clone(), 200).locate(&mark), Some(8..11));
        let mut shifted = w;
        shifted.text.insert_str(0, "abc\n");
        shifted.line -= 1;
        shifted.start -= 4;
        assert_eq!(Page::Source(shifted, 200).locate(&mark), Some(12..15));
        assert_eq!(Page::Source(window(101), 200).locate(&mark), None);
    }
    #[test]
    fn line_only_marks_require_a_unique_complete_literal() {
        let mut w = window(0);
        w.line = 1;
        w.text.insert_str(0, "\n\n");
        w.end = w.text.len();
        let legacy = passage(Value::Null);
        assert_eq!(Page::Source(w.clone(), w.end).locate(&legacy), None);
        w.text = "\n\nabc 重复😀\n".into();
        w.end = w.text.len();
        assert_eq!(Page::Source(w.clone(), w.end).locate(&legacy), Some(6..9));
        assert_eq!(Page::Source(w.clone(), w.end + 1).locate(&legacy), None);
        assert_eq!(
            Page::Source(w.clone(), w.end).locate(&passage(json!({"kind":"future"}))),
            None
        );
    }
    #[test]
    fn preview_offsets_follow_the_block_and_reject_stale_or_invalid_positions() {
        fn doc(prefix: &str) -> Projection {
            let start = prefix.chars().count();
            let buffer = format!("{prefix}重复😀 and 重复😀");
            let characters = buffer.chars().count();
            Projection {
                buffer,
                characters,
                segments: vec![Segment {
                    characters: start..characters,
                    source: SourceRange {
                        start: 42,
                        end: 80,
                        line: 3,
                        end_line: 3,
                    },
                }],
                ..Default::default()
            }
        }
        let a = doc("abc\n");
        let mark = passage(flow_range(&a, 12..15).unwrap());
        assert_eq!(Page::Flow(Arc::new(a)).locate(&mark), Some(12..15));
        let p = Page::Flow(Arc::new(doc("")));
        assert_eq!(p.locate(&mark), Some(8..11));
        let mut changed = mark;
        changed.text = "different".into();
        assert_eq!(p.locate(&changed), None);
        assert_eq!(
            p.locate(&passage(
                json!({"kind":"flowCharacters","block":42,"start":0,"end":u64::MAX})
            )),
            None
        );
    }
    #[test]
    fn editing_by_identity_keeps_distinct_repeated_passages() {
        let w = window(0);
        let first = draft(source_range(&w, 0, "重复😀").unwrap());
        let second = draft(source_range(&w, 8, "重复😀").unwrap());
        let mark = Passage::from_draft(&first).unwrap();
        let capture = annotations::Capture {
            excerpt: mark.text.clone(),
            source: mark.source.clone(),
        };
        assert!(annotations::same_passage(&first, &capture));
        assert!(!annotations::same_passage(&second, &capture));
        assert!(!mark.matches(&second));
        for k in ["baseHash", "filePath", "root"] {
            let mut changed = first.clone();
            changed["source"]["anchor"][k] = "changed".into();
            assert!(!annotations::same_passage(&changed, &capture));
        }
        let mut renamed = first.clone();
        renamed["id"] = "new".into();
        assert!(!mark.matches(&renamed));
        renamed["id"] = "one".into();
        renamed["note"] = "edited".into();
        assert!(mark.matches(&renamed));
    }
}
