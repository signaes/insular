//! Tests for the `{{ components('...') }}` import path helper.

use super::*;

fn helper_site() -> std::path::PathBuf {
    let dir = make_temp();
    write_file(
        &dir,
        "components/card/card.html",
        "<article>{{ title }}</article>",
    );
    write_file(&dir, "components/badge.html", "<span>{{ label }}</span>");
    write_file(
        &dir,
        "components/wrapper/wrapper.html",
        "<link rel=\"insular-import\" href=\"{{ components('badge.html') }}\"><div><badge label=\"{{ label }}\"></badge></div>",
    );
    dir
}

fn site_aliases(dir: &std::path::Path) -> Aliases {
    Aliases::new().with_components_root(dir.join("components"))
}

#[test]
fn components_helper_resolves_from_any_page_depth() {
    let dir = helper_site();
    let page = "<link rel=\"insular-import\" href=\"{{ components('card/card.html') }}\"><card title=\"Hi\"></card>";

    let template = analyze_with_aliases(
        page,
        &dir.join("content/deep/nested/post.md"),
        &site_aliases(&dir),
    )
    .unwrap();

    assert!(template.imports.contains_key("card"));
    assert_eq!(
        template.imports["card"].template.props,
        vec!["title".to_string()]
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn components_helper_resolves_an_alias_name() {
    let dir = helper_site();
    let mut aliases = site_aliases(&dir);
    aliases.insert("my-badge", dir.join("components/badge.html"));
    let page = "<link rel=\"insular-import\" href=\"{{ components('my-badge') }}\"><my-badge label=\"Go\"></my-badge>";

    let template = analyze_with_aliases(page, &dir.join("pages/page.html"), &aliases).unwrap();

    assert!(template.imports.contains_key("my-badge"));
    assert_eq!(
        template.imports["my-badge"].template.props,
        vec!["label".to_string()]
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn components_helper_works_inside_a_component_template() {
    let dir = helper_site();
    let page = "<link rel=\"insular-import\" href=\"{{ components('wrapper/wrapper.html') }}\"><wrapper label=\"Hi\"></wrapper>";

    let template =
        analyze_with_aliases(page, &dir.join("pages/page.html"), &site_aliases(&dir)).unwrap();

    let wrapper = &template.imports["wrapper"];
    assert!(wrapper.template.imports.contains_key("badge"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn components_helper_reports_a_missing_component() {
    let dir = helper_site();
    let page = "<link rel=\"insular-import\" href=\"{{ components('card/missing.html') }}\">";

    let err =
        analyze_with_aliases(page, &dir.join("pages/page.html"), &site_aliases(&dir)).unwrap_err();

    assert!(
        err.to_string()
            .contains("unknown component `card/missing.html`"),
        "{err}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn components_helper_rejects_a_path_outside_the_components_root() {
    let dir = helper_site();
    let page = "<link rel=\"insular-import\" href=\"{{ components('../card/card.html') }}\">";

    let err =
        analyze_with_aliases(page, &dir.join("pages/page.html"), &site_aliases(&dir)).unwrap_err();

    assert!(err.to_string().contains("invalid component path"), "{err}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn components_helper_rejects_a_backslash_path() {
    let dir = helper_site();
    let page = "<link rel=\"insular-import\" href=\"{{ components('card\\\\card.html') }}\">";

    let err =
        analyze_with_aliases(page, &dir.join("pages/page.html"), &site_aliases(&dir)).unwrap_err();

    assert!(err.to_string().contains("invalid component path"), "{err}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn components_helper_needs_one_string_literal_argument() {
    let dir = helper_site();
    let page = "<link rel=\"insular-import\" href=\"{{ components() }}\">";

    let err =
        analyze_with_aliases(page, &dir.join("pages/page.html"), &site_aliases(&dir)).unwrap_err();

    assert!(err.to_string().contains("with one string literal"), "{err}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn components_helper_rejects_a_malformed_expression() {
    let dir = helper_site();
    let page = "<link rel=\"insular-import\" href=\"{{ components( }}\">";

    let err =
        analyze_with_aliases(page, &dir.join("pages/page.html"), &site_aliases(&dir)).unwrap_err();

    assert!(err.to_string().contains("not a valid expression"), "{err}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn components_helper_rejects_another_expression() {
    let dir = helper_site();
    let page = "<link rel=\"insular-import\" href=\"{{ static('card.css') }}\">";

    let err =
        analyze_with_aliases(page, &dir.join("pages/page.html"), &site_aliases(&dir)).unwrap_err();

    assert!(
        err.to_string().contains("must be `components('path')`"),
        "{err}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn components_helper_needs_a_components_root() {
    let dir = helper_site();
    let page = "<link rel=\"insular-import\" href=\"{{ components('card/card.html') }}\">";

    let err =
        analyze_with_aliases(page, &dir.join("pages/page.html"), &Aliases::new()).unwrap_err();

    assert!(err.to_string().contains("no components root"), "{err}");

    let _ = std::fs::remove_dir_all(&dir);
}
