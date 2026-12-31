//! Tests for conditional branches on elements and components.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::Value;
use crate::template::Template as PublicTemplate;
use crate::template::ast::{
    AnalyzedSlots, ComponentCall, ComponentDef, Directive, Element, Node, Template,
};
use crate::value;

use super::super::render;
use super::{make_temp, render_string, render_with_props, write_file};

fn analyze_page(dir: &Path, page: &str) -> Template {
    write_file(dir, "page.html", page);
    crate::template::analyze::analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap()
}

fn component_branch_page() -> (PathBuf, Template) {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article>{{ label }}</article>");
    let template = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="./card.html"><card :if="a" label="A"></card><card :else-if="b" label="B"></card><card :else label="C"></card>"#,
    );
    (dir, template)
}

#[test]
fn component_if_else_if_else_renders_one_branch() {
    let (dir, template) = component_branch_page();
    let cases = [
        (value!({ "a" => true, "b" => false }), "A"),
        (value!({ "a" => false, "b" => true }), "B"),
        (value!({ "a" => false, "b" => false }), "C"),
    ];

    for (props, expected) in cases {
        let Value::Map(props) = props else {
            panic!("expected map");
        };
        let output = render(&template, &props, &AnalyzedSlots::default());
        assert!(
            output.contains(&format!(">{expected}<")),
            "{expected}: {output}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn component_branch_ignores_unrelated_directives_while_finding_condition() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article>{{ label }}</article>");
    let template = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="./card.html"><card :html="frag" :if="ok" label="A"></card>"#,
    );
    let props = BTreeMap::from([
        ("ok".to_string(), Value::Bool(true)),
        ("frag".to_string(), Value::from("<b>x</b>")),
    ]);

    let output = render(&template, &props, &AnalyzedSlots::default());
    assert!(output.contains(">A<"), "{output}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn branch_stops_before_non_branch_siblings() {
    let props = BTreeMap::from([("ok".to_string(), Value::Bool(false))]);
    assert_eq!(
        render_with_props("<p :if=\"ok\">yes</p><p>after</p>", props),
        "<p>after</p>"
    );
}

#[test]
fn element_branch_ignores_unrelated_directives_while_finding_condition() {
    let props = BTreeMap::from([
        ("ok".to_string(), Value::Bool(true)),
        ("frag".to_string(), Value::from("<b>x</b>")),
    ]);
    assert_eq!(
        render_with_props(r#"<p :html="frag" :if="ok">no</p>"#, props),
        "<p><b>x</b></p>"
    );
}

#[test]
fn doctype_and_comments_render_verbatim() {
    assert_eq!(
        render_string("<!doctype html><!-- note --><p>x</p>"),
        "<!doctype html><!-- note --><p>x</p>"
    );
}

#[test]
fn orphan_else_nodes_are_skipped() {
    let element = Node::Element(Element {
        name: "p".to_string(),
        local_name: "p".to_string(),
        directives: vec![Directive::Else],
        salt: Vec::new(),
        attributes: Vec::new(),
        children: Vec::new(),
    });
    let analyzed = Template {
        origin: PathBuf::from("page.html"),
        roots: vec![element],
        imports: BTreeMap::new(),
        props: Vec::new(),
    };
    let template = PublicTemplate::from(analyzed);
    assert_eq!(template.render(&BTreeMap::new(), &Default::default()), "");

    let def = Rc::new(ComponentDef {
        path: PathBuf::from("card.html"),
        tag: "card".to_string(),
        template: Template {
            origin: PathBuf::from("card.html"),
            roots: vec![Node::Text(vec![crate::template::ast::TextChunk::Static(
                "Card".to_string(),
            )])],
            imports: BTreeMap::new(),
            props: Vec::new(),
        },
        versioned: false,
        root: PathBuf::from("."),
        default_version: None,
        default_state: None,
        scope_class: None,
        builtin: None,
    });
    let component = Node::Component(ComponentCall {
        def,
        props: BTreeMap::new(),
        forwarded: Vec::new(),
        directives: vec![Directive::Else],
        salt: Vec::new(),
        island: None,
        default_slot: Vec::new(),
        named_slots: BTreeMap::new(),
    });
    let analyzed = Template {
        origin: PathBuf::from("page.html"),
        roots: vec![component],
        imports: BTreeMap::new(),
        props: Vec::new(),
    };
    let template = PublicTemplate::from(analyzed);
    assert_eq!(template.render(&BTreeMap::new(), &Default::default()), "");
}
