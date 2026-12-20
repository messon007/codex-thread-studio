use super::*;
use serde_json::json;

fn row(id: &str, cwd: &str, loaded: bool, status: Option<Status>) -> Row {
    Row {
        backend: "codex".into(),
        thread: Thread::from_value(&json!({
            "id": id,
            "name": format!("Session {id}"),
            "cwd": cwd,
        }))
        .unwrap(),
        status,
        loaded,
    }
}

fn status(active: bool, attention: bool, stale: bool) -> Option<Status> {
    Some(Status {
        active,
        attention,
        stale,
    })
}

fn request(rows: Vec<Row>, scope: u32) -> Request {
    Request {
        serial: 1,

        rows: Arc::new(rows),
        pins: vec![],
        pinned_only: false,
        scope,
        query: String::new(),
        filter: Arc::new(Filter::new(&[], &[]).unwrap()),
    }
}

fn ids(request: Request) -> Vec<String> {
    prepare(request)
        .expect("session filtering succeeds")
        .into_iter()
        .map(|thread| thread.id)
        .collect()
}

#[test]
fn attention_includes_loaded_idle_without_unread_attention() {
    let base = request(
        vec![row("idle", "/visible", true, status(false, false, false))],
        4,
    );
    assert_eq!(ids(base.clone()), ["idle"]);
    assert!(ids(Request { scope: 3, ..base }).is_empty());
}

#[test]
fn attention_excludes_cold_unread_rows() {
    let base = request(
        vec![row("unread", "/visible", false, status(false, true, false))],
        4,
    );
    assert!(ids(base.clone()).is_empty());
    assert_eq!(ids(Request { scope: 0, ..base }), ["unread"]);
}

#[test]
fn stale_loaded_rows_remain_in_attention_but_not_active() {
    let base = request(
        vec![row("stale", "/visible", true, status(true, false, true))],
        4,
    );
    assert_eq!(ids(base.clone()), ["stale"]);
    assert!(ids(Request { scope: 3, ..base }).is_empty());
}

#[test]
fn loaded_active_rows_appear_in_attention_and_active() {
    let base = request(
        vec![row("active", "/visible", true, status(true, false, false))],
        4,
    );
    assert_eq!(ids(base.clone()), ["active"]);
    assert_eq!(ids(Request { scope: 3, ..base }), ["active"]);
}

#[test]
fn empty_process_and_cold_rows_have_no_attention() {
    assert!(ids(request(vec![], 4)).is_empty());
    let base = request(
        vec![
            row("unknown", "/visible", false, None),
            row("idle", "/visible", false, status(false, false, false)),
            row("unread", "/visible", false, status(false, true, false)),
            row("active", "/visible", false, status(true, true, false)),
            row("stale", "/visible", false, status(true, true, true)),
        ],
        4,
    );
    assert!(ids(base.clone()).is_empty());
    assert_eq!(
        ids(Request { scope: 0, ..base }),
        ["unknown", "idle", "unread", "active", "stale"]
    );
}

#[test]
fn loaded_history_without_status_appears_in_attention() {
    assert_eq!(
        ids(request(vec![row("loaded", "/visible", true, None)], 4)),
        ["loaded"]
    );
}

#[test]
fn pinned_only_still_restricts_attention() {
    let mut base = request(
        vec![
            row("unpinned", "/visible", true, status(false, false, false)),
            row("pinned", "/visible", true, status(false, false, false)),
            row("cold", "/visible", false, status(false, true, false)),
        ],
        4,
    );
    base.pins = vec!["codex:pinned".into(), "codex:cold".into()];
    base.pinned_only = true;
    let rows = prepare(base).unwrap();
    assert_eq!(
        rows.iter()
            .map(|thread| thread.id.as_str())
            .collect::<Vec<_>>(),
        ["pinned"]
    );
    assert!(rows[0].pinned);
}

#[test]
fn query_still_restricts_attention_by_title_or_directory() {
    let mut base = request(
        vec![
            row("needle-title", "/visible", true, None),
            row("directory", "/needle-path", true, None),
            row("other", "/visible", true, None),
            row("needle-cold", "/visible", false, status(false, true, false)),
        ],
        4,
    );
    base.query = "NEEDLE".into();
    assert_eq!(ids(base), ["needle-title", "directory"]);
}

#[test]
fn exact_hidden_directories_still_restrict_pinned_matching_attention() {
    let mut base = request(
        vec![
            row("hidden", "/hidden", true, status(false, false, false)),
            row("visible", "/visible", true, status(false, false, false)),
        ],
        4,
    );
    base.filter = Arc::new(Filter::new(&["/hidden".into()], &[]).unwrap());
    base.pins = vec!["codex:hidden".into(), "codex:visible".into()];
    base.pinned_only = true;
    base.query = "Session".into();
    assert_eq!(ids(base), ["visible"]);
}

#[test]
fn archive_count_is_independent_of_search_but_respects_hidden_directories() {
    let mut req = request(
        vec![
            row("one", "/visible", false, None),
            row("two", "/visible", false, None),
            row("three", "/private", false, None),
        ],
        2,
    );
    req.filter = Arc::new(Filter::new(&["/private".into()], &[]).unwrap());
    req.query = "one".into();
    let counts = project(req.clone()).unwrap().counts;
    assert_eq!((counts.catalog, counts.all), (2, 1));
    req.query = "missing".into();
    let counts = project(req).unwrap().counts;
    assert_eq!((counts.catalog, counts.all), (2, 0));
}
