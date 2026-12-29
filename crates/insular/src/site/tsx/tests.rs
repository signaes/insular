use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{
    CompiledComponent, PropSpec, StateSpec, TsxComponentManifest, TsxError, TsxValue,
    compile_components, compile_to_dir, components_json, discover_tsx_components, extract_manifest,
    lower_tsx, manifest_json,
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
        "export const A = defineComponent({ name: \"alpha\", transitions: {} });",
    )
    .expect("fixture should write");

    let compiled = compile_components(&dir).expect("compilation should succeed");
    assert_eq!(compiled.len(), 2);
    assert_eq!(compiled[0].manifest.name, "alpha");
    assert!(compiled[0].js.contains("defineComponent"));
    assert_eq!(compiled[1].manifest.name, "counter-card");
    assert!(compiled[1].js.contains("h(\"span\""), "{}", compiled[1].js);

    let json = components_json(&compiled);
    assert!(json.contains("\"schemaVersion\":1"), "{json}");
    assert!(json.contains("\"name\":\"counter-card\""), "{json}");
    assert!(json.contains("\"manifest\":"), "{json}");

    let written = compile_to_dir(&dir, &out).expect("artifact write should succeed");
    assert_eq!(written.len(), 2);
    assert!(out.join("alpha.js").is_file());
    assert!(out.join("counter-card.js").is_file());
    let manifest = std::fs::read_to_string(out.join("components.json")).expect("manifest exists");
    assert_eq!(manifest, json);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn components_json_escapes_quotes_and_rejects_duplicates_and_io_errors() {
    let component = CompiledComponent {
        source: PathBuf::from("a\"b\\c\n.tsx"),
        js: String::new(),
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
        "export const A = defineComponent({ name: \"same\", transitions: {} });",
    )
    .expect("fixture should write");
    std::fs::write(
        dir.join("b.tsx"),
        "export const B = defineComponent({ name: \"same\", transitions: {} });",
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
