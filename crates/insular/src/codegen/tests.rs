use super::*;

use insular_core::expr::{Expr, PathSegment};
use insular_core::template::salt::ast::{SaltAction, SaltBinding};

fn attr_chunks_static(value: &str) -> Vec<AttrChunk> {
    vec![AttrChunk::Static(value.to_string())]
}

fn expr_path(name: &str) -> Expr {
    Expr::Path(vec![PathSegment::Ident(name.to_string())])
}

#[test]
fn value_to_prop_type_covers_every_value_shape() {
    let mut map = BTreeMap::new();
    map.insert("k".to_string(), Value::Int(2));

    let cases = vec![
        (Value::Null, mrk_components::PropType::Null),
        (Value::Bool(true), mrk_components::PropType::Bool(true)),
        (
            Value::Int(7),
            mrk_components::PropType::Number(mrk_components::Number::int("7")),
        ),
        (
            Value::Float(1.5),
            mrk_components::PropType::Number(mrk_components::Number::float("1.5")),
        ),
        (
            Value::from("s"),
            mrk_components::PropType::String(Cow::Borrowed("s")),
        ),
        (
            Value::List(vec![Value::Int(1)]),
            mrk_components::PropType::List(vec![mrk_components::PropType::Number(
                mrk_components::Number::int("1"),
            )]),
        ),
    ];

    for (value, expected) in cases {
        assert_eq!(value_to_prop_type(&value), expected);
    }

    let dictionary = value_to_prop_type(&Value::Map(map));
    let mrk_components::PropType::Dictionary(entries) = dictionary else {
        panic!("expected dictionary");
    };
    assert_eq!(
        entries.get("k"),
        Some(&mrk_components::PropType::Number(
            mrk_components::Number::int("2")
        ))
    );
}

#[test]
fn render_nodes_renders_every_node() {
    let nodes = vec![
        Node::Text(Cow::Borrowed("a")),
        Node::Raw(Cow::Borrowed("<b>")),
        Node::Element(Element::new("span")),
    ];
    assert_eq!(render_nodes(&nodes), "a<b><span></span>");
}

#[test]
fn eval_expr_delegates_to_core() {
    let mut props = Props::new();
    props.insert("x".to_string(), Value::Int(3));
    assert_eq!(
        eval_expr(&expr_path("x"), &props, &Props::new()),
        Value::Int(3)
    );
}

#[test]
fn render_text_string_escapes_all_special_characters() {
    let mut props = Props::new();
    props.insert("v".to_string(), Value::from("&<>\"'x"));
    let chunks = vec![
        TextChunk::Static("pre".to_string()),
        TextChunk::Expr(expr_path("v")),
    ];
    assert_eq!(
        render_text_string(&chunks, &props, &Props::new()),
        "pre&amp;&lt;&gt;&quot;&#x27;x"
    );
}

#[test]
fn render_text_node_returns_none_only_for_empty_static_text() {
    let props = Props::new();
    let locals = Props::new();

    let empty_static = vec![TextChunk::Static(String::new())];
    assert!(render_text_node(&empty_static, &props, &locals).is_none());

    let static_text = vec![TextChunk::Static("hi".to_string())];
    assert_eq!(
        render_text_node(&static_text, &props, &locals),
        Some(Node::Text(Cow::Owned("hi".to_string())))
    );

    let empty_expr = vec![TextChunk::Expr(Expr::Literal(Value::Null))];
    assert_eq!(
        render_text_node(&empty_expr, &props, &locals),
        Some(Node::Text(Cow::Owned(String::new())))
    );
}

#[test]
fn render_attribute_handles_empty_bare_static_expr_and_mixed_chunks() {
    let mut props = Props::new();
    props.insert("v".to_string(), Value::from("a&b"));
    let locals = Props::new();

    assert_eq!(render_attribute("x", &[], &props, &locals), None);
    assert_eq!(
        render_attribute("disabled", &attr_chunks_static(""), &props, &locals),
        Some(Attribute::new(Cow::Borrowed("disabled")))
    );
    assert_eq!(
        render_attribute("title", &attr_chunks_static("hello"), &props, &locals),
        Some(Attribute::new(Cow::Borrowed("title")).value("hello"))
    );
    assert_eq!(
        render_attribute(
            "data-x",
            &[AttrChunk::Expr(expr_path("v"))],
            &props,
            &locals
        ),
        Some(Attribute::new(Cow::Borrowed("data-x")).value("a&b"))
    );

    let mixed = vec![
        AttrChunk::Static("pre-".to_string()),
        AttrChunk::Expr(expr_path("v")),
    ];
    assert_eq!(
        render_attribute("data-x", &mixed, &props, &locals),
        Some(Attribute::new(Cow::Borrowed("data-x")).value("pre-a&amp;b"))
    );
}

#[test]
fn value_to_attribute_covers_every_value_shape() {
    let mut map = BTreeMap::new();
    map.insert("a".to_string(), Value::Int(1));

    assert_eq!(value_to_attribute("x", &Value::Null), None);
    assert_eq!(value_to_attribute("x", &Value::Bool(false)), None);
    assert_eq!(
        value_to_attribute("x", &Value::Bool(true)),
        Some(Attribute::new(Cow::Borrowed("x")))
    );
    assert_eq!(
        value_to_attribute("x", &Value::Int(-4)),
        Some(Attribute::new(Cow::Borrowed("x")).value("-4"))
    );
    assert_eq!(
        value_to_attribute("x", &Value::Float(2.5)),
        Some(Attribute::new(Cow::Borrowed("x")).value("2.5"))
    );
    assert_eq!(
        value_to_attribute("x", &Value::from("s")),
        Some(Attribute::new(Cow::Borrowed("x")).value("s"))
    );
    assert_eq!(
        value_to_attribute("x", &Value::List(vec![Value::Int(1)])),
        Some(Attribute::new(Cow::Borrowed("x")).value("[1]"))
    );
    assert_eq!(
        value_to_attribute("x", &Value::Map(map)),
        Some(Attribute::new(Cow::Borrowed("x")).value("{\"a\":1}"))
    );
}

fn element_with_attrs(attrs: Vec<Attribute>) -> Element {
    let mut el = Element::new("div");
    el.attributes = attrs;
    el
}

fn forwarded(name: &str, value: Vec<AttrChunk>) -> InsularAttribute {
    InsularAttribute {
        name: name.to_string(),
        value,
    }
}

#[test]
fn apply_forwarded_skips_non_elements_and_omitted_attributes() {
    let mut nodes = vec![Node::Text(Cow::Borrowed("text"))];
    let attrs = vec![forwarded("x", attr_chunks_static("1"))];
    apply_forwarded(&mut nodes, &attrs, &Props::new(), &Props::new());
    assert_eq!(render_nodes(&nodes), "text");
}

#[test]
fn apply_forwarded_handles_bool_and_plain_key_values() {
    let mut nodes = vec![Node::Element(element_with_attrs(vec![
        Attribute::new(Cow::Borrowed("id")).value("old"),
        Attribute::new(Cow::Borrowed("hidden")),
    ]))];
    let attrs = vec![
        forwarded("id", attr_chunks_static("new")),
        forwarded("hidden", attr_chunks_static("")),
        forwarded("skip", vec![AttrChunk::Expr(Expr::Literal(Value::Null))]),
    ];
    apply_forwarded(&mut nodes, &attrs, &Props::new(), &Props::new());
    assert_eq!(render_nodes(&nodes), "<div id=\"new\" hidden></div>");
}

#[test]
fn apply_forwarded_merges_class_and_style_attributes() {
    let mut nodes = vec![
        Node::Element(element_with_attrs(vec![
            Attribute::new(Cow::Borrowed("class")).value("a"),
            Attribute::new(Cow::Borrowed("style")).value("color:red"),
        ])),
        Node::Element(element_with_attrs(vec![
            Attribute::new(Cow::Borrowed("class")),
            Attribute::new(Cow::Borrowed("style")),
        ])),
    ];
    let attrs = vec![
        forwarded("class", attr_chunks_static("b")),
        forwarded("style", attr_chunks_static("margin:0")),
    ];
    apply_forwarded(&mut nodes, &attrs, &Props::new(), &Props::new());
    assert_eq!(
        render_nodes(&nodes),
        "<div class=\"a b\" style=\"color:red; margin:0\"></div>\
         <div class=\"b\" style=\"margin:0\"></div>"
    );
}

#[test]
fn apply_island_stamps_elements_only() {
    let mut props = Props::new();
    props.insert("n".to_string(), Value::Int(1));
    let mut nodes = vec![
        Node::Text(Cow::Borrowed("t")),
        Node::Element(Element::new("div")),
    ];
    apply_island(&mut nodes, "counter", &props);
    assert_eq!(
        render_nodes(&nodes),
        "t<div data-insular-island=\"counter\" data-insular-props=\"{&quot;n&quot;:1}\"></div>"
    );
}

#[test]
fn apply_component_stamp_sets_tag_and_merges_scope_class() {
    let mut nodes = vec![
        Node::Text(Cow::Borrowed("t")),
        Node::Element(element_with_attrs(vec![
            Attribute::new(Cow::Borrowed("class")).value("existing"),
        ])),
        Node::Element(element_with_attrs(vec![Attribute::new(Cow::Borrowed(
            "class",
        ))])),
        Node::Element(Element::new("span")),
    ];
    apply_component_stamp(&mut nodes, "card", Some("scope-1"));
    assert_eq!(
        render_nodes(&nodes),
        "t<div data-insular-component=\"card\" class=\"existing scope-1\"></div>\
         <div data-insular-component=\"card\" class=\"scope-1\"></div>\
         <span data-insular-component=\"card\" class=\"scope-1\"></span>"
    );

    let mut plain = vec![Node::Element(Element::new("div"))];
    apply_component_stamp(&mut plain, "card", None);
    assert_eq!(
        render_nodes(&plain),
        "<div data-insular-component=\"card\"></div>"
    );
}

#[test]
fn bridge_directive_value_handles_empty_object_and_target() {
    assert_eq!(bridge_directive_value("   "), "{}");
    assert_eq!(bridge_directive_value(" {\"a\":1} "), "{\"a\":1}");
    assert_eq!(
        bridge_directive_value(" #target "),
        "{\"target\":\"#target\"}"
    );
}

fn binding(modifiers: &[&str], filters: &[&str], action: Option<SaltAction>) -> SaltBinding {
    SaltBinding {
        event: "click".to_string(),
        modifiers: modifiers.iter().map(|s| s.to_string()).collect(),
        filters: filters.iter().map(|s| s.to_string()).collect(),
        action,
    }
}

#[test]
fn salt_binding_value_without_action() {
    let value = salt_binding_value(&binding(&["prevent"], &["enter"], None));
    assert_eq!(value, "{\"a\":[],\"f\":[\"enter\"],\"m\":[\"prevent\"]}");
}

#[test]
fn salt_binding_value_with_every_arg_kind() {
    let action = SaltAction {
        name: "send".to_string(),
        args: vec![
            SaltArg::String("s".to_string()),
            SaltArg::Strings(vec!["a".to_string(), "b".to_string()]),
            SaltArg::Object("{\"k\":1}".to_string()),
            SaltArg::Scope {
                kind: ScopeKind::Parent,
                selector: None,
            },
            SaltArg::Scope {
                kind: ScopeKind::Closest,
                selector: Some(".x".to_string()),
            },
            SaltArg::Scope {
                kind: ScopeKind::Children,
                selector: None,
            },
            SaltArg::Scope {
                kind: ScopeKind::Siblings,
                selector: None,
            },
        ],
    };
    let value = salt_binding_value(&binding(&[], &[], Some(action)));
    assert_eq!(
        value,
        "{\"a\":[\"send\",\"s\",[\"a\",\"b\"],\"{\\\"k\\\":1}\",\
         {\"_salt_scope\":{\"kind\":\"parent\"}},\
         {\"_salt_scope\":{\"kind\":\"closest\",\"selector\":\".x\"}},\
         {\"_salt_scope\":{\"kind\":\"children\"}},\
         {\"_salt_scope\":{\"kind\":\"siblings\"}}],\"f\":[],\"m\":[]}"
    );
}
