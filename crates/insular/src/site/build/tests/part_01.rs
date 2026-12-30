use super::*;

#[test]
fn builds_page_with_sidecar_props() {
    let dir = make_temp();
    write_file(&dir, "pages/about.html", "<h1>{{ title }}</h1>");
    write_file(&dir, "pages/about.json", r#"{"title":"About"}"#);

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("about/index.html")).unwrap();
    assert_eq!(output, "<h1>About</h1>");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn layout_wraps_page_content() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
    write_file(&dir, "pages/index.html", "<p>Home</p>");
    write_file(
        &dir,
        "layouts/base.html",
        "<html><body><slot></slot></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert_eq!(output, "<html><body><p>Home</p></body></html>");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn named_slot_fills_layout_slot() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
    write_file(
        &dir,
        "pages/index.html",
        "<template slot=\"aside\"><p>Aside</p></template><p>Home</p>",
    );
    write_file(
        &dir,
        "layouts/base.html",
        "<html><body><slot></slot><slot name=\"aside\"></slot></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert_eq!(output, "<html><body><p>Home</p><p>Aside</p></body></html>");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn full_document_rejects_layout() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
    write_file(
        &dir,
        "pages/index.html",
        "<!DOCTYPE html><html><body><p>Home</p></body></html>",
    );
    write_file(
        &dir,
        "layouts/base.html",
        "<html><body><slot></slot></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Diagnostics(_)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn static_files_are_copied_with_content_hash() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Home</p>");
    write_file(&dir, "static/style.css", "body{}");

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let hashed = hashed_asset_url(&report.out, "/static/style.css").unwrap();
    assert!(report.out.join(hashed.trim_start_matches('/')).exists());
    let content = std::fs::read_to_string(report.out.join(hashed.trim_start_matches('/'))).unwrap();
    assert_eq!(content, "body{}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pretty_url_mapping() {
    assert_eq!(
        output_path_for_page(Path::new("pages/about.html"), UrlStyle::Pretty),
        PathBuf::from("about/index.html")
    );
    assert_eq!(
        output_path_for_page(Path::new("pages/index.html"), UrlStyle::Pretty),
        PathBuf::from("index.html")
    );
    assert_eq!(
        output_path_for_page(Path::new("pages/404.html"), UrlStyle::Pretty),
        PathBuf::from("404.html")
    );
}

#[test]
fn file_url_mapping() {
    assert_eq!(
        output_path_for_page(Path::new("pages/about.html"), UrlStyle::File),
        PathBuf::from("about.html")
    );
}

#[test]
fn theme_links_are_injected_into_every_page() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"theme": ["themes/acme.css"]}"#);
    write_file(&dir, "themes/acme.css", ":root { --color: red; }");
    write_file(
        &dir,
        "pages/index.html",
        "<html><head></head><body><p>Home</p></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains(r#"<link rel="stylesheet" href="/themes/acme.css">"#));
    assert!(
        output
            .find("<link rel=\"stylesheet\" href=\"/themes/acme.css\">")
            .unwrap()
            < output.find("</head>").unwrap()
    );
    assert!(report.out.join("themes/acme.css").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_writes_compiled_tsx_component_artifacts() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Home</p>");
    write_file(
        &dir,
        "components/counter-card.tsx",
        r##"type Props = { label: string };
const render = ({ props }: { props: Props }) => (
  <div class={["card"]}>
    <p>{props.label}</p>
    <button salt={{ click: "tick" }} bridge={{ target: "#panel", swap: "innerHTML", history: "push" }}>Tick</button>
  </div>
);
export const CounterCard = defineComponent({ name: "counter-card", transitions: { tick: () => 1 }, render });
"##,
    );

    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    let js = std::fs::read_to_string(report.out.join("tsx/counter-card.js")).unwrap();
    assert!(
        js.contains("import { h } from \"../islands/runtime.js\";"),
        "{js}"
    );
    assert!(js.contains("h(\"div\""), "{js}");
    let template = std::fs::read_to_string(report.out.join("tsx/counter-card.html")).unwrap();
    assert!(template.contains("<p>{{ label }}</p>"), "{template}");
    assert!(template.contains("data-insular-salt-click"), "{template}");
    let manifest = std::fs::read_to_string(report.out.join("tsx/components.json")).unwrap();
    assert!(manifest.contains("\"schemaVersion\":1"), "{manifest}");
    assert!(manifest.contains("\"name\":\"counter-card\""), "{manifest}");
    assert!(manifest.contains("\"salt\":[\"tick\"]"), "{manifest}");
    assert!(manifest.contains("\"bridge\":true"), "{manifest}");
    let adapter = std::fs::read_to_string(report.out.join("tsx/counter-card.island.js")).unwrap();
    assert!(adapter.contains("autoMountTsxIslands"), "{adapter}");
    assert!(adapter.contains("CounterCard"), "{adapter}");
    assert!(report.out.join("islands/runtime.js").is_file());
    assert!(report.out.join("islands/component.js").is_file());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_and_check_report_invalid_tsx_components() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Home</p>");
    write_file(
        &dir,
        "components/broken.tsx",
        "export const Broken = defineComponent({ name: \"broken\" });",
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics.iter().any(|d| d.message.contains("TSX")),
        "{diagnostics:?}"
    );
    let error = site.build(&BuildOptions::default()).unwrap_err();
    assert!(error.to_string().contains("TSX"), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_imports_tsx_component_from_page_and_emits_island_module() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/badge.tsx",
        r##"type Props = { label: string };
const render = ({ props }: { props: Props }) => (
  <span class={["tag"]}>{props.label}</span>
);
export const Badge = defineComponent({ name: "badge", transitions: {}, render });
"##,
    );
    write_file(
        &dir,
        "pages/about.html",
        r#"<link rel="insular-import" href="../components/badge.tsx"><badge label="Oi"></badge>"#,
    );
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    let output = std::fs::read_to_string(report.out.join("about/index.html")).unwrap();
    assert!(
        output.contains("<span class=\"tag\" data-insular-component=\"badge\">Oi</span>"),
        "{output}"
    );

    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/badge.tsx"><badge :island="badge" label="Oi"></badge>"#,
    );
    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains("data-insular-island=\"badge\""), "{output}");
    assert!(output.contains("/islands/badge.js"), "{output}");
    let module = std::fs::read_to_string(report.out.join("islands/badge.js")).unwrap();
    assert!(module.contains("parseSaltBinding"), "{module}");
    assert!(module.contains("export default"), "{module}");
    assert!(report.out.join("islands/runtime.js").is_file());
    assert!(report.out.join("islands/badge.view.js").is_file());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_reads_json_data_from_html_templates() {
    let dir = make_temp();
    write_file(
        &dir,
        "data/content.json",
        r#"{"title":"Oi","nested":{"n":2},"items":["a","b"]}"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        "<p>{{ json('data/content.json', 'title') }}</p><p>{{ json('data/content.json', 'nested.n') }}</p><p>{{ json('data/content.json', 'items.1') }}</p>",
    );
    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert_eq!(output, "<p>Oi</p><p>2</p><p>b</p>");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_reports_missing_json_data() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.html",
        "<p>{{ json('data/missing.json', 'title') }}</p>",
    );
    let site = Site::load(&dir).unwrap();
    let error = site.build(&BuildOptions::default()).unwrap_err();
    assert!(error.to_string().contains("missing JSON data"), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_renders_tsx_component_with_json_import() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/data.json",
        r#"{"title":"Oi","nested":{"count":2}}"#,
    );
    write_file(
        &dir,
        "components/data-card.tsx",
        r#"import data from "./data.json";
type Props = { label: string };
const render = ({ props }: { props: Props }) => (
  <div><p>{props.label}</p><b>{data.title}</b><i>{data.nested.count}</i></div>
);
export const DataCard = defineComponent({ name: "data-card", transitions: {}, render });
"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/data-card.tsx"><data-card label="Hi"></data-card>"#,
    );
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains("<p>Hi</p>"), "{output}");
    assert!(output.contains("<b>Oi</b>"), "{output}");
    assert!(output.contains("<i>2</i>"), "{output}");
    let js = std::fs::read_to_string(report.out.join("tsx/data-card.js")).unwrap();
    assert!(!js.contains(".json"), "{js}");
    assert!(js.contains("\"Oi\""), "{js}");
    let manifest = std::fs::read_to_string(report.out.join("tsx/components.json")).unwrap();
    assert!(
        manifest.contains("\"specifier\":\"./data.json\""),
        "{manifest}"
    );
    assert!(
        manifest.contains("readonly title: \\\"Oi\\\""),
        "{manifest}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
