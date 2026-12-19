//! Integration test that compiles a macro expansion from the crate root
//! against a real fixture component and exercises the generated builder.

insular_macros::components!("tests/fixtures/entry" as ui);

#[test]
fn macro_expands_fixture_into_builder_with_setters() {
    let html = ui::Card::new().title("Hello").body("World").render();

    assert_eq!(
        html,
        "<article class=\"card\"><h2>Hello</h2><p>World</p></article>\n"
    );
}

#[test]
fn generated_builder_renders_without_props() {
    let html = ui::Card::default().render();

    assert_eq!(html, "<article class=\"card\"><h2></h2><p></p></article>\n");
}
