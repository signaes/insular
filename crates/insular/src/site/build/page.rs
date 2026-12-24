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
