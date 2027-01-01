//! Page URLs, output paths, and HTML helpers.

use std::path::Path;

use insular_core::Value;

use crate::runtime::config::UrlStyle;
use crate::runtime::paths::url_for_page;

/// Inject pre-built theme `<link>` tags into a rendered page.
///
/// The tags are inserted before `</head>` if present, otherwise prepended to
/// the HTML.
pub(super) fn inject_theme_links(html: &str, theme_links: &str) -> String {
    let mut result = html.to_string();
    let head_lower = result.to_ascii_lowercase();

    if let Some(pos) = head_lower.find("</head>") {
        result.insert_str(pos, theme_links);
    } else {
        result.insert_str(0, theme_links);
    }
    result
}

/// Insert tags right after the `<head>` opening tag so author stylesheets
/// linked later in the head can override them by source order.
pub(super) fn inject_head_start(html: &str, snippet: &str) -> String {
    let lower = html.to_ascii_lowercase();

    if let Some(pos) = head_open_end(&lower) {
        let mut result = html.to_string();
        result.insert_str(pos, snippet);
        return result;
    }

    if let Some(pos) = lower.find("</head>") {
        let mut result = html.to_string();
        result.insert_str(pos, snippet);
        return result;
    }

    format!("{snippet}{html}")
}

fn head_open_end(lower: &str) -> Option<usize> {
    let mut search = 0;

    while let Some(relative) = lower[search..].find("<head") {
        let start = search + relative;
        let after = start + "<head".len();
        let boundary = lower
            .as_bytes()
            .get(after)
            .is_some_and(|byte| byte.is_ascii_whitespace() || *byte == b'>');

        if boundary && let Some(close) = lower[after..].find('>') {
            return Some(after + close + 1);
        }

        search = after;
    }

    None
}

pub(super) fn page_url(page_path: &Path, url_style: UrlStyle, site: &Value) -> String {
    let base_url = match site.get("base_url") {
        Some(Value::Str(url)) => url.trim_end_matches('/').to_string(),
        _ => String::new(),
    };

    let url_path = url_for_page(page_path, url_style);

    if base_url.is_empty() {
        url_path
    } else {
        format!("{base_url}{url_path}")
    }
}
