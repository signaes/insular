//! Tests for `:bridge` and `:bridge-stream` directive validation.

use super::*;

#[test]
fn bridge_directive_on_anchor_is_allowed() {
    let template = analyze(
        r#"<a href="/about" :bridge>About</a>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    assert!(el.has_directive("bridge"));
}

#[test]
fn bridge_directive_on_form_is_allowed() {
    let template = analyze(
        r#"<form action="/search" method="get" :bridge><input name="q" /></form>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    assert!(el.has_directive("bridge"));
}

#[test]
fn bridge_directive_on_other_element_is_an_error() {
    let err = analyze("<div :bridge></div>", Path::new("page.html")).unwrap_err();
    assert!(err.to_string().contains(":bridge"));
}

#[test]
fn bridge_directive_on_component_invocation_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<span></span>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card.html"><card :bridge></card>"#,
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains(":bridge"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bridge_directive_accepts_json_object_value() {
    let template = analyze(
        r##"<a href="/about" :bridge='{"target":"#main"}'>About</a>"##,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    assert!(el.has_directive("bridge"));
}

#[test]
fn bridge_directive_rejects_invalid_json() {
    let err = analyze(
        r##"<a href="/about" :bridge='{"target"}'>About</a>"##,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains(":bridge"));
}

#[test]
fn bridge_stream_on_literal_element_is_allowed() {
    let template = analyze(
        r#"<div :bridge-stream="/events"></div>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    assert!(el.has_directive("bridge-stream"));
}

#[test]
fn bridge_stream_requires_url_value() {
    let err = analyze("<div :bridge-stream></div>", Path::new("page.html")).unwrap_err();
    assert!(err.to_string().contains(":bridge-stream"));
}

#[test]
fn invalid_json_error_reports_message_and_source() {
    let error =
        super::super::bridge::BridgeValueError::InvalidJson(crate::JsonError::UnexpectedEnd);
    assert_eq!(
        error.to_string(),
        "`:bridge` value is not valid JSON: unexpected end of JSON input"
    );
    assert!(std::error::Error::source(&error).is_some());
}

#[test]
fn bridge_value_without_braces_is_accepted() {
    let template = analyze(
        r#"<a href="/about" :bridge="main">About</a>"#,
        Path::new("page.html"),
    )
    .unwrap();
    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    assert!(el.has_directive("bridge"));
}

#[test]
fn bridge_stream_on_component_invocation_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<span></span>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card.html"><card :bridge-stream="/events"></card>"#,
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains(":bridge-stream"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bridge_directive_accepts_history_modes() {
    for mode in ["push", "replace", "none"] {
        let template = analyze(
            &format!(r##"<a href="/about" :bridge='{{"history":"{mode}"}}'>About</a>"##),
            Path::new("page.html"),
        )
        .unwrap();
        let Node::Element(el) = &template.roots[0] else {
            panic!("expected element");
        };
        assert!(el.has_directive("bridge"));
    }
}

#[test]
fn bridge_directive_rejects_invalid_history_value() {
    let err = analyze(
        r##"<a href="/about" :bridge='{"history":"back"}'>About</a>"##,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("history"));
    assert!(err.to_string().contains("push"));
}

#[test]
fn invalid_history_error_reports_message_and_no_source() {
    let error = super::super::bridge::BridgeValueError::InvalidHistory;
    assert_eq!(
        error.to_string(),
        "`:bridge` history must be \"push\", \"replace\", or \"none\""
    );
    assert!(std::error::Error::source(&error).is_none());
}
