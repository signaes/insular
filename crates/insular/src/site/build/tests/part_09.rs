use super::*;

#[test]
fn nested_directory_component_assets_preserve_path_with_hash() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/feedback/alert/alert.html",
        "<div>{{ message }}</div>",
    );
    write_file(
        &dir,
        "components/feedback/alert/alert.css",
        "div { color: blue; }",
    );
    write_file(
        &dir,
        "components/feedback/alert/alert.js",
        "console.log('alert');",
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/feedback/alert/alert.html\">\n\
         <!DOCTYPE html><html><head></head><body>
\
         <alert></alert>
\
         </body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let css_url = hashed_asset_url(&report.out, "/components/feedback/alert/alert.css").unwrap();
    let js_url = hashed_asset_url(&report.out, "/components/feedback/alert/alert.js").unwrap();
    assert!(report.out.join(css_url.trim_start_matches('/')).exists());
    assert!(report.out.join(js_url.trim_start_matches('/')).exists());

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    let css_count = output.matches(&css_url).count();
    let js_count = output.matches(&js_url).count();
    assert_eq!(css_count, 1, "expected one CSS link, got {css_count}");
    assert_eq!(js_count, 1, "expected one JS script, got {js_count}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn aliased_nested_component_assets_preserve_path() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/about/team.html",
        "<span>{{ name }}</span>",
    );
    write_file(&dir, "components/about/team.css", "span { color: red; }");
    write_file(&dir, "components/home/team.html", "<span>{{ name }}</span>");
    write_file(&dir, "components/home/team.css", "span { color: blue; }");
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/about/team.html\" as=\"about-team\">\n\
         <link rel=\"insular-import\" href=\"../components/home/team.html\" as=\"home-team\">\n\
         <!DOCTYPE html><html><head></head><body>
\
         <about-team></about-team>
\
         <home-team></home-team>
\
         </body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let about_css = hashed_asset_url(&report.out, "/components/about/team.css").unwrap();
    let home_css = hashed_asset_url(&report.out, "/components/home/team.css").unwrap();
    assert!(report.out.join(about_css.trim_start_matches('/')).exists());
    assert!(report.out.join(home_css.trim_start_matches('/')).exists());

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains(&about_css));
    assert!(output.contains(&home_css));
    assert!(!output.contains("/components/team.css"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn global_alias_imports_nested_component() {
    let dir = make_temp();
    write_file(
        &dir,
        "insular.json",
        r#"{"aliases": {"shadcn-button": "components/shadcn/button"}}"#,
    );
    write_file(
        &dir,
        "components/shadcn/button/button.html",
        "<button>{{ label }}</button>",
    );
    write_file(
        &dir,
        "components/shadcn/button/button.css",
        "button { color: red; }",
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"shadcn-button\">\n\
         <!DOCTYPE html><html><head></head><body>
\
         <shadcn-button label=\"Click\"></shadcn-button>
\
         </body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let css_url = hashed_asset_url(&report.out, "/components/shadcn/button/button.css").unwrap();
    assert!(report.out.join(css_url.trim_start_matches('/')).exists());

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains(&css_url));
    assert!(output.contains("<button data-insular-component=\"shadcn-button\">Click</button>"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dynamic_route_generates_pages() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/blog/[slug].html",
        "<h1>{{ title }}</h1><p>{{ slug }}</p><a href=\"{{ page.url }}\">link</a>",
    );
    write_file(
        &dir,
        "pages/blog/[slug].json",
        r#"[
            { "params": { "slug": "hello" }, "props": { "title": "Hello" } },
            { "params": { "slug": "world" }, "props": { "title": "World" } }
        ]"#,
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    assert!(report.out.join("blog/hello/index.html").exists());
    assert!(report.out.join("blog/world/index.html").exists());

    let hello = std::fs::read_to_string(report.out.join("blog/hello/index.html")).unwrap();
    assert_eq!(
        hello,
        "<h1>Hello</h1><p>hello</p><a href=\"/blog/hello/\">link</a>"
    );

    let world = std::fs::read_to_string(report.out.join("blog/world/index.html")).unwrap();
    assert_eq!(
        world,
        "<h1>World</h1><p>world</p><a href=\"/blog/world/\">link</a>"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
