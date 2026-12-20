//! Presentation of contiguous work in the native, virtualized transcript.
//! A run never crosses a turn, a user action, an answer or a routed source.
use super::*;
use crate::activity_details::Kind;
use std::cell::Cell;

fn eligible(item: &Item) -> bool {
    item.details.is_some()
        && !item.turn_id.is_empty()
        && item.origin.is_none()
        && item.images.is_empty()
        && item.activity_kind != Kind::UserShell
        && !matches!(item.role.as_str(), "You" | "Router")
}

pub(super) fn runs(mut items: &[Arc<Item>]) -> impl Iterator<Item = &[Arc<Item>]> {
    std::iter::from_fn(move || {
        let first = items.first()?;
        let mut n = 1;
        if eligible(first) {
            while let Some(next) = items.get(n) {
                if first.turn_id != next.turn_id || !eligible(next) {
                    break;
                }
                n += 1;
            }
            // Keep a trailing plan or commentary visible while it is the latest
            // answer. It can join the work when a later item arrives.
            if n > 1
                && matches!(items[n - 1].activity_kind, Kind::Plan | Kind::Progress)
                && items
                    .get(n)
                    .is_none_or(|next| next.turn_id != first.turn_id || next.role == "You")
            {
                n -= 1;
            }
        }
        let (run, rest) = items.split_at(n);
        items = rest;
        Some(run)
    })
}

#[derive(Default)]
struct Summary {
    explored: usize,
    commands: usize,
    tools: usize,
    web: usize,
    files: usize,
    failures: usize,
    busy: bool,
    stage: String,
}
impl Summary {
    fn new(items: &[Arc<Item>], active: bool) -> Self {
        let mut s = Self {
            busy: active,
            ..Default::default()
        };
        for i in items {
            if let Some(status) = &i.status {
                s.busy |= matches!(status.text.as_str(), "Pending" | "In progress");
                s.failures += usize::from(status.failed);
            }
            match i.activity_kind {
                Kind::Explore => s.explored += 1,
                Kind::Command => s.commands += 1,
                Kind::Tool => s.tools += 1,
                Kind::Search => s.web += 1,
                Kind::Files(n) => s.files += n,
                Kind::Progress | Kind::Reasoning => {
                    let start = i.body.chars().take(512).collect::<String>();
                    if let Some(line) = start.lines().map(str::trim).find(|l| !l.is_empty()) {
                        let stage = line
                            .strip_prefix("**")
                            .and_then(|l| l.split_once("**"))
                            .map_or(line, |(t, _)| t);
                        s.stage = stage.chars().take(180).collect();
                    }
                }
                _ => {}
            }
        }
        s
    }

    fn metrics(&self) -> Vec<i18n_ui::Part> {
        [
            ("Explored {count}", self.explored),
            ("Ran {count} commands", self.commands),
            ("Called {count} tools", self.tools),
            ("Searched the web {count} times", self.web),
            ("Changed {count} files", self.files),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .map(|(key, count)| i18n_ui::Part::message(key, &[("count", &count.to_string())]))
        .collect()
    }
}

pub(super) struct Group {
    store: glib::WeakRef<gio::ListStore>,
    items: Vec<Arc<Item>>,
    active: bool,
    expanded: Cell<bool>,
    details: RefCell<Vec<glib::BoxedAnyObject>>,
    button: RefCell<glib::WeakRef<gtk::ToggleButton>>,
}
impl Group {
    pub(super) fn new(
        store: &gio::ListStore,
        items: &[Arc<Item>],
        active: Option<&str>,
        expanded: bool,
        previous: Option<&Group>,
    ) -> Rc<Self> {
        let group = Rc::new(Self {
            store: store.downgrade(),
            items: items.to_vec(),
            active: active == Some(items[0].turn_id.as_str()),
            expanded: Cell::new(expanded),
            details: RefCell::default(),
            button: RefCell::default(),
        });
        if expanded {
            if let Some(previous) = previous {
                group.populate(&previous.details.borrow());
            }
        }
        group
    }
    pub(super) fn matches(&self, items: &[Arc<Item>], active: Option<&str>) -> bool {
        self.items.len() == items.len()
            && self.active == (active == Some(items[0].turn_id.as_str()))
            && self.items.iter().zip(items).all(|(a, b)| Arc::ptr_eq(a, b))
    }
    pub(super) fn len(&self) -> usize {
        1 + if self.is_open() {
            self.details.borrow().len()
        } else {
            0
        }
    }
    pub(super) fn is_open(&self) -> bool {
        self.expanded.get()
    }
    pub(super) fn header_offset(&self, matches: &impl Fn(&Item) -> bool) -> Option<u32> {
        let mut index = 0;
        for item in &self.items {
            if matches(item) {
                return Some(index);
            }
            index += parts(item).count() as u32;
        }
        None
    }
    pub(super) fn append_visible(&self, tail: &mut Vec<glib::BoxedAnyObject>) {
        if !self.is_open() {
            return;
        }
        if self.details.borrow().is_empty() {
            self.populate(&[]);
        }
        tail.extend(self.details.borrow().iter().cloned());
    }
    fn populate(&self, previous: &[glib::BoxedAnyObject]) {
        // Preserve anchors for mounted, unchanged details while the tail streams.
        let mut retained = previous
            .iter()
            .map(|o| {
                let row = o.borrow::<Row>();
                ((Arc::as_ptr(&row.item), row.part), o)
            })
            .collect::<std::collections::HashMap<_, _>>();
        let mut rows = self.details.borrow_mut();
        for item in &self.items {
            for part in parts(item) {
                if let Some(object) = retained.remove(&(Arc::as_ptr(item), part)) {
                    rows.push(object.clone());
                    continue;
                }
                let mut row = Row::new(item.clone(), part);
                row.disclosure = None;
                rows.push(glib::BoxedAnyObject::new(row));
            }
        }
    }
    pub(super) fn set_open(&self, open: bool) {
        self.change_open(open);
    }
    fn change_open(&self, open: bool) -> Option<u32> {
        if open == self.is_open() {
            return None;
        }
        let store = self.store.upgrade()?;
        // A recycled control must never splice a different turn or a refreshed model.
        let pos = (0..store.n_items()).find(|&index| {
            store
                .item(index)
                .and_downcast::<glib::BoxedAnyObject>()
                .is_some_and(|obj| {
                    obj.borrow::<Row>()
                        .group
                        .as_deref()
                        .is_some_and(|g| std::ptr::eq(g, self))
                })
        })?;
        let remove = self.len() - 1;
        self.expanded.set(open);
        let mut tail = Vec::new();
        self.append_visible(&mut tail);
        store.splice(pos + 1, remove as u32, &tail);
        let button = self.button.borrow().upgrade();
        if let Some(button) = button {
            button.set_active(open);
        }
        Some(pos)
    }
    pub(super) fn widget(self: &Rc<Self>, anchor: Option<ActivityAnchor>) -> gtk::Widget {
        let stats = Summary::new(&self.items, self.active);
        let weak = Rc::downgrade(self);
        summary_line(
            &stats,
            &self.items[0].id,
            self.is_open(),
            &self.button,
            None,
            move |open| {
                if let Some(group) = weak.upgrade() {
                    // User disclosure must not leave the ListView pinned to the
                    // final reply. Search expansion already has its own target.
                    if let Some(position) = group.change_open(open) {
                        if let Some(anchor) = anchor.as_ref().filter(|_| open) {
                            let weak = Rc::downgrade(&group);
                            anchor(
                                position,
                                Box::new(move || {
                                    let group = weak.upgrade()?;
                                    if !group.is_open() {
                                        return None;
                                    }
                                    let button = group.button.borrow().upgrade()?;
                                    Some(button.upcast())
                                }),
                            );
                        }
                    }
                }
            },
        )
    }
}

pub(super) fn single(
    data: &Row,
    disclosure: &Rc<Disclosure>,
    actions: &gtk::Box,
    body: &gtk::Widget,
) -> gtk::Widget {
    let mut stats = Summary::new(std::slice::from_ref(&data.item), false);
    if stats.stage.is_empty() {
        stats.stage = data
            .item
            .body
            .lines()
            .map(str::trim)
            .find(|s| !s.is_empty())
            .unwrap_or("")
            .chars()
            .take(240)
            .collect();
    }
    let detail = body.downgrade();
    let state = disclosure.clone();
    summary_line(
        &stats,
        &data.item.id,
        disclosure.open.get(),
        &disclosure.button,
        Some(actions),
        move |open| {
            state.open.set(open);
            if let Some(body) = detail.upgrade() {
                body.set_visible(open);
            }
        },
    )
}

fn summary_line(
    stats: &Summary,
    id: &str,
    expanded: bool,
    control: &RefCell<glib::WeakRef<gtk::ToggleButton>>,
    actions: Option<&gtk::Box>,
    toggle: impl Fn(bool) + 'static,
) -> gtk::Widget {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    if stats.busy {
        line.append(
            &gtk::Spinner::builder()
                .width_request(18)
                .spinning(true)
                .build(),
        );
    } else {
        let mark = crate::studio_icons::glyph(if stats.failures > 0 {
            "activity-failed"
        } else {
            "activity-completed"
        });
        mark.add_css_class(if stats.failures > 0 {
            "error"
        } else {
            "dim-label"
        });
        line.append(&mark);
    }
    let label = if stats.busy { "Working" } else { "Worked" };
    let button = gtk::ToggleButton::builder()
        .hexpand(true)
        .active(expanded)
        .css_classes(["flat", "studio-summary"])
        .build();
    button.set_widget_name(&format!("summary:{id}"));
    let summary = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let state = gtk::Label::new(None);
    state.add_css_class("heading");
    if stats.failures > 0 {
        state.add_css_class("error");
    }
    i18n_ui::bind(&state, "label", label);
    summary.append(&state);
    let stage = gtk::Label::builder()
        .xalign(0.)
        .hexpand(true)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    stage.set_text(&stats.stage);
    if !stats.stage.is_empty() {
        stage.set_tooltip_text(Some(&stats.stage));
    }
    summary.append(&stage);
    let metrics = stats.metrics();
    if actions.is_none() && !metrics.is_empty() {
        let counts = gtk::Label::builder()
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .xalign(1.)
            .build();
        counts.add_css_class("dim-label");
        i18n_ui::bind_parts(&counts, "label", metrics.clone(), " · ");
        i18n_ui::bind_parts(&counts, "tooltip-text", metrics, " · ");
        summary.append(&counts);
    }
    if stats.failures > 0 {
        let failures = gtk::Label::new(None);
        failures.add_css_class("error");
        i18n_ui::bind_format(
            &failures,
            "label",
            "{count} failed",
            &[("count", &stats.failures.to_string())],
        );
        summary.append(&failures);
    }
    button.set_child(Some(&summary));
    let arrow = gtk::ToggleButton::builder()
        .active(expanded)
        .css_classes(["flat", "studio-icon"])
        .build();
    i18n_ui::accessible_label(&arrow, label);
    let chevron = |open| {
        crate::studio_icons::glyph(if open {
            "chevron-down"
        } else {
            "chevron-right"
        })
    };
    arrow.set_child(Some(&chevron(expanded)));
    button
        .bind_property("active", &arrow, "active")
        .bidirectional()
        .sync_create()
        .build();
    control.replace(button.downgrade());
    let indicator = arrow.downgrade();
    button.connect_toggled(move |button| {
        if let Some(arrow) = indicator.upgrade() {
            arrow.set_child(Some(&chevron(button.is_active())));
        }
        toggle(button.is_active());
    });
    line.append(&button);
    if let Some(actions) = actions {
        actions.set_spacing(6);
        line.append(actions);
    }
    line.append(&arrow);
    line.upcast()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_search::{find, Filter};
    use serde_json::json;

    fn event(mut v: serde_json::Value) -> Arc<Item> {
        if v["turnId"].is_null() {
            v["turnId"] = json!("t");
        }
        Arc::new(Item::from_value(&v))
    }
    fn command(id: &str, output: &str) -> Arc<Item> {
        event(
            json!({"id":id,"type":"commandExecution","command":"cargo test","aggregatedOutput":output}),
        )
    }
    fn group(store: &gio::ListStore) -> Rc<Group> {
        store
            .item(0)
            .and_downcast::<glib::BoxedAnyObject>()
            .unwrap()
            .borrow::<Row>()
            .group
            .clone()
            .unwrap()
    }
    #[test]
    fn summary_counts_wire_events_and_keeps_failures_visible_while_running() {
        let items = [
            event(
                json!({"id":"r","type":"reasoning","summary":[{"text":"**Check progress** then test"}]}),
            ),
            event(
                json!({"id":"c","type":"commandExecution","command":["bash","-lc","rg test"],"status":"completed","error":false}),
            ),
            event(
                json!({"id":"x","type":"commandExecution","command":"cargo test","status":"failed"}),
            ),
            event(json!({"id":"w","type":"webSearch"})),
            event(json!({"id":"m","type":"mcpToolCall","error":{"message":"no response"}})),
            event(json!({"id":"f","type":"fileChange","changes":[{"path":"a"},{"path":"b"}]})),
        ];
        let s = Summary::new(&items, true);
        assert_eq!(
            (s.explored, s.commands, s.tools, s.web, s.files, s.failures),
            (1, 1, 1, 1, 2, 2)
        );
        assert!(s.busy);
        assert_eq!(s.stage, "Check progress");
        assert!(!Summary::new(&items, false).busy);
        assert!(
            Summary::new(
                &[event(
                    json!({"id":"p","type":"dynamicToolCall","status":"inProgress"})
                )],
                false
            )
            .busy
        );
    }
    #[test]
    fn turns_final_responses_and_explicit_commands_bound_activity() {
        let shell = event(
            json!({"type":"commandExecution","id":"s","command":"rg key","source":"userShell"}),
        );
        let plan = event(json!({"id":"p","type":"plan","text":"Next"}));
        let last = event(json!({"id":"end","type":"agentMessage","text":"Finished"}));
        let progress = event(
            json!({"id":"note","type":"agentMessage","phase":"commentary","text":"Checking now"}),
        );
        let items = [
            command("a", "a"),
            shell.clone(),
            command("b", "b"),
            progress.clone(),
            last,
            command("c", "c"),
            plan.clone(),
            event(json!({"id":"n","turnId":"next","type":"commandExecution"})),
        ];
        assert_eq!(
            runs(&items).map(|r| r.len()).collect::<Vec<_>>(),
            [1, 1, 2, 1, 1, 1, 1]
        );
        assert!(parts(&shell).any(|p| p == Part::Plain));
        assert!(parts(&plan).any(|p| p == Part::Plain));
        assert_eq!(runs(&[command("x", "x"), progress]).count(), 2);
    }
    #[test]
    fn displayed_summary_keeps_raw_source_and_search_disclosure() {
        let source = "**恢复** <span> [unsafe](javascript:alert)";
        let mut item = event(json!({"id":"r","type":"reasoning","summary":[source]}));
        crate::chat_content::prepare(Arc::make_mut(&mut item));
        let markup = item.markup.as_deref().unwrap();
        assert!(markup.contains("<b>恢复</b> &lt;span&gt;"));
        assert!(!markup.contains("href="));
        assert_eq!(item.body, source);
        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        let items = [item, command("c", "**literal**")];
        reconcile(&store, &items);
        let hit = find(&items, "**恢复**", true, Filter::All)
            .unwrap()
            .remove(0);
        assert_eq!(hit.source, Some(0.."**恢复**".len()));
        assert_eq!(locate(&store, &hit), Some(1));
        assert!(group(&store).is_open());
    }

    #[test]
    fn large_partial_and_command_details_stay_literal() {
        for mut item in [
            event(json!({"id":"r","type":"reasoning","summary":["**中文**".repeat(2000)]})),
            event(
                json!({"id":"p","type":"reasoning","summary":["**partial**"],"_studioTruncated":true}),
            ),
            command("c", "**literal**"),
        ] {
            crate::chat_content::prepare(Arc::make_mut(&mut item));
            assert!(item.markup.is_none() && item.rich.is_none());
        }
    }

    #[test]
    fn stale_hit_does_not_open_and_current_hit_reveals_exact_output() {
        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        let mut items = [command("a", "note"), command("b", "needle")];
        let hit = find(&items, "needle", true, Filter::All).unwrap().remove(0);
        assert!(hit.source.is_some());
        reconcile(&store, &items);
        items[1] = command("b", "edited");
        reconcile(&store, &items);
        assert_eq!(locate(&store, &hit), None);
        assert_eq!(store.n_items(), 1);
        let hit = find(&items, "edited", true, Filter::All).unwrap().remove(0);
        assert_eq!(locate(&store, &hit), Some(2));
        assert_eq!(store.n_items(), 3);
        assert!(group(&store).is_open());
        assert_eq!(
            store
                .item(2)
                .and_downcast::<glib::BoxedAnyObject>()
                .unwrap()
                .borrow::<Row>()
                .item
                .id,
            "b"
        );
    }
    #[test]
    fn expanded_rows_survive_streaming_and_old_controls_cannot_modify_the_new_model() {
        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        let mut items = [command("a", "fixed"), command("b", "updating")];
        reconcile_turns(&store, &items, Some("t"));
        let old = group(&store);
        assert!(old.active);
        old.set_open(true);
        let fixed = store.item(1).unwrap();
        items[1] = command("b", "updated");
        reconcile(&store, &items);
        assert!(!group(&store).active);
        old.set_open(false);
        assert_eq!(store.n_items(), 3);
        assert_eq!(store.item(1).unwrap(), fixed);
        reconcile(&store, &items[..1]);
        assert_eq!(store.n_items(), 1);
        reconcile(&store, &items);
        assert_eq!(store.n_items(), 3);
        group(&store).set_open(false);
        assert_eq!(store.n_items(), 1);
    }
    #[test]
    fn folded_work_does_not_materialize_hundreds_of_entries() {
        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        // Exercise 400 independent model rows without inserting 400
        // snapshots into the process-wide 256-entry cache. Other tests
        // can be exporting their provider details on parallel threads.
        let command = command("template", "task");
        let items = (0..400)
            .map(|i| {
                Arc::new(Item {
                    id: i.to_string(),
                    ..(*command).clone()
                })
            })
            .collect::<Vec<_>>();
        reconcile(&store, &items);
        assert_eq!(store.n_items(), 1);
        assert!(group(&store).details.borrow().is_empty());
        assert_eq!(reveal_item(&store, "399", Some("t")), Some(400));
        assert_eq!(store.n_items(), 401);
    }
}
