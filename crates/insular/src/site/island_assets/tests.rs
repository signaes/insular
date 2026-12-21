use super::*;
use std::path::Path;

#[test]
fn collect_island_names_finds_attributes() {
    let html = r#"<div data-insular-island="cart"><span data-insular-island="user"></span></div>"#;
    let names = collect_island_names(html);

    assert_eq!(names.len(), 2);
    assert!(names.contains("cart"));
    assert!(names.contains("user"));
}

#[test]
fn inject_island_assets_uses_base_path() {
    let mut names = BTreeSet::new();
    names.insert("cart".to_string());

    let mut with_css = BTreeSet::new();
    with_css.insert("cart".to_string());

    let mut with_js = BTreeSet::new();
    with_js.insert("cart".to_string());

    let output = inject_island_assets(
        "<!DOCTYPE html><html><head></head><body></body></html>",
        &names,
        &with_css,
        &with_js,
        "/__gallery_islands/",
    );

    assert!(output.contains(r#"href="/__gallery_islands/cart.css""#));
    assert!(output.contains(r#"src="/__gallery_islands/cart.js""#));
    assert!(output.contains(r#""@insular/runtime": "/__gallery_islands/runtime.js""#));
    assert!(output.contains(r#"mountAll(document, document, "/__gallery_islands/")"#));
}

#[test]
fn island_name_for_uses_file_stem() {
    assert_eq!(
        island_name_for(Path::new("components/cart/cart.html")),
        Some("cart".to_string())
    );
    assert_eq!(
        island_name_for(Path::new("button.html")),
        Some("button".to_string())
    );
}

#[test]
fn collect_island_names_from_nodes_finds_attributes() {
    let nodes = vec![mrk::Node::Element(mrk::Element {
        name: std::borrow::Cow::Borrowed("div").into(),
        attributes: vec![
            mrk::Attribute::new(std::borrow::Cow::Borrowed("data-insular-island")).value("cart"),
        ],
        children: vec![mrk::Node::Element(mrk::Element {
            name: std::borrow::Cow::Borrowed("span").into(),
            attributes: vec![
                mrk::Attribute::new(std::borrow::Cow::Borrowed("data-insular-island"))
                    .value("user"),
            ],
            children: vec![],
        })],
    })];

    let names = collect_island_names_from_nodes(&nodes);
    assert_eq!(names.len(), 2);
    assert!(names.contains("cart"));
    assert!(names.contains("user"));
}

#[test]
fn collect_island_defs_walks_nested_components_and_slots() {
    let dir = std::env::temp_dir().join(format!("insular-island-defs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("counter.html"), "<span></span>").unwrap();
    std::fs::write(dir.join("badge.html"), "<span>badge</span>").unwrap();
    std::fs::write(
        dir.join("cart.html"),
        "<link rel=\"insular-import\" href=\"./counter.html\"><div><counter :island=\"inner\"></counter><slot></slot><slot name=\"body\"></slot></div>",
    )
    .unwrap();
    let source = "<link rel=\"insular-import\" href=\"./cart.html\"><link rel=\"insular-import\" href=\"./counter.html\"><link rel=\"insular-import\" href=\"./badge.html\"><div><cart :island=\"cart\"><span><counter :island=\"slot_island\"></counter></span><template slot=\"body\"><counter :island=\"named_island\"></counter></template></cart><badge></badge><p>text</p></div>";
    let path = dir.join("page.html");
    std::fs::write(&path, source).unwrap();
    let template = insular_core::template::analyze::analyze(source, &path).unwrap();
    let defs = collect_island_defs(&template);
    for name in ["cart", "inner", "slot_island", "named_island"] {
        assert!(defs.contains_key(name), "missing island def {name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn island_sibling_assets_warns_when_both_ts_and_js_exist() {
    let dir = std::env::temp_dir().join(format!("insular-island-siblings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let html = dir.join("counter.html");
    std::fs::write(&html, "<span></span>").unwrap();
    std::fs::write(dir.join("counter.ts"), "export const x: number = 1;").unwrap();
    std::fs::write(dir.join("counter.js"), "export const x = 1;").unwrap();

    let (_, js) = island_sibling_assets(&html);
    assert!(js.is_some_and(|asset| asset.is_typescript()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn collect_island_names_handles_unclosed_attributes() {
    let names = collect_island_names(r#"<div data-insular-island="unclosed"#);
    assert!(names.is_empty());
}

#[test]
fn collect_island_names_from_nodes_ignores_boolean_attributes() {
    let nodes = vec![mrk::Node::Element(mrk::Element {
        name: std::borrow::Cow::Borrowed("div").into(),
        attributes: vec![mrk::Attribute::new(std::borrow::Cow::Borrowed(
            "data-insular-island",
        ))],
        children: vec![],
    })];
    assert!(collect_island_names_from_nodes(&nodes).is_empty());
}

#[test]
fn inject_island_assets_prepends_without_head_and_appends_without_body() {
    let names = BTreeSet::from(["cart".to_string()]);
    let output = inject_island_assets(
        "<div>hi</div>",
        &names,
        &BTreeSet::new(),
        &BTreeSet::new(),
        "/islands/",
    );
    assert!(output.starts_with("<script type=\"importmap\">"));
    assert!(output.ends_with("</script>\n"));
    assert!(output.contains("mountAll(document, document, \"/islands/\")"));
}
