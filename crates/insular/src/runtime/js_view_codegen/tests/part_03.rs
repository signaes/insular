use super::js::js_key;
use super::*;
use crate::runtime::js_view_codegen::expr::expr_to_js;
use crate::runtime::js_view_codegen::props::write_props;
use insular_core::template::ast::{SaltAction, ScopeKind};
use std::path::PathBuf;

fn ast_template(roots: Vec<Node>) -> Template {
    Template {
        origin: PathBuf::from("components/test.html"),
        roots,
        imports: BTreeMap::new(),
        props: Vec::new(),
    }
}

fn element(name: &str, directives: Vec<Directive>, children: Vec<Node>) -> Element {
    Element {
        name: name.to_string(),
        local_name: name.to_string(),
        directives,
        salt: Vec::new(),
        attributes: Vec::new(),
        children,
    }
}

fn expr(source: &str) -> Expr {
    insular_core::expr::parse(source).unwrap()
}

#[test]
fn expr_to_js_covers_operators_calls_and_literals() {
    let scope = Scope::default();
    let cases = [
        ("a == b", "equal(get(model, \"a\"), get(model, \"b\"))"),
        ("a != b", "not(equal(get(model, \"a\"), get(model, \"b\")))"),
        ("a < b", "less(get(model, \"a\"), get(model, \"b\"))"),
        ("a <= b", "lessEqual(get(model, \"a\"), get(model, \"b\"))"),
        ("a > b", "greater(get(model, \"a\"), get(model, \"b\"))"),
        (
            "a >= b",
            "greaterEqual(get(model, \"a\"), get(model, \"b\"))",
        ),
        ("a ?? b", "coalesce(get(model, \"a\"), get(model, \"b\"))"),
        ("fixed('x', 2)", "call_fixed(\"x\", 2)"),
        ("items[1].name", "get(model, \"items.1.name\")"),
        (
            "a ? 'yes' : 'no'",
            "conditional(get(model, \"a\"), \"yes\", \"no\")",
        ),
        ("['a', b]", "[\"a\", get(model, \"b\")]"),
        ("{ b: 1, 'a': c }", "{ a: get(model, \"c\"), b: 1 }"),
        ("[]", "[]"),
        ("{}", "{  }"),
    ];
    for (source, expected) in cases {
        assert_eq!(expr_to_js(&expr(source), &scope), expected, "{source}");
    }

    assert_eq!(
        expr_to_js(&Expr::Path(vec![PathSegment::Index(0)]), &scope),
        "null"
    );

    let literal_cases = [
        (Value::Null, "null"),
        (Value::Bool(true), "true"),
        (Value::Bool(false), "false"),
        (Value::Int(3), "3"),
        (Value::Float(1.5), "1.5"),
        (Value::from("s"), "\"s\""),
        (
            Value::List(vec![Value::Int(1), Value::from("x")]),
            "[1, \"x\"]",
        ),
        (
            Value::Map(BTreeMap::from([("k".to_string(), Value::Int(1))])),
            "{ k: 1 }",
        ),
    ];
    for (value, expected) in literal_cases {
        assert_eq!(expr_to_js(&Expr::Literal(value), &scope), expected);
    }
}

#[test]
fn codegen_handles_class_normalization_and_conditional_arrays_objects() {
    let template = analyze_component(
        r#"<div class="{{ ['panel', active && 'panel--open', { 'is-open': active }] }}" aria-expanded="{{ active ? 'true' : 'false' }}">{{ active ? 'Open' : 'Closed' }}<p class="pre {{ ['a', 'b'] }} post"></p></div>"#,
    );
    let js = generate_view(&template).unwrap();
    assert!(
        js.contains(
            "class: normalizeClass([\"panel\", and(get(model, \"active\"), \"panel--open\"), { \"is-open\": get(model, \"active\") }])"
        ),
        "{js}"
    );
    assert!(
        js.contains(
            "\"aria-expanded\": attrValue(conditional(get(model, \"active\"), \"true\", \"false\"))"
        ),
        "{js}"
    );
    assert!(
        js.contains("concat(conditional(get(model, \"active\"), \"Open\", \"Closed\"))"),
        "{js}"
    );
}

#[test]
fn write_props_covers_empty_and_every_attribute_shape() {
    let scope = Scope::default();
    let mut out = String::new();
    write_props(&mut out, &[], &[], &scope).unwrap();
    assert_eq!(out, "{}");

    let attributes = vec![
        Attribute {
            name: "data-empty".to_string(),
            value: Vec::new(),
        },
        Attribute {
            name: "1bad".to_string(),
            value: vec![AttrChunk::Static(String::new())],
        },
        Attribute {
            name: "title".to_string(),
            value: vec![AttrChunk::Static("hi".to_string())],
        },
        Attribute {
            name: "data-expr".to_string(),
            value: vec![AttrChunk::Expr(expr("a"))],
        },
        Attribute {
            name: "data-mixed".to_string(),
            value: vec![
                AttrChunk::Static("pre-".to_string()),
                AttrChunk::Expr(expr("b")),
                AttrChunk::Static("-post".to_string()),
            ],
        },
    ];
    let mut out = String::new();
    write_props(&mut out, &attributes, &[], &scope).unwrap();
    assert!(out.contains("\"data-empty\": true"), "{out}");
    assert!(out.contains("\"1bad\": true"), "{out}");
    assert!(out.contains("title: \"hi\""), "{out}");
    assert!(
        out.contains("\"data-expr\": attrValue(get(model, \"a\"))"),
        "{out}"
    );
    assert!(
        out.contains("\"data-mixed\": concat(\"pre-\", get(model, \"b\"), \"-post\")"),
        "{out}"
    );
}

#[test]
fn write_props_covers_salt_bindings_and_all_arg_kinds() {
    let scope = Scope::default();
    let modifiers_only = SaltBinding {
        event: "click".to_string(),
        modifiers: vec!["prevent".to_string()],
        filters: vec!["enter".to_string()],
        action: None,
    };
    let full = SaltBinding {
        event: "click".to_string(),
        modifiers: Vec::new(),
        filters: Vec::new(),
        action: Some(SaltAction {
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
        }),
    };

    let mut out = String::new();
    write_props(&mut out, &[], &[modifiers_only], &scope).unwrap();
    assert!(out.contains("\"data-insular-salt-click\""), "{out}");
    assert!(out.contains("prevent"), "{out}");

    let attributes = vec![Attribute {
        name: "class".to_string(),
        value: vec![AttrChunk::Static("x".to_string())],
    }];
    let mut out = String::new();
    write_props(&mut out, &attributes, &[full], &scope).unwrap();
    assert!(
        out.contains("class: \"x\", \"data-insular-salt-click\""),
        "{out}"
    );
    assert!(out.contains("parent"), "{out}");
    assert!(out.contains("closest"), "{out}");
    assert!(out.contains("selector"), "{out}");
    assert!(out.contains("children"), "{out}");
    assert!(out.contains("siblings"), "{out}");
}

#[test]
fn generate_view_rejects_unsupported_nodes() {
    let cases = [
        (Node::Comment("c".to_string()), "comment"),
        (Node::Doctype("html".to_string()), "doctype"),
        (
            Node::Raw(mrk::Node::Text(std::borrow::Cow::Borrowed("raw"))),
            "raw mrk node",
        ),
        (
            Node::Element(element("template", Vec::new(), Vec::new())),
            "template fragment",
        ),
    ];
    for (node, expected) in cases {
        let template = ast_template(vec![node]);
        let err = generate_view(&template).unwrap_err();
        assert_eq!(err, JsCodegenError::UnsupportedNode { what: expected });
    }
}

#[test]
fn generate_view_rejects_island_component_invocation() {
    let dir = std::env::temp_dir().join(format!(
        "insular_codegen_island_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("counter.html"), "<span></span>").unwrap();
    let test_path = dir.join("test.html");
    std::fs::write(
        &test_path,
        "<link rel=\"insular-import\" href=\"./counter.html\"><p><counter :island=\"counter\"></counter></p>",
    )
    .unwrap();
    let template = analyze(&std::fs::read_to_string(&test_path).unwrap(), &test_path).unwrap();
    let err = generate_view(&template).unwrap_err();
    assert_eq!(
        err,
        JsCodegenError::UnsupportedNode {
            what: "island component invocation"
        }
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn children_cover_empty_text_chain_without_else_and_mixed_directives() {
    let mut out = String::new();
    super::super::children::write_text(&mut out, &[], &Scope::default()).unwrap();
    assert_eq!(out, "\"\"");

    let chain = analyze_component("<div><p :if=\"a\">A</p><p :else-if=\"b\">B</p></div>");
    let js = generate_view(&chain).unwrap();
    assert!(js.contains("  : null"), "{js}");

    let mixed = ast_template(vec![Node::Element(element(
        "div",
        Vec::new(),
        vec![Node::Element(element(
            "p",
            vec![
                Directive::Html(expr("trusted")),
                Directive::If(expr("show")),
            ],
            vec![Node::Text(vec![TextChunk::Static("A".to_string())])],
        ))],
    ))]);
    let js = generate_view(&mixed).unwrap();
    assert!(js.contains("raw(get(model, \"trusted\"))"), "{js}");
}

#[test]
fn generate_view_emits_motion_vnode_calls_and_directives() {
    let template = analyze_component(
        r#"<link rel="insular-import" href="insular:motion"><motion as="div" initial="{{ { opacity: 0 } }}" animate="{{ { opacity: 1 } }}" class="card"><p>{{ label }}</p></motion>"#,
    );
    let js = generate_view(&template).unwrap();
    assert!(js.contains("motionVNode("), "{js}");
    assert!(js.contains("initial: { opacity: 0 }"), "{js}");
    assert!(js.contains("animate: { opacity: 1 }"), "{js}");
    assert!(js.contains("class: \"card\""), "{js}");
    assert!(
        js.contains("h(\"p\", {}, concat(get(model, \"label\")))"),
        "{js}"
    );
    assert!(js.contains("motionVNode,"), "{js}");

    let conditional = analyze_component(
        r#"<link rel="insular-import" href="insular:motion"><div><motion :if="show" initial="{{ { opacity: 0 } }}">A</motion><motion :each="(item, i) in items" :if="active" animate="{{ { opacity: 1 } }}">{{ i }}:{{ item }}</motion></div>"#,
    );
    let js = generate_view(&conditional).unwrap();
    assert!(
        js.contains("truthy(get(model, \"show\")) ? motionVNode("),
        "{js}"
    );
    assert!(js.contains("toList(get(model, \"items\")).map((item, i) => truthy(get(model, \"active\")) ? motionVNode("), "{js}");
}

#[test]
fn generate_view_covers_motion_prop_and_forwarded_value_shapes() {
    let plain = analyze_component(
        r#"<link rel="insular-import" href="insular:motion"><motion>Hi</motion>"#,
    );
    let js = generate_view(&plain).unwrap();
    assert!(js.contains("return motionVNode({}, \"Hi\")"), "{js}");

    let shapes = analyze_component(
        r#"<link rel="insular-import" href="insular:motion"><div><motion animate as="" data-empty data-blank="" data-bare class="{{ ['a', 'b'] }}" id="{{ id }}" data-x="pre-{{ id }}-post" initial="pre-{{ id }}"></motion><motion class="pre-{{ id }} post" data-y="pre-{{ id }}"></motion><motion :each="item in items" initial="{{ { opacity: 0 } }}">{{ item }}</motion><motion :each="item in items" :if="active">A</motion></div>"#,
    );
    let js = generate_view(&shapes).unwrap();
    assert!(js.contains("animate: true"), "{js}");
    assert!(js.contains("as: true") || js.contains("as: \"\""), "{js}");
    assert!(js.contains("\"data-empty\": true"), "{js}");
    assert!(js.contains("\"data-blank\": true"), "{js}");
    assert!(js.contains("\"data-bare\": true"), "{js}");
    assert!(js.contains("class: normalizeClass([\"a\", \"b\"])"), "{js}");
    assert!(js.contains("id: attrValue(get(model, \"id\"))"), "{js}");
    assert!(
        js.contains("\"data-x\": concat(\"pre-\", get(model, \"id\"), \"-post\")"),
        "{js}"
    );
    assert!(
        js.contains("initial: concat(\"pre-\", get(model, \"id\"))"),
        "{js}"
    );
    assert!(
        js.contains("class: concat(\"pre-\", normalizeClass(get(model, \"id\")), \" post\")"),
        "{js}"
    );
    assert!(
        js.contains("\"data-y\": concat(\"pre-\", get(model, \"id\"))"),
        "{js}"
    );
    assert!(
        js.contains("toList(get(model, \"items\")).map((item, _i) => motionVNode("),
        "{js}"
    );
    assert!(
        js.contains("map((item, _i) => truthy(get(model, \"active\")) ? motionVNode("),
        "{js}"
    );
}

#[test]
fn generate_view_detects_motion_in_named_slots_and_rejects_component() {
    let dir = std::env::temp_dir().join(format!(
        "insular_codegen_motion_slots_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("card.html"), "<slot name=\"footer\"></slot>").unwrap();
    let test_path = dir.join("test.html");
    std::fs::write(
        &test_path,
        "<link rel=\"insular-import\" href=\"./card.html\"><link rel=\"insular-import\" href=\"insular:motion\"><card><template slot=\"footer\"><motion>Hi</motion></template></card>",
    )
    .unwrap();
    let template = analyze(&std::fs::read_to_string(&test_path).unwrap(), &test_path).unwrap();
    let err = generate_view(&template).unwrap_err();
    assert_eq!(
        err,
        JsCodegenError::UnsupportedNode {
            what: "component invocation"
        }
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn js_helpers_escape_all_control_characters_and_invalid_keys() {
    assert_eq!(
        js_string_literal("a\\b\n\r\t\u{0008}\u{000C}\u{0001}"),
        "\"a\\\\b\\n\\r\\t\\b\\f\\u0001\""
    );
    assert_eq!(js_key("1bad"), "\"1bad\"");
    assert_eq!(js_key("ok_1"), "ok_1");
    assert_eq!(js_key("__proto__"), "[\"__proto__\"]");
    assert_eq!(
        JsCodegenError::UnsupportedNode { what: "x" }.to_string(),
        "unsupported for JS view codegen: x"
    );
}

#[test]
fn proto_keys_generate_computed_own_properties() {
    let scope = Scope::default();
    assert_eq!(
        expr_to_js(&expr("{ '__proto__': a, active: true }"), &scope),
        "{ [\"__proto__\"]: get(model, \"a\"), active: true }"
    );
    assert_eq!(
        expr_to_js(
            &Expr::Literal(Value::Map(BTreeMap::from([(
                "__proto__".to_string(),
                Value::Bool(true)
            )]))),
            &scope
        ),
        "{ [\"__proto__\"]: true }"
    );

    let template = analyze_component(
        r#"<div class="{{ { '__proto__': active, active: true } }}" data-config="{{ { '__proto__': active } }}"></div>"#,
    );
    let js = generate_view(&template).unwrap();
    assert!(
        js.contains(
            "class: normalizeClass({ [\"__proto__\"]: get(model, \"active\"), active: true })"
        ),
        "{js}"
    );
    assert!(
        js.contains("[\"__proto__\"]: get(model, \"active\")"),
        "{js}"
    );
}
