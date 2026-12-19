//! Git source string and ref helpers for component commands.

use crate::git;

pub(super) fn build_source_string(
    source: &str,
    path: Option<&str>,
    tag: Option<&str>,
    branch: Option<&str>,
    rev: Option<&str>,
) -> String {
    if !git::is_git_url(source) {
        return source.to_string();
    }

    let mut s = if source.starts_with("git+") {
        source.to_string()
    } else {
        format!("git+{source}")
    };

    let mut params = Vec::new();

    if let Some(path) = path {
        params.push(format!("path={}", git::url_encode(path)));
    }

    if let Some(tag) = tag {
        params.push(format!("tag={}", git::url_encode(tag)));
    } else if let Some(branch) = branch {
        params.push(format!("branch={}", git::url_encode(branch)));
    } else if let Some(rev) = rev {
        params.push(format!("rev={}", git::url_encode(rev)));
    }

    if !params.is_empty() {
        s.push('?');
        s.push_str(&params.join("&"));
    }

    s
}

pub(super) fn git_ref_from_args(
    tag: Option<&str>,
    branch: Option<&str>,
    rev: Option<&str>,
) -> Option<git::GitRef> {
    if let Some(tag) = tag {
        return Some(git::GitRef::Tag(tag.to_string()));
    }

    if let Some(branch) = branch {
        return Some(git::GitRef::Branch(branch.to_string()));
    }
    rev.map(|r| git::GitRef::Rev(r.to_string()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;

    #[test]
    fn build_source_string_handles_local_and_git_sources() {
        assert_eq!(
            build_source_string("./components/button", Some("p"), Some("t"), None, None),
            "./components/button"
        );
        assert_eq!(
            build_source_string("https://example.com/button", None, None, None, None),
            "https://example.com/button"
        );
        assert_eq!(
            build_source_string("git+https://example.com/ui.git", None, None, None, None),
            "git+https://example.com/ui.git"
        );
        assert_eq!(
            build_source_string("https://example.com/ui.git", None, None, None, None),
            "git+https://example.com/ui.git"
        );
        assert_eq!(
            build_source_string(
                "https://example.com/ui.git",
                Some("components/button"),
                Some("v1.0.0"),
                Some("main"),
                Some("abc")
            ),
            "git+https://example.com/ui.git?path=components/button&tag=v1.0.0"
        );
        assert_eq!(
            build_source_string(
                "git+https://example.com/ui.git",
                None,
                None,
                Some("feature branch"),
                Some("abc")
            ),
            "git+https://example.com/ui.git?branch=feature%20branch"
        );
        assert_eq!(
            build_source_string(
                "git+https://example.com/ui.git",
                Some("a b"),
                None,
                None,
                Some("abc")
            ),
            "git+https://example.com/ui.git?path=a%20b&rev=abc"
        );
    }

    #[test]
    fn git_ref_from_args_prefers_tag_then_branch_then_rev() {
        assert_eq!(
            git_ref_from_args(Some("v1"), Some("main"), Some("abc")),
            Some(git::GitRef::Tag("v1".to_string()))
        );
        assert_eq!(
            git_ref_from_args(None, Some("main"), Some("abc")),
            Some(git::GitRef::Branch("main".to_string()))
        );
        assert_eq!(
            git_ref_from_args(None, None, Some("abc")),
            Some(git::GitRef::Rev("abc".to_string()))
        );
        assert_eq!(git_ref_from_args(None, None, None), None);
    }
}
