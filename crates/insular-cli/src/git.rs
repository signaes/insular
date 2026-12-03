//! Git support for `insular component add`/`clone`/`update`/`downgrade`.
//!
//! All git operations are delegated to the `git` executable on the user's
//! `PATH`. Authentication is handled by the user's existing git / SSH setup;
//! `insular` does not manage credentials or tokens.

use std::path::Path;
use std::process::Command;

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

/// Return `true` if the input looks like a git repository URL.
pub(crate) fn is_git_url(input: &str) -> bool {
    if input.starts_with("git+") {
        return true;
    }

    if input.starts_with("git@") {
        return input.contains(':') && input.ends_with(".git");
    }

    if input.starts_with("http://") || input.starts_with("https://") {
        return input.ends_with(".git");
    }

    false
}

/// Parse a git source string.
///
/// Accepts raw URLs like `git@host:repo.git` or `https://host/repo.git`, and
/// canonical strings like `git+<url>?path=...&ref=...#<sha>`.
pub(crate) fn parse_git_url(input: &str) -> Result<GitSource, String> {
    let trimmed = input.trim();
    let without_prefix = trimmed.strip_prefix("git+").unwrap_or(trimmed);
    let (without_fragment, _sha) = match without_prefix.split_once('#') {
        Some((base, sha)) => (base, Some(sha.to_string())),
        None => (without_prefix, None),
    };

    let (url_part, query) = match without_fragment.split_once('?') {
        Some((url, query)) => (url, Some(query)),
        None => (without_fragment, None),
    };

    let url = url_part.to_string();
    if url.is_empty() {
        return Err("git URL is empty".to_string());
    }

    let mut repo_path = None;
    let mut ref_spec = GitRef::Default;

    if let Some(query) = query {
        for param in query.split('&') {
            let (key, value) = match param.split_once('=') {
                Some((k, v)) => (k, url_decode(v)),
                None => (param, String::new()),
            };

            match key {
                "path" => repo_path = Some(value),
                "branch" => {
                    ref_spec = if value == "HEAD" {
                        GitRef::Default
                    } else {
                        GitRef::Branch(value)
                    };
                }
                "tag" => ref_spec = GitRef::Tag(value),
                "rev" => ref_spec = GitRef::Rev(value),
                _ => {}
            }
        }
    }

    Ok(GitSource {
        url,
        repo_path,
        ref_spec,
    })
}

/// Resolve the remote's default branch name.
pub(crate) fn resolve_default_branch(url: &str) -> Result<String, String> {
    let output = run_git(&["ls-remote", "--symref", url, "HEAD"], None)?;
    let first_line = output
        .lines()
        .next()
        .ok_or_else(|| "cannot resolve default branch: empty response from git".to_string())?;

    let stripped = first_line
        .strip_prefix("ref: ")
        .ok_or_else(|| format!("unexpected symref output: `{first_line}`"))?;

    let branch = stripped
        .strip_suffix("\tHEAD")
        .ok_or_else(|| format!("unexpected symref output: `{first_line}`"))?;

    let branch = branch
        .strip_prefix("refs/heads/")
        .unwrap_or(branch)
        .to_string();

    Ok(branch)
}

/// Clone a git repository into `dest` and check out `ref_spec`.
///
/// Returns the resolved commit SHA of the checked-out tree.
pub(crate) fn clone_repo(url: &str, ref_spec: &GitRef, dest: &Path) -> Result<String, String> {
    match ref_spec {
        GitRef::Default => clone_shallow(url, None, dest),
        GitRef::Branch(name) | GitRef::Tag(name) => clone_shallow(url, Some(name), dest),
        GitRef::Rev(sha) => clone_full_and_checkout(url, sha, dest),
    }
}

fn clone_shallow(url: &str, branch: Option<&str>, dest: &Path) -> Result<String, String> {
    let mut args = vec!["clone", "--depth", "1"];
    if let Some(branch) = branch {
        args.push("--branch");
        args.push(branch);
    }
    args.push(url);
    let dest_str = dest.to_string_lossy();
    args.push(&dest_str);

    run_git(&args, None)?;
    read_head_sha(dest)
}

fn clone_full_and_checkout(url: &str, rev: &str, dest: &Path) -> Result<String, String> {
    run_git(&["clone", url, &dest.to_string_lossy()], None)?;

    run_git(&["checkout", rev], Some(dest))?;
    read_head_sha(dest)
}

fn read_head_sha(dest: &Path) -> Result<String, String> {
    let output = run_git(&["rev-parse", "HEAD"], Some(dest))?;
    Ok(output.trim().to_string())
}

pub(crate) fn run_git(args: &[&str], cwd: Option<&Path>) -> Result<String, String> {
    let mut cmd = Command::new("git");
    if let Some(cwd) = cwd {
        cmd.current_dir(cwd);
    }
    cmd.args(args);

    let output = cmd
        .output()
        .map_err(|err| format!("failed to run `git {}`: {err}", args.join(" ")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git {} failed: {stderr}", args.join(" ")));
    }

    String::from_utf8(output.stdout)
        .map_err(|err| format!("git {} produced invalid UTF-8: {err}", args.join(" ")))
}

pub(crate) fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                out.push(byte as char);
            }
            _ => {
                out.push('%');
                out.push_str(&format!("{byte:02X}"));
            }
        }
    }
    out
}

fn url_decode(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();

    while let Some(c) = chars.next() {
        if c == '%' {
            let high = chars.next().and_then(|h| h.to_digit(16));
            let low = chars.next().and_then(|l| l.to_digit(16));
            if let (Some(high), Some(low)) = (high, low) {
                out.push(((high << 4) | low) as u8 as char);
            } else {
                out.push('%');
            }
        } else if c == '+' {
            out.push(' ');
        } else {
            out.push(c);
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_git_ssh_url() {
        assert!(is_git_url("git@github.com:acme/ui.git"));
    }

    #[test]
    fn detects_git_https_url() {
        assert!(is_git_url("https://github.com/acme/ui.git"));
    }

    #[test]
    fn detects_canonical_git_source() {
        assert!(is_git_url(
            "git+https://github.com/acme/ui.git?path=components/button&ref=main"
        ));
    }

    #[test]
    fn rejects_plain_https_component_url() {
        assert!(!is_git_url("https://example.com/components/button"));
    }

    #[test]
    fn rejects_plain_local_path() {
        assert!(!is_git_url("./components/button"));
    }

    #[test]
    fn parses_raw_ssh_url() {
        let source = parse_git_url("git@github.com:acme/ui.git").unwrap();
        assert_eq!(source.url, "git@github.com:acme/ui.git");
        assert!(source.repo_path.is_none());
        assert!(matches!(source.ref_spec, GitRef::Default));
    }

    #[test]
    fn parses_canonical_with_path_and_branch() {
        let source =
            parse_git_url("git+https://github.com/acme/ui.git?path=components/button&branch=main")
                .unwrap();
        assert_eq!(source.url, "https://github.com/acme/ui.git");
        assert_eq!(source.repo_path, Some("components/button".to_string()));
        assert_eq!(source.ref_spec, GitRef::Branch("main".to_string()));
    }

    #[test]
    fn parses_canonical_with_tag_and_sha_fragment() {
        let source = parse_git_url("git+https://github.com/acme/ui.git?tag=v1.0.0#abc123").unwrap();
        assert_eq!(source.url, "https://github.com/acme/ui.git");
        assert_eq!(source.ref_spec, GitRef::Tag("v1.0.0".to_string()));
    }

    #[test]
    fn parses_canonical_with_rev() {
        let source = parse_git_url("git+https://github.com/acme/ui.git?rev=abc123").unwrap();
        assert_eq!(source.url, "https://github.com/acme/ui.git");
        assert_eq!(source.ref_spec, GitRef::Rev("abc123".to_string()));
    }

    #[test]
    fn canonical_omits_default_ref() {
        let source = GitSource {
            url: "https://github.com/acme/ui.git".to_string(),
            repo_path: Some("components/button".to_string()),
            ref_spec: GitRef::Default,
        };
        assert_eq!(
            source.canonical(),
            "git+https://github.com/acme/ui.git?path=components/button"
        );
    }

    #[test]
    fn canonical_includes_non_default_ref() {
        let source = GitSource {
            url: "https://github.com/acme/ui.git".to_string(),
            repo_path: None,
            ref_spec: GitRef::Tag("v1.0.0".to_string()),
        };
        assert_eq!(
            source.canonical(),
            "git+https://github.com/acme/ui.git?tag=v1.0.0"
        );
    }

    #[test]
    fn canonical_with_revision_appends_sha_fragment() {
        let source = GitSource {
            url: "https://github.com/acme/ui.git".to_string(),
            repo_path: None,
            ref_spec: GitRef::Branch("main".to_string()),
        };
        assert_eq!(
            source.canonical_with_revision("abc123"),
            "git+https://github.com/acme/ui.git?branch=main#abc123"
        );
    }
}
