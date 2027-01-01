use std::collections::BTreeMap;

use crate::view_engine::{ViewEngine, ViewEngineError};

use super::{props, temp_root, write};

#[test]
fn renders_tsx_page_and_layout_with_defaults_sidecar_slots_and_tsx_component() {
    let root = temp_root();
    write(
        root.join("components/badge.tsx"),
        r#"import { defineComponent } from "@insular/runtime";
export type Props = { label: string };
const render = ({ props }: { props: Props }) => <span>{props.label}</span>;
export const Badge = defineComponent({ name: "badge", transitions: {}, render });
"#,
    );
    write(
        root.join("pages/about.tsx"),
        r#"import { definePage } from "@insular/runtime";
import Badge from "../components/badge.tsx";
export type Props = { title: string; tag?: string };
const render = ({ props }: { props: Props }) => (
  <>
    <template slot="header"><b>{props.title}</b></template>
    <h1>{props.title}</h1>
    <Badge label={props.tag ?? "none"} />
  </>
);
export const Page = definePage<Props>({
  defaults: { title: "Default", tag: null },
  render,
});
"#,
    );
    write(root.join("pages/about.json"), r#"{"title":"Sidecar"}"#);
    write(
        root.join("layouts/base.tsx"),
        r#"import { defineLayout } from "@insular/runtime";
export type Props = { title: string };
const render = ({ props }: { props: Props }) => (
  <html><head><title>{props.title}</title></head><body><header><slot name="header">Fallback</slot></header><main><slot></slot></main></body></html>
);
export const Base = defineLayout<Props>({ render });
"#,
    );
    write(
        root.join("insular.json"),
        r#"{"layout":"base","url_style":"pretty"}"#,
    );

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine.render_page("about", &BTreeMap::new(), None).unwrap();
    assert_eq!(
        html,
        "<html><head><title>Sidecar</title></head><body><header><b>Sidecar</b></header><main>\n<h1>Sidecar</h1><span data-insular-component=\"badge\">none</span></main></body></html>"
    );

    let caller = props(r#"{"tag":"Custom"}"#);
    write(
        root.join("pages/plain.tsx"),
        r#"import { definePage } from "@insular/runtime";
import Badge from "../components/badge.tsx";
export type Props = { title: string; tag?: string };
const render = ({ props }: { props: Props }) => (
  <section><h2>{props.title}</h2><Badge label={props.tag ?? "none"} /></section>
);
export const Page = definePage<Props>({
  defaults: { title: "Default", tag: null },
  render,
});
"#,
    );
    let engine = ViewEngine::load(&root).unwrap();
    let html = engine.render_page("plain", &caller, Some(None)).unwrap();
    assert_eq!(
        html,
        "\n<section><h2>Default</h2><span data-insular-component=\"badge\">Custom</span></section>"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn renders_tsx_layout_for_markdown_content_and_reports_tsx_layout_errors() {
    let root = temp_root();
    write(
        root.join("layouts/base.tsx"),
        r#"import { defineLayout } from "@insular/runtime";
const render = () => <main><slot></slot></main>;
export const Base = defineLayout({ render });
"#,
    );
    write(root.join("content/post.md"), "# Post\n");
    write(root.join("insular.json"), r#"{"layout":"base"}"#);
    let engine = ViewEngine::load(&root).unwrap();
    assert_eq!(
        engine
            .render_content("post", &BTreeMap::new(), None)
            .unwrap(),
        "<main><h1>Post</h1>\n</main>"
    );
    let _ = std::fs::remove_dir_all(&root);

    let root = temp_root();
    write(root.join("pages/index.html"), "<p>Hi</p>");
    write(
        root.join("layouts/bad.tsx"),
        r#"import { defineLayout } from "@insular/runtime";
export const Base = defineLayout({ defaults: {}, render: () => <slot></slot> });
"#,
    );
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_page("index", &BTreeMap::new(), Some(Some("bad")))
        .unwrap_err();
    assert!(
        err.to_string()
            .contains("does not support option `defaults`"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&root);

    let root = temp_root();
    write(root.join("pages/index.html"), "<p>Hi</p>");
    write(
        root.join("layouts/bad.tsx"),
        r#"import { defineLayout } from "@insular/runtime";
const render = () => (
  <>
    <template slot="x"><p>x</p></template>
    <div><slot></slot></div>
  </>
);
export const Base = defineLayout({ render });
"#,
    );
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_page("index", &BTreeMap::new(), Some(Some("bad")))
        .unwrap_err();
    assert!(
        err.to_string()
            .contains("<template slot=...> may only appear"),
        "{err}"
    );
    assert!(err.to_string().contains("layouts/bad.tsx:8:"), "{err}");
    let _ = std::fs::remove_dir_all(&root);

    let root = temp_root();
    write(root.join("pages/index.html"), "<p>Hi</p>");
    write(
        root.join("layouts/missing.tsx"),
        r#"import { defineLayout } from "@insular/runtime";
export const Base = defineLayout({ render: () => <slot></slot> });
"#,
    );
    let engine = ViewEngine::load(&root).unwrap();
    std::fs::remove_file(root.join("layouts/missing.tsx")).unwrap();
    let err = engine
        .render_page("index", &BTreeMap::new(), Some(Some("missing")))
        .unwrap_err();
    assert!(
        err.to_string().contains("cannot read layout `missing`"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn reports_tsx_page_errors_and_full_document_layout_conflicts() {
    let root = temp_root();
    write(
        root.join("pages/bad.tsx"),
        r#"import { definePage } from "@insular/runtime";
const render = () => <p>Bad</p>;
export const Page = definePage({ transitions: {}, render });
"#,
    );
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_page("bad", &BTreeMap::new(), None)
        .unwrap_err();
    assert!(matches!(err, ViewEngineError::Diagnostics(_)), "{err}");
    assert!(
        err.to_string()
            .contains("does not support option `transitions`"),
        "{err}"
    );

    write(
        root.join("pages/html-root.tsx"),
        r#"import { definePage } from "@insular/runtime";
const render = () => <html><body><p>Oops</p></body></html>;
export const Page = definePage({ render });
"#,
    );
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_page("html-root", &BTreeMap::new(), None)
        .unwrap_err();
    assert!(
        err.to_string()
            .contains("set `document: true` in definePage"),
        "{err}"
    );

    write(
        root.join("pages/doc.tsx"),
        r#"import { definePage } from "@insular/runtime";
const render = () => <html><body><p>Doc</p></body></html>;
export const Page = definePage({ document: true, render });
"#,
    );
    write(
        root.join("layouts/base.tsx"),
        r#"import { defineLayout } from "@insular/runtime";
export const Base = defineLayout({ render: () => <main><slot></slot></main> });
"#,
    );
    write(root.join("insular.json"), r#"{"layout":"base"}"#);
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_page("doc", &BTreeMap::new(), None)
        .unwrap_err();
    assert!(
        err.to_string()
            .contains("full-document pages cannot use a layout"),
        "{err}"
    );

    let html = engine
        .render_page("doc", &BTreeMap::new(), Some(None))
        .unwrap();
    assert_eq!(html, "<!doctype html><html><body><p>Doc</p></body></html>");

    write(
        root.join("pages/slots.tsx"),
        r#"import { definePage } from "@insular/runtime";
const render = () => (
  <>
    <template slot="aside"><p>A</p></template>
    <p>X</p>
  </>
);
export const Page = definePage({ render });
"#,
    );
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_page("slots", &BTreeMap::new(), Some(None))
        .unwrap_err();
    assert!(err.to_string().contains("no layout is selected"), "{err}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn load_ignores_broken_tsx_components_and_prefers_html_pages() {
    let root = temp_root();
    write(root.join("components/broken.tsx"), "export const Broken = ");
    write(root.join("pages/same.html"), "<p>HTML</p>");
    write(
        root.join("pages/same.tsx"),
        r#"import { definePage } from "@insular/runtime";
export const Page = definePage({ render: () => <p>TSX</p> });
"#,
    );
    let engine = ViewEngine::load(&root).unwrap();
    assert!(engine.components().is_empty());
    assert_eq!(
        engine.render_page("same", &BTreeMap::new(), None).unwrap(),
        "<p>HTML</p>"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn view_engine_load_error_paths_cover_stateful_tsx_component_invalid_html_layout_and_import_errors()
{
    let root = temp_root();
    write(
        root.join("components/counter.tsx"),
        r#"import { defineComponent, state } from "@insular/runtime";
export type Props = { label: string };
type State = { count: number };
const spec = state<State>()({ initial: { count: 2 }, variants: [{ count: 2 }] });
const render = ({ props, state }: { props: Props; state: State }) => (
  <p>{props.label}:{state.count}</p>
);
export const Counter = defineComponent<Props, State>({
  name: "counter",
  state: spec,
  transitions: {},
  render,
});
"#,
    );
    write(
        root.join("pages/index.tsx"),
        r#"import { definePage } from "@insular/runtime";
import Counter from "../components/counter.tsx";
const render = () => <Counter label="Count" />;
export const Page = definePage({ render });
"#,
    );
    write(
        root.join("layouts/bad.html"),
        r#"<div :unknown="x"><slot></slot></div>"#,
    );
    let engine = ViewEngine::load(&root).unwrap();
    let html = engine.render_page("index", &BTreeMap::new(), None).unwrap();
    assert!(html.contains("Count:2"), "{html}");
    let err = engine
        .render_page("index", &BTreeMap::new(), Some(Some("bad")))
        .unwrap_err();
    assert!(err.to_string().contains("missing layout `bad`"), "{err}");
    assert!(err.to_string().contains("unknown directive"), "{err}");
    let _ = std::fs::remove_dir_all(&root);

    let root = temp_root();
    write(
        root.join("components/broken.html"),
        r#"<div :unknown="x"></div>"#,
    );
    write(
        root.join("pages/uses-broken.tsx"),
        r#"import { definePage } from "@insular/runtime";
import Broken from "../components/broken.html";
const render = () => <Broken />;
export const Page = definePage({ render });
"#,
    );
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_page("uses-broken", &BTreeMap::new(), None)
        .unwrap_err();
    assert!(err.to_string().contains("unknown directive"), "{err}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn tsx_page_parse_and_render_errors_are_reported() {
    let root = temp_root();
    write(
        root.join("pages/parse.tsx"),
        r#"import { definePage } from "@insular/runtime";
const render = () => <slot></slot>;
export const Page = definePage({ render });
"#,
    );
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_page("parse", &BTreeMap::new(), None)
        .unwrap_err();
    assert!(
        err.to_string().contains("pages cannot contain `<slot>`"),
        "{err}"
    );

    write(root.join("pages/broken.tsx"), "export const Page = (");
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_page("broken", &BTreeMap::new(), None)
        .unwrap_err();
    assert!(err.to_string().contains("TSX parse error"), "{err}");
    let _ = std::fs::remove_dir_all(&root);
}
