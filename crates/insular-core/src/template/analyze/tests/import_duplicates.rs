//! Tests for duplicate import detection and per-file scoping.

use super::*;

#[test]
fn duplicate_alias_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<span></span>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./card.html\" as=\"my-card\"><link rel=\"insular-import\" href=\"./card.html\" as=\"my-card\">",
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();

    let text = err.to_string();
    assert!(text.contains("duplicate import for tag `my-card`"));
    assert!(text.contains("first imported at"));
    assert!(text.contains("page.html"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn as_default_tag_collision_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<span></span>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./card.html\"><link rel=\"insular-import\" href=\"./card.html\" as=\"card\">",
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();

    let text = err.to_string();
    assert!(text.contains("duplicate import for tag `card`"));
    assert!(text.contains("first imported at"));
    assert!(text.contains("page.html"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nested_components_with_same_stem_collide_without_as() {
    let dir = make_temp();
    write_file(&dir, "about/team.html", "<span>About</span>");
    write_file(&dir, "home/team.html", "<span>Home</span>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./about/team.html\"><link rel=\"insular-import\" href=\"./home/team.html\"><team></team>",
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();

    let text = err.to_string();
    assert!(text.contains("duplicate import for tag `team`"));
    assert!(text.contains("first imported at"));
    assert!(text.contains("page.html"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nested_components_with_same_stem_resolve_with_as() {
    let dir = make_temp();
    write_file(&dir, "about/team.html", "<span>About</span>");
    write_file(&dir, "home/team.html", "<span>Home</span>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./about/team.html\" as=\"about-team\"><link rel=\"insular-import\" href=\"./home/team.html\" as=\"home-team\"><about-team></about-team><home-team></home-team>",
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    assert!(template.imports.contains_key("about-team"));
    assert!(template.imports.contains_key("home-team"));
    assert!(!template.imports.contains_key("team"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn duplicate_import_across_files_is_allowed() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<span></span>");
    write_file(
        &dir,
        "page1.html",
        "<link rel=\"insular-import\" href=\"./card.html\"><card></card>",
    );
    write_file(
        &dir,
        "page2.html",
        "<link rel=\"insular-import\" href=\"./card.html\"><card></card>",
    );

    let t1 = analyze(
        &std::fs::read_to_string(dir.join("page1.html")).unwrap(),
        &dir.join("page1.html"),
    )
    .unwrap();
    let t2 = analyze(
        &std::fs::read_to_string(dir.join("page2.html")).unwrap(),
        &dir.join("page2.html"),
    )
    .unwrap();

    assert!(t1.imports.contains_key("card"));
    assert!(t2.imports.contains_key("card"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn duplicate_import_between_page_and_layout_is_allowed() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<span></span>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./card.html\"><card></card>",
    );
    write_file(
        &dir,
        "layout.html",
        "<link rel=\"insular-import\" href=\"./card.html\"><card></card><slot></slot>",
    );

    let page = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();
    let layout = analyze(
        &std::fs::read_to_string(dir.join("layout.html")).unwrap(),
        &dir.join("layout.html"),
    )
    .unwrap();

    assert!(page.imports.contains_key("card"));
    assert!(layout.imports.contains_key("card"));
    let _ = std::fs::remove_dir_all(&dir);
}
