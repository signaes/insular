//! CSS processing: validation and design-token generation.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::Diagnostic;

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
