//! Tests for OKLCH parsing, contrast math, and contrast pair checks.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::css_check::contrast::{check_contrast, check_pair};
use crate::css_check::luminance::{contrast_ratio, oklch_to_linear_rgb, relative_luminance};
use crate::css_check::oklch::{Oklch, parse_oklch};
use crate::css_check::pairs::CONTRAST_PAIRS;
use crate::css_check::references::resolve_token;
use crate::css_check::report::Report;
use crate::css_check::tokens::parse_custom_properties;

fn white() -> Oklch {
    Oklch {
        lightness: 1.0,
        chroma: 0.0,
        hue: 0.0,
        alpha: 1.0,
    }
}

fn black() -> Oklch {
    Oklch {
        lightness: 0.0,
        chroma: 0.0,
        hue: 0.0,
        alpha: 1.0,
    }
}

#[test]
fn parse_oklch_matrix() {
    assert_eq!(
        parse_oklch("oklch(100% 0 0)"),
        Some(Oklch {
            lightness: 1.0,
            chroma: 0.0,
            hue: 0.0,
            alpha: 1.0
        })
    );
    assert_eq!(
        parse_oklch(" OKLCH( 50% 0.1 120deg / 50% ) "),
        Some(Oklch {
            lightness: 0.5,
            chroma: 0.1,
            hue: 120.0,
            alpha: 0.5
        })
    );
    assert_eq!(
        parse_oklch("oklch(0.5 0.1 120/0.25)"),
        Some(Oklch {
            lightness: 0.5,
            chroma: 0.1,
            hue: 120.0,
            alpha: 0.25
        })
    );
    for bad in [
        "red",
        "oklch()",
        "oklch(1 0)",
        "oklch(1 0 0 0)",
        "oklch(1 0 0 /)",
        "oklch(1 0 0 / % )",
        "oklch(1% 0 0%)",
        "oklch(1 0 0degdeg)",
        "oklch(1.2.3 0 0)",
        "oklch(. 0 0)",
        "oklch(1 0 0",
        "oklch(1 0 0)x",
    ] {
        assert_eq!(parse_oklch(bad), None, "{bad}");
    }
    assert_eq!(parse_oklch("oklch(.5 0 0)").unwrap().lightness, 0.5);
    assert_eq!(parse_oklch("oklch(1. 0 0)").unwrap().lightness, 1.0);
}

#[test]
fn contrast_math_known_values() {
    assert_eq!(contrast_ratio(&white(), &white()), 1.0);
    assert!((contrast_ratio(&white(), &black()) - 21.0).abs() < 1e-9);
    assert!(relative_luminance(&white()) > 0.99);
    assert!(relative_luminance(&black()).abs() < 1e-9);
    let rgb = oklch_to_linear_rgb(&Oklch {
        lightness: 0.5,
        chroma: 0.2,
        hue: 30.0,
        alpha: 1.0,
    });
    assert!(rgb.iter().all(|channel| (0.0..=1.0).contains(channel)));
}

#[test]
fn check_contrast_passes_full_matrix_and_reports_unknown_waiver() {
    let source = "--color-text: oklch(100% 0 0); --color-text-muted: oklch(100% 0 0); --color-primary-foreground: oklch(100% 0 0); --color-accent-foreground: oklch(100% 0 0); --color-danger-foreground: oklch(100% 0 0); --color-danger-text: oklch(100% 0 0); --color-disabled-foreground: oklch(100% 0 0); --color-border: oklch(100% 0 0); --color-danger-border: oklch(100% 0 0); --color-focus: oklch(100% 0 0); --color-bg: oklch(0% 0 0); --color-surface: oklch(0% 0 0); --color-surface-muted: oklch(0% 0 0); --color-surface-hover: oklch(0% 0 0); --color-primary: oklch(0% 0 0); --color-accent: oklch(0% 0 0); --color-danger: oklch(0% 0 0); --color-danger-surface: oklch(0% 0 0); --color-disabled-bg: oklch(0% 0 0);";
    let properties = parse_custom_properties(source);
    let mut report = Report::new();
    check_contrast(&mut report, "light", "theme.css", &properties, &[]);
    assert!(report.diagnostics.is_empty());
    assert_eq!(report.passes.len(), CONTRAST_PAIRS.len());
    assert!(report.passes[0].starts_with("light: body text on page 21.00:1"));

    let mut report = Report::new();
    check_contrast(
        &mut report,
        "light",
        "theme.css",
        &properties,
        &[("--x on --y", "unknown")],
    );
    assert_eq!(report.diagnostics.len(), 1);
    assert!(
        report.diagnostics[0]
            .message
            .contains("contrast waiver names unknown pair")
    );
}

#[test]
fn check_pair_covers_missing_waived_stale_and_resolution_failures() {
    let pair = &CONTRAST_PAIRS[0];
    let empty = parse_custom_properties("--color-bg: oklch(100% 0 0);");
    let mut report = Report::new();
    check_pair(&mut report, "light", "a.css", &empty, &[], pair);
    assert!(
        report.diagnostics[0]
            .message
            .contains("is missing --color-text")
    );
    assert_eq!(
        (report.diagnostics[0].line, report.diagnostics[0].column),
        (1, 1)
    );

    let mut report = Report::new();
    check_pair(
        &mut report,
        "light",
        "a.css",
        &empty,
        &[("--color-text on --color-bg", "no text")],
        pair,
    );
    assert_eq!(
        report.passes,
        vec!["light: waived body text on page (no text)"]
    );

    let both = parse_custom_properties("--color-text: oklch(100% 0 0); --color-bg: oklch(0% 0 0);");
    let mut report = Report::new();
    check_pair(
        &mut report,
        "light",
        "a.css",
        &both,
        &[("--color-text on --color-bg", "no text")],
        pair,
    );
    assert!(
        report.diagnostics[0]
            .message
            .contains("stale contrast waiver")
    );
    assert_eq!(
        (report.diagnostics[0].line, report.diagnostics[0].column),
        (1, 1)
    );

    let unresolved = parse_custom_properties("--color-text: var(--missing); --color-bg: red;");
    let mut report = Report::new();
    check_pair(&mut report, "light", "a.css", &unresolved, &[], pair);
    assert!(
        report.diagnostics[0]
            .message
            .contains("cannot resolve --color-text (undefined) or --color-bg (red) to OKLCH")
    );
    assert_eq!(
        (report.diagnostics[0].line, report.diagnostics[0].column),
        (1, 1)
    );

    let translucent =
        parse_custom_properties("--color-text: oklch(100% 0 0 / 50%); --color-bg: oklch(0% 0 0);");
    let mut report = Report::new();
    check_pair(&mut report, "light", "a.css", &translucent, &[], pair);
    assert!(report.diagnostics[0].message.contains("must be opaque"));

    let low = parse_custom_properties("--color-text: oklch(60% 0 0); --color-bg: oklch(100% 0 0);");
    let mut report = Report::new();
    check_pair(&mut report, "light", "a.css", &low, &[], pair);
    assert!(report.diagnostics[0].message.contains("needs 4.5:1"));
}

#[test]
fn resolve_token_follows_references_and_rejects_cycles() {
    let properties = parse_custom_properties(
        "--a: var(--b); --b: oklch(1 0 0); --loop: var(--loop); --chain: var(--missing);",
    );
    assert_eq!(
        resolve_token("--a", &properties).as_deref(),
        Some("oklch(1 0 0)")
    );
    assert_eq!(resolve_token("--loop", &properties), None);
    assert_eq!(resolve_token("--chain", &properties), None);
    assert_eq!(resolve_token("--missing", &properties), None);
}
