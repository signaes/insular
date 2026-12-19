//! Page URLs, output paths, and HTML helpers.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::{Slots, Template, Value};

use super::output::posix_path;
use crate::site::config::UrlStyle;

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

pub(crate) fn is_full_document(template: &Template) -> bool {
    for root in template.nodes(&BTreeMap::new(), &Slots::default()) {
        match root {
            mrk::Node::Raw(text) => {
                let lower = text.to_ascii_lowercase();

                if lower.starts_with("<!doctype") {
                    return true;
                }
            }
            mrk::Node::Element(el) if el.name == "html" => return true,
            _ => {}
        }
    }

    false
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

pub(crate) fn url_for_page(page_path: &Path, url_style: UrlStyle) -> String {
    let relative = strip_page_source_prefix(page_path);
    let relative_str = posix_path(&relative).trim_start_matches('/').to_string();
    let file_name = Path::new(&relative_str)
        .file_name()
        .and_then(|s| s.to_str());

    if relative_str == "404.html" {
        return "/404.html".to_string();
    }

    match url_style {
        UrlStyle::Pretty => {
            if file_name == Some("index.html") {
                format!("/{}", relative_str.strip_suffix("index.html").unwrap_or(""))
            } else if let Some(stem) = relative_str.strip_suffix(".html") {
                format!("/{stem}/")
            } else if let Some(stem) = relative_str.strip_suffix(".md") {
                format!("/{stem}/")
            } else {
                format!("/{relative_str}/")
            }
        }
        UrlStyle::File => {
            if relative_str == "index.html" {
                "/".to_string()
            } else if relative_str.ends_with(".md") {
                let stem = relative_str.strip_suffix(".md").unwrap_or(&relative_str);
                format!("/{stem}.html")
            } else {
                format!("/{relative_str}")
            }
        }
    }
}

fn strip_page_source_prefix(page_path: &Path) -> PathBuf {
    page_path
        .strip_prefix("pages")
        .or_else(|_| page_path.strip_prefix("content"))
        .unwrap_or(page_path)
        .to_path_buf()
}

pub(crate) fn output_path_for_page(page_path: &Path, url_style: UrlStyle) -> PathBuf {
    let relative = strip_page_source_prefix(page_path);
    let relative_str = posix_path(&relative);
    let relative_str = relative_str.trim_start_matches('/');
    let file_name = Path::new(relative_str).file_name().and_then(|s| s.to_str());

    if relative_str == "404.html" {
        return PathBuf::from("404.html");
    }

    match url_style {
        UrlStyle::Pretty => {
            if file_name == Some("index.html") {
                PathBuf::from(relative_str)
            } else if let Some(stem) = relative_str.strip_suffix(".html") {
                PathBuf::from(stem).join("index.html")
            } else if let Some(stem) = relative_str.strip_suffix(".md") {
                PathBuf::from(stem).join("index.html")
            } else {
                PathBuf::from(relative_str).join("index.html")
            }
        }
        UrlStyle::File => {
            if relative_str == "index.html" {
                PathBuf::from("index.html")
            } else if relative_str.ends_with(".md") {
                PathBuf::from(relative_str.strip_suffix(".md").unwrap_or(relative_str))
                    .with_extension("html")
            } else {
                PathBuf::from(relative_str)
            }
        }
    }
}
