//! Git reference and source types.

use super::url::url_encode;

/// A git reference requested by the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GitRef {
    /// Use the remote's default branch (`HEAD`).
    Default,

    /// A branch name.
    Branch(String),

    /// A tag name.
    Tag(String),

    /// An explicit commit SHA.
    Rev(String),
}

impl GitRef {
    /// Return the query key used in the canonical source string.
    pub(crate) fn query_key(&self) -> &'static str {
        match self {
            Self::Default => "branch",
            Self::Branch(_) => "branch",
            Self::Tag(_) => "tag",
            Self::Rev(_) => "rev",
        }
    }

    /// Return the ref value without its type prefix.
    pub(crate) fn value(&self) -> Option<&str> {
        match self {
            Self::Default => None,
            Self::Branch(name) | Self::Tag(name) | Self::Rev(name) => Some(name),
        }
    }
}

/// A git-backed component source before it is resolved to a local tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GitSource {
    /// The repository URL (e.g. `https://github.com/acme/ui.git`).
    pub url: String,

    /// Optional path inside the repository that contains the component.
    pub repo_path: Option<String>,

    /// The requested git ref.
    pub ref_spec: GitRef,
}

impl GitSource {
    /// Build the canonical source string without a resolved SHA.
    pub(crate) fn canonical(&self) -> String {
        let mut s = format!("git+{}", self.url);
        let mut params = Vec::new();

        if let Some(path) = &self.repo_path {
            params.push(format!("path={}", url_encode(path)));
        }

        if let Some(value) = self.ref_spec.value() {
            params.push(format!(
                "{}={}",
                self.ref_spec.query_key(),
                url_encode(value)
            ));
        }

        if !params.is_empty() {
            s.push('?');
            s.push_str(&params.join("&"));
        }

        s
    }

    /// Build the canonical source string with a resolved SHA appended.
    pub(crate) fn canonical_with_revision(&self, sha: &str) -> String {
        format!("{}#{sha}", self.canonical())
    }
}
