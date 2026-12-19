use super::*;

#[test]
fn sitemap_and_robots_are_generated_from_site_url() {
    let dir = make_temp();
    write_file(
        &dir,
        "insular.json",
        r#"{"site": {"url": "https://example.com"}}"#,
    );
    write_file(&dir, "pages/about.html", "<p>About</p>");
    write_file(&dir, "pages/blog/hello.html", "<p>Hello</p>");

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let sitemap = std::fs::read_to_string(report.out.join("sitemap.xml")).unwrap();
    assert!(sitemap.contains("https://example.com/about/"));
    assert!(sitemap.contains("https://example.com/blog/hello/"));
    assert!(sitemap.starts_with("<?xml"));

    let robots = std::fs::read_to_string(report.out.join("robots.txt")).unwrap();
    assert!(robots.contains("Sitemap: https://example.com/sitemap.xml"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sitemap_excludes_patterns_and_adds_disallow_to_robots() {
    let dir = make_temp();
    write_file(
        &dir,
        "insular.json",
        r#"{"site": {"url": "https://example.com", "sitemap": {"exclude": ["/drafts/*"]}}}"#,
    );
    write_file(&dir, "pages/about.html", "<p>About</p>");
    write_file(&dir, "pages/drafts/secret.html", "<p>Secret</p>");

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let sitemap = std::fs::read_to_string(report.out.join("sitemap.xml")).unwrap();
    assert!(sitemap.contains("https://example.com/about/"));
    assert!(!sitemap.contains("https://example.com/drafts/secret/"));

    let robots = std::fs::read_to_string(report.out.join("robots.txt")).unwrap();
    assert!(robots.contains("Disallow: /drafts/"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_site_url_skips_sitemap_and_robots() {
    let dir = make_temp();
    write_file(&dir, "pages/about.html", "<p>About</p>");

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    assert!(!report.out.join("sitemap.xml").exists());
    assert!(!report.out.join("robots.txt").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn two_builds_produce_identical_sitemaps() {
    let dir = make_temp();
    write_file(
        &dir,
        "insular.json",
        r#"{"site": {"url": "https://example.com"}}"#,
    );
    write_file(&dir, "pages/about.html", "<p>About</p>");
    write_file(&dir, "pages/blog/hello.html", "<p>Hello</p>");

    let site = Site::load(&dir).unwrap();
    site.build(&BuildOptions::default()).unwrap();
    let first = std::fs::read_to_string(dir.join("dist/sitemap.xml")).unwrap();

    site.build(&BuildOptions::default()).unwrap();
    let second = std::fs::read_to_string(dir.join("dist/sitemap.xml")).unwrap();

    assert_eq!(first, second);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn static_helper_rewrites_to_hashed_url() {
    let dir = make_temp();
    write_file(&dir, "static/logo.png", "PNG");
    write_file(
        &dir,
        "pages/index.html",
        "<img src=\"{{ static('logo.png') }}\">",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let hashed = hashed_asset_url(&report.out, "/static/logo.png").unwrap();
    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains(&format!(r#"src="{hashed}""#)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn asset_helper_rewrites_to_hashed_image_url() {
    let dir = make_temp();
    write_rgb_jpeg(&dir, "assets/images/hero.jpg", 100, 50);
    write_file(
        &dir,
        "pages/index.html",
        "<img src=\"{{ asset('images/hero.jpg') }}\">",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let hashed = hashed_asset_url(&report.out, "/static/images/hero.jpg").unwrap();
    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains(&format!(r#"src="{hashed}""#)));
    assert!(report.out.join(hashed.trim_start_matches('/')).exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn image_config_generates_width_and_format_variants() {
    let dir = make_temp();
    write_rgb_jpeg(&dir, "assets/images/hero.jpg", 100, 50);
    write_file(
        &dir,
        "insular.json",
        r#"{"images": {"widths": [50], "formats": ["webp"]}}"#,
    );
    write_file(&dir, "pages/index.html", "<p>Home</p>");

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let original = hashed_asset_url(&report.out, "/static/images/hero.jpg").unwrap();
    let resized = hashed_asset_url(&report.out, "/static/images/hero.50.jpg").unwrap();
    let webp = hashed_asset_url(&report.out, "/static/images/hero.50.webp").unwrap();

    assert!(report.out.join(original.trim_start_matches('/')).exists());
    assert!(report.out.join(resized.trim_start_matches('/')).exists());
    assert!(report.out.join(webp.trim_start_matches('/')).exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn components_helper_rewrites_to_hashed_url() {
    let dir = make_temp();
    write_file(&dir, "components/btn.html", "<button>OK</button>");
    write_file(&dir, "components/btn.css", "button { color: red; }");
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/btn.html\">\n\
         <link rel=\"stylesheet\" href=\"{{ components('btn.css') }}\">\n\
         <btn></btn>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let hashed = hashed_asset_url(&report.out, "/components/btn.css").unwrap();
    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains(&format!(r#"href="{hashed}""#)));

    let _ = std::fs::remove_dir_all(&dir);
}
