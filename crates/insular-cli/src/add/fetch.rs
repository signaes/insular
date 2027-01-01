//! Resolved component sources: local trees, temporary git clones, and URLs.

use std::io::Read;
use std::path::{Path, PathBuf};

use crate::error::CliError;

/// Maximum number of bytes read from an HTTP response body.
pub(super) const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;

/// A source that has been resolved to a local filesystem tree or a live URL.
///
/// For git sources this holds the temporary clone directory and the metadata
/// needed to write the lockfile entry.
pub(crate) struct ResolvedSource {
    pub(super) kind: ResolvedSourceKind,
    pub(super) version: Option<String>,
    pub(super) repo_path: Option<String>,
    pub(super) git_sha: Option<String>,
}

pub(super) enum ResolvedSourceKind {
    Path(PathBuf),
    TempPath(TempDir),
    Url(String),
}

/// A temporary directory that removes itself on drop.
pub(super) struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub(super) fn new() -> Result<Self, CliError> {
        Self::new_in(&std::env::temp_dir())
    }

    pub(super) fn new_in(base: &Path) -> Result<Self, CliError> {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let path = base.join(format!("insular_git_{}_{}", std::process::id(), n));
        std::fs::create_dir_all(&path).map_err(|err| {
            CliError::io(
                format!("cannot create temporary directory `{}`", path.display()),
                err,
            )
        })?;
        Ok(Self { path })
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

impl ResolvedSource {
    pub(super) fn base_path(&self) -> Result<PathBuf, CliError> {
        match &self.kind {
            ResolvedSourceKind::Path(path) => Ok(path.clone()),
            ResolvedSourceKind::TempPath(temp) => Ok(temp.path().to_path_buf()),
            ResolvedSourceKind::Url(_) => Err(CliError::message("expected a local path")),
        }
    }

    fn component_path(&self) -> Result<PathBuf, CliError> {
        let mut path = self.base_path()?;

        if let Some(repo_path) = &self.repo_path {
            path.push(repo_path);
        }
        Ok(path)
    }

    pub(crate) fn fetch_file(&self, version: &str, file_name: &str) -> Result<Vec<u8>, CliError> {
        match &self.kind {
            ResolvedSourceKind::Url(base) => {
                let url = format!("{base}/v{version}/{file_name}");
                fetch_url(&url)
            }
            _ => {
                let path = self
                    .component_path()?
                    .join("dist")
                    .join(format!("v{version}"))
                    .join(file_name);
                std::fs::read(&path).map_err(|err| CliError::read(&path, err))
            }
        }
    }

    /// Fetch a root-level development file (`<name>.html`, `<name>.css`, …).
    /// Returns `Ok(None)` when the file is missing (404 for URLs, not-found for
    /// local paths) so callers can treat optional files as absent.
    pub(crate) fn fetch_root_file(&self, file_name: &str) -> Result<Option<Vec<u8>>, CliError> {
        match &self.kind {
            ResolvedSourceKind::Url(base) => {
                let url = format!("{base}/{file_name}");

                match ureq::get(&url).call() {
                    Ok(response) => Ok(Some(read_limited(
                        &url,
                        response.into_body().into_reader(),
                    )?)),
                    Err(ureq::Error::StatusCode(404)) => Ok(None),
                    Err(err) => Err(CliError::with_source(format!("cannot fetch `{url}`"), err)),
                }
            }
            _ => {
                let path = self.component_path()?.join(file_name);

                match std::fs::read(&path) {
                    Ok(bytes) => Ok(Some(bytes)),
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(err) => Err(CliError::read(&path, err)),
                }
            }
        }
    }

    pub(crate) fn root_manifest(&self) -> Result<String, CliError> {
        match &self.kind {
            ResolvedSourceKind::Url(base) => fetch_text(&format!("{base}/manifest.json")),
            _ => {
                let path = self.component_path()?.join("manifest.json");
                std::fs::read_to_string(&path).map_err(|err| CliError::read(&path, err))
            }
        }
    }

    pub(crate) fn version_manifest(&self, version: &str) -> Result<String, CliError> {
        match &self.kind {
            ResolvedSourceKind::Url(base) => {
                fetch_text(&format!("{base}/v{version}/manifest.json"))
            }
            _ => {
                let path = self
                    .component_path()?
                    .join("dist")
                    .join(format!("v{version}"))
                    .join("manifest.json");
                std::fs::read_to_string(&path).map_err(|err| CliError::read(&path, err))
            }
        }
    }

    /// Return the resolved git SHA if this source came from a git repository.
    pub(crate) fn git_sha(&self) -> Option<&str> {
        self.git_sha.as_deref()
    }
}

fn fetch_text(url: &str) -> Result<String, CliError> {
    let bytes = fetch_url(url)?;

    String::from_utf8(bytes).map_err(|err| {
        CliError::io(
            format!("cannot read response from `{url}`"),
            std::io::Error::new(std::io::ErrorKind::InvalidData, err),
        )
    })
}

fn fetch_url(url: &str) -> Result<Vec<u8>, CliError> {
    let response = ureq::get(url)
        .call()
        .map_err(|err| CliError::with_source(format!("cannot fetch `{url}`"), err))?;
    read_limited(url, response.into_body().into_reader())
}

fn read_limited(url: &str, reader: impl Read) -> Result<Vec<u8>, CliError> {
    let mut bytes = Vec::new();
    reader
        .take(MAX_RESPONSE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|err| CliError::io(format!("cannot read response from `{url}`"), err))?;

    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(CliError::message(format!(
            "response from `{url}` exceeds maximum size of {MAX_RESPONSE_BYTES} bytes"
        )));
    }

    Ok(bytes)
}
