//! Tests for element, attribute, text, each, and bridge rendering.

use std::collections::BTreeMap;

use crate::Value;
use crate::template::ast::{AnalyzedSlots, TextChunk};
use crate::value;

use super::super::render;
use super::super::{attribute::render_attribute_value, element::render_text_with_locals};
use super::{render_string, render_with_props};

#[test]
fn html_directive_emits_raw() {
    let mut props = BTreeMap::new();
    props.insert("fragment".to_string(), Value::from("<b>x</b>"));
    assert_eq!(
        render_with_props("<div :html=\"fragment\"></div>", props),
        "<div><b>x</b></div>"
    );
}

#[test]
fn null_attribute_is_omitted() {
    let mut props = BTreeMap::new();
    props.insert("x".to_string(), Value::Null);
    assert_eq!(
        render_with_props("<p class=\"{{ x }}\"></p>", props),
        "<p></p>"
    );
}

#[test]
fn false_boolean_attribute_is_omitted() {
    let mut props = BTreeMap::new();
    props.insert("disabled".to_string(), Value::Bool(false));
    assert_eq!(
        render_with_props("<button disabled=\"{{ disabled }}\"></button>", props),
        "<button></button>"
    );
}

#[test]
fn true_boolean_attribute_is_bare() {
    let mut props = BTreeMap::new();
    props.insert("disabled".to_string(), Value::Bool(true));
    assert_eq!(
        render_with_props("<button disabled=\"{{ disabled }}\"></button>", props),
        "<button disabled></button>"
    );
}

#[test]
fn each_repeats_element() {
    let template = crate::template::analyze::analyze(
        "<ul><li :each=\"item in items\">{{ item }}</li></ul>",
        std::path::Path::new("page.html"),
    )
    .unwrap();
    let props = value!({ "items" => ["a", "b", "c"] });
    let props = if let Value::Map(map) = props {
        map
    } else {
        BTreeMap::new()
    };
    let output = render(&template, &props, &AnalyzedSlots::default());
    assert_eq!(output, "<ul><li>a</li><li>b</li><li>c</li></ul>");
}

#[test]
fn each_with_index() {
    let template = crate::template::analyze::analyze(
        "<p><span :each=\"(item, i) in items\">{{ i }}</span></p>",
        std::path::Path::new("page.html"),
    )
    .unwrap();
    let props = value!({ "items" => ["a", "b"] });
    let props = if let Value::Map(map) = props {
        map
    } else {
        BTreeMap::new()
    };
    let output = render(&template, &props, &AnalyzedSlots::default());
    assert_eq!(output, "<p><span>0</span><span>1</span></p>");
}

#[test]
fn each_over_non_list_is_empty() {
    let props = BTreeMap::from([("items".to_string(), Value::from("not a list"))]);
    assert_eq!(
        render_with_props("<ul><li :each=\"item in items\">x</li></ul>", props),
        "<ul></ul>"
    );
}

#[test]
fn each_on_template_renders_fragment() {
    let props = BTreeMap::from([("items".to_string(), value!([1, 2]))]);
    assert_eq!(
        render_with_props(
            "<template :each=\"item in items\"><span>{{ item }}</span></template>",
            props
        ),
        "<template><span>1</span></template><template><span>2</span></template>"
    );
}

#[test]
fn each_with_html_directive_emits_raw_item() {
    let props = BTreeMap::from([("items".to_string(), value!(["<b>a</b>", "<i>b</i>"]))]);
    assert_eq!(
        render_with_props("<p :each=\"item in items\" :html=\"item\"></p>", props),
        "<p><b>a</b></p><p><i>b</i></p>"
    );
}

#[test]
fn bridge_stream_renders_data_attribute() {
    let template = crate::template::analyze::analyze(
        r#"<div :bridge-stream="/events"></div>"#,
        std::path::Path::new("page.html"),
    )
    .unwrap();

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(output.contains("data-insular-bridge-stream="));
    assert!(output.contains("/events"));
}

#[test]
fn bridge_directive_renders_link_and_form_attributes() {
    assert_eq!(
        render_string(r#"<a href="/about" :bridge>About</a>"#),
        r#"<a href="/about" data-insular-bridge-link="{}">About</a>"#
    );
    assert_eq!(
        render_string(r#"<form action="/search" :bridge>Search</form>"#),
        r#"<form action="/search" data-insular-bridge-form="{}">Search</form>"#
    );
    assert_eq!(
        render_string(r#"<a href="/about" :bridge="main">About</a>"#),
        r#"<a href="/about" data-insular-bridge-link="{&quot;target&quot;:&quot;main&quot;}">About</a>"#
    );
    assert_eq!(
        render_string(r##"<a href="/about" :bridge='{"target":"#main"}'>About</a>"##),
        r##"<a href="/about" data-insular-bridge-link="{&quot;target&quot;:&quot;#main&quot;}">About</a>"##
    );
    assert_eq!(
        render_string(r##"<a href="/about" :bridge='{"history":"replace"}'>About</a>"##),
        r##"<a href="/about" data-insular-bridge-link="{&quot;history&quot;:&quot;replace&quot;}">About</a>"##
    );
}

#[test]
fn attributes_convert_all_value_types_and_mixed_chunks() {
    let props = BTreeMap::from([
        ("n".to_string(), Value::Int(3)),
        ("f".to_string(), Value::Float(1.5)),
        ("l".to_string(), value!([1, 2])),
        ("m".to_string(), value![{ "a" => 1 }]),
    ]);
    let output = render_with_props(
        r#"<p data-n="{{ n }}" data-f="{{ f }}" data-l="{{ l }}" data-m="{{ m }}" class="a {{ n }} b"></p>"#,
        props,
    );
    assert!(output.contains(r#"data-n="3""#), "{output}");
    assert!(output.contains(r#"data-f="1.5""#), "{output}");
    assert!(output.contains(r#"data-l="[1,2]""#), "{output}");
    assert!(output.contains("data-m="), "{output}");
    assert!(output.contains(r#"class="a 3 b""#), "{output}");
}

#[test]
fn class_attributes_normalize_arrays_maps_and_falsy_entries() {
    let cases = [
        (
            r#"<p class="{{ ['panel', false, 'panel--open', null, '', ['nested', 0]] }}"></p>"#,
            r#"<p class="panel panel--open nested"></p>"#,
        ),
        (
            r#"<p class="{{ { 'is-open': true, 'is-closing': false, 'is-loaded': 1, 'is-empty': '' } }}"></p>"#,
            r#"<p class="is-loaded is-open"></p>"#,
        ),
        (
            r#"<p class="{{ ['panel', { 'a': true, 'b': false }, ['c']] }}"></p>"#,
            r#"<p class="panel a c"></p>"#,
        ),
        (r#"<p class="{{ [] }}"></p>"#, r#"<p class=""></p>"#),
        (r#"<p class="{{ {} }}"></p>"#, r#"<p class=""></p>"#),
        (
            r#"<p class="pre {{ ['a', 'b'] }} post"></p>"#,
            r#"<p class="pre a b post"></p>"#,
        ),
        (r#"<p class="{{ missing }}"></p>"#, r#"<p></p>"#),
    ];

    for (source, expected) in cases {
        assert_eq!(render_string(source), expected, "{source}");
    }
}

#[test]
fn conditional_expressions_render_attributes_and_text() {
    let props = BTreeMap::from([
        ("open".to_string(), Value::Bool(true)),
        ("kind".to_string(), Value::from("closing")),
    ]);
    let output = render_with_props(
        r#"<div hidden="{{ open }}" aria-expanded="{{ open ? 'true' : 'false' }}" data-kind="{{ kind ?? 'idle' }}">{{ open ? 'Open' : 'Closed' }}</div>"#,
        props,
    );
    assert_eq!(
        output,
        r#"<div hidden aria-expanded="true" data-kind="closing">Open</div>"#
    );
}

#[test]
fn template_fragment_renders_children() {
    assert_eq!(
        render_string("<template><p>One</p></template>"),
        "<template><p>One</p></template>"
    );
}

#[test]
fn empty_attribute_chunks_and_static_text_are_omitted() {
    let ctx = super::super::Context::default();
    let props = BTreeMap::new();
    let locals = BTreeMap::new();

    assert!(matches!(
        render_attribute_value("", &[], &props, &locals, &ctx),
        super::super::attribute::ResolvedAttributeValue::Omit
    ));
    assert!(
        render_text_with_locals(&[TextChunk::Static(String::new())], &props, &locals, &ctx)
            .is_none()
    );
}
