//! Component source parsing and git materialization.

use std::path::PathBuf;

use crate::error::CliError;

use super::fetch::{ResolvedSource, ResolvedSourceKind, TempDir};

fn trim_trailing_slash(s: &str) -> &str {
    s.trim_end_matches('/')
}

pub(crate) fn split_version_path(raw: &str) -> Result<(String, Option<String>), CliError> {
    let trimmed = trim_trailing_slash(raw);

    if let Some(prefix) = trimmed.strip_suffix("/dist") {
        return Ok((prefix.to_string(), None));
    }

    let path = PathBuf::from(trimmed);
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();

    if is_version_file_name(&file_name) {
        let base = path
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        return Ok((base, Some(file_name[1..].to_string())));
    }

    Ok((trimmed.to_string(), None))
}

fn is_version_file_name(file_name: &str) -> bool {
    file_name.starts_with('v')
        && file_name.len() > 1
        && file_name[1..]
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.')
}

/// A component source as specified by the user or a lockfile entry.
///
/// URLs, local paths, and git repositories are all represented here. A git
/// source is first parsed into this spec and then materialized into a
/// temporary directory by [`Source::resolve`].
pub(crate) enum Source {
    /// A plain HTTP(S) component registry URL.
    Url {
        /// Base URL with no version suffix.
        base: String,

        /// Optional version pinned via `/v<version>`.
        version: Option<String>,
    },

    /// A local directory containing a versioned component.
    Path {
        /// Base path with no version suffix.
        base: String,

        /// Optional version pinned via `/v<version>`.
        version: Option<String>,
    },

    /// A git repository URL plus optional path and ref.
    Git(crate::git::GitSource),
}

impl Source {
    pub(crate) fn parse(input: &str) -> Result<Self, CliError> {
        if crate::git::is_git_url(input) {
            let source = crate::git::parse_git_url(input)?;
            return Ok(Self::Git(source));
        }

        if crate::git::is_http_url(input) {
            let raw = trim_trailing_slash(input);
            let (base, version) = split_version_path(raw)?;
            return Ok(Self::Url { base, version });
        }

        let (base, version) = split_version_path(input)?;
        Ok(Self::Path { base, version })
    }

    /// Canonical form used for duplicate detection and lockfile storage.
    ///
    /// For git sources this does **not** include the resolved SHA; use
    /// [`Source::canonical_with_revision`] when the SHA is known.
    pub(crate) fn canonical(&self) -> String {
        match self {
            Self::Url { base, version } | Self::Path { base, version } => match version {
                Some(v) => format!("{base}/v{v}"),
                None => base.clone(),
            },
            Self::Git(git) => git.canonical(),
        }
    }

    /// Canonical form including the resolved SHA for git sources.
    pub(crate) fn canonical_with_revision(&self, sha: &str) -> String {
        match self {
            Self::Git(git) => git.canonical_with_revision(sha),
            _ => self.canonical(),
        }
    }

    /// Return the base URL or path, excluding any version suffix.
    pub(crate) fn base(&self) -> &str {
        match self {
            Self::Url { base, .. } | Self::Path { base, .. } => base,
            Self::Git(git) => &git.url,
        }
    }

    /// Materialize the source to a local tree.
    ///
    /// For git sources this clones the repository into a temporary directory
    /// and resolves the commit SHA. For URL and path sources this is a no-op
    /// conversion.
    pub(crate) fn resolve(&self) -> Result<ResolvedSource, CliError> {
        match self {
            Self::Url { base, version } => Ok(ResolvedSource {
                kind: ResolvedSourceKind::Url(base.clone()),
                version: version.clone(),
                repo_path: None,
                git_sha: None,
            }),
            Self::Path { base, version } => Ok(ResolvedSource {
                kind: ResolvedSourceKind::Path(PathBuf::from(base)),
                version: version.clone(),
                repo_path: None,
                git_sha: None,
            }),
            Self::Git(git) => {
                let temp_dir = TempDir::new()?;
                let ref_spec = match &git.ref_spec {
                    crate::git::GitRef::Default => {
                        let branch = crate::git::resolve_default_branch(&git.url)?;
                        crate::git::GitRef::Branch(branch)
                    }
                    other => other.clone(),
                };
                let sha = crate::git::clone_repo(&git.url, &ref_spec, temp_dir.path())?;

                if let Some(repo_path) = &git.repo_path {
                    let component_path = temp_dir.path().join(repo_path);

                    match component_path.is_dir() {
                        true => {}
                        false => {
                            return Err(CliError::message(format!(
                                "git path `{}` does not exist in repository `{}`",
                                component_path.display(),
                                git.url
                            )));
                        }
                    }
                }

                Ok(ResolvedSource {
                    kind: ResolvedSourceKind::TempPath(temp_dir),
                    version: None,
                    repo_path: git.repo_path.clone(),
                    git_sha: Some(sha),
                })
            }
        }
    }

    /// Return a new source with the git ref replaced.
    ///
    /// Has no effect on URL or path sources.
    pub(crate) fn with_git_ref(self, ref_spec: crate::git::GitRef) -> Self {
        match self {
            Self::Git(mut git) => {
                git.ref_spec = ref_spec;
                Self::Git(git)
            }
            other => other,
        }
    }
}
