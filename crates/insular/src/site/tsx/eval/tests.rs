//! Tests for the deterministic Rust TSX evaluator.

use super::*;
use crate::site::tsx::TsxValue;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

fn temp_dir(name: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "insular-tsx-eval-{}-{name}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn obj(pairs: &[(&str, TsxValue)]) -> TsxValue {
    TsxValue::Object(
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), value.clone()))
            .collect(),
    )
}

fn text(value: &str) -> TsxValue {
    TsxValue::String(value.to_string())
}

fn number(value: i64) -> TsxValue {
    TsxValue::Number(value.to_string())
}

fn context(pairs: &[(&str, TsxValue)]) -> BTreeMap<String, TsxValue> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_string(), value.clone()))
        .collect()
}

fn component_with_transition(handler: &str) -> String {
    format!(
        r#"type S = {{ kind: "idle" | "active"; count: number }};
const render = () => <p>x</p>;
export const C = defineComponent({{
  name: "c",
  transitions: {{ go: {handler} }},
  render,
}});
"#
    )
}

fn eval_go(expression: &str) -> Result<TsxValue, TsxError> {
    let source = component_with_transition(&format!("() => ({expression})"));
    let path = Path::new("components/c.tsx");
    match evaluate_transition(&source, path, "go", &context(&[]))? {
        TransitionOutcome::State(value) => Ok(value),
        TransitionOutcome::Wrapper { .. } => panic!("expected plain state"),
    }
}

#[test]
fn evaluates_state_specs_from_constants_and_json_imports() {
    let dir = temp_dir("state");
    std::fs::write(
        dir.join("data.json"),
        r#"{"start":{"kind":"idle","count":2.5},"variants":[{"kind":"idle","count":2.5},{"kind":"active","count":0}],"title":"Hi","flag":true,"nothing":null,"list":[1,2]}"#,
    )
    .expect("json");
    let source = r#"import data from "./data.json";
import "./data.json";
import type { Ignored } from "./data.json";
import { title as heading, "title" as quotedTitle } from "./data.json";
import * as everything from "./data.json";
const initial = { kind: data.start.kind, count: data.start.count, ok: data.flag, n: data.nothing, list: data.list };
const variants = [...data.variants, { kind: "active", count: 1 }];
const spec = state<{ kind: string; count: number; ok: boolean; n: null; list: number[] }>()({ initial, variants });
const render = () => <p>{heading}{quotedTitle}{everything.title}</p>;
export const C = defineComponent({ name: "c", state: spec, transitions: {}, render });
"#;
    let spec = evaluate_state_spec(source, &dir.join("c.tsx"))
        .expect("state spec")
        .expect("has state");
    assert_eq!(
        spec.initial,
        obj(&[
            ("kind", text("idle")),
            ("count", TsxValue::Number("2.5".to_string())),
            ("ok", TsxValue::Boolean(true)),
            ("n", TsxValue::Null),
            ("list", TsxValue::Array(vec![number(1), number(2)])),
        ])
    );
    assert_eq!(spec.variants.len(), 3);
    assert_eq!(
        spec.variants[2],
        obj(&[("kind", text("active")), ("count", number(1))])
    );
    let ts_path = dir.join("c.ts");
    let simple = "type S = number; const spec = state<S>()({ initial: 1, variants: [2] }); const render = () => 1; export const C = defineComponent({ name: \"c\", state: spec, transitions: {}, render });";
    let spec = evaluate_state_spec(simple, &ts_path)
        .expect("ts path")
        .expect("state");
    assert_eq!(spec.initial, number(1));

    let no_state = r#"const render = () => <p>x</p>;
export const C = defineComponent({ name: "c", transitions: {}, render });
"#;
    assert_eq!(
        evaluate_state_spec(no_state, &dir.join("c.tsx")).expect("none"),
        None
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reports_state_spec_evaluation_and_shape_errors() {
    let dir = temp_dir("state-errors");
    let path = dir.join("c.tsx");
    let cases: &[(&str, &str)] = &[
        (
            "const spec = state<S>()({ initial: missing, variants: [] });\nconst render = () => <p/>;\nexport const C = defineComponent({ name: \"c\", state: spec, transitions: {}, render });",
            "unknown identifier `missing`",
        ),
        (
            "const spec = 1;\nconst render = () => <p/>;\nexport const C = defineComponent({ name: \"c\", state: spec, transitions: {}, render });",
            "must call state<State>()",
        ),
        (
            "const render = () => <p/>;\nexport const C = defineComponent({ name: \"c\", state: 1, transitions: {}, render });",
            "state must reference",
        ),
        (
            "const render = () => <p/>;\nexport const C = defineComponent({ name: \"c\", state: spec, transitions: {}, render });",
            "state declaration `spec` not found",
        ),
        (
            "const spec = state<S>()(1);\nconst render = () => <p/>;\nexport const C = defineComponent({ name: \"c\", state: spec, transitions: {}, render });",
            "requires an object literal",
        ),
        (
            "const spec = state<S>()({ variants: [] });\nconst render = () => <p/>;\nexport const C = defineComponent({ name: \"c\", state: spec, transitions: {}, render });",
            "requires an initial value",
        ),
        (
            "const spec = state<S>()({ initial: 1 });\nconst render = () => <p/>;\nexport const C = defineComponent({ name: \"c\", state: spec, transitions: {}, render });",
            "requires variants",
        ),
        (
            "const spec = state<S>()({ initial: 1, variants: {} });\nconst render = () => <p/>;\nexport const C = defineComponent({ name: \"c\", state: spec, transitions: {}, render });",
            "variants must be an array literal",
        ),
        (
            "const spec = state<S>()({ initial: 1, variants: [1, , 2] });\nconst render = () => <p/>;\nexport const C = defineComponent({ name: \"c\", state: spec, transitions: {}, render });",
            "array holes are not supported",
        ),
        ("const render = () => <p/>;", "no exported defineComponent"),
    ];
    for (source, expected) in cases {
        let error = evaluate_state_spec(source, &path).expect_err("must fail");
        assert!(
            error.to_string().contains(expected),
            "expected `{expected}` in `{error}`"
        );
    }

    let malformed = evaluate_state_spec("export const C = (", &path).expect_err("parse");
    assert!(matches!(malformed, TsxError::Parse(_)), "{malformed}");

    std::fs::write(dir.join("bad.json"), "{not json").expect("bad json");
    let invalid_json = "import d from \"./bad.json\"; const spec = state<S>()({ initial: d, variants: [] }); const render = () => <p/>; export const C = defineComponent({ name: \"c\", state: spec, transitions: {}, render });";
    let error = evaluate_state_spec(invalid_json, &path).expect_err("bad json");
    assert!(error.to_string().contains("invalid JSON import"), "{error}");

    let missing_json = "import d from \"./missing.json\"; const spec = state<S>()({ initial: d, variants: [] }); const render = () => <p/>; export const C = defineComponent({ name: \"c\", state: spec, transitions: {}, render });";
    let error = evaluate_state_spec(missing_json, &path).expect_err("missing json");
    assert!(
        error.to_string().contains("cannot read JSON import"),
        "{error}"
    );

    let bare_json = "import d from \"pkg/data.json\"; const spec = state<S>()({ initial: d, variants: [] }); const render = () => <p/>; export const C = defineComponent({ name: \"c\", state: spec, transitions: {}, render });";
    let error = evaluate_state_spec(bare_json, &path).expect_err("bare json");
    assert!(
        error.to_string().contains("must be a relative path"),
        "{error}"
    );

    std::fs::write(dir.join("points.json"), r#"{"ok":1}"#).expect("points");
    let missing_named = "import { nope } from \"./points.json\"; const spec = state<S>()({ initial: nope, variants: [] }); const render = () => <p/>; export const C = defineComponent({ name: \"c\", state: spec, transitions: {}, render });";
    let error = evaluate_state_spec(missing_named, &path).expect_err("missing named export");
    assert!(
        error.to_string().contains("has no export `nope`"),
        "{error}"
    );
    std::fs::write(dir.join("list.json"), "[1,2]").expect("list");
    let non_object_named = "import { x } from \"./list.json\"; const spec = state<S>()({ initial: x, variants: [] }); const render = () => <p/>; export const C = defineComponent({ name: \"c\", state: spec, transitions: {}, render });";
    let error = evaluate_state_spec(non_object_named, &path).expect_err("non-object named export");
    assert!(
        error.to_string().contains("cannot read property `x`"),
        "{error}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn evaluates_plain_bridge_and_wrapped_transition_outcomes() {
    let source = r##"type S = { kind: "idle" | "active"; count: number };
const initial = { kind: "active", count: 1 };
const transitions = {
  increment: ({ state }) => ({ kind: "active", count: state.count + 1 }),
  toggle: ({ state }) => state.kind === "active" ? { kind: "idle", count: 0 } : state,
  block: ({ state }) => {
    const next = { ...state, count: state.count * 2 };
    return next;
  },
  wrapped: () => ({
    state: { kind: "idle", count: 0 },
    effects: [focusOn("#name"), after(140, "closed"), emitEvent("opened", { ok: true })],
  }),
  bridged: ({ props }) => ({
    bridge: { target: "#panel", swap: "innerHTML", history: "push", url: `/p/${props.slug}` },
  }),
  withContext: ({ props, arg }) => ({ label: props.label, value: arg ?? "none" }),
  contextual: (ctx) => ctx.state.count,
  plain: () => null,
  expressionBlock: () => { 1; },
  nullArg: () => { return; },
};
const render = () => <p/>;
export const C = defineComponent({ name: "c", state: { initial, variants: [initial] }, transitions, render });
"##;
    let path = Path::new("components/c.tsx");
    let state = obj(&[("kind", text("active")), ("count", number(1))]);
    let props = obj(&[("slug", text("demo")), ("label", text("Hi"))]);

    let outcome = evaluate_transition(
        source,
        path,
        "increment",
        &context(&[("state", state.clone())]),
    )
    .expect("increment");
    assert_eq!(
        outcome,
        TransitionOutcome::State(obj(&[("kind", text("active")), ("count", number(2))]))
    );

    let outcome = evaluate_transition(
        source,
        path,
        "toggle",
        &context(&[(
            "state",
            obj(&[("kind", text("idle")), ("count", number(0))]),
        )]),
    )
    .expect("toggle");
    assert_eq!(
        outcome,
        TransitionOutcome::State(obj(&[("kind", text("idle")), ("count", number(0))]))
    );

    let outcome = evaluate_transition(source, path, "block", &context(&[("state", state.clone())]))
        .expect("block");
    assert_eq!(
        outcome,
        TransitionOutcome::State(obj(&[("kind", text("active")), ("count", number(2))]))
    );

    let outcome = evaluate_transition(source, path, "wrapped", &context(&[])).expect("wrapped");
    match outcome {
        TransitionOutcome::Wrapper {
            state,
            bridge,
            effects,
        } => {
            assert_eq!(
                state,
                Some(obj(&[("kind", text("idle")), ("count", number(0))]))
            );
            assert_eq!(bridge, None);
            assert_eq!(effects.len(), 3);
            assert!(
                matches!(&effects[0], TsxValue::Object(map) if map.get("t") == Some(&text("focus")))
            );
        }
        other => panic!("expected wrapper, got {other:?}"),
    }

    let outcome = evaluate_transition(
        source,
        path,
        "bridged",
        &context(&[("props", props.clone())]),
    )
    .expect("bridged");
    match outcome {
        TransitionOutcome::Wrapper {
            state,
            bridge: Some(bridge),
            effects,
        } => {
            assert_eq!(state, None);
            assert!(effects.is_empty());
            assert_eq!(
                bridge,
                obj(&[
                    ("target", text("#panel")),
                    ("swap", text("innerHTML")),
                    ("history", text("push")),
                    ("url", text("/p/demo")),
                ])
            );
        }
        other => panic!("expected bridge wrapper, got {other:?}"),
    }

    let outcome = evaluate_transition(
        source,
        path,
        "withContext",
        &context(&[("props", props), ("arg", obj(&[("index", number(2))]))]),
    )
    .expect("withContext");
    assert_eq!(
        outcome,
        TransitionOutcome::State(obj(&[
            ("label", text("Hi")),
            ("value", obj(&[("index", number(2))])),
        ]))
    );

    let outcome = evaluate_transition(
        source,
        path,
        "contextual",
        &context(&[("state", obj(&[("count", number(7))]))]),
    )
    .expect("contextual");
    assert_eq!(outcome, TransitionOutcome::State(number(7)));

    let outcome = evaluate_transition(source, path, "plain", &context(&[])).expect("plain");
    assert_eq!(outcome, TransitionOutcome::State(TsxValue::Null));

    let error =
        evaluate_transition(source, path, "expressionBlock", &context(&[])).expect_err("no return");
    assert!(
        error.to_string().contains("did not return a value"),
        "{error}"
    );

    let outcome = evaluate_transition(source, path, "nullArg", &context(&[])).expect("nullArg");
    assert_eq!(outcome, TransitionOutcome::State(TsxValue::Null));
}

#[test]
fn reports_transition_evaluation_errors() {
    let path = Path::new("components/c.tsx");
    let base = component_with_transition("() => 1");
    let no_descriptor = evaluate_transition("export const x = 1;", path, "go", &context(&[]))
        .expect_err("missing descriptor");
    assert!(
        no_descriptor
            .to_string()
            .contains("no exported defineComponent"),
        "{no_descriptor}"
    );
    let error = evaluate_transition(&base, path, "nope", &context(&[])).expect_err("missing");
    assert!(
        error
            .to_string()
            .contains("transition `nope` is not declared"),
        "{error}"
    );

    let no_transitions =
        "const render = () => <p/>;\nexport const C = defineComponent({ name: \"c\", render });";
    let error = evaluate_transition(no_transitions, path, "go", &context(&[])).expect_err("none");
    assert!(
        error.to_string().contains("declares no transitions"),
        "{error}"
    );

    let bad_transitions = "const transitions = 1;\nconst render = () => <p/>;\nexport const C = defineComponent({ name: \"c\", transitions, render });";
    let error = evaluate_transition(bad_transitions, path, "go", &context(&[])).expect_err("bad");
    assert!(
        error
            .to_string()
            .contains("transitions declaration `transitions` must be an object literal"),
        "{error}"
    );

    let missing_transitions = "const transitions = other;\nconst render = () => <p/>;\nexport const C = defineComponent({ name: \"c\", transitions: other, render });";
    let error = evaluate_transition(missing_transitions, path, "go", &context(&[]))
        .expect_err("missing decl");
    assert!(
        error
            .to_string()
            .contains("transitions declaration `other` not found"),
        "{error}"
    );

    let not_object = "const render = () => <p/>;\nexport const C = defineComponent({ name: \"c\", transitions: 1, render });";
    let error = evaluate_transition(not_object, path, "go", &context(&[])).expect_err("not obj");
    assert!(
        error
            .to_string()
            .contains("transitions must be an object literal"),
        "{error}"
    );

    let not_function = component_with_transition("1");
    let error = evaluate_transition(&not_function, path, "go", &context(&[])).expect_err("not fn");
    assert!(
        error
            .to_string()
            .contains("transition handler must be an arrow function"),
        "{error}"
    );

    let function_form = component_with_transition("function () { return 1; }");
    let error =
        evaluate_transition(&function_form, path, "go", &context(&[])).expect_err("function form");
    assert!(
        error
            .to_string()
            .contains("transition handler must be an arrow function"),
        "{error}"
    );

    let destructured = component_with_transition("() => { const { a } = { a: 1 }; return a; }");
    let error =
        evaluate_transition(&destructured, path, "go", &context(&[])).expect_err("destructured");
    assert!(
        error
            .to_string()
            .contains("destructured local declarations"),
        "{error}"
    );

    let no_initializer = component_with_transition("() => { let a; return a; }");
    let error =
        evaluate_transition(&no_initializer, path, "go", &context(&[])).expect_err("no init");
    assert!(
        error.to_string().contains("requires an initializer"),
        "{error}"
    );

    let unsupported_statement =
        component_with_transition("() => { if (true) { return 1; } return 2; }");
    let error = evaluate_transition(&unsupported_statement, path, "go", &context(&[]))
        .expect_err("statement");
    assert!(
        error.to_string().contains("unsupported statement"),
        "{error}"
    );

    let bad_effects = "const transitions = { go: () => ({ state: 1, effects: 1 }) };\nconst render = () => <p/>;\nexport const C = defineComponent({ name: \"c\", transitions, render });";
    let error = evaluate_transition(bad_effects, path, "go", &context(&[])).expect_err("effects");
    assert!(
        error.to_string().contains("effects must be an array"),
        "{error}"
    );

    let parameter_forms = component_with_transition("({ state: s, arg: { a } }) => 1");
    let outcome = evaluate_transition(&parameter_forms, path, "go", &context(&[]))
        .expect("nested param ignored");
    assert_eq!(outcome, TransitionOutcome::State(number(1)));
    let computed_param = component_with_transition("({ [key]: value }) => 1");
    let outcome = evaluate_transition(&computed_param, path, "go", &context(&[]))
        .expect("computed param ignored");
    assert_eq!(outcome, TransitionOutcome::State(number(1)));
    let array_param = component_with_transition("([a]) => 1");
    let outcome =
        evaluate_transition(&array_param, path, "go", &context(&[])).expect("array param ignored");
    assert_eq!(outcome, TransitionOutcome::State(number(1)));
}

#[test]
fn evaluates_expression_operators_and_literals() {
    let cases: &[(&str, TsxValue)] = &[
        ("42", number(42)),
        ("-2", number(-2)),
        ("+true", number(1)),
        ("1.5", TsxValue::Number("1.5".to_string())),
        ("true", TsxValue::Boolean(true)),
        ("null", TsxValue::Null),
        ("'x'", text("x")),
        ("\"y\"", text("y")),
        ("`a${1}b${true}`", text("a1btrue")),
        ("1 + 2", number(3)),
        ("'a' + 1", text("a1")),
        ("1 + 'b'", text("1b")),
        ("5 - 2", number(3)),
        ("4 * 3", number(12)),
        ("7 / 2", TsxValue::Number("3.5".to_string())),
        ("7 % 4", number(3)),
        ("1 < 2", TsxValue::Boolean(true)),
        ("2 <= 2", TsxValue::Boolean(true)),
        ("3 > 2", TsxValue::Boolean(true)),
        ("2 >= 2", TsxValue::Boolean(true)),
        ("'a' < 'b'", TsxValue::Boolean(true)),
        ("1 === 1", TsxValue::Boolean(true)),
        ("1 !== 2", TsxValue::Boolean(true)),
        ("1 == 1", TsxValue::Boolean(true)),
        ("1 != 2", TsxValue::Boolean(true)),
        ("0 || 'fallback'", text("fallback")),
        ("1 && 'yes'", text("yes")),
        ("null ?? 'default'", text("default")),
        ("false && 'no'", TsxValue::Boolean(false)),
        ("true || 'no'", TsxValue::Boolean(true)),
        ("true ? 1 : 2", number(1)),
        ("false ? 1 : 2", number(2)),
        ("null ? 1 : 2", number(2)),
        ("!0", TsxValue::Boolean(true)),
        ("typeof 'x'", text("string")),
        ("typeof 1", text("number")),
        ("typeof true", text("boolean")),
        ("typeof null", text("object")),
        ("typeof {}", text("object")),
        ("void 0", TsxValue::Null),
        (
            "[1, ...[2, 3]]",
            TsxValue::Array(vec![number(1), number(2), number(3)]),
        ),
        (
            "({ a: 1, 'b': 2, 3: 4, ...{ c: 5 } })",
            obj(&[
                ("a", number(1)),
                ("b", number(2)),
                ("3", number(4)),
                ("c", number(5)),
            ]),
        ),
        ("({ a: { b: [10, 20] } }).a.b[1]", number(20)),
        ("({ a: 1 })['a']", number(1)),
        ("({ a: 1 })[\"missing\"]", TsxValue::Null),
        ("[1][5]", TsxValue::Null),
        ("[1][-1]", TsxValue::Null),
        ("[1][1.5]", TsxValue::Null),
        ("Number('3')", number(3)),
        ("Number(true)", number(1)),
        ("Number(null)", number(0)),
        ("Number('  ')", number(0)),
        ("String(123)", text("123")),
        ("String([1, null, 2])", text("1,,2")),
        ("String({})", text("[object Object]")),
        ("Boolean('x')", TsxValue::Boolean(true)),
        ("(1 as const)", number(1)),
        ("(1 satisfies number)", number(1)),
        ("({ a: 1 }!).a", number(1)),
        ("(1)", number(1)),
        ("'' || 'fallback'", text("fallback")),
        ("[] || 'fallback'", TsxValue::Array(Vec::new())),
        ("String(null)", text("null")),
        ("String(true)", text("true")),
        ("`raw\\n`", text("raw\n")),
        ("Number('NaN')", TsxValue::Number("NaN".to_string())),
    ];
    for (expression, expected) in cases {
        let value = eval_go(expression).unwrap_or_else(|error| panic!("{expression}: {error}"));
        assert_eq!(&value, expected, "expression {expression}");
    }
}

#[test]
fn resolves_constants_and_reports_expression_errors() {
    let source = component_with_transition("() => VALUE");
    let source = source.replace(
        "const render",
        "const VALUE = base + 1;\nconst base = 2;\nconst render",
    );
    let outcome = evaluate_transition(&source, Path::new("components/c.tsx"), "go", &context(&[]))
        .expect("const lookup");
    assert_eq!(outcome, TransitionOutcome::State(number(3)));

    let cyclic = "const a = b;\nconst b = a;\n".to_string() + &component_with_transition("() => a");
    let error = evaluate_transition(&cyclic, Path::new("components/c.tsx"), "go", &context(&[]))
        .expect_err("cycle");
    assert!(
        error.to_string().contains("cyclic constant reference"),
        "{error}"
    );

    let cases: &[(&str, &str)] = &[
        ("() => missing", "unknown identifier `missing`"),
        ("() => [1, , 2]", "array holes"),
        ("() => [...1]", "array spread requires an array"),
        ("() => ({ ...1 })", "object spread requires an object"),
        ("() => ({ [key]: 1 })", "unsupported object key"),
        (
            "() => ({ get a() { return 1; } })",
            "unsupported object key",
        ),
        ("() => ({ [\"a\"]: 1 }).a", ""),
        ("() => (1)(2)", "only direct named calls"),
        ("() => foo(1)", "unsupported call `foo`"),
        ("() => Math.max(1, 2)", "only direct named calls"),
        ("() => Number(1, 2)", "requires exactly one argument"),
        ("() => Number('nope')", "invalid number literal"),
        (
            "() => { const xs = [1]; return Number(...xs); }",
            "spread arguments",
        ),
        ("() => 1 / 0", "division by zero"),
        ("() => 1 % 0", "remainder by zero"),
        ("() => 1 <= 'x'", "relational comparison requires"),
        (
            "() => Number('NaN') < 1",
            "cannot compare non-finite numbers",
        ),
        ("() => 'a' * 2", "invalid number literal"),
        ("() => 2 - 'x'", "invalid number literal"),
        ("() => +'x'", "invalid number literal"),
        ("() => -'x'", "invalid number literal"),
        ("() => [1] - 1", "cannot convert collection"),
        ("() => 1 << 2", "unsupported binary operator"),
        ("() => ~1", "unsupported unary operator"),
        ("() => (() => 1)", "unsupported expression"),
        ("() => 1?.[0]", "unsupported expression"),
        ("() => ({ a: 1 }).missing", ""),
        ("() => (1).a", "cannot read property `a`"),
        ("() => ({ a: 1 })[0]", "computed member access requires"),
        (
            "() => { const { a } = { a: 1 }; return a; }",
            "destructured",
        ),
        ("() => ({})", ""),
        ("() => ({ a: 1 } + 1)", "cannot convert collection"),
        ("() => 1 + 2", ""),
        ("() => 1", ""),
    ];
    for (handler, expected) in cases {
        let result = evaluate_transition(
            &component_with_transition(handler),
            Path::new("components/c.tsx"),
            "go",
            &context(&[]),
        );
        match result {
            Ok(_) => assert!(
                expected.is_empty(),
                "handler `{handler}` should fail with `{expected}`"
            ),
            Err(error) => {
                assert!(
                    !expected.is_empty(),
                    "handler `{handler}` unexpectedly failed: {error}"
                );
                let message = error.to_string();
                assert!(
                    message.contains(expected),
                    "handler `{handler}`: expected `{expected}` in `{message}`"
                );
            }
        }
    }

    let overflow = "() => 1e308 * 1e308";
    let error = evaluate_transition(
        &component_with_transition(overflow),
        Path::new("components/c.tsx"),
        "go",
        &context(&[]),
    )
    .expect_err("overflow");
    assert!(
        error.to_string().contains("non-finite arithmetic result"),
        "{error}"
    );
}

#[test]
fn step_budget_stops_adversarial_evaluation() {
    let source = "const render = () => <p/>;\nexport const C = defineComponent({ name: \"c\", transitions: {}, render });";
    let path = Path::new("components/c.tsx");
    let result = with_program(source, path, |program| {
        let mut evaluator = Evaluator::new(program, source, path);
        evaluator.steps = 0;
        Ok(evaluator.step(0).map_err(|error| error.message))
    })
    .expect("parse");
    assert_eq!(
        result.expect_err("budget"),
        "evaluation step budget exceeded"
    );
}

#[test]
fn evaluates_effect_constructors_and_their_argument_errors() {
    let cases: &[(&str, TsxValue)] = &[
        (
            "focusOn('#a')",
            obj(&[("t", text("focus")), ("selector", text("#a"))]),
        ),
        (
            "focusOn('#a', { select: true })",
            obj(&[
                ("t", text("focus")),
                ("selector", text("#a")),
                ("select", TsxValue::Boolean(true)),
            ]),
        ),
        (
            "scrollIntoView('#a', { block: 'center' })",
            obj(&[
                ("t", text("scrollIntoView")),
                ("selector", text("#a")),
                ("block", text("center")),
            ]),
        ),
        (
            "scrollIntoView('#a', {})",
            obj(&[("t", text("scrollIntoView")), ("selector", text("#a"))]),
        ),
        (
            "scrollIntoView('#a')",
            obj(&[("t", text("scrollIntoView")), ("selector", text("#a"))]),
        ),
        (
            "focusOn('#a', {})",
            obj(&[("t", text("focus")), ("selector", text("#a"))]),
        ),
        (
            "after(10, 'next', 5)",
            obj(&[
                ("t", text("after")),
                ("ms", number(10)),
                ("action", text("next")),
                ("arg", number(5)),
            ]),
        ),
        (
            "animationEnd('#a', 'done')",
            obj(&[
                ("t", text("animationend")),
                ("selector", text("#a")),
                ("action", text("done")),
            ]),
        ),
        (
            "request({ url: '/x', target: '#a' })",
            obj(&[
                ("t", text("request")),
                ("url", text("/x")),
                ("target", text("#a")),
            ]),
        ),
        (
            "submitForm({ url: '/x' })",
            obj(&[("t", text("request")), ("url", text("/x"))]),
        ),
        (
            "historyPush('/x')",
            obj(&[
                ("t", text("history")),
                ("url", text("/x")),
                ("mode", text("push")),
            ]),
        ),
        (
            "historyReplace('/x')",
            obj(&[
                ("t", text("history")),
                ("url", text("/x")),
                ("mode", text("replace")),
            ]),
        ),
        (
            "storageSet('session', 'k', 'v')",
            obj(&[
                ("t", text("storage")),
                ("area", text("session")),
                ("op", text("set")),
                ("key", text("k")),
                ("value", text("v")),
            ]),
        ),
        (
            "storageRemove('local', 'k')",
            obj(&[
                ("t", text("storage")),
                ("area", text("local")),
                ("op", text("remove")),
                ("key", text("k")),
            ]),
        ),
        (
            "emitEvent('open', { a: 1 })",
            obj(&[
                ("t", text("emit")),
                ("name", text("open")),
                ("detail", obj(&[("a", number(1))])),
            ]),
        ),
        (
            "broadcast('sync')",
            obj(&[("t", text("broadcast")), ("name", text("sync"))]),
        ),
    ];
    for (expression, expected) in cases {
        assert_eq!(
            &eval_go(expression).expect(expression),
            expected,
            "{expression}"
        );
    }
    let errors: &[(&str, &str)] = &[
        ("focusOn(1)", "requires a string selector"),
        ("focusOn('#a', 1)", "cannot read property"),
        ("scrollIntoView('#a', 1)", "cannot read property"),
        ("scrollIntoView(1)", "requires a string selector"),
        ("after('x', 'a')", "requires a numeric duration"),
        ("after(1, 2)", "requires a string action"),
        ("animationEnd(1, 'a')", "requires a string selector"),
        ("request(1)", "requires an options object"),
        ("historyPush(1)", "requires a string url"),
        ("storageSet('session', 1, 'v')", "requires a string key"),
        ("storageRemove('session', 1)", "requires a string key"),
        ("emitEvent(1)", "requires a string name"),
    ];
    for (expression, expected) in errors {
        let error = eval_go(expression).expect_err(expression);
        assert!(
            error.to_string().contains(expected),
            "{expression}: expected `{expected}` in `{error}`"
        );
    }
}

#[test]
fn context_independent_builtin_errors_are_located() {
    let source = component_with_transition("() => Number('bad')");
    let error = evaluate_transition(&source, Path::new("components/c.tsx"), "go", &context(&[]))
        .expect_err("bad number");
    assert!(error.to_string().contains("components/c.tsx:5:"), "{error}");
}
