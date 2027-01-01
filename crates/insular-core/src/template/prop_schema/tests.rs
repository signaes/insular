use super::*;
use crate::Value;
use crate::expr::Expr;
use crate::template::ast::AttrChunk;

fn prop(name: &str, optional: bool, kind: ComponentPropKind) -> ComponentProp {
    let type_text = match &kind {
        ComponentPropKind::Any => "unknown",
        ComponentPropKind::String => "string",
        ComponentPropKind::Number => "number",
        ComponentPropKind::Boolean => "boolean",
        ComponentPropKind::StringLiterals(_) => r#""a" | "b""#,
    };
    ComponentProp {
        name: name.to_string(),
        optional,
        type_text: type_text.to_string(),
        kind,
    }
}

fn static_chunk(value: &str) -> Vec<AttrChunk> {
    vec![AttrChunk::Static(value.to_string())]
}

#[test]
fn checks_template_static_values_for_every_kind() {
    let any = prop("anything", false, ComponentPropKind::Any);
    assert_eq!(any.check_template_value(&static_chunk("")), None);
    assert_eq!(any.check_template_value(&static_chunk("x")), None);

    let string = prop("label", false, ComponentPropKind::String);
    assert_eq!(
        string.check_template_value(&static_chunk("")),
        Some("prop `label` must not be empty".to_string())
    );
    assert_eq!(string.check_template_value(&static_chunk("Hi")), None);
    assert_eq!(
        string.check_template_value(&[AttrChunk::Expr(Expr::Literal(Value::Null))]),
        None
    );
    assert_eq!(
        string.check_template_value(&[]),
        Some("prop `label` must not be empty".to_string())
    );

    let number = prop("count", false, ComponentPropKind::Number);
    assert_eq!(number.check_template_value(&static_chunk("3")), None);
    assert_eq!(number.check_template_value(&static_chunk(" 3.5 ")), None);
    assert_eq!(number.check_template_value(&static_chunk("-2")), None);
    assert_eq!(
        number.check_template_value(&static_chunk("abc")),
        Some("prop `count` must be a number; got \"abc\"".to_string())
    );
    assert_eq!(
        number.check_template_value(&static_chunk("NaN")),
        Some("prop `count` must be a number; got \"NaN\"".to_string())
    );

    let boolean = prop("disabled", false, ComponentPropKind::Boolean);
    assert_eq!(boolean.check_template_value(&static_chunk("")), None);
    assert_eq!(boolean.check_template_value(&static_chunk("true")), None);
    assert_eq!(boolean.check_template_value(&static_chunk("false")), None);
    assert_eq!(
        boolean.check_template_value(&static_chunk("yes")),
        Some("prop `disabled` must be a boolean; got \"yes\"".to_string())
    );

    let tone = prop(
        "tone",
        true,
        ComponentPropKind::StringLiterals(vec!["neutral".to_string(), "accent".to_string()]),
    );
    assert_eq!(tone.check_template_value(&static_chunk("accent")), None);
    assert_eq!(
        tone.check_template_value(&static_chunk("loud")),
        Some("prop `tone` must be one of neutral, accent; got \"loud\"".to_string())
    );
}

#[test]
fn checks_fixture_values_for_every_kind() {
    let any = prop("anything", false, ComponentPropKind::Any);
    assert_eq!(any.check_fixture_value(&Value::Null), None);

    let string = prop("label", false, ComponentPropKind::String);
    assert_eq!(string.check_fixture_value(&Value::from("Hi")), None);
    assert_eq!(
        string.check_fixture_value(&Value::Int(1)),
        Some("prop `label` must be a string".to_string())
    );

    let number = prop("count", false, ComponentPropKind::Number);
    assert_eq!(number.check_fixture_value(&Value::Int(2)), None);
    assert_eq!(number.check_fixture_value(&Value::Float(2.5)), None);
    assert_eq!(
        number.check_fixture_value(&Value::from("2")),
        Some("prop `count` must be a number".to_string())
    );

    let boolean = prop("disabled", false, ComponentPropKind::Boolean);
    assert_eq!(boolean.check_fixture_value(&Value::Bool(true)), None);
    assert_eq!(
        boolean.check_fixture_value(&Value::from("true")),
        Some("prop `disabled` must be a boolean".to_string())
    );

    let tone = prop(
        "tone",
        true,
        ComponentPropKind::StringLiterals(vec!["neutral".to_string(), "accent".to_string()]),
    );
    assert_eq!(tone.check_fixture_value(&Value::from("neutral")), None);
    assert_eq!(
        tone.check_fixture_value(&Value::from("loud")),
        Some("prop `tone` must be one of `neutral, accent`; got \"loud\"".to_string())
    );
    assert_eq!(
        tone.check_fixture_value(&Value::Int(1)),
        Some("prop `tone` must be one of `neutral, accent`; got 1".to_string())
    );
}

#[test]
fn mismatch_messages_cover_all_kinds() {
    assert_eq!(
        prop("x", false, ComponentPropKind::Any).mismatch_message("1"),
        ""
    );
    assert_eq!(
        prop("x", false, ComponentPropKind::String).mismatch_message("\"a\""),
        "prop `x` must be a string; got \"a\""
    );
    assert_eq!(
        prop("x", false, ComponentPropKind::Number).mismatch_message("a"),
        "prop `x` must be a number; got a"
    );
    assert_eq!(
        prop("x", false, ComponentPropKind::Boolean).mismatch_message("a"),
        "prop `x` must be a boolean; got a"
    );
    assert_eq!(
        prop(
            "x",
            false,
            ComponentPropKind::StringLiterals(vec!["a".to_string()])
        )
        .mismatch_message("\"b\""),
        "prop `x` must be one of a; got \"b\""
    );
}

#[test]
fn schema_exposes_declared_props_and_lookup() {
    let schema = ComponentProps::new(vec![
        prop("label", false, ComponentPropKind::String),
        prop(
            "tone",
            true,
            ComponentPropKind::StringLiterals(vec!["a".to_string()]),
        ),
    ]);
    assert_eq!(schema.props().len(), 2);
    assert_eq!(schema.prop("label").unwrap().name, "label");
    assert!(schema.prop("tone").unwrap().optional);
    assert!(schema.prop("missing").is_none());
    assert!(ComponentProps::new(Vec::new()).props().is_empty());
}
