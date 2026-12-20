//! Flat, virtualized conversation blocks; no HTML or nested message DOM.
use crate::{
    content_widgets::{self, OpenLink, Styles},
    i18n_ui::{self, UiText},
    model::Item,
};
use adw::prelude::*;
use gtk::{gio, glib};
use std::{cell::RefCell, rc::Rc, sync::Arc};
use studio_markdown_native::{BlockKind, Cell as MarkdownCell};
pub type FavoriteAction = Rc<dyn Fn(Arc<Item>, Option<String>)>;
pub type CommentAction = Rc<dyn Fn(Arc<Item>, Option<String>)>;
#[path = "chat_comment_selection.rs"]
mod comment_selection;

#[cfg(debug_assertions)]
pub struct StreamProbe {
    rows: Vec<glib::BoxedAnyObject>,
    table: Rc<Table>,
    paragraph: gtk::TextView,
    offset: i32,
    selection: (i32, i32),
}
#[cfg(debug_assertions)]
impl StreamProbe {
    pub fn verify(&self, store: &gio::ListStore, current: &Arc<Item>) -> Result<(), String> {
        for object in &self.rows {
            let row = object.borrow::<Row>();
            if !Arc::ptr_eq(&row.item, current)
                || !Arc::ptr_eq(&row.latest.borrow(), current)
                || !(0..store.n_items())
                    .any(|i| store.item(i).as_ref() == Some(object.upcast_ref()))
            {
                return Err("A streaming block or its action lost the current message".into());
            }
        }
        if self.table.state.borrow().row != 50
            || self.table.state.borrow().widths.get(&0) != Some(&315)
            || self.table.state.borrow().wrap
        {
            return Err("Streaming reset table reading controls".into());
        }
        let b = self.paragraph.buffer();
        if !self.paragraph.is_mapped()
            || (self.paragraph.visible_rect().y() - self.offset).abs() > 2
            || b.cursor_position() != self.selection.0
            || b.iter_at_mark(&b.selection_bound()).offset() != self.selection.1
        {
            return Err(format!(
                "Streaming paragraph mapped={}, offset {} -> {}, selection {:?} -> {:?}",
                self.paragraph.is_mapped(),
                self.offset,
                self.paragraph.visible_rect().y(),
                self.selection,
                (
                    b.cursor_position(),
                    b.iter_at_mark(&b.selection_bound()).offset()
                )
            ));
        }
        Ok(())
    }
}
#[cfg(debug_assertions)]
pub async fn stream_probe(
    store: &gio::ListStore,
    jump: impl Fn(u32),
) -> Result<StreamProbe, String> {
    let mut rows = Vec::new();
    let mut table = None;
    let mut paragraph = None;
    for i in 0..store.n_items() {
        let object = store
            .item(i)
            .and_downcast::<glib::BoxedAnyObject>()
            .unwrap();
        let row = object.borrow::<Row>();
        if row.item.id == "stream-assistant" {
            if let Part::Block(index) = row.part {
                if index < 5 {
                    rows.push(object.clone());
                }
                if matches!(
                    &row.item.rich.as_ref().unwrap().rows[index].block.kind,
                    BlockKind::Table { .. }
                ) {
                    jump(i);
                    table = Some(row.table.clone());
                }
                if index == 1 {
                    paragraph = Some((i, row.paragraph.clone()));
                }
            }
        }
    }
    let table = table.ok_or("Streaming table missing")?;
    let start = std::time::Instant::now();
    while table.borrow().live.upgrade().is_none() {
        if start.elapsed() > std::time::Duration::from_secs(5) {
            return Err("Streaming table is not mapped".into());
        }
        glib::timeout_future(std::time::Duration::from_millis(20)).await;
    }
    let table = table.borrow().live.upgrade().unwrap();
    table.next.emit_clicked();
    table.wrap.set_active(false);
    table
        .view
        .columns()
        .item(0)
        .and_downcast::<gtk::ColumnViewColumn>()
        .unwrap()
        .set_fixed_width(315);
    let (index, paragraph) = paragraph.ok_or("Streaming paragraph missing")?;
    jump(index);
    let start = std::time::Instant::now();
    while paragraph.smoke_view().is_none_or(|p| !p.is_mapped()) {
        if start.elapsed() > std::time::Duration::from_secs(5) {
            return Err("Streaming paragraph is not mapped".into());
        }
        glib::timeout_future(std::time::Duration::from_millis(20)).await;
    }
    let paragraph = paragraph.smoke_view().unwrap();
    let b = paragraph.buffer();
    let a = b.iter_at_offset(b.char_count() / 2);
    let z = b.iter_at_offset(a.offset() + 10);
    b.select_range(&a, &z);
    paragraph.scroll_to_mark(&b.get_insert(), 0.0, true, 0.0, 0.25);
    glib::timeout_future(std::time::Duration::from_millis(200)).await;
    Ok(StreamProbe {
        rows,
        table,
        offset: paragraph.visible_rect().y(),
        selection: (a.offset(), z.offset()),
        paragraph,
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    Summary,
    Header,
    Plain,
    Block(usize),
    Attachment(usize),
    Actions,
}
#[derive(Default)]
struct TableState {
    widths: std::collections::HashMap<usize, i32>,
    row: usize,
    columns: Vec<usize>,
    wrap: bool,
    pending_row: Option<usize>,
    live: std::rc::Weak<Table>,
}
// Keep disclosure state in the model across recycling and streamed updates.
// Only the mounted summary owns a button. Search can expand offscreen items.
#[derive(Default)]
struct Disclosure {
    open: std::cell::Cell<bool>,
    button: RefCell<glib::WeakRef<gtk::ToggleButton>>,
}
impl Disclosure {
    fn reveal(&self) {
        self.open.set(true);
        if let Some(button) = self.button.borrow().upgrade() {
            button.set_active(true);
        }
    }
}
#[path = "chat_activity.rs"]
mod groups;
use groups::Group;

fn activity(item: &Item) -> bool {
    item.details.is_some()
        && item.rich.is_none()
        && item.images.is_empty()
        && !matches!(
            item.activity_kind,
            crate::activity_details::Kind::UserShell | crate::activity_details::Kind::Plan
        )
}
fn ordinary(item: &Item) -> bool {
    matches!(item.role.as_str(), "You" | "Assistant")
        && item.origin.is_none()
        && item.details.is_none()
        && item.status.is_none()
        && item.output.is_none()
        && !item.truncated
        && (!item.body.is_empty() || !item.images.is_empty())
}
pub struct Row {
    group: Option<Rc<Group>>,
    disclosure: Option<Rc<Disclosure>>,
    pub item: Arc<Item>,
    latest: Rc<RefCell<Arc<Item>>>,
    pub part: Part,
    table: Rc<RefCell<TableState>>,
    paragraph: Rc<content_widgets::ParagraphState>,
}
impl Row {
    fn new(item: Arc<Item>, part: Part) -> Self {
        Self {
            group: None,
            disclosure: (part == Part::Header && activity(&item))
                .then(|| Rc::new(Disclosure::default())),
            latest: Rc::new(RefCell::new(item.clone())),
            item,
            part,
            paragraph: Rc::new(content_widgets::ParagraphState::default()),
            table: Rc::new(RefCell::new(TableState {
                wrap: true,
                ..Default::default()
            })),
        }
    }
}
pub fn parts(item: &Item) -> impl Iterator<Item = Part> {
    let rows = item.rich.as_ref().map_or(0, |content| content.rows.len());
    std::iter::once(Part::Header)
        .chain((rows == 0 && !item.body.is_empty() && !activity(item)).then_some(Part::Plain))
        .chain((0..rows).map(Part::Block))
        .chain((0..item.images.len()).map(Part::Attachment))
        .chain((ordinary(item) && item.role == "Assistant").then_some(Part::Actions))
}
pub fn reconcile(store: &gio::ListStore, items: &[Arc<Item>]) {
    reconcile_turns(store, items, None);
}

pub fn reconcile_turns(store: &gio::ListStore, items: &[Arc<Item>], active_turn: Option<&str>) {
    // Stable immutable blocks keep widgets alive and refresh their action's
    // current-message handle. Independently parsed history can instead rebind
    // value-equal blocks while retaining the table/paragraph reading state.
    let old = store.n_items() as usize;
    let mut first = 0;
    let mut prefix = 0;
    for run in groups::runs(items) {
        let Some(object) = store
            .item(first as u32)
            .and_downcast::<glib::BoxedAnyObject>()
        else {
            break;
        };
        let row = object.borrow::<Row>();
        let count = if let Some(group) = &row.group {
            if !group.matches(run, active_turn) {
                break;
            }
            group.len()
        } else {
            if run.len() != 1 || row.part != Part::Header || !Arc::ptr_eq(&row.item, &run[0]) {
                break;
            }
            parts(&run[0]).count()
        };
        if first + count > old {
            break;
        }
        first += count;
        prefix += run.len();
    }
    if prefix == items.len() {
        if first < old {
            store.splice(
                first as u32,
                (old - first) as u32,
                &[] as &[glib::BoxedAnyObject],
            );
        }
        return;
    }
    // Only inspect the changed suffix. Streaming/appending a new reply keeps
    // the unchanged prefix and its widgets entirely out of reconciliation.
    let mut summaries = std::collections::HashMap::new();
    let mut groups =
        std::collections::HashMap::<(String, String, String), Vec<glib::BoxedAnyObject>>::new();
    let mut skip = 0;
    for index in first..old {
        if skip > 0 {
            skip -= 1;
            continue;
        }
        let object = store
            .item(index as u32)
            .and_downcast::<glib::BoxedAnyObject>()
            .unwrap();
        let key = {
            let row = object.borrow::<Row>();
            (
                row.item.id.clone(),
                row.item.turn_id.clone(),
                row.item.role.clone(),
            )
        };
        let grouped = object.borrow::<Row>().group.clone();
        if let Some(group) = grouped {
            skip = group.len() - 1;
            summaries.insert(key, object);
        } else {
            groups.entry(key).or_default().push(object);
        }
    }
    let mut tail = Vec::new();
    for run in groups::runs(&items[prefix..]) {
        let item = &run[0];
        let key = (item.id.clone(), item.turn_id.clone(), item.role.clone());
        let summary = summaries.remove(&key);
        if run.len() > 1 {
            let previous = summary
                .as_ref()
                .and_then(|o| o.borrow::<Row>().group.clone());
            if let Some(group) = previous.as_ref().filter(|g| g.matches(run, active_turn)) {
                tail.push(summary.unwrap());
                group.append_visible(&mut tail);
                continue;
            }
            let expanded = previous.as_ref().is_some_and(|g| g.is_open())
                || groups.get(&key).into_iter().flatten().any(|o| {
                    o.borrow::<Row>()
                        .disclosure
                        .as_ref()
                        .is_some_and(|d| d.open.get())
                });
            let group = Group::new(store, run, active_turn, expanded, previous.as_deref());
            let mut row = Row::new(item.clone(), Part::Summary);
            row.group = Some(group.clone());
            tail.push(glib::BoxedAnyObject::new(row));
            group.append_visible(&mut tail);
            continue;
        }
        let previous = groups.remove(&key).unwrap_or_default();
        let equal = previous
            .first()
            .is_some_and(|object| object.borrow::<Row>().item == *item);
        let mut previous = previous
            .into_iter()
            .map(|object| {
                let part = object.borrow::<Row>().part;
                (part, object)
            })
            .collect::<std::collections::HashMap<_, _>>();
        for part in parts(item) {
            if let Some(object) = previous.remove(&part) {
                let row = object.borrow::<Row>();
                if Arc::ptr_eq(&row.item, item)
                    && row.disclosure.is_some() == (part == Part::Header && activity(item))
                {
                    drop(row);
                    tail.push(object);
                    continue;
                }
                if part == Part::Header && activity(item) && row.disclosure.is_some() {
                    let mut fresh = Row::new(item.clone(), part);
                    fresh.disclosure = row.disclosure.clone();
                    tail.push(glib::BoxedAnyObject::new(fresh));
                    continue;
                }
                let retained = equal
                    || match part {
                        Part::Block(index) => item
                            .rich
                            .as_ref()
                            .zip(row.item.rich.as_ref())
                            .is_some_and(|(new, old)| new.retain_state(old, index)),
                        _ => false,
                    };
                let stable = match part {
                    Part::Block(index) => {
                        item.rich
                            .as_ref()
                            .zip(row.item.rich.as_ref())
                            .is_some_and(|(a, b)| {
                                a.rows
                                    .get(index)
                                    .zip(b.rows.get(index))
                                    .is_some_and(|(a, b)| Arc::ptr_eq(a, b))
                            })
                            && row.item.origin == item.origin
                            && row.item.images == item.images
                    }
                    _ => false,
                };
                if stable {
                    row.latest.replace(item.clone());
                    drop(row);
                    object.borrow_mut::<Row>().item = item.clone();
                    tail.push(object);
                    continue;
                }
                if retained {
                    tail.push(glib::BoxedAnyObject::new(Row {
                        group: None,
                        disclosure: None,
                        latest: Rc::new(RefCell::new(item.clone())),
                        item: item.clone(),
                        part,
                        table: row.table.clone(),
                        paragraph: row.paragraph.clone(),
                    }));
                    continue;
                }
            }
            let row = Row::new(item.clone(), part);
            if let Some(disclosure) = &row.disclosure {
                if summary.as_ref().is_some_and(|s| {
                    s.borrow::<Row>()
                        .group
                        .as_ref()
                        .is_some_and(|g| g.is_open())
                }) {
                    disclosure.open.set(true);
                }
            }
            tail.push(glib::BoxedAnyObject::new(row));
        }
    }
    // Retained block objects are anchors. Splice only changed gaps so GTK keeps
    // mapped paragraphs, tables and running diagram jobs alive during a stream.
    let old_objects = (first..old)
        .map(|i| {
            store
                .item(i as u32)
                .and_downcast::<glib::BoxedAnyObject>()
                .unwrap()
        })
        .collect::<Vec<_>>();
    let positions = old_objects
        .iter()
        .enumerate()
        .map(|(i, o)| (o.clone(), i))
        .collect::<std::collections::HashMap<_, _>>();
    let (mut previous, mut next, mut at) = (0, 0, first);
    for (index, object) in tail.iter().enumerate() {
        if let Some(&position) = positions.get(object).filter(|&&p| p >= previous) {
            if previous != position || next != index {
                store.splice(at as u32, (position - previous) as u32, &tail[next..index]);
            }
            at += index - next + 1;
            previous = position + 1;
            next = index + 1;
        }
    }
    if previous != old_objects.len() || next != tail.len() {
        store.splice(
            at as u32,
            (old_objects.len() - previous) as u32,
            &tail[next..],
        );
    }
}

/// Open a collapsed run before resolving row indices. Original items remain
/// separate rows so the native list can virtualize even a long tool sequence.
pub fn reveal_item(store: &gio::ListStore, id: &str, turn: Option<&str>) -> Option<u32> {
    reveal_matching(store, |item| {
        item.id == id && turn.is_none_or(|t| t == item.turn_id)
    })
}
fn reveal_matching(store: &gio::ListStore, matches: impl Fn(&Item) -> bool) -> Option<u32> {
    for index in 0..store.n_items() {
        let object = store.item(index).and_downcast::<glib::BoxedAnyObject>()?;
        let row = object.borrow::<Row>();
        if let Some(group) = &row.group {
            if let Some(offset) = group.header_offset(&matches) {
                let group = group.clone();
                drop(row);
                group.set_open(true);
                return Some(index + 1 + offset);
            }
        } else if row.part == Part::Header && matches(&row.item) {
            return Some(index);
        }
    }
    None
}

pub fn locate(store: &gio::ListStore, hit: &crate::session_search::Occurrence) -> Option<u32> {
    // Validate source before expanding, even when a reload reused the IDs.
    let first = reveal_matching(store, |item| {
        item.id == hit.item_id
            && item.turn_id == hit.turn_id
            && hit.source.as_ref().is_none_or(|range| {
                item.body
                    .get(range.clone())
                    .is_some_and(|s| Some(s) == hit.snippet.get(hit.highlight.clone()))
            })
    })?;
    let mut header = None;
    for index in first..store.n_items() {
        let object = store.item(index).and_downcast::<glib::BoxedAnyObject>()?;
        let row = object.borrow::<Row>();
        if row.item.id != hit.item_id || row.item.turn_id != hit.turn_id {
            break;
        }
        if row.part == Part::Header {
            if let Some(disclosure) = &row.disclosure {
                disclosure.reveal();
            }
            header = Some(index);
        }
        if row.part == Part::Plain
            || hit
                .block
                .is_some_and(|block| row.part == Part::Block(block))
        {
            if let Some(page) = hit.paragraph_page {
                if let Some(range) = &hit.paragraph_range {
                    row.paragraph.focus(page, range.clone());
                } else {
                    row.paragraph.select(page);
                }
            } else if let Part::Block(index) = row.part {
                if row.item.rich.as_ref().is_some_and(|content| {
                    match &content.rows[index].block.kind {
                        BlockKind::Paragraph(text) | BlockKind::Heading { content: text, .. } => {
                            text.attributes.is_some()
                        }
                        _ => false,
                    }
                }) {
                    row.paragraph.source_match();
                }
            }
            if let Some(target) = hit.table_row {
                let state = row.table.borrow();
                let size = (512 / state.columns.len().max(1)).clamp(1, 50);
                let page = target / size * size;
                let live = state.live.upgrade();
                drop(state);
                row.table.borrow_mut().row = page;
                row.table.borrow_mut().pending_row = Some(target);
                if let Some(table) = live {
                    table.page(page);
                    table.focus_target();
                }
            }
            return Some(index);
        }
    }
    header
}

#[cfg(debug_assertions)]
pub fn target_visible(store: &gio::ListStore, hit: &crate::session_search::Occurrence) -> bool {
    let index = (0..store.n_items()).find(|index| {
        let object = store
            .item(*index)
            .and_downcast::<glib::BoxedAnyObject>()
            .unwrap();
        let row = object.borrow::<Row>();
        row.item.id == hit.item_id
            && row.item.turn_id == hit.turn_id
            && hit
                .block
                .is_some_and(|block| row.part == Part::Block(block))
    });
    let Some(index) = index else {
        return false;
    };
    let object = store
        .item(index)
        .and_downcast::<glib::BoxedAnyObject>()
        .unwrap();
    let row = object.borrow::<Row>();
    if hit.paragraph_range.is_some() {
        return hit.snippet.get(hit.highlight.clone()).is_some_and(|text| {
            row.paragraph
                .target_visible(text, hit.paragraph_range.as_ref().unwrap())
        });
    }
    if hit.table_row.is_none() {
        return true;
    }
    let Some(table) = row.table.borrow().live.upgrade() else {
        return false;
    };
    let Some(text) = hit.snippet.get(hit.highlight.clone()) else {
        return false;
    };
    let visible = table
        .labels
        .borrow()
        .iter()
        .filter_map(glib::WeakRef::upgrade)
        .any(|label| {
            label.text().contains(text)
                && label.compute_bounds(&table.view).is_some_and(|bounds| {
                    bounds.y() >= 0.0
                        && bounds.y() + bounds.height() <= table.view.height() as f32 + 1.0
                })
        });
    visible
}

pub enum ImageContent<'a> {
    Cell(&'a studio_markdown_native::RichText, bool),
    Markdown(
        &'a studio_markdown_native::RichText,
        Rc<content_widgets::ParagraphState>,
    ),
    Attachment(&'a crate::conversation_images::Image),
}
pub type ImageAction = Rc<dyn Fn(&Arc<Item>, ImageContent<'_>, OpenLink) -> gtk::Widget>;
pub type MessageLink = Rc<dyn Fn(&Arc<Item>, &str)>;
pub type ActivityAnchor = Rc<dyn Fn(u32, Box<dyn Fn() -> Option<gtk::Widget>>)>;
pub type SourceAction = Rc<dyn Fn(Arc<Item>)>;
pub fn factory(
    open: OpenLink,
    styles: Rc<Styles>,
    diagrams: Rc<crate::chat_diagrams::Renderer>,
    favorite: Option<FavoriteAction>,
    images: Option<ImageAction>,
) -> gtk::SignalListItemFactory {
    factory_observed(
        Rc::new(move |_, uri| open(uri)),
        styles,
        diagrams,
        favorite,
        None,
        None,
        None,
        None,
        images,
        None,
        None,
    )
}
fn message_marker(question: bool, content: &gtk::Widget) -> gtk::DrawingArea {
    let name = if question {
        "conversation-question-arrow"
    } else {
        "conversation-response-circle"
    };
    // Plain messages are labels. Markdown text may be inside an image wrapper
    // and a block wrapper. Avoid inspecting table rows, code or diagram controls.
    let mut text = Some(content.clone());
    for _ in 0..3 {
        let Some(widget) = text else { break };
        if let Some(label) = widget.downcast_ref::<gtk::Label>() {
            if widget.has_css_class("studio-content") {
                return crate::studio_icons::message_glyph(name, label);
            }
            break;
        }
        text = widget.first_child();
    }
    let marker = crate::studio_icons::glyph(name);
    marker.set_valign(gtk::Align::Start);
    marker.set_margin_top(if question { 12 } else { 5 });
    marker
}

fn message_button(icon: &'static str, label: &str) -> gtk::Button {
    let button = gtk::Button::builder()
        .child(&crate::studio_icons::glyph(icon))
        .css_classes(["flat", "studio-icon"])
        .build();
    i18n_ui::bind(&button, "tooltip-text", label);
    i18n_ui::accessible_label(&button, label);
    button
}
fn copy_message(data: &Row) -> gtk::Button {
    let label = if data.item.truncated {
        "Copy displayed excerpt"
    } else if data.item.output.is_some() {
        "Copy displayed text"
    } else {
        "Copy message Markdown"
    };
    let button = message_button("message-copy", label);
    button.set_widget_name(if data.item.role == "Assistant" {
        "copy-response"
    } else {
        "copy-message"
    });
    let message = data.latest.clone();
    button.connect_clicked(move |b| {
        let message = message.borrow();
        if let Some(phase) = message.status.as_ref().filter(|s| {
            message.role == "Router" && s.translated && !crate::router::can_retry_preview(&message)
        }) {
            let (first, rest) = message
                .body
                .split_at(message.body.find('\n').unwrap_or(message.body.len()));
            let mut text = format!("{first} · {}", crate::language::tr(&phase.text));
            text.push_str(rest);
            b.clipboard().set_text(&text);
        } else {
            b.clipboard().set_text(&message.body);
        }
    });
    button
}
fn message_body(item: &Item, open: OpenLink) -> gtk::Widget {
    if let Some(markup) = &item.markup {
        content_widgets::rich(markup, open).upcast()
    } else {
        content_widgets::plain(
            &item.body,
            matches!(item.role.as_str(), "Command" | "Tool" | "Files"),
        )
    }
}

fn activity_summary(
    data: &Row,
    disclosure: &Rc<Disclosure>,
    actions: &gtk::Box,
    comment: Option<&CommentAction>,
    open: OpenLink,
) -> gtk::Widget {
    let stack = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let body = message_body(&data.item, open);
    body.set_margin_start(26);
    body.set_visible(disclosure.open.get());
    if let Some(comment) = comment {
        comment_selection::bind(&body, &data.item, comment);
    }
    stack.append(&groups::single(data, disclosure, actions, &body));
    stack.append(&body);
    stack.upcast()
}

pub fn factory_observed(
    message_link: MessageLink,
    styles: Rc<Styles>,
    diagrams: Rc<crate::chat_diagrams::Renderer>,
    favorite: Option<FavoriteAction>,
    comment: Option<CommentAction>,
    source: Option<SourceAction>,
    visibility: Option<Rc<crate::chat_visibility::Visibility>>,
    target: Option<SourceAction>,
    images: Option<ImageAction>,
    fork: Option<(SourceAction, gio::SimpleAction)>,
    activity_anchor: Option<ActivityAnchor>,
) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, object| {
        let item = object.downcast_ref::<gtk::ListItem>().unwrap();
        let row = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let clamp = crate::appearance_ui::reading_clamp(&row);
        row.add_css_class("studio-content");
        row.add_css_class("studio-message");
        item.set_child(Some(&clamp));
    });
    if let Some(visibility) = visibility.clone() {
        factory.connect_unbind(move |_, object| {
            let item = object.downcast_ref::<gtk::ListItem>().unwrap();
            if let Some(child) = item.child() {
                visibility.unbind(&child);
            }
        });
    }
    factory.connect_bind(move |_, object| {
        let item = object.downcast_ref::<gtk::ListItem>().unwrap();
        let model_row = item.item().and_downcast::<glib::BoxedAnyObject>().unwrap();
        let data = model_row.borrow::<Row>();
        let link_item = data.latest.clone();
        let message_link = message_link.clone();
        let open: OpenLink = Rc::new(move |uri| {
            let item=link_item.borrow().clone();
            message_link(&item,uri);
        });
        let favorite=favorite.as_ref().map(|action| {
            let action=action.clone();let latest=data.latest.clone();
            Rc::new(move |_item:Arc<Item>,selection:Option<String>|{
                let item=latest.borrow().clone();
                action(item,selection)
            }) as FavoriteAction
        });
        let comment=comment.as_ref().map(|action| {
            let action=action.clone();let latest=data.latest.clone();
            Rc::new(move |_item:Arc<Item>,selection:Option<String>|{
                let item=latest.borrow().clone();
                action(item,selection)
            }) as CommentAction
        });
        let clamp = item.child().and_downcast::<adw::Clamp>().unwrap();
        if let Some(visibility) = &visibility {
            visibility.bind(clamp.upcast_ref(), model_row.upcast_ref(), &data.item, data.part);
        }
        let row = clamp.child().and_downcast::<gtk::Box>().unwrap();
        while let Some(child) = row.first_child() {
            row.remove(&child);
        }
        let simple=ordinary(&data.item);
        let question=data.item.role=="You";
        let spacer=simple && data.part==Part::Header;
        row.set_margin_top(if spacer {if question {14}else{2}} else if data.part==Part::Header {6} else {2});
        row.set_margin_bottom(if spacer {0}else{4});
        if spacer {
            // Keep the header as the scroll/navigation anchor, independent of
            // the first block's size or streaming replacements.
            row.append(&gtk::Box::builder().height_request(1).build());
            return;
        }
        let content: gtk::Widget = match data.part {
            Part::Summary => {
                row.append(&data.group.as_ref().unwrap().widget(activity_anchor.clone()));
                return;
            }
            Part::Header|Part::Actions => {
                let header = gtk::Box::new(gtk::Orientation::Horizontal, 2);
                header.add_css_class("studio-message-meta");
                if data.part == Part::Header {
                let name = gtk::Label::builder()
                    .label(&data.item.role)
                    .xalign(0.0)
                    .hexpand(data.disclosure.is_none())
                    .ellipsize(gtk::pango::EllipsizeMode::End)
                    .build();
                name.add_css_class("heading");
                if matches!(data.item.role.as_str(),"You"|"Assistant"|"Reasoning"|"Command"|"Files"|"Tool"|"Activity"|"Plan"|"Favorite") {
                    crate::i18n_ui::bind(&name,"label",&data.item.role);
                }
                header.append(&name);
                if let Some(status)=&data.item.status {
                    let label=gtk::Label::new(None);
                    if status.translated{crate::i18n_ui::bind(&label,"label",&status.text);}else{crate::i18n_ui::literal(&label,"label",&status.text);}
                    label.add_css_class(if status.failed{"error"}else{"dim-label"});
                    label.add_css_class("caption");header.append(&label);
                }
                if crate::router::can_retry_preview(&data.item) {
                    let retry=gtk::Button::builder().icon_name("view-refresh-symbolic")
                        .css_classes(["flat"]).build().ui_text("tooltip-text","Retry preview");
                    i18n_ui::accessible_label(&retry,"Retry preview");
                    retry.set_action_target_value(Some(&data.item.turn_id.to_variant()));
                    retry.set_action_name(Some("win.retry-router-preview"));
                    header.append(&retry);
                }
                }
                header.append(&copy_message(&data));
                if let Some(source)=data.item.details.clone() {
                    let details=gtk::Button::builder().icon_name("view-list-symbolic").build();
                    crate::i18n_ui::bind(&details,"tooltip-text","Inspect activity snapshot");
                    crate::i18n_ui::accessible_label(&details,"Inspect activity snapshot");
                    details.set_widget_name(&format!("activity:{}",data.item.id));
                    details.add_css_class("flat");
                    let title=data.item.role.clone();
                    details.connect_clicked(move |_|crate::conversation_output_ui::open_details(source.clone(),&title));
                    header.append(&details);
                }
                if data.item.truncated || data.item.output.is_some() {
                    let full=gtk::Button::builder().icon_name("document-open-symbolic").build().ui_text("tooltip-text","Open complete output snapshot");
                    i18n_ui::accessible_label(&full,"Open complete output snapshot");
                    full.add_css_class("flat");
                    if let Some(source)=data.item.output.clone() {
                        full.set_widget_name(&format!("output:{}",source.token));
                        let title=data.item.role.clone();
                        full.connect_clicked(move |_|crate::conversation_output_ui::open(source.clone(),&title));
                    } else {
                        full.set_sensitive(false);
                        i18n_ui::bind(&full,"tooltip-text","Full output becomes available when the provider sends the complete item");
                    }
                    header.append(&full);
                }
                if let Some(origin) = &data.item.origin {
                    if let Some(target) = &target {
                        let button = gtk::Button::builder()
                            .icon_name("go-next-symbolic")
                            .build();
                        i18n_ui::bind_format(&button,"tooltip-text","Open session {title} ({backend})", &[("title",&origin.title),("backend",&origin.backend)]);
                        button.add_css_class("flat");
                        let message = data.item.clone();
                        let target = target.clone();
                        button.connect_clicked(move |_| target(message.clone()));
                        header.append(&button);
                    }
                    if let Some(source) = &source {
                        let button = gtk::Button::builder()
                            .icon_name("go-jump-symbolic")
                            .build();
                        i18n_ui::bind_format(&button,"tooltip-text","Open response in {title} ({backend})", &[("title",&origin.title),("backend",&origin.backend)]);
                        button.add_css_class("flat");
                        let message = data.item.clone();
                        let source = source.clone();
                        button.connect_clicked(move |_| source(message.clone()));
                        header.append(&button);
                    }
                }
                if data.item.role == "Assistant" {
                    if let Some(favorite) = &favorite {
                        let button=message_button("message-favorite","Save displayed response to favorites");
                        if let Some(origin) = &data.item.origin {
                            i18n_ui::bind_format(&button,"tooltip-text","Save response from {title} ({backend}) to favorites", &[("title",&origin.title),("backend",&origin.backend)]);
                        }
                        let message = data.item.clone();
                        let favorite = favorite.clone();
                        button.connect_clicked(move |_| favorite(message.clone(), None));
                        header.append(&button);
                    }
                }
                if data.part==Part::Actions && !data.item.turn_id.is_empty() {
                    if let Some((fork,enabled))=fork.clone() {
                        let button=message_button("message-fork","Fork from here");
                        enabled.bind_property("enabled",&button,"sensitive").sync_create().build();
                        let latest=data.latest.clone();
                        button.connect_clicked(move |_|fork(latest.borrow().clone()));
                        header.append(&button);
                    }
                }
                if let Some(disclosure)=&data.disclosure {
                    activity_summary(&data,disclosure,&header,comment.as_ref(),open.clone())
                } else if data.part==Part::Header && activity(&data.item) {
                    // Group entries retain the regular per-item actions and exact source.
                    let entry=gtk::Box::new(gtk::Orientation::Vertical,2);
                    entry.append(&header);
                    let body=message_body(&data.item,open.clone());
                    entry.append(&body);
                    entry.set_margin_start(28);
                    entry.upcast()
                } else {header.upcast()}
            }
            Part::Plain => message_body(&data.item,open.clone()),
            Part::Attachment(index) => {
                if let Some(images) = &images {
                    images(
                        &data.item,
                        ImageContent::Attachment(&data.item.images[index]),
                        open.clone(),
                    )
                } else {
                    gtk::Label::new(Some(&data.item.images[index].name)).upcast()
                }
            }
            Part::Block(index) => {
                let block = &data.item.rich.as_ref().unwrap().rows[index];
                let inner: gtk::Widget = match &block.block.kind {
                    BlockKind::Paragraph(content) => {
                        if let Some(images) = &images {
                            images(&data.item, ImageContent::Markdown(content,data.paragraph.clone()), open.clone())
                        } else {
                            content_widgets::formatted_at(content, open.clone(),data.paragraph.clone())
                        }
                    }
                    BlockKind::Heading { level, content } => {
                        content_widgets::heading_at(content, *level, open.clone(),data.paragraph.clone())
                    }
                    BlockKind::Code { language, text } => styles.code(language, text).upcast(),
                    BlockKind::Table { header, rows, .. } => table(
                        data.item.clone(),
                        index,
                        header.len(),
                        rows.len(),
                        data.table.clone(),
                        open.clone(),
                        favorite.clone(),
                        comment.clone(),
                        images.clone(),
                    )
                    .upcast(),
                    BlockKind::Diagram { kind, source } => {
                        diagrams.widget(kind, source, styles.clone()).upcast()
                    }
                    BlockKind::Rule => gtk::Separator::new(gtk::Orientation::Horizontal).upcast(),
                    _ => gtk::Label::new(None).upcast(), // Container blocks are flattened on the worker.
                };
                let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                line.set_margin_start(i32::from(block.indent) * 16);
                if block.quote {
                    line.add_css_class("card");
                    line.set_margin_top(4);
                    line.set_margin_bottom(4);
                }
                if let Some(marker) = &block.marker {
                    let label = gtk::Label::builder()
                        .label(marker)
                        .valign(gtk::Align::Start)
                        .build();
                    line.append(&label);
                }
                inner.set_hexpand(true);
                line.append(&inner);
                crate::appearance_ui::watch_markdown_block(&line);
                line.upcast()
            }
        };
        if data.item.role == "Assistant" {
            if let Some(favorite) = &favorite {
                favorite_selection(&content, &data.item, favorite);
            }
        }
        if let Some(comment) = comment.as_ref().filter(|_|data.disclosure.is_none()) {
            comment_selection::bind(&content, &data.item, comment);
        }
        if simple {
            let line=gtk::Box::new(gtk::Orientation::Horizontal,0);
            let first=matches!(data.part,Part::Plain|Part::Block(0)) ||
                (data.item.body.is_empty() && data.part==Part::Attachment(0));
            let track=gtk::Box::builder().width_request(18).build();
            if first {
                let marker = message_marker(question, &content);
                marker.add_css_class(if question {"accent"}else{"dim-label"});
                track.append(&marker);
                i18n_ui::accessible_label(&line,&data.item.role);
            }
            line.append(&track);
            let inset=gtk::Box::new(gtk::Orientation::Vertical,0);
            inset.set_hexpand(true);
            if question {
                inset.add_css_class("studio-question");
            } else if data.part!=Part::Actions {
                inset.set_margin_start(10);
                inset.set_margin_end(10);
            } else {
                inset.add_css_class("studio-response-actions");
            }
            inset.append(&content);
            line.append(&inset);
            row.append(&line);
        } else {row.append(&content);}
    });
    factory.connect_unbind(|_, object| {
        let item = object.downcast_ref::<gtk::ListItem>().unwrap();
        if let Some(clamp) = item.child().and_downcast::<adw::Clamp>() {
            if let Some(row) = clamp.child().and_downcast::<gtk::Box>() {
                while let Some(child) = row.first_child() {
                    row.remove(&child);
                }
            }
        }
    });
    factory
}

fn favorite_selection(widget: &gtk::Widget, message: &Arc<Item>, favorite: &FavoriteAction) {
    let action = gio::SimpleAction::new("save-selection", None);
    let installed = if let Some(label) = widget
        .downcast_ref::<gtk::Label>()
        .filter(|label| label.is_selectable())
    {
        let weak = label.downgrade();
        let message = message.clone();
        let favorite = favorite.clone();
        action.connect_activate(move |_, _| {
            if let Some(label) = weak.upgrade() {
                if let Some((a, b)) = label.selection_bounds() {
                    let text = label
                        .text()
                        .chars()
                        .skip(a.min(b) as usize)
                        .take((a - b).unsigned_abs() as usize)
                        .collect::<String>();
                    if !text.trim().is_empty() {
                        favorite(message.clone(), Some(text));
                    }
                }
            }
        });
        let menu = gio::Menu::new();
        menu.append(
            Some("Favorite selected text"),
            Some("favorite.save-selection"),
        );
        if let Some(existing) = label.extra_menu() {
            menu.prepend_section(None, &existing);
        }
        crate::i18n_ui::menu_label(&menu, menu.n_items() - 1, "Favorite selected text");
        label.set_extra_menu(Some(&menu));
        true
    } else if let Some(view) = widget
        .downcast_ref::<gtk::TextView>()
        .filter(|view| !view.is_editable())
    {
        let weak = view.downgrade();
        let message = message.clone();
        let favorite = favorite.clone();
        action.connect_activate(move |_, _| {
            if let Some(view) = weak.upgrade() {
                let buffer = view.buffer();
                if let Some((a, b)) = buffer.selection_bounds() {
                    let text = buffer.text(&a, &b, false).to_string();
                    if !text.trim().is_empty() {
                        favorite(message.clone(), Some(text));
                    }
                }
            }
        });
        let menu = gio::Menu::new();
        menu.append(
            Some("Favorite selected text"),
            Some("favorite.save-selection"),
        );
        if let Some(existing) = view.extra_menu() {
            menu.prepend_section(None, &existing);
        }
        crate::i18n_ui::menu_label(&menu, menu.n_items() - 1, "Favorite selected text");
        view.set_extra_menu(Some(&menu));
        true
    } else {
        false
    };
    if installed {
        let group = gio::SimpleActionGroup::new();
        group.add_action(&action);
        widget.insert_action_group("favorite", Some(&group));
    }
    let mut child = widget.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        favorite_selection(&widget, message, favorite);
    }
}

struct Table {
    images: Option<ImageAction>,
    favorite: Option<FavoriteAction>,
    comment: Option<CommentAction>,
    data: Arc<Item>,
    block: usize,
    state: Rc<RefCell<TableState>>,
    total: usize,
    rows: gio::ListStore,
    label: gtk::Label,
    previous: gtk::Button,
    next: gtk::Button,
    view: gtk::ColumnView,
    scroll: gtk::ScrolledWindow,
    layout: Rc<crate::table_layout::Layout>,
    wrap: gtk::ToggleButton,
    menu: gtk::MenuButton,
    open: OpenLink,
    labels: RefCell<Vec<glib::WeakRef<gtk::Label>>>,
}
impl Table {
    fn focus_target(&self) {
        let target = self.state.borrow_mut().pending_row.take();
        if let Some(target) = target {
            let row = self.state.borrow().row;
            self.view.scroll_to(
                target.saturating_sub(row) as u32,
                None,
                gtk::ListScrollFlags::NONE,
                None,
            );
        }
    }
    fn cells(&self, row: usize) -> &[MarkdownCell] {
        match &self.data.rich.as_ref().unwrap().rows[self.block].block.kind {
            BlockKind::Table { rows, .. } => &rows[row].cells,
            _ => &[],
        }
    }
    fn page(&self, requested: usize) {
        let count = self.state.borrow().columns.len().max(1);
        let size = (512 / count).clamp(1, 50);
        let height = crate::table_layout::viewport_height(self.total, size);
        self.scroll.set_height_request(height.unwrap_or(-1));
        self.scroll.set_propagate_natural_height(height.is_none());
        let start = requested.min(self.total.saturating_sub(1));
        let end = (start + size).min(self.total);
        self.state.borrow_mut().row = start;
        // Construction and map both synchronize this page. Replacing
        // identical indices destroys every bound cell, including selections.
        // The state may already contain a new search target, so inspect the
        // actual list instead. Each Table owns its immutable source snapshot.
        let len = self.rows.n_items();
        let same_page = len as usize == end - start
            && (len == 0
                || self
                    .rows
                    .item(0)
                    .and_downcast::<glib::BoxedAnyObject>()
                    .is_some_and(|row| *row.borrow::<usize>() == start));
        if !same_page {
            self.rows.splice(
                0,
                len,
                &(start..end)
                    .map(glib::BoxedAnyObject::new)
                    .collect::<Vec<_>>(),
            );
        }
        crate::table_columns_ui::row_status(
            &self.label,
            if self.total == 0 { 0 } else { start + 1 },
            end,
            self.total,
        );
        self.previous.set_sensitive(start > 0);
        self.next.set_sensitive(end < self.total);
    }
    fn columns(self: &Rc<Self>) {
        while let Some(column) = self
            .view
            .columns()
            .item(0)
            .and_downcast::<gtk::ColumnViewColumn>()
        {
            self.view.remove_column(&column);
        }
        let selected = self.state.borrow().columns.clone();
        let header = match &self.data.rich.as_ref().unwrap().rows[self.block].block.kind {
            BlockKind::Table { header, .. } => header,
            _ => return,
        };
        for column in selected {
            let Some(cell) = header.get(column) else {
                continue;
            };
            let factory = gtk::SignalListItemFactory::new();
            let weak = Rc::downgrade(self);
            factory.connect_bind(move |_, item| {
                let item = item.downcast_ref::<gtk::ListItem>().unwrap();
                if let (Some(table), Some(data)) = (
                    weak.upgrade(),
                    item.item().and_downcast::<glib::BoxedAnyObject>(),
                ) {
                    let index = *data.borrow::<usize>();
                    if let Some(cell) = table.cells(index).get(column) {
                        let configure = table.comment.as_ref().map(|comment| {
                            let comment = comment.clone();
                            let data = table.data.clone();
                            Rc::new(move |widget: &gtk::Widget| {
                                comment_selection::bind(widget, &data, &comment);
                            }) as crate::table_cell::ConfigureText
                        });
                        let images = table
                            .images
                            .as_ref()
                            .filter(|_| !cell.content.images.is_empty())
                            .map(|images| {
                                let images = images.clone();
                                let data = table.data.clone();
                                let open = table.open.clone();
                                Rc::new(
                                    move |container: &gtk::Box,
                                          content: &studio_markdown_native::RichText,
                                          compact: bool| {
                                        container.append(&images(
                                            &data,
                                            ImageContent::Cell(content, compact),
                                            open.clone(),
                                        ));
                                    },
                                ) as crate::table_cell::RenderImages
                            });
                        let (widget, label) =
                            crate::table_cell::widget(cell, table.open.clone(), configure, images);
                        if table.data.role == "Assistant" {
                            if let Some(favorite) = &table.favorite {
                                favorite_selection(label.upcast_ref(), &table.data, favorite);
                            }
                        }
                        label.set_wrap(table.state.borrow().wrap);
                        table
                            .labels
                            .borrow_mut()
                            .retain(|label| label.upgrade().is_some());
                        table.labels.borrow_mut().push(label.downgrade());
                        item.set_child(Some(&widget));
                    } else {
                        item.set_child(None::<&gtk::Widget>);
                    }
                }
            });
            let col = gtk::ColumnViewColumn::new(Some(cell.title()), Some(factory));
            let configure = self.comment.as_ref().map(|comment| {
                let comment = comment.clone();
                let data = self.data.clone();
                Rc::new(move |widget: &gtk::Widget| {
                    comment_selection::bind(widget, &data, &comment)
                }) as crate::table_cell::ConfigureText
            });
            let images = self
                .images
                .as_ref()
                .filter(|_| !cell.content.images.is_empty())
                .map(|images| {
                    let images = images.clone();
                    let data = self.data.clone();
                    let open = self.open.clone();
                    Rc::new(
                        move |container: &gtk::Box,
                              content: &studio_markdown_native::RichText,
                              compact: bool| {
                            container.append(&images(
                                &data,
                                ImageContent::Cell(content, compact),
                                open.clone(),
                            ));
                        },
                    ) as crate::table_cell::RenderImages
                });
            crate::table_cell::header(
                &col,
                &self.view,
                cell,
                &format!("cell-header-{column}"),
                self.open.clone(),
                configure,
                images,
            );
            let width = self.state.borrow().widths.get(&column).copied();
            let weak = Rc::downgrade(self);
            self.layout.configure_column(&col, width, move |width| {
                if let Some(table) = weak.upgrade() {
                    table.state.borrow_mut().widths.insert(column, width);
                }
            });
            self.view.append_column(&col);
        }
    }
}
fn table(
    data: Arc<Item>,
    block: usize,
    columns: usize,
    total: usize,
    state: Rc<RefCell<TableState>>,
    open: OpenLink,
    favorite: Option<FavoriteAction>,
    comment: Option<CommentAction>,
    images: Option<ImageAction>,
) -> gtk::Box {
    let widget = gtk::Box::new(gtk::Orientation::Vertical, 6);
    widget.add_css_class("card");
    let toolbar = crate::table_columns_ui::toolbar();
    toolbar.set_margin_start(10);
    toolbar.set_margin_end(6);
    toolbar.set_margin_top(6);
    let label = gtk::Label::builder()
        .hexpand(true)
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .width_chars(1)
        .build();
    label.add_css_class("caption");
    toolbar.append(&label);
    let previous = gtk::Button::builder()
        .icon_name("go-previous-symbolic")
        .tooltip_text("Previous table page")
        .build();
    let next = gtk::Button::builder()
        .icon_name("go-next-symbolic")
        .tooltip_text("Next table page")
        .build();
    crate::i18n_ui::bind(&previous, "tooltip-text", "Previous table page");
    crate::i18n_ui::bind(&next, "tooltip-text", "Next table page");
    toolbar.append(&previous);
    toolbar.append(&next);
    let columns_menu = gtk::MenuButton::builder().label("Columns").build();
    toolbar.append(&columns_menu);
    let wrap = gtk::ToggleButton::builder()
        .icon_name("format-justify-left-symbolic")
        .build()
        .ui_text("tooltip-text", "Wrap table cells");
    wrap.set_active(state.borrow().wrap);
    toolbar.append(&wrap);
    widget.append(&toolbar);
    let rows = gio::ListStore::new::<glib::BoxedAnyObject>();
    let view = gtk::ColumnView::new(Some(gtk::NoSelection::new(Some(rows.clone()))));
    view.set_show_row_separators(true);
    view.set_show_column_separators(true);
    let scroll = gtk::ScrolledWindow::builder()
        .child(&view)
        .propagate_natural_height(true)
        .max_content_height(crate::table_layout::MAX_HEIGHT)
        .build();
    // Like TextView anchors, virtual transcript rows may receive their minimum
    // allocation. Reuse the reader adapter so bounded natural size is honored.
    widget.append(&crate::anchored_text_view::NaturalHeightChild::new(&scroll));
    let layout = crate::table_layout::Layout::new(&view, &scroll);
    if state.borrow().columns.is_empty() {
        state.borrow_mut().columns = (0..columns.min(512)).collect();
    }
    // Streamed/reconciled messages can retain a table state after its header
    // changes. Keep the rendered columns and the picker's initial state equal.
    let selection =
        crate::table_columns::Selection::new(columns, state.borrow().columns.clone(), 512);
    state.borrow_mut().columns = selection.selected().to_vec();
    let table = Rc::new(Table {
        images,
        favorite,
        comment,
        data,
        block,
        state,
        total,
        rows,
        label,
        previous,
        next,
        view,
        scroll,
        layout,
        wrap,
        menu: columns_menu,
        open,
        labels: RefCell::new(Vec::new()),
    });
    {
        table.state.borrow_mut().live = Rc::downgrade(&table);
    }
    // The root owns this component through signals. The component owns its
    // children, never the root; factories and child callbacks capture weak refs.
    let owned = table.clone();
    widget.connect_map(move |_| {
        let row = owned.state.borrow().row;
        owned.page(row);
        owned.focus_target();
    });
    let weak = Rc::downgrade(&table);
    table.previous.connect_clicked(move |_| {
        if let Some(table) = weak.upgrade() {
            let state = table.state.borrow();
            let size = (512 / state.columns.len().max(1)).clamp(1, 50);
            let row = state.row.saturating_sub(size);
            drop(state);
            table.page(row);
        }
    });
    let weak = Rc::downgrade(&table);
    table.next.connect_clicked(move |_| {
        if let Some(table) = weak.upgrade() {
            let state = table.state.borrow();
            let size = (512 / state.columns.len().max(1)).clamp(1, 50);
            let row = state.row + size;
            drop(state);
            table.page(row);
        }
    });
    let weak = Rc::downgrade(&table);
    table.wrap.connect_toggled(move |button| {
        if let Some(table) = weak.upgrade() {
            table.state.borrow_mut().wrap = button.is_active();
            table.labels.borrow_mut().retain(|weak| {
                if let Some(label) = weak.upgrade() {
                    label.set_wrap(button.is_active());
                    true
                } else {
                    false
                }
            });
        }
    });
    if let BlockKind::Table { header, .. } =
        &table.data.rich.as_ref().unwrap().rows[block].block.kind
    {
        let weak = Rc::downgrade(&table);
        crate::table_columns_ui::install(
            &table.menu,
            header.iter().map(|cell| cell.title().to_owned()).collect(),
            table.state.borrow().columns.clone(),
            512,
            Rc::new(move |columns| {
                let Some(table) = weak.upgrade() else {
                    return false;
                };
                let row = {
                    let mut state = table.state.borrow_mut();
                    state.columns = columns.to_vec();
                    state.row
                };
                table.columns();
                table.page(row);
                true
            }),
        );
    }
    table.columns();
    let start = table.state.borrow().row;
    table.page(start);
    widget
}

#[cfg(debug_assertions)]
pub async fn smoke_test(
    view: &gtk::ListView,
    store: &gio::ListStore,
    scroll: &gtk::ScrolledWindow,
    capture: impl Fn(&str),
) -> Result<serde_json::Value, String> {
    use sourceview::prelude::*;
    async fn until(test: impl Fn() -> bool) -> Result<(), String> {
        let started = std::time::Instant::now();
        while !test() {
            if started.elapsed() > std::time::Duration::from_secs(5) {
                return Err("Native chat widgets did not become ready".into());
            }
            glib::timeout_future(std::time::Duration::from_millis(25)).await;
        }
        Ok(())
    }
    fn find_code(widget: &gtk::Widget) -> Option<sourceview::Buffer> {
        if let Some(view) = widget.downcast_ref::<sourceview::View>() {
            if let Ok(buffer) = view.buffer().downcast::<sourceview::Buffer>() {
                if buffer
                    .text(&buffer.start_iter(), &buffer.end_iter(), false)
                    .contains("fn main()")
                {
                    return Some(buffer);
                }
            }
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            if let Some(buffer) = find_code(&widget) {
                return Some(buffer);
            }
        }
        None
    }
    fn checks(widget: &gtk::Widget, output: &mut Vec<gtk::CheckButton>) {
        if let Some(check) = widget.downcast_ref::<gtk::CheckButton>() {
            output.push(check.clone());
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            checks(&widget, output);
        }
    }
    let mut table_row = None;
    let mut code_row = None;
    for index in 0..store.n_items() {
        let object = store
            .item(index)
            .and_downcast::<glib::BoxedAnyObject>()
            .unwrap();
        let row = object.borrow::<Row>();
        if let Part::Block(block) = row.part {
            match row.item.rich.as_ref().unwrap().rows[block].block.kind {
                BlockKind::Table { .. } => table_row = Some((index, row.table.clone())),
                BlockKind::Code { .. } => code_row = Some(index),
                _ => {}
            }
        }
    }
    let (index, state) =
        table_row.ok_or("The conversation table was not parsed into a native block")?;
    view.scroll_to(index, gtk::ListScrollFlags::NONE, None);
    crate::window_capture::next_frame(view).await?;
    capture("chat-table.png");
    until(|| state.borrow().live.upgrade().is_some()).await?;
    let table = state.borrow().live.upgrade().unwrap();
    if table.rows.n_items() != 50 || table.total != 80 || table.view.columns().n_items() != 3 {
        return Err("The chat table has the wrong page or columns".into());
    }
    let column = table
        .view
        .columns()
        .item(0)
        .and_downcast::<gtk::ColumnViewColumn>()
        .unwrap();
    column.set_fixed_width(280);
    let before = scroll.vadjustment().value();
    table.next.grab_focus();
    table.next.emit_clicked();
    if table.state.borrow().row != 50 || table.rows.n_items() != 30 {
        return Err("Next chat table page did not preserve source rows".into());
    }
    if column.fixed_width() != 280 {
        return Err("Table paging reset the resized column".into());
    }
    table.previous.emit_clicked();
    if table.state.borrow().row != 0 {
        return Err("Previous chat table page failed".into());
    }
    if (scroll.vadjustment().value() - before).abs() > 2.0 {
        return Err("Chat table paging moved the conversation scroll position".into());
    }
    table.wrap.set_active(false);
    if table.state.borrow().wrap {
        return Err("Table wrap did not change".into());
    }
    table.wrap.set_active(true);
    let popover = table.menu.popover().unwrap();
    popover.popup();
    until(|| {
        let mut options = Vec::new();
        checks(popover.child().unwrap().upcast_ref(), &mut options);
        options.len() == 3 && options.iter().all(|check| check.is_mapped())
    })
    .await?;
    let mut options = Vec::new();
    checks(
        table.menu.popover().unwrap().child().unwrap().upcast_ref(),
        &mut options,
    );
    options[1].set_active(false);
    if table.view.columns().n_items() != 2 {
        return Err("Table column selection did not apply".into());
    }
    options[2].set_active(false);
    options[0].set_active(false);
    if table.state.borrow().columns != vec![0] || !options[0].is_active() {
        return Err("Column selection allowed an empty or duplicate selection".into());
    }
    options[1].set_active(true);
    options[2].set_active(true);
    popover.popdown();
    glib::timeout_future(std::time::Duration::from_millis(60)).await;
    crate::window_capture::next_frame(view).await?;
    capture("chat-table.png");
    view.scroll_to(
        code_row.ok_or("Native code block was not parsed")?,
        gtk::ListScrollFlags::NONE,
        None,
    );
    crate::window_capture::next_frame(view).await?;
    capture("chat-code.png");
    let buffer = find_code(view.upcast_ref())
        .ok_or("GtkSourceView did not render the conversation code block")?;
    if buffer
        .language()
        .is_none_or(|language| language.id() != "rust")
    {
        return Err("Rust syntax highlighting was not configured".into());
    }
    adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceLight);
    if buffer
        .style_scheme()
        .is_none_or(|scheme| scheme.id() != "Adwaita")
    {
        return Err("Chat code theme did not follow light appearance".into());
    }
    adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
    if buffer
        .style_scheme()
        .is_none_or(|scheme| scheme.id() != "Adwaita-dark")
    {
        return Err("Chat code theme did not follow dark appearance".into());
    }
    crate::window_capture::next_frame(view).await?;
    capture("chat-code.png");
    view.scroll_to(0, gtk::ListScrollFlags::NONE, None);
    crate::window_capture::next_frame(view).await?;
    capture("chat-top.png");
    Ok(
        serde_json::json!({"ok":true,"nativeTable":true,"stablePaging":true,"columns":true,"wrap":true,"syntaxHighlighting":true,"codeTheme":true,"flatBlocks":store.n_items()}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn message(id: &str, source: &str, rich: bool) -> Arc<Item> {
        let mut item =
            Item::from_value(&serde_json::json!({"id":id,"type":"agentMessage","text":source}));
        if rich {
            item.rich = Some(crate::chat_content::Content::parse(&item.body).unwrap());
        }
        Arc::new(item)
    }
    #[test]
    fn activity_disclosure_survives_stream_updates_without_extra_body_rows() {
        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        let command = |status| {
            Arc::new(Item::from_value(&serde_json::json!({
                "id":"command","type":"commandExecution","command":"pwd","status":status
            })))
        };
        reconcile(&store, &[command("inProgress")]);
        let disclosure = || {
            store
                .item(0)
                .and_downcast::<glib::BoxedAnyObject>()
                .unwrap()
                .borrow::<Row>()
                .disclosure
                .clone()
                .unwrap()
        };
        assert_eq!(store.n_items(), 1);
        disclosure().reveal();
        reconcile(&store, &[command("completed")]);
        assert!(disclosure().open.get());
        assert_eq!(store.n_items(), 1);
    }
    #[test]
    fn flat_rows_keep_unchanged_table_state_and_replace_completed_streams() {
        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        let source = "# Heading\n\n| A | B |\n|---|---|\n| 1 | 2 |\n";
        let item = message("first", source, true);
        reconcile(&store, &[item.clone()]);
        assert_eq!(store.n_items(), 4);
        let old = store
            .item(2)
            .and_downcast::<glib::BoxedAnyObject>()
            .unwrap();
        old.borrow::<Row>().table.borrow_mut().row = 50;
        old.borrow::<Row>().table.borrow_mut().columns = vec![1];
        old.borrow::<Row>().table.borrow_mut().wrap = false;
        old.borrow::<Row>().table.borrow_mut().widths.insert(1, 345);
        reconcile(&store, &[item.clone()]);
        assert_eq!(
            store
                .item(2)
                .and_downcast::<glib::BoxedAnyObject>()
                .unwrap(),
            old
        );
        let refreshed = message("first", source, true);
        reconcile(
            &store,
            &[refreshed.clone(), message("second", "waiting", false)],
        );
        let kept = store
            .item(2)
            .and_downcast::<glib::BoxedAnyObject>()
            .unwrap();
        assert_ne!(kept, old);
        assert!(Arc::ptr_eq(&kept.borrow::<Row>().item, &refreshed));
        assert_eq!(kept.borrow::<Row>().table.borrow().row, 50);
        assert_eq!(kept.borrow::<Row>().table.borrow().columns, vec![1]);
        assert!(!kept.borrow::<Row>().table.borrow().wrap);
        assert_eq!(
            kept.borrow::<Row>().table.borrow().widths.get(&1),
            Some(&345)
        );
        assert_eq!(store.n_items(), 7);
        reconcile(&store, &[item, message("second", "waiting", true)]);
        let completed = store
            .item(5)
            .and_downcast::<glib::BoxedAnyObject>()
            .unwrap();
        assert!(matches!(completed.borrow::<Row>().part, Part::Block(0)));
        reconcile(&store, &[]);
        assert_eq!(store.n_items(), 0);
    }
}
