//! Tests for global alias resolution.

use super::*;

#[test]
fn global_alias_resolves_import() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article>{{ title }}</article>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"my-card\"><my-card title=\"Hi\"></my-card>",
    );

    let mut aliases = Aliases::new();
    aliases.insert("my-card".to_string(), dir.join("card.html"));

    let template = analyze_with_aliases(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
        &aliases,
    )
    .unwrap();

    assert!(template.imports.contains_key("my-card"));
    assert!(!template.imports.contains_key("card"));
    assert_eq!(
        template.imports["my-card"].template.props,
        vec!["title".to_string()]
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn global_alias_to_directory_component_resolves() {
    let dir = make_temp();
    write_file(&dir, "button/button.html", "<button>{{ label }}</button>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"shadcn-button\"><shadcn-button label=\"Go\"></shadcn-button>",
    );

    let mut aliases = Aliases::new();
    aliases.insert("shadcn-button".to_string(), dir.join("button"));

    let template = analyze_with_aliases(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
        &aliases,
    )
    .unwrap();

    assert!(template.imports.contains_key("shadcn-button"));
    assert_eq!(
        template.imports["shadcn-button"].template.props,
        vec!["label".to_string()]
    );

    let _ = std::fs::remove_dir_all(&dir);
}
