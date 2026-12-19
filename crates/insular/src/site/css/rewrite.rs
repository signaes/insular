use super::url_scan::{find_url_case_insensitive, parse_url_argument};
use super::*;

/// Rewrite relative static/component asset URLs inside CSS `url(...)`
/// values to their hashed output URLs.
///
/// `css_relative` is the path of the CSS file relative to the site root,
/// used to resolve relative URLs such as `url('../static/x.png')`.
/// Absolute URLs, data URIs, anchors, and unknown relative paths are left
/// unchanged.
pub fn rewrite_urls(
    source: &str,
    css_relative: &Path,
    manifest: &crate::site::assets::AssetManifest,
) -> String {
    let mut out = String::with_capacity(source.len());
    let mut i = 0;

    while i < source.len() {
        let tail = &source[i..];
        let Some(start) = find_url_case_insensitive(tail) else {
            out.push_str(tail);
            break;
        };

        let abs_start = i + start;
        out.push_str(&source[i..abs_start]);

        let after_url = abs_start + 4;
        let Some((url, consumed)) = parse_url_argument(&source[after_url..]) else {
            out.push_str("url(");
            i = after_url;
            continue;
        };

        let rewritten = resolve_and_rewrite_url(&url, css_relative, manifest);
        out.push_str("url(");

        if let Some(url) = rewritten {
            out.push_str(&url);
        } else {
            out.push_str(&url);
        }
        out.push(')');

        i = after_url + consumed;
    }

    out
}

fn resolve_and_rewrite_url(
    url: &str,
    css_relative: &Path,
    manifest: &crate::site::assets::AssetManifest,
) -> Option<String> {
    let trimmed = url.trim();

    if should_leave_url_unchanged(trimmed) {
        return None;
    }

    let resolved = if let Some(stripped) = trimmed.strip_prefix('/') {
        stripped.to_string()
    } else {
        let css_dir = css_relative.parent().unwrap_or_else(|| Path::new(""));
        normalize_relative_path(&css_dir.join(trimmed))
    };

    let normalized = resolved.replace('\\', "/");

    if let Some(rest) = normalized.strip_prefix("static/") {
        manifest.static_url(rest).map(|s| s.to_string())
    } else if let Some(rest) = normalized.strip_prefix("components/") {
        manifest.component_url(rest).map(|s| s.to_string())
    } else {
        None
    }
}

fn should_leave_url_unchanged(url: &str) -> bool {
    url.is_empty() || looks_like_absolute_url(url)
}

fn looks_like_absolute_url(url: &str) -> bool {
    url.starts_with("http://")
        || url.starts_with("https://")
        || url.starts_with("//")
        || url.starts_with("data:")
        || url.starts_with('#')
        || url.starts_with("mailto:")
        || url.starts_with("tel:")
}

pub(super) fn normalize_relative_path(path: &Path) -> String {
    let mut parts: Vec<&str> = Vec::new();

    for component in path.components() {
        match component {
            std::path::Component::Normal(part) => {
                if let Some(s) = part.to_str() {
                    parts.push(s);
                }
            }
            std::path::Component::ParentDir => {
                parts.pop();
            }
            _ => {}
        }
    }
    parts.join("/")
}
