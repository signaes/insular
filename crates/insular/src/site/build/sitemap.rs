//! Sitemap and robots.txt generation.

use std::collections::BTreeSet;
use std::path::Path;

use insular_core::Value;

use super::page::page_url;
use super::sitemap_glob::matches_glob;
use super::{RenderTask, SiteError};
use crate::site::config::UrlStyle;

/// Generate `sitemap.xml` and `robots.txt` in the output directory.
///
/// If `site.url` is missing, generation is skipped and a warning is printed
/// to stderr.
pub(super) fn generate_sitemap_and_robots(
    out: &Path,
    site: &Value,
    tasks: &[RenderTask],
    url_style: UrlStyle,
) -> Result<(), SiteError> {
    let Some(Value::Str(base_url)) = site.get("url") else {
        eprintln!("warning: `site.url` is missing; skipping sitemap and robots");
        return Ok(());
    };

    let base_url = base_url.trim_end_matches('/');
    let exclude_patterns = sitemap_exclude_patterns(site);

    let mut urls: BTreeSet<String> = BTreeSet::new();

    for task in tasks {
        let relative_url = page_url(&task.logical_path, url_style, site);
        let match_url = relative_url.trim_end_matches('/');

        if is_excluded_url(match_url, &exclude_patterns) {
            continue;
        }
        urls.insert(format!("{base_url}{relative_url}"));
    }

    let mut sitemap = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );

    for url in &urls {
        sitemap.push_str("  <url>\n    <loc>");
        sitemap.push_str(&xml_escape(url));
        sitemap.push_str("</loc>\n  </url>\n");
    }
    sitemap.push_str("</urlset>\n");

    std::fs::write(out.join("sitemap.xml"), sitemap)
        .map_err(|err| SiteError::Io(format!("cannot write sitemap: {err}")))?;

    let mut robots = String::from("User-agent: *\n");

    for pattern in &exclude_patterns {
        if let Some(disallow) = disallow_for_robots(pattern) {
            robots.push_str(&format!("Disallow: {disallow}\n"));
        }
    }
    robots.push_str(&format!("Sitemap: {base_url}/sitemap.xml\n"));

    std::fs::write(out.join("robots.txt"), robots)
        .map_err(|err| SiteError::Io(format!("cannot write robots.txt: {err}")))?;

    Ok(())
}

/// Extract the `site.sitemap.exclude` glob patterns, if any.
fn sitemap_exclude_patterns(site: &Value) -> Vec<String> {
    let Some(Value::Map(map)) = site.get("sitemap") else {
        return Vec::new();
    };
    let Some(Value::List(list)) = map.get("exclude") else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|value| match value {
            Value::Str(pattern) => Some(pattern.to_string()),
            _ => None,
        })
        .collect()
}

fn is_excluded_url(url: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|pattern| matches_glob(url, pattern))
}

/// Convert an exclude glob into a conservative `robots.txt` disallow line.
fn disallow_for_robots(pattern: &str) -> Option<String> {
    let trimmed = pattern.trim_start_matches('/');
    let prefix = trimmed.split('*').next().unwrap_or(trimmed);
    let prefix = prefix.trim_end_matches('/');

    if prefix.is_empty() {
        None
    } else {
        Some(format!("/{prefix}/"))
    }
}

/// Escape text for XML character data.
fn xml_escape(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '&' => "&amp;".to_string(),
            '"' => "&quot;".to_string(),
            '\'' => "&apos;".to_string(),
            _ => ch.to_string(),
        })
        .collect()
}
