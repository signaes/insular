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

fn content_site() -> std::path::PathBuf {
    let dir = make_temp();
    write_file(
        &dir,
        "content/guide.md",
        "---\ntitle: Guide\n---\n\n# {{ title }}\n",
    );
    write_file(&dir, "content/blog/post.mdx", "# Post {title}\n");
    write_file(&dir, "content/card.html", "<p>Not markdown</p>");
    dir
}

fn content_aliases(dir: &std::path::Path) -> Aliases {
    Aliases::new()
        .with_content_root(dir.join("content"))
        .with_precompiled(
            dir.join("content/guide.md"),
            "<article><h2>{{ title }}</h2></article>",
        )
        .with_precompiled(
            dir.join("content/blog/post.mdx"),
            "<article><h2>{{ title }}</h2></article>",
        )
}

#[test]
fn content_helper_resolves_from_any_page_depth_and_nested_paths() {
    let dir = content_site();
    let page = "<link rel=\"insular-import\" href=\"{{ content('guide.md') }}\" as=\"guide-card\">\
                <guide-card title=\"Hi\"></guide-card>\
                <link rel=\"insular-import\" href=\"{{ content('blog/post.mdx') }}\">\
                <post title=\"Nested\"></post>";

    let template = analyze_with_aliases(
        page,
        &dir.join("pages/deep/nested/page.html"),
        &content_aliases(&dir),
    )
    .unwrap();

    assert!(template.imports.contains_key("guide-card"));
    assert_eq!(
        template.imports["guide-card"].template.props,
        vec!["title".to_string()]
    );
    assert!(template.imports.contains_key("post"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn content_helper_resolves_an_alias_name_and_requires_markdown_targets() {
    let dir = content_site();
    let mut aliases = content_aliases(&dir);
    aliases.insert("my-guide", dir.join("content/guide.md"));
    let page = "<link rel=\"insular-import\" href=\"{{ content('my-guide') }}\"><my-guide title=\"Alias\"></my-guide>";

    let template = analyze_with_aliases(page, &dir.join("pages/page.html"), &aliases).unwrap();
    assert!(template.imports.contains_key("my-guide"));
    assert_eq!(
        template.imports["my-guide"].template.props,
        vec!["title".to_string()]
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn content_helper_reports_missing_and_unprecompiled_documents() {
    let dir = content_site();
    let missing = "<link rel=\"insular-import\" href=\"{{ content('missing.md') }}\">";
    let err = analyze_with_aliases(
        missing,
        &dir.join("pages/page.html"),
        &content_aliases(&dir),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("unknown content `missing.md`"),
        "{err}"
    );

    let plain = "<link rel=\"insular-import\" href=\"{{ content('guide.md') }}\">";
    let err = analyze_with_aliases(
        plain,
        &dir.join("pages/page.html"),
        &Aliases::new().with_content_root(dir.join("content")),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("unknown content `guide.md`"),
        "{err}"
    );

    let component_plain = "<link rel=\"insular-import\" href=\"{{ components('note.md') }}\">";
    write_file(&dir, "components/note.md", "# Note\n");
    let err = analyze_with_aliases(
        component_plain,
        &dir.join("pages/page.html"),
        &Aliases::new().with_components_root(dir.join("components")),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("unknown component `note.md`"),
        "{err}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn content_helper_rejects_bad_paths_extensions_and_missing_root() {
    let dir = content_site();
    let aliases = content_aliases(&dir);
    let path = dir.join("pages/page.html");
    let cases = [
        (
            "<link rel=\"insular-import\" href=\"{{ content('../guide.md') }}\">",
            "invalid content path",
        ),
        (
            "<link rel=\"insular-import\" href=\"{{ content('blog\\\\post.mdx') }}\">",
            "invalid content path",
        ),
        (
            "<link rel=\"insular-import\" href=\"{{ content('./guide.md') }}\">",
            "invalid content path",
        ),
        (
            "<link rel=\"insular-import\" href=\"{{ content('/guide.md') }}\">",
            "invalid content path",
        ),
        (
            "<link rel=\"insular-import\" href=\"{{ content('card.html') }}\">",
            "unsupported content import `card.html`",
        ),
        (
            "<link rel=\"insular-import\" href=\"{{ content('guide') }}\">",
            "unsupported content import `guide`",
        ),
    ];
    for (page, expected) in cases {
        let err = analyze_with_aliases(page, &path, &aliases).unwrap_err();
        assert!(err.to_string().contains(expected), "{page}: {err}");
    }

    let page = "<link rel=\"insular-import\" href=\"{{ content('guide.md') }}\">";
    let err = analyze_with_aliases(page, &path, &Aliases::new()).unwrap_err();
    assert!(err.to_string().contains("no content root"), "{err}");

    let bad_args = "<link rel=\"insular-import\" href=\"{{ content() }}\">";
    let err = analyze_with_aliases(bad_args, &path, &aliases).unwrap_err();
    assert!(err.to_string().contains("with one string literal"), "{err}");

    let malformed = "<link rel=\"insular-import\" href=\"{{ content( }}\">";
    let err = analyze_with_aliases(malformed, &path, &aliases).unwrap_err();
    assert!(err.to_string().contains("not a valid expression"), "{err}");

    let _ = std::fs::remove_dir_all(&dir);
}
