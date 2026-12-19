//! Tests for color, unit, numeric, and declaration rules.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::css_check::matchers::{
    contains_color_function_or_hex, contains_color_keyword, find_hex_color_literal,
    find_non_oklch_color_function, find_oklch_function,
};
use crate::css_check::report::Report;
use crate::css_check::rules::check_declarations;
use crate::css_check::source::CleanSource;
use crate::css_check::strip::strip_vars_and_strings;
use crate::css_check::units::{contains_raw_length_or_time, raw_numeric_literal_violations};

#[test]
fn hex_and_color_function_matchers_cover_edges() {
    assert_eq!(find_hex_color_literal("x #abc y"), Some(2));
    assert_eq!(find_hex_color_literal("#12345678"), Some(0));
    assert_eq!(find_hex_color_literal("#123456789"), None);
    assert_eq!(find_hex_color_literal("#12"), None);
    assert_eq!(find_hex_color_literal("#abcg"), None);
    assert_eq!(find_hex_color_literal("plain"), None);
    assert_eq!(find_non_oklch_color_function("RGB(1,2,3)"), Some(0));
    assert_eq!(find_non_oklch_color_function("x rgb(1,2,3)"), Some(2));
    assert_eq!(find_non_oklch_color_function("xrgb(1,2,3)"), None);
    assert_eq!(find_non_oklch_color_function("oklch(1 0 0)"), None);
    assert_eq!(find_non_oklch_color_function("rgbx("), None);
    assert_eq!(find_oklch_function("x OKLCH(1 0 0)"), Some(2));
    assert_eq!(find_oklch_function("none"), None);
    assert!(contains_color_function_or_hex("oklch(1 0 0)"));
    assert!(contains_color_function_or_hex("#fff"));
    assert!(!contains_color_function_or_hex("var(--x)"));
}

#[test]
fn raw_length_time_matcher_matrix() {
    let accepted = [
        "var(--x)",
        "calc(1 + 2)",
        "0",
        "1%",
        "1.5",
        "1.",
        "1sx",
        "x1px",
        "1dvh",
    ];
    for value in accepted {
        assert!(!contains_raw_length_or_time(value), "{value}");
    }
    let rejected = [
        "1px",
        "0.5rem",
        ".5em",
        "-2ms",
        "1s",
        "10vh",
        "2cm",
        "1in",
        "3pt",
        "1pc",
        "1vmin",
        "1vmax",
        "1ch",
        "1ex",
        "1vw",
        "2mm",
        "calc(1rem)",
        "1PX",
        "-1px",
    ];
    for value in rejected {
        assert!(contains_raw_length_or_time(value), "{value}");
    }
}

#[test]
fn stripping_vars_strings_and_color_keywords() {
    assert_eq!(strip_vars_and_strings("var(--a) \"red\" 'blue'"), "  ");
    assert_eq!(
        strip_vars_and_strings("var(unclosed red"),
        "var(unclosed red"
    );
    assert_eq!(strip_vars_and_strings("'unclosed red"), "'unclosed red");
    assert_eq!(strip_vars_and_strings("var(--a var(--b))"), ")");
    assert!(contains_color_keyword("red"));
    assert!(contains_color_keyword("CanvasText"));
    assert!(contains_color_keyword("--red"));
    assert!(!contains_color_keyword("red1"));
    assert!(!contains_color_keyword("myred"));
    assert!(!contains_color_keyword("solid"));
    assert!(!contains_color_keyword(""));
}

#[test]
fn raw_numeric_literals_matrix() {
    assert_eq!(
        raw_numeric_literal_violations("0 0% 90deg -0.0 .0"),
        Vec::<String>::new()
    );
    let violations = raw_numeric_literal_violations("1px 2 10% -3deg 4rem");
    assert_eq!(violations, vec!["1px", "2", "4rem"]);
    assert_eq!(raw_numeric_literal_violations("x2y"), vec!["2y"]);
    assert_eq!(raw_numeric_literal_violations("-"), Vec::<String>::new());
    assert_eq!(raw_numeric_literal_violations("1."), vec!["1."]);
    assert_eq!(raw_numeric_literal_violations(".5"), vec![".5"]);
    assert_eq!(raw_numeric_literal_violations("10PX5"), vec!["10PX", "5"]);
}

#[test]
fn declarations_report_all_rule_categories() {
    let mut report = Report::new();
    let source = "/* #fff */\na { color: #fff; width: 1px; border: 1px solid red; content: \"blue\"; font: 12px/1.5; }\n:root { --x: 1; }\n.ok { color: oklch(1 0 0); background: rgb(1,2,3); }\n@page { margin: 2cm; }";
    let clean = CleanSource::new(source);
    check_declarations(&clean, "a.css", true, false, &mut report);
    let messages: Vec<&str> = report
        .diagnostics
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    assert!(messages.contains(&"raw hex color literal found"));
    assert!(messages.contains(&"non-OKLCH color function found"));
    assert!(messages.contains(&"raw color literal in `color: #fff`"));
    assert!(messages.contains(&"raw length/time literal in `width: 1px`"));
    assert!(messages.contains(&"raw color keyword in `border: 1px solid red`"));
    assert!(messages.contains(&"raw numeric literal `1px` in `width: 1px`"));
    assert!(messages.contains(&"component CSS must not define tokens"));
}

#[test]
fn declarations_respect_token_file_allowance_and_page_lengths() {
    let mut report = Report::new();
    let source = "@page { margin: 2cm; }\n:root { --x: oklch(1 0 0); }";
    check_declarations(
        &CleanSource::new(source),
        "token.css",
        false,
        true,
        &mut report,
    );
    assert!(report.diagnostics.is_empty());

    let mut report = Report::new();
    check_declarations(
        &CleanSource::new(".x { color: oklch(1 0 0); }"),
        "other.css",
        false,
        false,
        &mut report,
    );
    assert_eq!(report.diagnostics.len(), 2);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.message == "raw OKLCH literal outside token definitions")
    );
}
