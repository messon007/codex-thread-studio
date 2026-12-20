//! Read-only input for path-based GTK consumers. Never grant the original
//! project path or expose gateway credentials to a reader worker.
use super::{handle, Message, Reply, Request};
use crate::gateway::{Api, GatewayLaunch};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap, io::Write, os::unix::fs::PermissionsExt, path::Path, time::Duration,
};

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

// Only the compatibility host starts its own private gateway. The desktop
// already owns one and can use the same capture operation with its API.
pub async fn check_private_gateway(
    project: &Path,
    document: &Path,
    denied: &[&Path],
) -> Result<Snapshot, String> {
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
        capture(&gateway.api, project, document).await
    }
    .await;
    gateway.shutdown().await;
    result
}

async fn capture(api: &Api, project: &Path, document: &Path) -> Result<Snapshot, String> {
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
    let result = tokio::time::timeout(Duration::from_secs(90), copy).await;
    handle(api, &mut sessions, &message(Request::Close)).await?;
    result.map_err(|_| "Document export timed out")?
}
