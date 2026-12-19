//! Contrast checks for the light and dark token sets.

use super::luminance::contrast_ratio;
use super::oklch::parse_oklch;
use super::pairs::{CONTRAST_PAIRS, ContrastPair, pair_key};
use super::references::resolve_token;
use super::report::Report;
use super::tokens::CustomProperties;

/// Check every contrast pair for one theme token set.
pub(super) fn check_contrast(
    report: &mut Report,
    label: &str,
    path: &str,
    properties: &CustomProperties,
    waivers: &[(&'static str, &'static str)],
) {
    let pair_keys: Vec<String> = CONTRAST_PAIRS.iter().map(pair_key).collect();

    for (key, _) in waivers {
        if !pair_keys.iter().any(|known| known.as_str() == *key) {
            report.fail(
                path,
                1,
                1,
                format!("{label}: contrast waiver names unknown pair `{key}`"),
            );
        }
    }

    for pair in CONTRAST_PAIRS {
        check_pair(report, label, path, properties, waivers, pair);
    }
}

pub(super) fn check_pair(
    report: &mut Report,
    label: &str,
    path: &str,
    properties: &CustomProperties,
    waivers: &[(&'static str, &'static str)],
    pair: &ContrastPair,
) {
    let key = pair_key(pair);
    let has_foreground = properties.contains(pair.fg);
    let has_background = properties.contains(pair.bg);
    let waiver = waivers
        .iter()
        .find(|(waiver_key, _)| *waiver_key == key)
        .map(|(_, reason)| *reason);

    if !has_foreground || !has_background {
        handle_missing(
            report,
            label,
            path,
            pair,
            properties,
            waiver,
            has_foreground,
        );
        return;
    }

    if waiver.is_some() {
        let (line, column) = position_of(properties, pair.fg);
        report.fail(
            path,
            line,
            column,
            format!(
                "{label}: stale contrast waiver for {}; both tokens exist",
                pair.label
            ),
        );
        return;
    }

    evaluate_pair(report, label, path, properties, pair);
}

fn handle_missing(
    report: &mut Report,
    label: &str,
    path: &str,
    pair: &ContrastPair,
    properties: &CustomProperties,
    waiver: Option<&'static str>,
    has_foreground: bool,
) {
    if let Some(reason) = waiver {
        report.pass(format!("{label}: waived {} ({reason})", pair.label));
        return;
    }

    let mut missing = Vec::new();

    if !has_foreground {
        missing.push(pair.fg);
    }

    if !properties.contains(pair.bg) {
        missing.push(pair.bg);
    }

    report.fail(
        path,
        1,
        1,
        format!(
            "{label}: contrast pair {} is missing {} and has no waiver",
            pair.label,
            missing.join(", ")
        ),
    );
}

fn evaluate_pair(
    report: &mut Report,
    label: &str,
    path: &str,
    properties: &CustomProperties,
    pair: &ContrastPair,
) {
    let fg_value = resolve_token(pair.fg, properties);
    let bg_value = resolve_token(pair.bg, properties);
    let fg = fg_value.as_deref().and_then(parse_oklch);
    let bg = bg_value.as_deref().and_then(parse_oklch);
    let (Some(fg), Some(bg)) = (fg, bg) else {
        let (line, column) = position_of(properties, pair.fg);
        report.fail(
            path,
            line,
            column,
            format!(
                "{label}: cannot resolve {} ({}) or {} ({}) to OKLCH",
                pair.fg,
                fg_value.as_deref().unwrap_or("undefined"),
                pair.bg,
                bg_value.as_deref().unwrap_or("undefined")
            ),
        );
        return;
    };

    if fg.alpha != 1.0 || bg.alpha != 1.0 {
        let (line, column) = position_of(properties, pair.fg);
        report.fail(
            path,
            line,
            column,
            format!(
                "{label}: contrast pair {} on {} must be opaque",
                pair.fg, pair.bg
            ),
        );
        return;
    }

    let ratio = contrast_ratio(&fg, &bg);

    if ratio + 1e-9 < pair.min {
        let (line, column) = position_of(properties, pair.fg);
        report.fail(
            path,
            line,
            column,
            format!(
                "{label}: {} {} on {} is {ratio:.2}:1 (needs {}:1)",
                pair.label, pair.fg, pair.bg, pair.min
            ),
        );
        return;
    }

    report.pass(format!(
        "{label}: {} {ratio:.2}:1 (>= {}:1)",
        pair.label, pair.min
    ));
}

fn position_of(properties: &CustomProperties, name: &str) -> (usize, usize) {
    properties.position(name).unwrap_or((1, 1))
}
