use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{
    CompiledComponent, PropSpec, StateSpec, TsxComponentManifest, TsxError, TsxEventSpec, TsxValue,
    compile_components, compile_to_dir, components_json, discover_tsx_components, extract_manifest,
    is_versioned_tsx_source, island_module, island_module_with_features, lower_template, lower_tsx,
    manifest_json, write_authoring_types,
};

const SAMPLE: &str = r#"
import { defineComponent, state } from "@insular/runtime";

export type Props = {
  label: string;
  tone?: "neutral" | "accent";
};

type CounterState = { kind: "idle" } | { kind: "active"; count: number };

const counterState = state<CounterState>()({
  initial: { kind: "idle" },
  variants: [
    { kind: "idle" },
    { kind: "active", count: 0 },
    { kind: "active", count: -2 },
  ],
});

const transitions = {
  increment: () => ({ kind: "idle" as const }),
  reset: () => ({ kind: "idle" as const }),
} satisfies Record<string, unknown>;

const render = () => <span>ok</span>;

export const CounterCard = defineComponent<Props, CounterState>({
  render,
  state: counterState,
  transitions,
  name: "counter-card",
});
"#;

fn object(entries: &[(&str, TsxValue)]) -> TsxValue {
    TsxValue::Object(
        entries
            .iter()
            .map(|(key, value)| ((*key).to_string(), value.clone()))
            .collect::<BTreeMap<_, _>>(),
    )
}

#[test]
fn lowers_static_jsx_to_h_calls() {
    let source = "export function Tag() { return <span class=\"tag\">Novo</span>; }";
    let js = lower_tsx(source, Path::new("components/tag.tsx")).expect("lowering should succeed");
    assert!(js.contains("h(\"span\""), "{js}");
    assert!(js.contains("Novo"), "{js}");
    assert!(!js.contains("<span"), "{js}");
}

#[test]
fn lowers_fragments_with_the_fragment_sentinel() {
    let source = r#"
import { defineComponent } from "@insular/runtime";
const render = ({ props }: { props: { label: string } }) => (
  <>
    <p>{props.label}</p>
    <><b>nested</b></>
  </>
);
export const A = defineComponent({ name: "a", render, transitions: {} });
"#;
    let js = lower_tsx(source, Path::new("components/a.tsx")).expect("lowering should succeed");
    assert!(js.contains("h(h.fragment, null"), "{js}");
    assert!(!js.contains("h(h, null"), "{js}");
    assert!(!js.contains("<>"), "{js}");
    let module = island_module(&js, "A");
    assert!(module.contains("import { h"), "{module}");
    assert!(module.contains("\"./runtime.js\""), "{module}");
    assert!(module.contains("h(h.fragment, null"), "{module}");
}

#[test]
fn strips_typescript_annotations() {
    let source = "export type Props = { label: string };\nexport const answer: number = 1;\n";
    let js = lower_tsx(source, Path::new("components/tag.tsx")).expect("lowering should succeed");
    assert!(js.contains("answer = 1"), "{js}");
    assert!(!js.contains("Props"), "{js}");
    assert!(!js.contains("number"), "{js}");
}

#[test]
fn lowers_tsx_only_with_the_tsx_extension() {
    let js = lower_tsx(
        "export const answer: number = 1;",
        Path::new("components/tag.ts"),
    )
    .expect("lowering should succeed");
    assert!(js.contains("answer = 1"), "{js}");
}

#[test]
fn rewrites_relative_imports() {
    let source = concat!(
        "import { h } from \"./runtime\";\n",
        "import Rule from \"./rule.html\";\n",
        "import { x } from \"@insular/runtime\";\n",
        "import { y } from \"./already.js\";\n",
        "import { z } from \"../shared\";\n",
        "export const value = [h, Rule, x, y, z];\n",
    );
    let js = lower_tsx(source, Path::new("components/tag.tsx")).expect("lowering should succeed");
    assert!(js.contains("from \"./runtime.js\""), "{js}");
    assert!(js.contains("from \"./rule.html.js\""), "{js}");
    assert!(js.contains("from \"@insular/runtime\""), "{js}");
    assert!(js.contains("from \"./already.js\""), "{js}");
    assert!(js.contains("from \"../shared.js\""), "{js}");
}

#[test]
fn reports_parse_errors() {
    let error = lower_tsx(
        "export function Tag() { return <span>; }",
        Path::new("components/tag.tsx"),
    )
    .expect_err("unclosed JSX should fail parsing");
    match error {
        TsxError::Parse(message) => assert!(!message.is_empty()),
        other => panic!("expected parse error, got {other:?}"),
    }
}

#[test]
fn formats_errors_for_display() {
    let parse = TsxError::Parse("unexpected token".to_string());
    let transform = TsxError::Transform("unsupported syntax".to_string());
    let manifest = TsxError::Manifest("missing component".to_string());
    let io = TsxError::Io("permission denied".to_string());
    let template = TsxError::Template("bad render".to_string());
    let import = TsxError::Import("bare specifier".to_string());
    assert_eq!(parse.to_string(), "TSX parse error: unexpected token");
    assert_eq!(
        transform.to_string(),
        "TSX transform error: unsupported syntax"
    );
    assert_eq!(
        manifest.to_string(),
        "TSX manifest error: missing component"
    );
    assert_eq!(io.to_string(), "TSX io error: permission denied");
    assert_eq!(template.to_string(), "TSX template error: bad render");
    assert_eq!(import.to_string(), "TSX import error: bare specifier");
}

#[test]
fn extracts_component_manifest() {
    let manifest = extract_manifest(SAMPLE, Path::new("components/counter-card.tsx"))
        .expect("manifest parses");
    assert_eq!(manifest.name, "counter-card");
    assert_eq!(manifest.export, "CounterCard");
    assert_eq!(
        manifest.props,
        vec![
            PropSpec {
                name: "label".to_string(),
                optional: false,
                type_text: "string".to_string(),
            },
            PropSpec {
                name: "tone".to_string(),
                optional: true,
                type_text: "\"neutral\" | \"accent\"".to_string(),
            },
        ]
    );
    assert_eq!(
        manifest.state,
        Some(StateSpec {
            initial: object(&[("kind", TsxValue::String("idle".to_string()))]),
            variants: vec![
                object(&[("kind", TsxValue::String("idle".to_string()))]),
                object(&[
                    ("kind", TsxValue::String("active".to_string())),
                    ("count", TsxValue::Number("0".to_string())),
                ]),
                object(&[
                    ("kind", TsxValue::String("active".to_string())),
                    ("count", TsxValue::Number("-2".to_string())),
                ]),
            ],
        })
    );
    assert_eq!(manifest.transitions, vec!["increment", "reset"]);
}

#[test]
fn renders_manifest_json() {
    let manifest = TsxComponentManifest {
        name: "demo".to_string(),
        export: "Demo".to_string(),
        props: vec![PropSpec {
            name: "label".to_string(),
            optional: false,
            type_text: "string".to_string(),
        }],
        state: Some(StateSpec {
            initial: TsxValue::Null,
            variants: vec![
                TsxValue::Boolean(true),
                TsxValue::String("a\"b\\c\n".to_string()),
                TsxValue::Number("3".to_string()),
                TsxValue::Array(vec![TsxValue::Null]),
                object(&[("key", TsxValue::String("value".to_string()))]),
            ],
        }),
        transitions: vec!["toggle".to_string()],
        lifecycle: Vec::new(),
        events: Vec::new(),
    };
    let json = manifest_json(&manifest);
    assert!(json.contains("\"name\":\"demo\""), "{json}");
    assert!(json.contains("\"optional\":false"), "{json}");
    assert!(json.contains("\"type\":\"string\""), "{json}");
    assert!(json.contains("\"initial\":null"), "{json}");
    assert!(json.contains(",3,[null],"), "{json}");
    assert!(json.contains("\"a\\\"b\\\\c\\n\""), "{json}");
    assert!(json.contains("\"transitions\":[\"toggle\"]"), "{json}");
    let no_state = TsxComponentManifest {
        state: None,
        ..manifest
    };
    assert!(manifest_json(&no_state).contains("\"state\":null"));
}

#[test]
fn manifest_rejects_missing_descriptor_and_name() {
    let missing = extract_manifest("export const value = 1;", Path::new("components/a.tsx"))
        .expect_err("missing descriptor should fail");
    assert!(matches!(missing, TsxError::Manifest(message) if message.contains("no exported")));

    let unnamed = extract_manifest(
        "export const A = defineComponent({ state: spec, transitions: {} });",
        Path::new("components/a.tsx"),
    )
    .expect_err("missing name should fail");
    assert!(matches!(unnamed, TsxError::Manifest(message) if message.contains("static name")));

    let parse_error = extract_manifest("export const A = <div>", Path::new("components/a.tsx"))
        .expect_err("parse error should fail");
    assert!(matches!(parse_error, TsxError::Parse(_)));
}

#[test]
fn manifest_rejects_bad_props_and_state_shapes() {
    let bad_props = extract_manifest(
        "export type Props = string;\nexport const A = defineComponent({ name: \"a\", transitions: {} });",
        Path::new("components/a.tsx"),
    )
    .expect_err("non-object Props should fail");
    assert!(
        matches!(bad_props, TsxError::Manifest(message) if message.contains("object type literal"))
    );

    let bad_key = extract_manifest(
        "export type Props = { [key: string]: string };\nexport const A = defineComponent({ name: \"a\", transitions: {} });",
        Path::new("components/a.tsx"),
    )
    .expect_err("index signature should fail");
    assert!(
        matches!(bad_key, TsxError::Manifest(message) if message.contains("unsupported prop signature"))
    );

    let missing_state = extract_manifest(
        "const s: number = 1;\nexport const A = defineComponent({ name: \"a\", state: s, transitions: {} });",
        Path::new("components/a.tsx"),
    )
    .expect_err("non-state spec should fail");
    assert!(
        matches!(missing_state, TsxError::Manifest(message) if message.contains("state<State>()"))
    );
}

#[test]
fn manifest_handles_inline_transitions_and_missing_props_type() {
    let manifest = extract_manifest(
        "export const A = defineComponent({ name: \"a\", transitions: { z: () => 1, a: () => 2 } });",
        Path::new("components/a.tsx"),
    )
    .expect("manifest should parse");
    assert!(manifest.props.is_empty());
    assert_eq!(manifest.transitions, vec!["a", "z"]);
    assert_eq!(manifest.state, None);
}

#[test]
fn discovers_tsx_components_in_directory() {
    let dir = std::env::temp_dir().join(format!("insular-tsx-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir should be created");
    std::fs::write(dir.join("b.tsx"), SAMPLE).expect("fixture should write");
    std::fs::write(dir.join("a.tsx"), "export const A = 1;\n").expect("fixture should write");
    std::fs::write(dir.join("notes.txt"), "ignored").expect("fixture should write");
    std::fs::write(
        dir.join("ok.tsx"),
        "export const A = defineComponent({ name: \"a\", transitions: {} });",
    )
    .expect("fixture should write");

    let error = discover_tsx_components(&dir).expect_err("invalid tsx should fail discovery");
    assert!(matches!(error, TsxError::Manifest(_)));

    std::fs::remove_file(dir.join("a.tsx")).expect("bogus fixture should be removed");
    let components = discover_tsx_components(&dir).expect("discovery should succeed");
    assert_eq!(components.len(), 2);
    assert!(components[0].source.ends_with("b.tsx"));
    assert_eq!(components[0].manifest.name, "counter-card");
    assert!(components[1].source.ends_with("ok.tsx"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn discovery_reports_missing_directory() {
    let dir = PathBuf::from("/nonexistent/insular-tsx-directory");
    let error = discover_tsx_components(&dir).expect_err("missing dir should fail");
    assert!(matches!(error, TsxError::Io(_)));
}

#[test]
fn manifest_unwraps_cast_and_parenthesized_expressions() {
    let source = "type S = { n: number };\nconst spec = state<S>()({ initial: { n: 1 }, variants: [] });\nconst trans = { go: () => 1 };\nconst render = () => <p>x</p>;\nexport const A = defineComponent({ name: \"a\", state: (spec as const), transitions: (trans as const), render });";
    let manifest = extract_manifest(source, Path::new("components/a.tsx")).expect("manifest");
    assert!(manifest.state.is_some());
    assert_eq!(manifest.transitions, vec!["go"]);
}

#[test]
fn manifest_error_variants_cover_private_helpers() {
    let cases = [
        "export const A = defineComponent({ name: \"a\", state: spec, transitions: {} });",
        "const spec = state<S>()({ initial: { kind: \"idle\" } });\nexport const A = defineComponent({ name: \"a\", state: spec, transitions: {} });",
        "const spec = state<S>()({ initial: { kind: \"idle\" }, variants: {} });\nexport const A = defineComponent({ name: \"a\", state: spec, transitions: {} });",
        "const transitions = 1;\nexport const A = defineComponent({ name: \"a\", transitions });",
    ];
    for case in cases {
        let result = extract_manifest(case, Path::new("components/a.tsx"));
        assert!(result.is_err(), "expected error for {case}");
    }
}

#[test]
fn compiles_directory_and_writes_artifacts() {
    let dir = std::env::temp_dir().join(format!("insular-tsx-pipeline-{}", std::process::id()));
    let out = dir.join("out");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir should be created");
    std::fs::write(dir.join("b.tsx"), SAMPLE).expect("fixture should write");
    std::fs::write(
        dir.join("a.tsx"),
        "const render = () => <p>ok</p>;\nexport const A = defineComponent({ name: \"alpha\", transitions: {}, render });",
    )
    .expect("fixture should write");

    let compiled = compile_components(&dir).expect("compilation should succeed");
    assert_eq!(compiled.len(), 2);
    assert_eq!(compiled[0].manifest.name, "alpha");
    assert_eq!(compiled[0].relative_source, "a.tsx");
    assert_eq!(compiled[1].relative_source, "b.tsx");
    assert!(compiled[0].js.contains("defineComponent"));
    assert_eq!(compiled[1].manifest.name, "counter-card");
    assert!(compiled[1].js.contains("h(\"span\""), "{}", compiled[1].js);
    assert!(
        compiled[0].template.contains("<p>ok</p>"),
        "{}",
        compiled[0].template
    );

    let json = components_json(&compiled);
    assert!(json.contains("\"schemaVersion\":1"), "{json}");
    assert!(json.contains("\"name\":\"counter-card\""), "{json}");
    assert!(json.contains("\"manifest\":"), "{json}");
    assert!(json.contains("\"template\":"), "{json}");

    let written = compile_to_dir(&dir, &out).expect("artifact write should succeed");
    assert_eq!(written.len(), 2);
    assert!(out.join("alpha.js").is_file());
    assert!(out.join("alpha.html").is_file());
    assert!(out.join("counter-card.js").is_file());
    assert!(out.join("counter-card.html").is_file());
    let manifest = std::fs::read_to_string(out.join("components.json")).expect("manifest exists");
    assert_eq!(manifest, json);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn components_json_escapes_quotes_and_rejects_duplicates_and_io_errors() {
    let component = CompiledComponent {
        source: PathBuf::from("a\"b\\c\n.tsx"),
        relative_source: "a\"b\\c\n.tsx".to_string(),
        js: String::new(),
        template: "<p>\"x\"</p>".to_string(),
        usage: Default::default(),
        motion: Default::default(),
        json_imports: vec![(
            "./data.json".to_string(),
            "{ readonly title: \"Oi\" }".to_string(),
        )],
        manifest: TsxComponentManifest {
            name: "demo".to_string(),
            export: "Demo".to_string(),
            props: Vec::new(),
            state: None,
            transitions: Vec::new(),
            lifecycle: Vec::new(),
            events: Vec::new(),
        },
    };
    let json = components_json(&[component]);
    assert!(json.contains("a\\\"b\\\\c\\n.tsx"), "{json}");

    let dir = std::env::temp_dir().join(format!("insular-tsx-dupes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir should be created");
    std::fs::write(
        dir.join("a.tsx"),
        "const render = () => <p>a</p>;\nexport const A = defineComponent({ name: \"same\", transitions: {}, render });",
    )
    .expect("fixture should write");
    std::fs::write(
        dir.join("b.tsx"),
        "const render = () => <p>b</p>;\nexport const B = defineComponent({ name: \"same\", transitions: {}, render });",
    )
    .expect("fixture should write");
    let duplicate = compile_components(&dir).expect_err("duplicate names should fail");
    assert!(
        matches!(duplicate, TsxError::Manifest(message) if message.contains("duplicate component name"))
    );

    std::fs::remove_file(dir.join("b.tsx")).expect("dupe should be removed");
    let blocked = dir.join("blocked");
    std::fs::write(&blocked, "not a directory").expect("blocker should write");
    let io_error = compile_to_dir(&dir, &blocked).expect_err("file output path should fail");
    assert!(matches!(io_error, TsxError::Io(_)));
    let _ = std::fs::remove_dir_all(&dir);
}

const RENDER_SAMPLE: &str = r#"
import { defineComponent } from "./runtime";

const render = ({ props, state }: { props: { label: string; lines: string[]; tone?: string }; state: { kind: "collapsed" | "expanded" } }) => {
  const open = state.kind === "expanded";
  return (
    <section class="card" data-tone={props.tone}>
      <h2>{props.label}</h2>
      {open ? (
        <ul class="lines">
          {props.lines.map((line, index) => (
            <li class="line" data-index={index}>{line}</li>
          ))}
        </ul>
      ) : (
        <p class="empty">Sem linhas</p>
      )}
    </section>
  );
};

export const Card = defineComponent<Props, State>({ name: "card", state: spec, transitions: {}, render });
"#;

#[test]
fn lowers_render_to_template_with_props_conditionals_and_loops() {
    let template = lower_template(RENDER_SAMPLE, Path::new("components/card.tsx"))
        .expect("template should lower");
    assert!(
        template.contains("<section class=\"card\" data-tone=\"{{ tone }}\">"),
        "{template}"
    );
    assert!(template.contains("<h2>{{ label }}</h2>"), "{template}");
    assert!(template.contains(":if=\""), "{template}");
    assert!(template.contains(":else"), "{template}");
    assert!(
        template.contains(":each=\"(line, index) in lines\""),
        "{template}"
    );
    assert!(
        template.contains("data-index=\"{{ index }}\""),
        "{template}"
    );
    assert!(template.contains("{{ line }}"), "{template}");
    assert!(!template.contains("props."), "{template}");
}

#[test]
fn renders_lowered_template_with_state_variants_and_escaping() {
    let template_source = lower_template(RENDER_SAMPLE, Path::new("components/card.tsx"))
        .expect("template should lower");
    let analyzed = insular_core::template::analyze::analyze(
        &template_source,
        Path::new("components/card.html"),
    )
    .expect("template should analyze");

    let mut state_expanded = BTreeMap::new();
    state_expanded.insert(
        "kind".to_string(),
        insular_core::Value::Str("expanded".into()),
    );
    let mut props = BTreeMap::new();
    props.insert(
        "label".to_string(),
        insular_core::Value::Str("<b>Linhas</b>".into()),
    );
    props.insert("tone".to_string(), insular_core::Value::Str("focus".into()));
    props.insert(
        "lines".to_string(),
        insular_core::Value::List(vec![
            insular_core::Value::Str("Primeira".into()),
            insular_core::Value::Str("Segunda".into()),
        ]),
    );
    props.insert(
        "state".to_string(),
        insular_core::Value::Map(state_expanded.clone()),
    );
    let expanded = insular_core::template::render::render(
        &analyzed,
        &props,
        &insular_core::template::ast::AnalyzedSlots::default(),
    );
    assert!(expanded.contains("data-tone=\"focus\""), "{expanded}");
    assert!(expanded.contains("&lt;b&gt;Linhas&lt;/b&gt;"), "{expanded}");
    assert!(expanded.contains("Primeira"), "{expanded}");
    assert!(expanded.contains("Segunda"), "{expanded}");
    assert!(expanded.contains("data-index=\"0\""), "{expanded}");
    assert!(!expanded.contains("Sem linhas"), "{expanded}");

    let mut state_collapsed = BTreeMap::new();
    state_collapsed.insert(
        "kind".to_string(),
        insular_core::Value::Str("collapsed".into()),
    );
    props.insert(
        "state".to_string(),
        insular_core::Value::Map(state_collapsed),
    );
    let collapsed = insular_core::template::render::render(
        &analyzed,
        &props,
        &insular_core::template::ast::AnalyzedSlots::default(),
    );
    assert!(collapsed.contains("Sem linhas"), "{collapsed}");
    assert!(!collapsed.contains("<ul"), "{collapsed}");
}

#[test]
fn template_lowering_reports_unsupported_constructs() {
    let cases = [
        (
            "export const A = defineComponent({ name: \"a\", transitions: {} });",
            "requires render",
        ),
        (
            "const render = 1;\nexport const A = defineComponent({ name: \"a\", render, transitions: {} });",
            "must be a function",
        ),
        (
            "const render = () => { return 1; };\nexport const A = defineComponent({ name: \"a\", render, transitions: {} });",
            "must return a JSX element",
        ),
        (
            "const render = () => 42;\nexport const A = defineComponent({ name: \"a\", render, transitions: {} });",
            "must return a JSX element",
        ),
        (
            "const render = () => <Card />;\nexport const A = defineComponent({ name: \"a\", render, transitions: {} });",
            "component tag",
        ),
        (
            "const render = ({ props }) => <p>{props.items.filter(Boolean)}</p>;\nexport const A = defineComponent({ name: \"a\", render, transitions: {} });",
            "only .map() calls",
        ),
        (
            "const render = ({ props }) => <p>{props.items.map((x) => x + 1)}</p>;\nexport const A = defineComponent({ name: \"a\", render, transitions: {} });",
            ".map() must return JSX",
        ),
        (
            "const render = ({ props }) => <p>{props.ok ? <b>x</b> : \"x\"}</p>;\nexport const A = defineComponent({ name: \"a\", render, transitions: {} });",
            "conditional branch must be a JSX element or null",
        ),
        (
            "const render = ({ props }) => <p>{props.items[0]}</p>;\nexport const A = defineComponent({ name: \"a\", render, transitions: {} });",
            "unsupported template expression",
        ),
    ];
    for (source, expected) in cases {
        let error = lower_template(source, Path::new("components/a.tsx"))
            .expect_err("unsupported template should fail");
        let message = error.to_string();
        assert!(
            message.contains(expected),
            "{message} should contain {expected}"
        );
    }
    let missing = lower_template("export const A = 1;", Path::new("components/a.tsx"))
        .expect_err("missing descriptor should fail");
    assert!(missing.to_string().contains("no exported defineComponent"));
    let parse = lower_template("export const A = <div>", Path::new("components/a.tsx"))
        .expect_err("parse error should fail");
    assert!(matches!(parse, TsxError::Parse(_)));
}

#[test]
fn lowers_salt_bridge_attributes_and_class_arrays() {
    let source = r##"
const render = ({ props }: { props: { label: string } }) => (
  <div class={["card", "card--wide"]}>
    <button
      salt={{ click: "toggle", change: { click: "update", arg: { id: 2 } } }}
      bridge={{ target: "#panel", swap: "innerHTML", history: "push", url: "/p" }}
    >{props.label}</button>
    <span salt={{ click: { click: "toggle", arg: { note: "don't & <x>" } } }} />
  </div>
);
export const A = defineComponent({
  name: "a",
  transitions: { toggle: () => 1, update: () => 1 },
  render,
});
"##;
    let template = lower_template(source, Path::new("components/a.tsx")).expect("lower");
    assert!(template.contains("class=\"card card--wide\""), "{template}");
    assert!(
        template.contains(r#"data-insular-salt-click='{"a":["toggle"]}'"#),
        "{template}"
    );
    assert!(
        template.contains("data-insular-salt-change='{\"a\":[\"update\" ,{\"id\":2}]}'"),
        "{template}"
    );
    assert!(
        template.contains(
            "data-insular-bridge-link='{\"target\":\"#panel\",\"swap\":\"innerHTML\",\"history\":\"push\",\"url\":\"/p\"}'"
        ),
        "{template}"
    );
    assert!(template.contains("don&#39;t &amp; &lt;x&gt;"), "{template}");
    let analyzed =
        insular_core::template::analyze::analyze(&template, Path::new("components/a.html"))
            .expect("analyze");
    let mut props = BTreeMap::new();
    props.insert("label".to_string(), insular_core::Value::Str("Go".into()));
    let rendered = insular_core::template::render::render(
        &analyzed,
        &props,
        &insular_core::template::ast::AnalyzedSlots::default(),
    );
    assert!(rendered.contains("data-insular-salt-click"), "{rendered}");
    let usage = crate::site::salt_assets::collect_usage(&rendered);
    assert!(usage.actions.contains("toggle"), "{usage:?}");
    assert!(usage.actions.contains("update"), "{usage:?}");
    assert!(usage.bridge_links, "{usage:?}");
}

fn json_fixture_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "insular-tsx-json-{}-{tag}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).expect("fixture dir");
    dir
}

#[test]
fn lowers_default_named_namespace_and_side_effect_json_imports() {
    let dir = json_fixture_dir("imports");
    std::fs::write(
        dir.join("data.json"),
        r#"{"title":"Oi","items":["a","b"],"bad-key":1}"#,
    )
    .expect("json fixture");
    let source = r#"
import data from "./data.json";
import { title, "bad-key" as badKey, items as entries } from "./data.json";
import * as everything from "./data.json";
import "./data.json";
type Props = { label: string };
const render = ({ props }: { props: Props }) => (
  <p>{props.label} {data.title} {title} {badKey} {everything.title} {entries.length}</p>
);
export const DataCard = defineComponent({ name: "data-card", transitions: {}, render });
"#;
    let path = dir.join("card.tsx");
    let js = lower_tsx(source, &path).expect("lowering should succeed");
    assert!(!js.contains(".json"), "{js}");
    assert!(js.contains("const data ="), "{js}");
    assert!(js.contains("const everything ="), "{js}");
    assert!(js.contains("Oi"), "{js}");
    assert!(
        js.contains("bad-key: badKey") || js.contains("\"bad-key\": badKey"),
        "{js}"
    );
    assert!(js.contains("items: entries"), "{js}");
    assert!(js.contains("h(\"p\""), "{js}");

    let named_path = dir.join("named.tsx");
    std::fs::write(dir.join("nested.json"), r#"{"label":"Hi"}"#).expect("nested");
    let named = lower_tsx(
        "import { label } from \"./nested.json\"; export const x = label;",
        &named_path,
    )
    .expect("named json import");
    assert!(named.contains("const { label } ="), "{named}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reports_json_import_errors() {
    let dir = json_fixture_dir("errors");
    let path = dir.join("card.tsx");
    let missing = lower_tsx("import data from \"./missing.json\";", &path)
        .expect_err("missing JSON should fail");
    assert!(matches!(missing, TsxError::Io(_)), "{missing}");
    std::fs::write(dir.join("bad.json"), "{not json").expect("bad json");
    let invalid =
        lower_tsx("import data from \"./bad.json\";", &path).expect_err("invalid JSON should fail");
    assert!(matches!(invalid, TsxError::Transform(_)), "{invalid}");
    assert!(
        invalid.to_string().contains("invalid JSON import"),
        "{invalid}"
    );
    let bare = lower_tsx("import data from \"pkg/data.json\";", &path)
        .expect_err("bare JSON import should fail");
    assert!(
        bare.to_string().contains("must be a relative path"),
        "{bare}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lowers_json_imports_into_template_render() {
    let dir = json_fixture_dir("template");
    std::fs::write(
        dir.join("data.json"),
        r#"{"title":"Oi","nested":{"count":2},"enabled":true,"nullV":null,"boolV":true,"floatV":1.5,"listV":[1],"objV":{},"esc":"a'b\\c\nd\re\tf"}"#,
    )
    .expect("json fixture");
    let source = r#"
import data from "./data.json";
import { title as heading, "title" as quotedTitle } from "./data.json";
import * as everything from "./data.json";
type Props = { label: string };
const render = ({ props }: { props: Props }) => {
  const alias = data.title;
  return (
  <p>
    <span>{props.label}{quotedTitle}{everything.title}{alias}</span>
    <b>{data.title}</b>
    <i>{heading}</i>
    <em>{data.nested.count}</em>
    <u>{data.esc}{data.nullV}{data.boolV}{data.floatV}</u>
  </p>
  );
};
export const DataCard = defineComponent({ name: "data-card", transitions: {}, render });
"#;
    let path = dir.join("card.tsx");
    let template = lower_template(source, &path).expect("template should lower");
    assert!(!template.contains("data."), "{template}");
    assert!(template.contains("Oi"), "{template}");
    let analyzed = insular_core::template::analyze::analyze(&template, &dir.join("card.html"))
        .expect("analyze");
    let mut props = BTreeMap::new();
    props.insert("label".to_string(), insular_core::Value::Str("Hi".into()));
    let rendered = insular_core::template::render::render(
        &analyzed,
        &props,
        &insular_core::template::ast::AnalyzedSlots::default(),
    );
    assert!(rendered.contains("HiOiOiOi"), "{rendered}");
    assert!(rendered.contains("<b>Oi</b>"), "{rendered}");
    assert!(rendered.contains("<i>Oi</i>"), "{rendered}");
    assert!(rendered.contains("<em>2</em>"), "{rendered}");
    assert!(rendered.contains("a"), "{rendered}");

    let missing = r#"
import { missing } from "./data.json";
const render = () => <p>Hi</p>;
export const Bad = defineComponent({ name: "bad", transitions: {}, render });
"#;
    let error = lower_template(missing, &path).expect_err("missing export should fail");
    assert!(
        error.to_string().contains("has no export `missing`"),
        "{error}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn generates_json_import_type_literals() {
    let dir = json_fixture_dir("types");
    std::fs::write(
        dir.join("data.json"),
        r#"{"title":"Oi","flag":true,"count":2,"ratio":1.5,"nothing":null,"items":["a","b"],"nested":{"1bad":1,"ok":2}}"#,
    )
    .expect("json fixture");
    let path = dir.join("card.tsx");
    let source = "import data from \"./data.json\"; export const x = data;";
    let types = super::json_import_types(source, &path).expect("types");
    assert_eq!(types.len(), 1);
    assert_eq!(types[0].0, "./data.json");
    let literal = &types[0].1;
    assert!(literal.contains("readonly title: \"Oi\""), "{literal}");
    assert!(literal.contains("readonly flag: true"), "{literal}");
    assert!(literal.contains("readonly count: 2"), "{literal}");
    assert!(literal.contains("readonly ratio: 1.5"), "{literal}");
    assert!(literal.contains("readonly nothing: null"), "{literal}");
    assert!(
        literal.contains("readonly items: readonly [\"a\", \"b\"]"),
        "{literal}"
    );
    assert!(literal.contains("\"1bad\": 1"), "{literal}");
    assert!(literal.contains("readonly ok: 2"), "{literal}");
    let none = super::json_import_types("export const x = 1;", &path).expect("no imports");
    assert!(none.is_empty());
    assert!(super::json_import_types("import data from \"./missing.json\";", &path).is_err());
    std::fs::write(dir.join("bad.json"), "{bad").expect("bad json");
    assert!(super::json_import_types("import data from \"./bad.json\";", &path).is_err());
    assert!(super::json_import_types("import data", &path).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

fn lower_template_err(source: &str, expected: &str) {
    let error = lower_template(source, Path::new("components/a.tsx"))
        .expect_err("expected template lowering to fail");
    assert!(
        error.to_string().contains(expected),
        "expected `{expected}` in `{error}`"
    );
}

fn component(render: &str) -> String {
    format!(
        "{render}\nexport const A = defineComponent({{ name: \"a\", transitions: {{}}, render }});"
    )
}

#[test]
fn template_lowering_covers_structure_statements_and_options() {
    lower_template_err(
        "export const A = defineComponent({ name: \"a\", transitions: {}, render });",
        "render `render` not found",
    );
    lower_template_err(
        "export const A = defineComponent(1);",
        "options must be an object literal",
    );
    lower_template_err(
        "const render = function () { return <p>x</p>; };\nexport const A = defineComponent({ name: \"a\", transitions: {}, render });",
        "render must be a function",
    );
    lower_template_err(
        &component("const render = () => {};"),
        "render does not return JSX",
    );
    lower_template_err(
        &component("const render = () => { return; };"),
        "render return is empty",
    );
    lower_template_err(
        &component("const render = () => { if (true) {} return <p>x</p>; };"),
        "unsupported render statement",
    );

    let local = component(
        "const render = () => { const { a } = props; let x; const n = 1; return <p>{n}</p>; };",
    );
    let template = lower_template(&local, Path::new("components/a.tsx")).expect("local template");
    assert!(template.contains("{{ 1 }}"), "{template}");

    let statement_render = component("const render = () => { <p>statement</p>; };");
    let template = lower_template(&statement_render, Path::new("components/a.tsx"))
        .expect("expression statement render");
    assert!(template.contains("statement"), "{template}");

    let block_callback = component(
        "const render = ({ props }: any) => <ul>{props.items.map(item => { <li>{item}</li>; })}</ul>;",
    );
    let template = lower_template(&block_callback, Path::new("components/a.tsx"))
        .expect("block expression callback");
    assert!(template.contains(":each=\"item in items\""), "{template}");

    let prelude = r#"
const ignored = 1;
const { destructured } = something;
export function helper() {}
export let uninitialized;
const named = helper();
export const v = named();
export const w = ({})();
const render = () => <p>x</p>;
export const A = defineComponent({ 1: 2, ...extra, name: "a", transitions: {}, render });
"#;
    let template =
        lower_template(prelude, Path::new("components/a.tsx")).expect("prelude template");
    assert!(template.contains("<p>x</p>"), "{template}");
    let inline_render = lower_template(
        "export const A = defineComponent({ name: \"a\", transitions: {}, render: () => <p>inline</p> });",
        Path::new("components/a.tsx"),
    )
    .expect("inline render");
    assert!(inline_render.contains("inline"), "{inline_render}");
    let no_return = lower_template(
        "const render = ({ props }: any) => <ul>{props.items.map(item => { return; })}</ul>; export const A = defineComponent({ name: \"a\", transitions: {}, render });",
        Path::new("components/a.tsx"),
    );
    assert!(no_return.is_err());

    let satisfied = r#"
const render = (({ props }: any) => <p>{props.label}</p>) satisfies (ctx: any) => unknown;
export const A = defineComponent({ name: "a", transitions: {}, render });
"#;
    assert!(
        lower_template(satisfied, Path::new("components/a.tsx"))
            .expect("satisfies render")
            .contains("label")
    );
    let casted = r#"
const render = (({ props }: any) => <p>{props.label}</p>) as any;
export const A = defineComponent({ name: "a", transitions: {}, render });
"#;
    assert!(
        lower_template(casted, Path::new("components/a.tsx"))
            .expect("as render")
            .contains("label")
    );
}

#[test]
fn template_lowering_covers_attributes_children_and_expressions() {
    let source = r#"
type Props = { kind: string; a: number; b: string; c: boolean; items: string[] };
const render = ({ props, state }: { props: Props; state: { nested: { value: string } } }) => {
  const num = 1;
  const bool = true;
  const nil = null;
  const neg = -props.a;
  const not = !props.c;
  const eq = props.a == 1;
  const neq = props.a != 1;
  const seq = props.a === 1;
  const sneq = props.a !== 1;
  const lt = props.a < 2;
  const le = props.a <= 2;
  const gt = props.a > 0;
  const ge = props.a >= 0;
  const logic = props.c && props.b || props.kind;
  const coal = props.b ?? props.kind;
  const cmp = props.a == 1 || props.a != 1 || props.a < 2 || props.a <= 2 || props.a > 0 || props.a >= 0;
  const escaped = "a'b\\c\\nd\\re\\tf";
  return (
    <div class={props.kind} disabled data-x={"s"} data-n={1} data-t={true} data-f={false} data-null={null}>
      <p a={"s"} b={1} c={true} d={false} e={null} />
      <span key="k">{/* comment */}{null}{false}{"x"}{1}{true}{props.a == 1}{props.a != 1}</span>
      <span>{props.a || props.b}{props.a ?? props.b}{!props.c}</span>
      <span>{props.a ? <b>x</b> : null}{props.a ? null : <b>x</b>}{props.a ? null : null}</span>
      <span>{props.c && null}{props.c && <b>z</b>}{props.c ? false : <i>y</i>}</span>
      <span>{state.nested.value}{unknown}{escaped}</span>
      <ul>{props.items.map(item => <li>{item}</li>)}</ul>
      <ul>{props.items.map((item) => { return <li>{item}</li>; })}</ul>
      <ul>{props.items.map((item) => { if (props.c) { } return <li>{item}</li>; })}</ul>
      <br />
    </div>
  );
};
export const A = defineComponent({ name: "a", transitions: {}, render });
"#;
    let template =
        lower_template(source, Path::new("components/a.tsx")).expect("expression template");
    assert!(template.contains("<br>"), "{template}");
    assert!(template.contains(":each=\"item in items\""), "{template}");
    assert!(template.contains("<b :if="), "{template}");
    let analyzed =
        insular_core::template::analyze::analyze(&template, Path::new("components/a.html"))
            .expect("analyze");
    let mut props = BTreeMap::new();
    props.insert("kind".to_string(), insular_core::Value::Str("card".into()));
    props.insert("a".to_string(), insular_core::Value::Int(1));
    props.insert("b".to_string(), insular_core::Value::Str("bee".into()));
    props.insert("c".to_string(), insular_core::Value::Bool(true));
    props.insert(
        "items".to_string(),
        insular_core::Value::List(vec![insular_core::Value::Str("one".into())]),
    );
    let mut nested = BTreeMap::new();
    nested.insert("value".to_string(), insular_core::Value::Str("val".into()));
    let mut state = BTreeMap::new();
    state.insert("nested".to_string(), insular_core::Value::Map(nested));
    props.insert("state".to_string(), insular_core::Value::Map(state));
    let rendered = insular_core::template::render::render(
        &analyzed,
        &props,
        &insular_core::template::ast::AnalyzedSlots::default(),
    );
    assert!(rendered.contains("val"), "{rendered}");

    lower_template_err(
        &component("const render = ({ props }) => <p {...props} />;"),
        "spread attributes are not supported",
    );
    lower_template_err(
        &component("const render = () => <svg xml:lang=\"en\" />;"),
        "namespaced attributes are not supported",
    );
    lower_template_err(
        &component("const render = ({ props }) => <p>{...props.items}</p>;"),
        "JSX spread children are not supported",
    );
    lower_template_err(
        &component("const render = ({ props }) => <ul>{props.items.map(handler)}</ul>;"),
        ".map() callback must be an arrow function",
    );
    lower_template_err(
        &component(
            "const render = ({ props }) => <ul>{props.items.map(({ a }) => <li>{a}</li>)}</ul>;",
        ),
        ".map() parameters must be identifiers",
    );
    lower_template_err(
        &component("const render = ({ props }) => <ul>{props.items.reduce(fn)}</ul>;"),
        "only .map() calls are supported",
    );
    lower_template_err(
        &component("const render = ({ props }) => <ul>{helper(props.items)}</ul>;"),
        "only .map() calls are supported",
    );
    lower_template_err(
        &component("const render = ({ props }) => <ul>{props.items.map(x => {})}</ul>;"),
        "arrow body does not return",
    );
    lower_template_err(
        &component("const render = () => { const bad = props.a + props.b; return <p>{bad}</p>; };"),
        "unsupported binary operator",
    );
    lower_template_err(
        &component("const render = () => { const bad = typeof props.a; return <p>x</p>; };"),
        "unsupported unary operator",
    );
    lower_template_err(
        &component("const render = () => { const bad = props.items.slice(0); return <p>x</p>; };"),
        "unsupported template expression",
    );
    lower_template_err(
        &component("const render = () => <p attr=<b/> />;"),
        "unsupported attribute value",
    );
    lower_template_err(
        &component("const render = () => <Card />;"),
        "component tag",
    );
    lower_template_err(
        &component("const render = () => <ns:card />;"),
        "unsupported JSX element name",
    );
}

#[test]
fn template_lowering_covers_special_attributes_and_escapes() {
    let source = r#"
const render = ({ props, key, base, targetId }: any) => (
  <div title={"a'b\c\nd\re\tf"}>
    <span salt={props.salt} bridge={props.bridge} />
    <span salt={{ click: { ...base, click: "toggle" } }} />
    <span salt={{ "click": "toggle" }} />
    <span bridge={{ target: "a\"b\\c\nd\re\tf", swap: "innerHTML", history: "push", extra: true, nothing: null }} />
    <span bridge={{ target: targetId, swap: "innerHTML", history: "push" }} />
    <span>{"a'b\\c\nd\re\tf"}</span>
  </div>
);
export const A = defineComponent({ name: "a", transitions: {}, render });
"#;
    let template = lower_template(source, Path::new("components/a.tsx")).expect("special template");
    assert!(template.contains("data-insular-salt-click"), "{template}");
    assert!(
        template.contains("data-insular-salt-click='{\"a\":[\"toggle\"]}'"),
        "{template}"
    );
    assert!(template.contains("\"extra\":true"), "{template}");
    assert!(template.contains("\"nothing\":null"), "{template}");
    assert!(template.contains("\"targetId\""), "{template}");

    let extra_source = r#"
const render = ({ props, base, key }: any) => (
  <div>
    <span salt={{ click: { [key]: 1, click: "toggle" } }} />
    <span salt={{ click: { click: "go", arg: { ...base } } }} />
    <span salt={{ click: { click: "go", arg: { [key]: 1 } } }} />
    <span salt={{ click: { click: "go", extra: 1 } }} />
    <span salt={{ click: { click: "go", arg: { value: helper() } } }} />
  </div>
);
export const A = defineComponent({ name: "a", transitions: {}, render });
"#;
    let extra = lower_template(extra_source, Path::new("components/a.tsx")).expect("extra salts");
    assert!(extra.contains("data-insular-salt-click"), "{extra}");

    let dynamic_class = component("const render = ({ props }) => <p class={[props.kind]} />;");
    let template = lower_template(&dynamic_class, Path::new("components/a.tsx"))
        .expect("dynamic class array should lower");
    assert!(template.contains("class=\"{{ [kind] }}\""), "{template}");

    let fallbacks = [
        "<p bridge={{ ...props.bridge }} />",
        "<p bridge={{ [key]: \"#a\" }} />",
        "<p bridge={{ target: props.target, swap: \"innerHTML\", history: \"push\" }} />",
        "<p salt={{ ...props.salt }} />",
        "<p salt={{ [key]: \"toggle\" }} />",
        "<p salt={{ click: { click: 1 } }} />",
        "<p salt={{ click: { arg: { a: 1 } } }} />",
        "<p salt={{ click: 1 }} />",
    ];
    for render in fallbacks {
        let source = component(&format!(
            "const render = ({{ props, key, base }}) => {render};"
        ));
        let result = lower_template(&source, Path::new("components/a.tsx"));
        assert!(result.is_err(), "expected failure for {render}: {result:?}");
    }
}

#[test]
fn manifest_covers_props_state_transitions_and_descriptor_edges() {
    let path = Path::new("components/m.tsx");
    let props = r#"
import type { X } from "./x";
const ignored = 1;
export type Other = string;
export type Props = { "quoted": string; optional?: number; noType };
const render = () => <p>x</p>;
export const A = defineComponent({ name: "a", transitions: {}, render });
"#;
    let manifest = extract_manifest(props, path).expect("quoted props");
    assert_eq!(manifest.props[0].name, "quoted");
    assert_eq!(manifest.props[2].type_text, "unknown");

    let computed_prop = r#"
export type Props = { 1: string };
export const A = defineComponent({ name: "a", transitions: {} });
"#;
    let error = extract_manifest(computed_prop, path).expect_err("computed prop key");
    assert!(
        error.to_string().contains("unsupported prop key"),
        "{error}"
    );
    let index_prop = "export type Props = { [key: string]: string }; export const A = defineComponent({ name: \"a\", transitions: {} });";
    assert!(extract_manifest(index_prop, path).is_err());
    let bad_props = "export type Props = string; export const A = defineComponent({ name: \"a\", transitions: {} });";
    assert!(extract_manifest(bad_props, path).is_err());
    let bad_options = "export const A = defineComponent(1);";
    assert!(extract_manifest(bad_options, path).is_err());

    let descriptor_skips = r#"
const ignored = 1;
export function helper() {}
export const { destructured } = something;
export let uninitialized;
export const nonCall = helper;
export const callNonIdent = ({})();
export const otherCall = helper();
const render = () => <p>x</p>;
export const A = defineComponent({ name: "a", transitions: {}, render });
"#;
    assert_eq!(
        extract_manifest(descriptor_skips, path)
            .expect("skips")
            .name,
        "a"
    );
    let missing = extract_manifest("const x = 1;", path).expect_err("missing descriptor");
    assert!(
        missing.to_string().contains("no exported defineComponent"),
        "{missing}"
    );

    let state_err = |body: &str| {
        let source = format!(
            "type S = number;\n{body}\nconst render = () => <p>x</p>;\nexport const A = defineComponent({{ name: \"a\", state: spec, transitions: {{}}, render }});"
        );
        extract_manifest(&source, path).expect_err("state error")
    };
    let direct_state = "type S = number;\nconst render = () => <p>x</p>;\nexport const A = defineComponent({ name: \"a\", state: 1, transitions: {}, render });";
    assert!(
        extract_manifest(direct_state, path)
            .expect_err("direct state")
            .to_string()
            .contains("state must reference")
    );
    assert!(
        state_err("const spec = 1;")
            .to_string()
            .contains("must call state<State>()")
    );
    assert!(
        state_err("const spec = foo();")
            .to_string()
            .contains("must call state<State>()")
    );
    assert!(
        state_err("const spec = foo()();")
            .to_string()
            .contains("must call state<State>()")
    );
    assert!(
        state_err("const spec = state<S>()(1);")
            .to_string()
            .contains("requires an object literal")
    );
    assert!(
        state_err("const spec = state<S>()({ variants: [1] });")
            .to_string()
            .contains("requires an initial value")
    );
    assert!(
        state_err("const spec = state<S>()({ initial: 1 });")
            .to_string()
            .contains("requires variants")
    );
    assert!(
        state_err("const spec = state<S>()({ initial: 1, variants: 1 });")
            .to_string()
            .contains("variants must be an array literal")
    );
    let nested = extract_manifest(
        "type S = number;\nconst spec = state<S>()({ initial: 1, variants: [[1]] });\nconst render = () => <p>x</p>;\nexport const A = defineComponent({ name: \"a\", state: spec, transitions: {}, render });",
        path,
    )
    .expect("nested array variant");
    assert_eq!(
        nested.state.expect("state").variants,
        vec![TsxValue::Array(vec![TsxValue::Number("1".to_string())])]
    );
    let unary = extract_manifest(
        "type S = number;\nconst spec = state<S>()({ initial: +1, variants: [] });\nconst render = () => <p>x</p>;\nexport const A = defineComponent({ name: \"a\", state: spec, transitions: {}, render });",
        path,
    )
    .expect("unary plus is supported");
    assert_eq!(
        unary.state.expect("state").initial,
        TsxValue::Number("1".to_string())
    );
    let bad_object = state_err("const spec = state<S>()({ initial: { [key]: 1 }, variants: [] });");
    assert!(
        bad_object.to_string().contains("unsupported object key"),
        "{bad_object}"
    );
    let valid_state = r#"
type S = { ok: boolean };
function helper() {}
const { destructured } = something;
const base = { covered: true };
const spec = state<S>()({
  initial: { ...base, ok: true, when: (1 as const), arr: [1, 2] },
  variants: ["x", 1, true, null, { "k": 1 }, -3],
});
const render = () => <p>x</p>;
export const A = defineComponent({ name: "a", state: spec, transitions: { tick: () => 1 }, render });
"#;
    let manifest = extract_manifest(valid_state, path).expect("valid state");
    assert!(manifest.state.is_some());
    let text = manifest_json(&manifest);
    assert!(text.contains("\"ok\":true"), "{text}");
    assert!(text.contains("\"covered\":true"), "{text}");

    let transitions_err = |body: &str| {
        let source = format!(
            "const render = () => <p>x</p>;\n{body}\nexport const A = defineComponent({{ name: \"a\", transitions: trans, render }});"
        );
        extract_manifest(&source, path).expect_err("transitions error")
    };
    let missing_transitions = "const render = () => <p>x</p>;\nexport const A = defineComponent({ name: \"a\", transitions: missing, render });";
    assert!(
        extract_manifest(missing_transitions, path)
            .expect_err("missing transitions")
            .to_string()
            .contains("not found")
    );
    assert!(
        transitions_err("const trans = missing;")
            .to_string()
            .contains("must be an object literal")
    );
    assert!(
        transitions_err("const trans = 1;")
            .to_string()
            .contains("must be an object literal")
    );
    let literal_transitions = "const render = () => <p>x</p>;\nexport const A = defineComponent({ name: \"a\", transitions: 1, render });";
    assert!(extract_manifest(literal_transitions, path).is_err());
    let skipped = r#"
const trans = { ...base, tick: () => 1 };
const render = () => <p>x</p>;
export const A = defineComponent({ name: "a", transitions: trans, render });
"#;
    assert_eq!(
        extract_manifest(skipped, path)
            .expect("skipped transitions")
            .transitions,
        vec!["tick"]
    );
    let quoted_misc = r#"
const render = () => <p>x</p>;
export const A = defineComponent({ "name": "a", transitions: {}, ...extra, render });
"#;
    assert_eq!(
        extract_manifest(quoted_misc, path)
            .expect("quoted name")
            .name,
        "a"
    );
}

#[test]
fn covers_rewrite_imports_and_island_module_edge_cases() {
    let malformed = super::lower::rewrite_relative_imports("value from \"unterminated");
    assert_eq!(malformed, "value from \"unterminated");
    let rewritten = super::lower::rewrite_relative_imports(
        "import a from \"./a\"; import b from \"./b.html\"; import c from \"pkg\";",
    );
    assert!(rewritten.contains("\"./a.js\""), "{rewritten}");
    assert!(rewritten.contains("\"./b.html.js\""), "{rewritten}");
    assert!(rewritten.contains("\"pkg\""), "{rewritten}");

    let module = island_module(
        "import { h, defineComponent, state } from \"./runtime.js\";\nexport const A = 1;",
        "A",
    );
    assert_eq!(
        module.matches("from \"./runtime.js\"").count(),
        1,
        "{module}"
    );
    let child_import = island_module(
        "import Child from \"../tsx/child.js\";\nconst render = () => h(Child, null);\nexport const A = defineComponent({ name: \"a\", transitions: {}, render });",
        "A",
    );
    assert!(
        child_import.starts_with("import { h, defineComponent, state } from \"./runtime.js\";"),
        "{child_import}"
    );
    assert!(
        child_import.contains("from \"../tsx/child.js\""),
        "{child_import}"
    );
    let malformed = island_module("import {\nexport const A = 1;", "A");
    assert!(malformed.contains("export const A = 1;"), "{malformed}");
    let module = island_module("export const A = 1;", "A");
    assert!(
        module.starts_with("import { h, defineComponent, state }"),
        "{module}"
    );
    let module = island_module(
        "export const A = 1;\nexport default A;\nexport default {\n  a: 1,\n};\n",
        "A",
    );
    assert_eq!(module.matches("export default").count(), 1, "{module}");
    assert!(module.contains("__component = A"), "{module}");
    assert!(super::lower_tsx("const =", Path::new("components/a.tsx")).is_err());
    let dir = json_fixture_dir("json-type-keys");
    std::fs::write(
        dir.join("data.json"),
        r#"{"bad-key":1,"1bad":2,"ok":3,"list":[{"inner":true}]}"#,
    )
    .expect("json");
    let source = "import data from \"./data.json\"; const render = () => <p>{data.ok}</p>; export const A = defineComponent({ name: \"a\", transitions: {}, render });";
    let types = super::lower::json_import_types(source, &dir.join("a.tsx")).expect("types");
    assert!(types[0].1.contains("\"bad-key\""), "{types:?}");
    assert!(types[0].1.contains("\"1bad\""), "{types:?}");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(super::lower_tsx("const x = <div/>;", Path::new("components/a.ts")).is_err());
    assert!(super::lower::check_transform_errors::<String>(&[]).is_ok());
    let failed = super::lower::check_transform_errors(&["boom"]).expect_err("transform error");
    assert!(matches!(failed, TsxError::Transform(_)), "{failed}");
    let namespace = super::lower_tsx(
        "namespace N { export const x = 1; }",
        Path::new("components/a.tsx"),
    )
    .expect_err("namespaces are rejected");
    assert!(matches!(namespace, TsxError::Transform(_)), "{namespace}");
}

#[test]
fn island_module_wires_transition_outcomes_and_effects() {
    let source = r##"
import { after, defineComponent, emitEvent, focusOn } from "@insular/runtime";
const render = ({ state }: { state: { open: boolean } }) => <p>{state.open ? "open" : "closed"}</p>;
export const A = defineComponent({
  name: "a",
  transitions: {
    open: () => ({ state: { open: true }, effects: [focusOn("#name", { select: true }), emitEvent("opened")] }),
    close: () => ({ state: { open: false }, effects: [after(140, "closed")] }),
  },
  render,
});
"##;
    let js = lower_tsx(source, Path::new("components/a.tsx")).expect("lowering should succeed");
    assert!(js.contains("from \"@insular/runtime\""), "{js}");
    assert!(js.contains("focusOn(\"#name\""), "{js}");
    assert!(js.contains("after(140, \"closed\")"), "{js}");
    let module = island_module(&js, "A");
    assert!(
        module.contains(
            "seedIslandState as __seedIslandState, transitionOutcome as __transitionOutcome, transitionEvent as __transitionEvent"
        ),
        "{module}"
    );
    assert!(
        module.contains("const outcome = __transitionOutcome(result);"),
        "{module}"
    );
    assert!(
        module.contains("outcome.kind === \"state\" ? { ...model, state: outcome.state } : model"),
        "{module}"
    );
    assert!(module.contains("__transitionEvent(outcome)"), "{module}");
    assert!(!module.contains("insular:bridge"), "{module}");
}

#[test]
fn components_json_lists_multiple_usage_entries_and_escapes_paths() {
    let mut usage = crate::runtime::salt_assets::SaltUsage::default();
    usage.actions.insert("a".to_string());
    usage.actions.insert("b".to_string());
    usage.modifiers.insert("m1".to_string());
    usage.modifiers.insert("m2".to_string());
    usage.scopes.insert("s1".to_string());
    usage.scopes.insert("s2".to_string());
    usage.bridge_links = true;
    let component = CompiledComponent {
        source: PathBuf::from("a\r\t\n.tsx"),
        relative_source: "a\r\t\n.tsx".to_string(),
        js: String::new(),
        template: String::new(),
        usage,
        motion: Default::default(),
        json_imports: vec![
            ("./a.json".to_string(), "1".to_string()),
            ("./b.json".to_string(), "2".to_string()),
        ],
        manifest: TsxComponentManifest {
            name: "a".to_string(),
            export: "A".to_string(),
            props: vec![
                PropSpec {
                    name: "one".to_string(),
                    optional: false,
                    type_text: "string".to_string(),
                },
                PropSpec {
                    name: "two".to_string(),
                    optional: true,
                    type_text: "number".to_string(),
                },
            ],
            state: None,
            transitions: vec!["go".to_string(), "stop".to_string()],
            lifecycle: Vec::new(),
            events: Vec::new(),
        },
    };
    let json = components_json(&[component]);
    assert!(json.contains("\"modifiers\":[\"m1\",\"m2\"]"), "{json}");
    assert!(json.contains("\"scopes\":[\"s1\",\"s2\"]"), "{json}");
    assert!(json.contains("\\r\\t\\n"), "{json}");
    assert!(
        json.contains("[\"./a.json\",\"./b.json\"]") || json.contains("\"specifier\":\"./a.json\""),
        "{json}"
    );
    assert!(json.contains("\"optional\":true"), "{json}");

    let manifest = extract_manifest(
        "export type Props = { a: string; b: number }; type S = number; const spec = x.y()(); const render = () => <p>x</p>; export const A = defineComponent({ name: \"a\", state: spec, transitions: { b: () => 1, a: () => 1 }, render });",
        Path::new("components/m.tsx"),
    )
    .expect_err("bad state callee");
    assert!(manifest.to_string().contains("must call state<State>()"));
    let manifest = extract_manifest(
        "const render = () => <p>x</p>; export const A = defineComponent({ name: \"a\", transitions: { b: () => 1, a: () => 1 }, render });",
        Path::new("components/m.tsx"),
    )
    .expect("two transitions");
    let text = manifest_json(&manifest);
    assert!(text.contains("\"a\",\"b\""), "{text}");
    let manifest = extract_manifest(
        "type S = number; const spec = state<S>()({ initial: { a: null, b: \"x\\r\\t\" }, variants: [] }); const render = () => <p>x</p>; export const A = defineComponent({ name: \"a\", state: spec, transitions: { ok: () => 1 }, render });",
        Path::new("components/m.tsx"),
    )
    .expect("null state");
    let text = manifest_json(&manifest);
    assert!(text.contains("\\r\\t"), "{text}");
    assert!(text.contains("null"), "{text}");
    let err = extract_manifest(
        "type S = number; const spec = state<S>()({ initial: foo(), variants: [] }); const render = () => <p>x</p>; export const A = defineComponent({ name: \"a\", state: spec, transitions: {}, render });",
        Path::new("components/m.tsx"),
    )
    .expect_err("call state");
    assert!(err.to_string().contains("unsupported call `foo`"), "{err}");
}

#[test]
fn template_lowering_covers_json_errors_members_and_property_keys() {
    let dir = json_fixture_dir("tpl-json-edges");
    std::fs::write(
        dir.join("data.json"),
        r#"{"title":"Oi","listV":[1],"nested":{"n":1}}"#,
    )
    .expect("data");
    std::fs::write(dir.join("root-list.json"), "[1,2]").expect("root list");
    let path = dir.join("card.tsx");
    let ok = |body: &str| {
        format!(
            "import data from \"./data.json\";\nconst render = () => {body};\nexport const A = defineComponent({{ name: \"a\", transitions: {{}}, render }});"
        )
    };
    let result = lower_template(&ok("<p>{data.title.x}</p>"), &path);
    assert!(result.is_ok(), "{result:?}");
    let deeper = lower_template(&ok("<p>{data.title.x.y}</p>"), &path);
    assert!(deeper.is_ok(), "{deeper:?}");
    let local_member = lower_template(
        "import data from \"./data.json\"; const render = () => { const x = data.title.x; return <p>{x}</p>; }; export const A = defineComponent({ name: \"a\", transitions: {}, render });",
        &path,
    );
    assert!(local_member.is_ok(), "{local_member:?}");
    let list_err = lower_template(&ok("<p>{data.listV}</p>"), &path).expect_err("list");
    assert!(
        list_err.to_string().contains("not supported directly"),
        "{list_err}"
    );
    let call_err = lower_template(&ok("<p>{helper().x}</p>"), &path);
    assert!(call_err.is_err());
    let missing = lower_template(
        "import data from \"./missing.json\"; const render = () => <p>x</p>; export const A = defineComponent({ name: \"a\", transitions: {}, render });",
        &path,
    )
    .expect_err("missing json");
    assert!(matches!(missing, TsxError::Io(_)), "{missing}");
    std::fs::write(dir.join("bad.json"), "{bad").expect("bad");
    let bad = lower_template(
        "import data from \"./bad.json\"; const render = () => <p>x</p>; export const A = defineComponent({ name: \"a\", transitions: {}, render });",
        &path,
    )
    .expect_err("bad json");
    assert!(bad.to_string().contains("invalid JSON import"), "{bad}");
    let non_map_root = lower_template(
        "import { missing } from \"./root-list.json\"; const render = () => <p>x</p>; export const A = defineComponent({ name: \"a\", transitions: {}, render });",
        &path,
    )
    .expect_err("non map root");
    assert!(
        non_map_root.to_string().contains("has no export `missing`"),
        "{non_map_root}"
    );
    let side_effect = lower_template(
        "import \"./data.json\"; const render = () => <p>x</p>; export const A = defineComponent({ name: \"a\", transitions: {}, render });",
        &path,
    )
    .expect("side effect");
    assert!(side_effect.contains("<p>x</p>"), "{side_effect}");
    let quoted_options = lower_template(
        "const render = () => <p>x</p>; export const A = defineComponent({ \"name\": \"a\", 1: 2, transitions: {}, render });",
        &path,
    )
    .expect("quoted options");
    assert!(quoted_options.contains("<p>x</p>"), "{quoted_options}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn compile_to_dir_covers_each_output_write_error() {
    let dir = json_fixture_dir("compile-errors");
    std::fs::write(
        dir.join("a.tsx"),
        "const render = () => <p>x</p>;\nexport const A = defineComponent({ name: \"alpha\", transitions: {}, render });",
    )
    .expect("tsx");
    for blocked in ["alpha.js", "alpha.html", "components.json"] {
        let out = json_fixture_dir(&format!("out-{blocked}"));
        std::fs::create_dir_all(out.join(blocked)).expect("block dir");
        let error = compile_to_dir(&dir, &out).expect_err("blocked output");
        assert!(matches!(error, TsxError::Io(_)), "{error}");
        let _ = std::fs::remove_dir_all(&out);
    }
    let file_out = json_fixture_dir("out-file");
    std::fs::write(file_out.join("target"), "x").expect("file");
    let error = compile_to_dir(&dir, &file_out.join("target")).expect_err("file out");
    assert!(matches!(error, TsxError::Io(_)), "{error}");
    let _ = std::fs::remove_dir_all(&file_out);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn discovery_reports_unreadable_tsx_source() {
    use std::os::unix::fs::PermissionsExt;
    let dir = json_fixture_dir("unreadable");
    let path = dir.join("locked.tsx");
    std::fs::write(
        &path,
        "export const A = defineComponent({ name: \"locked\" });",
    )
    .expect("tsx");
    let mut permissions = std::fs::metadata(&path).expect("metadata").permissions();
    permissions.set_mode(0o000);
    std::fs::set_permissions(&path, permissions).expect("chmod");
    let error = discover_tsx_components(&dir).expect_err("unreadable file");
    assert!(matches!(error, TsxError::Io(_)), "{error}");
    let mut permissions = std::fs::metadata(&path).expect("metadata").permissions();
    permissions.set_mode(0o644);
    std::fs::set_permissions(&path, permissions).expect("chmod restore");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn template_rejects_map_callback_without_item_parameter() {
    let error = lower_template(
        "const render = ({ props }: any) => <ul>{props.items.map(() => <li>x</li>)}</ul>; export const A = defineComponent({ name: \"a\", transitions: {}, render });",
        Path::new("components/a.tsx"),
    )
    .expect_err("zero-arg map callback");
    assert!(
        error.to_string().contains("must accept the item parameter"),
        "{error}"
    );
}

#[test]
fn manifest_rejects_unsafe_component_names() {
    for name in ["../escape", "a/b", "BadName", "-bad", "bad-", ""] {
        let source = format!(
            "const render = () => <p>x</p>; export const A = defineComponent({{ name: \"{name}\", transitions: {{}}, render }});"
        );
        let error = extract_manifest(&source, Path::new("components/a.tsx"))
            .expect_err("unsafe name should be rejected");
        assert!(
            error.to_string().contains("component name"),
            "{name}: {error}"
        );
    }
    let nested = r#"
const render = () => <p>x</p>;
export const A = defineComponent({ name: "a", transitions: {}, render });
"#;
    assert!(extract_manifest(nested, Path::new("components/a.tsx")).is_ok());
}

#[test]
fn components_json_uses_relative_source_labels() {
    let dir = json_fixture_dir("relative-source-test");
    std::fs::create_dir_all(dir.join("nested")).expect("nested dir");
    std::fs::write(
        dir.join("nested/a.tsx"),
        "const render = () => <p>x</p>;\nexport const A = defineComponent({ name: \"alpha\", transitions: {}, render });",
    )
    .expect("tsx");
    let components = compile_components(&dir).expect("compile");
    let json = components_json(&components);
    assert!(json.contains("\"source\":\"nested/a.tsx\""), "{json}");
    assert!(!json.contains(&dir.to_string_lossy().to_string()), "{json}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn template_lowering_supports_fragments_component_imports_and_template_literals() {
    let dir = json_fixture_dir("lower-imports");
    std::fs::write(dir.join("rule.html"), "<hr />").expect("rule");
    std::fs::write(
        dir.join("child.tsx"),
        "const render = () => <p>x</p>;\nexport const Child = defineComponent({ name: \"child-card\", transitions: {}, render });",
    )
    .expect("child");
    let source = r#"
import Rule from "./rule.html";
import Child from "./child";
import Named, { other } from "./child.tsx";
import "./child.tsx";
const render = ({ props }: any) => (
  <>
    <section class={`card${props.suffix}`} data-plain={`plain`}>
      <Rule tone="dark" />
      <Child label="Hi" island="child-island" />
      <Named />
      <><b>x</b></>
      <p>{`Hi ${props.name ?? ""}`}</p>
    </section>
    <aside></aside>
  </>
);
export const A = defineComponent({ name: "a", render, transitions: {} });
"#;
    let template = lower_template(source, &dir.join("a.tsx")).expect("lower");
    assert!(
        template.starts_with(
            "<link rel=\"insular-import\" href=\"./child.tsx\" as=\"child-card\" />\n<link rel=\"insular-import\" href=\"./rule.html\" as=\"rule\" />\n"
        ),
        "{template}"
    );
    assert_eq!(template.matches("./child.tsx").count(), 1, "{template}");
    let aliases = insular_core::template::Aliases::new()
        .with_precompiled(dir.join("child.tsx"), "<p>child</p>");
    let analyzed = insular_core::template::analyze::analyze_with_aliases(
        &template,
        &dir.join("a.html"),
        &aliases,
    )
    .expect("analyze lowered template");
    assert!(analyzed.imports.contains_key("child-card"), "{template}");
    assert!(
        template.contains(r#"class="card{{ suffix }}""#),
        "{template}"
    );
    assert!(template.contains(r#"data-plain="plain""#), "{template}");
    assert!(
        template.contains(r#"<rule tone="dark"></rule>"#),
        "{template}"
    );
    assert!(
        template.contains(r#"<child-card label="Hi" :island="child-island"></child-card>"#),
        "{template}"
    );
    let rendered = insular_core::template::render::render(
        &analyzed,
        &BTreeMap::new(),
        &insular_core::template::ast::AnalyzedSlots::default(),
    );
    assert!(
        rendered.contains(r#"data-insular-island="child-island""#),
        "{rendered}"
    );
    assert!(rendered.contains("data-insular-props="), "{rendered}");
    assert!(template.contains("<b>x</b>"), "{template}");
    assert!(
        template.contains("<p>Hi {{ (name ?? '') }}</p>"),
        "{template}"
    );
    assert!(template.contains("</section><aside></aside>"), "{template}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn template_lowering_handles_missing_unreadable_and_invalid_component_imports() {
    use std::os::unix::fs::PermissionsExt;

    let dir = json_fixture_dir("lower-import-errors");
    std::fs::write(dir.join("data.json"), "{}").expect("json");
    let source = r#"
import M1 from "./missing.html";
import M2 from "./missing";
import M3 from "./missing.tsx";
import data from "./data.json";
const render = () => <p>x</p>;
export const Z = defineComponent({ name: "z", render, transitions: {} });
"#;
    let template = lower_template(source, &dir.join("a.tsx")).expect("missing skipped");
    assert!(!template.contains("insular-import"), "{template}");

    let bare = "import M4 from \"package\";\nconst render = () => <p>x</p>;\nexport const Z = defineComponent({ name: \"z\", render, transitions: {} });";
    let error = lower_template(bare, &dir.join("a.tsx")).expect_err("bare package import");
    assert!(
        matches!(&error, TsxError::Import(message) if message.contains("must be a relative path")),
        "{error}"
    );

    std::fs::write(
        dir.join("blocked.tsx"),
        "const render = () => <p>x</p>;\nexport const B = defineComponent({ name: \"b\", transitions: {}, render });",
    )
    .expect("blocked");
    let blocked = dir.join("blocked.tsx");
    let mut permissions = std::fs::metadata(&blocked).expect("metadata").permissions();
    permissions.set_mode(0o000);
    std::fs::set_permissions(&blocked, permissions).expect("chmod 000");
    for specifier in ["./blocked", "./blocked.tsx"] {
        let source = format!(
            "import B from \"{specifier}\";\nconst render = () => <p>x</p>;\nexport const A = defineComponent({{ name: \"a\", render, transitions: {{}} }});"
        );
        let error = lower_template(&source, &dir.join("a.tsx")).expect_err("unreadable import");
        assert!(matches!(error, TsxError::Io(_)), "{error}");
    }
    let mut permissions = std::fs::metadata(&blocked).expect("metadata").permissions();
    permissions.set_mode(0o644);
    std::fs::set_permissions(&blocked, permissions).expect("chmod 644");

    std::fs::write(dir.join("invalid.tsx"), "export const x = 1;").expect("invalid");
    for specifier in ["./invalid", "./invalid.tsx"] {
        let source = format!(
            "import I from \"{specifier}\";\nconst render = () => <p>x</p>;\nexport const A = defineComponent({{ name: \"a\", render, transitions: {{}} }});"
        );
        let error = lower_template(&source, &dir.join("a.tsx")).expect_err("invalid manifest");
        assert!(matches!(error, TsxError::Manifest(_)), "{error}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tsx_values_convert_to_template_values() {
    use insular_core::Value;
    assert_eq!(TsxValue::Null.to_template_value(), Value::Null);
    assert_eq!(
        TsxValue::Boolean(true).to_template_value(),
        Value::Bool(true)
    );
    assert_eq!(
        TsxValue::Number("42".into()).to_template_value(),
        Value::Int(42)
    );
    assert_eq!(
        TsxValue::Number("1.5".into()).to_template_value(),
        Value::Float(1.5)
    );
    assert_eq!(
        TsxValue::Number("not-a-number".into()).to_template_value(),
        Value::from("not-a-number")
    );
    assert_eq!(
        TsxValue::String("x".into()).to_template_value(),
        Value::from("x")
    );
    assert_eq!(
        TsxValue::Array(vec![TsxValue::Null]).to_template_value(),
        Value::List(vec![Value::Null])
    );
    let mut map = std::collections::BTreeMap::new();
    map.insert("kind".to_string(), TsxValue::String("idle".into()));
    assert_eq!(
        TsxValue::Object(map).to_template_value(),
        Value::Map(std::collections::BTreeMap::from([(
            "kind".to_string(),
            Value::from("idle")
        )]))
    );
}

#[test]
fn precompiled_state_initial_value_renders_in_page() {
    let dir = json_fixture_dir("state-initial-page");
    std::fs::create_dir_all(dir.join("pages")).expect("pages dir");
    std::fs::create_dir_all(dir.join("components")).expect("components dir");
    std::fs::write(
        dir.join("components/card.tsx"),
        r#"type Props = { label: string };
const spec = state<{ kind: string }>()({ initial: { kind: "idle" }, variants: [] });
const render = ({ props, state }: { props: Props; state: { kind: string } }) => (
  <div><p>{props.label}</p><span>{state.kind}</span></div>
);
export const Card = defineComponent({ name: "card", state: spec, transitions: {}, render });
"#,
    )
    .expect("tsx");
    std::fs::write(
        dir.join("pages/index.html"),
        r#"<link rel="insular-import" href="../components/card.tsx"><card label="Hi"></card>"#,
    )
    .expect("page");
    let site = crate::Site::load(&dir).expect("site");
    let report = site.build(&crate::BuildOptions::default()).expect("build");
    let output = std::fs::read_to_string(report.out.join("index.html")).expect("html");
    assert!(output.contains("<p>Hi</p><span>idle</span>"), "{output}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn writes_authoring_types_and_preserves_existing_tsconfig() {
    let dir = json_fixture_dir("authoring");
    write_authoring_types(&dir).expect("authoring types");
    let runtime = std::fs::read_to_string(dir.join(".insular/runtime.d.ts")).expect("runtime dts");
    assert!(
        runtime.contains("export function state<State>()"),
        "{runtime}"
    );
    assert!(
        runtime.contains("export function defineComponent<Props, State>"),
        "{runtime}"
    );
    assert!(
        runtime.contains("export type TransitionResult<State> ="),
        "{runtime}"
    );
    assert!(
        runtime.contains("readonly effects?: readonly Effect[]"),
        "{runtime}"
    );
    for effect in [
        "export interface FocusEffect",
        "export interface ScrollIntoViewEffect",
        "export interface AfterEffect",
        "export interface AnimationEndEffect",
        "export interface RequestEffect",
        "export interface HistoryEffect",
        "export interface StorageEffect",
        "export interface EmitEffect",
        "export type Effect =",
        "export function focusOn(",
        "export function scrollIntoView(",
        "export function after(",
        "export function animationEnd(",
        "export function request(",
        "export const submitForm: typeof request;",
        "export function historyPush(",
        "export function historyReplace(",
        "export function storageSet(",
        "export function storageRemove(",
        "export function emitEvent(",
        "export interface BroadcastEffect",
        "export function broadcast(",
        "export type LifecycleName",
        "export interface LifecycleContext<Props, State>",
        "export interface UpdatedLifecycleContext<Props, State>",
        "export interface LifecycleHooks<Props, State>",
        "export interface ComponentEventSpec",
        "export type ComponentEvents",
        "readonly lifecycle?: LifecycleHooks<Props, State>;",
        "readonly events?: ComponentEvents;",
        "export function subscribe<T = unknown>(",
        "export function publish<T = unknown>(",
    ] {
        assert!(runtime.contains(effect), "missing {effect} in {runtime}");
    }
    assert!(
        runtime.contains("export function fragment(...children: unknown[]): VNode;"),
        "{runtime}"
    );
    assert!(
        runtime.contains("readonly fragment: typeof fragment"),
        "{runtime}"
    );
    for declaration in [
        "export function definePage<Props = Record<string, unknown>>(",
        "export function defineLayout<Props = Record<string, unknown>>(",
        "export interface PageDescriptor<Props>",
        "export interface LayoutDescriptor<Props>",
        "export interface PageContext<Props>",
        "export interface LayoutContext<Props>",
        "export type PageRender<Props>",
        "export type LayoutRender<Props>",
        "readonly defaults?: Partial<Props>;",
    ] {
        assert!(
            runtime.contains(declaration),
            "missing {declaration} in {runtime}"
        );
    }
    let components =
        std::fs::read_to_string(dir.join(".insular/components.d.ts")).expect("components dts");
    assert!(
        components.contains("declare module \"*.html\""),
        "{components}"
    );
    assert!(
        components.contains("declare module \"*.md\""),
        "{components}"
    );
    assert!(
        components.contains("declare module \"*.mdx\""),
        "{components}"
    );
    let tsconfig = std::fs::read_to_string(dir.join("tsconfig.json")).expect("tsconfig");
    assert!(tsconfig.contains("\"@insular/runtime\""), "{tsconfig}");
    assert!(
        tsconfig.contains("\"jsxFragmentFactory\": \"h.fragment\""),
        "{tsconfig}"
    );
    assert!(tsconfig.contains("components/**/*.tsx"), "{tsconfig}");
    assert!(tsconfig.contains("pages/**/*.tsx"), "{tsconfig}");
    assert!(tsconfig.contains("layouts/**/*.tsx"), "{tsconfig}");

    std::fs::write(dir.join("tsconfig.json"), "{}\n").expect("custom tsconfig");
    write_authoring_types(&dir).expect("refresh should work");
    assert_eq!(
        std::fs::read_to_string(dir.join("tsconfig.json")).expect("custom tsconfig"),
        "{}\n"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let blocked = json_fixture_dir("authoring-blocked");
    std::fs::write(blocked.join(".insular"), "not a directory").expect("blocked marker");
    let error = write_authoring_types(&blocked).expect_err("blocked path should fail");
    assert!(error.to_string().contains(".insular"), "{error}");
    let _ = std::fs::remove_dir_all(&blocked);

    let bad_runtime = json_fixture_dir("authoring-bad-runtime");
    std::fs::create_dir_all(bad_runtime.join(".insular/runtime.d.ts")).expect("runtime dir");
    let error = write_authoring_types(&bad_runtime).expect_err("runtime path should fail");
    assert!(error.to_string().contains("runtime.d.ts"), "{error}");
    let _ = std::fs::remove_dir_all(&bad_runtime);
}

#[test]
fn compile_components_allows_versioned_dist_copies_and_detects_their_paths() {
    let dir = json_fixture_dir("versioned-dist");
    let source = r#"const render = () => <div>card</div>;
export const Card = defineComponent({ name: "card", transitions: {}, render });
export default Card;
"#;
    std::fs::write(dir.join("card.tsx"), source).expect("root tsx");
    std::fs::create_dir_all(dir.join("card/dist/v1.0.0")).expect("v1 dir");
    std::fs::write(dir.join("card/dist/v1.0.0/card.tsx"), source).expect("v1 tsx");
    std::fs::create_dir_all(dir.join("card/dist/v2.0.0")).expect("v2 dir");
    std::fs::write(dir.join("card/dist/v2.0.0/card.tsx"), source).expect("v2 tsx");

    let compiled = compile_components(&dir).expect("versioned copies compile");
    assert_eq!(compiled.len(), 3);
    assert!(is_versioned_tsx_source(
        &dir,
        &dir.join("card/dist/v1.0.0/card.tsx")
    ));
    assert!(!is_versioned_tsx_source(&dir, &dir.join("card.tsx")));
    assert!(!is_versioned_tsx_source(
        &dir,
        &dir.join("card/dist/other/card.tsx")
    ));
    assert!(!is_versioned_tsx_source(
        &dir,
        &dir.join("card/dist/v/card.tsx")
    ));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn manifest_extracts_lifecycle_and_events_and_keeps_default_json_unchanged() {
    let source = r#"
const lifecycle = { updated: onUpdate, mount: onMount, mount: onMount };
const events = { drop: "drop", dragstart: { action: "start", selector: ".row" } };
const render = () => <p>x</p>;
export const A = defineComponent({ name: "a", transitions: {}, render, lifecycle, events });
"#;
    let manifest = extract_manifest(source, Path::new("components/a.tsx")).expect("manifest");
    assert_eq!(manifest.lifecycle, vec!["mount", "updated"]);
    assert_eq!(
        manifest.events,
        vec![
            TsxEventSpec {
                event: "dragstart".to_string(),
                action: "start".to_string(),
                selector: Some(".row".to_string()),
            },
            TsxEventSpec {
                event: "drop".to_string(),
                action: "drop".to_string(),
                selector: None,
            },
        ]
    );
    let json = manifest_json(&manifest);
    assert!(
        json.contains("\"lifecycle\":[\"mount\",\"updated\"]"),
        "{json}"
    );
    assert!(
        json.contains(
            "\"events\":[{\"event\":\"dragstart\",\"action\":\"start\",\"selector\":\".row\"},{\"event\":\"drop\",\"action\":\"drop\"}]"
        ),
        "{json}"
    );

    let inline = r#"
const render = () => <p>x</p>;
export const A = defineComponent({
  name: "a",
  transitions: {},
  render,
  lifecycle: { unmount: onUnmount },
  events: { "selection:change": { action: "changed", selector: ".item" }, ping: "ping" },
});
"#;
    let inline_manifest =
        extract_manifest(inline, Path::new("components/b.tsx")).expect("inline manifest");
    assert_eq!(inline_manifest.lifecycle, vec!["unmount"]);
    assert_eq!(
        inline_manifest.events,
        vec![
            TsxEventSpec {
                event: "ping".to_string(),
                action: "ping".to_string(),
                selector: None,
            },
            TsxEventSpec {
                event: "selection:change".to_string(),
                action: "changed".to_string(),
                selector: Some(".item".to_string()),
            },
        ]
    );
    assert!(manifest_json(&inline_manifest).contains("\"lifecycle\":[\"unmount\"]"));

    let plain = extract_manifest(
        "const render = () => <p>x</p>;\nexport const A = defineComponent({ name: \"a\", transitions: {}, render });",
        Path::new("components/plain.tsx"),
    )
    .expect("plain manifest");
    assert!(plain.lifecycle.is_empty());
    assert!(plain.events.is_empty());
    let plain_json = manifest_json(&plain);
    assert!(!plain_json.contains("\"lifecycle\""), "{plain_json}");
    assert!(!plain_json.contains("\"events\""), "{plain_json}");
}

#[test]
fn manifest_rejects_invalid_lifecycle_and_events_declarations() {
    let cases: &[(&str, &str)] = &[
        ("lifecycle: 1", "lifecycle"),
        (
            "lifecycle: { mounted: fn }",
            "unknown lifecycle hook `mounted`",
        ),
        ("lifecycle: { ...base }", "spread"),
        ("lifecycle: { [key]: fn }", "lifecycle hook key"),
        ("lifecycle: missingLifecycle", "lifecycle declaration"),
        ("events: 1", "events"),
        ("events: { ...base }", "spread"),
        ("events: { [key]: \"go\" }", "event key"),
        ("events: { \"\": \"go\" }", "event name"),
        ("events: { drop: 1 }", "events entry"),
        ("events: { drop: \"\" }", "action must not be empty"),
        (
            "events: { drop: { action: \"\", selector: \".row\" } }",
            "action must not be empty",
        ),
        (
            "events: { drop: { [key]: \"drop\", action: \"drop\" } }",
            "event option key",
        ),
        ("events: { drop: { selector: \".row\" } }", "action"),
        ("events: { drop: { action: 1 } }", "action"),
        (
            "events: { drop: { action: \"go\", selector: 1 } }",
            "selector",
        ),
        (
            "events: { drop: { action: \"go\", selector: \"\" } }",
            "selector",
        ),
        (
            "events: { drop: { action: \"go\", capture: true } }",
            "event option",
        ),
        ("events: { drop: { ...base, action: \"drop\" } }", "spread"),
        ("events: missingEvents", "events declaration"),
    ];
    for (clause, expected) in cases {
        let source = format!(
            "const render = () => <p>x</p>;\nexport const A = defineComponent({{ name: \"a\", transitions: {{}}, render, {clause} }});"
        );
        let error = extract_manifest(&source, Path::new("components/a.tsx"))
            .expect_err("invalid declaration should fail");
        match error {
            TsxError::Manifest(message) => assert!(
                message.contains(expected),
                "{clause}: expected `{expected}` in `{message}`"
            ),
            other => panic!("{clause}: expected manifest error, got {other}"),
        }
    }

    let bad_identifier = "const events = 5;\nconst render = () => <p>x</p>;\nexport const A = defineComponent({ name: \"a\", transitions: {}, render, events });";
    let error = extract_manifest(bad_identifier, Path::new("components/a.tsx"))
        .expect_err("identifier events must resolve to an object literal");
    assert!(matches!(error, TsxError::Manifest(message) if message.contains("object literal")));
}

#[test]
fn manifest_rejects_salt_reserved_event_names_with_locations() {
    for event in ["click", "input", "change", "keydown", "submit"] {
        let source = format!(
            r#"const render = () => <p>x</p>;
export const A = defineComponent({{
  name: "a",
  transitions: {{}},
  render,
  events: {{ {event}: "go" }},
}});
"#
        );
        let error = extract_manifest(&source, Path::new("components/a.tsx"))
            .expect_err("salt-reserved event should be rejected");
        match error {
            TsxError::Manifest(message) => {
                assert!(
                    message.contains("components/a.tsx:6:13"),
                    "{event}: expected located diagnostic, got `{message}`"
                );
                assert!(
                    message.contains(&format!("event `{event}`")),
                    "{event}: `{message}`"
                );
                assert!(message.contains("salt"), "{event}: `{message}`");
            }
            other => panic!("{event}: expected manifest error, got {other}"),
        }
    }
    let quoted = concat!(
        "const render = () => <p>x</p>;\n",
        "export const A = defineComponent({\n",
        "  name: \"a\",\n",
        "  transitions: {},\n",
        "  render,\n",
        "  events: { \"input\": \"go\" },\n",
        "});\n",
    );
    let error = extract_manifest(quoted, Path::new("components/a.tsx"))
        .expect_err("quoted salt-reserved event should be rejected");
    match error {
        TsxError::Manifest(message) => {
            assert!(message.contains("components/a.tsx:6:13"), "{message}");
            assert!(message.contains("event `input`"), "{message}");
        }
        other => panic!("expected manifest error, got {other}"),
    }
}

#[test]
fn island_module_features_are_tree_shaken_and_keep_default_output() {
    let source = r#"
const render = () => <p>x</p>;
export const A = defineComponent({ name: "a", transitions: {}, render });
"#;
    let js = lower_tsx(source, Path::new("components/a.tsx")).expect("lowering should succeed");
    let default_module = island_module(&js, "A");
    assert_eq!(
        default_module,
        island_module_with_features(&js, "A", &[], &[])
    );
    assert!(
        !default_module.contains("__lifecycleHook"),
        "{default_module}"
    );
    assert!(
        !default_module.contains("__componentEventListeners"),
        "{default_module}"
    );
    assert!(!default_module.contains("mounted:"), "{default_module}");
    assert!(!default_module.contains("updated:"), "{default_module}");
    assert!(!default_module.contains("unmounted:"), "{default_module}");

    let mount_only = island_module_with_features(&js, "A", &["mount".to_string()], &[]);
    assert!(
        mount_only.contains("lifecycleHook as __lifecycleHook"),
        "{mount_only}"
    );
    assert!(mount_only.contains("mounted:"), "{mount_only}");
    assert!(!mount_only.contains("updated:"), "{mount_only}");
    assert!(!mount_only.contains("unmounted:"), "{mount_only}");
    assert!(
        !mount_only.contains("__componentEventListeners"),
        "{mount_only}"
    );

    let all_hooks = island_module_with_features(
        &js,
        "A",
        &[
            "mount".to_string(),
            "updated".to_string(),
            "unmount".to_string(),
        ],
        &[],
    );
    assert!(all_hooks.contains("mounted:"), "{all_hooks}");
    assert!(all_hooks.contains("updated:"), "{all_hooks}");
    assert!(all_hooks.contains("unmounted:"), "{all_hooks}");
    assert_eq!(
        all_hooks
            .matches("lifecycleHook as __lifecycleHook")
            .count(),
        1,
        "{all_hooks}"
    );

    let events = vec![TsxEventSpec {
        event: "dragstart".to_string(),
        action: "start".to_string(),
        selector: Some(".row".to_string()),
    }];
    let events_module = island_module_with_features(&js, "A", &[], &events);
    assert!(
        events_module.contains("componentEventListeners as __componentEventListeners"),
        "{events_module}"
    );
    assert!(
        events_module.contains("__componentEventListeners(__component)"),
        "{events_module}"
    );
    assert!(
        !events_module.contains("__lifecycleHook"),
        "{events_module}"
    );
    assert!(!events_module.contains("mounted:"), "{events_module}");

    let both = island_module_with_features(&js, "A", &["updated".to_string()], &events);
    assert!(both.contains("__lifecycleHook"), "{both}");
    assert!(both.contains("__componentEventListeners"), "{both}");
    assert!(both.contains("updated:"), "{both}");
    assert!(!both.contains("mounted:"), "{both}");
}

#[test]
fn lifecycle_and_events_do_not_change_lowered_template_or_compiled_js() {
    let plain = r#"
const render = ({ state }: { state: { open: boolean } }) => <p>{state.open ? "open" : "closed"}</p>;
export const A = defineComponent({ name: "a", transitions: { toggle: () => ({ open: true }) }, render });
"#;
    let decorated = r#"
const render = ({ state }: { state: { open: boolean } }) => <p>{state.open ? "open" : "closed"}</p>;
export const A = defineComponent({
  name: "a",
  transitions: { toggle: () => ({ open: true }) },
  render,
  lifecycle: { mount: ({ root }: { root: Element }) => () => { root.removeAttribute("data-ready"); }, updated: ({ root }: { root: Element }) => { root.setAttribute("data-updated", "true"); } },
  events: { dragstart: { action: "toggle", selector: ".row" }, "selection:change": "toggle" },
});
"#;
    assert_eq!(
        lower_template(plain, Path::new("components/a.tsx")).expect("plain template"),
        lower_template(decorated, Path::new("components/a.tsx")).expect("decorated template")
    );
    let plain_js = lower_tsx(plain, Path::new("components/a.tsx")).expect("plain js");
    let decorated_js = lower_tsx(decorated, Path::new("components/a.tsx")).expect("decorated js");
    assert!(decorated_js.contains("lifecycle"), "{decorated_js}");
    assert!(decorated_js.contains("selection:change"), "{decorated_js}");
    let plain_module = island_module(&plain_js, "A");
    let decorated_manifest =
        extract_manifest(decorated, Path::new("components/a.tsx")).expect("manifest");
    let decorated_module = island_module_with_features(
        &decorated_js,
        "A",
        &decorated_manifest.lifecycle,
        &decorated_manifest.events,
    );
    assert!(!plain_module.contains("__lifecycleHook"), "{plain_module}");
    assert!(
        decorated_module.contains("__lifecycleHook"),
        "{decorated_module}"
    );
    assert!(
        decorated_module.contains("__componentEventListeners"),
        "{decorated_module}"
    );
}

#[test]
fn writes_typed_declarations_beside_components_with_valid_sidecars() {
    let dir = json_fixture_dir("authoring-sidecars");
    std::fs::create_dir_all(dir.join("components/widget")).expect("widget dir");
    std::fs::write(dir.join("components/card.html"), "<article></article>").expect("card html");
    std::fs::write(
        dir.join("components/card.types.ts"),
        "export type Props = { label: string };\n",
    )
    .expect("card sidecar");
    std::fs::write(dir.join("components/widget/widget.html"), "<div></div>").expect("widget html");
    std::fs::write(
        dir.join("components/widget/types.ts"),
        "export type Props = { tone?: \"a\" | \"b\" };\n",
    )
    .expect("widget sidecar");
    std::fs::write(dir.join("components/plain.html"), "<p></p>").expect("plain html");
    std::fs::write(dir.join("components/icon.svg"), "<svg></svg>").expect("icon svg");
    std::fs::write(
        dir.join("components/icon.types.ts"),
        "export type Props = { name: string };\n",
    )
    .expect("icon sidecar");
    std::fs::write(dir.join("components/bad.html"), "<p></p>").expect("bad html");
    std::fs::write(
        dir.join("components/bad.types.ts"),
        "export type Props = string;\n",
    )
    .expect("bad sidecar");

    write_authoring_types(&dir).expect("authoring types");
    let flat = std::fs::read_to_string(dir.join("components/card.d.html.ts")).expect("flat decl");
    assert!(
        flat.contains("import type { Props } from \"./card.types\";"),
        "{flat}"
    );
    assert!(
        flat.contains("declare const Component: (props: Props) => any;"),
        "{flat}"
    );
    assert!(flat.contains("export default Component;"), "{flat}");

    let directory = std::fs::read_to_string(dir.join("components/widget/widget.d.html.ts"))
        .expect("directory decl");
    assert!(
        directory.contains("import type { Props } from \"./types\";"),
        "{directory}"
    );
    let svg = std::fs::read_to_string(dir.join("components/icon.d.svg.ts")).expect("svg decl");
    assert!(
        svg.contains("import type { Props } from \"./icon.types\";"),
        "{svg}"
    );
    assert!(!dir.join("components/plain.d.html.ts").exists());
    assert!(!dir.join("components/bad.d.html.ts").exists());
    let _ = std::fs::remove_dir_all(&dir);

    let blocked = json_fixture_dir("authoring-sidecar-blocked");
    std::fs::create_dir_all(blocked.join("components/card.d.html.ts")).expect("blocker dir");
    std::fs::write(blocked.join("components/card.html"), "<p></p>").expect("html");
    std::fs::write(
        blocked.join("components/card.types.ts"),
        "export type Props = { label: string };\n",
    )
    .expect("sidecar");
    let error = write_authoring_types(&blocked).expect_err("blocked declaration path");
    assert!(error.to_string().contains("card.d.html.ts"), "{error}");
    let _ = std::fs::remove_dir_all(&blocked);
}
