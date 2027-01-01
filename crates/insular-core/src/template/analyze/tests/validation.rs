//! Tests for directive, text, import, and validation edge cases.

use super::*;

#[test]
fn nested_import_element_is_ignored() {
    let template = analyze(
        r#"<div><link rel="insular-import" href="./x.html"></div>"#,
        Path::new("page.html"),
    )
    .unwrap();
    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    assert!(el.children.is_empty());
}

#[test]
fn template_slot_outside_component_is_an_error() {
    let err = analyze(
        r#"<template slot="footer">x</template>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("<template slot=...>"));
}

#[test]
fn doctype_and_comment_are_analyzed() {
    let template = analyze(
        "<!doctype html><!-- note --><p>{{ x }}</p>",
        Path::new("page.html"),
    )
    .unwrap();
    assert!(matches!(template.roots[0], Node::Doctype(_)));
    assert!(matches!(template.roots[1], Node::Comment(_)));
    assert_eq!(template.props, vec!["x".to_string()]);
}

#[test]
fn bare_attribute_has_empty_static_chunk() {
    let template = analyze("<input disabled>", Path::new("page.html")).unwrap();
    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    assert_eq!(el.attributes.len(), 1);
    assert!(matches!(
        el.attributes[0].value.as_slice(),
        [crate::template::ast::AttrChunk::Static(s)] if s.is_empty()
    ));
}

#[test]
fn malformed_directive_expressions_are_errors() {
    let cases = [
        (r#"<p :each="items">x</p>"#, "binding in expression"),
        (r#"<p :each="item in !">x</p>"#, "unexpected"),
        (r#"<p :if="!">x</p>"#, "unexpected"),
        (r#"<p :html="!">x</p>"#, "unexpected"),
        (r#"<p :if="ok"></p><p :else-if="!">x</p>"#, "unexpected"),
    ];

    for (source, expected) in cases {
        let err = analyze(source, Path::new("page.html")).unwrap_err();
        assert!(err.to_string().contains(expected), "{source}: {err}");
    }
}

#[test]
fn version_directive_has_name() {
    let template = analyze(r#"<div :version="1.0.0"></div>"#, Path::new("page.html")).unwrap();
    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    assert!(el.has_directive("version"));
}

#[test]
fn named_slot_without_matching_component_slot_is_an_error() {
    let dir = make_temp();
    write_file(
        &dir,
        "card.html",
        r#"<article><slot name="footer"></slot></article>"#,
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card.html"><card><template slot="other">x</template></card>"#,
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains(r#"<slot name="other">"#));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn slots_inside_component_invocations_are_collected() {
    let dir = make_temp();
    write_file(
        &dir,
        "box.html",
        r#"<div><slot></slot><slot name="other"></slot></div>"#,
    );
    write_file(
        &dir,
        "panel.html",
        r#"<link rel="insular-import" href="./box.html"><box><slot></slot><template slot="other"><slot name="footer"></slot></template></box>"#,
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./panel.html"><panel><template slot="footer">F</template>Body</panel>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();
    assert!(matches!(template.roots.first(), Some(Node::Component(_))));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn whitespace_and_comments_in_a_named_slot_only_component_are_not_default_content() {
    let dir = make_temp();
    write_file(
        &dir,
        "tabs.html",
        r#"<div class="tabs"><slot name="lisan"></slot><slot name="lane"></slot></div>"#,
    );
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./tabs.html\">\n<tabs>\n  <!-- tabs -->\n  <template slot=\"lisan\"><p>Lisan</p></template>\n  <template slot=\"lane\"><p>Lane</p></template>\n</tabs>\n",
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();
    let call = template
        .roots
        .iter()
        .find_map(|node| match node {
            Node::Component(call) => Some(call),
            _ => None,
        })
        .expect("expected component");
    assert_eq!(call.named_slots.len(), 2);
    assert!(
        call.default_slot
            .iter()
            .all(|node| matches!(node, Node::Text(_) | Node::Comment(_)))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn real_default_content_in_a_named_slot_only_component_is_an_error() {
    let dir = make_temp();
    write_file(
        &dir,
        "tabs.html",
        r#"<div class="tabs"><slot name="lisan"></slot></div>"#,
    );

    for content in ["<p>child</p>", "text", "{{ body }}"] {
        write_file(
            &dir,
            "page.html",
            &format!(
                "<link rel=\"insular-import\" href=\"./tabs.html\">\n<tabs>\n  {content}\n  <template slot=\"lisan\"><p>Lisan</p></template>\n</tabs>\n"
            ),
        );
        let err = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();
        assert!(
            err.to_string().contains("has no default `<slot>`"),
            "{content}: {err}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn slot_name_expression_is_ignored_when_collecting_available_slots() {
    let dir = make_temp();
    write_file(
        &dir,
        "card.html",
        r#"<article><slot name="{{ which }}"></slot></article>"#,
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card.html"><card which="footer">Hi</card>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();
    let Node::Component(call) = &template.roots[0] else {
        panic!("expected component");
    };
    assert_eq!(call.default_slot.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tag_name_validation_reports_each_reason() {
    let cases = [
        ("", "name must not be empty"),
        ("bad name", "whitespace or path separators"),
        ("bad/name", "whitespace or path separators"),
        ("insular-card", "must not start with `insular-`"),
        ("template", "reserved name"),
        ("div", "standard HTML element"),
    ];

    for (name, expected) in cases {
        let err = validate_tag_name(name).unwrap_err();
        assert!(err.to_string().contains(expected), "{name}: {err}");
    }

    assert!(validate_tag_name("my-card").is_ok());
}

#[test]
fn parse_errors_report_location() {
    let err = analyze("<!doctype html><!doctype html>", Path::new("page.html")).unwrap_err();
    assert!(err.to_string().contains("doctype"));
    assert!(err.to_string().starts_with("page.html:1:"));
}

#[test]
fn collect_props_through_component_directives_forwarded_and_slots() {
    let dir = make_temp();
    write_file(
        &dir,
        "card.html",
        r#"<article><slot></slot><footer><slot name="footer"></slot></footer></article>"#,
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card.html">
<card :if="first" class="{{ extra }}" :html="frag"><template slot="footer">{{ footer }}</template>{{ body }}</card>
<card :each="(item, i) in items" class="{{ item.kind }}">{{ item.name }}</card>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    for expected in ["first", "extra", "frag", "footer", "body", "items"] {
        assert!(
            template.props.contains(&expected.to_string()),
            "missing prop {expected}: {:?}",
            template.props
        );
    }
    assert!(!template.props.contains(&"item".to_string()));
    assert!(!template.props.contains(&"i".to_string()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn slot_diagnostics_carry_the_invocation_source_location() {
    let cases = [
        ("<card>Hi</card>", "has no default `<slot>`"),
        (
            r#"<card><template slot="other">x</template></card>"#,
            r#"has no `<slot name="other">`"#,
        ),
    ];

    for (call, expected) in cases {
        let dir = make_temp();
        write_file(
            &dir,
            "card.html",
            r#"<article><slot name="footer"></slot></article>"#,
        );
        let source = format!("<link rel=\"insular-import\" href=\"./card.html\">\n{call}");
        write_file(&dir, "page.html", &source);
        let error = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();
        let diagnostic = error
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.message.contains(expected))
            .unwrap_or_else(|| panic!("{call}: expected {expected}: {error:?}"));

        assert_eq!(diagnostic.path, dir.join("page.html"), "{call}");
        assert_eq!((diagnostic.line, diagnostic.column), (2, 1), "{call}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
