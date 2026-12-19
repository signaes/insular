use super::*;

#[test]
fn each_local_in_attribute_and_text() {
    let template = analyze_component(
        "<ul><li :each=\"item in items\" class=\"{{ item.type }}\">{{ item.name }}</li></ul>",
    );
    let js = generate_view(&template).unwrap();

    assert!(js.contains("toList(get(model, \"items\")).map((item, _i) => h(\"li\", { class: attrValue(get(item, \"type\")) }, concat(get(item, \"name\"))))"));
}

#[test]
fn nested_each_shadows_outer_binding() {
    let template = analyze_component(
        "<ul><li :each=\"item in items\"><span :each=\"sub in item.subs\">{{ sub }}</span></li></ul>",
    );
    let js = generate_view(&template).unwrap();

    assert!(js.contains("toList(get(model, \"items\")).map((item, _i) => h(\"li\", {}, toList(get(item, \"subs\")).map((sub, _i) => h(\"span\", {}, concat(sub)))))"));
}

#[test]
fn if_each_combined() {
    let template =
        analyze_component("<ul><li :if=\"show\" :each=\"item in items\">{{ item }}</li></ul>");
    let js = generate_view(&template).unwrap();
    eprintln!("{js}");

    assert!(js.contains(
        "toList(get(model, \"items\")).map((item, _i) => truthy(get(model, \"show\")) ? h(\"li\", {}, concat(item)) : null)"
    ));
}

#[test]
fn attribute_boolean_expr() {
    let template = analyze_component("<button disabled=\"{{ count > 0 }}\">Go</button>");
    let js = generate_view(&template).unwrap();

    assert!(js.contains("disabled: attrValue(greater(get(model, \"count\"), 0))"));
}

#[test]
fn if_else_chain_no_double_wrap() {
    let template =
        analyze_component("<div><p :if=\"a\">A</p><p :else-if=\"b\">B</p><p :else>C</p></div>");
    let js = generate_view(&template).unwrap();

    assert!(js.contains("truthy(get(model, \"a\")) ? h(\"p\", {}, \"A\")"));
    assert!(!js.contains("truthy(get(model, \"a\")) ? truthy(get(model, \"a\"))"));
}

#[test]
fn salt_binding_renders_as_data_attribute() {
    let template = analyze_component(r#"<button @click="toggle('.menu','open')">Open</button>"#);
    let js = generate_view(&template).unwrap();

    assert!(js.contains("data-insular-salt-click"));
    assert!(js.contains("toggle"));
    assert!(js.contains(".menu"));
    assert!(js.contains("open"));
}

#[test]
fn generated_directive_demo_fixture_matches_checked_in_view() {
    let html_path = Path::new("../../js/runtime/tests/fixtures/directive-demo.html");
    let view_path = Path::new("../../js/runtime/tests/fixtures/directive-demo-view.js");

    let source = std::fs::read_to_string(html_path).expect("read fixture html");
    let expected = std::fs::read_to_string(view_path).expect("read fixture view");

    let template = analyze(&source, html_path).expect("analyze fixture html");
    let generated = generate_view(&template).expect("generate view");

    assert_eq!(generated, expected);
}

#[test]
fn generated_static_shell_fixture_matches_checked_in_view() {
    let html_path = Path::new("../../js/runtime/tests/fixtures/static-shell.html");
    let view_path = Path::new("../../js/runtime/tests/fixtures/static-shell-view.js");

    let source = std::fs::read_to_string(html_path).expect("read fixture html");
    let expected = std::fs::read_to_string(view_path).expect("read fixture view");

    let template = analyze(&source, html_path).expect("analyze fixture html");
    let generated = generate_view(&template).expect("generate view");

    assert_eq!(generated, expected);
}
