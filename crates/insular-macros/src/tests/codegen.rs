//! Tests for AST lowering, runtime helper generation, and builder output.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::expr::{Expr as InsularExpr, parse};
use insular_core::template::ast::{
    AttrChunk, Attribute, Directive, Element, Node, SaltAction, SaltArg, SaltBinding, TextChunk,
};
use insular_core::value::{Attribute as MrkAttribute, Element as MrkElement, Node as MrkNode};

use super::{TempDir, ident, write_file};
use crate::codegen::{Codegen, generate_component};
use crate::generator::generate_components_in;

fn expression(source: &str) -> InsularExpr {
    parse(source).unwrap()
}

fn codegen(root: &Path, current: &Path) -> Codegen {
    Codegen {
        root_dir: root.to_path_buf(),
        current_file: current.to_path_buf(),
        synth_count: 0,
        synth_keys: Vec::new(),
        helpers: Vec::new(),
    }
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

fn static_attr(name: &str, value: &str) -> Attribute {
    Attribute {
        name: name.to_string(),
        value: vec![AttrChunk::Static(value.to_string())],
    }
}

fn salt_binding() -> SaltBinding {
    SaltBinding {
        event: "click".to_string(),
        modifiers: vec![],
        filters: vec![],
        action: Some(SaltAction {
            name: "toggle".to_string(),
            args: vec![SaltArg::String(".menu".to_string())],
        }),
    }
}

fn raw_mrk_element() -> MrkNode {
    MrkNode::Element(MrkElement {
        name: Cow::Borrowed("div").into(),
        attributes: vec![
            MrkAttribute::new(Cow::Borrowed("disabled")),
            MrkAttribute::new(Cow::Borrowed("class")).value("card"),
        ],
        children: vec![
            MrkNode::Text(Cow::Borrowed("hi")),
            MrkNode::Raw(Cow::Owned("raw".to_string())),
        ],
    })
}

#[test]
fn generates_builders_for_rich_component_fixture() {
    let dir = TempDir::new("codegen-fixture");
    write_file(&dir, "components/empty.html", "");
    write_file(
        &dir,
        "components/static.html",
        "<!DOCTYPE html>\n<!-- note -->\n<p class=\"lead\" disabled>Hello</p>",
    );
    write_file(
        &dir,
        "components/text.html",
        "<p>{{ title }}</p>\n<p>{{ user.name }}</p>\n<p>{{ a ?? b }}</p>\n<p>Hello {{ name }}!</p>",
    );
    write_file(
        &dir,
        "components/dynamic.html",
        "<div class=\"box {{ tone }}\" @click=\"toggle('.menu', 'open')\">\n  <span>{{ user.name }}</span>\n  <em :if=\"flag\">yes</em>\n  <i :each=\"x in xs\">{{ x }}</i>\n  <b :if=\"ok\">a</b><b :else-if=\"maybe\">b</b><b :else>c</b>\n  <!-- inner comment -->\n</div>",
    );
    write_file(
        &dir,
        "components/ifchain.html",
        "<p :if=\"ok\">yes</p><p :else-if=\"maybe\">maybe</p><p :else>no</p>",
    );
    write_file(&dir, "components/single-if.html", "<p :if=\"ok\">yes</p>");
    write_file(
        &dir,
        "components/directives.html",
        "<link rel=\"insular-import\" href=\"./card.html\">\n<ul><li :each=\"(item, i) in items\">{{ item }}-{{ i }}</li></ul>\n<ul><li :each=\"item in items\">{{ item }}</li></ul>\n<div :html=\"fragment\" class=\"raw\"></div>\n<a href=\"/about\" :bridge>About</a>\n<div :bridge-stream=\"/events\"></div>\n<div :if=\"show\"><card title=\"Nested\"></card></div>",
    );
    write_file(
        &dir,
        "components/card.html",
        "<article class=\"card\">{{ title }}<slot></slot><footer><slot name=\"footer\"></slot></footer><slot>Fallback</slot></article>",
    );
    write_file(&dir, "components/scoped.html", "<div>scoped</div>");
    write_file(
        &dir,
        "components/scoped.config.json",
        r#"{"css":{"scope":"local"}}"#,
    );
    write_file(
        &dir,
        "components/caller.html",
        "<link rel=\"insular-import\" href=\"./card.html\">\n<link rel=\"insular-import\" href=\"./scoped.html\">\n<card title=\"Hi\" bare count=\"{{ n }}\" label=\"a {{ x }}\" class=\"extra\" data-x=\"1\">\n  <span>slot</span>\n  <template slot=\"footer\"><b>foot</b></template>\n</card>\n<scoped class=\"x\"></scoped>\n<card :island=\"hero\" title=\"Island\"><span>inside</span></card>\n<card title=\"Empty\"></card>",
    );
    write_file(&dir, "components/widgets/widget.html", "<div>widget</div>");
    write_file(
        &dir,
        "components/widgets/other.html",
        "<link rel=\"insular-import\" href=\"./widget.html\">\n<widget></widget>",
    );
    write_file(
        &dir,
        "components/widgets/nested.html",
        "<link rel=\"insular-import\" href=\"../card.html\">\n<card title=\"Nested\"></card>",
    );
    write_file(
        &dir,
        "components/root-caller.html",
        "<link rel=\"insular-import\" href=\"./widgets/widget.html\">\n<widget></widget>",
    );
    write_file(
        &dir,
        "components/motion.html",
        "<link rel=\"insular-import\" href=\"insular:motion\">\n<motion as=\"div\" initial=\"{{ { opacity: 0 } }}\" animate=\"{{ { opacity: 1 } }}\" while-hover=\"{{ { scale: 1.1 } }}\" class=\"card\">Hi {{ label }}</motion>",
    );

    let tokens = generate_components_in(&dir, "components", &ident("ui"), false).unwrap();
    let rendered = tokens.to_string();

    assert!(rendered.contains("pub struct Static"));
    assert!(rendered.contains("pub struct Card"));
    assert!(rendered.contains("pub mod widgets"));
    assert!(rendered.contains("__synth_0"));
    assert!(rendered.contains("render_attribute"));
    assert!(rendered.contains("apply_island"));
    assert!(rendered.contains("apply_component_stamp"));
    assert!(rendered.contains("data-insular-salt-click"));
    assert!(rendered.contains("insular-component-scope-"));
    assert!(rendered.contains("render_element"), "{rendered}");
    assert!(rendered.contains("motion"), "{rendered}");
}

#[test]
fn builder_paths_outside_manifest_use_absolute_include() {
    let manifest = TempDir::new("builder-manifest");
    let outside = TempDir::new("builder-outside");
    let path = outside.join("card.html");
    let source = "<p>{{ title }}</p>";
    std::fs::write(&path, source).unwrap();
    let template: insular_core::template::ast::Template =
        insular_core::Template::parse(source, &path).unwrap().into();

    let rendered = generate_component(&manifest, &outside, &path, &template).to_string();
    assert!(rendered.contains("include_str !"));
    assert!(!rendered.contains("concat !"));
    assert!(rendered.contains("Card"));
}

#[test]
fn lower_nodes_handles_empty_single_and_multiple_roots() {
    let mut cx = codegen(Path::new("/root"), Path::new("/root/card.html"));
    let empty = cx.lower_nodes(&[]).to_string();
    assert!(empty.contains("Expr :: List"));

    let single = cx
        .lower_nodes(&[Node::Text(vec![TextChunk::Static("hi".to_string())])])
        .to_string();
    assert!(single.contains("Expr :: Text"));

    let multiple = cx
        .lower_nodes(&[
            Node::Text(vec![TextChunk::Static("a".to_string())]),
            Node::Text(vec![TextChunk::Static("b".to_string())]),
        ])
        .to_string();
    assert!(multiple.contains("Expr :: List"));
}

#[test]
fn lower_nodes_skips_orphan_branch_continuations() {
    let mut else_el = element("p");
    else_el.directives.push(Directive::Else);
    let mut cx = codegen(Path::new("/root"), Path::new("/root/card.html"));

    let rendered = cx
        .lower_nodes(&[
            Node::Element(else_el),
            Node::Text(vec![TextChunk::Static("after".to_string())]),
        ])
        .to_string();
    assert!(rendered.contains("after"));
}

#[test]
fn lower_text_handles_empty_and_all_chunk_shapes() {
    let mut cx = codegen(Path::new("/root"), Path::new("/root/card.html"));
    assert!(cx.lower_text(&[]).to_string().contains("Expr :: List"));
    assert!(
        cx.lower_text(&[TextChunk::Static("hi".to_string())])
            .to_string()
            .contains("Expr :: Text")
    );
    assert!(
        cx.lower_text(&[TextChunk::Expr(expression("title"))])
            .to_string()
            .contains("Expr :: Prop")
    );
    assert!(
        cx.lower_text(&[TextChunk::Expr(expression("user.name"))])
            .to_string()
            .contains("Expr :: Eval")
    );
    let fallback = cx.lower_text(&[TextChunk::Expr(expression("a ?? b"))]);
    assert!(fallback.to_string().contains("Expr :: Eval"));
    assert!(
        cx.helpers
            .iter()
            .any(|helper| helper.to_string().contains("render_text_string"))
    );

    let mut cx = codegen(Path::new("/root"), Path::new("/root/card.html"));
    let multi = cx.lower_text(&[
        TextChunk::Static("Hello ".to_string()),
        TextChunk::Expr(expression("name")),
    ]);
    assert!(multi.to_string().contains("Expr :: Eval"));
    assert!(
        cx.helpers
            .iter()
            .any(|helper| helper.to_string().contains("render_text_string"))
    );
}

#[test]
fn lower_attribute_handles_static_dynamic_and_fallback_shapes() {
    let cases: Vec<(Vec<AttrChunk>, &str)> = vec![
        (vec![], "Attribute :: new"),
        (vec![AttrChunk::Static(String::new())], "Attribute :: new"),
        (vec![AttrChunk::Static("x".to_string())], "x"),
        (vec![AttrChunk::Expr(expression("tone"))], "Expr :: Prop"),
        (
            vec![AttrChunk::Expr(expression("user.name"))],
            "Expr :: Eval",
        ),
        (vec![AttrChunk::Expr(expression("a ?? b"))], "Expr :: Prop"),
        (
            vec![
                AttrChunk::Static("a ".to_string()),
                AttrChunk::Expr(expression("tone")),
            ],
            "Expr :: Prop",
        ),
    ];

    for (chunks, expected) in cases {
        let mut cx = codegen(Path::new("/root"), Path::new("/root/card.html"));
        let rendered = cx.lower_attribute("class", &chunks).to_string();
        assert!(
            rendered.contains(expected),
            "expected {expected}: {rendered}"
        );
    }

    let mut cx = codegen(Path::new("/root"), Path::new("/root/card.html"));
    cx.lower_attribute("class", &[AttrChunk::Expr(expression("a ?? b"))]);
    assert!(
        cx.helpers
            .iter()
            .any(|helper| helper.to_string().contains("render_attribute"))
    );

    let mut cx = codegen(Path::new("/root"), Path::new("/root/card.html"));
    cx.lower_attribute(
        "class",
        &[
            AttrChunk::Static("a ".to_string()),
            AttrChunk::Expr(expression("tone")),
        ],
    );
    assert!(
        cx.helpers
            .iter()
            .any(|helper| helper.to_string().contains("render_attribute"))
    );
}

#[test]
fn lower_element_handles_slot_name_shapes() {
    let mut cx = codegen(Path::new("/root"), Path::new("/root/card.html"));
    let mut slot = element("slot");
    slot.attributes.push(Attribute {
        name: "name".to_string(),
        value: vec![AttrChunk::Expr(expression("slot_name"))],
    });
    slot.children
        .push(Node::Text(vec![TextChunk::Static("fallback".to_string())]));
    let dynamic = cx.lower_element(&slot).to_string();
    assert!(dynamic.contains("Expr :: Slot"));
    assert!(dynamic.contains("None"));

    let mut named = element("slot");
    named.attributes.push(static_attr("name", "header"));
    let static_named = cx.lower_element(&named).to_string();
    assert!(static_named.contains("Some"));
    assert!(static_named.contains("header"));
}

#[test]
fn raw_nodes_and_runtime_helpers_cover_mrk_variants() {
    let mut cx = codegen(Path::new("/root"), Path::new("/root/card.html"));
    let lowered = cx
        .lower_nodes(&[
            Node::Raw(raw_mrk_element()),
            Node::Raw(MrkNode::Text(Cow::Borrowed("borrowed"))),
            Node::Raw(MrkNode::Raw(Cow::Owned("owned".to_string()))),
        ])
        .to_string();
    assert!(lowered.contains("Expr :: Wrap"));
    assert!(lowered.contains("Expr :: Text"));
    assert!(lowered.contains("Expr :: Raw"));

    let raw_node = Node::Raw(raw_mrk_element());
    let runtime_raw = cx.render_node_runtime(&raw_node).to_string();
    assert!(runtime_raw.contains("Node :: Element"));

    let doctype = cx
        .render_node_runtime(&Node::Doctype("html".to_string()))
        .to_string();
    assert!(doctype.contains("Node :: Raw"));

    let comment = cx
        .render_node_runtime(&Node::Comment("note".to_string()))
        .to_string();
    assert!(comment.contains("note"));

    let cases: Vec<(MrkNode, &str)> = vec![
        (MrkNode::Text(Cow::Borrowed("hi")), "Cow :: Borrowed"),
        (MrkNode::Text(Cow::Owned("hi".to_string())), "Cow :: Owned"),
        (MrkNode::Raw(Cow::Borrowed("raw")), "Cow :: Borrowed"),
        (MrkNode::Raw(Cow::Owned("raw".to_string())), "Cow :: Owned"),
        (raw_mrk_element(), "Node :: Element"),
    ];
    let immutable = codegen(Path::new("/root"), Path::new("/root/card.html"));
    for (node, expected) in cases {
        let rendered = immutable.render_mrk_node(&node).to_string();
        assert!(
            rendered.contains(expected),
            "expected {expected}: {rendered}"
        );
    }
}

#[test]
fn runtime_nodes_handle_empty_orphans_and_branch_chains() {
    let mut cx = codegen(Path::new("/root"), Path::new("/root/card.html"));
    assert!(
        cx.render_nodes_runtime(&[])
            .to_string()
            .contains("Vec :: new")
    );

    let mut else_el = element("p");
    else_el.directives.push(Directive::Else);
    let orphan = cx
        .render_nodes_runtime(&[
            Node::Element(else_el),
            Node::Text(vec![TextChunk::Static("after".to_string())]),
        ])
        .to_string();
    assert!(orphan.contains("__acc"));

    let mut lead = element("p");
    lead.directives.push(Directive::If(expression("ok")));
    let mut next = element("p");
    next.directives.push(Directive::ElseIf(expression("maybe")));
    let mut last = element("p");
    last.directives.push(Directive::Else);
    let inline = cx
        .render_nodes_runtime(&[
            Node::Element(lead),
            Node::Element(next),
            Node::Element(last),
        ])
        .to_string();
    assert!(inline.contains("__branch"));
    assert!(inline.contains("else"));
}

#[test]
fn branch_runtime_without_condition_returns_empty_list() {
    let mut cx = codegen(Path::new("/root"), Path::new("/root/card.html"));
    let rendered = cx.build_branch_runtime(&element("div")).to_string();
    assert!(rendered.contains("Vec :: new"));
}

#[test]
fn branch_runtime_finds_condition_after_other_directives() {
    let mut cx = codegen(Path::new("/root"), Path::new("/root/card.html"));
    let mut el = element("p");
    el.directives.push(Directive::Each {
        binding: "item".to_string(),
        index: None,
        expr: expression("items"),
    });
    el.directives.push(Directive::If(expression("ok")));
    let rendered = cx.build_branch_runtime(&el).to_string();
    assert!(rendered.contains("eval_expr"));
    assert!(rendered.contains("is_truthy"));
}

#[test]
fn html_and_island_runtime_include_attrs_salt_and_children() {
    let mut cx = codegen(Path::new("/root"), Path::new("/root/card.html"));

    let mut html_el = element("div");
    html_el.directives.push(Directive::Html(expression("raw")));
    html_el.attributes.push(static_attr("class", "raw"));
    html_el.salt.push(salt_binding());
    html_el
        .children
        .push(Node::Text(vec![TextChunk::Static("child".to_string())]));
    let expr = expression("raw");
    let html = cx.build_html_runtime(&html_el, &expr).to_string();
    assert!(html.contains("eval_expr"));
    assert!(html.contains("data-insular-salt-click"));

    let mut island_el = element("div");
    island_el
        .directives
        .push(Directive::Island("hero".to_string()));
    island_el.attributes.push(static_attr("id", "app"));
    island_el.salt.push(salt_binding());
    island_el
        .children
        .push(Node::Text(vec![TextChunk::Static("kid".to_string())]));
    let island = cx.build_element_runtime(&island_el).to_string();
    assert!(island.contains("apply_island"));
    assert!(island.contains("data-insular-salt-click"));
}

#[test]
fn component_helper_covers_scope_and_island_branches() {
    let dir = TempDir::new("component-helper");
    write_file(&dir, "card.html", "<p>{{ title }}</p>");
    let origin = dir.join("page.html");
    let source = "<link rel=\"insular-import\" href=\"./card.html\">\n<card title=\"Hi\" class=\"x\"></card>";
    let template: insular_core::template::ast::Template =
        insular_core::Template::parse(source, &origin)
            .unwrap()
            .into();
    let rendered = generate_component(&dir, &dir, &origin, &template).to_string();
    assert!(rendered.contains("apply_forwarded"));
    assert!(rendered.contains("apply_component_stamp"));
}

#[test]
fn empty_component_builder_defaults_are_generated() {
    let dir = TempDir::new("empty-builder");
    let path = dir.join("placeholder.html");
    let template: insular_core::template::ast::Template =
        insular_core::Template::parse("", &path).unwrap().into();
    let rendered = generate_component(&dir, &dir, &path, &template).to_string();
    assert!(rendered.contains("pub struct Placeholder"));
    assert!(rendered.contains("Default for Placeholder"));
    assert!(rendered.contains("Renderable for Placeholder"));
}

#[test]
fn raw_mrk_children_keep_attribute_and_text_shapes() {
    let mut cx = codegen(Path::new("/root"), Path::new("/root/card.html"));
    let lowered = cx.lower_raw_node(&raw_mrk_element()).to_string();
    assert!(lowered.contains("WrappedAttribute :: Static"));
    assert!(lowered.contains("Expr :: Text"));
    assert!(lowered.contains("Expr :: Raw"));
    assert!(lowered.contains("Attribute :: new"));
}

#[test]
fn component_path_tokens_are_generated_for_nested_roots() {
    let dir = TempDir::new("path-tokens");
    write_file(&dir, "card.html", "<p>card</p>");
    write_file(&dir, "widgets/widget.html", "<p>widget</p>");
    let def = insular_core::template::ast::ComponentDef {
        path: dir.join("widgets/widget.html"),
        tag: "widget".to_string(),
        template: insular_core::template::ast::Template {
            origin: PathBuf::new(),
            roots: vec![],
            imports: BTreeMap::new(),
            props: vec![],
        },
        versioned: false,
        root: dir.to_path_buf(),
        default_version: None,
        default_state: None,
        scope_class: None,
        builtin: None,
    };
    let rendered = crate::codegen::component_path(&dir.join("card.html"), &dir, &def).to_string();
    assert!(rendered.contains("widgets"));
    assert!(rendered.contains("Widget"));
}

#[test]
fn generated_setters_dedupe_and_skip_reserved_builder_methods() {
    let dir = TempDir::new("setter-dedupe");
    let path = dir.join("card.html");
    let template = insular_core::template::ast::Template {
        origin: path.clone(),
        roots: vec![],
        imports: BTreeMap::new(),
        props: vec![
            "title".to_string(),
            "user-name".to_string(),
            "user_name".to_string(),
            "self".to_string(),
            "self_".to_string(),
            "2fa".to_string(),
            "".to_string(),
            "render".to_string(),
            "new".to_string(),
        ],
    };

    let rendered = generate_component(&dir, &dir, &path, &template).to_string();

    for setter in ["title", "user_name", "self_", "_2fa", "prop_"] {
        let expected = format!("pub fn {setter} (self");
        assert_eq!(
            rendered.matches(&expected).count(),
            1,
            "setter {setter}: {rendered}"
        );
    }

    for reserved in ["render", "new"] {
        let expected = format!("pub fn {reserved} (self");
        assert!(
            !rendered.contains(&expected),
            "reserved {reserved}: {rendered}"
        );
    }
}
