//! Example Rust-embedded insular application.
//!
//! This binary compiles `.html` components into typed builders with the
//! `components!` macro and renders them directly from Rust.

use std::collections::BTreeMap;

use insular::Value;

insular::components!("components" as ui);

fn user(id: i64, name: &str) -> Value {
    let mut map = BTreeMap::new();
    map.insert("id".to_string(), Value::from(id));
    map.insert("name".to_string(), Value::from(name.to_string()));
    Value::from(map)
}

fn main() {
    let greeting = ui::Greeting::new().name("Insular").render();
    println!("{greeting}");

    let card = ui::Card::new()
        .prop("user", user(7, "Ada"))
        .child("Member #0")
        .slot("footer", ["Profile"])
        .render();
    println!("{card}");

    let page = ui::Page::new()
        .prop("title", Value::from("Home"))
        .prop("user", user(8, "Grace"))
        .render();
    println!("{page}");
}
