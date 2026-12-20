//! Transaction for one locale. Keep the same storage and validation as Web Desktop.
use crate::preferences_document::{read, revision, write, Error};
use axum::{
    body::Body,
    extract::{rejection::JsonRejection, State},
    http::{Response, StatusCode},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use std::collections::BTreeMap;
type Templates = BTreeMap<String, String>;

pub(super) fn validate(values: &Templates) -> Result<(), String> {
    for (locale, template) in values {
        if !matches!(locale.as_str(), "zh-CN" | "en-US")
            || template.len() > 32 * 1024
            || !template.contains("{{annotations}}")
        {
            return Err("localized annotation templates are invalid".into());
        }
    }
    Ok(())
}

#[derive(Serialize)]
struct Snapshot {
    templates: Templates,
    revisions: BTreeMap<String, String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Patch {
    locale: String,
    expected_revision: String,
    template: String,
}

fn snapshot(raw: &Value) -> Result<Snapshot, Error> {
    let values = raw
        .get("annotationPromptTemplates")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let templates: Templates = serde_json::from_value(values).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            "Invalid comment templates".to_string(),
        )
    })?;
    validate(&templates).map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    let mut revisions = BTreeMap::new();
    for locale in ["en-US", "zh-CN"] {
        revisions.insert(
            locale.into(),
            revision(&json!([locale, templates.get(locale)]))?,
        );
    }
    Ok(Snapshot {
        templates,
        revisions,
    })
}
fn save(path: &std::path::Path, patch: Patch) -> Result<Snapshot, Error> {
    let mut raw = read(path)?;
    let previous = snapshot(&raw)?;
    let Some(current) = previous.revisions.get(&patch.locale) else {
        return Err((StatusCode::BAD_REQUEST, "Invalid template language".into()));
    };
    if current != &patch.expected_revision {
        return Err((
            StatusCode::CONFLICT,
            "The comment template changed in another client. Reload before saving.".into(),
        ));
    }
    raw["annotationPromptTemplates"][&patch.locale] = json!(patch.template);
    let updated = snapshot(&raw)?;
    write(path, &raw)?;
    Ok(updated)
}
async fn operation(state: crate::GatewayState, patch: Option<Patch>) -> Response<Body> {
    match tokio::task::spawn_blocking(move || {
        let _lock = state.preferences_lock.lock().map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Settings lock is unavailable".to_string(),
            )
        })?;
        match patch {
            Some(patch) => save(&state.preferences_path, patch),
            None => snapshot(&read(&state.preferences_path)?),
        }
    })
    .await
    {
        Ok(Ok(value)) => crate::json_response(StatusCode::OK, &value),
        Ok(Err((status, error))) => crate::json_error(status, &error),
        Err(_) => crate::json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Comment settings worker stopped",
        ),
    }
}
pub async fn get(State(state): State<crate::GatewayState>) -> Response<Body> {
    operation(state, None).await
}
pub async fn patch(
    State(state): State<crate::GatewayState>,
    body: Result<Json<Patch>, JsonRejection>,
) -> Response<Body> {
    match body {
        Ok(Json(patch)) => operation(state, Some(patch)).await,
        Err(_) => crate::json_error(StatusCode::BAD_REQUEST, "Invalid comment settings request"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_languages_and_concurrent_updates() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        let original = json!({"language":"system","unrelated":{"future":1}});
        write(&path, &original).unwrap();
        let base = snapshot(&original).unwrap();
        let patch = |locale: &str, template: &str| Patch {
            locale: locale.into(),
            template: template.into(),
            expected_revision: base.revisions[locale].clone(),
        };
        save(&path, patch("en-US", "Notes {{annotations}}")).unwrap();
        let saved = save(&path, patch("zh-CN", "检查 {{annotations}}")).unwrap();
        assert_eq!(saved.templates["en-US"], "Notes {{annotations}}");
        assert_eq!(saved.templates["zh-CN"], "检查 {{annotations}}");
        let raw = read(&path).unwrap();
        assert_eq!(raw["unrelated"], original["unrelated"]);
        assert_eq!(raw["language"], original["language"]);
        assert_eq!(
            save(&path, patch("en-US", "Overwrite {{annotations}}"))
                .err()
                .unwrap()
                .0,
            StatusCode::CONFLICT
        );
        assert_eq!(read(&path).unwrap(), raw);
    }
    #[test]
    fn invalid_patch_preserves_storage() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        let original = json!({"future":true});
        write(&path, &original).unwrap();
        let base = snapshot(&original).unwrap();
        for (locale, template) in [
            ("fr", "{{annotations}}".to_owned()),
            ("zh-CN", "{{additional}}".into()),
            (
                "zh-CN",
                format!("{{{{annotations}}}}{}", "字".repeat(11000)),
            ),
        ] {
            let patch = Patch {
                locale: locale.into(),
                expected_revision: base.revisions["zh-CN"].clone(),
                template,
            };
            assert_eq!(save(&path, patch).err().unwrap().0, StatusCode::BAD_REQUEST);
            assert_eq!(read(&path).unwrap(), original);
        }
    }
}
