//! CSS processing: validation, design-token generation, asset URL
//! rewriting, and local-scope prefixing.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::Diagnostic;
use mrk::Renderable;

/// Validate one CSS file, returning a diagnostic on parse error.
pub fn validate_file(path: &Path, source: &str) -> Option<Diagnostic> {
    match mrk_css::css::parse_stylesheet_fallible(source) {
        Ok(_) => None,
        Err(message) => Some(Diagnostic::new(
            path,
            1,
            1,
            format!("CSS syntax error: {message}"),
        )),
    }
}

/// Collect CSS files to validate for a site.
///
/// Includes configured theme files and every component `.css` sibling
/// indexed by the asset manifest.
pub fn files_to_validate(
    theme: &[PathBuf],
    manifest: &crate::site::assets::AssetManifest,
) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = theme.to_vec();

    for logical in manifest.logical_urls().keys() {
        if logical.starts_with("/components/") && logical.ends_with(".css") {
            files.push(PathBuf::from(logical.trim_start_matches('/')));
        }
    }

    files.sort();
    files.dedup();
    files
}

/// Generate the `:root` stylesheet for the configured design tokens.
pub fn generate_tokens_css(tokens: &BTreeMap<String, String>) -> String {
    let mut lines: Vec<String> = vec![":root {".to_string()];
    for (key, value) in tokens {
        lines.push(format!("  --{key}: {value};"));
    }
    lines.push("}".to_string());
    lines.join("\n")
}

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

/// Prefix every top-level selector in `source` with `.scope_class` so the
/// stylesheet only matches elements inside a component root that carries the
/// scope class.
///
/// Rules nested inside other rules are left unchanged because CSS nesting
/// already resolves them against the scoped parent selector. At-rules that
/// contain rule lists (`@media`, `@supports`, `@container`, `@layer`) are
/// recursed into; `@keyframes`, `@font-face`, `@page`, `@import`, `@charset`,
/// and `@namespace` are emitted unchanged. `@scope` blocks are also left
/// untouched.
pub fn scope_css(source: &str, scope_class: &str) -> Result<String, String> {
    let sheet = mrk_css::css::parse_stylesheet_fallible(source)?;
    let mut items = sheet.items().to_vec();
    scope_items(&mut items, scope_class, false);
    Ok(mrk_css::css::StyleSheet::from_items(items).render())
}

fn scope_items(
    items: &mut [mrk_css::css::at_rules::RuleOrAtRule],
    scope_class: &str,
    inside_rule: bool,
) {
    for item in items {
        match item {
            mrk_css::css::at_rules::RuleOrAtRule::Rule(rule) => {
                scope_rule(rule, scope_class, inside_rule);
            }
            mrk_css::css::at_rules::RuleOrAtRule::AtRule(at_rule) => {
                scope_at_rule(at_rule, scope_class, inside_rule);
            }
        }
    }
}

fn scope_rule(rule: &mut mrk_css::css::rule::Rule, scope_class: &str, inside_rule: bool) {
    if !inside_rule {
        for selector in &mut rule.selectors {
            *selector = mrk_css::css::selector::Selector::Descendant(
                Box::new(mrk_css::css::selector::Selector::Class(Cow::Owned(
                    scope_class.to_string(),
                ))),
                Box::new(selector.clone()),
            );
        }
    }
    for nested in &mut rule.nested {
        match nested {
            mrk_css::css::rule::NestedBlock::Rule(rule) => scope_rule(rule, scope_class, true),
            mrk_css::css::rule::NestedBlock::AtRule(at_rule) => {
                scope_at_rule(at_rule, scope_class, true);
            }
        }
    }
}

fn scope_at_rule(
    at_rule: &mut mrk_css::css::at_rules::AtRule,
    scope_class: &str,
    inside_rule: bool,
) {
    use mrk_css::css::at_rules::AtRule;

    match at_rule {
        AtRule::Media { rules, .. }
        | AtRule::Supports { rules, .. }
        | AtRule::Container { rules, .. }
        | AtRule::Layer { rules, .. } => {
            if !inside_rule {
                scope_items(rules, scope_class, false);
            }
        }
        _ => {}
    }
}

fn find_url_case_insensitive(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    if bytes.len() < 4 {
        return None;
    }
    (0..bytes.len() - 3).find(|&j| {
        bytes[j].eq_ignore_ascii_case(&b'u')
            && bytes[j + 1].eq_ignore_ascii_case(&b'r')
            && bytes[j + 2].eq_ignore_ascii_case(&b'l')
            && bytes[j + 3] == b'('
    })
}

/// Parse the argument of a `url(` function and return the raw URL string
/// plus the number of bytes consumed from `s`, including the closing `)`.
fn parse_url_argument(s: &str) -> Option<(String, usize)> {
    let bytes = s.as_bytes();
    let mut i = 0;

    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= bytes.len() {
        return None;
    }

    let quote = if bytes[i] == b'\'' || bytes[i] == b'"' {
        let q = bytes[i];
        i += 1;
        Some(q)
    } else {
        None
    };

    let start = i;
    let url = if let Some(q) = quote {
        while i < bytes.len() && bytes[i] != q {
            if bytes[i] == b'\\' && i + 1 < bytes.len() {
                i += 2;
            } else {
                i += 1;
            }
        }
        if i >= bytes.len() {
            return None;
        }
        let url = s[start..i].to_string();
        i += 1; // closing quote
        url
    } else {
        while i < bytes.len() && bytes[i] != b')' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        s[start..i].to_string()
    };

    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= bytes.len() || bytes[i] != b')' {
        return None;
    }
    i += 1; // closing paren

    Some((url, i))
}

fn resolve_and_rewrite_url(
    url: &str,
    css_relative: &Path,
    manifest: &crate::site::assets::AssetManifest,
) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() || looks_like_absolute_url(trimmed) {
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

fn looks_like_absolute_url(url: &str) -> bool {
    url.starts_with("http://")
        || url.starts_with("https://")
        || url.starts_with("//")
        || url.starts_with("data:")
        || url.starts_with('#')
        || url.starts_with("mailto:")
        || url.starts_with("tel:")
}

fn normalize_relative_path(path: &Path) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest_with(urls: &[(&str, &str)]) -> crate::site::assets::AssetManifest {
        let urls = urls
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        crate::site::assets::AssetManifest::for_test(urls)
    }

    #[test]
    fn rewrites_absolute_static_url() {
        let manifest = manifest_with(&[("/static/img/logo.png", "/static/img/logo.a1b2.png")]);
        let out = rewrite_urls(
            ".hero { background: url('/static/img/logo.png'); }",
            Path::new("themes/acme.css"),
            &manifest,
        );
        assert!(out.contains("url(/static/img/logo.a1b2.png)"));
    }

    #[test]
    fn rewrites_relative_static_url() {
        let manifest = manifest_with(&[("/static/img/logo.png", "/static/img/logo.a1b2.png")]);
        let out = rewrite_urls(
            ".hero { background: url('../static/img/logo.png'); }",
            Path::new("themes/acme.css"),
            &manifest,
        );
        assert!(out.contains("url(/static/img/logo.a1b2.png)"));
    }

    #[test]
    fn rewrites_component_asset_url() {
        let manifest = manifest_with(&[(
            "/components/card/icon.svg",
            "/components/card/icon.a1b2.svg",
        )]);
        let out = rewrite_urls(
            ".icon { background: url('/components/card/icon.svg'); }",
            Path::new("components/card/card.css"),
            &manifest,
        );
        assert!(out.contains("url(/components/card/icon.a1b2.svg)"));
    }

    #[test]
    fn leaves_absolute_http_url_unchanged() {
        let manifest = manifest_with(&[]);
        let out = rewrite_urls(
            ".hero { background: url('https://example.com/x.png'); }",
            Path::new("themes/acme.css"),
            &manifest,
        );
        assert!(out.contains("url(https://example.com/x.png)"));
    }

    #[test]
    fn leaves_data_uri_unchanged() {
        let manifest = manifest_with(&[]);
        let out = rewrite_urls(
            ".icon { background: url(data:image/png;base64,abc); }",
            Path::new("themes/acme.css"),
            &manifest,
        );
        assert!(out.contains("url(data:image/png;base64,abc)"));
    }

    #[test]
    fn scope_css_prefixes_top_level_selectors() {
        let out = scope_css(".btn { color: red; }", "s-1").unwrap();
        assert!(out.contains(".s-1 .btn"));
    }

    #[test]
    fn scope_css_preserves_nested_rules() {
        let out = scope_css(".btn { &:hover { color: blue; } }", "s-1").unwrap();
        assert!(out.contains(".s-1 .btn"));
        assert!(!out.contains(".s-1 &:hover"));
    }

    #[test]
    fn scope_css_prefixes_media_query_rules() {
        let out = scope_css("@media screen { .btn { color: red; } }", "s-1").unwrap();
        assert!(out.contains(".s-1 .btn"));
    }

    #[test]
    fn scope_css_leaves_keyframes_untouched() {
        let out = scope_css("@keyframes fade { from { opacity: 0; } }", "s-1").unwrap();
        assert!(out.contains("@keyframes fade"));
        assert!(!out.contains(".s-1 @keyframes"));
    }

    #[test]
    fn rewrites_multiple_urls() {
        let manifest = manifest_with(&[
            ("/static/img/a.png", "/static/img/a.1.png"),
            ("/static/img/b.png", "/static/img/b.2.png"),
        ]);
        let out = rewrite_urls(
            "a { background: url('/static/img/a.png'); } b { background: url('/static/img/b.png'); }",
            Path::new("themes/acme.css"),
            &manifest,
        );
        assert!(out.contains("url(/static/img/a.1.png)"));
        assert!(out.contains("url(/static/img/b.2.png)"));
    }
}
