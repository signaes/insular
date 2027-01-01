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
        js.contains("import { h } from \"../islands/vdom.js\";"),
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
    assert!(report.out.join("islands/effects.js").is_file());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_renders_a_tsx_fragment_component_with_client_fragment_calls() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/fragments.tsx",
        r##"type Props = { label: string };
const render = ({ props }: { props: Props }) => (
  <>
    <p>{props.label}</p>
    <span>{props.label}</span>
  </>
);
export const Fragments = defineComponent({ name: "fragments", transitions: {}, render });
"##,
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/fragments.tsx"><fragments label="Hi"></fragments>"#,
    );
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(
        output.contains("<p data-insular-component=\"fragments\">Hi</p><span data-insular-component=\"fragments\">Hi</span>"),
        "{output}"
    );
    let js = std::fs::read_to_string(report.out.join("tsx/fragments.js")).unwrap();
    assert!(
        js.contains("import { h } from \"../islands/vdom.js\";"),
        "{js}"
    );
    assert!(js.contains("h(h.fragment, null"), "{js}");
    let template = std::fs::read_to_string(report.out.join("tsx/fragments.html")).unwrap();
    assert!(
        template.contains("<p>{{ label }}</p><span>{{ label }}</span>"),
        "{template}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_renders_a_tsx_fragment_island_without_template_view_codegen() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/fragments.tsx",
        r##"type Props = { label: string };
const render = ({ props }: { props: Props }) => (
  <>
    <p>{props.label}</p>
    <span>{props.label}</span>
  </>
);
export const Fragments = defineComponent({ name: "fragments", transitions: {}, render });
"##,
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/fragments.tsx"><fragments :island="fragments" label="Hi"></fragments>"#,
    );
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(
        output.contains("<!--insular-island--><p data-insular-component=\"fragments\" data-insular-island=\"fragments\" data-insular-props="),
        "{output}"
    );
    assert!(
        output.contains("</p><span data-insular-component=\"fragments\" data-insular-island=\"fragments\" data-insular-props="),
        "{output}"
    );
    assert!(
        output.contains(">Hi</span><!--/insular-island-->"),
        "{output}"
    );
    assert!(
        !output.contains("<div data-insular-component=\"fragments\""),
        "{output}"
    );
    assert!(!report.out.join("islands/fragments.view.js").exists());
    let island = std::fs::read_to_string(report.out.join("islands/fragments.js")).unwrap();
    assert!(island.contains("h(h.fragment, null"), "{island}");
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
fn check_and_build_report_tsx_salt_reserved_events_with_locations() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Home</p>");
    write_file(
        &dir,
        "components/clicker.tsx",
        r#"const render = () => <p>x</p>;
export const Clicker = defineComponent({
  name: "clicker",
  transitions: {},
  render,
  events: { click: "go" },
});
"#,
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let located = diagnostics.iter().any(|diagnostic| {
        diagnostic.message.contains("clicker.tsx:6:13")
            && diagnostic.message.contains("event `click`")
            && diagnostic.message.contains("salt")
    });
    assert!(located, "{diagnostics:?}");
    let error = site.build(&BuildOptions::default()).unwrap_err();
    let message = error.to_string();
    assert!(message.contains("clicker.tsx:6:13"), "{message}");
    assert!(message.contains("event `click`"), "{message}");
    assert!(message.contains("salt"), "{message}");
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
fn build_tsx_island_seeds_state_from_serialized_props() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/panel.tsx",
        r##"type Props = { label: string };
type PanelState = { kind: string; count: number };
const panelState = state<PanelState>()({
  initial: { kind: "idle", count: 0 },
  variants: [
    { kind: "idle", count: 0 },
    { kind: "active", count: 2 },
  ],
});
const render = ({ props, state }: { props: Props; state: PanelState }) => (
  <div class="panel" data-kind={state.kind}>
    <p>{props.label}</p>
    <span>{state.count}</span>
  </div>
);
export const Panel = defineComponent({ name: "panel", state: panelState, transitions: {}, render });
"##,
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/panel.tsx"><panel :island="panel" label="Hi" state="{{ state }}"></panel>"#,
    );
    write_file(
        &dir,
        "pages/index.json",
        r#"{"state":{"kind":"active","count":2}}"#,
    );
    write_file(
        &dir,
        "pages/idle.html",
        r#"<link rel="insular-import" href="../components/panel.tsx"><panel :island="panel" label="Hi"></panel>"#,
    );

    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();

    let active = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(active.contains("data-kind=\"active\""), "{active}");
    assert!(active.contains("<span>2</span>"), "{active}");
    assert!(!active.contains("data-kind=\"idle\""), "{active}");
    assert!(
        active.contains(
            "data-insular-props=\"{&quot;label&quot;:&quot;Hi&quot;,&quot;state&quot;:{&quot;count&quot;:2,&quot;kind&quot;:&quot;active&quot;}}\""
        ),
        "{active}"
    );

    let idle = std::fs::read_to_string(report.out.join("idle/index.html")).unwrap();
    assert!(idle.contains("data-kind=\"idle\""), "{idle}");
    assert!(idle.contains("<span>0</span>"), "{idle}");
    assert!(
        idle.contains(
            "data-insular-props=\"{&quot;label&quot;:&quot;Hi&quot;,&quot;state&quot;:{&quot;count&quot;:0,&quot;kind&quot;:&quot;idle&quot;}}\""
        ),
        "{idle}"
    );

    let module = std::fs::read_to_string(report.out.join("islands/panel.js")).unwrap();
    assert!(
        module.contains("__seedIslandState(__component, props)"),
        "{module}"
    );
    assert!(
        !module.contains("state: __component.state ? __component.state.initial : null"),
        "{module}"
    );
    assert!(
        module.contains("seedIslandState as __seedIslandState"),
        "{module}"
    );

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

fn compiled_card() -> crate::site::tsx::CompiledComponent {
    crate::site::tsx::CompiledComponent {
        source: PathBuf::from("components/card.tsx"),
        relative_source: "card.tsx".to_string(),
        js: "export const Card = 1;".to_string(),
        template: "<p>x</p>".to_string(),
        usage: Default::default(),
        motion: Default::default(),
        json_imports: vec![],
        manifest: crate::site::tsx::TsxComponentManifest {
            name: "card".to_string(),
            export: "Card".to_string(),
            props: vec![],
            state: None,
            transitions: vec![],
            lifecycle: Vec::new(),
            events: Vec::new(),
        },
    }
}

#[test]
fn tsx_component_plan_and_writer_cover_collisions_and_io_errors() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/card.tsx",
        "const render = () => <p>x</p>;\nexport const Card = defineComponent({ name: \"card\", transitions: {}, render });",
    );
    let out = dir.join("out");
    let mut paths = BTreeSet::new();
    for relative in [
        "tsx/card.js",
        "tsx/card.html",
        "tsx/card.island.js",
        "tsx/components.json",
    ] {
        assert!(super::output::insert_output_path(
            &mut paths,
            &out.join(relative)
        ));
    }
    assert!(super::output::insert_output_path(
        &mut paths,
        &out.join("islands/runtime.js")
    ));
    let mut diagnostics = Vec::new();
    let plan = super::tsx_components::plan_tsx_components(
        &dir,
        &out,
        &mut paths,
        &mut diagnostics,
        &crate::site::tsx::ClientImports::default(),
    );
    assert_eq!(plan.components.len(), 1);
    assert!(
        diagnostics
            .iter()
            .filter(|d| d.message.contains("output collision"))
            .count()
            >= 4,
        "{diagnostics:?}"
    );

    let component = compiled_card();
    let single_plan = super::tsx_components::TsxPlan {
        components: vec![component.clone()],
        html_modules: vec![],
    };
    let blocked_out = make_temp();
    std::fs::write(blocked_out.join("file"), "x").unwrap();
    let error = super::tsx_components::write_tsx_components(
        &blocked_out.join("file"),
        &single_plan,
        &crate::site::tsx::ClientImports::default(),
        insular_core::template::motion::MotionStyleMode::Stylesheet,
    )
    .expect_err("out file should fail");
    assert!(error.to_string().contains("cannot create"), "{error}");
    let _ = std::fs::remove_dir_all(&blocked_out);

    let blocked_islands = make_temp();
    std::fs::create_dir_all(blocked_islands.join("out")).unwrap();
    std::fs::write(blocked_islands.join("out/islands"), "x").unwrap();
    let error = super::tsx_components::write_tsx_components(
        &blocked_islands.join("out"),
        &single_plan,
        &crate::site::tsx::ClientImports::default(),
        insular_core::template::motion::MotionStyleMode::Stylesheet,
    )
    .expect_err("islands file should fail");
    assert!(error.to_string().contains("cannot create"), "{error}");
    let _ = std::fs::remove_dir_all(&blocked_islands);

    for blocked in [
        "out/tsx/card.js",
        "out/tsx/card.html",
        "out/tsx/card.island.js",
        "out/tsx/components.json",
        "out/islands/runtime.js",
    ] {
        let error_dir = make_temp();
        let target_out = error_dir.join("out");
        let blocked_path = error_dir.join(blocked);
        std::fs::create_dir_all(&blocked_path).unwrap();
        let error = super::tsx_components::write_tsx_components(
            &target_out,
            &single_plan,
            &crate::site::tsx::ClientImports::default(),
            insular_core::template::motion::MotionStyleMode::Stylesheet,
        )
        .expect_err("blocked write should fail");
        assert!(error.to_string().contains("cannot write"), "{error}");
        let _ = std::fs::remove_dir_all(&error_dir);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tsx_island_planning_reports_collisions_compile_and_read_errors() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/badge.tsx",
        "type Props = { label: string };\nconst render = ({ props }: { props: Props }) => <span>{props.label}</span>;\nexport const Badge = defineComponent({ name: \"badge\", transitions: {}, render });",
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/badge.tsx"><badge :island="badge" label="Oi"></badge>"#,
    );
    let site = Site::load(&dir).unwrap();
    let page_path = dir.join("pages/index.html");
    let source = std::fs::read_to_string(&page_path).unwrap();
    let analysis = insular_core::Template::parse_page_with_aliases(
        &source,
        &page_path,
        &site.config().aliases,
    )
    .unwrap();
    let defs = crate::site::island_assets::collect_island_defs(analysis.template.analyzed());
    let names = BTreeSet::from(["badge".to_string()]);
    let out = dir.join("out");

    let mut paths = BTreeSet::new();
    super::output::insert_output_path(&mut paths, &out.join("islands/badge.js"));
    let mut diagnostics = Vec::new();
    let _plan = super::islands::plan_islands(
        &site,
        &out,
        &names,
        &defs,
        &mut paths,
        &mut diagnostics,
        &crate::site::tsx::ClientImports::default(),
    );
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("output collision")),
        "{diagnostics:?}"
    );

    write_file(&dir, "components/badge.tsx", "const =");
    let mut paths = BTreeSet::new();
    let mut diagnostics = Vec::new();
    let _plan = super::islands::plan_islands(
        &site,
        &out,
        &names,
        &defs,
        &mut paths,
        &mut diagnostics,
        &crate::site::tsx::ClientImports::default(),
    );
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("cannot compile TSX island")),
        "{diagnostics:?}"
    );

    std::fs::remove_file(dir.join("components/badge.tsx")).unwrap();
    let mut paths = BTreeSet::new();
    let mut diagnostics = Vec::new();
    let _plan = super::islands::plan_islands(
        &site,
        &out,
        &names,
        &defs,
        &mut paths,
        &mut diagnostics,
        &crate::site::tsx::ClientImports::default(),
    );
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("cannot read TSX island")),
        "{diagnostics:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn site_analyze_reports_directory_import_read_error() {
    let dir = make_temp();
    std::fs::create_dir_all(dir.join("broken")).unwrap();
    std::fs::write(dir.join("broken/broken.html"), [0xff, 0xfe]).unwrap();
    let page_path = dir.join("page.html");
    let error = insular_core::template::analyze::analyze_page(
        r#"<link rel="insular-import" href="./broken"><broken></broken>"#,
        &page_path,
    )
    .expect_err("broken directory import");
    assert!(
        error.to_string().contains("cannot read import `broken`"),
        "{error}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn site_analyze_reports_cyclic_and_duplicate_directory_imports() {
    let dir = make_temp();
    std::fs::create_dir_all(dir.join("card")).unwrap();
    std::fs::write(dir.join("card/card.html"), "<article>Card</article>").unwrap();
    let page_path = dir.join("page.html");
    let duplicate = insular_core::template::analyze::analyze_page(
        r#"<link rel="insular-import" href="./card"><link rel="insular-import" href="./card"><card></card>"#,
        &page_path,
    )
    .expect_err("duplicate directory import");
    assert!(
        duplicate.to_string().contains("duplicate import"),
        "{duplicate}"
    );

    std::fs::write(
        dir.join("cycle/cycle.html"),
        r#"<link rel="insular-import" href="."><cycle></cycle>"#,
    )
    .unwrap_or_else(|_| {
        std::fs::create_dir_all(dir.join("cycle")).unwrap();
        std::fs::write(
            dir.join("cycle/cycle.html"),
            r#"<link rel="insular-import" href="."><cycle></cycle>"#,
        )
        .unwrap();
    });
    let cyclic = insular_core::template::analyze::analyze_page(
        r#"<link rel="insular-import" href="./cycle"><cycle></cycle>"#,
        &dir.join("cycle_page.html"),
    )
    .expect_err("cyclic directory import");
    assert!(
        cyclic.to_string().contains("cyclic import `cycle`"),
        "{cyclic}"
    );

    let file_cycle_path = dir.join("self.html");
    std::fs::write(
        &file_cycle_path,
        r#"<link rel="insular-import" href="./self.html"><self></self>"#,
    )
    .unwrap();
    let file_cyclic = insular_core::template::analyze::analyze_page(
        &std::fs::read_to_string(&file_cycle_path).unwrap(),
        &file_cycle_path,
    )
    .expect_err("cyclic file import");
    assert!(
        file_cyclic.to_string().contains("cyclic import `self`"),
        "{file_cyclic}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_wires_tsx_lifecycle_and_declared_events_into_island_module() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/row-list.tsx",
        r##"type Props = { label: string };
const render = ({ props }: { props: Props }) => (
  <ul class="list">
    <li class="row" data-label={props.label}>{props.label}</li>
  </ul>
);
export const RowList = defineComponent({
  name: "row-list",
  transitions: {
    start: () => ({ label: "started" }),
    drop: () => ({ label: "dropped" }),
  },
  events: {
    dragstart: { selector: ".row", action: "start" },
    drop: "drop",
  },
  lifecycle: {
    mount: ({ root }: { root: Element }) => {
      root.setAttribute("data-mounted", "true");
      return () => root.removeAttribute("data-mounted");
    },
  },
  render,
});
"##,
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/row-list.tsx"><row-list label="Hi" :island="row-list"></row-list>"#,
    );
    let site = crate::Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&crate::BuildOptions::default()).unwrap();
    let page = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(page.contains("data-label=\"Hi\""), "{page}");
    assert!(!page.contains("data-mounted"), "{page}");
    let island = std::fs::read_to_string(report.out.join("islands/row-list.js")).unwrap();
    assert!(
        island.contains("lifecycleHook as __lifecycleHook"),
        "{island}"
    );
    assert!(
        island.contains("componentEventListeners as __componentEventListeners"),
        "{island}"
    );
    assert!(island.contains("mounted:"), "{island}");
    assert!(!island.contains("updated:"), "{island}");
    assert!(!island.contains("unmounted:"), "{island}");
    let template = std::fs::read_to_string(report.out.join("tsx/row-list.html")).unwrap();
    assert!(template.contains("<li class=\"row\""), "{template}");
    assert!(!template.contains("data-mounted"), "{template}");
    let manifest = std::fs::read_to_string(report.out.join("tsx/components.json")).unwrap();
    assert!(manifest.contains("\"lifecycle\":[\"mount\"]"), "{manifest}");
    assert!(manifest.contains("\"event\":\"dragstart\""), "{manifest}");
    let _ = std::fs::remove_dir_all(&dir);
}
