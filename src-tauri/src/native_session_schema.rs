//! The managed child may announce its authenticated endpoint while SQLite
//! migrates. Only handlers sharing studio.sqlite3 need to wait for the schema.
use super::{gateway_error, Body, GatewayState, Next, Request, Response, State};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::OnceCell;

#[derive(Clone)]
pub(super) struct SessionSchema {
    path: Arc<PathBuf>,
    lock: Arc<Mutex<()>>,
    ready: Arc<OnceCell<()>>,
    has_controller: bool,
}

impl SessionSchema {
    pub(super) fn start(
        state: &GatewayState,
        router: Option<&super::ThreadRouterPreferences>,
    ) -> Self {
        let schema = Self {
            path: state.studio_path.clone(),
            lock: state.studio_lock.clone(),
            ready: Arc::default(),
            has_controller: router.is_some_and(|r| {
                r.thread_id.as_ref().is_some_and(|id| !id.is_empty())
                    || r.controllers.values().any(|id| !id.is_empty())
            }),
        };
        // Start even before the first pin request. The runtime drains blocking
        // tasks before the process releases the exclusive profile lock.
        let background = schema.clone();
        tokio::spawn(async move {
            if let Err(error) = background.ensure().await {
                eprintln!("Codex Thread Studio could not initialize session state: {error}");
            }
        });
        schema
    }

    async fn ensure(&self) -> Result<(), String> {
        // Cache only success. A transient lock or storage error can be
        // retried by a later request without restarting the application.
        self.ready
            .get_or_try_init(|| async {
                let path = self.path.clone();
                let has_controller = self.has_controller;
                let lock = self.lock.clone();
                tokio::task::spawn_blocking(move || {
                    let _guard = lock
                        .lock()
                        .map_err(|_| "Studio database lock is unavailable")?;
                    crate::session_state::initialize_managed(&path, has_controller)
                })
                .await
                .map_err(|_| "Session schema worker stopped")?
            })
            .await
            .copied()
    }
}

pub(super) async fn require_schema(
    State(schema): State<SessionSchema>,
    request: Request,
    next: Next,
) -> Response<Body> {
    match schema.ensure().await {
        Ok(()) => next.run(request).await,
        Err(error) => gateway_error(&format!("Failed to initialize session state: {error}")),
    }
}
