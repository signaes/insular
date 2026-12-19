//! Validation of the gallery's embedded `GALLERY_CSS` stylesheet.

use std::path::Path;

use crate::error::CliError;

use super::at_rules::{has_media_print_rule, has_page_rule, has_prefers_reduced_motion};
use super::references::find_var_references;
use super::report::Report;
use super::rules::check_declarations;
use super::source::CleanSource;
use super::tokens::parse_custom_properties_clean;
use super::walk::{read_text, relative_display};

const GALLERY_STYLES: &str = "crates/insular-cli/src/gallery/styles.rs";

/// Check the embedded gallery CSS extracted from its Rust source file.
pub(super) fn check_gallery_css(root: &Path, report: &mut Report) -> Result<(), CliError> {
    let styles_path = root.join(GALLERY_STYLES);
    let source = read_text(&styles_path)?;
    let rel = relative_display(root, &styles_path);
    let Some((css, body_offset)) = extract_rust_raw_string(&source, "GALLERY_CSS") else {
        report.fail(&rel, 1, 1, "could not extract GALLERY_CSS raw string");
        return Ok(());
    };
    let label = format!("{rel} (GALLERY_CSS)");
    let clean = CleanSource::with_base(css, &source, body_offset);

    check_declarations(&clean, &rel, false, true, report);

    let properties = parse_custom_properties_clean(&clean);

    if properties.is_empty() {
        report.fail(&rel, 1, 1, "no custom properties found");
        return Ok(());
    }

    for reference in find_var_references(&clean) {
        if !properties.contains(&reference.name) {
            report.fail(
                &rel,
                reference.line,
                reference.column,
                format!("undefined token reference {}", reference.name),
            );
        }
    }

    if !has_prefers_reduced_motion(clean.text()) {
        report.fail(&rel, 1, 1, "missing prefers-reduced-motion guard");
    }

    if !has_page_rule(clean.text()) {
        report.fail(&rel, 1, 1, "missing @page rule");
    }

    if !has_media_print_rule(clean.text()) {
        report.fail(&rel, 1, 1, "missing @media print rule");
    }

    report.pass(format!(
        "{label}: declarations, tokens, and print rules checked"
    ));
    Ok(())
}

pub(super) fn extract_rust_raw_string<'a>(source: &'a str, name: &str) -> Option<(&'a str, usize)> {
    let marker = format!("const {name}: &str = r#\"");
    let start = source.find(&marker)?;
    let body_start = start + marker.len();
    let end = source[body_start..].find("\"#;")? + body_start;
    Some((&source[body_start..end], body_start))
}
