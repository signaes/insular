//! Declaration rules: color literals, raw units, and numeric literals.

use super::declarations::parse_normal_declarations_clean;
use super::matchers::{
    contains_color_function_or_hex, contains_color_keyword, find_hex_color_literal,
    find_non_oklch_color_function, find_oklch_function,
};
use super::report::Report;
use super::source::CleanSource;
use super::strip::strip_vars_and_strings;
use super::tokens::parse_custom_properties_clean;
use super::units::{contains_raw_length_or_time, raw_numeric_literal_violations};

/// Check declaration rules for one stylesheet.
pub(super) fn check_declarations(
    clean: &CleanSource,
    path: &str,
    is_component: bool,
    allows_token_definitions: bool,
    report: &mut Report,
) {
    let text = clean.text();

    if let Some(index) = find_hex_color_literal(text) {
        report.fail_clean(path, clean, index, "raw hex color literal found");
    }

    if let Some(index) = find_non_oklch_color_function(text) {
        report.fail_clean(path, clean, index, "non-OKLCH color function found");
    }

    for declaration in parse_normal_declarations_clean(clean) {
        let property = &declaration.property;
        let value = &declaration.value;

        if contains_color_function_or_hex(value) {
            report.fail(
                path,
                declaration.line,
                declaration.column,
                format!("raw color literal in `{property}: {value}`"),
            );
        }

        if !declaration.in_page && contains_raw_length_or_time(value) {
            report.fail(
                path,
                declaration.line,
                declaration.column,
                format!("raw length/time literal in `{property}: {value}`"),
            );
        }

        let without_vars = strip_vars_and_strings(value);

        if contains_color_keyword(&without_vars) {
            report.fail(
                path,
                declaration.line,
                declaration.column,
                format!("raw color keyword in `{property}: {value}`"),
            );
        }

        if is_component {
            for literal in raw_numeric_literal_violations(&without_vars) {
                report.fail(
                    path,
                    declaration.line,
                    declaration.column,
                    format!("raw numeric literal `{literal}` in `{property}: {value}`"),
                );
            }
        }
    }

    if is_component {
        let properties = parse_custom_properties_clean(clean);

        if let Some(first) = properties.iter().next() {
            report.fail(
                path,
                first.line,
                first.column,
                "component CSS must not define tokens",
            );
        }
    }

    if !is_component
        && !allows_token_definitions
        && let Some(index) = find_oklch_function(text)
    {
        report.fail_clean(
            path,
            clean,
            index,
            "raw OKLCH literal outside token definitions",
        );
    }
}
