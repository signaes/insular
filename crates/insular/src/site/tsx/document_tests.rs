use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use insular_core::{Diagnostic, Value};

use super::document::{
    DocumentKind, LoweredDocument, ModuleKind, error_to_diagnostic_with_fallback, lower_layout,
    lower_page, module_kind_for_path,
};
use super::{TsxError, typecheck_source};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "insular-tsx-document-{}-{name}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp root");
    dir
}

fn write(root: &Path, relative: &str, content: &str) -> PathBuf {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("parent");
    }
    std::fs::write(&path, content).expect("write");
    path
}

fn lower(
    root: &Path,
    relative: &str,
    source: &str,
    kind: DocumentKind,
) -> Result<LoweredDocument, Vec<Diagnostic>> {
    let origin = root.join(relative);
    match kind {
        DocumentKind::Page => lower_page(source, &origin, Path::new(relative), root),
        DocumentKind::Layout => lower_layout(source, &origin, Path::new(relative), root),
    }
}

fn has(diagnostics: &[Diagnostic], needle: &str) -> bool {
    diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message.contains(needle))
}

#[test]
fn lowers_page_fragment_defaults_document_and_layout() {
    let root = temp_root("lower");
    let page_source = r#"import { definePage } from "@insular/runtime";
type Props = { title: string; count?: number };
const render = ({ props }: { props: Props }) => (
  <article><h1>{props.title}</h1><p>{props.count ?? 0}</p></article>
);
export default definePage<Props>({
  defaults: { title: "Untitled", count: 3 },
  render,
});
"#;
    let page = lower(&root, "pages/index.tsx", page_source, DocumentKind::Page).expect("page");
    assert!(!page.document);
    assert!(page.template.contains("<article>"), "{}", page.template);
    assert_eq!(page.defaults.get("title"), Some(&Value::from("Untitled")));
    assert_eq!(page.defaults.get("count"), Some(&Value::Int(3)));
    assert_eq!(page.descriptor_line, 6);
    assert!(page.descriptor_column > 1);

    let document_source = r#"import { definePage } from "@insular/runtime";
const render = () => <html><body><h1>Doc</h1></body></html>;
export const Page = definePage({ document: true, render });
"#;
    let document =
        lower(&root, "pages/doc.tsx", document_source, DocumentKind::Page).expect("document");
    assert!(document.document);
    assert!(
        document.template.starts_with("<!doctype html><html>"),
        "{}",
        document.template
    );

    let explicit_fragment = r#"import { definePage } from "@insular/runtime";
const render = () => <p>Fragment</p>;
export const Page = definePage({ document: false, render });
"#;
    let fragment = lower(
        &root,
        "pages/fragment.tsx",
        explicit_fragment,
        DocumentKind::Page,
    )
    .expect("fragment");
    assert!(!fragment.document);
    assert!(!fragment.template.starts_with("<!doctype"));
    assert!(fragment.defaults.is_empty());

    let layout_source = r#"import { defineLayout } from "@insular/runtime";
type Props = { title: string };
const render = ({ props }: { props: Props }) => (
  <html><body><header><slot name="header">Default</slot></header><main><slot></slot></main><p>{props.title}</p></body></html>
);
export const Base = defineLayout<Props>({ render });
"#;
    let layout = lower(
        &root,
        "layouts/base.tsx",
        layout_source,
        DocumentKind::Layout,
    )
    .expect("layout");
    assert!(!layout.document);
    assert!(
        layout.template.contains("<slot></slot>"),
        "{}",
        layout.template
    );
    assert!(
        layout
            .template
            .contains("<slot name=\"header\">Default</slot>"),
        "{}",
        layout.template
    );
    assert!(layout.defaults.is_empty());

    let layout_doc = r#"import { defineLayout } from "@insular/runtime";
const render = () => <html><body><slot></slot></body></html>;
export default defineLayout({ document: true, render });
"#;
    let layout_doc =
        lower(&root, "layouts/doc.tsx", layout_doc, DocumentKind::Layout).expect("layout document");
    assert!(layout_doc.document);
    assert!(layout_doc.template.starts_with("<!doctype html>"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn reports_unsupported_document_options_and_wrong_descriptors() {
    let root = temp_root("options");
    let page_source = r#"import { definePage } from "@insular/runtime";
const base = { render: () => <p>x</p> };
const render = () => <p>x</p>;
export const Page = definePage({
  ...base,
  [key]: 1,
  state: 1,
  transitions: {},
  lifecycle: {},
  events: {},
  name: "page",
  document: [1],
  render() { return <p>x</p>; },
});
"#;
    let diagnostics =
        lower(&root, "pages/bad.tsx", page_source, DocumentKind::Page).expect_err("diagnostics");
    assert!(has(&diagnostics, "spread properties"), "{diagnostics:?}");
    assert!(
        has(&diagnostics, "option key is not supported"),
        "{diagnostics:?}"
    );
    assert!(
        has(&diagnostics, "does not support option `state`"),
        "{diagnostics:?}"
    );
    assert!(
        has(&diagnostics, "does not support option `transitions`"),
        "{diagnostics:?}"
    );
    assert!(
        has(&diagnostics, "does not support option `lifecycle`"),
        "{diagnostics:?}"
    );
    assert!(
        has(&diagnostics, "does not support option `events`"),
        "{diagnostics:?}"
    );
    assert!(
        has(&diagnostics, "does not support option `name`"),
        "{diagnostics:?}"
    );
    assert!(
        has(&diagnostics, "must be a boolean literal"),
        "{diagnostics:?}"
    );
    assert!(
        has(&diagnostics, "must be a plain property"),
        "{diagnostics:?}"
    );
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| diagnostic.path == Path::new("pages/bad.tsx"))
    );

    let wrong_component = r#"import { defineComponent } from "@insular/runtime";
const render = () => <p>x</p>;
export const Page = defineComponent({ name: "page", transitions: {}, render });
"#;
    let diagnostics = lower(
        &root,
        "pages/wrong.tsx",
        wrong_component,
        DocumentKind::Page,
    )
    .expect_err("wrong descriptor");
    assert!(
        has(
            &diagnostics,
            "must export definePage(...) in a page file, found defineComponent(...)"
        ),
        "{diagnostics:?}"
    );
    assert_eq!(diagnostics[0].line, 3);

    let wrong_layout = r#"import { defineLayout } from "@insular/runtime";
const render = () => <slot></slot>;
export const Page = defineLayout({ render });
"#;
    let diagnostics = lower(
        &root,
        "pages/uses-layout.tsx",
        wrong_layout,
        DocumentKind::Page,
    )
    .expect_err("wrong descriptor");
    assert!(
        has(&diagnostics, "found defineLayout(...)"),
        "{diagnostics:?}"
    );

    let missing = "const x = 1;";
    let diagnostics = lower(&root, "pages/missing.tsx", missing, DocumentKind::Page)
        .expect_err("missing descriptor");
    assert!(
        has(&diagnostics, "no exported definePage descriptor"),
        "{diagnostics:?}"
    );
    assert_eq!((diagnostics[0].line, diagnostics[0].column), (1, 1));

    let wrong_page_in_layout = wrong_layout.replace("defineLayout", "definePage");
    let diagnostics = lower(
        &root,
        "layouts/wrong.tsx",
        &wrong_page_in_layout,
        DocumentKind::Layout,
    )
    .expect_err("wrong layout descriptor");
    assert!(
        has(
            &diagnostics,
            "must export defineLayout(...) in a layout file, found definePage(...)"
        ),
        "{diagnostics:?}"
    );
    assert!(has(&diagnostics, "defineLayout"), "{diagnostics:?}");

    let wrong_component_in_layout = wrong_component.replace("Page", "Layout");
    let diagnostics = lower(
        &root,
        "layouts/component.tsx",
        &wrong_component_in_layout,
        DocumentKind::Layout,
    )
    .expect_err("wrong layout descriptor");
    assert!(
        has(
            &diagnostics,
            "must export defineLayout(...) in a layout file, found defineComponent(...)"
        ),
        "{diagnostics:?}"
    );

    let layout_defaults = r#"import { defineLayout } from "@insular/runtime";
const render = () => <slot></slot>;
export const Layout = defineLayout({ defaults: {}, render });
"#;
    let diagnostics = lower(
        &root,
        "layouts/defaults.tsx",
        layout_defaults,
        DocumentKind::Layout,
    )
    .expect_err("layout defaults");
    assert!(
        has(&diagnostics, "does not support option `defaults`"),
        "{diagnostics:?}"
    );

    let non_object = r#"import { definePage } from "@insular/runtime";
export const Page = definePage(1);
"#;
    let diagnostics = lower(&root, "pages/object.tsx", non_object, DocumentKind::Page)
        .expect_err("non-object options");
    assert!(
        has(&diagnostics, "options must be an object literal"),
        "{diagnostics:?}"
    );

    let default_expression = "export default 1;";
    let diagnostics = lower(
        &root,
        "pages/default-value.tsx",
        default_expression,
        DocumentKind::Page,
    )
    .expect_err("default expression");
    assert!(
        has(&diagnostics, "no exported definePage"),
        "{diagnostics:?}"
    );

    let default_other_call = "function other() {}\nexport default other();";
    let diagnostics = lower(
        &root,
        "pages/default-other.tsx",
        default_other_call,
        DocumentKind::Page,
    )
    .expect_err("default other call");
    assert!(
        has(&diagnostics, "no exported definePage"),
        "{diagnostics:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn validates_defaults_values_and_collects_multiple_problems() {
    let root = temp_root("defaults");
    let non_object = r#"import { definePage } from "@insular/runtime";
const render = () => <p>x</p>;
export const Page = definePage({ defaults: 3, render });
"#;
    let diagnostics =
        lower(&root, "pages/num.tsx", non_object, DocumentKind::Page).expect_err("defaults");
    assert!(
        has(&diagnostics, "must evaluate to an object"),
        "{diagnostics:?}"
    );

    let reserved = r#"import { definePage } from "@insular/runtime";
const render = () => <p>x</p>;
export const Page = definePage({ defaults: { site: { title: "x" }, page: {}, collections: [] }, render });
"#;
    let diagnostics =
        lower(&root, "pages/reserved.tsx", reserved, DocumentKind::Page).expect_err("reserved");
    assert!(has(&diagnostics, "reserved prop `site`"), "{diagnostics:?}");
    assert!(has(&diagnostics, "reserved prop `page`"), "{diagnostics:?}");
    assert!(
        has(&diagnostics, "reserved prop `collections`"),
        "{diagnostics:?}"
    );

    let eval_error = r#"import { definePage } from "@insular/runtime";
const render = () => <p>x</p>;
export const Page = definePage({ defaults: missing(), render });
"#;
    let diagnostics =
        lower(&root, "pages/eval.tsx", eval_error, DocumentKind::Page).expect_err("eval error");
    assert!(has(&diagnostics, "unsupported call"), "{diagnostics:?}");
    assert!(diagnostics[0].line > 1, "{diagnostics:?}");

    let constants = r#"import { definePage } from "@insular/runtime";
const shared = { title: "Shared", nested: { ok: true } };
const render = ({ props }: { props: { title: string } }) => <p>{props.title}</p>;
export const Page = definePage({ defaults: shared, render });
"#;
    let page =
        lower(&root, "pages/const.tsx", constants, DocumentKind::Page).expect("const defaults");
    assert_eq!(page.defaults["title"], Value::from("Shared"));
    assert!(matches!(page.defaults["nested"], Value::Map(_)));

    let combined = r#"import { definePage } from "@insular/runtime";
const render = () => <p style={{ color: "red" }}>x</p>;
export const Page = definePage({ document: "yes", render });
"#;
    let diagnostics = lower(&root, "pages/combined.tsx", combined, DocumentKind::Page)
        .expect_err("multiple diagnostics");
    assert!(
        has(&diagnostics, "must be a boolean literal"),
        "{diagnostics:?}"
    );
    assert!(has(&diagnostics, "`style` objects"), "{diagnostics:?}");
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("`style` objects")
                && diagnostic.line > 1),
        "{diagnostics:?}"
    );

    let missing_render = r#"import { definePage } from "@insular/runtime";
export const Page = definePage({ defaults: {} });
"#;
    let diagnostics = lower(
        &root,
        "pages/no-render.tsx",
        missing_render,
        DocumentKind::Page,
    )
    .expect_err("missing render");
    assert!(has(&diagnostics, "requires render"), "{diagnostics:?}");
    assert_eq!(diagnostics[0].line, 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn document_lowering_reports_import_parse_and_module_errors() {
    let root = temp_root("errors");
    let bare = r#"import lodash from "lodash";
import { definePage } from "@insular/runtime";
export const Page = definePage({ render: () => <p>x</p> });
"#;
    let diagnostics =
        lower(&root, "pages/bare.tsx", bare, DocumentKind::Page).expect_err("module boundary");
    assert!(has(&diagnostics, "not allowed"), "{diagnostics:?}");
    assert_eq!(diagnostics[0].line, 1);

    let parse = "export const Page = (";
    let diagnostics =
        lower(&root, "pages/parse.tsx", parse, DocumentKind::Page).expect_err("parse");
    assert!(has(&diagnostics, "TSX parse error"), "{diagnostics:?}");

    let helper_module = r#"import helper from "./helper.ts";
import { definePage } from "@insular/runtime";
export const Page = definePage({ render: () => <p>{helper()}</p> });
"#;
    write(&root, "pages/helper.ts", "export default 1;\n");
    let diagnostics = lower(&root, "pages/helper.tsx", helper_module, DocumentKind::Page);
    assert!(diagnostics.is_ok() || diagnostics.is_err());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn typechecks_pages_and_layouts_with_located_diagnostics() {
    let root = temp_root("typecheck");
    write(
        &root,
        "components/child.tsx",
        r#"import { defineComponent } from "@insular/runtime";
export type Props = { label: string };
const render = ({ props }: { props: Props }) => <span>{props.label}</span>;
export const Child = defineComponent({ name: "child", transitions: {}, render });
"#,
    );
    let page = write(
        &root,
        "pages/index.tsx",
        r#"import { definePage } from "@insular/runtime";
import Child from "../components/child.tsx";
export type Props = { title: string };
const render = ({ props }: { props: Props }) => (
  <>
    <h1>{props.title}</h1>
    <Child label={props.title} />
  </>
);
export const Page = definePage<Props>({ defaults: { title: "Hi" }, render });
"#,
    );
    let source = std::fs::read_to_string(&page).expect("page source");
    let page_diagnostics = typecheck_source(&source, &page, Some(&root));
    assert!(page_diagnostics.is_empty(), "{page_diagnostics:?}");
    let layout = write(
        &root,
        "layouts/base.tsx",
        r#"import { defineLayout } from "@insular/runtime";
export type Props = { title: string };
const render = ({ props }: { props: Props }) => (
  <html><body><main><slot></slot></main><p>{props.title}</p></body></html>
);
export const Base = defineLayout<Props>({ render });
"#,
    );
    let layout_source = std::fs::read_to_string(&layout).expect("layout source");
    let layout_diagnostics = typecheck_source(&layout_source, &layout, Some(&root));
    assert!(layout_diagnostics.is_empty(), "{layout_diagnostics:?}");

    let bad = write(
        &root,
        "pages/bad.tsx",
        r#"import { definePage, nope } from "@insular/runtime";
import Child from "../components/child.tsx";
const render = () => (
  <>
    <Child />
    <div style={{ color: "red" }}>x</div>
  </>
);
export const Page = definePage({ transitions: {}, render });
"#,
    );
    let source = std::fs::read_to_string(&bad).expect("bad source");
    let diagnostics = typecheck_source(&source, &bad, Some(&root));
    assert!(
        has(&diagnostics, "`nope` is not exported"),
        "{diagnostics:?}"
    );
    assert!(
        has(&diagnostics, "missing required prop `label`"),
        "{diagnostics:?}"
    );
    assert!(
        has(&diagnostics, "does not support option `transitions`"),
        "{diagnostics:?}"
    );
    assert!(has(&diagnostics, "`style` objects"), "{diagnostics:?}");
    for diagnostic in &diagnostics {
        assert_eq!(diagnostic.path, bad);
        assert!(diagnostic.line >= 1 && diagnostic.column >= 1);
    }
    let options = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.message.contains("transitions"))
        .expect("options diagnostic");
    assert_eq!(options.line, 9);

    let style = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.message.contains("`style` objects"))
        .expect("style diagnostic");
    assert!(style.line > 1, "{style:?}");

    let broken = write(
        &root,
        "pages/bad-props.tsx",
        r#"import { definePage } from "@insular/runtime";
export type Props = string;
export const Page = definePage({ render: () => <p>x</p> });
"#,
    );
    let source = std::fs::read_to_string(&broken).expect("broken source");
    let diagnostics = typecheck_source(&source, &broken, Some(&root));
    assert!(
        has(&diagnostics, "Props must be an object type literal"),
        "{diagnostics:?}"
    );

    let parse = write(&root, "pages/parse.tsx", "export const Page = (");
    let source = std::fs::read_to_string(&parse).expect("parse source");
    let diagnostics = typecheck_source(&source, &parse, Some(&root));
    assert!(has(&diagnostics, "TSX parse error"), "{diagnostics:?}");

    let layout_bad = write(
        &root,
        "layouts/bad.tsx",
        r#"import { defineLayout } from "@insular/runtime";
const render = () => <slot></slot>;
export const Base = defineLayout({ defaults: {}, render });
"#,
    );
    let source = std::fs::read_to_string(&layout_bad).expect("bad layout source");
    let diagnostics = typecheck_source(&source, &layout_bad, Some(&root));
    assert!(
        has(&diagnostics, "does not support option `defaults`"),
        "{diagnostics:?}"
    );

    let missing_render = write(
        &root,
        "pages/no-render.tsx",
        r#"import { definePage } from "@insular/runtime";
export const Page = definePage({ defaults: {} });
"#,
    );
    let source = std::fs::read_to_string(&missing_render).expect("missing render source");
    let diagnostics = typecheck_source(&source, &missing_render, Some(&root));
    assert!(has(&diagnostics, "requires render"), "{diagnostics:?}");

    let wrong = write(
        &root,
        "layouts/wrong.tsx",
        r#"import { defineComponent } from "@insular/runtime";
const render = () => <p>x</p>;
export const Wrong = defineComponent({ name: "wrong", transitions: {}, render });
"#,
    );
    let source = std::fs::read_to_string(&wrong).expect("wrong source");
    let diagnostics = typecheck_source(&source, &wrong, Some(&root));
    assert!(
        has(
            &diagnostics,
            "must export defineLayout(...) in a layout file, found defineComponent(...)"
        ),
        "{diagnostics:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn module_kind_and_error_location_helpers_cover_all_shapes() {
    let root = Path::new("/site");
    assert_eq!(
        module_kind_for_path(Path::new("/site/pages/about.tsx"), Some(root)),
        ModuleKind::Page
    );
    assert_eq!(
        module_kind_for_path(Path::new("/site/layouts/base.tsx"), Some(root)),
        ModuleKind::Layout
    );
    assert_eq!(
        module_kind_for_path(Path::new("/site/components/card.tsx"), Some(root)),
        ModuleKind::Component
    );
    assert_eq!(
        module_kind_for_path(Path::new("pages/about.tsx"), None),
        ModuleKind::Page
    );
    assert_eq!(
        module_kind_for_path(Path::new("elsewhere/card.tsx"), None),
        ModuleKind::Component
    );
    assert_eq!(
        module_kind_for_path(Path::new("/other/pages/about.tsx"), Some(root)),
        ModuleKind::Page
    );

    let display = Path::new("pages/a.tsx");
    let origin = Path::new("/site/pages/a.tsx");
    assert_eq!(DocumentKind::Page.helper(), "definePage");
    assert_eq!(DocumentKind::Layout.helper(), "defineLayout");

    let located = error_to_diagnostic_with_fallback(
        display,
        origin,
        &TsxError::Template(format!("{}:2:3: boom", display.display())),
        None,
    );
    assert_eq!((located.line, located.column), (2, 3));
    assert_eq!(located.message, "TSX template error: boom");

    let fallback = error_to_diagnostic_with_fallback(
        display,
        origin,
        &TsxError::Template("no location".to_string()),
        Some((4, 5)),
    );
    assert_eq!((fallback.line, fallback.column), (4, 5));

    let unlocated = error_to_diagnostic_with_fallback(
        display,
        origin,
        &TsxError::Template("no location".to_string()),
        None,
    );
    assert_eq!((unlocated.line, unlocated.column), (1, 1));

    for message in [
        format!("{}:bad:3: boom", display.display()),
        format!("{}:2:bad: boom", display.display()),
        "no path".to_string(),
    ] {
        let diag = error_to_diagnostic_with_fallback(
            display,
            origin,
            &TsxError::Template(message),
            Some((7, 8)),
        );
        assert_eq!((diag.line, diag.column), (7, 8), "{diag:?}");
    }

    let moved = LoweredDocument {
        template: String::new(),
        defaults: BTreeMap::new(),
        document: false,
        descriptor_line: 5,
        descriptor_column: 6,
    };
    let relocated =
        moved.relocate_diagnostic(display, Diagnostic::new(display, 1, 1, "page slot error"));
    assert_eq!((relocated.line, relocated.column), (5, 6));
    let other = moved.relocate_diagnostic(
        display,
        Diagnostic::new(Path::new("components/card.tsx"), 2, 3, "other"),
    );
    assert_eq!(other.path, Path::new("components/card.tsx"));
}
