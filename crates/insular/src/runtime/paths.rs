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

/// Return the public URL path for a page source path.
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
            } else if let Some(stem) = doc_stem(&relative_str) {
                format!("/{stem}/")
            } else {
                format!("/{relative_str}/")
            }
        }
        UrlStyle::File => {
            if relative_str == "index.html" {
                "/".to_string()
            } else if relative_str.ends_with(".html") {
                format!("/{relative_str}")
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

    if relative_str == "404.html" {
        return PathBuf::from("404.html");
    }

    match url_style {
        UrlStyle::Pretty => {
            if file_name == Some("index.html") {
                PathBuf::from(relative_str)
            } else if let Some(stem) = relative_str.strip_suffix(".html") {
                PathBuf::from(stem).join("index.html")
            } else if let Some(stem) = doc_stem(relative_str) {
                PathBuf::from(stem).join("index.html")
            } else {
                PathBuf::from(relative_str).join("index.html")
            }
        }
        UrlStyle::File => {
            if relative_str == "index.html" {
                PathBuf::from("index.html")
            } else if relative_str.ends_with(".html") {
                PathBuf::from(relative_str)
            } else if let Some(stem) = doc_stem(relative_str) {
                PathBuf::from(stem).with_extension("html")
            } else {
                PathBuf::from(relative_str)
            }
        }
    }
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
