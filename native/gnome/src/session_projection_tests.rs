use super::*;
use serde_json::json;

fn row(id: &str, cwd: &str, loaded: bool, status: Option<Status>) -> Row {
    Row {
        backend: "codex".into(),
        thread: Thread::from_value(&json!({
            "id": id,
            "parentThreadId": format!("parent-{id}"),
            "name": format!("Session {id}"),
            "cwd": cwd,
        }))
        .unwrap(),
        loaded,
        status,
    }
}

fn status(active: bool, attention: bool, stale: bool) -> Option<Status> {
    Some(Status {
        active,
        attention,
        stale,
    })
}

fn request(rows: Vec<Row>) -> Request {
    Request {
        serial: 1,

        rows: Arc::new(rows),
        pins: vec![],
        pinned_only: false,
        scope: 0,
        query: String::new(),
        filter: Arc::new(Filter::new(&[], &[]).unwrap()),
    }
}

fn ids(projection: &Projection) -> Vec<&str> {
    projection
        .rows
        .iter()
        .map(|row| row.thread.id.as_str())
        .collect()
}

fn counts(projection: &Projection) -> (usize, usize, usize) {
    (
        projection.counts.all,
        projection.counts.active,
        projection.counts.attention,
    )
}

fn assert_section_coverage(projection: &Projection) {
    let mut next = 0;
    for section in &projection.sections {
        assert_eq!(section.start as usize, next, "sections must be contiguous");
        assert!(section.end > section.start, "sections must not be empty");
        assert!(section.end as usize <= projection.rows.len());
        let rows = &projection.rows[section.start as usize..section.end as usize];
        assert!(rows.iter().all(|row| row.thread.pinned == section.pinned));
        if !section.pinned {
            assert!(rows.iter().all(|row| row.thread.cwd == section.path));
        }
        next = section.end as usize;
    }
    assert_eq!(
        next,
        projection.rows.len(),
        "each row belongs to exactly one section"
    );
}

#[test]
fn pins_follow_request_rank_in_one_leading_section() {
    let mut base = request(vec![
        row("plain", "/work/plain", false, None),
        row("pin-a", "/work/a", false, None),
        row("other", "/work/other", false, None),
        row("pin-b", "/work/b", false, None),
    ]);
    base.pins = vec![
        "codex:missing".into(),
        "codex:pin-b".into(),
        "other:plain".into(),
        "codex:pin-a".into(),
    ];
    let projection = project(base).unwrap();
    assert_eq!(ids(&projection), ["pin-b", "pin-a", "plain", "other"]);
    assert_eq!(
        projection
            .sections
            .iter()
            .filter(|section| section.pinned)
            .count(),
        1
    );
    let pinned = &projection.sections[0];
    assert!(pinned.pinned);
    assert_eq!((pinned.start, pinned.end), (0, 2));
    assert_section_coverage(&projection);
}

#[test]
fn projects_follow_first_occurrence_and_preserve_thread_identity_and_input_order() {
    let base = request(vec![
        row("z-first", "/work/zeta", false, None),
        row("a-first", "/work/alpha", false, None),
        row("z-second", "/work/zeta", false, None),
        row("a-second", "/work/alpha", false, None),
    ]);
    let originals = base.rows.clone();
    let projection = project(base).unwrap();
    assert_eq!(
        ids(&projection),
        ["z-first", "z-second", "a-first", "a-second"]
    );
    assert_eq!(projection.sections.len(), 2);
    assert_eq!(
        projection
            .sections
            .iter()
            .map(|section| (
                section.start,
                section.end,
                section.label.as_str(),
                section.path.as_str(),
                section.pinned,
            ))
            .collect::<Vec<_>>(),
        [
            (0, 2, "zeta", "/work/zeta", false),
            (2, 4, "alpha", "/work/alpha", false),
        ]
    );
    for projected in &projection.rows {
        let thread = &projected.thread;
        assert_eq!(
            thread,
            &originals
                .iter()
                .find(|row| row.thread.id == thread.id)
                .unwrap()
                .thread
        );
    }
    assert_section_coverage(&projection);
}

#[test]
fn equal_basenames_in_distinct_full_paths_remain_separate_groups() {
    let projection = project(request(vec![
        row("left-one", "/left/project", false, None),
        row("right-one", "/right/project", false, None),
        row("left-two", "/left/project", false, None),
    ]))
    .unwrap();
    assert_eq!(ids(&projection), ["left-one", "left-two", "right-one"]);
    assert_eq!(
        projection
            .sections
            .iter()
            .map(|section| (
                section.start,
                section.end,
                section.label.as_str(),
                section.path.as_str(),
            ))
            .collect::<Vec<_>>(),
        [
            (0, 2, "project", "/left/project"),
            (2, 3, "project", "/right/project"),
        ]
    );
    assert_section_coverage(&projection);
}

#[test]
fn counts_precede_scope_and_pinned_only_with_stale_active_and_loaded_idle() {
    let mut base = request(vec![
        row("active", "/work", false, status(true, false, false)),
        row("stale", "/work", true, status(true, false, true)),
        row("loaded-idle", "/work", true, status(false, false, false)),
        row("cold-unread", "/work", false, status(false, true, false)),
        row("loaded-unknown", "/work", true, None),
    ]);
    base.pins = vec!["codex:loaded-idle".into()];
    for scope in 0..=4 {
        for pinned_only in [false, true] {
            let projection = project(Request {
                scope,
                pinned_only,
                ..base.clone()
            })
            .unwrap();
            assert_eq!(
                counts(&projection),
                (5, 1, 3),
                "scope={scope}, pinned_only={pinned_only}"
            );
        }
    }
    let active = project(Request {
        scope: 3,
        ..base.clone()
    })
    .unwrap();
    assert_eq!(ids(&active), ["active"]);
    let pinned_active = project(Request {
        scope: 3,
        pinned_only: true,
        ..base.clone()
    })
    .unwrap();
    assert!(pinned_active.rows.is_empty());
    assert!(pinned_active.sections.is_empty());
    let attention = project(Request { scope: 4, ..base }).unwrap();
    assert_eq!(ids(&attention), ["loaded-idle", "stale", "loaded-unknown"]);
}

#[test]
fn hidden_policy_and_literal_query_restrict_rows_and_counts_before_pins_and_scope() {
    let mut base = request(vec![
        row(
            "needle-hidden",
            "/private/child",
            true,
            status(true, false, false),
        ),
        row(
            "needle-drop",
            "/work/build/drop",
            true,
            status(true, false, false),
        ),
        row(
            "needle-title",
            "/visible",
            true,
            status(false, false, false),
        ),
        row(
            "directory",
            "/NEEDLE/project",
            false,
            status(true, false, false),
        ),
        row("needle-keep", "/work/build/keep", false, None),
        row("unmatched", "/visible", true, status(true, false, false)),
    ]);
    base.filter = Arc::new(
        Filter::new(
            &["/private".into()],
            &["**/build/".into(), "!/work/build/keep/".into()],
        )
        .unwrap(),
    );
    base.pins = vec![
        "codex:needle-hidden".into(),
        "codex:needle-drop".into(),
        "codex:needle-title".into(),
    ];
    base.query = "NEEDLE".into();
    let projection = project(base.clone()).unwrap();
    assert_eq!(
        ids(&projection),
        ["needle-title", "directory", "needle-keep"]
    );
    assert_eq!(counts(&projection), (3, 1, 1));
    assert_section_coverage(&projection);
    let active = project(Request {
        scope: 3,
        pinned_only: true,
        ..base.clone()
    })
    .unwrap();
    assert!(active.rows.is_empty());
    assert_eq!(counts(&active), (3, 1, 1));
    for query in ["Session needle-title ", "needle.*"] {
        let empty = project(Request {
            query: query.into(),
            ..base.clone()
        })
        .unwrap();
        assert!(
            empty.rows.is_empty(),
            "query must remain literal: {query:?}"
        );
        assert!(empty.sections.is_empty());
        assert_eq!(counts(&empty), (0, 0, 0));
    }
}

#[test]
fn attention_is_flat_with_pin_rank_and_loaded_input_order_across_projects() {
    let mut base = request(vec![
        row("z-first", "/work/zeta", true, status(false, false, false)),
        row("pin-a", "/work/alpha", true, None),
        row("a-first", "/work/alpha", true, None),
        row("z-second", "/work/zeta", true, None),
        row("pin-b", "/work/beta", true, None),
        row(
            "cold-unread",
            "/work/zeta",
            false,
            status(false, true, false),
        ),
    ]);
    base.scope = 4;
    base.pins = vec![
        "codex:pin-b".into(),
        "codex:cold-unread".into(),
        "codex:pin-a".into(),
    ];
    let projection = project(base.clone()).unwrap();
    assert_eq!(
        ids(&projection),
        ["pin-b", "pin-a", "z-first", "a-first", "z-second"]
    );
    assert!(projection.sections.is_empty());
    assert_eq!(counts(&projection), (6, 0, 5));
    assert!(projection.rows[..2].iter().all(|row| row.thread.pinned));
    assert!(projection.rows[2..].iter().all(|row| !row.thread.pinned));
    let pinned = project(Request {
        pinned_only: true,
        ..base
    })
    .unwrap();
    assert_eq!(ids(&pinned), ["pin-b", "pin-a"]);
    assert!(pinned.sections.is_empty());
    assert_eq!(counts(&pinned), (6, 0, 5));
}

#[test]
fn all_active_pinned_and_archive_scopes_have_covering_sections() {
    let mut base = request(vec![
        row("first", "/work/zeta", true, status(true, false, false)),
        row("pinned", "/work/alpha", true, status(true, false, false)),
        row("last", "/work/zeta", true, status(true, false, false)),
    ]);
    base.pins = vec!["codex:pinned".into()];
    for scope in [0, 3, 1, 2] {
        let projection = project(Request {
            scope,
            pinned_only: scope == 1,
            ..base.clone()
        })
        .unwrap();
        if scope == 1 {
            assert_eq!(ids(&projection), ["pinned"]);
            assert_eq!(projection.sections.len(), 1);
        } else {
            assert_eq!(ids(&projection), ["pinned", "first", "last"]);
            assert_eq!(projection.sections.len(), 2);
        }
        assert!(projection.sections[0].pinned);
        assert_section_coverage(&projection);
    }
}

#[test]
fn identical_ids_across_backends_keep_separate_status_pin_and_history() {
    let mut oc = row("same", "/project", true, status(true, false, false));
    oc.backend = "opencode".into();
    let cx = row("same", "/project", false, None);
    let mut all = request(vec![cx, oc]);
    all.pins = vec!["opencode:same".into()];
    let view = project(all.clone()).unwrap();
    assert_eq!(counts(&view), (2, 1, 1));
    assert_eq!(view.rows[0].backend, "opencode");
    assert!(view.rows[0].thread.pinned);
    assert!(!view.rows[1].thread.pinned);
    for scope in [3, 4] {
        all.scope = scope;
        let view = project(all.clone()).unwrap();
        assert_eq!(view.rows.len(), 1);
        assert_eq!(view.rows[0].backend, "opencode");
    }
}
