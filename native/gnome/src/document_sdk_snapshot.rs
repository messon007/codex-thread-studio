//! Read-only input for path-based GTK consumers. Never grant the original
//! project path or expose gateway credentials to a reader worker.
use super::{handle, Message, Reply, Request};
use crate::gateway::{Api, GatewayLaunch};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::sync::oneshot;

pub struct Snapshot {
    file: tempfile::TempPath,
    _directory: tempfile::TempDir,
    pub revision: String,
    pub bytes: usize,
    pub windows: usize,
}

impl Snapshot {
    pub fn path(&self) -> &Path {
        &self.file
    }
}

type SnapshotResult = Result<Snapshot, String>;
struct RequestSlot {
    project: PathBuf,
    document: PathBuf,
    windows: Arc<AtomicUsize>,
    reply: oneshot::Sender<SnapshotResult>,
}

/// One owner per pane. Replacing the receiver revokes any pending result,
/// including a completed snapshot that GTK has not consumed yet.
pub struct SnapshotLoader {
    requests: async_channel::Sender<RequestSlot>,
    pending: Option<oneshot::Receiver<SnapshotResult>>,
    windows: Arc<AtomicUsize>,
}

impl SnapshotLoader {
    fn channel() -> (Self, async_channel::Receiver<RequestSlot>) {
        let (requests, receiver) = async_channel::bounded(1);
        (
            Self {
                requests,
                pending: None,
                windows: Arc::default(),
            },
            receiver,
        )
    }

    pub fn open(&mut self, project: &Path, document: &Path) -> Result<(), String> {
        self.cancel();
        let (reply, pending) = oneshot::channel();
        self.requests
            .force_send(RequestSlot {
                project: project.to_owned(),
                document: document.to_owned(),
                windows: Arc::clone(&self.windows),
                reply,
            })
            .map_err(|_| "Snapshot worker stopped")?;
        self.pending = Some(pending);
        Ok(())
    }

    pub fn cancel(&mut self) {
        self.pending = None;
        self.windows = Arc::default();
    }

    pub fn copied_windows(&self) -> usize {
        self.windows.load(Ordering::Relaxed)
    }

    pub async fn receive(&mut self) -> SnapshotResult {
        let result = self.pending.as_mut().ok_or("No pending snapshot")?.await;
        self.pending = None;
        result.map_err(|_| "Snapshot worker stopped")?
    }
}

async fn serve(api: &Api, requests: async_channel::Receiver<RequestSlot>) {
    while let Ok(mut request) = requests.recv().await {
        if request.reply.is_closed() {
            continue;
        }
        let result = capture(api, &mut request).await;
        let _ = request.reply.send(result);
    }
}

// Only the compatibility host starts its own private gateway. The desktop
// already owns one and can use the same worker with its API.
pub fn private_gateway(
    project: PathBuf,
    denied: Vec<PathBuf>,
) -> (
    SnapshotLoader,
    impl std::future::Future<Output = Result<(), String>>,
) {
    let (loader, requests) = SnapshotLoader::channel();
    (loader, run_private(project, denied, requests))
}

async fn run_private(
    project: PathBuf,
    denied: Vec<PathBuf>,
    requests: async_channel::Receiver<RequestSlot>,
) -> Result<(), String> {
    let mut launch = GatewayLaunch::spawn()?;
    let api = match launch.ready().await {
        Ok(api) => api,
        Err(error) => {
            launch.shutdown().await;
            return Err(error);
        }
    };
    let gateway = launch.finish(api);
    let result = async {
        for forbidden in denied {
            let (status, _) = gateway
                .api
                .json_status(
                    reqwest::Method::POST,
                    "/studio/native/markdown/open-readonly",
                    &serde_json::json!({"root":project, "path":forbidden}),
                )
                .await?;
            if status != reqwest::StatusCode::FORBIDDEN {
                return Err(format!("Expected a denied document, got {status}"));
            }
        }
        serve(&gateway.api, requests).await;
        Ok(())
    }
    .await;
    gateway.shutdown().await;
    result
}

async fn capture(api: &Api, slot: &mut RequestSlot) -> SnapshotResult {
    // Opening creates server state. Finish that request even after cancellation
    // so its reader ID is available to the common Close path below.
    let RequestSlot {
        project,
        document,
        windows: progress,
        reply,
    } = slot;
    let mut sessions = HashMap::new();
    let message = |request| Message {
        key: 1,
        generation: 1,
        serial: 1,
        request,
    };
    let path = |p: &Path| p.to_str().map(str::to_owned).ok_or("Expected UTF-8 path");
    let opened = handle(
        api,
        &mut sessions,
        &message(Request::Open {
            root: path(project)?,
            path: path(document)?,
            read_only: true,
        }),
    )
    .await?;
    let copy = async {
        if !matches!(
            opened,
            Reply::Open {
                read_only: true,
                ..
            }
        ) {
            return Err("Gateway did not confirm a read-only document".into());
        }
        let index = loop {
            match handle(api, &mut sessions, &message(Request::Index)).await? {
                Reply::Index(Some(index)) => break index,
                Reply::Index(None) => tokio::time::sleep(Duration::from_millis(40)).await,
                _ => return Err("Missing document index".into()),
            }
        };
        // Only Markdown is supported here. Use a fresh private file, outside
        // the project, with no sibling assets, sidecars or original filename.
        let directory = tempfile::Builder::new()
            .prefix("studio-snapshot-")
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir()
            .map_err(|e| e.to_string())?;
        let mut output = tempfile::Builder::new()
            .prefix("studio-reader-")
            .suffix(".md")
            .tempfile_in(directory.path())
            .map_err(|e| e.to_string())?;
        let mut digest = Sha256::new();
        let (mut bytes, mut windows) = (0, 0);
        while bytes < index.source_bytes {
            let request = message(Request::Source {
                line: 1,
                offset: Some(bytes),
                previous: false,
            });
            let Reply::Source(window) = handle(api, &mut sessions, &request).await? else {
                return Err("Missing source window".into());
            };
            output
                .write_all(window.text.as_bytes())
                .map_err(|e| e.to_string())?;
            digest.update(window.text.as_bytes());
            bytes = window.end;
            windows += 1;
            progress.store(windows, Ordering::Relaxed);
        }
        let revision = digest
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        if revision != index.revision {
            return Err("Document snapshot did not match its index".into());
        }
        let mut permissions = output
            .as_file()
            .metadata()
            .map_err(|e| e.to_string())?
            .permissions();
        permissions.set_readonly(true);
        output
            .as_file()
            .set_permissions(permissions)
            .map_err(|e| e.to_string())?;
        Ok(Snapshot {
            file: output.into_temp_path(),
            _directory: directory,
            revision: index.revision.clone(),
            bytes,
            windows,
        })
    };
    let result = tokio::select! {
        biased;
        _ = reply.closed() => Err("Document export cancelled".into()),
        result = tokio::time::timeout(Duration::from_secs(90), copy) =>
            result.unwrap_or_else(|_| Err("Document export timed out".into())),
    };
    handle(api, &mut sessions, &message(Request::Close)).await?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_http;
    use serde_json::json;
    use tokio::io::AsyncWriteExt;
    const PROJECT: &str = "/private";
    const DOCUMENT: &str = "/private/new.md";

    fn opened() -> serde_json::Value {
        json!({"readerId":"abc","readOnly":true,"root":PROJECT,"path":DOCUMENT})
    }

    #[tokio::test]
    async fn latest_request_replaces_queued_and_unclaimed_results() {
        let (mut loader, requests) = SnapshotLoader::channel();
        let open = |loader: &mut SnapshotLoader, name: &str| {
            loader.open(Path::new(PROJECT), Path::new(name)).unwrap();
        };
        open(&mut loader, "first.md");
        let running = requests.recv().await.unwrap();
        open(&mut loader, "second.md");
        assert!(running.reply.is_closed());
        open(&mut loader, "third.md");
        let next = requests.recv().await.unwrap();
        assert_eq!(next.document, Path::new("third.md"));
        assert!(requests.is_empty());
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().to_owned();
        let file = tempfile::NamedTempFile::new_in(&path)
            .unwrap()
            .into_temp_path();
        assert!(next
            .reply
            .send(Ok(Snapshot {
                file,
                _directory: directory,
                bytes: 0,
                windows: 0,
                revision: String::new()
            }))
            .is_ok());
        assert!(path.exists());
        open(&mut loader, "last.md");
        assert!(!path.exists());
        drop(loader);
        assert!(requests.recv().await.unwrap().reply.is_closed());
    }

    #[tokio::test]
    async fn cancelled_open_and_stalled_index_both_close_the_gateway_reader() {
        let exercise = async {
            for cancel_at_open in [true, false] {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                let api = Api::from_access_url(&format!(
                    "http://{}/#token=0123456789abcdef0123456789abcdef",
                    listener.local_addr().unwrap()
                ))
                .unwrap();
                let (mut loader, requests) = SnapshotLoader::channel();
                let task = tokio::spawn(async move { serve(&api, requests).await });
                loader
                    .open(Path::new(PROJECT), Path::new(DOCUMENT))
                    .unwrap();
                let (mut socket, _) = listener.accept().await.unwrap();
                assert!(test_http::receive(&mut socket)
                    .await
                    .starts_with("POST /studio/native/markdown/open-readonly "));
                if cancel_at_open {
                    loader.cancel();
                }
                let respond = |mut socket: tokio::net::TcpStream, body: String| async move {
                    let http = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());
                    socket.write_all(http.as_bytes()).await.unwrap();
                };
                respond(socket, opened().to_string()).await;
                if !cancel_at_open {
                    let (mut stalled, _) = listener.accept().await.unwrap();
                    assert!(test_http::receive(&mut stalled)
                        .await
                        .starts_with("GET /studio/native/markdown/abc/document "));
                    loader.cancel();
                    // Hold the index response until the worker has actually
                    // sent Close. A purely local UI cancellation would hang.
                    let (close, _) = listener.accept().await.unwrap();
                    socket = close;
                } else {
                    socket = listener.accept().await.unwrap().0;
                }
                let close = test_http::receive(&mut socket).await;
                assert!(close.starts_with("POST /studio/markdown/close "));
                assert!(close.ends_with(r#"{"id":"abc"}"#));
                respond(socket, json!({"closed":true}).to_string()).await;
                drop(loader);
                task.await.unwrap();
            }
        };
        tokio::time::timeout(Duration::from_secs(5), exercise)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn mismatched_digest_cannot_publish_a_snapshot() {
        let revision = "a".repeat(64);
        let (api, log) = test_http::server(vec![
            (200,opened()),
            (200,json!({"state":"ready","documentId":"version","index":{"name":"new.md",
                "revision":revision,"sourceBytes":4,"sourceLines":1,"pages":[],"tables":[],"toc":[]}})),
            (200,json!({"revision":revision,"result":{"line":1,"endLine":1,"start":0,"end":4,"text":"bad!"}})),
            (200,json!({"closed":true})),
        ]).await;
        let (mut loader, requests) = SnapshotLoader::channel();
        let task = tokio::spawn(async move { serve(&api, requests).await });
        loader
            .open(Path::new(PROJECT), Path::new(DOCUMENT))
            .unwrap();
        let result = tokio::time::timeout(Duration::from_secs(4), loader.receive())
            .await
            .unwrap();
        assert_eq!(
            result.err().unwrap(),
            "Document snapshot did not match its index"
        );
        drop(loader);
        task.await.unwrap();
        let log = log.await.unwrap();
        assert!(log[2].to_lowercase().contains("x-reader-document: version"));
        assert!(log[3].starts_with("POST /studio/markdown/close "));
    }
}
