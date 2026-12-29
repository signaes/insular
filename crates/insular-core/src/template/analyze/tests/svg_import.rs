//! Tests for `.svg` component imports.

use std::collections::BTreeMap;

use crate::Value;
use crate::template::Template;
use crate::template::ast::AnalyzedSlots;
use crate::template::render::render;

use super::*;

fn render_page(
    template: &crate::template::ast::Template,
    props: BTreeMap<String, Value>,
) -> String {
    render(template, &props, &AnalyzedSlots::default())
}

#[test]
fn svg_import_resolves_relative_helper_alias_and_as_forms() {
    let dir = make_temp();
    write_file(
        &dir,
        "icons/arrow.svg",
        r#"<svg viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg"><path d="M0 0"/></svg>"#,
    );
    write_file(
        &dir,
        "relative.html",
        r#"<link rel="insular-import" href="./icons/arrow.svg"><arrow class="extra"></arrow>"#,
    );
    write_file(
        &dir,
        "helper.html",
        r#"<link rel="insular-import" href="{{ components('icons/arrow.svg') }}"><arrow></arrow>"#,
    );
    write_file(
        &dir,
        "renamed.html",
        r#"<link rel="insular-import" href="./icons/arrow.svg" as="glyph"><glyph></glyph>"#,
    );

    let relative = analyze(
        &std::fs::read_to_string(dir.join("relative.html")).unwrap(),
        &dir.join("relative.html"),
    )
    .unwrap();
    assert!(relative.imports.contains_key("arrow"));
    assert_eq!(relative.imports["arrow"].path, dir.join("icons/arrow.svg"));
    let output = render_page(&relative, BTreeMap::new());
    assert!(
        output.starts_with(r#"<svg viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg""#),
        "{output}"
    );
    assert!(output.contains(r#"class="extra""#), "{output}");
    assert!(
        output.contains(r#"data-insular-component="arrow""#),
        "{output}"
    );
    assert!(output.contains(r#"<path d="M0 0"></path>"#), "{output}");

    let mut aliases = Aliases::new().with_components_root(dir.join("icons"));
    aliases.insert("arrow-alias", dir.join("icons/arrow.svg"));
    let helper = analyze_with_aliases(
        &std::fs::read_to_string(dir.join("helper.html")).unwrap(),
        &dir.join("helper.html"),
        &Aliases::new().with_components_root(dir.join("icons").parent().unwrap()),
    )
    .unwrap();
    assert!(helper.imports.contains_key("arrow"));

    let aliased = analyze_with_aliases(
        r#"<link rel="insular-import" href="arrow-alias"><arrow-alias></arrow-alias>"#,
        &dir.join("page.html"),
        &aliases,
    )
    .unwrap();
    assert!(aliased.imports.contains_key("arrow-alias"));

    let renamed = analyze(
        &std::fs::read_to_string(dir.join("renamed.html")).unwrap(),
        &dir.join("renamed.html"),
    )
    .unwrap();
    assert!(renamed.imports.contains_key("glyph"));
    assert!(!renamed.imports.contains_key("arrow"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn svg_forwards_attributes_and_stamp_onto_root() {
    let dir = make_temp();
    write_file(
        &dir,
        "arrow.svg",
        r#"<svg class="base" style="color:blue" id="old" data-a="1" aria-label="old" viewBox="0 0 1 1"><rect width="1" height="1"/></svg>"#,
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./arrow.svg"><arrow class="extra" style="color:red" id="new" data-b="2" aria-label="new"></arrow>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();
    let output = render_page(&template, BTreeMap::new());
    assert!(output.contains(r#"class="base extra""#), "{output}");
    assert!(
        output.contains(r#"style="color:blue; color:red""#),
        "{output}"
    );
    assert!(output.contains(r#"id="new""#), "{output}");
    assert!(output.contains(r#"data-b="2""#), "{output}");
    assert!(output.contains(r#"aria-label="new""#), "{output}");
    assert!(
        output.contains(r#"data-insular-component="arrow""#),
        "{output}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn svg_body_interpolates_props_and_supports_directives() {
    let dir = make_temp();
    write_file(
        &dir,
        "icon.svg",
        r#"<svg viewBox="0 0 {{ size }}"><title>{{ label }}</title><g :if="show"><circle :each="p in points" cx="{{ p }}" r="1"/></g><g :else><rect width="2"/></g></svg>"#,
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./icon.svg"><icon size="10" label="Star" show="{{ show }}" points="{{ points }}"></icon>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    let shown = BTreeMap::from([
        ("show".to_string(), Value::from(true)),
        (
            "points".to_string(),
            Value::List(vec![Value::from(1i32), Value::from(2i32)]),
        ),
    ]);
    let output = render_page(&template, shown);
    assert!(output.contains(r#"viewBox="0 0 10""#), "{output}");
    assert!(output.contains("<title>Star</title>"), "{output}");
    assert!(
        output.contains(r#"<circle cx="1" r="1"></circle>"#),
        "{output}"
    );
    assert!(
        output.contains(r#"<circle cx="2" r="1"></circle>"#),
        "{output}"
    );
    assert!(!output.contains("<rect"), "{output}");

    let hidden = BTreeMap::from([
        ("show".to_string(), Value::from(false)),
        ("points".to_string(), Value::List(Vec::new())),
    ]);
    let output = render_page(&template, hidden);
    assert!(output.contains(r#"<rect width="2"></rect>"#), "{output}");
    assert!(!output.contains("<circle"), "{output}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn svg_preserves_casing_attributes_and_closing_tags() {
    let dir = make_temp();
    write_file(
        &dir,
        "icon.svg",
        r#"<svg viewBox="0 0 10 10"><defs><linearGradient id="g" gradientUnits="userSpaceOnUse"><stop offset="0"/></linearGradient><clipPath id="c"><rect width="1" height="1"/></clipPath></defs><path stroke-width="2" d="M0 0"/><circle cx="1"/></svg>"#,
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./icon.svg"><icon></icon>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();
    let output = render_page(&template, BTreeMap::new());
    assert!(output.contains(r#"viewBox="0 0 10 10""#), "{output}");
    assert!(
        output.contains(r#"<linearGradient id="g" gradientUnits="userSpaceOnUse">"#),
        "{output}"
    );
    assert!(output.contains(r#"<clipPath id="c">"#), "{output}");
    assert!(output.contains(r#"stroke-width="2""#), "{output}");
    assert!(output.contains(r#"<stop offset="0"></stop>"#), "{output}");
    assert!(
        output.contains(r#"<rect width="1" height="1"></rect>"#),
        "{output}"
    );
    assert!(
        output.contains(r#"<path stroke-width="2" d="M0 0"></path>"#),
        "{output}"
    );
    assert!(output.contains(r#"<circle cx="1"></circle>"#), "{output}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn svg_accepts_prolog_doctype_comment_header_bom_and_xmlns() {
    let dir = make_temp();
    write_file(
        &dir,
        "arrow.svg",
        "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\"\n\
         \"http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd\">\n\
         <!-- Generator: Design Tool -->\n\
         <svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path d=\"M0 0\"/></svg>\n",
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./arrow.svg"><arrow></arrow>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();
    let output = render_page(&template, BTreeMap::new());
    assert_eq!(
        output,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" data-insular-component="arrow"><path d="M0 0"></path></svg>"#
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn svg_comment_header_without_declaration_is_accepted() {
    let dir = make_temp();
    write_file(
        &dir,
        "arrow.svg",
        "<!-- header -->\n<svg viewBox=\"0 0 1 1\"><path d=\"M0 0\"/></svg>",
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./arrow.svg"><arrow></arrow>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();
    assert_eq!(
        render_page(&template, BTreeMap::new()),
        r#"<svg viewBox="0 0 1 1" data-insular-component="arrow"><path d="M0 0"></path></svg>"#
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn svg_rejects_malformed_multi_root_and_non_svg_root_with_file_and_tag() {
    let dir = make_temp();
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./arrow.svg"><arrow></arrow>"#,
    );
    let page = std::fs::read_to_string(dir.join("page.html")).unwrap();
    let cases = [
        ("<svg><g></svg>", "parse error"),
        ("<!--", "parse error"),
        ("<?xml version=\"1.0\"", "parse error"),
        ("<svg><path", "parse error"),
        ("<svg></svg><svg></svg>", "exactly one root element"),
        ("hello<svg></svg>", "exactly one root element"),
        ("", "exactly one root element"),
        ("<div></div>", "`<svg>` root element"),
    ];

    for (source, expected) in cases {
        write_file(&dir, "arrow.svg", source);
        let err = analyze(&page, &dir.join("page.html")).unwrap_err();
        let text = err.to_string();
        assert!(text.contains("arrow"), "{source}: {text}");
        assert!(text.contains("arrow.svg"), "{source}: {text}");
        assert!(text.contains(expected), "{source}: {text}");
        assert_eq!(err.diagnostics[0].path, dir.join("arrow.svg"));
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn svg_body_errors_report_svg_file_positions() {
    let dir = make_temp();
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./arrow.svg"><arrow></arrow>"#,
    );
    let page = std::fs::read_to_string(dir.join("page.html")).unwrap();

    write_file(&dir, "arrow.svg", "<svg>\n<g :if=\"!\"></g>\n</svg>");
    let err = analyze(&page, &dir.join("page.html")).unwrap_err();
    assert_eq!(err.diagnostics[0].path, dir.join("arrow.svg"));
    assert_eq!(err.diagnostics[0].line, 2);
    assert!(err.to_string().contains("unexpected"), "{err}");

    write_file(&dir, "arrow.svg", "<svg>\n<g :bad=\"x\"></g>\n</svg>");
    let err = analyze(&page, &dir.join("page.html")).unwrap_err();
    assert_eq!(err.diagnostics[0].path, dir.join("arrow.svg"));
    assert_eq!(err.diagnostics[0].line, 2);
    assert!(
        err.to_string().contains("unknown directive `:bad`"),
        "{err}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn svg_missing_path_and_other_extensions_are_errors() {
    let dir = make_temp();
    write_file(&dir, "icon.png", "not a component");
    write_file(
        &dir,
        "helper.html",
        r#"<link rel="insular-import" href="{{ components('icons/missing.svg') }}">"#,
    );
    let aliases = Aliases::new().with_components_root(dir.clone());

    let err = analyze_with_aliases(
        &std::fs::read_to_string(dir.join("helper.html")).unwrap(),
        &dir.join("helper.html"),
        &aliases,
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("unknown component `icons/missing.svg`"),
        "{err}"
    );

    let relative = r#"<link rel="insular-import" href="./missing.svg">"#;
    let err = analyze(relative, &dir.join("page.html")).unwrap_err();
    assert!(err.to_string().contains("missing.svg"), "{err}");
    assert!(
        err.to_string().contains("cannot read import `missing`"),
        "{err}"
    );

    let png = r#"<link rel="insular-import" href="./icon.png">"#;
    let err = analyze(png, &dir.join("page.html")).unwrap_err();
    assert!(
        err.to_string().contains("unknown component `./icon.png`"),
        "{err}"
    );

    let helper_png = r#"<link rel="insular-import" href="{{ components('icon.png') }}">"#;
    let err = analyze_with_aliases(helper_png, &dir.join("page.html"), &aliases).unwrap_err();
    assert!(
        err.to_string().contains("unknown component `icon.png`"),
        "{err}"
    );

    let extensionless = r#"<link rel="insular-import" href="./missing">"#;
    let err = analyze(extensionless, &dir.join("page.html")).unwrap_err();
    assert!(
        err.to_string().contains("cannot read import `missing`"),
        "{err}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn duplicate_svg_import_is_reported() {
    let dir = make_temp();
    write_file(&dir, "arrow.svg", r#"<svg viewBox="0 0 1 1"></svg>"#);
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./arrow.svg"><link rel="insular-import" href="./arrow.svg">"#,
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("duplicate import for tag `arrow`"),
        "{err}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn svg_component_parses_through_template_file_facade() {
    let dir = make_temp();
    let path = dir.join("icon.svg");
    write_file(
        &dir,
        "icon.svg",
        r#"<svg viewBox="0 0 2 2"><path d="M0 0"/></svg>"#,
    );

    let template = Template::parse_file(&path).unwrap();
    assert_eq!(
        template.render(&crate::Props::new(), &crate::Slots::default()),
        r#"<svg viewBox="0 0 2 2"><path d="M0 0"></path></svg>"#
    );

    write_file(&dir, "icon.svg", "<div></div>");
    let err = Template::parse_file(&path).unwrap_err();
    assert!(err.to_string().contains("icon"), "{err}");
    assert!(err.to_string().contains("icon.svg"), "{err}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn html_component_import_path_is_unchanged() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article>{{ title }}</article>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card.html"><card title="Hi"></card>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();
    assert_eq!(template.imports["card"].path, dir.join("card.html"));
    assert_eq!(
        render_page(&template, BTreeMap::new()),
        r#"<article data-insular-component="card">Hi</article>"#
    );

    let _ = std::fs::remove_dir_all(&dir);
}
