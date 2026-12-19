use super::*;

#[test]
fn root_helper_resolves_page_url() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.html",
        "<a href=\"{{ root('about') }}\">About</a>",
    );
    write_file(&dir, "pages/about.html", "<p>About</p>");

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains(r#"href="/about/""#));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn assets_json_maps_logical_to_hashed_urls() {
    let dir = make_temp();
    write_file(&dir, "static/app.css", "body{}");
    write_file(&dir, "pages/index.html", "<p>Home</p>");

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    assert!(report.out.join("assets.json").exists());
    let content = std::fs::read_to_string(report.out.join("assets.json")).unwrap();
    assert!(content.contains("\"/static/app.css\""));
    assert!(content.contains("\"/static/app."));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_static_asset_is_reported_by_check() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.html",
        "<img src=\"{{ static('missing.png') }}\">",
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let messages: Vec<String> = diagnostics.into_iter().map(|d| d.message).collect();
    assert!(
        messages
            .iter()
            .any(|m| m.contains("missing asset `static('missing.png')`"))
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_component_asset_is_reported_by_check() {
    let dir = make_temp();
    write_file(&dir, "components/btn.html", "<button>OK</button>");
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/btn.html\">\n\
         <link rel=\"stylesheet\" href=\"{{ components('btn.css') }}\">",
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let messages: Vec<String> = diagnostics.into_iter().map(|d| d.message).collect();
    assert!(
        messages
            .iter()
            .any(|m| m.contains("missing asset `components('btn.css')`"))
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_page_renders_with_frontmatter_and_body() {
    let dir = make_temp();
    write_file(
        &dir,
        "content/blog/hello.md",
        "---\ntitle: Hello\n---\n\n# Hello\n",
    );
    write_file(
        &dir,
        "pages/index.html",
        "<p>{{ collections.blog[0].title }}</p>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let html = std::fs::read_to_string(report.out.join("blog/hello/index.html")).unwrap();
    assert!(html.contains("<h1>Hello</h1>"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_page_uses_layout_and_content_slot() {
    let dir = make_temp();
    write_file(
        &dir,
        "content/about.md",
        "---\nlayout: base\n---\n\nAbout us\n",
    );
    write_file(
        &dir,
        "layouts/base.html",
        "<html><body><slot></slot></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let html = std::fs::read_to_string(report.out.join("about/index.html")).unwrap();
    assert!(html.contains("<p>About us</p>"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_relative_asset_url_is_rewritten() {
    let dir = make_temp();
    write_file(&dir, "static/img/hero.jpg", "bytes");
    write_file(&dir, "content/post.md", "# Post\n\n![Alt](img/hero.jpg)\n");

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let html = std::fs::read_to_string(report.out.join("post/index.html")).unwrap();
    let hashed = hashed_asset_url(&report.out, "/static/img/hero.jpg").unwrap();
    assert!(html.contains(&hashed));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_static_helper_url_is_rewritten() {
    let dir = make_temp();
    write_file(&dir, "static/img/hero.jpg", "bytes");
    write_file(
        &dir,
        "content/post.md",
        "# Post\n\n![Alt](static('img/hero.jpg'))\n",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let html = std::fs::read_to_string(report.out.join("post/index.html")).unwrap();
    let hashed = hashed_asset_url(&report.out, "/static/img/hero.jpg").unwrap();
    assert!(html.contains(&hashed));

    let _ = std::fs::remove_dir_all(&dir);
}
