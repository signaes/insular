use super::*;

fn diagnostics_text(err: &crate::SiteError) -> String {
    err.to_string()
}

fn write_tsx_site(dir: &Path) {
    write_file(dir, "insular.json", r#"{"layout":"base"}"#);
    write_file(
        dir,
        "components/counter.tsx",
        r#"import { defineComponent, state } from "@insular/runtime";
export type Props = { label: string };
type CounterState = { count: number };
const counterState = state<CounterState>()({
  initial: { count: 0 },
  variants: [{ count: 0 }],
});
const transitions = {
  inc: ({ state }: { state: CounterState }) => ({ count: state.count + 1 }),
};
const render = ({ props, state }: { props: Props; state: CounterState }) => (
  <button salt={{ click: "inc" }}>{props.label}:{state.count}</button>
);
export const Counter = defineComponent<Props, CounterState>({
  name: "counter",
  state: counterState,
  transitions,
  render,
});
"#,
    );
    write_file(
        dir,
        "layouts/base.tsx",
        r#"import { defineLayout } from "@insular/runtime";
export type Props = { title: string };
const render = ({ props }: { props: Props }) => (
  <html>
    <head><title>{props.title}</title></head>
    <body>
      <header><slot name="header"><span>Default header</span></slot></header>
      <main><slot></slot></main>
    </body>
  </html>
);
export const Base = defineLayout<Props>({ render });
"#,
    );
    write_file(
        dir,
        "pages/about.tsx",
        r#"import { definePage } from "@insular/runtime";
import Counter from "../components/counter.tsx";
export type Props = { title: string; subtitle?: string };
const render = ({ props }: { props: Props }) => (
  <>
    <template slot="header"><strong>{props.title}</strong></template>
    <h1>{props.title}</h1>
    <p>{props.subtitle ?? "fallback subtitle"}</p>
    <Counter label="Clicks" island="counter" />
  </>
);
export const Page = definePage<Props>({
  defaults: { title: "From defaults", subtitle: null },
  render,
});
"#,
    );
    write_file(dir, "pages/about.json", r#"{"title":"About"}"#);
    write_file(
        dir,
        "pages/fallback.tsx",
        r#"import { definePage } from "@insular/runtime";
export type Props = { title: string };
const render = ({ props }: { props: Props }) => <h2>{props.title}</h2>;
export const Page = definePage<Props>({
  defaults: { title: "Fallback" },
  render,
});
"#,
    );
    write_file(
        dir,
        "pages/doc.tsx",
        r#"import { definePage } from "@insular/runtime";
const render = () => <html><body><h1>Standalone</h1></body></html>;
export const Page = definePage({ document: true, render });
"#,
    );
    write_file(dir, "pages/doc.json", r#"{"layout":null}"#);
}

#[test]
fn builds_tsx_page_and_layout_with_defaults_slots_islands_and_no_tsx_page_artifacts() {
    let dir = make_temp();
    write_tsx_site(&dir);
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| !diagnostic.path.starts_with("pages/about.tsx")
                && !diagnostic.path.starts_with("layouts/base.tsx")),
        "unexpected TSX page/layout diagnostics: {diagnostics:?}"
    );

    let report = site.build(&BuildOptions::default()).unwrap();
    let about = std::fs::read_to_string(report.out.join("about/index.html")).unwrap();
    assert!(about.contains("<title>About</title>"), "{about}");
    assert!(about.contains("<strong>About</strong>"), "{about}");
    assert!(about.contains("<p>fallback subtitle</p>"), "{about}");
    assert!(
        about.contains("data-insular-component=\"counter\"")
            || about.contains("data-insular-component=\"counter\""),
        "{about}"
    );
    assert!(about.contains("data-insular-island"), "{about}");
    assert!(about.contains("data-insular-salt-click"), "{about}");
    assert!(!about.contains("Default header"), "{about}");

    let fallback = std::fs::read_to_string(report.out.join("fallback/index.html")).unwrap();
    assert!(
        fallback.contains("<span>Default header</span>"),
        "{fallback}"
    );
    assert!(fallback.contains("<h2>Fallback</h2>"), "{fallback}");

    assert!(report.out.join("tsx/counter.js").exists());
    assert!(report.out.join("islands/counter.js").exists());
    assert!(!report.out.join("tsx/about.js").exists());
    assert!(!report.out.join("tsx/about.html").exists());
    assert!(!report.out.join("tsx/base.js").exists());
    assert!(!report.out.join("tsx/base.html").exists());
    assert!(!report.out.join("tsx/doc.js").exists());
    let manifest = std::fs::read_to_string(report.out.join("tsx/components.json")).unwrap();
    assert!(manifest.contains("\"counter\""), "{manifest}");
    assert!(!manifest.contains("about.tsx"), "{manifest}");
    assert!(!manifest.contains("base.tsx"), "{manifest}");

    let doc = std::fs::read_to_string(report.out.join("doc/index.html")).unwrap();
    assert!(
        doc.starts_with("<!doctype html><html><body><h1>Standalone</h1>"),
        "{doc}"
    );

    let first_about = about;
    let second = site.build(&BuildOptions::default()).unwrap();
    let again = std::fs::read_to_string(second.out.join("about/index.html")).unwrap();
    assert_eq!(first_about, again);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tsx_full_document_and_fragment_html_root_diagnostics_are_located() {
    let dir = make_temp();
    write_tsx_site(&dir);
    write_file(
        &dir,
        "pages/mismatch.tsx",
        r#"import { definePage } from "@insular/runtime";
const render = () => <html><body><p>Oops</p></body></html>;
export const Page = definePage({ render });
"#,
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let mismatch = diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic.path == Path::new("pages/mismatch.tsx")
                && diagnostic
                    .message
                    .contains("set `document: true` in definePage")
        })
        .expect("located fragment mismatch");
    assert_eq!(mismatch.line, 3, "{mismatch:?}");
    assert!(mismatch.column > 1, "{mismatch:?}");
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(
        diagnostics_text(&err).contains("pages/mismatch.tsx:3:"),
        "{}",
        err
    );
    assert!(!dir.join("dist").exists());

    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
    write_file(
        &dir,
        "layouts/base.html",
        "<html><body><slot></slot></body></html>",
    );
    write_file(
        &dir,
        "pages/doc.tsx",
        r#"import { definePage } from "@insular/runtime";
const render = () => <html><body><h1>Doc</h1></body></html>;
export const Page = definePage({ document: true, render });
"#,
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic
            .message
            .contains("full-document pages cannot use a layout")),
        "{diagnostics:?}"
    );
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(diagnostics_text(&err).contains("full-document pages cannot use a layout"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tsx_dynamic_routes_use_sidecars_and_handle_missing_sidecars() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/blog/[slug].tsx",
        r#"import { definePage } from "@insular/runtime";
export type Props = { slug: string; title: string };
const render = ({ props }: { props: Props }) => (
  <article><h1>{props.title}</h1><p>{props.slug}:{props.page.path}:{props.page.url}</p></article>
);
export const Page = definePage<Props>({ render });
"#,
    );
    write_file(
        &dir,
        "pages/blog/[slug].json",
        r#"[{"params":{"slug":"hello"},"props":{"title":"Hello"}},{"params":{"slug":"second"},"props":{"title":"Second"}}]"#,
    );
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    assert_eq!(report.pages, 2);
    let hello = std::fs::read_to_string(report.out.join("blog/hello/index.html")).unwrap();
    assert!(hello.contains("<h1>Hello</h1>"), "{hello}");
    assert!(
        hello.contains("pages/blog/hello.tsx:/blog/hello/"),
        "{hello}"
    );
    assert!(report.out.join("blog/second/index.html").exists());
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(
        &dir,
        "pages/blog/[slug].tsx",
        r#"import { definePage } from "@insular/runtime";
export const Page = definePage({ render: () => <p>x</p> });
"#,
    );
    let err = match Site::load(&dir) {
        Ok(_) => panic!("dynamic route without sidecar should fail"),
        Err(err) => err,
    };
    assert!(err.to_string().contains("missing its sidecar"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn html_files_shadow_tsx_pages_and_layouts_and_route_collisions_are_deterministic() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
    write_file(&dir, "pages/index.html", "<p>HTML page</p>");
    write_file(
        &dir,
        "pages/index.tsx",
        r#"import { definePage } from "@insular/runtime";
export const Page = definePage({ render: () => <p>TSX page</p> });
"#,
    );
    write_file(
        &dir,
        "layouts/base.html",
        "<main class=\"html\"><slot></slot></main>",
    );
    write_file(
        &dir,
        "layouts/base.tsx",
        r#"import { defineLayout } from "@insular/runtime";
export const Base = defineLayout({ render: () => <main class="tsx"><slot></slot></main> });
"#,
    );
    let site = Site::load(&dir).unwrap();
    assert!(site.index.pages.contains_key(Path::new("pages/index.html")));
    assert!(!site.index.pages.contains_key(Path::new("pages/index.tsx")));
    assert_eq!(
        site.index.layouts.get("base"),
        Some(&dir.join("layouts/base.html"))
    );
    let report = site.build(&BuildOptions::default()).unwrap();
    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert_eq!(output, "<main class=\"html\"><p>HTML page</p></main>");
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(
        &dir,
        "pages/same.tsx",
        r#"import { definePage } from "@insular/runtime";
export const Page = definePage({ render: () => <p>TSX</p> });
"#,
    );
    write_file(&dir, "content/same.md", "---\ntitle: MD\n---\n\n# MD\n");
    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(diagnostics_text(&err).contains("output collision"), "{err}");
    let err_again = site.build(&BuildOptions::default()).unwrap_err();
    assert_eq!(err.to_string(), err_again.to_string());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tsx_page_and_layout_diagnostics_are_located_in_check_and_build() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Home</p>");
    write_file(
        &dir,
        "pages/bad.tsx",
        r#"import { definePage } from "@insular/runtime";
const render = () => <p>Bad</p>;
export const Page = definePage({ transitions: {}, render });
"#,
    );
    write_file(
        &dir,
        "layouts/bad.tsx",
        r#"import { defineLayout } from "@insular/runtime";
const render = () => <slot></slot>;
export const Base = defineLayout({ defaults: {}, render });
"#,
    );
    write_file(
        &dir,
        "pages/wrong.tsx",
        r#"import { defineComponent } from "@insular/runtime";
const render = () => <p>Wrong</p>;
export const Page = defineComponent({ name: "wrong", transitions: {}, render });
"#,
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let page_diag = diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic.path == Path::new("pages/bad.tsx")
                && diagnostic
                    .message
                    .contains("does not support option `transitions`")
        })
        .expect("page option diagnostic");
    assert_eq!(page_diag.line, 3, "{page_diag:?}");
    let layout_diag = diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic.path == Path::new("layouts/bad.tsx")
                && diagnostic
                    .message
                    .contains("does not support option `defaults`")
        })
        .expect("layout option diagnostic");
    assert_eq!(layout_diag.line, 3, "{layout_diag:?}");
    let wrong_diag = diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic.path == Path::new("pages/wrong.tsx")
                && diagnostic
                    .message
                    .contains("must export definePage(...) in a page file")
        })
        .expect("wrong descriptor diagnostic");
    assert_eq!(wrong_diag.line, 3, "{wrong_diag:?}");

    let err = site.build(&BuildOptions::default()).unwrap_err();
    let text = diagnostics_text(&err);
    assert!(text.contains("pages/bad.tsx:3:"), "{text}");
    assert!(text.contains("pages/wrong.tsx:3:"), "{text}");
    assert!(!dir.join("dist").exists());

    write_file(&dir, "insular.json", r#"{"layout":"bad"}"#);
    write_file(
        &dir,
        "pages/ok.tsx",
        r#"import { definePage } from "@insular/runtime";
export const Page = definePage({ render: () => <p>OK</p> });
"#,
    );
    write_file(
        &dir,
        "pages/bad.tsx",
        r#"import { definePage } from "@insular/runtime";
export const Page = definePage({ render: () => <p>OK</p> });
"#,
    );
    write_file(
        &dir,
        "pages/wrong.tsx",
        r#"import { definePage } from "@insular/runtime";
export const Page = definePage({ render: () => <p>OK</p> });
"#,
    );
    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    let text = diagnostics_text(&err);
    assert!(text.contains("layouts/bad.tsx:3:"), "{text}");
    assert!(
        text.contains("does not support option `defaults`"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tsx_page_urls_and_output_paths_follow_html_rules() {
    assert_eq!(
        url_for_page(Path::new("pages/about.tsx"), UrlStyle::Pretty),
        "/about/"
    );
    assert_eq!(
        url_for_page(Path::new("pages/index.tsx"), UrlStyle::Pretty),
        "/"
    );
    assert_eq!(
        url_for_page(Path::new("pages/404.tsx"), UrlStyle::Pretty),
        "/404.html"
    );
    assert_eq!(
        output_path_for_page(Path::new("pages/about.tsx"), UrlStyle::Pretty),
        PathBuf::from("about/index.html")
    );
    assert_eq!(
        output_path_for_page(Path::new("pages/index.tsx"), UrlStyle::Pretty),
        PathBuf::from("index.html")
    );
    assert_eq!(
        output_path_for_page(Path::new("pages/404.tsx"), UrlStyle::Pretty),
        PathBuf::from("404.html")
    );
    assert_eq!(
        url_for_page(Path::new("pages/about.tsx"), UrlStyle::File),
        "/about.html"
    );
    assert_eq!(
        url_for_page(Path::new("pages/index.tsx"), UrlStyle::File),
        "/"
    );
    assert_eq!(
        output_path_for_page(Path::new("pages/about.tsx"), UrlStyle::File),
        PathBuf::from("about.html")
    );
    assert_eq!(
        output_path_for_page(Path::new("pages/index.tsx"), UrlStyle::File),
        PathBuf::from("index.html")
    );
    assert_eq!(
        output_path_for_page(Path::new("pages/404.tsx"), UrlStyle::File),
        PathBuf::from("404.html")
    );
    assert_eq!(
        url_for_page(Path::new("pages/blog/index.html"), UrlStyle::File),
        "/blog/index.html"
    );
    assert_eq!(
        url_for_page(Path::new("pages/blog/index.tsx"), UrlStyle::File),
        "/blog/index.html"
    );
    assert_eq!(
        output_path_for_page(Path::new("pages/blog/index.html"), UrlStyle::File),
        PathBuf::from("blog/index.html")
    );
    assert_eq!(
        output_path_for_page(Path::new("pages/blog/index.tsx"), UrlStyle::File),
        PathBuf::from("blog/index.html")
    );
    assert_eq!(
        url_for_page(Path::new("pages/blog/index.tsx"), UrlStyle::Pretty),
        "/blog/"
    );
    assert_eq!(
        output_path_for_page(Path::new("pages/blog/index.tsx"), UrlStyle::Pretty),
        PathBuf::from("blog/index.html")
    );
    assert!(crate::runtime::paths::is_tsx_source(Path::new("a.tsx")));
    assert!(!crate::runtime::paths::is_tsx_source(Path::new("a.html")));
    assert!(!crate::runtime::paths::is_tsx_source(Path::new("a")));
}

#[test]
fn tsx_page_and_layout_error_paths_are_reported_in_check_and_build() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/about.tsx",
        r#"import { definePage } from "@insular/runtime";
export const Page = definePage({ render: () => <p>OK</p> });
"#,
    );
    write_file(&dir, "pages/about.json", "{bad");
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("sidecar JSON error")),
        "{diagnostics:?}"
    );
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(
        diagnostics_text(&err).contains("sidecar JSON error"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(
        &dir,
        "pages/about.tsx",
        r#"import { definePage } from "@insular/runtime";
export const Page = definePage({ render: () => <p>OK</p> });
"#,
    );
    write_file(&dir, "pages/about.json", r#"{"site":{}}"#);
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("reserved prop name `site`")),
        "{diagnostics:?}"
    );
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(
        diagnostics_text(&err).contains("reserved prop name `site`"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(&dir, "layouts/base.html", "<main><slot></slot></main>");
    write_file(
        &dir,
        "pages/about.tsx",
        r#"import { definePage } from "@insular/runtime";
export type Props = { title: string };
export const Page = definePage<Props>({ defaults: { title: "Default" }, render: ({ props }: { props: Props }) => <h1>{props.title}</h1> });
"#,
    );
    write_file(
        &dir,
        "pages/about.json",
        r#"{"layout":"base","title":"Sidecar"}"#,
    );
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    assert_eq!(
        std::fs::read_to_string(report.out.join("about/index.html")).unwrap(),
        "<main><h1>Sidecar</h1></main>"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(
        &dir,
        "pages/orphan.tsx",
        r#"import { definePage } from "@insular/runtime";
export const Page = definePage({
  render: () => (
    <>
      <template slot="aside"><p>A</p></template>
      <p>X</p>
    </>
  ),
});
"#,
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("no layout is selected")),
        "{diagnostics:?}"
    );
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(
        diagnostics_text(&err).contains("no layout is selected"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"absent"}"#);
    write_file(
        &dir,
        "pages/index.tsx",
        r#"import { definePage } from "@insular/runtime";
export const Page = definePage({ render: () => <p>Hi</p> });
"#,
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("missing layout `absent`")),
        "{diagnostics:?}"
    );
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(
        diagnostics_text(&err).contains("missing layout `absent`"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(
        &dir,
        "pages/badslot.tsx",
        r#"import { definePage } from "@insular/runtime";
const render = () => <slot></slot>;
export const Page = definePage({ render });
"#,
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.path == Path::new("pages/badslot.tsx")
                && d.message.contains("pages cannot contain `<slot>`")),
        "{diagnostics:?}"
    );
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(
        diagnostics_text(&err).contains("pages cannot contain `<slot>`"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"bad"}"#);
    write_file(
        &dir,
        "pages/index.tsx",
        r#"import { definePage } from "@insular/runtime";
export const Page = definePage({ render: () => <p>Hi</p> });
"#,
    );
    write_file(
        &dir,
        "layouts/bad.tsx",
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
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.path == Path::new("layouts/bad.tsx")
                && d.message.contains("<template slot=...> may only appear")),
        "{diagnostics:?}"
    );
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(
        diagnostics_text(&err).contains("<template slot=...> may only appear"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"bad"}"#);
    write_file(&dir, "pages/index.html", "<p>Hi</p>");
    write_file(
        &dir,
        "layouts/bad.html",
        r#"<div :unknown="x"><slot></slot></div>"#,
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("unknown directive")),
        "{diagnostics:?}"
    );
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(
        diagnostics_text(&err).contains("unknown directive"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(
        &dir,
        "components/broken.html",
        r#"<div :unknown="x"></div>"#,
    );
    write_file(&dir, "insular.json", r#"{"layout":"imported"}"#);
    write_file(&dir, "pages/index.html", "<p>Hi</p>");
    write_file(
        &dir,
        "layouts/imported.tsx",
        r#"import { defineLayout } from "@insular/runtime";
import Broken from "../components/broken.html";
const render = () => <Broken />;
export const Base = defineLayout({ render });
"#,
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("unknown directive")),
        "{diagnostics:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"gone"}"#);
    write_file(&dir, "pages/index.html", "<p>Hi</p>");
    write_file(
        &dir,
        "layouts/gone.tsx",
        r#"import { defineLayout } from "@insular/runtime";
export const Base = defineLayout({ render: () => <slot></slot> });
"#,
    );
    let site = Site::load(&dir).unwrap();
    std::fs::remove_file(dir.join("layouts/gone.tsx")).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("cannot read file")),
        "{diagnostics:?}"
    );
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(diagnostics_text(&err).contains("cannot read file"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.tsx",
        r#"import { definePage } from "@insular/runtime";
export const Page = definePage({ render: () => <p>Hi</p> });
"#,
    );
    let site = Site::load(&dir).unwrap();
    std::fs::remove_file(dir.join("pages/index.tsx")).unwrap();
    let diagnostics = site.check();
    assert!(!diagnostics.is_empty(), "{diagnostics:?}");
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(diagnostics_text(&err).contains("cannot read file"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tsx_layout_wraps_html_and_markdown_pages_with_named_slots() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"site"}"#);
    write_file(
        &dir,
        "layouts/site.tsx",
        r#"import { defineLayout } from "@insular/runtime";
export type Props = { title: string };
const render = ({ props }: { props: Props }) => (
  <div class="shell">
    <header><slot name="header">H</slot></header>
    <main><slot></slot></main>
    <footer>{props.title}</footer>
  </div>
);
export const Site = defineLayout<Props>({ render });
"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<template slot="header"><span>Head</span></template><p>{{ title }}</p>"#,
    );
    write_file(&dir, "pages/index.json", r#"{"title":"HTML title"}"#);
    write_file(&dir, "content/post.md", "---\ntitle: Post\n---\n\n# Body\n");
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    let index = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert_eq!(
        index,
        "<div class=\"shell\"><header><span>Head</span></header><main><p>HTML title</p></main><footer>HTML title</footer></div>"
    );
    let post = std::fs::read_to_string(report.out.join("post/index.html")).unwrap();
    assert!(post.contains("<header>H</header>"), "{post}");
    assert!(post.contains("<h1>Body</h1>"), "{post}");
    assert!(post.contains("<footer>Post</footer>"), "{post}");
    let _ = std::fs::remove_dir_all(&dir);
}
