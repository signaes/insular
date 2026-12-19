//! Tests for gallery CSS extraction.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::css_check::gallery::extract_rust_raw_string;

#[test]
fn extract_raw_string_finds_named_constant_or_none() {
    let source = "const X: &str = r#\"\n.a {}\n\"#;\nconst Y: &str = r#\"\n.b {}\n\"#;";
    let (css, offset) = extract_rust_raw_string(source, "X").unwrap();
    assert_eq!(css, "\n.a {}\n");
    assert_eq!(&source[offset..offset + css.len()], css);
    assert!(extract_rust_raw_string(source, "Y").is_some());
    assert!(extract_rust_raw_string(source, "MISSING").is_none());
    assert!(extract_rust_raw_string("const X: &str = r#\"unclosed", "X").is_none());
}
