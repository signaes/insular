//! Parity tests: generated builders must match the interpreter output for
//! every interpreter fixture.

use std::collections::BTreeMap;
use std::path::PathBuf;

use insular::{Slots, Template, Value};

insular::components!("tests/fixtures/parity" as ui);

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/parity")
        .join(name)
}

fn interpreter_render(name: &str, props: BTreeMap<String, Value>, slots: &Slots) -> String {
    let template = Template::parse_file(&fixture_path(name)).unwrap();
    template.render(&props, slots)
}

#[test]
fn static_html() {
    let expected = interpreter_render("static.html", BTreeMap::new(), &Slots::default());
    assert_eq!(ui::Static::new().render(), expected);
}

#[test]
fn text_interpolation() {
    let mut p = BTreeMap::new();
    p.insert("x".to_string(), Value::from("a < b & c"));
    let expected = interpreter_render("text-interpolation.html", p.clone(), &Slots::default());
    assert_eq!(
        ui::TextInterpolation::new()
            .prop("x", Value::from("a < b & c"))
            .render(),
        expected
    );
}

#[test]
fn attr_interpolation() {
    let mut p = BTreeMap::new();
    p.insert("x".to_string(), Value::from("\"quoted\""));
    let expected = interpreter_render("attr-interpolation.html", p.clone(), &Slots::default());
    assert_eq!(
        ui::AttrInterpolation::new()
            .prop("x", Value::from("\"quoted\""))
            .render(),
        expected
    );
}

#[test]
fn html_directive() {
    let mut p = BTreeMap::new();
    p.insert("fragment".to_string(), Value::from("<b>x</b>"));
    let expected = interpreter_render("html-directive.html", p.clone(), &Slots::default());
    assert_eq!(
        ui::HtmlDirective::new()
            .prop("fragment", Value::from("<b>x</b>"))
            .render(),
        expected
    );
}

#[test]
fn text_directive() {
    let mut p = BTreeMap::new();
    p.insert("name".to_string(), Value::from("<b>"));
    let expected = interpreter_render("text-directive.html", p.clone(), &Slots::default());
    assert_eq!(
        ui::TextDirective::new()
            .prop("name", Value::from("<b>"))
            .render(),
        expected
    );
}

#[test]
fn null_attr() {
    let mut p = BTreeMap::new();
    p.insert("x".to_string(), Value::Null);
    let expected = interpreter_render("null-attr.html", p.clone(), &Slots::default());
    assert_eq!(
        ui::NullAttr::new().prop("x", Value::Null).render(),
        expected
    );
}

#[test]
fn false_boolean() {
    let mut p = BTreeMap::new();
    p.insert("disabled".to_string(), Value::Bool(false));
    let expected = interpreter_render("false-boolean.html", p.clone(), &Slots::default());
    assert_eq!(
        ui::FalseBoolean::new()
            .prop("disabled", Value::Bool(false))
            .render(),
        expected
    );
}

#[test]
fn true_boolean() {
    let mut p = BTreeMap::new();
    p.insert("disabled".to_string(), Value::Bool(true));
    let expected = interpreter_render("true-boolean.html", p.clone(), &Slots::default());
    assert_eq!(
        ui::TrueBoolean::new()
            .prop("disabled", Value::Bool(true))
            .render(),
        expected
    );
}

#[test]
fn each_element() {
    let items = Value::from(vec![Value::from("a"), Value::from("b"), Value::from("c")]);
    let mut p = BTreeMap::new();
    p.insert("items".to_string(), items);
    let expected = interpreter_render("each-element.html", p.clone(), &Slots::default());
    assert_eq!(
        ui::EachElement::new()
            .prop("items", p["items"].clone())
            .render(),
        expected
    );
}

#[test]
fn each_index() {
    let items = Value::from(vec![Value::from("a"), Value::from("b")]);
    let mut p = BTreeMap::new();
    p.insert("items".to_string(), items);
    let expected = interpreter_render("each-index.html", p.clone(), &Slots::default());
    assert_eq!(
        ui::EachIndex::new()
            .prop("items", p["items"].clone())
            .render(),
        expected
    );
}

#[test]
fn if_else_chain() {
    let mut p = BTreeMap::new();
    p.insert("ok".to_string(), Value::Bool(false));
    p.insert("maybe".to_string(), Value::Bool(true));
    let expected = interpreter_render("if-else.html", p.clone(), &Slots::default());
    assert_eq!(
        ui::IfElse::new()
            .prop("ok", Value::Bool(false))
            .prop("maybe", Value::Bool(true))
            .render(),
        expected
    );
}

#[test]
fn slot_default() {
    let mut slots = Slots::default();
    slots.default.push("Hello".into());
    let expected = interpreter_render("slot-default.html", BTreeMap::new(), &slots);
    assert_eq!(
        ui::SlotDefault::from_parts(BTreeMap::new(), slots).render(),
        expected
    );
}

#[test]
fn slot_named() {
    let mut slots = Slots::default();
    slots.default.push("Hello".into());
    slots.named.insert("footer".to_string(), vec!["Bye".into()]);
    let expected = interpreter_render("slot-named.html", BTreeMap::new(), &slots);
    assert_eq!(
        ui::SlotNamed::from_parts(BTreeMap::new(), slots).render(),
        expected
    );
}

#[test]
fn slot_fallback() {
    let expected = interpreter_render("slot-fallback.html", BTreeMap::new(), &Slots::default());
    assert_eq!(ui::SlotFallback::new().render(), expected);
}

#[test]
fn component_import() {
    let expected = interpreter_render("page.html", BTreeMap::new(), &Slots::default());
    assert_eq!(ui::Page::new().render(), expected);
}
