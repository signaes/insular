use super::*;

use std::borrow::Cow;

use insular_core::expr::Expr;

#[test]
fn value_text_renders_value_as_text() {
    assert_eq!(value_text(&Value::Int(12)), "12");
    assert_eq!(value_text(&Value::Null), "");
}

#[test]
fn eval_path_resolves_identifier_and_index_segments() {
    let mut props = Props::new();
    props.insert(
        "items".to_string(),
        Value::List(vec![Value::from("zero"), Value::from("one")]),
    );

    assert_eq!(
        eval_path(&["items", "1"], &props, &Props::new()),
        Value::from("one")
    );
    assert_eq!(eval_path(&["missing"], &props, &Props::new()), Value::Null);
}

#[test]
fn render_nodes_joins_rendered_nodes() {
    let nodes = vec![
        Node::Text(Cow::Borrowed("a")),
        Node::Element(Element::new("b")),
        Node::Raw(Cow::Borrowed("<i>")),
    ];
    assert_eq!(render_nodes(&nodes), "a<b></b><i>");
}

#[test]
fn reexported_eval_expr_evaluates_literal() {
    let value = eval_expr(
        &Expr::Literal(Value::Bool(true)),
        &Props::new(),
        &Props::new(),
    );
    assert_eq!(value, Value::Bool(true));
}
