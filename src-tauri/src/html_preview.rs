//! Serve only a reviewed HTML snapshot, never the workspace or the Studio origin.
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json, Router};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use super::{browser_runtime, GatewayState, ReviewFileRequest};

type Error = (StatusCode, String);

// Keep refresh available briefly, bounded even when tabs are never closed.
// Dropping a sender also stops its listener when the gateway shuts down.
#[derive(Default, Clone)]
pub(super) struct Previews(Arc<Mutex<VecDeque<oneshot::Sender<()>>>>);

pub(super) async fn open(
    State(state): State<GatewayState>,
    Extension(previews): Extension<Previews>,
    Json(request): Json<ReviewFileRequest>,
) -> Response<Body> {
    match prepare(&state, &previews, request).await {
        Ok(url) => Json(serde_json::json!({ "url": url })).into_response(),
        Err((status, message)) => super::json_error(status, &message),
    }
}

async fn prepare(
    state: &GatewayState,
    previews: &Previews,
    request: ReviewFileRequest,
) -> Result<String, Error> {
    // Match /studio/browser. The legacy enabled flag controlled the retired
    // external browser, and is still false in some existing profiles.
    if !state.embedded_browser {
        return Err((
            StatusCode::NOT_IMPLEMENTED,
            "Embedded browser unavailable".into(),
        ));
    }
    let prefs = super::load_preferences(&state.preferences_path)
        .map_err(|message| (StatusCode::INTERNAL_SERVER_ERROR, message))?
        .browser;
    let invalid_type = || {
        (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Expected an HTML file".into(),
        )
    };
    if super::review_language(Path::new(&request.path)) != "html" {
        return Err(invalid_type());
    }
    let file = read_file(state, request).await?;
    if file.language != "html" {
        return Err(invalid_type());
    }
    previews.serve(file.content, &prefs).await
}

async fn read_file(
    state: &GatewayState,
    request: ReviewFileRequest,
) -> Result<super::ReviewFileResponse, Error> {
    #[cfg(windows)]
    if state.codex.execution_environment() == "wsl" {
        return super::read_wsl_review_file(state, &request).await;
    }
    let shared = super::shared_document_directories(state)?;
    tokio::task::spawn_blocking(move || super::load_review_file_with_shared(&request, &shared))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
}

impl Previews {
    async fn serve(
        &self,
        content: String,
        prefs: &browser_runtime::BrowserPreferences,
    ) -> Result<String, Error> {
        let failure = |e: std::io::Error| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
        let listener = TcpListener::bind("127.0.0.1:0").await.map_err(failure)?;
        let host = listener.local_addr().map_err(failure)?.to_string();
        let path = format!("/{}/preview.html", uuid::Uuid::new_v4().simple());
        let url = format!("http://{host}{path}");
        browser_runtime::validate_browser_url(&url, prefs)
            .map_err(|error| (StatusCode::FORBIDDEN, error.to_string()))?;

        // Sandbox gives scripts an opaque origin. The snapshot needs no gateway
        // credentials, filesystem access, external scripts or network requests.
        let scripts = if prefs.preview_javascript {
            "allow-scripts; script-src 'unsafe-inline'"
        } else {
            ""
        };
        let policy = format!("sandbox {scripts}; default-src 'none'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'");
        let content = Bytes::from(content);
        let app = Router::new().route(
            &path,
            axum::routing::get(move |headers: HeaderMap| {
                let valid = headers
                    .get(header::HOST)
                    .is_some_and(|value| value == host.as_str());
                let body = content.clone();
                let policy = policy.clone();
                async move {
                    if !valid {
                        return StatusCode::NOT_FOUND.into_response();
                    }
                    (
                        [
                            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                            (header::CACHE_CONTROL, "no-store"),
                            (header::CONTENT_SECURITY_POLICY, &policy),
                            (header::REFERRER_POLICY, "no-referrer"),
                            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                        ],
                        body,
                    )
                        .into_response()
                }
            }),
        );
        let (stop, stopped) = oneshot::channel();
        let mut active = self.0.lock().unwrap();
        active.retain(|sender| !sender.is_closed());
        if active.len() >= 8 {
            active.pop_front();
        }
        active.push_back(stop);
        tokio::spawn(async move {
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(async move {
                    let _ = tokio::time::timeout(Duration::from_secs(900), stopped).await;
                })
                .await;
        });
        Ok(url)
    }
}
