//! Integration tests for the `components!` macro and generated builders.

use insular::Value;

insular::components!("tests/fixtures/codegen" as ui);

#[test]
fn greeting_renders_with_prop() {
    let html = ui::Greeting::new().name("World").render();
    assert_eq!(html, "<h1>Hello, World!</h1>\n");
}

#[test]
fn greeting_renders_with_value_prop() {
    let html = ui::Greeting::new()
        .prop("name", Value::from("Insular"))
        .render();
    assert_eq!(html, "<h1>Hello, Insular!</h1>\n");
}
