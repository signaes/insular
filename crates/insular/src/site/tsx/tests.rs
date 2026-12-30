use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{
    CompiledComponent, PropSpec, StateSpec, TsxComponentManifest, TsxError, TsxValue,
    compile_components, compile_to_dir, components_json, discover_tsx_components, extract_manifest,
    lower_template, lower_tsx, manifest_json,
};

const SAMPLE: &str = r#"
import { defineComponent, state } from "./runtime";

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
        js: String::new(),
        template: "<p>\"x\"</p>".to_string(),
        usage: Default::default(),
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
            "const render = () => (<><span>x</span></>);\nexport const A = defineComponent({ name: \"a\", render, transitions: {} });",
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
            "const render = ({ props }) => <p>{props.ok ? null : \"x\"}</p>;\nexport const A = defineComponent({ name: \"a\", render, transitions: {} });",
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
        template.contains("data-insular-salt-click='{\"a\":[\"toggle\"]}'"),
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
        r#"{"title":"Oi","nested":{"count":2},"enabled":true}"#,
    )
    .expect("json fixture");
    let source = r#"
import data from "./data.json";
import { title as heading } from "./data.json";
type Props = { label: string };
const render = ({ props }: { props: Props }) => (
  <p>
    <span>{props.label}</span>
    <b>{data.title}</b>
    <i>{heading}</i>
    <em>{data.nested.count}</em>
  </p>
);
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
    assert!(rendered.contains("<span>Hi</span>"), "{rendered}");
    assert!(rendered.contains("<b>Oi</b>"), "{rendered}");
    assert!(rendered.contains("<i>Oi</i>"), "{rendered}");
    assert!(rendered.contains("<em>2</em>"), "{rendered}");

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
