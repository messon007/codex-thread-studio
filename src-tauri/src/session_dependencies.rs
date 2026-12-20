//! An empty fork can be absent even from a fully paginated thread/list.
//! Read only rollout headers and only report actual history references.
use crate::{json_error, json_response, GatewayState};
use axum::{
    body::Body,
    extract::{Path as Params, State},
    http::{Response, StatusCode},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    io::{BufRead, BufReader, Read},
    path::Path,
    time::{Duration, Instant},
};
use uuid::Uuid;

static SCANS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

pub(super) async fn lookup(
    State(state): State<GatewayState>,
    Params((backend, id)): Params<(String, String)>,
) -> Response<Body> {
    let Some(instance) = state.codex_backends.get(&backend) else {
        return json_error(StatusCode::BAD_REQUEST, "Invalid Codex backend");
    };
    if id.is_empty() || id.len() > 256 || id.chars().any(char::is_control) {
        return json_error(StatusCode::BAD_REQUEST, "Invalid Codex session");
    }
    let Ok(permit) = SCANS.try_acquire() else {
        return json_error(StatusCode::TOO_MANY_REQUESTS, "Session lookup busy");
    };
    let home = instance.server.local_codex_home().await;
    let root = Uuid::parse_str(&id).ok();
    let mut report = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        match (home, root) {
            (Some(home), Some(root)) => scan(&home, root),
            _ => Report {
                partial: true,
                ..Default::default()
            },
        }
    })
    .await
    .unwrap_or(Report {
        partial: true,
        ..Default::default()
    });
    // Only fall back to explicit attachment relationships. Older servers can
    // silently ignore the filter and return their entire ordinary catalog.
    if report.partial || report.ids.is_empty() {
        report.partial = true;
        let _ = tokio::time::timeout(Duration::from_secs(5), async {
            let mut cursor = serde_json::Value::Null;
            for _ in 0..5 {
                let Ok(page) = instance
                    .server
                    .request_private_read(
                        "thread/list",
                        serde_json::json!({
                            "attachedToThreadId":id,"modelProviders":[],"limit":100,"cursor":cursor
                        }),
                    )
                    .await
                else {
                    break;
                };
                if !append_attached(&mut report, &id, &page) {
                    break;
                }
                let next = &page["nextCursor"];
                if !next
                    .as_str()
                    .is_some_and(|s| !s.is_empty() && s.len() < 4096)
                    || next == &cursor
                {
                    break;
                }
                cursor = next.clone();
            }
        })
        .await;
    }
    if report.ids.len() > 100 {
        report.partial = true;
        report.ids.truncate(100);
    }
    json_response(StatusCode::OK, &report)
}

fn append_attached(report: &mut Report, root: &str, page: &serde_json::Value) -> bool {
    let mut found = false;
    for item in page["data"].as_array().into_iter().flatten().take(100) {
        if report.ids.len() > 100 {
            break;
        }
        if item["attachedToThreadId"] != root {
            continue;
        }
        if let Some(id) = item["id"].as_str().filter(|s| {
            !s.is_empty() && s.len() <= 256 && *s != root && !s.chars().any(char::is_control)
        }) {
            if !report.ids.iter().any(|s| s == id) {
                report.ids.push(id.to_owned());
                found = true;
            }
        }
    }
    found
}

#[derive(Deserialize)]
struct Header {
    r#type: String,
    payload: Metadata,
}
#[derive(Deserialize)]
struct Metadata {
    id: String,
    history_base: Option<Base>,
}
#[derive(Deserialize)]
struct Base {
    thread_id: String,
}
#[derive(Default, Serialize)]
struct Report {
    ids: Vec<String>,
    partial: bool,
}

fn scan(home: &Path, root: Uuid) -> Report {
    let mut report = Report::default();
    let mut segments = BTreeMap::new();
    let mut references = Vec::new();
    let mut dirs = vec![
        (home.join("sessions"), 3),
        (home.join("archived_sessions"), 0),
    ];
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut remaining = 256 * 1024 * 1024u64;
    let mut entries = 0;
    let mut line = Vec::new();
    'scan: while let Some((dir, depth)) = dirs.pop() {
        match dir.symlink_metadata() {
            Ok(m) if m.is_dir() && !m.is_symlink() => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            _ => {
                report.partial = true;
                continue;
            }
        }
        let Ok(files) = fs::read_dir(dir) else {
            report.partial = true;
            continue;
        };
        for entry in files {
            entries += 1;
            if entries > 30000 || remaining == 0 || Instant::now() >= deadline {
                report.partial = true;
                break 'scan;
            }
            let Ok(entry) = entry else {
                report.partial = true;
                continue;
            };
            let Ok(kind) = entry.file_type() else {
                report.partial = true;
                continue;
            };
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if kind.is_dir() && depth > 0 && name.bytes().all(|b| b.is_ascii_digit()) {
                dirs.push((path, depth - 1));
                continue;
            }
            if !kind.is_file() || !name.starts_with("rollout-") || !name.ends_with(".jsonl") {
                continue;
            }
            let Ok(file) = fs::File::open(&path) else {
                report.partial = true;
                continue;
            };
            line.clear();
            let mut reader = BufReader::new(file.take(remaining.min(1024 * 1024)));
            let read = reader.read_until(b'\n', &mut line);
            remaining -= line.len() as u64;
            if read.is_err() {
                report.partial = true;
                continue;
            }
            let Ok(header) = serde_json::from_slice::<Header>(&line) else {
                report.partial = true;
                continue;
            };
            if header.r#type != "session_meta" {
                report.partial = true;
                continue;
            }
            let Ok(child) = Uuid::parse_str(&header.payload.id) else {
                report.partial = true;
                continue;
            };
            // A continuation file is named ...-<session>_<segment>.jsonl.
            // Other forks can reference its segment ID instead of the session ID.
            let stem = name.trim_end_matches(".jsonl");
            let ending = format!("-{child}");
            if !stem.ends_with(&ending) {
                let segment = stem
                    .rsplit_once('_')
                    .filter(|(prefix, _)| prefix.ends_with(&ending))
                    .and_then(|(_, suffix)| Uuid::parse_str(suffix).ok());
                let Some(segment) = segment else {
                    report.partial = true;
                    continue;
                };
                segments.insert(segment, child);
            }
            if let Some(base) = header.payload.history_base {
                match Uuid::parse_str(&base.thread_id) {
                    Ok(parent) => references.push((parent, child)),
                    Err(_) => report.partial = true,
                }
            }
        }
    }
    let mut children = BTreeMap::<Uuid, BTreeSet<Uuid>>::new();
    for (base, child) in references {
        let parent = segments.get(&base).copied().unwrap_or(base);
        if parent != child {
            children.entry(parent).or_default().insert(child);
        }
    }
    // Include indirect blockers, deepest first. Never follow a cycle back to the target.
    let mut pending = VecDeque::from([root]);
    let mut seen = BTreeSet::from([root]);
    while let Some(parent) = pending.pop_front() {
        for &child in children.get(&parent).into_iter().flatten() {
            if !seen.insert(child) {
                report.partial = true;
                continue;
            }
            pending.push_back(child);
            report.ids.push(child.to_string());
        }
    }
    report.ids.reverse();
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_catalog_rows_and_self_are_not_dependencies() {
        let mut report = Report::default();
        let page = serde_json::json!({"data":[{"id":"ordinary"},{"id":"root","attachedToThreadId":"root"},{"id":"side","attachedToThreadId":"root"},{"id":"other","attachedToThreadId":"elsewhere"}]});
        assert!(append_attached(&mut report, "root", &page));
        assert!(!append_attached(&mut report, "root", &page));
        assert_eq!(report.ids, ["side"]);
    }

    #[test]
    fn resolves_segment_references_and_does_not_offer_a_continuation_for_deletion() {
        let temp = tempfile::tempdir().unwrap();
        let root = Uuid::new_v4();
        let segment = Uuid::new_v4();
        let fork = Uuid::new_v4();
        let dir = temp.path().join("sessions");
        fs::create_dir(&dir).unwrap();
        for (id, base, suffix) in [
            (root, root, format!("{root}_{segment}")),
            (fork, segment, fork.to_string()),
        ] {
            let header = serde_json::json!({"type":"session_meta","payload":{
                "id":id.to_string(), "history_base":{"thread_id":base.to_string()}
            }});
            fs::write(
                dir.join(format!("rollout-date-{suffix}.jsonl")),
                header.to_string(),
            )
            .unwrap();
        }
        let result = scan(temp.path(), root);
        assert!(!result.partial);
        assert_eq!(result.ids, [fork.to_string()]);
    }

    #[test]
    fn identifies_hidden_and_archived_history_dependencies_without_including_spawned_agents() {
        let temp = tempfile::tempdir().unwrap();
        let root = Uuid::new_v4();
        let fork = Uuid::new_v4();
        let leaf = Uuid::new_v4();
        for (dir, id, parent) in [
            ("sessions/2026/09/18", fork, Some(root)),
            ("archived_sessions", leaf, Some(fork)),
            ("sessions/2026/12/18", Uuid::new_v4(), None),
            ("sessions/2026/12/18", Uuid::new_v4(), Some(Uuid::new_v4())),
        ] {
            let path = temp.path().join(dir);
            fs::create_dir_all(&path).unwrap();
            let header = serde_json::json!({"type":"session_meta","payload":{
                "id":id.to_string(),"forked_from_id":root.to_string(),
                "history_base":parent.map(|p|serde_json::json!({"thread_id":p.to_string()}))
            }});
            fs::write(
                path.join(format!("rollout-date-{id}.jsonl")),
                format!("{header}\nnot metadata"),
            )
            .unwrap();
        }
        let result = scan(temp.path(), root);
        assert!(!result.partial);
        assert_eq!(result.ids, [leaf.to_string(), fork.to_string()]);
        assert!(scan(temp.path(), leaf).ids.is_empty());
    }
}
