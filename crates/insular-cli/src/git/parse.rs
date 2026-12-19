//! Parsing git source URLs and canonical source strings.

use crate::error::CliError;

use super::types::{GitRef, GitSource};
use super::url::url_decode;

/// Return `true` if the input looks like a git repository URL.
pub(crate) fn is_git_url(input: &str) -> bool {
    if input.starts_with("git+") {
        return true;
    }

    if input.starts_with("git@") {
        return is_scp_style_git_url(input);
    }

    if is_http_url(input) {
        return input.ends_with(".git");
    }

    false
}

/// Return `true` if the input starts with an HTTP(S) scheme.
pub(crate) fn is_http_url(input: &str) -> bool {
    input.starts_with("http://") || input.starts_with("https://")
}

fn is_scp_style_git_url(input: &str) -> bool {
    input.contains(':') && input.ends_with(".git")
}

/// Parse a git source string.
///
/// Accepts raw URLs like `git@host:repo.git` or `https://host/repo.git`, and
/// canonical strings like `git+<url>?path=...&ref=...#<sha>`.
pub(crate) fn parse_git_url(input: &str) -> Result<GitSource, CliError> {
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
        return Err(CliError::message("git URL is empty"));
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
                    ref_spec = match value.as_str() {
                        "HEAD" => GitRef::Default,
                        _ => GitRef::Branch(value),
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
