//! Tests for expression tokens, naming, path helpers, and predicates.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::Value;
use insular_core::expr::{Expr as InsularExpr, PathSegment, parse};
use insular_core::template::ast::{
    AttrChunk, Attribute, ComponentDef, Directive, Element, Node, SaltAction, SaltArg, SaltBinding,
    ScopeKind, TextChunk,
};

use crate::codegen::{
    as_element, attr_chunk_tokens, branch_condition_tokens, component_path, expr_tokens,
    has_runtime_directives, is_branch_continuation, is_branch_continuation_at, is_if_lead,
    is_single_non_branch_node, needs_runtime_element, normalize_path, pascal_case, safe_ident,
    salt_binding_value, simple_path, text_chunk_tokens, value_tokens,
};

fn expression(source: &str) -> InsularExpr {
    parse(source).unwrap()
}

fn element(name: &str) -> Element {
    Element {
        name: name.to_string(),
        local_name: name.to_string(),
        directives: vec![],
        salt: vec![],
        attributes: vec![],
        children: vec![],
    }
}

fn attr(name: &str, value: Vec<AttrChunk>) -> Attribute {
    Attribute {
        name: name.to_string(),
        value,
    }
}

fn salt(event: &str, modifiers: Vec<&str>, filters: Vec<&str>) -> SaltBinding {
    SaltBinding {
        event: event.to_string(),
        modifiers: modifiers.into_iter().map(str::to_string).collect(),
        filters: filters.into_iter().map(str::to_string).collect(),
        action: None,
    }
}

fn template() -> insular_core::template::ast::Template {
    insular_core::template::ast::Template {
        origin: PathBuf::new(),
        roots: vec![],
        imports: BTreeMap::new(),
        props: vec![],
    }
}

fn component_def(path: PathBuf, tag: &str) -> ComponentDef {
    ComponentDef {
        path,
        tag: tag.to_string(),
        template: template(),
        versioned: false,
        root: PathBuf::new(),
        default_version: None,
        default_state: None,
        scope_class: None,
        builtin: None,
    }
}

#[test]
fn pascal_case_cases() {
    let cases: &[(&str, &str)] = &[
        ("my-card", "MyCard"),
        ("card", "Card"),
        ("", ""),
        ("my--card", "MyCard"),
        ("-x-", "X"),
    ];

    for (source, expected) in cases {
        assert_eq!(pascal_case(source), *expected, "source {source:?}");
    }
}

#[test]
fn safe_ident_escapes_keywords_and_sanitizes_shapes() {
    let cases: &[(&str, &str)] = &[
        ("title", "title"),
        ("user-name", "user_name"),
        ("type", "r#type"),
        ("async", "r#async"),
        ("try", "r#try"),
        ("gen", "r#gen"),
        ("self", "self_"),
        ("Self", "Self_"),
        ("super", "super_"),
        ("crate", "crate_"),
        ("_", "__"),
        ("", "prop_"),
        ("2fa", "_2fa"),
        ("2-fa", "_2_fa"),
        ("user name", "user_name"),
        ("a.b", "a_b"),
        ("r#type", "r_type"),
        ("café", "caf_"),
    ];

    for (source, expected) in cases {
        assert_eq!(safe_ident(source).to_string(), *expected, "source {source}");
    }
}

#[test]
fn normalize_path_resolves_lexical_segments() {
    let cases: &[(&str, &str)] = &[
        ("/a/./b/../c", "/a/c"),
        ("a/../../b", "b"),
        (".", ""),
        ("..", ""),
    ];

    for (source, expected) in cases {
        assert_eq!(normalize_path(Path::new(source)), PathBuf::from(expected));
    }
}

#[test]
fn component_path_cases() {
    let root = Path::new("/root");
    let cases: &[(&str, PathBuf, &str, bool)] = &[
        (
            "/root/card.html",
            PathBuf::from("/root/card.html"),
            "Card",
            false,
        ),
        (
            "/root/widgets/widget.html",
            PathBuf::from("/root/card.html"),
            "super",
            true,
        ),
        (
            "/root/card.html",
            PathBuf::from("/root/widgets/widget.html"),
            "widgets",
            false,
        ),
        (
            "/root/widgets/a.html",
            PathBuf::from("/root/widgets/b.html"),
            "B",
            false,
        ),
        (
            "/root/a.html",
            PathBuf::from("other/card.html"),
            "other",
            false,
        ),
        ("/root/a.html", PathBuf::new(), "Fallback", false),
    ];

    for (current, def_path, expected, has_prefix) in cases {
        let def = component_def(def_path.clone(), "fallback");
        let rendered = component_path(Path::new(current), root, &def).to_string();
        assert!(
            rendered.contains(expected),
            "current {current}, expected {expected}: {rendered}"
        );
        assert_eq!(rendered.contains("super"), *has_prefix, "current {current}");
    }
}

#[test]
fn runtime_directive_predicates() {
    let directives: Vec<Directive> = vec![
        Directive::If(expression("x")),
        Directive::ElseIf(expression("y")),
        Directive::Else,
        Directive::Each {
            binding: "item".to_string(),
            index: None,
            expr: expression("items"),
        },
        Directive::Html(expression("raw")),
        Directive::Island("hero".to_string()),
        Directive::Bridge("{}".to_string()),
        Directive::BridgeStream("/events".to_string()),
    ];

    for directive in directives {
        let mut el = element("div");
        el.directives.push(directive);
        assert!(has_runtime_directives(&el));
        assert!(needs_runtime_element(&el));
    }

    let mut versioned = element("div");
    versioned
        .directives
        .push(Directive::Version("1.0.0".to_string()));
    assert!(!has_runtime_directives(&versioned));
    assert!(!needs_runtime_element(&versioned));
}

#[test]
fn dynamic_content_predicates() {
    let plain = element("div");
    assert!(!needs_runtime_element(&plain));

    let mut static_attr = element("div");
    static_attr
        .attributes
        .push(attr("class", vec![AttrChunk::Static("x".to_string())]));
    assert!(!needs_runtime_element(&static_attr));

    let mut dynamic_attr = element("div");
    dynamic_attr
        .attributes
        .push(attr("class", vec![AttrChunk::Expr(expression("tone"))]));
    assert!(needs_runtime_element(&dynamic_attr));

    let mut with_salt = element("button");
    with_salt.salt.push(salt("click", vec![], vec![]));
    assert!(needs_runtime_element(&with_salt));
}

#[test]
fn branch_predicates() {
    let mut if_el = element("p");
    if_el.directives.push(Directive::If(expression("ok")));
    let if_node = Node::Element(if_el);

    let mut else_if_el = element("p");
    else_if_el
        .directives
        .push(Directive::ElseIf(expression("maybe")));
    let else_if_node = Node::Element(else_if_el);

    let mut else_el = element("p");
    else_el.directives.push(Directive::Else);
    let else_node = Node::Element(else_el);

    let text_node = Node::Text(vec![TextChunk::Static("text".to_string())]);

    assert!(as_element(&if_node).is_some());
    assert!(as_element(&text_node).is_none());
    assert!(is_if_lead(&if_node));
    assert!(!is_if_lead(&else_node));
    assert!(!is_if_lead(&text_node));
    assert!(is_branch_continuation(&else_if_node));
    assert!(is_branch_continuation(&else_node));
    assert!(!is_branch_continuation(&if_node));
    assert!(!is_branch_continuation(&text_node));

    let nodes = vec![if_node, else_if_node, else_node];
    assert!(!is_branch_continuation_at(&nodes, 0));
    assert!(is_branch_continuation_at(&nodes, 1));
    assert!(is_branch_continuation_at(&nodes, 2));
    assert!(!is_branch_continuation_at(&nodes, 3));

    assert!(!is_single_non_branch_node(&[]));
    assert!(is_single_non_branch_node(std::slice::from_ref(&text_node)));
    assert!(!is_single_non_branch_node(&[nodes[0].clone()]));
    assert!(!is_single_non_branch_node(&[text_node.clone(), text_node]));
}

#[test]
fn simple_path_cases() {
    assert_eq!(simple_path(&expression("user")), Some(("user", vec![])));
    assert_eq!(
        simple_path(&expression("user.name")),
        Some(("user", vec!["name"]))
    );
    assert_eq!(simple_path(&expression("items.0.name")), None);
    assert_eq!(simple_path(&expression(r#""literal""#)), None);
    assert_eq!(simple_path(&expression("fn()")), None);
    assert_eq!(simple_path(&InsularExpr::Path(vec![])), None);
    assert_eq!(
        simple_path(&InsularExpr::Path(vec![PathSegment::Index(0)])),
        None
    );
    assert_eq!(
        simple_path(&InsularExpr::Path(vec![
            PathSegment::Index(0),
            PathSegment::Ident("name".to_string()),
        ])),
        None
    );
}

#[test]
fn branch_condition_tokens_cases() {
    let mut else_el = element("p");
    else_el.directives.push(Directive::Else);
    assert_eq!(branch_condition_tokens(&else_el).to_string(), "true");

    let mut if_el = element("p");
    if_el.directives.push(Directive::If(expression("ok")));
    assert!(
        branch_condition_tokens(&if_el)
            .to_string()
            .contains("eval_expr")
    );

    let mut else_if_el = element("p");
    else_if_el
        .directives
        .push(Directive::ElseIf(expression("maybe")));
    assert!(
        branch_condition_tokens(&else_if_el)
            .to_string()
            .contains("eval_expr")
    );

    let mut mixed = element("p");
    mixed.directives.push(Directive::Each {
        binding: "item".to_string(),
        index: None,
        expr: expression("items"),
    });
    mixed.directives.push(Directive::If(expression("ok")));
    assert!(
        branch_condition_tokens(&mixed)
            .to_string()
            .contains("eval_expr")
    );

    assert_eq!(branch_condition_tokens(&element("p")).to_string(), "false");
}

#[test]
fn chunk_token_cases() {
    let static_text = text_chunk_tokens(&TextChunk::Static("hello".to_string())).to_string();
    assert!(static_text.contains("TextChunk :: Static"));

    let expr_text = text_chunk_tokens(&TextChunk::Expr(expression("name"))).to_string();
    assert!(expr_text.contains("TextChunk :: Expr"));

    let static_attr = attr_chunk_tokens(&AttrChunk::Static("hello".to_string())).to_string();
    assert!(static_attr.contains("AttrChunk :: Static"));

    let expr_attr = attr_chunk_tokens(&AttrChunk::Expr(expression("name"))).to_string();
    assert!(expr_attr.contains("AttrChunk :: Expr"));
}

#[test]
fn salt_binding_value_encodes_modifiers_filters_and_action() {
    let plain = salt("click", vec!["prevent-default"], vec!["esc"]);
    let decoded = insular_core::json::decode(&salt_binding_value(&plain)).unwrap();
    assert_eq!(
        decoded.get("m"),
        Some(&Value::List(vec![Value::from("prevent-default")]))
    );
    assert_eq!(
        decoded.get("f"),
        Some(&Value::List(vec![Value::from("esc")]))
    );
    assert_eq!(decoded.get("a"), Some(&Value::List(vec![])));

    let binding = SaltBinding {
        event: "click".to_string(),
        modifiers: vec!["prevent-default".to_string()],
        filters: vec!["esc".to_string()],
        action: Some(SaltAction {
            name: "toggle".to_string(),
            args: vec![
                SaltArg::String("one".to_string()),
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
                    selector: Some(".y".to_string()),
                },
                SaltArg::Scope {
                    kind: ScopeKind::Siblings,
                    selector: None,
                },
            ],
        }),
    };
    let decoded = insular_core::json::decode(&salt_binding_value(&binding)).unwrap();
    let actions = decoded.get("a").unwrap();
    assert_eq!(actions.index(0), Some(&Value::from("toggle")));
    assert_eq!(actions.index(1), Some(&Value::from("one")));
    assert_eq!(
        actions.index(2),
        Some(&Value::List(vec![Value::from("a"), Value::from("b")]))
    );
    assert_eq!(actions.index(3), Some(&Value::from("{\"k\":1}")));
    assert_eq!(actions.index(4), Some(&scope_value("parent", None)));
    assert_eq!(actions.index(5), Some(&scope_value("closest", Some(".x"))));
    assert_eq!(actions.index(6), Some(&scope_value("children", Some(".y"))));
    assert_eq!(actions.index(7), Some(&scope_value("siblings", None)));
    assert_eq!(actions.index(8), None);
}

fn scope_value(kind: &str, selector: Option<&str>) -> Value {
    let mut scope = BTreeMap::new();
    scope.insert("kind".to_string(), Value::from(kind.to_string()));
    if let Some(selector) = selector {
        scope.insert("selector".to_string(), Value::from(selector.to_string()));
    }
    let mut outer = BTreeMap::new();
    outer.insert("_salt_scope".to_string(), Value::Map(scope));
    Value::Map(outer)
}

#[test]
fn expr_tokens_cases() {
    let cases: &[(&str, &str)] = &[
        ("null", "Value :: Null"),
        ("true", "Value :: Bool"),
        ("42", "Value :: Int"),
        ("1.5", "Value :: Float"),
        (r#""hi""#, "Value :: from"),
        ("user", "Expr :: Path"),
        ("items.0.name", "PathSegment :: Index"),
        ("!x", "Expr :: Not"),
        ("a || b", "Expr :: Or"),
        ("a && b", "Expr :: And"),
        ("a == b", "Expr :: Eq"),
        ("a != b", "Expr :: Ne"),
        ("a < b", "Expr :: Lt"),
        ("a <= b", "Expr :: Le"),
        ("a > b", "Expr :: Gt"),
        ("a >= b", "Expr :: Ge"),
        ("a ?? b", "Expr :: Coalesce"),
        ("a ? b : c", "Expr :: Conditional"),
        ("['a', b]", "Expr :: Array"),
        ("{ a: b, 'c': 1 }", "Expr :: Object"),
        ("[]", "Expr :: Array"),
        ("{}", "Expr :: Object"),
        ("f(a, b)", "Expr :: Call"),
        ("f()", "Expr :: Call"),
    ];

    for (source, expected) in cases {
        let rendered = expr_tokens(&expression(source)).to_string();
        assert!(rendered.contains(expected), "source {source}: {rendered}");
    }
}

#[test]
fn value_tokens_cases() {
    let mut map = BTreeMap::new();
    map.insert("name".to_string(), Value::from("Ada"));
    map.insert("count".to_string(), Value::Int(2));

    let cases: Vec<(Value, &str)> = vec![
        (Value::Null, "Value :: Null"),
        (Value::Bool(true), "Value :: Bool"),
        (Value::Int(7), "Value :: Int"),
        (Value::Float(1.5), "Value :: Float"),
        (Value::from("hi"), "Value :: from"),
        (
            Value::List(vec![Value::Int(1), Value::from("x")]),
            "Value :: List",
        ),
        (Value::Map(map), "BTreeMap"),
    ];

    for (value, expected) in cases {
        let rendered = value_tokens(&value).to_string();
        assert!(rendered.contains(expected), "value {value:?}: {rendered}");
    }
}
