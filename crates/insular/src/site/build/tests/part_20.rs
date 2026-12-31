use super::*;

fn write_component_site(dir: &Path) {
    write_file(
        dir,
        "components/card/card.html",
        "<article class=\"card\"><h2>{{ title }}</h2><slot></slot><footer><slot name=\"footer\"></slot></footer></article>",
    );
    write_file(dir, "components/card/card.css", ".card { color: red; }");
    write_file(dir, "components/card/card.js", "export const card = true;");
    write_file(
        dir,
        "components/counter/counter.html",
        "<button class=\"counter\"><slot></slot>{{ count }}</button>",
    );
    write_file(
        dir,
        "components/counter/counter.css",
        ".counter { color: blue; }",
    );
    write_file(
        dir,
        "components/counter/counter.js",
        "export default { init: () => [{}, { tag: 'none' }], update: (msg, model) => [model, { tag: 'none' }], view: () => null };",
    );
    write_file(
        dir,
        "components/badge.html",
        "<span class=\"badge\">{{ label }}</span>",
    );
    write_file(
        dir,
        "layouts/base.html",
        "<!DOCTYPE html><html><head><title>{{ title }}</title></head><body><main><slot></slot></main></body></html>",
    );
}

#[test]
fn markdown_and_html_pages_invoke_a_named_slots_only_component_across_lines() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/tabs.html",
        "<div class=\"tabs\"><slot name=\"lisan\"></slot><slot name=\"lane\"></slot></div>",
    );
    write_file(
        &dir,
        "layouts/base.html",
        "<!DOCTYPE html><html><head><title>{{ title }}</title></head><body><main><slot></slot></main></body></html>",
    );
    let invocation = "<tabs>\n  <!-- tabs -->\n  <template slot=\"lisan\">\n  <p>Lisan</p>\n  </template>\n  <template slot=\"lane\">\n  <p>Lane</p>\n  </template>\n</tabs>\n";
    write_file(
        &dir,
        "content/post.md",
        &format!(
            "---\ntitle: Tabs\nlayout: base\n---\n\n<link rel=\"insular-import\" href=\"{{{{ components('tabs.html') }}}}\">\n\n{invocation}"
        ),
    );
    write_file(
        &dir,
        "pages/tabs.html",
        &format!(
            "---\ntitle: Tabs\n---\n<link rel=\"insular-import\" href=\"../components/tabs.html\">\n{invocation}"
        ),
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    let report = site.build(&BuildOptions::default()).unwrap();
    let markdown_html = std::fs::read_to_string(report.out.join("post/index.html")).unwrap();
    assert!(markdown_html.contains("<p>Lisan</p>"), "{markdown_html}");
    assert!(markdown_html.contains("<p>Lane</p>"), "{markdown_html}");
    let page_html = std::fs::read_to_string(report.out.join("tabs/index.html")).unwrap();
    assert!(page_html.contains("<p>Lisan</p>"), "{page_html}");
    assert!(page_html.contains("<p>Lane</p>"), "{page_html}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_page_expands_components_props_children_island_and_assets() {
    let dir = make_temp();
    write_component_site(&dir);
    write_file(
        &dir,
        "content/post.md",
        "---\ntitle: Hello\ncount: 3\nlayout: base\n---\n\n# Post\n\n\
         <link rel=\"insular-import\" href=\"../components/card/card.html\">\n\
         <link rel=\"insular-import\" href=\"../components/counter/counter.html\">\n\n\
         <card title=\"{{ title }}\" class=\"extra\">\n\
           <p>Child text</p>\n\
           <template slot=\"footer\"><span>Footer</span></template>\n\
         </card>\n\n\
         <counter :island=\"counter\" count=\"{{ count }}\">\n\
         </counter>\n",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("post/index.html")).unwrap();

    assert!(html.contains("<title>Hello</title>"), "{html}");
    assert!(html.contains("<h2>Hello</h2>"), "{html}");
    assert!(html.contains("Child text"), "{html}");
    assert!(html.contains("<span>Footer</span>"), "{html}");
    assert!(html.contains(r#"data-insular-component="card""#), "{html}");
    assert!(html.contains(r#"data-insular-island="counter""#), "{html}");
    assert!(
        html.contains(r#"data-insular-props="{&quot;count&quot;:3}""#),
        "{html}"
    );

    assert_eq!(report.islands, 1);
    assert!(report.out.join("islands/counter.view.js").exists());
    assert!(report.out.join("islands/counter.css").exists());
    assert!(report.out.join("islands/counter.js").exists());

    let card_css = hashed_asset_url(&report.out, "/components/card/card.css").unwrap();
    let card_js = hashed_asset_url(&report.out, "/components/card/card.js").unwrap();
    assert!(report.out.join(card_css.trim_start_matches('/')).exists());
    assert!(report.out.join(card_js.trim_start_matches('/')).exists());
    assert!(html.contains(&card_css), "{html}");
    assert!(html.contains(&card_js), "{html}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_page_content_prop_is_expanded_and_named_slot_fills_layout() {
    let dir = make_temp();
    write_component_site(&dir);
    write_file(
        &dir,
        "layouts/base.html",
        "<main><div :html=\"page.content\"></div><aside><slot name=\"aside\"></slot></aside></main>",
    );
    write_file(
        &dir,
        "content/post.md",
        "---\nlayout: base\n---\n\n\
         <link rel=\"insular-import\" href=\"../components/badge.html\">\n\n\
         <badge label=\"Body\"></badge>\n\n\
         <template slot=\"aside\">\n\
         <badge label=\"Side\"></badge>\n\
         </template>\n",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("post/index.html")).unwrap();

    assert!(html.contains(">Body</span>"), "{html}");
    assert!(html.contains(">Side</span>"), "{html}");
    assert!(!html.contains("<badge"), "{html}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_page_salt_binding_emits_bundle() {
    let dir = make_temp();
    write_file(
        &dir,
        "content/post.md",
        "# Post\n\n<div @click=\"toggle('.menu', 'open')\">\nMenu\n</div>\n",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("post/index.html")).unwrap();

    assert!(html.contains("data-insular-salt-click"), "{html}");
    assert!(html.contains("salt-"), "{html}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_page_orphan_named_slot_is_reported() {
    let dir = make_temp();
    write_file(
        &dir,
        "content/post.md",
        "---\nlayout: null\n---\n\n<template slot=\"aside\">\n<p>Side</p>\n</template>\n",
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("no layout is selected")),
        "{diagnostics:?}"
    );

    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(err.to_string().contains("no layout is selected"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_check_reports_component_diagnostics_with_markdown_line() {
    let dir = make_temp();
    write_component_site(&dir);

    write_file(
        &dir,
        "content/post.md",
        "---\ntitle: T\n---\n\nIntro\n\n\
         <link rel=\"insular-import\" href=\"../components/missing.html\">\n",
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let unknown = diagnostics
        .iter()
        .find(|d| d.message.contains("unknown component"))
        .expect("unknown component diagnostic");
    assert_eq!(unknown.path, PathBuf::from("content/post.md"));
    assert_eq!(unknown.line, 7, "{diagnostics:?}");

    write_file(
        &dir,
        "content/post.md",
        "---\ntitle: T\n---\n\n\
         <link rel=\"insular-import\" href=\"../components/card/card.html\">\n\n\
         <card title=\"a\" title=\"b\">\n</card>\n",
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let duplicate = diagnostics
        .iter()
        .find(|d| d.message.contains("set more than once"))
        .expect("duplicate prop diagnostic");
    assert_eq!(duplicate.path, PathBuf::from("content/post.md"));
    assert_eq!(duplicate.line, 7, "{diagnostics:?}");

    write_file(
        &dir,
        "content/post.md",
        "---\ntitle: T\n---\n\n\
         <link rel=\"insular-import\" href=\"../components/card/card.html\">\n\n\
         <card title=\"{{ missing }}\">\n</card>\n",
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let missing = diagnostics
        .iter()
        .find(|d| d.message.contains("missing prop `missing`"))
        .expect("missing prop diagnostic");
    assert_eq!(missing.path, PathBuf::from("content/post.md"));
    assert_eq!(missing.line, 7, "{diagnostics:?}");

    write_file(
        &dir,
        "content/post.md",
        "---\ntitle: T\n---\n\n<div>\n</span>\n",
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let malformed = diagnostics
        .iter()
        .find(|d| d.message.contains("markdown HTML error"))
        .expect("malformed markdown HTML diagnostic");
    assert_eq!(malformed.path, PathBuf::from("content/post.md"));
    assert_eq!(malformed.line, 6, "{diagnostics:?}");

    write_file(
        &dir,
        "content/post.md",
        "---\ntitle: T\n---\n\n\
         <link rel=\"insular-import\" href=\"../components/card/card.html\">\n\n\
         <card css=\"{{ components('missing.css') }}\">\n</card>\n",
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics.iter().any(|d| d
            .message
            .contains("missing asset `components('missing.css')`")),
        "{diagnostics:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_build_reports_component_errors_with_markdown_line() {
    let dir = make_temp();
    write_component_site(&dir);
    write_file(
        &dir,
        "content/post.md",
        "---\ntitle: T\n---\n\n\
         <link rel=\"insular-import\" href=\"../components/card/card.html\">\n\n\
         <card title=\"a\" title=\"b\">\n</card>\n",
    );

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    let text = err.to_string();
    assert!(text.contains("content/post.md:7:"), "{text}");
    assert!(text.contains("set more than once"), "{text}");
    assert!(!dir.join("dist").exists());

    write_file(
        &dir,
        "content/post.md",
        "---\ntitle: T\n---\n\n\
         <link rel=\"insular-import\" href=\"../components/card/card.html\">\n\n\
         <card title=\"{{ missing }}\">\n</card>\n",
    );
    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    let text = err.to_string();
    assert!(text.contains("content/post.md:7:"), "{text}");
    assert!(text.contains("missing prop `missing`"), "{text}");

    write_file(&dir, "insular.json", r#"{"prop_check":"lenient"}"#);
    let site = Site::load(&dir).unwrap();
    site.build(&BuildOptions::default()).unwrap();

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn emits_islands_declared_behind_false_template_conditions() {
    let dir = make_temp();
    write_component_site(&dir);
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/counter/counter.html\">\n\
         <div :if=\"false\"><counter :island=\"counter\" count=\"1\"></counter></div>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    assert_eq!(report.islands, 1);
    assert!(report.out.join("islands/counter.view.js").exists());
    assert!(report.out.join("islands/counter.js").exists());
    let html = std::fs::read_to_string(report.out.join("islands/counter.js")).unwrap();
    assert!(!html.is_empty());
    let page = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(!page.contains("data-insular-island"), "{page}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn emits_islands_declared_behind_dynamic_state_and_empty_each() {
    let cases: [(&str, &str, &str); 2] = [
        (
            "false-prop",
            "<link rel=\"insular-import\" href=\"../components/counter/counter.html\">\n\
             <div :if=\"show\"><counter :island=\"counter\" count=\"1\"></counter></div>",
            r#"{"show":false}"#,
        ),
        (
            "empty-each",
            "<link rel=\"insular-import\" href=\"../components/counter/counter.html\">\n\
             <div :each=\"item in items\"><counter :island=\"counter\" count=\"{{ item }}\"></counter></div>",
            r#"{"items":[]}"#,
        ),
    ];

    for (name, page_source, sidecar) in cases {
        let dir = make_temp();
        write_component_site(&dir);
        write_file(&dir, "pages/index.html", page_source);
        write_file(&dir, "pages/index.json", sidecar);

        let site = Site::load(&dir).unwrap();
        assert!(site.check().is_empty(), "{name}: {:?}", site.check());
        let report = site.build(&BuildOptions::default()).unwrap();

        assert_eq!(report.islands, 1, "{name}");
        assert!(
            report.out.join("islands/counter.view.js").exists(),
            "{name}: missing view module"
        );
        assert!(
            report.out.join("islands/counter.js").exists(),
            "{name}: missing island module"
        );
        let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
        assert!(
            !html.contains("data-insular-island"),
            "{name}: island should not render at build time: {html}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn emits_islands_declared_in_nested_component_templates() {
    let dir = make_temp();
    write_component_site(&dir);
    write_file(
        &dir,
        "components/wrapper/wrapper.html",
        "<link rel=\"insular-import\" href=\"../counter/counter.html\">\n\
         <section :if=\"false\"><counter :island=\"counter\" count=\"2\"></counter></section>",
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/wrapper/wrapper.html\">\n\
         <wrapper></wrapper>",
    );

    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();

    assert_eq!(report.islands, 1);
    assert!(report.out.join("islands/counter.view.js").exists());
    assert!(report.out.join("islands/counter.js").exists());
    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(!html.contains("data-insular-island"), "{html}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn emits_islands_declared_in_layouts_and_markdown_content() {
    let dir = make_temp();
    write_component_site(&dir);
    write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
    write_file(
        &dir,
        "layouts/base.html",
        "<link rel=\"insular-import\" href=\"../components/counter/counter.html\">\n\
         <!DOCTYPE html><html><body><main>\n\
         <div :if=\"false\"><counter :island=\"counter\" count=\"2\"></counter></div>\n\
         <slot></slot></main></body></html>",
    );
    write_file(&dir, "pages/index.html", "<p>Home</p>");
    write_file(
        &dir,
        "content/post.md",
        "---\nshow: false\n---\n\n\
         <link rel=\"insular-import\" href=\"../components/counter/counter.html\">\n\
         <div :if=\"show\"><counter :island=\"counter\" count=\"3\"></counter></div>\n",
    );

    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();

    assert_eq!(report.pages, 2);
    assert_eq!(report.islands, 1);
    assert!(report.out.join("islands/counter.view.js").exists());
    assert!(report.out.join("islands/counter.js").exists());
    for relative in ["index.html", "post/index.html"] {
        let html = std::fs::read_to_string(report.out.join(relative)).unwrap();
        assert!(!html.contains("data-insular-island"), "{relative}: {html}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn emits_declared_tsx_fragment_island_behind_false_condition() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/fragments.tsx",
        r##"type Props = { label: string };
const render = ({ props }: { props: Props }) => (
  <>
    <p>{props.label}</p>
    <span>{props.label}</span>
  </>
);
export const Fragments = defineComponent({ name: "fragments", transitions: {}, render });
"##,
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/fragments.tsx\">\n\
         <div :if=\"false\"><fragments :island=\"fragments\" label=\"Hi\"></fragments></div>",
    );

    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();

    assert_eq!(report.islands, 1);
    assert!(!report.out.join("islands/fragments.view.js").exists());
    assert!(report.out.join("tsx/fragments.js").is_file());
    let island = std::fs::read_to_string(report.out.join("islands/fragments.js")).unwrap();
    assert!(island.contains("h(h.fragment, null"), "{island}");
    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(!html.contains("insular-island"), "{html}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_reports_distinct_declared_and_rendered_island_count() {
    let dir = make_temp();
    write_component_site(&dir);
    write_file(&dir, "components/panel.html", "<aside>{{ label }}</aside>");
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/counter/counter.html\">\n\
         <div :if=\"false\"><counter :island=\"counter\" count=\"1\"></counter></div>",
    );
    write_file(
        &dir,
        "pages/about.html",
        "<link rel=\"insular-import\" href=\"../components/counter/counter.html\">\n\
         <counter :island=\"counter\" count=\"2\"></counter>",
    );
    write_file(
        &dir,
        "pages/panel.html",
        "<link rel=\"insular-import\" href=\"../components/panel.html\">\n\
         <div :if=\"false\"><panel :island=\"panel\" label=\"P\"></panel></div>",
    );

    let site = Site::load(&dir).unwrap();
    let dry_run = BuildOptions {
        dry_run: true,
        ..BuildOptions::default()
    };
    let report = site.build(&dry_run).unwrap();
    assert_eq!(report.islands, 2);
    assert!(!dir.join("dist").exists());

    let report = site.build(&BuildOptions::default()).unwrap();
    assert_eq!(report.islands, 2);
    assert!(report.out.join("islands/counter.view.js").exists());
    assert!(report.out.join("islands/counter.js").exists());
    assert!(report.out.join("islands/panel.view.js").exists());
    assert!(!report.out.join("islands/panel.js").exists());
    let about = std::fs::read_to_string(report.out.join("about/index.html")).unwrap();
    assert!(about.contains("data-insular-island=\"counter\""), "{about}");
    for relative in ["index.html", "panel/index.html"] {
        let html = std::fs::read_to_string(report.out.join(relative)).unwrap();
        assert!(!html.contains("data-insular-island"), "{relative}: {html}");
        assert!(!html.contains("/islands/counter"), "{relative}: {html}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_and_html_pages_sharing_component_assets_emit_them_once() {
    let dir = make_temp();
    write_component_site(&dir);
    write_file(
        &dir,
        "content/one.md",
        "---\ntitle: One\n---\n\n\
         <link rel=\"insular-import\" href=\"../components/card/card.html\">\n\
         <link rel=\"insular-import\" href=\"../components/counter/counter.html\">\n\n\
         <card title=\"One\">\n\
           <p>First</p>\n\
         </card>\n\n\
         <counter :island=\"counter\" count=\"1\">\n\
         </counter>\n",
    );
    write_file(
        &dir,
        "content/two.md",
        "---\ntitle: Two\n---\n\n\
         <link rel=\"insular-import\" href=\"../components/card/card.html\">\n\
         <link rel=\"insular-import\" href=\"../components/counter/counter.html\">\n\n\
         <card title=\"Two\">\n\
           <p>Second</p>\n\
         </card>\n\n\
         <counter :island=\"counter\" count=\"2\">\n\
         </counter>\n",
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/card/card.html\">\n\
         <card title=\"Home\">\n\
           <p>Index</p>\n\
         </card>\n",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    assert_eq!(report.pages, 3);
    assert_eq!(report.islands, 1);

    let card_css = hashed_asset_url(&report.out, "/components/card/card.css").unwrap();
    let card_js = hashed_asset_url(&report.out, "/components/card/card.js").unwrap();
    assert!(report.out.join(card_css.trim_start_matches('/')).exists());
    assert!(report.out.join(card_js.trim_start_matches('/')).exists());
    assert!(report.out.join("islands/counter.view.js").exists());

    for relative in ["one/index.html", "two/index.html", "index.html"] {
        let html = std::fs::read_to_string(report.out.join(relative)).unwrap();
        assert_eq!(html.matches(&card_css).count(), 1, "{relative}: {html}");
        assert_eq!(html.matches(&card_js).count(), 1, "{relative}: {html}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn html_pages_sharing_component_assets_emit_them_once() {
    let dir = make_temp();
    write_component_site(&dir);
    write_file(
        &dir,
        "pages/one.html",
        "<link rel=\"insular-import\" href=\"../components/card/card.html\">\n\
         <card title=\"One\">\n\
           <p>First</p>\n\
         </card>\n",
    );
    write_file(
        &dir,
        "pages/two.html",
        "<link rel=\"insular-import\" href=\"../components/card/card.html\">\n\
         <card title=\"Two\">\n\
           <p>Second</p>\n\
         </card>\n",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    assert_eq!(report.pages, 2);

    let card_css = hashed_asset_url(&report.out, "/components/card/card.css").unwrap();
    let card_js = hashed_asset_url(&report.out, "/components/card/card.js").unwrap();
    assert!(report.out.join(card_css.trim_start_matches('/')).exists());
    assert!(report.out.join(card_js.trim_start_matches('/')).exists());

    for relative in ["one/index.html", "two/index.html"] {
        let html = std::fs::read_to_string(report.out.join(relative)).unwrap();
        assert_eq!(html.matches(&card_css).count(), 1, "{relative}: {html}");
        assert_eq!(html.matches(&card_js).count(), 1, "{relative}: {html}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_code_samples_stay_literal_under_strict_prop_check() {
    let dir = make_temp();
    write_file(
        &dir,
        "content/code.md",
        "---\ntitle: Code\n---\n\n\
         Inline `<span>{{ item.name }}</span>` sample.\n\n\
         ```html\n<p>{{ item.name }}</p>\n```\n\n\
         Indented sample:\n\n    {{ item.name }}\n\n\
         ```go\n{{ if .Enabled }}yes{{ end }}\n```\n",
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("code/index.html")).unwrap();

    assert!(
        html.contains("<code>&lt;span&gt;{{ item.name }}&lt;/span&gt;</code>"),
        "{html}"
    );
    assert!(
        html.contains("<pre><code class=\"language-html\">&lt;p&gt;{{ item.name }}&lt;/p&gt;"),
        "{html}"
    );
    assert!(html.contains("<pre><code>{{ item.name }}"), "{html}");
    assert!(
        html.contains("<pre><code class=\"language-go\">{{ if .Enabled }}yes{{ end }}"),
        "{html}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_page_component_if_directive_filters_output() {
    let dir = make_temp();
    write_component_site(&dir);
    write_file(
        &dir,
        "content/post.md",
        "---\nshow: true\nhide: false\n---\n\n\
         <link rel=\"insular-import\" href=\"../components/card/card.html\">\n\n\
         <card :if=\"show\" title=\"Shown\">\n</card>\n\n\
         <card :if=\"hide\" title=\"Hidden\">\n</card>\n",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("post/index.html")).unwrap();

    assert!(html.contains("Shown"), "{html}");
    assert!(!html.contains("Hidden"), "{html}");

    let _ = std::fs::remove_dir_all(&dir);
}
