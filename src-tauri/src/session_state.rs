use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{AnnotationDraft, OpeningMessage};

pub(crate) const MAX_PINNED_SESSIONS: usize = 10;
pub(crate) const PIN_LIMIT_ERROR: &str = "at most 10 sessions can be pinned";

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SessionTurnOptions {
    pub(crate) model: String,
    pub(crate) effort: String,
    pub(crate) service_tier: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QueuedMessage {
    pub(crate) id: String,
    pub(crate) text: String,
    #[serde(default)]
    pub(crate) input: Vec<Value>,
    pub(crate) created_at: i64,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SessionStateSnapshot {
    pub(crate) annotation_drafts: BTreeMap<String, Vec<AnnotationDraft>>,
    pub(crate) annotation_additional: BTreeMap<String, String>,
    pub(crate) opening_messages: BTreeMap<String, OpeningMessage>,
    pub(crate) pinned_sessions: Vec<String>,
    pub(crate) turn_options: BTreeMap<String, SessionTurnOptions>,
    pub(crate) message_queues: BTreeMap<String, Vec<QueuedMessage>>,
}

pub(crate) fn initialize(path: &Path) -> Result<(), String> {
    connection(path).map(|_| ())
}

pub(crate) fn load(path: &Path) -> Result<SessionStateSnapshot, String> {
    let connection = connection(path)?;
    let mut snapshot = SessionStateSnapshot::default();

    let mut statement = connection
        .prepare(
            "SELECT session_key, drafts_json FROM session_annotation_drafts ORDER BY session_key",
        )
        .map_err(sql_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(sql_error)?;
    for row in rows {
        let (session_key, drafts_json) = row.map_err(sql_error)?;
        let drafts = serde_json::from_str(&drafts_json)
            .map_err(|error| format!("invalid annotation drafts for {session_key}: {error}"))?;
        snapshot.annotation_drafts.insert(session_key, drafts);
    }
    drop(statement);

    let mut statement = connection
        .prepare(
            "SELECT session_key, content FROM session_annotation_additional ORDER BY session_key",
        )
        .map_err(sql_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(sql_error)?;
    for row in rows {
        let (session_key, content) = row.map_err(sql_error)?;
        snapshot.annotation_additional.insert(session_key, content);
    }
    drop(statement);

    let mut statement = connection
        .prepare(
            "SELECT session_key, message_json FROM session_opening_messages ORDER BY session_key",
        )
        .map_err(sql_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(sql_error)?;
    for row in rows {
        let (session_key, message_json) = row.map_err(sql_error)?;
        let message = serde_json::from_str(&message_json)
            .map_err(|error| format!("invalid opening message for {session_key}: {error}"))?;
        snapshot.opening_messages.insert(session_key, message);
    }
    drop(statement);

    snapshot.pinned_sessions = load_pins_with_connection(&connection)?;

    let mut statement = connection
        .prepare(
            "SELECT session_key, model, effort, service_tier FROM session_turn_options ORDER BY session_key",
        )
        .map_err(sql_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                SessionTurnOptions {
                    model: row.get(1)?,
                    effort: row.get(2)?,
                    service_tier: row.get(3)?,
                },
            ))
        })
        .map_err(sql_error)?;
    for row in rows {
        let (session_key, options) = row.map_err(sql_error)?;
        snapshot.turn_options.insert(session_key, options);
    }
    drop(statement);

    let mut statement = connection
        .prepare("SELECT session_key, queue_json FROM session_message_queues ORDER BY session_key")
        .map_err(sql_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(sql_error)?;
    for row in rows {
        let (session_key, queue_json) = row.map_err(sql_error)?;
        let queue = serde_json::from_str(&queue_json)
            .map_err(|error| format!("invalid message queue for {session_key}: {error}"))?;
        snapshot.message_queues.insert(session_key, queue);
    }

    Ok(snapshot)
}

pub(crate) fn set_pinned(
    path: &Path,
    session_key: &str,
    pinned: bool,
) -> Result<Vec<String>, String> {
    set_pinned_at(path, session_key, pinned, now_ms()?)
}

pub(crate) fn load_pins(path: &Path) -> Result<Vec<String>, String> {
    load_pins_with_connection(&connection(path)?)
}

pub(crate) fn load_turn_options(path: &Path, key: &str) -> Result<SessionTurnOptions, String> {
    connection(path)?
        .query_row(
            "SELECT model,effort,service_tier FROM session_turn_options WHERE session_key=?1",
            [key],
            |row| {
                Ok(SessionTurnOptions {
                    model: row.get(0)?,
                    effort: row.get(1)?,
                    service_tier: row.get(2)?,
                })
            },
        )
        .optional()
        .map(|options| options.unwrap_or_default())
        .map_err(sql_error)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnnotationSnapshot {
    pub(crate) drafts: Vec<AnnotationDraft>,
    pub(crate) additional: String,
    pub(crate) revision: String,
}
fn annotation_snapshot(connection: &Connection, key: &str) -> Result<AnnotationSnapshot, String> {
    use sha2::{Digest, Sha256};
    let drafts_json: String = connection.query_row(
        "SELECT CASE WHEN length(CAST(drafts_json AS BLOB)) <= 2097152 THEN drafts_json ELSE NULL END FROM session_annotation_drafts WHERE session_key=?1",[key],|row|row.get(0)
    ).optional().map_err(sql_error)?.unwrap_or_else(||"[]".into());
    let additional: String = connection.query_row(
        "SELECT CASE WHEN length(CAST(content AS BLOB)) <= 32768 THEN content ELSE NULL END FROM session_annotation_additional WHERE session_key=?1",[key],|row|row.get(0)
    ).optional().map_err(sql_error)?.unwrap_or_default();
    let drafts: Vec<AnnotationDraft> =
        serde_json::from_str(&drafts_json).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec(&(&drafts, &additional)).map_err(|e| e.to_string())?;
    Ok(AnnotationSnapshot {
        drafts,
        additional,
        revision: Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    })
}
pub(crate) fn annotations(path: &Path, key: &str) -> Result<AnnotationSnapshot, String> {
    let mut connection = connection(path)?;
    let transaction = connection.transaction().map_err(sql_error)?;
    annotation_snapshot(&transaction, key)
}
pub(crate) fn replace_annotations_checked(
    path: &Path,
    key: &str,
    drafts: &[AnnotationDraft],
    additional: &str,
    expected: &str,
) -> Result<Option<AnnotationSnapshot>, String> {
    let mut connection = connection(path)?;
    let transaction = connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(sql_error)?;
    if annotation_snapshot(&transaction, key)?.revision != expected {
        return Ok(None);
    }
    write_annotations(&transaction, key, drafts, additional)?;
    let saved = annotation_snapshot(&transaction, key)?;
    transaction.commit().map_err(sql_error)?;
    Ok(Some(saved))
}

/// Remove only the exact records included in an acknowledged submission.
/// Current records and additional text may have changed while the model ran.
pub(crate) fn consume_annotations(
    path: &Path,
    key: &str,
    submitted: &[AnnotationDraft],
    additional: &str,
) -> Result<AnnotationSnapshot, String> {
    let mut connection = connection(path)?;
    let transaction = connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(sql_error)?;
    let mut current = annotation_snapshot(&transaction, key)?;
    current
        .drafts
        .retain(|draft| !submitted.iter().any(|sent| sent == draft));
    if current.additional == additional {
        current.additional.clear();
    }
    write_annotations(&transaction, key, &current.drafts, &current.additional)?;
    let saved = annotation_snapshot(&transaction, key)?;
    transaction.commit().map_err(sql_error)?;
    Ok(saved)
}

pub(crate) fn replace_annotations(
    path: &Path,
    session_key: &str,
    drafts: &[AnnotationDraft],
    additional: &str,
) -> Result<(), String> {
    let mut connection = connection(path)?;
    let transaction = connection.transaction().map_err(sql_error)?;
    write_annotations(&transaction, session_key, drafts, additional)?;
    transaction.commit().map_err(sql_error)
}
fn write_annotations(
    transaction: &Connection,
    session_key: &str,
    drafts: &[AnnotationDraft],
    additional: &str,
) -> Result<(), String> {
    let drafts_json = serde_json::to_string(drafts).map_err(|error| error.to_string())?;
    if drafts.is_empty() {
        transaction
            .execute(
                "DELETE FROM session_annotation_drafts WHERE session_key = ?1",
                [session_key],
            )
            .map_err(sql_error)?;
    } else {
        transaction
            .execute(
                "INSERT INTO session_annotation_drafts(session_key, drafts_json) VALUES (?1, ?2)
                 ON CONFLICT(session_key) DO UPDATE SET drafts_json = excluded.drafts_json",
                params![session_key, drafts_json],
            )
            .map_err(sql_error)?;
    }
    if additional.is_empty() {
        transaction
            .execute(
                "DELETE FROM session_annotation_additional WHERE session_key = ?1",
                [session_key],
            )
            .map_err(sql_error)?;
    } else {
        transaction
            .execute(
                "INSERT INTO session_annotation_additional(session_key, content) VALUES (?1, ?2)
                 ON CONFLICT(session_key) DO UPDATE SET content = excluded.content",
                params![session_key, additional],
            )
            .map_err(sql_error)?;
    }
    Ok(())
}

pub(crate) fn put_opening_message(
    path: &Path,
    session_key: &str,
    message: Option<&OpeningMessage>,
) -> Result<(), String> {
    let connection = connection(path)?;
    if let Some(message) = message {
        let message_json = serde_json::to_string(message).map_err(|error| error.to_string())?;
        connection
            .execute(
                "INSERT INTO session_opening_messages(session_key, message_json) VALUES (?1, ?2)
                 ON CONFLICT(session_key) DO UPDATE SET message_json = excluded.message_json",
                params![session_key, message_json],
            )
            .map_err(sql_error)?;
    } else {
        connection
            .execute(
                "DELETE FROM session_opening_messages WHERE session_key = ?1",
                [session_key],
            )
            .map_err(sql_error)?;
    }
    Ok(())
}

/// Narrow Router metadata read: avoid loading annotations, queues and turn options.
pub(crate) fn opening_messages(path: &Path) -> Result<BTreeMap<String, OpeningMessage>, String> {
    let connection = connection(path)?;
    let mut query=connection.prepare("SELECT session_key,message_json FROM session_opening_messages ORDER BY session_key LIMIT 2049").map_err(sql_error)?;
    let rows = query
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(sql_error)?;
    let mut messages = BTreeMap::new();
    for row in rows {
        let (key, raw) = row.map_err(sql_error)?;
        messages.insert(
            key,
            serde_json::from_str(&raw)
                .map_err(|error| format!("Invalid opening message: {error}"))?,
        );
    }
    if messages.len() > 2048 {
        return Err("Router metadata exceeds 2,048 sessions".into());
    }
    Ok(messages)
}
#[cfg(test)]
pub(crate) fn opening_message(path: &Path, key: &str) -> Result<Option<OpeningMessage>, String> {
    opening_message_raw(path, key)?
        .map(|raw| {
            serde_json::from_str(&raw).map_err(|error| format!("Invalid opening message: {error}"))
        })
        .transpose()
}
pub(crate) fn opening_message_raw(path: &Path, key: &str) -> Result<Option<String>, String> {
    let connection = connection(path)?;
    let raw: Option<String> = connection
        .query_row(
            "SELECT message_json FROM session_opening_messages WHERE session_key=?1",
            [key],
            |row| row.get(0),
        )
        .optional()
        .map_err(sql_error)?;
    Ok(raw)
}
/// Compare-and-swap this row so a concurrent metadata writer is not overwritten.
pub(crate) fn replace_opening_message(
    path: &Path,
    key: &str,
    expected: Option<&str>,
    replacement: &str,
) -> Result<(), String> {
    let connection = connection(path)?;
    let changed=if let Some(expected)=expected{connection.execute("UPDATE session_opening_messages SET message_json=?3 WHERE session_key=?1 AND message_json=?2",params![key,expected,replacement])}else{connection.execute("INSERT OR IGNORE INTO session_opening_messages(session_key,message_json) VALUES (?1,?2)",params![key,replacement])}.map_err(sql_error)?;
    if changed != 1 {
        return Err("The opening message changed; reload before saving".into());
    }
    Ok(())
}

pub(crate) fn put_turn_options(
    path: &Path,
    session_key: &str,
    model: &str,
    effort: &str,
    service_tier: &str,
) -> Result<(), String> {
    let connection = connection(path)?;
    if model.is_empty() && effort.is_empty() && service_tier.is_empty() {
        connection
            .execute(
                "DELETE FROM session_turn_options WHERE session_key = ?1",
                [session_key],
            )
            .map_err(sql_error)?;
    } else {
        connection
            .execute(
                "INSERT INTO session_turn_options(session_key, model, effort, service_tier) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(session_key) DO UPDATE SET model = excluded.model, effort = excluded.effort, service_tier = excluded.service_tier",
                params![session_key, model, effort, service_tier],
            )
            .map_err(sql_error)?;
    }
    Ok(())
}

pub(crate) fn replace_message_queue(
    path: &Path,
    session_key: &str,
    messages: &[QueuedMessage],
) -> Result<(), String> {
    let connection = connection(path)?;
    if messages.is_empty() {
        connection
            .execute(
                "DELETE FROM session_message_queues WHERE session_key = ?1",
                [session_key],
            )
            .map_err(sql_error)?;
    } else {
        let queue_json = serde_json::to_string(messages).map_err(|error| error.to_string())?;
        connection
            .execute(
                "INSERT INTO session_message_queues(session_key, queue_json) VALUES (?1, ?2)
                 ON CONFLICT(session_key) DO UPDATE SET queue_json = excluded.queue_json",
                params![session_key, queue_json],
            )
            .map_err(sql_error)?;
    }
    Ok(())
}
pub(crate) fn load_message_queue(
    path: &Path,
    session_key: &str,
) -> Result<Vec<QueuedMessage>, String> {
    let raw: Option<String> = connection(path)?
        .query_row(
            "SELECT queue_json FROM session_message_queues WHERE session_key = ?1",
            [session_key],
            |row| row.get(0),
        )
        .optional()
        .map_err(sql_error)?;
    raw.map(|raw| {
        serde_json::from_str(&raw).map_err(|error| format!("invalid message queue: {error}"))
    })
    .transpose()
    .map(Option::unwrap_or_default)
}

pub(crate) fn delete_session(path: &Path, session_key: &str) -> Result<(), String> {
    let mut connection = connection(path)?;
    let transaction = connection.transaction().map_err(sql_error)?;
    transaction
        .execute(
            "DELETE FROM session_annotation_drafts WHERE session_key = ?1",
            [session_key],
        )
        .map_err(sql_error)?;
    transaction
        .execute(
            "DELETE FROM session_annotation_additional WHERE session_key = ?1",
            [session_key],
        )
        .map_err(sql_error)?;
    transaction
        .execute(
            "DELETE FROM session_opening_messages WHERE session_key = ?1",
            [session_key],
        )
        .map_err(sql_error)?;
    transaction
        .execute(
            "DELETE FROM session_pins WHERE session_key = ?1",
            [session_key],
        )
        .map_err(sql_error)?;
    transaction
        .execute(
            "DELETE FROM session_turn_options WHERE session_key = ?1",
            [session_key],
        )
        .map_err(sql_error)?;
    transaction
        .execute(
            "DELETE FROM session_message_queues WHERE session_key = ?1",
            [session_key],
        )
        .map_err(sql_error)?;
    transaction.commit().map_err(sql_error)
}

fn set_pinned_at(
    path: &Path,
    session_key: &str,
    pinned: bool,
    pinned_at: i64,
) -> Result<Vec<String>, String> {
    let mut connection = connection(path)?;
    let transaction = connection.transaction().map_err(sql_error)?;
    let exists = transaction
        .query_row(
            "SELECT 1 FROM session_pins WHERE session_key = ?1",
            [session_key],
            |_| Ok(()),
        )
        .optional()
        .map_err(sql_error)?
        .is_some();
    if pinned && !exists {
        let count: usize = transaction
            .query_row("SELECT COUNT(*) FROM session_pins", [], |row| row.get(0))
            .map_err(sql_error)?;
        if count >= MAX_PINNED_SESSIONS {
            return Err(PIN_LIMIT_ERROR.to_string());
        }
        let newest_pinned_at: Option<i64> = transaction
            .query_row("SELECT MAX(pinned_at) FROM session_pins", [], |row| {
                row.get(0)
            })
            .map_err(sql_error)?;
        let effective_pinned_at = newest_pinned_at
            .map(|value| pinned_at.max(value.saturating_add(1)))
            .unwrap_or(pinned_at);
        transaction
            .execute(
                "INSERT INTO session_pins(session_key, pinned_at) VALUES (?1, ?2)",
                params![session_key, effective_pinned_at],
            )
            .map_err(sql_error)?;
    } else if !pinned && exists {
        transaction
            .execute(
                "DELETE FROM session_pins WHERE session_key = ?1",
                [session_key],
            )
            .map_err(sql_error)?;
    }
    transaction.commit().map_err(sql_error)?;
    load_pins_with_connection(&connection)
}

fn load_pins_with_connection(connection: &Connection) -> Result<Vec<String>, String> {
    let mut statement = connection
        .prepare("SELECT session_key FROM session_pins ORDER BY pinned_at ASC, session_key ASC")
        .map_err(sql_error)?;
    let pins = statement
        .query_map([], |row| row.get(0))
        .map_err(sql_error)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql_error)?;
    Ok(pins)
}

fn connection(path: &Path) -> Result<Connection, String> {
    open_with_schema(path, false)
}

pub(crate) fn initialize_managed(path: &Path, has_controller: bool) -> Result<(), String> {
    open_with_schema(path, has_controller).map(drop)
}

fn open_with_schema(path: &Path, prepare_router: bool) -> Result<Connection, String> {
    let parent = path
        .parent()
        .ok_or_else(|| "session state database path has no parent directory".to_string())?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let mut connection = Connection::open(path).map_err(sql_error)?;
    connection
        .busy_timeout(Duration::from_secs(3))
        .map_err(sql_error)?;
    // WAL mode must be selected outside the transaction. Commit the schema
    // and any legacy column migration together, without weakening durability.
    connection
        .execute_batch("PRAGMA journal_mode = WAL;")
        .map_err(sql_error)?;
    let mut schema = connection.transaction().map_err(sql_error)?;
    schema
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS session_annotation_drafts (
               session_key TEXT PRIMARY KEY,
               drafts_json TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS session_annotation_additional (
               session_key TEXT PRIMARY KEY,
               content TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS session_opening_messages (
               session_key TEXT PRIMARY KEY,
               message_json TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS session_pins (
               session_key TEXT PRIMARY KEY,
               pinned_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS session_turn_options (
               session_key TEXT PRIMARY KEY,
               model TEXT NOT NULL,
               effort TEXT NOT NULL,
               service_tier TEXT NOT NULL DEFAULT ''
             );
             CREATE TABLE IF NOT EXISTS session_message_queues (
               session_key TEXT PRIMARY KEY,
               queue_json TEXT NOT NULL
             );",
        )
        .map_err(sql_error)?;
    let has_service_tier = schema
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('session_turn_options') WHERE name = 'service_tier'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map_err(sql_error)?
        > 0;
    if !has_service_tier {
        schema
            .execute(
                "ALTER TABLE session_turn_options ADD COLUMN service_tier TEXT NOT NULL DEFAULT ''",
                [],
            )
            .map_err(sql_error)?;
    }
    // Configured controllers always request their first history page on
    // launch. Share one durable commit when both sets of tables are new.
    // Existing Router stores keep their own independent migration on access.
    if prepare_router
        && !schema
            .table_exists(None, "native_router_jobs")
            .map_err(sql_error)?
    {
        let router = schema.savepoint().map_err(sql_error)?;
        match crate::native_router::prepare_schema(&router) {
            Ok(()) => router.commit().map_err(sql_error)?,
            Err(error) => {
                router.finish().map_err(sql_error)?;
                eprintln!("Could not prepare Router storage at startup: {error}");
            }
        }
    }
    schema.commit().map_err(sql_error)?;
    Ok(connection)
}

fn sql_error(error: rusqlite::Error) -> String {
    error.to_string()
}

fn now_ms() -> Result<i64, String> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn database_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "codex-thread-studio-session-state-{name}-{}.sqlite3",
            Uuid::new_v4().simple()
        ))
    }

    fn draft(id: &str) -> AnnotationDraft {
        AnnotationDraft {
            id: id.to_string(),
            excerpt: "selected text".to_string(),
            created_at: "2026-08-31T00:00:00Z".to_string(),
            ..AnnotationDraft::default()
        }
    }

    fn opening(text: &str) -> OpeningMessage {
        OpeningMessage {
            text: text.to_string(),
            source: "history".to_string(),
            ..OpeningMessage::default()
        }
    }

    #[test]
    fn accepted_comment_cleanup_is_idempotent_and_preserves_newer_records() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.sqlite3");
        let original = vec![draft("a"), draft("b")];
        replace_annotations(&path, "codex:one", &original, "sent instructions").unwrap();
        let mut newer = original[1].clone();
        newer.note = "changed while sending".into();
        replace_annotations(
            &path,
            "codex:one",
            &[original[0].clone(), newer.clone(), draft("c")],
            "newer instructions",
        )
        .unwrap();
        let first =
            consume_annotations(&path, "codex:one", &original, "sent instructions").unwrap();
        assert_eq!(first.drafts, vec![newer.clone(), draft("c")]);
        assert_eq!(first.additional, "newer instructions");
        let retry =
            consume_annotations(&path, "codex:one", &original, "sent instructions").unwrap();
        assert_eq!(retry.revision, first.revision);
        let last = consume_annotations(
            &path,
            "codex:one",
            &[newer, draft("c")],
            "newer instructions",
        )
        .unwrap();
        assert!(last.drafts.is_empty());
        assert!(last.additional.is_empty());
    }

    #[test]
    fn comment_revisions_are_atomic_scoped_and_observe_legacy_writers() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.sqlite3");
        let empty = annotations(&path, "codex:one").unwrap();
        let mut record = draft("same-id");
        record.source = Some(crate::AnnotationSourceReference {
            provider: "future".into(),
            version: 7,
            anchor: serde_json::json!({"opaque":["中文",42]}),
        });
        let saved = replace_annotations_checked(
            &path,
            "codex:one",
            &[record.clone()],
            "overall",
            &empty.revision,
        )
        .unwrap()
        .unwrap();
        assert_ne!(empty.revision, saved.revision);
        assert!(
            replace_annotations_checked(&path, "codex:one", &[], "", &empty.revision)
                .unwrap()
                .is_none()
        );
        replace_annotations(&path, "codex:two", &[draft("unrelated")], "").unwrap();
        assert_eq!(
            annotations(&path, "codex:one").unwrap().revision,
            saved.revision
        );
        record.note = "newer browser edit".into();
        replace_annotations(&path, "codex:one", &[record.clone()], "changed").unwrap();
        assert!(
            replace_annotations_checked(&path, "codex:one", &[], "", &saved.revision)
                .unwrap()
                .is_none()
        );
        let reopened = annotations(&path, "codex:one").unwrap();
        assert_eq!(reopened.drafts[0], record);
        assert_eq!(reopened.additional, "changed");
        let cleared = replace_annotations_checked(&path, "codex:one", &[], "", &reopened.revision)
            .unwrap()
            .unwrap();
        assert!(cleared.drafts.is_empty());
        assert_eq!(cleared.revision, empty.revision);
    }

    #[test]
    fn reader_comment_ranges_survive_sqlite_reopen_without_unit_conversion() {
        let path = database_path("reader-ranges");
        initialize(&path).unwrap();
        let anchor = serde_json::json!({
            "filePath": "/work/book.md", "root": "/work",
            "readerReference": {
                "documentId": "original-pane", "revision": "a".repeat(64),
                "precision": "approximate", "quote": " \u{4e2d}\u{6587}\u{1f600} ",
                "location": {"kind": "line", "line": 2},
                "textRange": {"version": 1, "segments": [{
                    "scope": {"kind": "projection", "page": 0},
                    "startUtf16": 3, "endUtf16": 9, "textHash": "b".repeat(64)
                }]}
            }
        });
        let mut comment = draft("exact-comment");
        comment.source = Some(crate::AnnotationSourceReference {
            provider: "document".into(),
            version: 1,
            anchor: anchor.clone(),
        });
        replace_annotations(&path, "codex:reader", &[comment], "").unwrap();
        let reopened = load(&path).unwrap();
        assert_eq!(
            reopened.annotation_drafts["codex:reader"][0]
                .source
                .as_ref()
                .unwrap()
                .anchor,
            anchor
        );
        replace_annotations(&path, "codex:reader", &[], "").unwrap();
        assert!(!load(&path)
            .unwrap()
            .annotation_drafts
            .contains_key("codex:reader"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn stores_updates_and_deletes_session_state() {
        let path = database_path("crud");
        initialize(&path).unwrap();
        replace_annotations(&path, "codex:one", &[draft("a"), draft("b")], "overall").unwrap();
        put_opening_message(&path, "codex:one", Some(&opening("hello"))).unwrap();
        set_pinned_at(&path, "codex:one", true, 100).unwrap();
        put_turn_options(&path, "codex:one", "gpt-session", "high", "fast").unwrap();
        replace_message_queue(
            &path,
            "codex:one",
            &[QueuedMessage {
                id: "queued-1".to_string(),
                text: "later".to_string(),
                input: vec![],
                created_at: 123,
            }],
        )
        .unwrap();

        let state = load(&path).unwrap();
        assert_eq!(state.annotation_drafts["codex:one"].len(), 2);
        assert_eq!(state.annotation_additional["codex:one"], "overall");
        assert_eq!(state.opening_messages["codex:one"].text, "hello");
        assert_eq!(state.pinned_sessions, ["codex:one"]);
        assert_eq!(
            state.turn_options["codex:one"],
            SessionTurnOptions {
                model: "gpt-session".to_string(),
                effort: "high".to_string(),
                service_tier: "fast".to_string(),
            }
        );
        assert_eq!(state.message_queues["codex:one"][0].text, "later");

        replace_annotations(&path, "codex:one", &[], "").unwrap();
        put_opening_message(&path, "codex:one", None).unwrap();
        set_pinned_at(&path, "codex:one", false, 0).unwrap();
        put_turn_options(&path, "codex:one", "", "", "").unwrap();
        replace_message_queue(&path, "codex:one", &[]).unwrap();
        let state = load(&path).unwrap();
        assert!(state.annotation_drafts.is_empty());
        assert!(state.annotation_additional.is_empty());
        assert!(state.opening_messages.is_empty());
        assert!(state.pinned_sessions.is_empty());
        assert!(state.turn_options.is_empty());
        assert!(state.message_queues.is_empty());
        fs::remove_file(path).ok();
    }

    #[test]
    fn failed_schema_migration_rolls_back_new_tables_and_preserves_existing_data() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.sqlite3");
        let db = Connection::open(&path).unwrap();
        db.execute_batch(
            "CREATE TABLE preserved (value TEXT);
             INSERT INTO preserved VALUES ('existing');
             CREATE VIEW session_turn_options AS SELECT value FROM preserved;",
        )
        .unwrap();
        drop(db);

        // An incompatible view prevents ALTER TABLE at the end of setup.
        assert!(initialize(&path).is_err());
        let db = Connection::open(&path).unwrap();
        assert!(!db.table_exists(None, "session_message_queues").unwrap());
        assert_eq!(
            db.query_row("SELECT value FROM preserved", [], |row| row
                .get::<_, String>(0))
                .unwrap(),
            "existing"
        );
        db.execute_batch("DROP VIEW session_turn_options").unwrap();
        drop(db);
        initialize(&path).unwrap();
        assert!(load(&path).unwrap().message_queues.is_empty());
    }

    #[test]
    fn migrates_legacy_turn_options_with_default_service_tier() {
        let path = database_path("service-tier-migration");
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE session_turn_options (
                   session_key TEXT PRIMARY KEY,
                   model TEXT NOT NULL,
                   effort TEXT NOT NULL
                 );
                 INSERT INTO session_turn_options(session_key, model, effort)
                 VALUES ('codex:legacy', 'gpt-legacy', 'medium');",
            )
            .unwrap();
        drop(connection);

        initialize(&path).unwrap();
        let state = load(&path).unwrap();
        assert_eq!(state.turn_options["codex:legacy"].service_tier, "");
        put_turn_options(&path, "codex:legacy", "gpt-legacy", "medium", "fast").unwrap();
        assert_eq!(
            load(&path).unwrap().turn_options["codex:legacy"].service_tier,
            "fast"
        );
        fs::remove_file(path).ok();
    }

    #[test]
    fn delete_session_removes_all_state_for_only_that_session() {
        let path = database_path("delete");
        for key in ["codex:one", "opencode:two"] {
            replace_annotations(&path, key, &[draft(key)], key).unwrap();
            put_opening_message(&path, key, Some(&opening(key))).unwrap();
            set_pinned_at(&path, key, true, if key == "codex:one" { 1 } else { 2 }).unwrap();
            put_turn_options(&path, key, key, "medium", "default").unwrap();
            replace_message_queue(
                &path,
                key,
                &[QueuedMessage {
                    id: key.to_string(),
                    text: key.to_string(),
                    input: vec![],
                    created_at: 1,
                }],
            )
            .unwrap();
        }
        delete_session(&path, "codex:one").unwrap();

        let state = load(&path).unwrap();
        assert!(!state.annotation_drafts.contains_key("codex:one"));
        assert!(state.annotation_drafts.contains_key("opencode:two"));
        assert!(!state.opening_messages.contains_key("codex:one"));
        assert!(state.opening_messages.contains_key("opencode:two"));
        assert_eq!(state.pinned_sessions, ["opencode:two"]);
        assert!(!state.turn_options.contains_key("codex:one"));
        assert_eq!(state.turn_options["opencode:two"].model, "opencode:two");
        assert!(!state.message_queues.contains_key("codex:one"));
        assert_eq!(state.message_queues["opencode:two"][0].text, "opencode:two");
        fs::remove_file(path).ok();
    }

    #[test]
    fn pins_are_ordered_and_limited_to_ten_sessions() {
        let path = database_path("pins");
        for index in 0..MAX_PINNED_SESSIONS {
            set_pinned_at(&path, &format!("codex:{index}"), true, index as i64).unwrap();
        }
        let pins = load(&path).unwrap().pinned_sessions;
        assert_eq!(pins.first().map(String::as_str), Some("codex:0"));
        assert_eq!(pins.last().map(String::as_str), Some("codex:9"));
        assert_eq!(
            set_pinned_at(&path, "codex:overflow", true, 11).unwrap_err(),
            PIN_LIMIT_ERROR
        );
        set_pinned_at(&path, "codex:4", false, 0).unwrap();
        set_pinned_at(&path, "codex:replacement", true, 12).unwrap();
        assert_eq!(
            load(&path)
                .unwrap()
                .pinned_sessions
                .last()
                .map(String::as_str),
            Some("codex:replacement")
        );
        fs::remove_file(path).ok();
    }

    #[test]
    fn shares_the_studio_database_without_schema_conflicts() {
        let path = database_path("shared");
        crate::favorites::initialize(&path).unwrap();
        replace_annotations(&path, "codex:one", &[draft("shared")], "").unwrap();
        crate::favorites::initialize(&path).unwrap();

        let connection = Connection::open(&path).unwrap();
        let favorite_tables: usize = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'favorites'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(favorite_tables, 1);
        assert_eq!(load(&path).unwrap().annotation_drafts["codex:one"].len(), 1);
        fs::remove_file(path).ok();
    }
}
