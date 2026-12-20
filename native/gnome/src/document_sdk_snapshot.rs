//! Read-only input for path-based GTK consumers. Never grant the original
//! project path or expose gateway credentials to a reader worker.
use crate::gateway::{Api, GatewayLaunch};
use sha2::{Digest, Sha256};
use std::{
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

#[derive(Debug)]
pub struct Snapshot {
    file: tempfile::TempPath,
    _directory: tempfile::TempDir,
    pub revision: String,
    pub bytes: usize,
    pub chunks: usize,
}

impl Snapshot {
    pub fn path(&self) -> &Path {
        &self.file
    }
}

type SnapshotResult = Result<Snapshot, String>;
#[derive(Debug)]
pub(crate) struct RequestSlot {
    project: PathBuf,
    document: PathBuf,
    progress: Arc<AtomicUsize>,
    reply: oneshot::Sender<SnapshotResult>,
}

/// One owner per pane. Replacing the receiver revokes any pending result,
/// including a completed snapshot that GTK has not consumed yet.
pub struct SnapshotLoader {
    requests: async_channel::Sender<RequestSlot>,
    pending: Option<oneshot::Receiver<SnapshotResult>>,
    progress: Arc<AtomicUsize>,
}

impl SnapshotLoader {
    fn channel() -> (Self, async_channel::Receiver<RequestSlot>) {
        let (requests, receiver) = async_channel::bounded(1);
        (
            Self {
                requests,
                pending: None,
                progress: Arc::default(),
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
                progress: Arc::clone(&self.progress),
                reply,
            })
            .map_err(|_| "Snapshot worker stopped")?;
        self.pending = Some(pending);
        Ok(())
    }

    pub fn cancel(&mut self) {
        self.pending = None;
        self.progress = Arc::default();
    }

    pub fn copied_bytes(&self) -> usize {
        self.progress.load(Ordering::Relaxed)
    }

    pub async fn receive(&mut self) -> SnapshotResult {
        let result = self.pending.as_mut().ok_or("No pending snapshot")?.await;
        self.pending = None;
        result.map_err(|_| "Snapshot worker stopped")?
    }
}

pub(crate) fn request(
    project: PathBuf,
    document: PathBuf,
) -> (RequestSlot, oneshot::Receiver<SnapshotResult>) {
    let (reply, pending) = oneshot::channel();
    (
        RequestSlot {
            project,
            document,
            progress: Arc::default(),
            reply,
        },
        pending,
    )
}

/// Use the same API watch as the document actor. Never replay a previous
/// project's request against a replacement managed gateway.
pub(crate) async fn export(
    mut slot: RequestSlot,
    mut control: tokio::sync::watch::Receiver<Option<Api>>,
) {
    if slot.reply.is_closed() {
        return;
    }
    let api = control.borrow().clone();
    let result = if let Some(api) = api {
        tokio::select! {
            biased;
            _ = control.changed() => Err("Gateway changed during document export".into()),
            result = capture(&api, &mut slot) => result,
        }
    } else {
        Err("Gateway disconnected".into())
    };
    let _ = slot.reply.send(result);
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
                    EXPORT,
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

const EXPORT: &str = "/studio/native/markdown/export";
const MAX_SOURCE: u64 = 128 * 1024 * 1024;

async fn capture(api: &Api, slot: &mut RequestSlot) -> SnapshotResult {
    // No server reader object to close. Dropping the HTTP body cancels the
    // bounded producer, including a pending revision scan.
    let copy = transfer(api, &slot.project, &slot.document, &slot.progress);
    tokio::select! {
        biased;
        _ = slot.reply.closed() => Err("Document export cancelled".into()),
        result = tokio::time::timeout(Duration::from_secs(90), copy) =>
            result.unwrap_or_else(|_| Err("Document export timed out".into())),
    }
}

async fn transfer(
    api: &Api,
    project: &Path,
    document: &Path,
    progress: &AtomicUsize,
) -> SnapshotResult {
    let body = serde_json::json!({
        "root":project.to_str().ok_or("Expected UTF-8 project path")?,
        "path":document.to_str().ok_or("Expected UTF-8 document path")?,
    });
    let mut response = api
        .request(reqwest::Method::POST, EXPORT, Some(&body), None)
        .await?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(format!("Markdown export failed: {}", response.status()));
    }
    if response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        != Some("application/octet-stream")
    {
        return Err("Unexpected Markdown export format".into());
    }
    let size = response
        .content_length()
        .filter(|&n| n <= MAX_SOURCE)
        .ok_or("Invalid Markdown export size")? as usize;
    let revision = response
        .headers()
        .get("x-studio-source-sha256")
        .and_then(|v| v.to_str().ok())
        .filter(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Missing document revision")?
        .to_owned();

    // Never create a file in the project or write the original filename.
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
    let mut bytes = 0;
    let mut chunks = 0;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Incomplete Markdown export")?
    {
        if chunk.len() > size - bytes {
            return Err("Markdown export exceeded its declared size".into());
        }
        output.write_all(&chunk).map_err(|e| e.to_string())?;
        digest.update(&chunk);
        bytes += chunk.len();
        chunks += 1;
        progress.store(bytes, Ordering::Relaxed);
    }
    let actual = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if bytes != size || revision != actual {
        return Err("Document snapshot did not match the gateway revision".into());
    }
    output
        .as_file()
        .set_permissions(std::fs::Permissions::from_mode(0o400))
        .map_err(|e| e.to_string())?;
    Ok(Snapshot {
        file: output.into_temp_path(),
        _directory: directory,
        revision,
        bytes,
        chunks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_http;
    use tokio::io::AsyncWriteExt;
    const PROJECT: &str = "/private";
    const DOCUMENT: &str = "/private/new.md";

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
                chunks: 0,
                revision: String::new()
            }))
            .is_ok());
        assert!(path.exists());
        open(&mut loader, "last.md");
        assert!(!path.exists());
        drop(loader);
        assert!(requests.recv().await.unwrap().reply.is_closed());
    }

    fn headers(len: u64, digest: &str) -> String {
        format!("HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {len}\r\nX-Studio-Source-Sha256: {digest}\r\nConnection: close\r\n\r\n")
    }

    async fn fixture() -> (
        SnapshotLoader,
        tokio::net::TcpListener,
        tokio::task::JoinHandle<()>,
    ) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = Api::from_access_url(&format!(
            "http://{}/#token=0123456789abcdef0123456789abcdef",
            listener.local_addr().unwrap()
        ))
        .unwrap();
        let (loader, requests) = SnapshotLoader::channel();
        (
            loader,
            listener,
            tokio::spawn(async move { serve(&api, requests).await }),
        )
    }
    async fn accept(listener: &tokio::net::TcpListener) -> tokio::net::TcpStream {
        let mut socket = listener.accept().await.unwrap().0;
        let request = test_http::receive(&mut socket).await;
        assert!(request.starts_with(&format!("POST {EXPORT} ")));
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: bearer 0123456789abcdef0123456789abcdef"));
        assert!(request.contains(DOCUMENT));
        socket
    }

    #[tokio::test]
    async fn managed_export_is_cancelled_when_the_gateway_changes() {
        tokio::time::timeout(Duration::from_secs(5), async {
            use tokio::io::AsyncReadExt;
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let api = Api::from_access_url(&format!(
                "http://{}/#token=0123456789abcdef0123456789abcdef",
                listener.local_addr().unwrap()
            ))
            .unwrap();
            let (sender, control) = tokio::sync::watch::channel(Some(api));
            let (slot, response) = request(PROJECT.into(), DOCUMENT.into());
            let task = tokio::spawn(export(slot, control.clone()));
            let mut socket = accept(&listener).await;
            sender.send_replace(None);
            assert!(response
                .await
                .unwrap()
                .unwrap_err()
                .contains("Gateway changed"));
            task.await.unwrap();
            assert_eq!(socket.read(&mut [0u8; 1]).await.unwrap(), 0);
            let (slot, response) = request(PROJECT.into(), DOCUMENT.into());
            export(slot, control).await;
            assert!(response
                .await
                .unwrap()
                .unwrap_err()
                .contains("disconnected"));
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn cancellation_drops_stalled_headers_and_partial_bodies_before_next_request() {
        tokio::time::timeout(Duration::from_secs(5), async {
            use tokio::io::AsyncReadExt;
            let (mut loader, listener, task) = fixture().await;
            for partial in [false, true] {
                loader
                    .open(Path::new(PROJECT), Path::new(DOCUMENT))
                    .unwrap();
                let mut socket = accept(&listener).await;
                if partial {
                    socket
                        .write_all(format!("{}part", headers(100, &"a".repeat(64))).as_bytes())
                        .await
                        .unwrap();
                    while loader.copied_bytes() < 4 {
                        tokio::task::yield_now().await;
                    }
                }
                loader.cancel();
                assert_eq!(socket.read(&mut [0u8; 1]).await.unwrap(), 0);
                assert_eq!(loader.copied_bytes(), 0);
            }
            drop(loader);
            task.await.unwrap();
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn only_a_bounded_complete_and_matching_export_is_published() {
        tokio::time::timeout(Duration::from_secs(5), async {
            let (mut loader, listener, task) = fixture().await;
            let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
            for invalid in [
                headers(MAX_SOURCE + 1, empty),
                headers(0, ""),
                headers(0, &"a".repeat(64)),
                format!("{}bad!", headers(4, empty)),
                format!("{}bad!", headers(8, empty)),
                headers(0, empty).replace("application/octet-stream", "text/html"),
            ] {
                loader
                    .open(Path::new(PROJECT), Path::new(DOCUMENT))
                    .unwrap();
                let mut socket = accept(&listener).await;
                socket.write_all(invalid.as_bytes()).await.unwrap();
                socket.shutdown().await.unwrap();
                assert!(loader.receive().await.is_err());
            }
            loader
                .open(Path::new(PROJECT), Path::new(DOCUMENT))
                .unwrap();
            accept(&listener)
                .await
                .write_all(headers(0, empty).as_bytes())
                .await
                .unwrap();
            let file = loader.receive().await.unwrap();
            assert_eq!(file.bytes, 0);
            let path = file.path().to_owned();
            assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o400);
            drop(file);
            assert!(!path.exists());
            drop(loader);
            task.await.unwrap();
        })
        .await
        .unwrap();
    }
}
