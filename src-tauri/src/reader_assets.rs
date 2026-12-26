//! Stateless Studio policy adapter. Document authorization stays in the caller.
use axum::{http::header, routing::get, Router};
fn adapted_script(source: &'static str) -> axum::routing::MethodRouter {
    get(move || async move {
        (
            [
                (header::CONTENT_TYPE, "text/javascript"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            source,
        )
    })
}

pub fn assets() -> Router {
    Router::new()
        .route(
            "/comment-marks.mjs",
            adapted_script(include_str!(concat!(
                env!("OUT_DIR"),
                "/studio-comment-marks.mjs"
            ))),
        )
        .route(
            "/epub-reader.mjs",
            adapted_script(include_str!(concat!(
                env!("OUT_DIR"),
                "/studio-epub-reader.mjs"
            ))),
        )
        .fallback_service(marknoria::web::reader_assets())
}
#[cfg(test)]
#[path = "../build/epub_outline.rs"]
mod epub_outline;
#[cfg(test)]
#[path = "../build/comment_policy.rs"]
mod policy;
#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{to_bytes, Body},
        http::Request,
    };
    use tower::ServiceExt;
    #[test]
    fn policy_refuses_unreviewed_versions_or_assets() {
        let source = include_bytes!("../../crates/marknoria/web/comment-marks.mjs");
        assert_eq!(
            policy::derive(policy::REVISION, source).unwrap(),
            include_bytes!(concat!(env!("OUT_DIR"), "/studio-comment-marks.mjs"))
        );
        assert!(policy::derive("future-version", source).is_err());
        let mut changed = source.to_vec();
        changed.push(b'\n');
        assert!(policy::derive(policy::REVISION, &changed).is_err());
    }
    #[tokio::test]
    async fn only_reviewed_scripts_change_and_no_document_routes_are_added() {
        for path in [
            "/comment-marks.mjs",
            "/epub-reader.mjs",
            "/reader.mjs",
            "/host-client.mjs",
            "/api/source",
            "/api/open",
            "/comment-marks.mjs/extra",
        ] {
            let request = || Request::builder().uri(path).body(Body::empty()).unwrap();
            let original = marknoria::web::reader_assets()
                .oneshot(request())
                .await
                .unwrap();
            let response = assets().oneshot(request()).await.unwrap();
            assert_eq!(response.status(), original.status());
            let original = to_bytes(original.into_body(), 1024 * 1024).await.unwrap();
            let response = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
            if path == "/comment-marks.mjs" {
                assert_eq!(
                    response.as_ref(),
                    policy::derive(policy::REVISION, &original).unwrap()
                );
            } else if path == "/epub-reader.mjs" {
                assert_eq!(
                    response.as_ref(),
                    epub_outline::derive(std::str::from_utf8(&original).unwrap()).as_bytes()
                );
            } else {
                assert_eq!(response, original);
            }
        }
    }
}
