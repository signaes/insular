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
        scope_class: None,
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
        scope_class: None,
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
        scope_class: None,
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
