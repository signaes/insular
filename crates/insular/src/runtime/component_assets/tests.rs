use super::*;
use std::path::PathBuf;

fn def_with_path(path: &str) -> ComponentDef {
    ComponentDef {
        path: PathBuf::from(path),
        tag: Path::new(path)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned(),
        template: Template {
            origin: PathBuf::from(path),
            roots: Vec::new(),
            imports: BTreeMap::new(),
            props: Vec::new(),
        },
        versioned: false,
        root: PathBuf::from("."),
        default_version: None,
        default_state: None,
        scope_class: None,
        builtin: None,
    }
}

#[test]
fn asset_stem_preserves_nested_directory_structure() {
    let root = Path::new("components");
    assert_eq!(
        asset_stem(&def_with_path("components/button.html"), root),
        "button"
    );
    assert_eq!(
        asset_stem(&def_with_path("components/about/team.html"), root),
        "about/team"
    );
    assert_eq!(
        asset_stem(&def_with_path("components/card/card.html"), root),
        "card/card"
    );
    assert_eq!(
        asset_stem(&def_with_path("components/icons/arrow.svg"), root),
        "icons/arrow"
    );
}

#[test]
fn regular_asset_stems_excludes_island_defs() {
    let button = Rc::new(def_with_path("components/button.html"));
    let mut island_defs = BTreeMap::new();
    island_defs.insert("btn".to_string(), button.clone());

    let mut regular_defs = BTreeMap::new();
    regular_defs.insert("button".to_string(), button);

    let (css, js) = regular_asset_stems(&island_defs, &regular_defs, Path::new("components"));
    assert!(css.is_empty());
    assert!(js.is_empty());
}

#[test]
fn regular_asset_stems_returns_nested_stems() {
    let dir = temp_dir();
    let html_path = dir.join("components/about/team.html");
    write_file(&html_path, "<span>Team</span>");
    write_file(&html_path.with_extension("css"), "span { color: red; }");
    write_file(&html_path.with_extension("js"), "console.log('team');");

    let def = Rc::new(ComponentDef {
        path: html_path.clone(),
        tag: "team".to_string(),
        template: Template {
            origin: html_path,
            roots: Vec::new(),
            imports: BTreeMap::new(),
            props: Vec::new(),
        },
        versioned: false,
        root: dir.join("components/about"),
        default_version: None,
        default_state: None,
        scope_class: None,
        builtin: None,
    });

    let mut regular_defs = BTreeMap::new();
    regular_defs.insert("team".to_string(), def);

    let (css, js) = regular_asset_stems(&BTreeMap::new(), &regular_defs, &dir.join("components"));
    assert!(css.contains_key("about/team"));
    assert!(js.contains_key("about/team"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn inject_component_assets_inserts_tags() {
    let mut css = BTreeSet::new();
    css.insert("/components/button.a1b2c3d4.css".to_string());
    let mut js = BTreeSet::new();
    js.insert("/components/card.e5f6a7b8.js".to_string());

    let output = inject_component_assets(
        "<!DOCTYPE html><html><head></head><body></body></html>",
        &css,
        &js,
    );

    assert!(output.contains(r#"href="/components/button.a1b2c3d4.css""#));
    assert!(output.contains(r#"src="/components/card.e5f6a7b8.js""#));
}

#[test]
fn inject_component_assets_uses_nested_urls() {
    let mut css = BTreeSet::new();
    css.insert("/components/about/team.a1b2c3d4.css".to_string());

    let output = inject_component_assets(
        "<!DOCTYPE html><html><head></head><body></body></html>",
        &css,
        &BTreeSet::new(),
    );

    assert!(output.contains(r#"href="/components/about/team.a1b2c3d4.css""#));
}

fn temp_dir() -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular-component-assets-tests-{n}"));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn write_file(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content).unwrap();
}

#[test]
fn asset_stem_handles_curdir_and_empty_paths() {
    let root = Path::new("components");
    assert_eq!(
        asset_stem(&def_with_path("components/./button.html"), root),
        "button"
    );
    assert_eq!(
        asset_stem(&def_with_path("components/card.tsx"), root),
        "card"
    );
    let empty = ComponentDef {
        path: PathBuf::new(),
        tag: "x".to_string(),
        template: Template {
            origin: PathBuf::new(),
            roots: Vec::new(),
            imports: BTreeMap::new(),
            props: Vec::new(),
        },
        versioned: false,
        root: PathBuf::from("."),
        default_version: None,
        default_state: None,
        scope_class: None,
        builtin: None,
    };
    assert_eq!(asset_stem(&empty, root), ".");
    assert_eq!(
        super::stems::normalize_component_path(Path::new("./components/x.html")),
        PathBuf::from("components/x.html")
    );
}

#[test]
fn sibling_assets_warns_when_both_ts_and_js_exist() {
    let dir = temp_dir();
    let html = dir.join("components/card.html");
    write_file(&html, "<div></div>");
    write_file(&html.with_extension("ts"), "export const x: number = 1;");
    write_file(&html.with_extension("js"), "export const x = 1;");
    let def = def_with_path(&html.to_string_lossy());
    let (_, js) = sibling_assets(&def);
    assert!(js.is_some_and(|asset| asset.is_typescript()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn collect_component_defs_walks_nested_components_and_slots() {
    let dir = temp_dir();
    write_file(&dir.join("components/leaf.html"), "<span></span>");
    write_file(
        &dir.join("components/card.html"),
        "<div><slot></slot><slot name=\"body\"></slot></div>",
    );
    let page = dir.join("page.html");
    let source = "<link rel=\"insular-import\" href=\"./components/card.html\"><link rel=\"insular-import\" href=\"./components/leaf.html\"><card><leaf></leaf><template slot=\"body\"><leaf></leaf></template></card>";
    write_file(&page, source);
    let template = insular_core::template::analyze::analyze(source, &page).unwrap();
    let (islands, regular) = collect_component_defs(&template);
    assert!(islands.is_empty());
    assert!(regular.contains_key("card"));
    assert!(regular.contains_key("leaf"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plan_page_assets_includes_nested_components_slots_and_layout() {
    let dir = temp_dir();
    write_file(&dir.join("components/leaf.html"), "<span>leaf</span>");
    write_file(&dir.join("components/leaf.css"), "span { color: green; }");
    write_file(
        &dir.join("components/leaf.ts"),
        "export const leaf: number = 1;",
    );
    write_file(
        &dir.join("components/card.html"),
        "<link rel=\"insular-import\" href=\"./leaf.html\"><div><leaf></leaf><slot></slot><slot name=\"body\"></slot></div>",
    );
    write_file(&dir.join("components/card.css"), "div { color: red; }");
    write_file(&dir.join("components/side.html"), "<aside>side</aside>");
    write_file(&dir.join("components/side.css"), "aside { color: blue; }");
    write_file(
        &dir.join("layouts/base.html"),
        "<link rel=\"insular-import\" href=\"../components/side.html\"><side></side><slot></slot>",
    );
    let page_path = dir.join("pages/index.html");
    write_file(
        &page_path,
        "<link rel=\"insular-import\" href=\"../components/card.html\">\n\
         <link rel=\"insular-import\" href=\"../components/leaf.html\">\n\
         <card><leaf></leaf><template slot=\"body\"><leaf></leaf></template></card>",
    );
    let layout_path = dir.join("layouts/base.html");

    let page = insular_core::Template::parse_page_file(&page_path).unwrap();
    let layout = insular_core::Template::parse_file(&layout_path).unwrap();
    let components_root = dir.join("components");

    let plan = plan_page_assets(&page.template, Some(&layout), &components_root);
    assert!(plan.css.contains_key("card"));
    assert!(plan.css.contains_key("leaf"));
    assert!(plan.css.contains_key("side"));
    assert!(plan.js.contains_key("leaf"));
    assert!(plan.css["leaf"].source.ends_with("components/leaf.css"));
    assert!(plan.css["leaf"].source.is_file());
    assert_eq!(plan.css["leaf"].logical_url, "/components/leaf.css");
    assert_eq!(plan.js["leaf"].logical_url, "/components/leaf.js");
    assert!(plan.js["leaf"].sibling.is_typescript());
    assert_eq!(plan.css["side"].logical_url, "/components/side.css");

    let page_only = plan_page_assets(&page.template, None, &components_root);
    assert!(page_only.css.contains_key("leaf"));
    assert!(!page_only.css.contains_key("side"));

    let single = plan_template_assets(&page.template, &components_root);
    assert!(single.css.contains_key("card"));
    assert!(single.js.contains_key("leaf"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plan_prefers_typescript_sibling_and_omits_components_without_assets() {
    let dir = temp_dir();
    write_file(&dir.join("components/both.html"), "<div></div>");
    write_file(&dir.join("components/both.css"), ".both {}");
    write_file(
        &dir.join("components/both.ts"),
        "export const a: number = 1;",
    );
    write_file(&dir.join("components/both.js"), "export const a = 1;");
    write_file(&dir.join("components/plain.html"), "<p></p>");
    write_file(
        &dir.join("components/plain.js"),
        "export const plain = true;",
    );
    write_file(&dir.join("components/bare.html"), "<span></span>");
    let page_path = dir.join("page.html");
    write_file(
        &page_path,
        "<link rel=\"insular-import\" href=\"./components/both.html\">\n\
         <link rel=\"insular-import\" href=\"./components/plain.html\">\n\
         <link rel=\"insular-import\" href=\"./components/bare.html\">\n\
         <both></both><plain></plain><bare></bare>",
    );
    let template = insular_core::Template::parse_file(&page_path).unwrap();
    let plan = plan_template_assets(&template, &dir.join("components"));

    assert_eq!(plan.css.len(), 1);
    assert_eq!(plan.js.len(), 2);
    assert!(plan.css.contains_key("both"));
    assert!(!plan.css.contains_key("bare"));
    assert!(!plan.js.contains_key("bare"));
    match &plan.js["both"].sibling {
        SiblingJs::TypeScript(path) => assert_eq!(path, &dir.join("components/both.ts")),
        other => panic!("expected TypeScript sibling, got {other:?}"),
    }
    assert_eq!(plan.js["both"].logical_url, "/components/both.js");
    match &plan.js["plain"].sibling {
        SiblingJs::JavaScript(path) => assert_eq!(path, &dir.join("components/plain.js")),
        other => panic!("expected JavaScript sibling, got {other:?}"),
    }
    assert_eq!(plan.js["plain"].logical_url, "/components/plain.js");
    assert_eq!(
        component_css_url("about/team"),
        "/components/about/team.css"
    );
    assert_eq!(component_js_url("about/team"), "/components/about/team.js");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plan_excludes_components_used_as_islands() {
    let dir = temp_dir();
    write_file(&dir.join("components/counter.html"), "<button></button>");
    write_file(&dir.join("components/counter.css"), "button {}");
    write_file(&dir.join("components/counter.js"), "export default {};");
    let page_path = dir.join("page.html");
    write_file(
        &page_path,
        "<link rel=\"insular-import\" href=\"./components/counter.html\">\n\
         <counter></counter><counter :island=\"counter\"></counter>",
    );
    let template = insular_core::Template::parse_file(&page_path).unwrap();
    let plan = plan_template_assets(&template, &dir.join("components"));

    assert!(plan.css.is_empty());
    assert!(plan.js.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}
