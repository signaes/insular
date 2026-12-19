//! Dark-theme token swap checks.

use std::path::Path;

use crate::error::CliError;

use super::at_rules::{before_print_media, has_media_print_rule};
use super::contrast::check_contrast;
use super::declarations::parse_normal_declarations_clean;
use super::projects::Project;
use super::references::var_reference_name;
use super::report::Report;
use super::source::CleanSource;
use super::tokens::{CustomProperties, parse_custom_properties_before};
use super::walk::read_text;

pub(super) fn check_dark_theme(
    root: &Path,
    project: &Project,
    dark_file: &str,
    token_properties: &CustomProperties,
    report: &mut Report,
) -> Result<(), CliError> {
    let dark_path = root.join(dark_file);
    let dark_source = read_text(&dark_path)?;
    let dark_clean = CleanSource::new(&dark_source);
    let limit = before_print_media(dark_clean.text()).len();

    if let Some(first) = parse_normal_declarations_clean(&dark_clean).first() {
        report.fail(
            dark_file,
            first.line,
            first.column,
            "dark theme must only swap custom properties",
        );
    }

    if let Some(index) = super::matchers::find_oklch_function(dark_clean.text()) {
        report.fail_clean(
            dark_file,
            &dark_clean,
            index,
            "dark theme must reference palette tokens, not OKLCH literals",
        );
    }

    let dark_properties = parse_custom_properties_before(&dark_clean, limit);

    for property in dark_properties.iter() {
        let is_reference = var_reference_name(&property.value).is_some();
        let allowed = property.name == "--color-scheme";

        if !is_reference && !allowed {
            report.fail(
                dark_file,
                property.line,
                property.column,
                format!(
                    "{} must be a token reference, got `{}`",
                    property.name, property.value
                ),
            );
        }
    }

    for property in dark_properties.iter() {
        if !token_properties.contains(&property.name) {
            report.fail(
                dark_file,
                property.line,
                property.column,
                format!("overrides undefined token {}", property.name),
            );
        }
    }

    for property in token_properties.iter() {
        let is_color = property.name.starts_with("--color-");

        if is_color && !dark_properties.contains(&property.name) {
            report.fail(
                dark_file,
                1,
                1,
                format!("missing dark override for {}", property.name),
            );
        }
    }

    if !has_media_print_rule(dark_clean.text()) {
        report.fail(
            dark_file,
            1,
            1,
            "dark theme must restore light tokens for print",
        );
    }

    let merged = token_properties.merged_with(&dark_properties);
    check_contrast(
        report,
        &format!("{} dark", project.name),
        dark_file,
        &merged,
        project.waivers,
    );
    Ok(())
}
