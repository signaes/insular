//! Tests for declaration, token, import, and reference parsing.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::css_check::declarations::parse_normal_declarations;
use crate::css_check::imports::{parse_import_at, parse_import_tail, parse_imports};
use crate::css_check::references::{find_var_references, var_reference_name};
use crate::css_check::source::CleanSource;
use crate::css_check::tokens::{
    CustomProperties, parse_custom_properties, parse_custom_properties_before,
};

#[test]
fn custom_properties_cover_last_write_order_and_lookup() {
    let source = ":root { --a: 1; --b: var(--a); --a: 2; --empty: ; }";
    let props = parse_custom_properties(source);
    assert_eq!(props.get("--a"), Some("2"));
    assert_eq!(props.get("--b"), Some("var(--a)"));
    assert_eq!(props.get("--empty"), Some(""));
    assert!(props.contains("--a"));
    assert!(!props.contains("--missing"));
    assert!(!props.is_empty());
    assert_eq!(props.iter().count(), 3);
    assert!(props.position("--a").is_some());
    assert!(props.position("--missing").is_none());
    assert!(CustomProperties::default().is_empty());
    let merged = props.merged_with(&parse_custom_properties("--a: 3; --c: 4;"));
    assert_eq!(merged.get("--a"), Some("3"));
    assert_eq!(merged.get("--c"), Some("4"));
}

#[test]
fn declarations_handle_boundaries_page_blocks_and_skips() {
    let source = "a { color: red; background: blue }\n@page { margin: 2cm; }\n@page INVALID";
    let declarations = parse_normal_declarations(source);
    let names: Vec<&str> = declarations
        .iter()
        .map(|declaration| declaration.property.as_str())
        .collect();
    assert_eq!(names, vec!["color", "background", "margin"]);
    assert_eq!(declarations[0].value, "red");
    assert_eq!(declarations[1].value, "blue");
    assert!(declarations[2].in_page);
    assert!(!declarations[0].in_page);
}

#[test]
fn declarations_cover_unclosed_blocks_and_malformed_inputs() {
    let source = "--x: 1; { --y: 2; color: ; bad: {; a: b; }";
    let props = parse_custom_properties(source);
    assert_eq!(props.get("--x"), Some("1"));
    assert_eq!(props.get("--y"), Some("2"));
    let declarations = parse_normal_declarations(source);
    assert!(
        declarations
            .iter()
            .any(|d| d.property == "a" && d.value == "b")
    );
    assert!(
        declarations
            .iter()
            .any(|d| d.property == "color" && d.value.is_empty())
    );
    let _ = parse_normal_declarations("@page { color: red; ");
    let _ = parse_normal_declarations("@pages {} @page { color: red; }");
    let _ = parse_normal_declarations("@page { a { b: c; } }");
    let _ = parse_custom_properties("@PAGE x {} @page { --z: 1; }");
    let _ = parse_custom_properties("--x: a } --y: b;");
    let _ = parse_custom_properties("a { --: no; --x: no-brace }");
    let _ = parse_custom_properties("--x: { bad; }");
    let _ = parse_custom_properties("--x: ;");
    let _ = parse_normal_declarations("a { : x; }");
    let _ = parse_normal_declarations("a { color red; }");
}

#[test]
fn custom_properties_before_limit_ignore_print_overrides() {
    let source = ":root { --a: 1; }\n@media print { :root { --a: 2; } }";
    let clean = CleanSource::new(source);
    let limit = source.find("@media print").unwrap();
    let props = parse_custom_properties_before(&clean, limit);
    assert_eq!(props.get("--a"), Some("1"));
    assert_eq!(props.get("--a"), Some("1"));
}

#[test]
fn imports_parse_url_quotes_and_malformed_variants() {
    let source = r#"
@import url("a.css");
@import 'b.css';
@import c.css;
@import url(d.css) ;
@import url(weird);
@import url();
@import "";
@import;
@import bad;
"#;
    let clean = CleanSource::new(source);
    let imports = parse_imports(&clean);
    let specs: Vec<&str> = imports
        .iter()
        .map(|import| import.specifier.as_str())
        .collect();
    assert_eq!(
        specs,
        vec!["a.css", "b.css", "c.css", "d.css", "weird", "url(", "bad"]
    );
    let _ = parse_import_at("@import url(x);", 0);
    assert!(parse_import_at("@import x", 0).is_none());
    assert!(parse_import_tail("x", 0, true).is_none());
}

#[test]
fn var_references_and_full_reference_matching() {
    let source = "a { color: var(--a); pad: var( --b ); x: var(); y: var(--c, 1); }";
    let clean = CleanSource::new(source);
    let refs = find_var_references(&clean);
    let names: Vec<&str> = refs
        .iter()
        .map(|reference| reference.name.as_str())
        .collect();
    assert_eq!(names, vec!["--a", "--b", "--c"]);
    assert_eq!(var_reference_name("var(--a)"), Some("--a"));
    assert_eq!(var_reference_name("var( --a-b1 )"), Some("--a-b1"));
    assert_eq!(var_reference_name("var(--a) "), None);
    assert_eq!(var_reference_name("var(--)"), None);
    assert_eq!(var_reference_name("var(--a"), None);
    assert_eq!(var_reference_name("other"), None);
    assert_eq!(var_reference_name("var(--a) x"), None);
    assert!(parse_imports(&CleanSource::new("@import")).is_empty());
}
