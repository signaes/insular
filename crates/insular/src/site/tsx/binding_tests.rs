//! Behaviour parity table for declarative TSX bindings.

use std::collections::BTreeMap;
use std::path::Path;

use insular_core::Value;

use super::{TsxError, lower_template, lower_tsx};

fn component(render: &str) -> String {
    format!(
        "{render}\nexport const A = defineComponent({{ name: \"a\", transitions: {{}}, render }});"
    )
}

fn render_template(source: &str, props: BTreeMap<String, Value>) -> String {
    let template = lower_template(source, Path::new("components/a.tsx")).expect("lower");
    let analyzed =
        insular_core::template::analyze::analyze(&template, Path::new("components/a.html"))
            .expect("analyze");
    insular_core::template::render::render(
        &analyzed,
        &props,
        &insular_core::template::ast::AnalyzedSlots::default(),
    )
}

fn state_props(kind: &str, open: bool, label: Option<&str>) -> BTreeMap<String, Value> {
    let mut state = BTreeMap::new();
    state.insert("kind".to_string(), Value::from(kind.to_string()));
    state.insert("open".to_string(), Value::Bool(open));

    let mut props = BTreeMap::new();
    props.insert("state".to_string(), Value::Map(state));

    if let Some(label) = label {
        props.insert("label".to_string(), Value::from(label.to_string()));
    }

    props
}

const BINDINGS: &str = r#"
const render = ({ props, state }: any) => {
  const closing = state.kind === "closing";
  const classes = ["panel", closing && "panel--closing", { "is-open": state.open }];
  const classMap = { "is-open": state.open, "is-closing": closing };
  return <div class={classes} hidden={state.kind === "closed"} aria-expanded={state.open ? "true" : "false"} data-kind={state.kind ? state.kind : "idle"}><p class={classMap}>{state.open ? "Open" : "Closed"}</p><span>{props.label ?? "Untitled"}</span></div>;
};
"#;

#[test]
fn binding_expression_parity_table_renders_attributes_and_text() {
    let cases = [
        (
            "closing",
            state_props("closing", false, None),
            r#"<div class="panel panel--closing" aria-expanded="false" data-kind="closing"><p class="is-closing">Closed</p><span>Untitled</span></div>"#,
        ),
        (
            "open",
            state_props("idle", true, Some("Hi")),
            r#"<div class="panel is-open" aria-expanded="true" data-kind="idle"><p class="is-open">Open</p><span>Hi</span></div>"#,
        ),
        (
            "closed",
            state_props("closed", false, None),
            r#"<div class="panel" hidden aria-expanded="false" data-kind="closed"><p class="">Closed</p><span>Untitled</span></div>"#,
        ),
    ];

    for (name, props, expected) in cases {
        let source = component(BINDINGS);
        let template = lower_template(&source, Path::new("components/a.tsx")).expect("lower");
        assert!(template.contains('?'), "{name}: {template}");
        assert!(template.contains('['), "{name}: {template}");
        assert_eq!(render_template(&source, props), expected, "{name}");

        let js = lower_tsx(&source, Path::new("components/a.tsx")).expect("lower tsx");
        assert!(js.contains("h(\"div\""), "{name}: {js}");
    }
}

#[test]
fn template_literals_locals_and_nested_members_lower() {
    let source = component(
        r#"const render = ({ state, props }: any) => {
  const closing = state.kind === "closing";
  return <div data-nested={state.meta.closing ? "yes" : "no"} title={`state-${closing ? "closing" : "other"}`}><span>{props.ok ? "yes" : "no"}</span><em>{props.ok ? null : "fallback"}</em><strong>{props.flag && "note"}</strong><i>{props.flag && false}</i></div>;
};"#,
    );
    let mut state = BTreeMap::new();
    let mut meta = BTreeMap::new();
    meta.insert("closing".to_string(), Value::Bool(true));
    state.insert("kind".to_string(), Value::from("closing"));
    state.insert("meta".to_string(), Value::Map(meta));
    let mut props = BTreeMap::new();
    props.insert("state".to_string(), Value::Map(state));
    props.insert("ok".to_string(), Value::Bool(false));
    props.insert("flag".to_string(), Value::Bool(true));

    assert_eq!(
        render_template(&source, props),
        r#"<div data-nested="yes" title="state-closing"><span>no</span><em>fallback</em><strong>note</strong><i></i></div>"#
    );
}

#[test]
fn object_literal_keys_cover_identifiers_strings_and_numbers() {
    let source = component(
        r#"const render = ({ state }: any) => <div data-config={{ active: state.open, 'b': state.kind, 2: state.open }} class={{ active: state.kind, beta: state.open }} />;"#,
    );
    let mut props = BTreeMap::new();
    let mut state = BTreeMap::new();
    state.insert("kind".to_string(), Value::from("idle"));
    state.insert("open".to_string(), Value::Bool(true));
    props.insert("state".to_string(), Value::Map(state));
    assert_eq!(
        render_template(&source, props),
        r#"<div data-config="{&quot;2&quot;:true,&quot;active&quot;:true,&quot;b&quot;:&quot;idle&quot;}" class="active beta"></div>"#
    );
}

#[test]
fn object_literal_nested_keys_sort_deterministically() {
    let source = component(
        r#"const render = ({ state }: any) => <div data-config={{ z: { b: state.open, a: state.kind }, a: 2 }} />;"#,
    );
    let mut props = BTreeMap::new();
    let mut state = BTreeMap::new();
    state.insert("kind".to_string(), Value::from("idle"));
    state.insert("open".to_string(), Value::Bool(true));
    props.insert("state".to_string(), Value::Map(state));
    assert_eq!(
        render_template(&source, props),
        r#"<div data-config="{&quot;a&quot;:2,&quot;z&quot;:{&quot;a&quot;:&quot;idle&quot;,&quot;b&quot;:true}}"></div>"#
    );
}

#[test]
fn string_literals_with_braces_lower_and_render_through_ternaries_arrays_and_objects() {
    let source = component(
        r#"const render = ({ props }: any) => (
  <div
    title={props.ok ? "a}}b" : "c{{d"}
    data-tags={["x}}y", "z{{"]}
    data-map={{ "k{{": "v}}", a: props.ok ? "q}}" : "r{{" }}
  >
    <span>{props.ok ? "t}}u" : "v{{w"}</span>
    <em>{props.ok ? "it's }} ready" : "nope"}</em>
  </div>
);"#,
    );
    let cases = [
        (
            true,
            r#"<div title="a}}b" data-tags="[&quot;x}}y&quot;,&quot;z{{&quot;]" data-map="{&quot;a&quot;:&quot;q}}&quot;,&quot;k{{&quot;:&quot;v}}&quot;}"><span>t}}u</span><em>it's }} ready</em></div>"#,
        ),
        (
            false,
            r#"<div title="c{{d" data-tags="[&quot;x}}y&quot;,&quot;z{{&quot;]" data-map="{&quot;a&quot;:&quot;r{{&quot;,&quot;k{{&quot;:&quot;v}}&quot;}"><span>v{{w</span><em>nope</em></div>"#,
        ),
    ];
    for (ok, expected) in cases {
        let mut props = BTreeMap::new();
        props.insert("ok".to_string(), Value::Bool(ok));
        assert_eq!(render_template(&source, props), expected, "ok={ok}");
    }
}

#[test]
fn logical_and_false_and_null_text_children_render_empty_for_both_conditions() {
    let source = component(
        r#"const render = ({ props }: any) => <div><i>{props.flag && false}</i><b>{props.flag && null}</b><span>{props.flag && "note"}</span></div>;"#,
    );
    let cases = [
        (true, r#"<div><i></i><b></b><span>note</span></div>"#),
        (false, r#"<div><i></i><b></b><span></span></div>"#),
    ];
    for (flag, expected) in cases {
        let mut props = BTreeMap::new();
        props.insert("flag".to_string(), Value::Bool(flag));
        assert_eq!(render_template(&source, props), expected, "flag={flag}");
    }
}

#[test]
fn class_map_proto_key_is_an_own_property() {
    let source = component(
        r#"const render = ({ state }: any) => <div class={{ "__proto__": state.open, active: true }} data-config={{ "__proto__": state.open }} />;"#,
    );
    let mut props = BTreeMap::new();
    let mut state = BTreeMap::new();
    state.insert("open".to_string(), Value::Bool(true));
    props.insert("state".to_string(), Value::Map(state));
    assert_eq!(
        render_template(&source, props),
        r#"<div class="__proto__ active" data-config="{&quot;__proto__&quot;:true}"></div>"#
    );
}

#[test]
fn style_strings_are_allowed_but_style_objects_report_a_located_diagnostic() {
    let literal = component(r#"const render = () => <div style="color: red" />;"#);
    let js = lower_tsx(&literal, Path::new("components/a.tsx")).expect("lower tsx");
    assert!(js.contains("style"), "{js}");
    let rendered = render_template(&literal, BTreeMap::new());
    assert_eq!(rendered, r#"<div style="color: red"></div>"#);

    let dynamic = component(r#"const render = ({ props }: any) => <div style={props.style} />;"#);
    let mut props = BTreeMap::new();
    props.insert("style".to_string(), Value::from("color: blue"));
    assert_eq!(
        render_template(&dynamic, props),
        r#"<div style="color: blue"></div>"#
    );

    let rejected = [
        (
            "const render = () => (\n  <div\n    style={{ width: \"10px\" }}\n  >x</div>\n);",
            "components/a.tsx:3:5",
        ),
        (
            "const render = () => <p style={({ color: \"red\" }) as any} />;",
            "components/a.tsx:1:",
        ),
        (
            "const render = ({ props }: any) => <p style={props.ok ? { color: \"red\" } : null} />;",
            "components/a.tsx:1:",
        ),
        (
            "const render = ({ props }: any) => <p style={props.ok ? null : { color: \"red\" }} />;",
            "components/a.tsx:1:",
        ),
        (
            "const render = () => <p style={[\"color: red\", { color: \"blue\" }]} />;",
            "components/a.tsx:1:",
        ),
        (
            "const render = () => { const styles = { color: \"red\" }; return <p style={styles} />; };",
            "components/a.tsx:1:",
        ),
        (
            "const render = () => { const styles = { color: \"red\" }; return <p style={styles.color} />; };",
            "components/a.tsx:1:",
        ),
        (
            "const render = ({ props }: any) => <p style={props.ok && [\"color: red\"]} />;",
            "components/a.tsx:1:",
        ),
        (
            "const render = ({ props }: any) => <p style={props.ok || { color: \"red\" }} />;",
            "components/a.tsx:1:",
        ),
        (
            "const render = ({ props }: any) => <p style={props.style ?? { color: \"red\" }} />;",
            "components/a.tsx:1:",
        ),
    ];
    for (render, location) in rejected {
        let source = component(render);
        let error = lower_template(&source, Path::new("components/a.tsx"))
            .expect_err("style object should be rejected");
        let message = error.to_string();
        assert!(message.contains(location), "{message}");
        assert!(
            message.contains("`style` objects are not supported"),
            "{message}"
        );
        assert!(message.contains("tokens"), "{message}");
        assert!(message.contains("classes"), "{message}");
        assert!(message.contains("motion"), "{message}");
    }

    let invalid = [
        (
            "const render = () => <p style={} />;",
            "JSX attributes must only be assigned a non-empty 'expression'",
        ),
        (
            "const render = ({ props }: any) => <p style={props.a + 1} />;",
            "unsupported binary operator",
        ),
    ];
    for (render, expected) in invalid {
        let source = component(render);
        let error = lower_template(&source, Path::new("components/a.tsx"))
            .expect_err("invalid style expression should report its lowering error");
        let message = error.to_string();
        assert!(message.contains(expected), "{message} expected {expected}");
    }
}

#[test]
fn rejected_binding_expressions_report_diagnostics() {
    let cases = [
        (
            r#"const render = ({ props }: any) => <div class={[...props.lines, "x"]} />;"#,
            "spread elements and holes are not supported",
        ),
        (
            r#"const render = ({ props }: any) => <div class={["a", , "b"]} />;"#,
            "spread elements and holes are not supported",
        ),
        (
            r#"const render = ({ props }: any) => <div class={{ ...props.flags }} />;"#,
            "object spread properties are not supported",
        ),
        (
            r#"const render = ({ props }: any) => <div class={{ [props.key]: true }} />;"#,
            "object keys must be identifiers, strings, or numbers",
        ),
        (
            r#"const render = () => <div class={{ get a() { return true; } }} />;"#,
            "object methods and accessors are not supported",
        ),
        (
            r#"const render = () => <div class={{ 1n: true }} />;"#,
            "object keys must be identifiers, strings, or numbers",
        ),
        (
            r#"const render = ({ props }: any) => <div>{props.ok ? <b>x</b> : "x"}</div>;"#,
            "conditional branch must be a JSX element or null",
        ),
        (
            r#"const render = ({ props }: any) => <div class={{ "a": props.items.slice(0) }} />;"#,
            "unsupported template expression",
        ),
        (
            r#"const render = () => <p title={/* comment */} />;"#,
            "JSX attributes must only be assigned a non-empty 'expression'",
        ),
    ];

    for (render, expected) in cases {
        let source = component(render);
        let error = lower_template(&source, Path::new("components/a.tsx"))
            .expect_err("expression should be rejected");
        let message = error.to_string();
        assert!(message.contains(expected), "{message} expected {expected}");
    }
    assert!(matches!(
        lower_template("export const A = <div>", Path::new("components/a.tsx")),
        Err(TsxError::Parse(_))
    ));
}
