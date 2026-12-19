//! Tests for default and named slot rendering.

use std::collections::BTreeMap;

use crate::template::ast::AnalyzedSlots;
use crate::value;

use super::super::render;
use super::{make_temp, write_file};

#[test]
fn each_on_component_call_passes_locals_to_slots() {
    let page = r#"<link rel="insular-import" href="./card.html">
<card :each="(user, i) in users" user="{{ user }}">
  <p>Member #{{ i }} {{ user.name }}</p>
  <template slot="footer"><a href="/users/{{ user.id }}">Profile</a></template>
</card>"#;
    let card = r#"<article class="card">
  <div class="card__body"><slot></slot></div>
  <footer><slot name="footer"></slot></footer>
</article>"#;

    let dir = std::env::temp_dir().join(format!("insular-each-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let page_path = dir.join("page.html");
    let card_path = dir.join("card.html");
    std::fs::write(&page_path, page).unwrap();
    std::fs::write(&card_path, card).unwrap();

    let mut props = BTreeMap::new();
    props.insert(
        "users".to_string(),
        value![[{ "id" => 7, "name" => "Ada" }, { "id" => 8, "name" => "Grace" }]],
    );

    let template = crate::template::analyze::analyze(
        &std::fs::read_to_string(&page_path).unwrap(),
        &page_path,
    )
    .unwrap();
    let rendered = render(&template, &props, &AnalyzedSlots::default());
    eprintln!("RENDERED:\n{rendered}");
    assert!(
        rendered.contains("Member #0 Ada"),
        "missing first index/name: {rendered}"
    );
    assert!(
        rendered.contains("/users/7"),
        "missing first id link: {rendered}"
    );
    assert!(
        rendered.contains("Member #1 Grace"),
        "missing second index/name: {rendered}"
    );
    assert!(
        rendered.contains("/users/8"),
        "missing second id link: {rendered}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn default_slot_receives_caller_children() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article><slot></slot></article>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./card.html\"><card>Hello</card>",
    );

    let template = crate::template::analyze::analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert_eq!(
        output,
        "<article data-insular-component=\"card\">Hello</article>"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn named_slot_receives_template_fill() {
    let dir = make_temp();
    write_file(
        &dir,
        "card.html",
        "<article><slot></slot><footer><slot name=\"footer\"></slot></footer></article>",
    );
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./card.html\"><card><template slot=\"footer\">Bye</template>Hello</card>",
    );

    let template = crate::template::analyze::analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert_eq!(
        output,
        "<article data-insular-component=\"card\">Hello<footer>Bye</footer></article>"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn slot_name_expression_selects_named_slot() {
    let dir = make_temp();
    write_file(
        &dir,
        "card.html",
        r#"<article><slot name="footer"></slot><slot name="{{ which }}"></slot></article>"#,
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card.html"><card which="footer"><template slot="footer">Bye</template></card>"#,
    );

    let template = crate::template::analyze::analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();
    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert_eq!(
        output,
        "<article data-insular-component=\"card\">ByeBye</article>"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn slot_fallback_renders_when_empty() {
    let dir = make_temp();
    write_file(
        &dir,
        "card.html",
        "<article><slot>Fallback</slot></article>",
    );
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./card.html\"><card></card>",
    );

    let template = crate::template::analyze::analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert_eq!(
        output,
        "<article data-insular-component=\"card\">Fallback</article>"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
