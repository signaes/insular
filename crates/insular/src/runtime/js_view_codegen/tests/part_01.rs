use super::*;

#[test]
fn single_static_element() {
    let template = analyze_component("<p>hello</p>");
    let js = generate_view(&template).unwrap();

    assert!(js.contains("import {"));
    assert!(js.contains("h,"));
    assert!(js.contains("from \"@insular/runtime\""));
    assert!(js.contains("export default function view(model, send) {"));
    assert!(js.contains("return h(\"p\", {}, \"hello\")"));
}

#[test]
fn element_with_static_attributes() {
    let template = analyze_component("<a href=\"/about\" class=\"link\" disabled>About</a>");
    let js = generate_view(&template).unwrap();

    assert!(js.contains("href: \"/about\""));
    assert!(js.contains("class: \"link\""));
    assert!(js.contains("disabled: true"));
}

#[test]
fn nested_elements() {
    let template = analyze_component("<article><h1>Title</h1><p>Body</p></article>");
    let js = generate_view(&template).unwrap();

    assert!(js.contains("h(\"article\", {}, ["));
    assert!(js.contains("h(\"h1\", {}, \"Title\")"));
    assert!(js.contains("h(\"p\", {}, \"Body\")"));
}

#[test]
fn empty_template_errors() {
    let template = analyze_component("");
    let err = generate_view(&template).unwrap_err();

    assert_eq!(err, JsCodegenError::EmptyTemplate);
}

#[test]
fn multiple_roots_errors() {
    let template = analyze_component("<p>one</p><p>two</p>");
    let err = generate_view(&template).unwrap_err();

    assert_eq!(err, JsCodegenError::MultipleRoots);
}

#[test]
fn component_invocation_errors() {
    let dir = std::env::temp_dir().join("insular_codegen_component_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let icon_path = dir.join("icon.html");
    std::fs::write(&icon_path, "<span></span>").unwrap();

    let test_path = dir.join("test.html");
    std::fs::write(
        &test_path,
        "<link rel=\"insular-import\" href=\"./icon.html\"><p><icon></icon></p>",
    )
    .unwrap();

    let template = analyze(&std::fs::read_to_string(&test_path).unwrap(), &test_path).unwrap();

    let err = generate_view(&template).unwrap_err();

    assert_eq!(
        err,
        JsCodegenError::UnsupportedNode {
            what: "component invocation",
        }
    );
}

#[test]
fn js_string_literal_escapes_quotes() {
    assert_eq!(js_string_literal("a\"b"), "\"a\\\"b\"");
}

#[test]
fn text_interpolation() {
    let template = analyze_component("<p>Hello {{ user.name }}</p>");
    let js = generate_view(&template).unwrap();

    assert!(js.contains("concat(\"Hello \", get(model, \"user.name\"))"));
}

#[test]
fn attribute_interpolation() {
    let template = analyze_component("<a href=\"/u/{{ user.id }}\">Profile</a>");
    let js = generate_view(&template).unwrap();

    assert!(js.contains("href: concat(\"/u/\", get(model, \"user.id\"))"));
}

#[test]
fn single_expr_attribute() {
    let template = analyze_component("<button disabled=\"{{ active }}\">Go</button>");
    let js = generate_view(&template).unwrap();

    assert!(js.contains("disabled: attrValue(get(model, \"active\"))"));
}

#[test]
fn html_directive() {
    let template = analyze_component("<div :html=\"trusted\"></div>");
    let js = generate_view(&template).unwrap();

    assert!(js.contains("return h(\"div\", {}, raw(get(model, \"trusted\")))"));
}

#[test]
fn if_directive() {
    let template = analyze_component("<p :if=\"show\">visible</p>");
    let js = generate_view(&template).unwrap();

    assert!(js.contains("truthy(get(model, \"show\")) ? h(\"p\", {}, \"visible\") : null"));
}

#[test]
fn if_else_chain() {
    let template =
        analyze_component("<div><p :if=\"a\">A</p><p :else-if=\"b\">B</p><p :else>C</p></div>");
    let js = generate_view(&template).unwrap();

    assert!(js.contains("truthy(get(model, \"a\")) ? h(\"p\", {}, \"A\")"));
    assert!(js.contains(": truthy(get(model, \"b\")) ? h(\"p\", {}, \"B\")"));
    assert!(js.contains(": h(\"p\", {}, \"C\")"));
}

#[test]
fn each_directive() {
    let template = analyze_component("<ul><li :each=\"item in items\">{{ item }}</li></ul>");
    let js = generate_view(&template).unwrap();

    assert!(
        js.contains("toList(get(model, \"items\")).map((item, _i) => h(\"li\", {}, concat(item)))")
    );
}

#[test]
fn each_with_index() {
    let template =
        analyze_component("<ul><li :each=\"(item, i) in items\">{{ i }}: {{ item }}</li></ul>");
    let js = generate_view(&template).unwrap();

    assert!(js.contains(
        "toList(get(model, \"items\")).map((item, i) => h(\"li\", {}, concat(i, \": \", item)))"
    ));
}

#[test]
fn expression_operators() {
    let template = analyze_component("<p :if=\"a || b && !c\">ok</p>");
    let js = generate_view(&template).unwrap();

    assert!(
        js.contains(
            "truthy(or(get(model, \"a\"), and(get(model, \"b\"), not(get(model, \"c\")))))"
        )
    );
}
