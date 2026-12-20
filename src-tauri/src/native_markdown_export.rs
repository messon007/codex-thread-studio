//! Read-only source for a GTK reader that builds its own index. One private,
//! managed gateway only. No persistent reader ID, document cache or worker.
use super::*;
use axum::body::Bytes;
use sha2::{Digest, Sha256};
use std::{
    fs::{File, Metadata, OpenOptions},
    io::{self, Read, Seek},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::PathBuf,
};
use tokio::sync::{mpsc, oneshot};

const BLOCK: usize = 128 * 1024;
type Error = (StatusCode, String);
type Blocks = mpsc::Receiver<io::Result<Bytes>>;
fn conflict() -> Error {
    (
        StatusCode::CONFLICT,
        "Markdown changed during export".into(),
    )
}
fn invalid() -> Error {
    (
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        "Expected UTF-8 Markdown without NUL bytes".into(),
    )
}

struct Source {
    file: File,
    path: PathBuf,
    metadata: Metadata,
}

impl Source {
    fn open(request: &ReviewFileRequest, shared: &[PathBuf]) -> Result<Self, Error> {
        let (_, path, metadata, _) = resolve_review_path_with_shared(
            request,
            marknoria::MAX_SOURCE,
            "128 MiB Markdown",
            shared,
        )?;
        if review_language(&path) != "markdown"
            || review_language(std::path::Path::new(&request.path)) != "markdown"
        {
            return Err(invalid());
        }
        // Guard replacement between authorization and open, including a
        // directory symlink swap. Never block on a substituted FIFO.
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(&path)
            .map_err(|_| conflict())?;
        file.try_lock_shared().map_err(|_| conflict())?;
        let source = Self {
            file,
            path,
            metadata,
        };
        source.verify()?;
        Ok(source)
    }

    fn verify(&self) -> Result<(), Error> {
        let stamp = |m: &Metadata| {
            (
                m.is_file(),
                m.dev(),
                m.ino(),
                m.len(),
                m.mtime(),
                m.mtime_nsec(),
                m.ctime(),
                m.ctime_nsec(),
            )
        };
        let expected = stamp(&self.metadata);
        if stamp(&self.file.metadata().map_err(|_| conflict())?) != expected
            || stamp(&self.path.symlink_metadata().map_err(|_| conflict())?) != expected
            || self.path.canonicalize().map_err(|_| conflict())? != self.path
        {
            return Err(conflict());
        }
        Ok(())
    }

    // Validate the complete file before releasing bytes. A second pass on
    // the same handle streams it without writing another copy or line index.
    fn revision(&mut self, cancelled: impl Fn() -> bool) -> Result<String, Error> {
        let mut digest = Sha256::new();
        let mut buf = vec![0; BLOCK + 3];
        let mut carry = 0;
        let mut remaining = self.metadata.len() as usize;
        while remaining != 0 {
            if cancelled() {
                return Err(conflict());
            }
            let len = remaining.min(BLOCK);
            let end = carry + len;
            self.file
                .read_exact(&mut buf[carry..end])
                .map_err(|_| conflict())?;
            let chunk = &buf[carry..end];
            if chunk.contains(&0) {
                return Err(invalid());
            }
            digest.update(chunk);
            remaining -= len;
            carry = match std::str::from_utf8(&buf[..end]) {
                Ok(_) => 0,
                Err(e) if e.error_len().is_none() && remaining > 0 => {
                    buf.copy_within(e.valid_up_to()..end, 0);
                    end - e.valid_up_to()
                }
                Err(_) => return Err(invalid()),
            };
        }
        self.verify()?;
        self.file.rewind().map_err(|_| conflict())?;
        Ok(digest
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect())
    }

    fn send(mut self, tx: &mpsc::Sender<io::Result<Bytes>>) -> io::Result<()> {
        let mut remaining = self.metadata.len() as usize;
        while remaining > 0 && !tx.is_closed() {
            let mut buf = vec![0; remaining.min(BLOCK)];
            self.file.read_exact(&mut buf)?;
            remaining -= buf.len();
            if remaining == 0 {
                self.verify().map_err(|(_, e)| io::Error::other(e))?;
            }
            if tx.blocking_send(Ok(Bytes::from(buf))).is_err() {
                break;
            }
        }
        Ok(())
    }
}

pub(crate) async fn export(
    State(state): State<GatewayState>,
    Json(request): Json<ReviewFileRequest>,
) -> Response<Body> {
    let Ok(permit) = state.markdown_readers.exports.clone().try_acquire_owned() else {
        return json_error(
            StatusCode::TOO_MANY_REQUESTS,
            "A Markdown export is in progress",
        );
    };
    let (ready, started) = oneshot::channel();
    let (tx, rx) = mpsc::channel(2);
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let prepared: Result<_, Error> = (|| {
            let mut source = Source::open(&request, &shared_document_directories(&state)?)?;
            let revision = source.revision(|| ready.is_closed())?;
            Ok((source, revision))
        })();
        match prepared {
            Err(e) => {
                let _ = ready.send(Err(e));
            }
            Ok((source, revision)) => {
                if ready.send(Ok((source.metadata.len(), revision))).is_ok() {
                    if let Err(e) = source.send(&tx) {
                        let _ = tx.blocking_send(Err(e));
                    }
                }
            }
        }
    });
    let (len, revision) = match started.await {
        Ok(Ok(v)) => v,
        Ok(Err((code, message))) => return json_error(code, &message),
        Err(_) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, "Markdown export stopped"),
    };
    let stream = futures_util::stream::unfold(rx, |mut rx: Blocks| async move {
        rx.recv().await.map(|item| (item, rx))
    });
    Response::builder()
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::CONTENT_LENGTH, len)
        .header(header::CACHE_CONTROL, "no-store")
        .header("x-studio-source-sha256", revision)
        .body(Body::from_stream(stream))
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn request(root: &std::path::Path) -> ReviewFileRequest {
        ReviewFileRequest {
            root: root.to_str().unwrap().into(),
            path: "sample.md".into(),
        }
    }

    #[test]
    fn export_checks_utf8_across_blocks_and_validates_before_streaming() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("sample.md");
        let req = request(temp.path());
        for tail in ["中文\r\n", "😀\n", "é", ""] {
            let mut content = vec![b'b'; BLOCK - 1];
            content.extend_from_slice(tail.as_bytes());
            fs::write(&file, &content).unwrap();
            let mut opened = Source::open(&req, &[]).unwrap();
            let hash = opened.revision(|| false).unwrap();
            assert_eq!(
                hash,
                Sha256::digest(&content)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            );
            let (tx, mut rx) = mpsc::channel(2);
            opened.send(&tx).unwrap();
            drop(tx);
            let mut actual = Vec::new();
            while let Some(block) = rx.blocking_recv() {
                actual.extend(block.unwrap());
            }
            assert_eq!(actual, content);
        }
        for tail in [&b"\xf0\x9f"[..], b"\xff", b"\0", b"\xe4zz"] {
            let mut content = vec![b'x'; BLOCK - 1];
            content.extend_from_slice(tail);
            fs::write(&file, &content).unwrap();
            let mut opened = Source::open(&req, &[]).unwrap();
            assert_eq!(
                opened.revision(|| false).unwrap_err().0,
                StatusCode::UNSUPPORTED_MEDIA_TYPE
            );
        }
        File::create(&file)
            .unwrap()
            .set_len(marknoria::MAX_SOURCE + 1)
            .unwrap();
        assert_eq!(
            Source::open(&req, &[]).err().unwrap().0,
            StatusCode::PAYLOAD_TOO_LARGE
        );
    }

    #[test]
    fn export_rejects_replacement_locked_files_renamed_types_and_partial_data() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("sample.md");
        let req = request(temp.path());
        fs::write(&file, b"original").unwrap();
        let mut opened = Source::open(&req, &[]).unwrap();
        assert!(opened.revision(|| true).is_err());
        let mut opened = Source::open(&req, &[]).unwrap();
        opened.revision(|| false).unwrap();
        let other = temp.path().join("new.txt");
        fs::write(&other, b"replaced").unwrap();
        fs::rename(&other, &file).unwrap();
        let (tx, mut rx) = mpsc::channel(2);
        assert!(opened.send(&tx).is_err());
        assert!(rx.try_recv().is_err());
        let locked = File::open(&file).unwrap();
        locked.try_lock().unwrap();
        assert_eq!(
            Source::open(&req, &[]).err().unwrap().0,
            StatusCode::CONFLICT
        );
        drop(locked);
        fs::rename(&file, &other).unwrap();
        std::os::unix::fs::symlink(&other, &file).unwrap();
        assert_eq!(
            Source::open(&req, &[]).err().unwrap().0,
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        );
    }
}
