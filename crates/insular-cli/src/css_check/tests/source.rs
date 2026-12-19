//! Tests for source cleaning and at-rule matchers.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::css_check::at_rules::*;
use crate::css_check::source::*;

#[test]
fn clean_source_strips_comments_and_maps_lines() {
    let source = "a {\n  /* note */\n  color: red;\n}\n";
    let clean = CleanSource::new(source);
    assert!(!clean.text().contains("note"));
    assert_eq!(clean.line_col(clean.text().find("color").unwrap()), (3, 3));
    assert_eq!(line_col("a\nbc", 100), (2, 3));
    assert_eq!(line_col("é\nx", 3), (2, 1));
}

#[test]
fn clean_source_keeps_unclosed_comment_and_non_ascii() {
    let clean = CleanSource::new("/* open é");
    assert_eq!(clean.text(), "/* open é");
    let clean = CleanSource::new("é { color: red; }");
    assert_eq!(clean.line_col(clean.text().find("color").unwrap()), (1, 5));
}

#[test]
fn clean_source_supports_embedded_base_offset() {
    let full = "const X: &str = r#\"\n.a { color: red; }\n\"#;";
    let start = full.find("\n.a").unwrap();
    let css = &full[start..full.find("\"#;").unwrap()];
    let clean = CleanSource::with_base(css, full, start);
    let offset = clean.text().find("color").unwrap();
    assert_eq!(clean.file_offset(offset), full.find("color").unwrap());
    assert_eq!(clean.line_col(offset), (2, 6));
}

#[test]
fn substring_and_byte_search_helpers() {
    assert_eq!(find_substring("abcabc", 1, "abc"), Some(3));
    assert_eq!(find_substring("abc", 9, "a"), None);
    assert_eq!(find_bytes(b"xx--yy", 0, b"--"), Some(2));
    assert_eq!(find_bytes(b"xx", 0, b"longer"), None);
    assert!(starts_with_ignore_ascii_case(b"OKLCH(", 0, "oklch("));
    assert!(!starts_with_ignore_ascii_case(b"ok", 0, "oklch("));
    assert!(is_ws(b'\n'));
    assert!(!is_ws(b'a'));
    assert_eq!(skip_ws(b" \t x", 0), 3);
    assert!(is_word_byte(b'_'));
    assert!(!is_word_byte(b'-'));
    assert_eq!(first_non_ws("  \n x"), 4);
    assert_eq!(first_non_ws("   "), 3);
}

#[test]
fn reduced_motion_and_print_rule_matchers() {
    assert!(has_prefers_reduced_motion(
        "@media (prefers-reduced-motion: reduce) {}"
    ));
    assert!(has_prefers_reduced_motion(
        "@media(prefers-reduced-motion: reduce ){}"
    ));
    assert!(!has_prefers_reduced_motion(
        "@media (prefers-reduced-motion : reduce) {}"
    ));
    assert!(!has_prefers_reduced_motion("@media screen {}"));
    assert!(!has_prefers_reduced_motion(
        "@media (prefers-reduced-motion: no-preference) {}"
    ));
    assert!(!has_prefers_reduced_motion(
        "@media (prefers-reduced-motion: reduce {}"
    ));
    assert!(!has_prefers_reduced_motion(
        "@media (prefers-reduced-motion: reduce) {}"
            .replace("prefers-reduced-motion:", "x")
            .as_str()
    ));
    assert!(!has_prefers_reduced_motion("nothing"));
    assert!(has_page_rule("@page { margin: 0; }"));
    assert!(has_page_rule("@page\n{"));
    assert!(has_page_rule("@page margin: 0; @page {"));
    assert!(!has_page_rule("@page margin: 0;"));
    assert!(has_media_print_rule("@media print\n{"));
    assert!(!has_media_print_rule("@media screen {"));
    assert_eq!(before_print_media("a{} @media print { b{} }"), "a{} ");
    assert_eq!(before_print_media("a{}"), "a{}");
}
