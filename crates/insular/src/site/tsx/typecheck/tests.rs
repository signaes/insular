//! Tests for the Rust TSX semantic type-check pass.

use super::types::{
    SemProp, SemType, collect_aliases, convert_type, discriminant_expectations,
    infer_expression_type, types_assignable, value_matches,
};
use super::*;
use crate::site::tsx::TsxValue;
use oxc_span::SourceType;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

fn temp_dir(name: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "insular-tsx-typecheck-{}-{name}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn write(dir: &Path, relative: &str, content: &str) -> PathBuf {
    let path = dir.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("parent");
    }
    std::fs::write(&path, content).expect("write");
    path
}

fn has(diagnostics: &[Diagnostic], needle: &str) -> bool {
    diagnostics.iter().any(|item| item.message.contains(needle))
}

const CHILD: &str = r#"import { defineComponent } from "@insular/runtime";
export type Props = { label: string; optional?: boolean };
const render = ({ props }: { props: Props }) => <p>{props.label}</p>;
export const Child = defineComponent({ name: "child", transitions: {}, render });
export default Child;
"#;

fn valid_site(name: &str) -> (PathBuf, PathBuf) {
    let root = temp_dir(name);
    let components = root.join("components");
    std::fs::create_dir_all(&components).expect("components");
    write(&components, "child.tsx", CHILD);
    write(&components, "rule.html", "<hr />");
    write(
        &components,
        "data.json",
        r#"{"initial":{"kind":"idle"},"variants":[{"kind":"idle"},{"kind":"active","count":0}]}"#,
    );
    let parent = write(
        &components,
        "parent.tsx",
        r##"import { defineComponent, focusOn, Motion, state } from "@insular/runtime";
import Child from "./child.tsx";
import Rule from "./rule.html";
import data from "./data.json";
export type Props = { label: string };
type State = { kind: "idle" } | { kind: "active"; count: number };
const spec = state<State>()({ initial: data.initial, variants: data.variants });
const transitions = {
  increment: ({ state }: { state: State }) =>
    state.kind === "active" ? { kind: "active", count: state.count + 1 } : { kind: "active", count: 1 },
  close: () => ({ state: { kind: "idle" as const }, effects: [focusOn("#x")] }),
  nav: () => ({ bridge: { target: "#main", swap: "innerHTML", history: "push", url: "/x" } }),
  plain: () => ({ kind: "idle" as const }),
};
const render = ({ props }: { props: Props }) => (
  <>
    <Child label={props.label} optional island="child" class="x" data-id="1" />
    <Rule tone="neutral" />
    <Motion as="div" initial={{ opacity: 0 }}>x</Motion>
    <div>{true ? <Child label="nested" /> : null}</div>
    <div>{false && <Child label="logic" />}</div>
    <ul>{[1].map((item) => <li key={String(item)}>{item}</li>)}</ul>
  </>
);
export const Parent = defineComponent<Props, State>({
  name: "parent",
  state: spec,
  transitions,
  render,
});
export default Parent;
"##,
    );
    (root, parent)
}

#[test]
fn clean_component_passes_all_checks() {
    let (root, parent) = valid_site("clean");
    let source = std::fs::read_to_string(&parent).expect("source");
    let diagnostics = typecheck_source(&source, &parent, Some(&root));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert!(typecheck_components(&root, &root).is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn reports_module_boundary_runtime_exports_props_and_lowering_findings() {
    let root = temp_dir("findings");
    std::fs::create_dir_all(root.join("components")).expect("dir");
    let path = root.join("components/a.tsx");
    write(&root, "components/data.json", "{}");
    let source = r#"import Lodash from "lodash";
import Local from "./node_modules/pkg.ts";
import { nope, defineComponent as dc, Motion } from "@insular/runtime";
import Runtime from "@insular/runtime";
import * as Everything from "@insular/runtime";
import "./side-effect";
import "@insular/runtime";
import { "Motion" as M } from "@insular/runtime";
import type { VNode } from "@insular/runtime";
export type Props = string;
export type Other = { a: string };
const Comp = { dc };
export const A = defineComponent({ name: "a", transitions: {}, render: () => <div class="x">x</div> });
"#;
    let diagnostics = typecheck_source(source, &path, Some(&root));
    assert!(
        has(&diagnostics, "bare package specifiers"),
        "{diagnostics:?}"
    );
    assert!(has(&diagnostics, "node_modules"), "{diagnostics:?}");
    assert!(
        has(&diagnostics, "`nope` is not exported"),
        "{diagnostics:?}"
    );
    assert!(
        has(&diagnostics, "default import from `@insular/runtime`"),
        "{diagnostics:?}"
    );
    assert!(
        has(&diagnostics, "Props must be an object type literal"),
        "{diagnostics:?}"
    );
    assert!(
        diagnostics
            .iter()
            .all(|item| item.path == path && item.line >= 1 && item.column >= 1)
    );

    let bad_props = r#"import { defineComponent } from "@insular/runtime";
export type Props = { [key: string]: string };
export const A = defineComponent({ name: "a", transitions: {}, render: () => <p>x</p> });
"#;
    let diagnostics = typecheck_source(bad_props, &path, Some(&root));
    assert!(
        has(&diagnostics, "unsupported prop signature"),
        "{diagnostics:?}"
    );

    let bad_key = r#"import { defineComponent } from "@insular/runtime";
export type Props = { [key]: string };
export const A = defineComponent({ name: "a", transitions: {}, render: () => <p>x</p> });
"#;
    let diagnostics = typecheck_source(bad_key, &path, Some(&root));
    assert!(has(&diagnostics, "unsupported prop key"), "{diagnostics:?}");

    let no_descriptor = "export const x = 1;";
    let diagnostics = typecheck_source(no_descriptor, &path, Some(&root));
    assert!(
        has(&diagnostics, "no exported defineComponent"),
        "{diagnostics:?}"
    );

    let parse_error = "export const A = (";
    let diagnostics = typecheck_source(parse_error, &path, Some(&root));
    assert!(has(&diagnostics, "TSX parse error"), "{diagnostics:?}");

    let missing_relative = "import x from \"./missing.tsx\";\n";
    let diagnostics = typecheck_source(missing_relative, &path, Some(&root));
    assert!(
        has(&diagnostics, "cannot resolve relative import"),
        "{diagnostics:?}"
    );
    let ts_source = "export type Other = { a: string };\nexport const x = 1;";
    let diagnostics = typecheck_source(ts_source, &root.join("components/plain.ts"), Some(&root));
    assert!(
        has(&diagnostics, "no exported defineComponent"),
        "{diagnostics:?}"
    );

    let other_props = r#"import { defineComponent } from "@insular/runtime";
export type Other = { a: string };
const render = () => <p>x</p>;
export const A = defineComponent({ name: "a", transitions: {}, render });
"#;
    assert!(typecheck_source(other_props, &path, Some(&root)).is_empty());

    let lower_error = r#"import { defineComponent } from "@insular/runtime";
const render = () => <div style={{ width: "10px" }}>x</div>;
export const A = defineComponent({ name: "a", transitions: {}, render });
"#;
    let diagnostics = typecheck_source(lower_error, &path, Some(&root));
    assert!(has(&diagnostics, "`style` objects"), "{diagnostics:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn state_values_variants_and_discriminants_are_checked() {
    let root = temp_dir("state");
    let path = root.join("components/c.tsx");
    std::fs::create_dir_all(path.parent().expect("dir")).expect("dir");
    let wrap = |state_type: &str, initial: &str, variants: &str| {
        format!(
            r#"import {{ defineComponent, state }} from "@insular/runtime";
type State = {state_type};
const spec = state<State>()({{ initial: {initial}, variants: {variants} }});
const render = () => <p>x</p>;
export const C = defineComponent({{ name: "c", state: spec, transitions: {{}}, render }});
"#
        )
    };

    let ok = wrap(
        r#"{ kind: "idle" } | { kind: "active"; count: number }"#,
        r#"{ kind: "idle" }"#,
        r#"[{ kind: "idle" }, { kind: "active", count: 0 }]"#,
    );
    assert!(typecheck_source(&ok, &path, Some(&root)).is_empty());

    let bad_initial = wrap(
        r#"{ kind: "idle" } | { kind: "active"; count: number }"#,
        r#"{ kind: "idle", extra: 1 }"#,
        r#"[{ kind: "idle" }, { kind: "active", count: 0 }]"#,
    );
    let diagnostics = typecheck_source(&bad_initial, &path, Some(&root));
    assert!(
        has(&diagnostics, "state initial value does not match"),
        "{diagnostics:?}"
    );

    let bad_variant = wrap(
        r#"{ kind: "idle" } | { kind: "active"; count: number }"#,
        r#"{ kind: "idle" }"#,
        r#"[{ kind: "idle" }, { kind: "active", count: "nope" }]"#,
    );
    let diagnostics = typecheck_source(&bad_variant, &path, Some(&root));
    assert!(
        has(&diagnostics, "state variant 1 does not match"),
        "{diagnostics:?}"
    );

    let missing_variant = wrap(
        r#"{ kind: "idle" } | { kind: "active"; count: number }"#,
        r#"{ kind: "idle" }"#,
        r#"[{ kind: "idle" }]"#,
    );
    let diagnostics = typecheck_source(&missing_variant, &path, Some(&root));
    assert!(
        has(
            &diagnostics,
            "state variants must include variant `kind: \"active\"`"
        ),
        "{diagnostics:?}"
    );

    let single_object_union = wrap(
        r#"{ phase: "open" | "closed" }"#,
        r#"{ phase: "open" }"#,
        r#"[{ phase: "open" }]"#,
    );
    let diagnostics = typecheck_source(&single_object_union, &path, Some(&root));
    assert!(
        has(
            &diagnostics,
            "variants must include variant `phase: \"closed\"`"
        ),
        "{diagnostics:?}"
    );

    let phases = wrap(
        r#"{ step: "a" | "b" }"#,
        r#"{ step: "a" }"#,
        r#"[{ step: "a" }, { step: "b" }]"#,
    );
    assert!(typecheck_source(&phases, &path, Some(&root)).is_empty());

    let unresolved = wrap("number", "missing", "[]");
    let diagnostics = typecheck_source(&unresolved, &path, Some(&root));
    assert!(
        has(&diagnostics, "unknown identifier `missing`"),
        "{diagnostics:?}"
    );
    assert_eq!(
        diagnostics
            .iter()
            .filter(|item| item.message.contains("unknown identifier"))
            .count(),
        1
    );

    let variants_constant = r#"import { defineComponent, state } from "@insular/runtime";
type State = { kind: "idle" | "active" };
const more = [{ kind: "bogus" as const }];
const spec = state<State>()({ initial: { kind: "idle" as const }, variants: more });
const render = () => <p>x</p>;
export const C = defineComponent({ name: "c", state: spec, transitions: {}, render });
"#;
    let diagnostics = typecheck_source(variants_constant, &path, Some(&root));
    assert!(
        has(&diagnostics, "state variant 0 does not match"),
        "{diagnostics:?}"
    );
    assert!(
        has(
            &diagnostics,
            "variants must include variant `kind: \"idle\"`"
        ),
        "{diagnostics:?}"
    );
    assert!(
        has(
            &diagnostics,
            "variants must include variant `kind: \"active\"`"
        ),
        "{diagnostics:?}"
    );

    let spread_variants = r#"import { defineComponent, state } from "@insular/runtime";
type State = { kind: "idle" | "active" };
const base = [{ kind: "active" as const }];
const spec = state<State>()({ initial: { kind: "idle" as const }, variants: [...base, { kind: "idle" as const }] });
const render = () => <p>x</p>;
export const C = defineComponent({ name: "c", state: spec, transitions: {}, render });
"#;
    assert!(typecheck_source(spread_variants, &path, Some(&root)).is_empty());

    let no_type_argument = r#"import { defineComponent, state } from "@insular/runtime";
const spec = state()({ initial: 1, variants: [1, 2] });
const render = () => <p>x</p>;
export const C = defineComponent({ name: "c", state: spec, transitions: {}, render });
"#;
    assert!(typecheck_source(no_type_argument, &path, Some(&root)).is_empty());

    let shape_error = r#"import { defineComponent, state } from "@insular/runtime";
const spec = state<number>()({ initial: 1 });
const render = () => <p>x</p>;
export const C = defineComponent({ name: "c", state: spec, transitions: {}, render });
"#;
    let diagnostics = typecheck_source(shape_error, &path, Some(&root));
    assert!(has(&diagnostics, "requires variants"), "{diagnostics:?}");

    let invalid_state = r#"import { defineComponent, state } from "@insular/runtime";
const spec = state<number>()({ initial: 1, variants: [] });
const render = () => <p>x</p>;
export const C = defineComponent({ name: "c", state: 1, transitions: {}, render });
"#;
    let diagnostics = typecheck_source(invalid_state, &path, Some(&root));
    assert!(!diagnostics.is_empty());
    for body in [
        "const spec = 1;",
        "const spec = helper({ initial: 1, variants: [] });",
        "const spec = ns.state<number>()({ initial: 1, variants: [] });",
        "const spec = foo<number>()({ initial: 1, variants: [] });",
        "const spec = state<number>()(1);",
        "const spec = state<number>();",
    ] {
        let source = format!(
            r#"import {{ defineComponent, state }} from "@insular/runtime";
{body}
const render = () => <p>x</p>;
export const C = defineComponent({{ name: "c", state: spec, transitions: {{}}, render }});
"#
        );
        let diagnostics = typecheck_source(&source, &path, Some(&root));
        assert!(!diagnostics.is_empty(), "shape {body}");
    }
    for body in [
        "const spec = 1;",
        "const spec = helper({ initial: 1, variants: [] });",
        "const spec = ns.state<number>()({ initial: 1, variants: [] });",
        "const spec = foo<number>()({ initial: 1, variants: [] });",
        "const spec = state<number>()(1);",
        "const spec = state<number>();",
    ] {
        let source = format!(
            r#"import {{ defineComponent, state }} from "@insular/runtime";
{body}
const render = () => <p>x</p>;
export const C = defineComponent({{ name: "c", state: spec, transitions: {{}}, render }});
"#
        );
        let diagnostics = typecheck_source(&source, &path, Some(&root));
        assert!(!diagnostics.is_empty(), "shape {body}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn transitions_return_types_and_shapes_are_checked() {
    let path = Path::new("components/c.tsx");
    let state = r#"{ kind: "idle" } | { kind: "active"; count: number }"#;
    let component = |transitions: &str| {
        format!(
            r#"import {{ defineComponent, state }} from "@insular/runtime";
type State = {state};
const spec = state<State>()({{ initial: {{ kind: "idle" }}, variants: [{{ kind: "idle" }}, {{ kind: "active", count: 0 }}] }});
const transitions = {{ {transitions} }};
const render = () => <p>x</p>;
export const C = defineComponent({{ name: "c", state: spec, transitions, render }});
"#
        )
    };
    let check = |transitions: &str| typecheck_source(&component(transitions), path, None);

    assert!(check(r#"go: () => ({ kind: "idle" as const })"#).is_empty());
    let bad_plain = check(r#"go: () => "bad""#);
    assert!(
        bad_plain.iter().any(|item| item
            .message
            .contains("transition `go` must return the declared state")),
        "{bad_plain:?}"
    );
    let bad_state = check(r#"go: () => ({ state: "bad" })"#);
    assert!(
        has(&bad_state, "state field does not match"),
        "{bad_state:?}"
    );
    let bad_effects = check(r#"go: () => ({ state: { kind: "idle" }, effects: "bad" })"#);
    assert!(
        has(&bad_effects, "effects must be an array"),
        "{bad_effects:?}"
    );
    let bad_bridge = check(r##"go: () => ({ bridge: { target: "#a" } })"##);
    assert!(
        has(&bad_bridge, "bridge must declare target, swap and history"),
        "{bad_bridge:?}"
    );
    assert!(
        check(r##"go: () => ({ bridge: { target: "#a", swap: "innerHTML", history: "push" } })"##)
            .is_empty()
    );
    assert!(check(r#"go: () => ({ state: { kind: "idle" }, effects: [] })"#).is_empty());
    assert!(check(r#"go: ({ state }): State => state"#).is_empty());
    let annotated = check(r#"go: (): string => "bad""#);
    assert!(
        has(&annotated, "must return the declared state"),
        "{annotated:?}"
    );
    assert!(check(r#"go: () => { if (true) return { kind: "idle" }; return { kind: "active", count: 1 }; }"#).is_empty());
    assert!(check(r#"go: () => { const x = 1; }"#).is_empty());
    assert!(check(r#"go: () => ({ kind: "idle" })"#).is_empty());
    assert!(
        check(
            r#"go: () => (state.kind === "idle" ? { kind: "idle" } : { kind: "active", count: 1 })"#
        )
        .is_empty()
    );
    assert!(check(r#"go: () => 1 > 0 && { kind: "idle" }"#).is_empty());
    assert!(check(r#"go: () => [1, ...[2]]"#).is_empty());
    assert!(check(r#"go: () => ({ ...base, kind: "idle" })"#).is_empty());
    assert!(check(r#"go: () => ({ method() {}, kind: "idle" })"#).is_empty());
    assert!(check(r#"go: () => ({ [key]: 1 })"#).is_empty());
    assert!(check(r#"go: () => ({ "kind": "idle", count: undefined })"#).is_empty());
    assert!(
        check(
            r#"go: () => ({ a: 1 }.a, "x" as string, `x`, !true, +1, -1, typeof "x", void 0, null)"#
        )
        .is_empty()
    );
    assert!(has(&check(r#"go: () => "a" + "b""#), "must return"));
    assert!(has(&check(r#"go: () => 1 + 2"#), "must return"));
    assert!(has(&check(r#"go: () => 1 - 2"#), "must return"));
    let one = check(r#"go: () => 1"#);
    assert!(has(&one, "must return"), "{one:?}");
    assert!(check(r#"go: 1"#).is_empty());
    assert!(check(r#"go: () => ({ state: { kind: "idle" } })"#).is_empty());
    let both = check(
        r##"go: () => ({ state: { kind: "idle" }, bridge: { target: "#a", swap: "innerHTML", history: "push" } })"##,
    );
    assert!(both.is_empty(), "{both:?}");

    let shared = r#"import { defineComponent } from "@insular/runtime";
const transitions = { go: () => "bad" };
const render = () => <p>x</p>;
export const C = defineComponent({ name: "c", transitions, render });
"#;
    let diagnostics = typecheck_source(shared, path, None);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    let bad_shared = r#"import { defineComponent, state } from "@insular/runtime";
type S = { n: number };
const spec = state<S>()({ initial: { n: 1 }, variants: [{ n: 1 }] });
const transitions = { go: () => "bad" };
const render = () => <p>x</p>;
export const C = defineComponent({ name: "c", state: spec, transitions, render });
"#;
    let diagnostics = typecheck_source(bad_shared, path, None);
    assert!(
        has(&diagnostics, "must return the declared state"),
        "{diagnostics:?}"
    );

    let non_object_transitions = r#"import { defineComponent } from "@insular/runtime";
const render = () => <p>x</p>;
export const C = defineComponent({ name: "c", transitions: 1, render });
"#;
    let diagnostics = typecheck_source(non_object_transitions, path, None);
    assert!(
        has(&diagnostics, "transitions must be an object literal"),
        "{diagnostics:?}"
    );

    let missing_transitions_decl = r#"import { defineComponent } from "@insular/runtime";
const render = () => <p>x</p>;
export const C = defineComponent({ name: "c", transitions: missing, render });
"#;
    let diagnostics = typecheck_source(missing_transitions_decl, path, None);
    assert!(
        has(&diagnostics, "transitions declaration `missing` not found"),
        "{diagnostics:?}"
    );

    let declared_transitions = r#"import { defineComponent } from "@insular/runtime";
const transitions = 1;
const render = () => <p>x</p>;
export const C = defineComponent({ name: "c", transitions, render });
"#;
    let diagnostics = typecheck_source(declared_transitions, path, None);
    assert!(
        has(&diagnostics, "must be an object literal"),
        "{diagnostics:?}"
    );

    let ignored_transition_forms = r#"import { defineComponent } from "@insular/runtime";
const transitions = { ...base, [key]: () => 1, ok: () => 1 };
const render = () => <p>x</p>;
export const C = defineComponent({ name: "c", transitions, render });
"#;
    let diagnostics = typecheck_source(ignored_transition_forms, path, None);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
}

#[test]
fn render_component_tags_and_child_props_are_checked() {
    let root = temp_dir("render");
    let components = root.join("components");
    std::fs::create_dir_all(&components).expect("components");
    write(&components, "child.tsx", CHILD);
    write(&components, "rule.html", "<hr />");
    let path = components.join("parent.tsx");
    let check = |render: &str| {
        let source = format!(
            r#"import {{ defineComponent, Motion }} from "@insular/runtime";
import Child from "./child.tsx";
import Rule from "./rule.html";
const render = () => {render};
export const P = defineComponent({{ name: "p", transitions: {{}}, render }});
"#
        );
        typecheck_source(&source, &path, Some(&root))
    };
    let ok = check(
        r#"(<><Child label="x" optional island="c" class="y" id="i" style="color:red" salt={{ click: "go" }} bridge={{}} slot="s" state={{}} data-x="1" aria-label="z" /><Rule tone="a" /><Motion as="div" /></>) "#,
    );
    assert!(ok.is_empty(), "{ok:?}");
    let missing = check(r#"<Child />"#);
    assert!(
        has(
            &missing,
            "missing required prop `label` on component `<Child>`"
        ),
        "{missing:?}"
    );
    let unknown = check(r#"<Child label="x" bogus="y" />"#);
    assert!(
        has(&unknown, "unknown prop `bogus` on component `<Child>`"),
        "{unknown:?}"
    );
    let spread = check(r#"<Child {...props} />"#);
    assert!(has(&spread, "TSX template error"), "{spread:?}");
    let not_imported = check(r#"<Unknown label="x" />"#);
    assert!(
        has(&not_imported, "component tag `<Unknown>` is not imported"),
        "{not_imported:?}"
    );
    let not_component = check(r#"<NotAThing />"#);
    assert!(
        has(
            &not_component,
            "component tag `<NotAThing>` is not imported"
        ),
        "{not_component:?}"
    );

    let bad_child = write(
        &components,
        "broken.tsx",
        "export const Broken = defineComponent({});",
    );
    assert!(bad_child.is_file());
    write(&components, "helper.ts", "export default 1;");
    let source = r#"import { defineComponent } from "@insular/runtime";
import { x } from "./child.tsx";
import Broken from "./broken.tsx";
import Helper from "./helper.ts";
import Html from "./rule.svg";
const render = () => <><Broken /><Helper /><Html /></>;
export const P = defineComponent({ name: "p", transitions: {}, render });
"#;
    let diagnostics = typecheck_source(source, &path, Some(&root));
    assert!(
        has(&diagnostics, "component tag `<Helper>` is not imported"),
        "{diagnostics:?}"
    );
    assert!(
        has(&diagnostics, "component tag `<Broken>` is not imported"),
        "{diagnostics:?}"
    );

    let jsx_forms = r#"import { defineComponent, state } from "@insular/runtime";
import Child from "./child.tsx";
type State = { kind: "idle" | "open" };
const spec = state<State>()({ initial: { kind: "idle" }, variants: [{ kind: "idle" }, { kind: "open" }] });
const render = ({ state }: { state: State }) => {
  const single = <Child label="single" />;
  return (
    <>
      {state.kind === "open" ? <Child label="cond" /> : <Child />}
      {state.kind === "idle" && <Child />}
      {[1].map((item) => { return <Child label={String(item)} />; })}
      {[<Child />]}
      {(<Child />)}
      {<Child /> as unknown}
    </>
  );
};
export const P = defineComponent({ name: "p", state: spec, transitions: {}, render });
"#;
    let diagnostics = typecheck_source(jsx_forms, &path, Some(&root));
    assert!(
        has(
            &diagnostics,
            "missing required prop `label` on component `<Child>`"
        ),
        "{diagnostics:?}"
    );

    let namespace = r#"import { defineComponent } from "@insular/runtime";
const render = () => <svg:rect />;
export const P = defineComponent({ name: "p", transitions: {}, render });
"#;
    let diagnostics = typecheck_source(namespace, &path, Some(&root));
    assert!(
        has(&diagnostics, "unsupported JSX element name"),
        "{diagnostics:?}"
    );

    let no_render = r#"import { defineComponent } from "@insular/runtime";
export const P = defineComponent({ name: "p", transitions: {} });
"#;
    let diagnostics = typecheck_source(no_render, &path, Some(&root));
    assert!(has(&diagnostics, "requires render"), "{diagnostics:?}");

    let missing_render_ident = r#"import { defineComponent } from "@insular/runtime";
export const P = defineComponent({ name: "p", transitions: {}, render: ghost });
"#;
    let diagnostics = typecheck_source(missing_render_ident, &path, Some(&root));
    assert!(
        has(&diagnostics, "render `ghost` not found"),
        "{diagnostics:?}"
    );

    let non_function_render = r#"import { defineComponent } from "@insular/runtime";
const render = 1;
export const P = defineComponent({ name: "p", transitions: {}, render });
"#;
    let diagnostics = typecheck_source(non_function_render, &path, Some(&root));
    assert!(
        has(&diagnostics, "render must be a function"),
        "{diagnostics:?}"
    );

    write(
        &components,
        "plain.tsx",
        r#"import { defineComponent } from "@insular/runtime";
const render = () => <span>plain</span>;
export const Plain = defineComponent({ name: "plain", transitions: {}, render });
"#,
    );
    let forms = r#"import { defineComponent, state } from "@insular/runtime";
import Child from "./child.tsx";
import Plain from "./plain";
import Missing from "./missing.tsx";
type State = { kind: "idle" | "open" };
const spec = state<State>()({ initial: { kind: "idle" }, variants: [{ kind: "idle" }, { kind: "open" }] });
const render = ({ state }: { state: State }) => {
  const single = <Child label="single" />;
  const cond = state.kind === "open" ? <Child label="c" /> : <Child label="d" />;
  const logic = state.kind === "idle" && <Child label="l" />;
  const mapped = [1].map((item) => { return <Child label={String(item)} />; });
  const mappedExpr = [1].map((item) => <Child label="e" />);
  const arr = [<Child label="arr" />, ...[<Child label="spread" />]];
  const called = f(...args);
  const called2 = f(1);
  const paren = (<Child label="p" />);
  const asCast = (<Child label="as" /> as unknown);
  const sat = (<Child label="sat" /> satisfies unknown);
  const nonNull = (<Child label="nn" />)!;
  return (
    <>
      <Plain />
      <>{<Child label="frag" />}</>
      {<Child label="expr" />}
      {<><Child label="nestedfrag" /></>}
      {cond}{logic}{mapped}{mappedExpr}{arr}{called}{paren}{asCast}{sat}{nonNull}
      <div>{}</div>
    </>
  );
};
export const P = defineComponent({ name: "p", state: spec, transitions: {}, render });
"#;
    let diagnostics = typecheck_source(forms, &path, Some(&root));
    assert!(
        has(
            &diagnostics,
            "cannot resolve relative import `./missing.tsx`"
        ),
        "{diagnostics:?}"
    );
    let namespaced = check(r#"<Child label="x" foo:bar="1" />"#);
    assert!(has(&namespaced, "namespaced attributes"), "{namespaced:?}");
    let no_root = "import { defineComponent } from \"@insular/runtime\";\nimport Child from \"./child.tsx\";\nconst render = () => <Child label=\"x\" />;\nexport const P = defineComponent({ name: \"p\", transitions: {}, render });\n";
    assert!(typecheck_source(no_root, &path, None).is_empty());
    let if_body = check(r#"{ if (true) { } return <Child label="x" />; }"#);
    assert!(
        if_body.iter().any(|item| item.message.contains("templates")
            || item.message.contains("unsupported")
            || item.message.contains("require")),
        "{if_body:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn typecheck_components_walks_directory_and_report_all_files() {
    let root = temp_dir("components");
    let components = root.join("components");
    std::fs::create_dir_all(components.join("nested")).expect("dirs");
    write(
        &components,
        "a-good.tsx",
        r#"import { defineComponent } from "@insular/runtime";
const render = () => <p>ok</p>;
export const A = defineComponent({ name: "a", transitions: {}, render });
"#,
    );
    write(
        &components,
        "b-bad.tsx",
        r#"import { defineComponent } from "@insular/runtime";
import x from "lodash";
const render = () => <p>bad</p>;
export const B = defineComponent({ name: "b", transitions: {}, render });
"#,
    );
    write(
        &components,
        "nested/a-copy.tsx",
        r#"import { defineComponent } from "@insular/runtime";
const render = () => <p>copy</p>;
export const A2 = defineComponent({ name: "a", transitions: {}, render });
"#,
    );
    write(
        &components,
        "dist/v1.0.0/a-good.tsx",
        r#"import { defineComponent } from "@insular/runtime";
const render = () => <p>versioned</p>;
export const A3 = defineComponent({ name: "a", transitions: {}, render });
"#,
    );
    write(&components, "c-broken.tsx", "export const x = 1;");
    let diagnostics = typecheck_components(&components, &root);
    assert!(
        has(&diagnostics, "bare package specifiers"),
        "{diagnostics:?}"
    );
    assert!(
        has(&diagnostics, "duplicate component name `a`"),
        "{diagnostics:?}"
    );
    assert_eq!(
        diagnostics
            .iter()
            .filter(|item| item.message.contains("duplicate component name"))
            .count(),
        1
    );

    assert!(has(
        &typecheck_components(&root.join("missing"), &root),
        "TSX io error"
    ));
    assert!(has(
        &typecheck_components(&root.join("components/a-good.tsx"), &root),
        "TSX io error"
    ));

    let unreadable = root.join("unreadable");
    std::fs::create_dir_all(&unreadable).expect("dir");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root.join("missing.tsx"), unreadable.join("dangling.tsx"))
            .expect("symlink");
        let diagnostics = typecheck_components(&unreadable, &root);
        assert!(has(&diagnostics, "TSX io error"), "{diagnostics:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn semantic_types_convert_match_and_compare() {
    let type_of = |type_src: &str| -> SemType {
        let source = format!("type S = {type_src};");
        let allocator = oxc_allocator::Allocator::default();
        let parsed = oxc_parser::Parser::new(&allocator, &source, SourceType::ts()).parse();
        assert!(parsed.errors.is_empty(), "{type_src}");
        let program = parsed.program;
        let aliases = collect_aliases(&program);
        for statement in &program.body {
            if let oxc_ast::ast::Statement::TSTypeAliasDeclaration(alias) = statement
                && alias.id.name == "S"
            {
                return convert_type(&alias.type_annotation, &aliases);
            }
        }
        panic!("no alias");
    };

    let cases: &[(&str, SemType)] = &[
        ("string", SemType::String),
        ("number", SemType::Number),
        ("boolean", SemType::Boolean),
        ("null", SemType::Null),
        ("string[]", SemType::Array(Box::new(SemType::String))),
        (
            "[string, number]",
            SemType::Array(Box::new(SemType::Union(vec![
                SemType::String,
                SemType::Number,
            ]))),
        ),
        (
            "readonly string[]",
            SemType::Array(Box::new(SemType::String)),
        ),
        ("(string)", SemType::String),
        ("Array<string>", SemType::Array(Box::new(SemType::String))),
        ("Readonly<string>", SemType::String),
        ("((((((((string))))))))", SemType::Unknown),
        ("Array", SemType::Unknown),
        ("\"idle\"", SemType::StringLiteral("idle".to_string())),
        ("true", SemType::BooleanLiteral(true)),
        ("1", SemType::Number),
        ("`x`", SemType::Unknown),
        (
            "string | null",
            SemType::Union(vec![SemType::String, SemType::Null]),
        ),
        ("unknown", SemType::Unknown),
        ("any", SemType::Unknown),
        ("Record<string, string>", SemType::Unknown),
        ("NS.Type", SemType::Unknown),
        ("string & number", SemType::Unknown),
        (
            "[first: string]",
            SemType::Array(Box::new(SemType::Union(vec![SemType::Unknown]))),
        ),
        (
            "[string?, ...number[]]",
            SemType::Array(Box::new(SemType::Union(vec![
                SemType::Unknown,
                SemType::Unknown,
            ]))),
        ),
        (
            "{ a: string; b?: number }",
            SemType::Object(BTreeMap::from([
                (
                    "a".to_string(),
                    SemProp {
                        optional: false,
                        ty: SemType::String,
                    },
                ),
                (
                    "b".to_string(),
                    SemProp {
                        optional: true,
                        ty: SemType::Number,
                    },
                ),
            ])),
        ),
        (
            "{ a }",
            SemType::Object(BTreeMap::from([(
                "a".to_string(),
                SemProp {
                    optional: false,
                    ty: SemType::Unknown,
                },
            )])),
        ),
        ("{ [key: string]: string }", SemType::Unknown),
        ("{ [key]: string }", SemType::Unknown),
    ];
    for (source, expected) in cases {
        assert_eq!(&type_of(source), expected, "type {source}");
    }

    // Alias cycles and deep alias chains degrade to unknown.
    let source = "type A = B; type T = string; type S = (((((((T)))))));";
    {
        let allocator = oxc_allocator::Allocator::default();
        let parsed = oxc_parser::Parser::new(&allocator, source, SourceType::ts()).parse();
        let aliases = collect_aliases(&parsed.program);
        for statement in &parsed.program.body {
            if let oxc_ast::ast::Statement::TSTypeAliasDeclaration(alias) = statement
                && alias.id.name == "S"
            {
                assert_eq!(
                    convert_type(&alias.type_annotation, &aliases),
                    SemType::Unknown
                );
            }
        }
    }

    let string_ty = SemType::String;
    let literal_ty = SemType::StringLiteral("a".to_string());
    let boolean_ty = SemType::Boolean;
    let boolean_literal = SemType::BooleanLiteral(true);
    let number_ty = SemType::Number;
    let null_ty = SemType::Null;
    let unknown_ty = SemType::Unknown;
    assert!(types_assignable(&string_ty, &string_ty));
    assert!(types_assignable(&literal_ty, &string_ty));
    assert!(types_assignable(&literal_ty, &literal_ty));
    assert!(!types_assignable(
        &literal_ty,
        &SemType::StringLiteral("b".to_string())
    ));
    assert!(!types_assignable(&string_ty, &literal_ty));
    assert!(types_assignable(&boolean_ty, &boolean_ty));
    assert!(types_assignable(&boolean_literal, &boolean_ty));
    assert!(types_assignable(&boolean_literal, &boolean_literal));
    assert!(!types_assignable(
        &boolean_literal,
        &SemType::BooleanLiteral(false)
    ));
    assert!(types_assignable(&number_ty, &number_ty));
    assert!(types_assignable(&null_ty, &null_ty));
    assert!(types_assignable(&unknown_ty, &string_ty));
    assert!(types_assignable(&string_ty, &unknown_ty));
    assert!(types_assignable(
        &SemType::Array(Box::new(number_ty.clone())),
        &SemType::Array(Box::new(unknown_ty.clone()))
    ));
    assert!(!types_assignable(
        &SemType::Array(Box::new(string_ty.clone())),
        &SemType::Array(Box::new(number_ty.clone()))
    ));
    let optional_props = SemType::Object(BTreeMap::from([
        (
            "a".to_string(),
            SemProp {
                optional: true,
                ty: number_ty.clone(),
            },
        ),
        (
            "b".to_string(),
            SemProp {
                optional: true,
                ty: string_ty.clone(),
            },
        ),
    ]));
    let required_props = SemType::Object(BTreeMap::from([(
        "a".to_string(),
        SemProp {
            optional: false,
            ty: number_ty.clone(),
        },
    )]));
    assert!(types_assignable(
        &SemType::Object(BTreeMap::from([(
            "a".to_string(),
            SemProp {
                optional: false,
                ty: number_ty.clone()
            },
        )])),
        &required_props
    ));
    assert!(!types_assignable(
        &SemType::Object(BTreeMap::from([(
            "a".to_string(),
            SemProp {
                optional: true,
                ty: number_ty.clone()
            },
        )])),
        &required_props
    ));
    assert!(types_assignable(
        &SemType::Object(BTreeMap::new()),
        &optional_props
    ));
    assert!(!types_assignable(
        &SemType::Object(BTreeMap::new()),
        &required_props
    ));
    assert!(!types_assignable(&number_ty, &string_ty));
    assert!(types_assignable(
        &SemType::Union(vec![string_ty.clone(), null_ty.clone()]),
        &SemType::Union(vec![string_ty.clone(), null_ty.clone(), number_ty.clone()])
    ));
    assert!(!types_assignable(
        &SemType::Union(vec![string_ty.clone(), number_ty.clone()]),
        &string_ty
    ));
    assert!(types_assignable(
        &string_ty,
        &SemType::Union(vec![number_ty.clone(), string_ty.clone()])
    ));

    let matches = |value: &TsxValue, ty: &SemType| value_matches(value, ty);
    assert!(matches(&TsxValue::Null, &null_ty));
    assert!(matches(&TsxValue::Boolean(true), &boolean_ty));
    assert!(matches(&TsxValue::Boolean(true), &boolean_literal));
    assert!(!matches(&TsxValue::Boolean(false), &boolean_literal));
    assert!(matches(&TsxValue::Number("1".to_string()), &number_ty));
    assert!(matches(&TsxValue::String("a".to_string()), &string_ty));
    assert!(matches(&TsxValue::String("a".to_string()), &literal_ty));
    assert!(!matches(&TsxValue::String("b".to_string()), &literal_ty));
    assert!(matches(
        &TsxValue::Array(vec![TsxValue::Number("1".to_string())]),
        &SemType::Array(Box::new(number_ty.clone()))
    ));
    assert!(!matches(
        &TsxValue::String("x".to_string()),
        &SemType::Array(Box::new(number_ty.clone()))
    ));
    assert!(matches(
        &TsxValue::Object(BTreeMap::from([(
            "b".to_string(),
            TsxValue::String("x".to_string())
        )])),
        &optional_props
    ));
    assert!(!matches(
        &TsxValue::Object(BTreeMap::from([(
            "b".to_string(),
            TsxValue::Number("1".to_string())
        )])),
        &required_props
    ));
    assert!(!matches(
        &TsxValue::Object(BTreeMap::from([
            ("a".to_string(), TsxValue::Number("1".to_string())),
            ("extra".to_string(), TsxValue::Null),
        ])),
        &required_props
    ));
    assert!(!matches(&TsxValue::Null, &required_props));
    assert!(matches(&TsxValue::Null, &SemType::Unknown));
    assert!(matches(
        &TsxValue::String("a".to_string()),
        &SemType::Union(vec![number_ty.clone(), literal_ty.clone()])
    ));

    let no_disc = SemType::Union(vec![SemType::Object(BTreeMap::from([(
        "kind".to_string(),
        SemProp {
            optional: false,
            ty: string_ty.clone(),
        },
    )]))]);
    assert!(discriminant_expectations(&no_disc).is_none());
    assert!(discriminant_expectations(&number_ty).is_none());
    assert!(discriminant_expectations(&SemType::Object(BTreeMap::new())).is_none());
    let mixed = SemType::Union(vec![string_ty.clone(), null_ty.clone()]);
    assert!(discriminant_expectations(&mixed).is_none());
    let no_common = SemType::Union(vec![
        SemType::Object(BTreeMap::from([(
            "a".to_string(),
            SemProp {
                optional: false,
                ty: literal_ty.clone(),
            },
        )])),
        SemType::Object(BTreeMap::from([(
            "b".to_string(),
            SemProp {
                optional: false,
                ty: literal_ty.clone(),
            },
        )])),
    ]);
    assert!(discriminant_expectations(&no_common).is_none());
    let fallback = SemType::Object(BTreeMap::from([(
        "phase".to_string(),
        SemProp {
            optional: false,
            ty: SemType::Union(vec![
                SemType::StringLiteral("a".to_string()),
                SemType::StringLiteral("b".to_string()),
            ]),
        },
    )]));
    assert_eq!(
        discriminant_expectations(&fallback),
        Some(("phase".to_string(), vec!["a".to_string(), "b".to_string()]))
    );
    let non_literal_union = SemType::Object(BTreeMap::from([
        (
            "kind".to_string(),
            SemProp {
                optional: false,
                ty: string_ty.clone(),
            },
        ),
        (
            "phase".to_string(),
            SemProp {
                optional: false,
                ty: SemType::Union(vec![literal_ty.clone(), string_ty.clone()]),
            },
        ),
    ]));
    assert!(discriminant_expectations(&non_literal_union).is_none());
    let fallback_field = SemType::Object(BTreeMap::from([(
        "unused".to_string(),
        SemProp {
            optional: false,
            ty: literal_ty.clone(),
        },
    )]));
    assert_eq!(
        discriminant_expectations(&fallback_field),
        Some(("unused".to_string(), vec!["a".to_string()]))
    );
    let invalid_key = SemType::Object(BTreeMap::from([(
        "kind".to_string(),
        SemProp {
            optional: false,
            ty: literal_ty.clone(),
        },
    )]));
    assert_eq!(
        discriminant_expectations(&invalid_key),
        Some(("kind".to_string(), vec!["a".to_string()]))
    );
}

#[test]
fn expression_type_inference_and_aliases_cover_subset() {
    let infer = |expression: &str| -> SemType {
        let allocator = oxc_allocator::Allocator::default();
        let source = format!("const x = {expression};");
        let parsed = oxc_parser::Parser::new(&allocator, &source, SourceType::ts()).parse();
        assert!(parsed.errors.is_empty(), "{expression}");
        let program = parsed.program;
        let aliases = collect_aliases(&program);
        for statement in &program.body {
            if let oxc_ast::ast::Statement::VariableDeclaration(declaration) = statement
                && let Some(declarator) = declaration.declarations.first()
                && let Some(init) = &declarator.init
            {
                return infer_expression_type(init, &aliases);
            }
        }
        panic!("no initializer");
    };
    assert_eq!(infer("true"), SemType::BooleanLiteral(true));
    assert_eq!(infer("null"), SemType::Null);
    assert_eq!(infer("1"), SemType::Number);
    assert_eq!(infer("\"a\""), SemType::StringLiteral("a".to_string()));
    assert_eq!(infer("`a${1}`"), SemType::String);
    assert_eq!(
        infer("{ a: 1, 'b': \"x\" }"),
        SemType::Object(BTreeMap::from([
            (
                "a".to_string(),
                SemProp {
                    optional: false,
                    ty: SemType::Number
                }
            ),
            (
                "b".to_string(),
                SemProp {
                    optional: false,
                    ty: SemType::StringLiteral("x".to_string())
                }
            ),
        ]))
    );
    assert!(matches!(infer("({ a: 1 })"), SemType::Object(_)));
    assert_eq!(
        infer("[1, 2]"),
        SemType::Array(Box::new(SemType::Union(vec![
            SemType::Number,
            SemType::Number
        ])))
    );
    assert_eq!(infer("[]"), SemType::Array(Box::new(SemType::Unknown)));
    assert_eq!(infer("[...xs]"), SemType::Unknown);
    assert_eq!(infer("{ ...x }"), SemType::Unknown);
    assert_eq!(infer("{ a() {} }"), SemType::Unknown);
    assert_eq!(infer("{ [key]: 1 }"), SemType::Unknown);
    assert_eq!(infer("{ 1: 1 }"), SemType::Unknown);
    assert_eq!(infer("!x"), SemType::Boolean);
    assert_eq!(infer("-x"), SemType::Number);
    assert_eq!(infer("+x"), SemType::Number);
    assert_eq!(infer("typeof x"), SemType::String);
    assert_eq!(infer("~x"), SemType::Unknown);
    assert_eq!(infer("void 0"), SemType::Unknown);
    assert_eq!(infer("1 === 2"), SemType::Boolean);
    assert_eq!(infer("1 < 2"), SemType::Boolean);
    assert_eq!(infer("\"a\" + 1"), SemType::String);
    assert_eq!(infer("1 + 2"), SemType::Number);
    assert_eq!(infer("1 - 2"), SemType::Number);
    assert_eq!(infer("1 * 2"), SemType::Number);
    assert_eq!(infer("1 / 2"), SemType::Number);
    assert_eq!(infer("1 % 2"), SemType::Number);
    assert_eq!(infer("1 ** 2"), SemType::Number);
    assert_eq!(infer("1 | 2"), SemType::Number);
    assert_eq!(infer("1 ^ 2"), SemType::Number);
    assert_eq!(infer("1 & 2"), SemType::Number);
    assert_eq!(infer("1 << 2"), SemType::Number);
    assert_eq!(infer("1 >> 2"), SemType::Number);
    assert_eq!(infer("1 >>> 2"), SemType::Number);
    assert_eq!(infer("x + y"), SemType::Unknown);
    assert_eq!(infer("x in y"), SemType::Unknown);
    assert_eq!(
        infer("x ? 1 : \"a\""),
        SemType::Union(vec![
            SemType::Number,
            SemType::StringLiteral("a".to_string())
        ])
    );
    assert_eq!(infer("(1 as const)"), SemType::Number);
    assert_eq!(infer("(1 satisfies number)"), SemType::Number);
    assert_eq!(infer("(1!)"), SemType::Number);
    assert_eq!(infer("f<string>"), SemType::Unknown);
    assert_eq!(infer("(1)"), SemType::Number);
    assert_eq!(infer("x"), SemType::Unknown);
    assert_eq!(infer("f(1)"), SemType::Unknown);
    assert_eq!(infer("x.y"), SemType::Unknown);
    assert_eq!(infer("x[0]"), SemType::Unknown);
    assert_eq!(infer("(a, b)"), SemType::Unknown);
}

#[test]
fn checks_html_child_props_from_a_types_sidecar() {
    let root = temp_dir("html-sidecar");
    let components = root.join("components");
    std::fs::create_dir_all(&components).expect("components");
    write(
        &components,
        "type-tag.html",
        "<span>{{ label }} {{ tone }}</span>",
    );
    write(
        &components,
        "type-tag.types.ts",
        r#"export type Props = {
  label: string;
  tone?: "neutral" | "accent";
  count?: number;
  disabled?: boolean;
  extra?: { nested: string };
};"#,
    );
    let parent = write(
        &components,
        "badge.tsx",
        r##"import { defineComponent } from "@insular/runtime";
import TypeTag from "./type-tag.html";
export type Props = { label: string; tone?: string };
const render = ({ props }: { props: Props }) => (
  <div>
    <TypeTag label={props.label} tone={props.tone} count={1} disabled data-id="1" class="x" />
    <TypeTag label="Ok" tone="accent" count={2} extra={{ nested: "x" }} />
    <TypeTag label={/* keep */ "ok"} />
  </div>
);
export const Badge = defineComponent<Props, {}>({ name: "badge", transitions: {}, render });
export default Badge;
"##,
    );
    let source = std::fs::read_to_string(&parent).expect("source");
    let diagnostics = typecheck_source(&source, &parent, Some(&root));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    let bad = write(
        &components,
        "bad.tsx",
        r##"import { defineComponent } from "@insular/runtime";
import TypeTag from "./type-tag.html";
const render = () => (
  <div>
    <TypeTag tone="loud" other="no" bogus={1} count="many" disabled="yes" label={123} />
    <TypeTag label="ok" extra="any" />
    <TypeTag />
    <TypeTag label />
    <TypeTag label={/* comment */} />
  </div>
);
export const Bad = defineComponent({ name: "bad", transitions: {}, render });
export default Bad;
"##,
    );
    let source = std::fs::read_to_string(&bad).expect("source");
    let diagnostics = typecheck_source(&source, &bad, Some(&root));
    for expected in [
        "missing required prop `label` on component `<TypeTag>`",
        "unknown prop `other` on component `<TypeTag>`",
        "unknown prop `bogus` on component `<TypeTag>`",
        "prop `tone` on component `<TypeTag>` must be one of neutral, accent",
        "prop `count` on component `<TypeTag>` must be a number",
        "prop `disabled` on component `<TypeTag>` must be a boolean",
        "prop `label` on component `<TypeTag>` must be a string",
    ] {
        assert!(
            has(&diagnostics, expected),
            "missing `{expected}` in {diagnostics:?}"
        );
    }
    assert!(
        diagnostics
            .iter()
            .all(|item| item.path == bad && item.line >= 1 && item.column >= 1)
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sidecar_child_props_treat_jsx_element_attributes_as_unknown() {
    let root = temp_dir("html-sidecar-jsx-elem");
    let components = root.join("components");
    std::fs::create_dir_all(&components).expect("components");
    write(&components, "type-tag.html", "<span>{{ tone }}</span>");
    write(
        &components,
        "type-tag.types.ts",
        r#"export type Props = { tone?: "neutral" | "accent" };"#,
    );
    let parent = write(
        &components,
        "badge.tsx",
        r#"import { defineComponent } from "@insular/runtime";
import TypeTag from "./type-tag.html";
const render = () => <TypeTag tone=<span /> />;
export const Badge = defineComponent({ name: "badge", transitions: {}, render });
export default Badge;
"#,
    );
    let source = std::fs::read_to_string(&parent).expect("source");
    let diagnostics = typecheck_source(&source, &parent, Some(&root));
    assert!(
        diagnostics
            .iter()
            .any(|item| item.message.contains("unsupported attribute value")),
        "{diagnostics:?}"
    );
    assert!(
        !diagnostics
            .iter()
            .any(|item| item.message.contains("must be one of neutral, accent")),
        "{diagnostics:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sidecar_child_props_allow_spread_to_skip_required_checks() {
    let root = temp_dir("html-sidecar-spread");
    let components = root.join("components");
    std::fs::create_dir_all(&components).expect("components");
    write(&components, "type-tag.html", "<span>{{ label }}</span>");
    write(
        &components,
        "type-tag.types.ts",
        r#"export type Props = { label: string };"#,
    );
    let parent = write(
        &components,
        "badge.tsx",
        r#"import { defineComponent } from "@insular/runtime";
import TypeTag from "./type-tag.html";
const render = (props: { label: string }) => <TypeTag {...props} />;
export const Badge = defineComponent({ name: "badge", transitions: {}, render });
export default Badge;
"#,
    );
    let source = std::fs::read_to_string(&parent).expect("source");
    let diagnostics = typecheck_source(&source, &parent, Some(&root));
    assert!(
        diagnostics
            .iter()
            .any(|item| item.message.contains("spread attributes are not supported")),
        "{diagnostics:?}"
    );
    assert!(
        !diagnostics
            .iter()
            .any(|item| item.message.contains("missing required prop")),
        "{diagnostics:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn email_typecheck_reports_parse_errors() {
    let diagnostics =
        super::typecheck_email_source("export const X = (", Path::new("mail.tsx"), &[]);
    assert!(
        diagnostics
            .iter()
            .any(|item| item.message.contains("TSX parse error")),
        "{diagnostics:?}"
    );
}
