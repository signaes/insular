//! Pure page URL and path helpers shared by the view engine and site build.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::{Slots, Template};

use crate::runtime::config::UrlStyle;

/// Return true when the template renders a complete HTML document.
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

/// Return true when `path` has the `.tsx` source extension.
pub(crate) fn is_tsx_source(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("tsx"))
}

/// Return the public URL path for a page source path.
pub(crate) fn url_for_page(page_path: &Path, url_style: UrlStyle) -> String {
    let relative = strip_page_source_prefix(page_path);
    let relative_str = posix_path(&relative).trim_start_matches('/').to_string();
    let file_name = Path::new(&relative_str)
        .file_name()
        .and_then(|s| s.to_str());

    if is_not_found_page(&relative_str) {
        return "/404.html".to_string();
    }

    match url_style {
        UrlStyle::Pretty => {
            if is_index_page(file_name) {
                format!("/{}", strip_index_name(&relative_str))
            } else if let Some(stem) = strip_html_or_tsx(&relative_str) {
                format!("/{stem}/")
            } else if let Some(stem) = doc_stem(&relative_str) {
                format!("/{stem}/")
            } else {
                format!("/{relative_str}/")
            }
        }
        UrlStyle::File => {
            if is_root_index(&relative_str) {
                "/".to_string()
            } else if relative_str.ends_with(".html") {
                format!("/{relative_str}")
            } else if let Some(stem) = strip_tsx(&relative_str) {
                format!("/{stem}.html")
            } else if let Some(stem) = doc_stem(&relative_str) {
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

/// Return the output file path for a page source path.
pub(crate) fn output_path_for_page(page_path: &Path, url_style: UrlStyle) -> PathBuf {
    let relative = strip_page_source_prefix(page_path);
    let relative_str = posix_path(&relative);
    let relative_str = relative_str.trim_start_matches('/');
    let file_name = Path::new(relative_str).file_name().and_then(|s| s.to_str());

    if is_not_found_page(relative_str) {
        return PathBuf::from("404.html");
    }

    match url_style {
        UrlStyle::Pretty => {
            if is_index_page(file_name) {
                PathBuf::from(relative_str).with_extension("html")
            } else if let Some(stem) = strip_html_or_tsx(relative_str) {
                PathBuf::from(stem).join("index.html")
            } else if let Some(stem) = doc_stem(relative_str) {
                PathBuf::from(stem).join("index.html")
            } else {
                PathBuf::from(relative_str).join("index.html")
            }
        }
        UrlStyle::File => {
            if is_root_index(relative_str) {
                PathBuf::from("index.html")
            } else if relative_str.ends_with(".html") {
                PathBuf::from(relative_str)
            } else if let Some(stem) = strip_tsx(relative_str) {
                PathBuf::from(stem).with_extension("html")
            } else if let Some(stem) = doc_stem(relative_str) {
                PathBuf::from(stem).with_extension("html")
            } else {
                PathBuf::from(relative_str)
            }
        }
    }
}

fn is_not_found_page(relative_str: &str) -> bool {
    relative_str == "404.html" || relative_str == "404.tsx"
}

fn is_index_page(file_name: Option<&str>) -> bool {
    matches!(file_name, Some("index.html" | "index.tsx"))
}

fn is_root_index(relative_str: &str) -> bool {
    matches!(relative_str, "index.html" | "index.tsx")
}

fn strip_index_name(relative_str: &str) -> &str {
    relative_str
        .strip_suffix("index.html")
        .or_else(|| relative_str.strip_suffix("index.tsx"))
        .unwrap_or("")
}

fn strip_html_or_tsx(relative_str: &str) -> Option<&str> {
    relative_str
        .strip_suffix(".html")
        .or_else(|| relative_str.strip_suffix(".tsx"))
}

fn strip_tsx(relative_str: &str) -> Option<&str> {
    relative_str.strip_suffix(".tsx")
}

fn doc_stem(relative_str: &str) -> Option<&str> {
    relative_str
        .strip_suffix(".md")
        .or_else(|| relative_str.strip_suffix(".mdx"))
}

/// Normalize a path to forward-slash-separated text.
pub(crate) fn posix_path(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}
