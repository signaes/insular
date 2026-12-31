//! Tests for component rendering, forwarding, stamps, and islands.

use std::collections::BTreeMap;

use crate::Value;
use crate::template::ast::AnalyzedSlots;

use super::super::render;
use super::{make_temp, write_file};

fn analyze_page(dir: &std::path::Path, page: &str) -> crate::template::ast::Template {
    write_file(dir, "page.html", page);
    crate::template::analyze::analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap()
}

#[test]
fn component_renders_imported_content() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article>{{ title }}</article>");
    let template = analyze_page(
        &dir,
        "<link rel=\"insular-import\" href=\"./card.html\"><card title=\"Hi\"></card>",
    );

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert_eq!(
        output,
        "<article data-insular-component=\"card\">Hi</article>"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn forwarded_class_merges_component_first() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article class=\"base\"></article>");
    let template = analyze_page(
        &dir,
        "<link rel=\"insular-import\" href=\"./card.html\"><card class=\"extra\"></card>",
    );

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert_eq!(
        output,
        "<article class=\"base extra\" data-insular-component=\"card\"></article>"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn forwarded_attributes_merge_styles_and_set_other_names() {
    let dir = make_temp();
    write_file(
        &dir,
        "card.html",
        r#"<article class="base" style="color:blue"></article>"#,
    );
    let template = analyze_page(
        &dir,
        "<link rel=\"insular-import\" href=\"./card.html\"><card class=\"extra\" style=\"color:red\" id=\"x\" data-a=\"1\" aria-label=\"y\"></card>",
    );

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(output.contains(r#"class="base extra""#), "{output}");
    assert!(
        output.contains(r#"style="color:blue; color:red""#),
        "{output}"
    );
    assert!(output.contains(r#"id="x""#), "{output}");
    assert!(output.contains(r#"data-a="1""#), "{output}");
    assert!(output.contains(r#"aria-label="y""#), "{output}");
    assert!(
        output.contains(r#"data-insular-component="card""#),
        "{output}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn forwarded_attributes_without_existing_values_are_set() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article></article>");
    let template = analyze_page(
        &dir,
        "<link rel=\"insular-import\" href=\"./card.html\"><card class=\"extra\" style=\"color:red\"></card>",
    );

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(output.contains(r#"class="extra""#), "{output}");
    assert!(output.contains(r#"style="color:red""#), "{output}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn forwarded_omit_bare_and_bool_attributes() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article class=\"base\"></article>");
    let template = analyze_page(
        &dir,
        "<link rel=\"insular-import\" href=\"./card.html\"><card class=\"{{ missing }}\"></card>",
    );
    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(!output.contains("class="), "{output}");

    write_file(&dir, "card.html", "<article></article>");
    let template = analyze_page(
        &dir,
        "<link rel=\"insular-import\" href=\"./card.html\"><card data-active></card>",
    );
    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(output.contains("data-active"), "{output}");

    write_file(&dir, "card.html", "<article class></article>");
    let template = analyze_page(
        &dir,
        "<link rel=\"insular-import\" href=\"./card.html\"><card class=\"extra\"></card>",
    );
    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(output.contains(r#"class="extra""#), "{output}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn component_props_accept_mixed_chunks_and_bare_values() {
    let dir = make_temp();
    write_file(
        &dir,
        "card.html",
        "<article>{{ title }}|{{ hidden }}</article>",
    );
    let template = analyze_page(
        &dir,
        "<link rel=\"insular-import\" href=\"./card.html\"><card title=\"Hi {{ name }}\" hidden></card>",
    );
    let props = BTreeMap::from([("name".to_string(), Value::from("Ada"))]);

    let output = render(&template, &props, &AnalyzedSlots::default());
    assert!(
        output.contains("Hi Ada|true"),
        "unexpected output: {output}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn component_with_non_element_root_skips_forwarding_and_stamps() {
    let dir = make_temp();
    write_file(&dir, "card.html", "Hello");
    let template = analyze_page(
        &dir,
        "<link rel=\"insular-import\" href=\"./card.html\"><card class=\"extra\"></card>",
    );

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert_eq!(output, "Hello");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn local_scope_class_is_added_to_root() {
    let dir = make_temp();
    write_file(&dir, "button.config.json", r#"{"css":{"scope":"local"}}"#);
    write_file(&dir, "button.html", "<button class=\"btn\">Hi</button>");
    let template = analyze_page(
        &dir,
        "<link rel=\"insular-import\" href=\"./button.html\"><button></button>",
    );

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(output.contains("data-insular-component=\"button\""));
    assert!(output.contains("insular-component-scope-"));
    assert!(output.contains("class=\"btn insular-component-scope-"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn local_scope_class_is_added_when_root_has_no_class() {
    let dir = make_temp();
    write_file(&dir, "button.config.json", r#"{"css":{"scope":"local"}}"#);
    write_file(&dir, "button.html", "<button>Hi</button>");
    let template = analyze_page(
        &dir,
        "<link rel=\"insular-import\" href=\"./button.html\"><button></button>",
    );

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(
        output.contains("class=\"insular-component-scope-"),
        "{output}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn component_stamps_root_elements() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article class=\"c\"></article>");
    let template = analyze_page(
        &dir,
        "<link rel=\"insular-import\" href=\"./card.html\"><card></card>",
    );

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(output.contains("data-insular-component=\"card\""));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn island_stamps_root_elements() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article class=\"c\"></article>");
    let template = analyze_page(
        &dir,
        "<link rel=\"insular-import\" href=\"./card.html\"><card :island=\"user-card\" title=\"Hi\"></card>",
    );

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(output.contains("data-insular-island=\"user-card\""));
    assert!(output.contains("data-insular-props="));
    assert!(output.contains("title"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn island_props_serialize_explicit_state_and_default_state() {
    let dir = make_temp();
    write_file(
        &dir,
        "card.html",
        r#"<article data-kind="{{ state.kind }}">{{ state.count }}</article>"#,
    );
    let explicit = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="./card.html"><card :island="user-card" state="{{ st }}"></card>"#,
    );
    let props = BTreeMap::from([(
        "st".to_string(),
        Value::Map(BTreeMap::from([
            ("count".to_string(), Value::Int(2)),
            ("kind".to_string(), Value::from("active")),
        ])),
    )]);
    let output = render(&explicit, &props, &AnalyzedSlots::default());
    assert!(output.contains(r#"data-kind="active""#), "{output}");
    assert!(output.contains(">2<"), "{output}");
    assert!(
        output.contains(
            r#"data-insular-props="{&quot;state&quot;:{&quot;count&quot;:2,&quot;kind&quot;:&quot;active&quot;}}""#
        ),
        "{output}"
    );

    let page_path = dir.join("page.html");
    let source =
        r#"<link rel="insular-import" href="./card.tsx"><card :island="user-card"></card>"#;
    write_file(&dir, "page.html", source);
    let default_state = Value::Map(BTreeMap::from([
        ("count".to_string(), Value::Int(0)),
        ("kind".to_string(), Value::from("idle")),
    ]));
    let aliases = crate::template::Aliases::new()
        .with_precompiled(
            dir.join("card.tsx"),
            r#"<article data-kind="{{ state.kind }}">{{ state.count }}</article>"#,
        )
        .with_precompiled_state(dir.join("card.tsx"), default_state);
    let template =
        crate::template::analyze::analyze_with_aliases(source, &page_path, &aliases).unwrap();
    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(output.contains(r#"data-kind="idle""#), "{output}");
    assert!(output.contains(">0<"), "{output}");
    assert!(
        output.contains(
            r#"data-insular-props="{&quot;state&quot;:{&quot;count&quot;:0,&quot;kind&quot;:&quot;idle&quot;}}""#
        ),
        "{output}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn component_root_composition_forwards_attributes_and_stamps_outer_tag() {
    let dir = make_temp();
    write_file(
        &dir,
        "card.html",
        r#"<span class="base" style="color:blue">{{ label }}</span>"#,
    );
    write_file(
        &dir,
        "wrapper.html",
        r#"<link rel="insular-import" href="./card.html"><card label="Hi" class="inner"></card>"#,
    );
    let template = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="./wrapper.html"><wrapper class="outer" id="x" style="color:red"></wrapper>"#,
    );

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(output.contains(r#"class="base inner outer""#), "{output}");
    assert!(
        output.contains(r#"style="color:blue; color:red""#),
        "{output}"
    );
    assert!(output.contains(r#"id="x""#), "{output}");
    assert!(
        output.contains(r#"data-insular-component="wrapper""#),
        "{output}"
    );
    assert!(
        !output.contains(r#"data-insular-component="card""#),
        "{output}"
    );
    assert!(output.contains(">Hi</span>"), "{output}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stateless_component_receives_state_as_an_ordinary_template_prop() {
    let dir = make_temp();
    write_file(&dir, "card.html", r#"<p>{{ label }}:{{ state.kind }}</p>"#);
    let template = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="./card.html"><card label="A" state="{{ st }}"></card>"#,
    );
    let props = BTreeMap::from([(
        "st".to_string(),
        Value::Map(BTreeMap::from([(
            "kind".to_string(),
            Value::from("active"),
        )])),
    )]);

    let output = render(&template, &props, &AnalyzedSlots::default());
    assert_eq!(output, r#"<p data-insular-component="card">A:active</p>"#);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn component_with_unrelated_directive_still_renders() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article>{{ label }}</article>");
    let template = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="./card.html"><card :html="frag" label="A"></card>"#,
    );
    let props = BTreeMap::from([("frag".to_string(), Value::from("<b>x</b>"))]);

    let output = render(&template, &props, &AnalyzedSlots::default());
    assert!(output.contains(">A<"), "{output}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn component_each_over_non_list_is_empty() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article>{{ item }}</article>");
    let template = analyze_page(
        &dir,
        "<link rel=\"insular-import\" href=\"./card.html\"><card :each=\"item in items\"></card>",
    );
    let props = BTreeMap::from([("items".to_string(), Value::from("not a list"))]);

    let output = render(&template, &props, &AnalyzedSlots::default());
    assert_eq!(output, "");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn svg_component_renders_inside_svg() {
    let dir = make_temp();
    let icon_path = dir.join("icon.html");
    std::fs::write(
        &icon_path,
        r#"<svg viewBox="0 0 24 24" fill="none"><circle cx="12" cy="12" r="10"/></svg>"#,
    )
    .unwrap();

    let page = r#"<link rel="insular-import" href="./icon.html"><icon></icon>"#;
    let template = crate::template::analyze::analyze(page, &dir.join("page.html")).unwrap();
    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert_eq!(
        output,
        r#"<svg viewBox="0 0 24 24" fill="none" data-insular-component="icon"><circle cx="12" cy="12" r="10"></circle></svg>"#
    );
}

#[test]
fn island_marks_multi_root_fragment_roots_with_range_comments() {
    let dir = make_temp();
    let source =
        r#"<link rel="insular-import" href="./card.tsx"><card :island="frag" label="Hi"></card>"#;
    write_file(&dir, "page.html", source);
    let aliases = crate::template::Aliases::new().with_precompiled(
        dir.join("card.tsx"),
        "<p>{{ label }}</p><span>{{ label }}</span>",
    );
    let template =
        crate::template::analyze::analyze_with_aliases(source, &dir.join("page.html"), &aliases)
            .unwrap();
    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(
        output.starts_with("<!--insular-island--><p data-insular-component=\"card\" data-insular-island=\"frag\" data-insular-props="),
        "{output}"
    );
    assert!(
        output.contains("<span data-insular-component=\"card\" data-insular-island=\"frag\""),
        "{output}"
    );
    assert!(
        output.ends_with(">Hi</span><!--/insular-island-->"),
        "{output}"
    );
    assert!(!output.contains("<div"), "{output}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn non_island_fragment_component_roots_stay_siblings() {
    let dir = make_temp();
    let source = r#"<link rel="insular-import" href="./card.tsx"><card label="Hi"></card>"#;
    write_file(&dir, "page.html", source);
    let aliases = crate::template::Aliases::new().with_precompiled(
        dir.join("card.tsx"),
        "<p>{{ label }}</p><span>{{ label }}</span>",
    );
    let template =
        crate::template::analyze::analyze_with_aliases(source, &dir.join("page.html"), &aliases)
            .unwrap();
    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert_eq!(
        output,
        "<p data-insular-component=\"card\">Hi</p><span data-insular-component=\"card\">Hi</span>"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn island_single_root_with_surrounding_whitespace_has_no_range_markers() {
    let dir = make_temp();
    let source = r#"<link rel="insular-import" href="./card.tsx"><card :island="one"></card>"#;
    write_file(&dir, "page.html", source);
    let aliases = crate::template::Aliases::new()
        .with_precompiled(dir.join("card.tsx"), "\n  <article>Hi</article>\n");
    let template =
        crate::template::analyze::analyze_with_aliases(source, &dir.join("page.html"), &aliases)
            .unwrap();
    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(
        output.contains("<article data-insular-component=\"card\" data-insular-island=\"one\""),
        "{output}"
    );
    assert!(!output.contains("insular-island-->"), "{output}");
    let _ = std::fs::remove_dir_all(&dir);
}
