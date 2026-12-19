use super::*;

#[test]
fn scaffold_site_builds() {
    let dir = make_temp();
    write_file(
        &dir,
        "insular.json",
        r#"{"site": {"title": "New Site"}, "layout": "base", "url_style": "pretty", "prop_check": "strict"}"#,
    );
    write_file(&dir, "pages/index.json", r#"{"title": "Home"}"#);
    write_file(
        &dir,
        "pages/index.html",
        "<h1>{{ title }}</h1>\n<p>Welcome.</p>\n",
    );
    write_file(
        &dir,
        "layouts/base.html",
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head><title>{{ title }} · {{ site.title }}</title></head>\n<body><slot></slot></body>\n</html>\n",
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    let report = site.build(&BuildOptions::default()).unwrap();
    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains("Home · New Site"), "{output}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn static_files_and_pages_with_overlapping_logical_paths_both_output() {
    let dir = make_temp();
    write_file(&dir, "pages/about.html", "<p>A</p>");
    write_file(&dir, "static/about/index.html", "B");

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    assert!(report.out.join("about/index.html").exists());
    let hashed = hashed_asset_url(&report.out, "/static/about/index.html").unwrap();
    assert!(report.out.join(hashed.trim_start_matches('/')).exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sidecar_wins_over_data_prop() {
    let dir = make_temp();
    write_file(&dir, "data/nav.json", r#"{"from":"data"}"#);
    write_file(&dir, "pages/index.json", r#"{"nav":{"from":"sidecar"}}"#);
    write_file(&dir, "pages/index.html", "<p>{{ nav.from }}</p>");

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert_eq!(output, "<p>sidecar</p>");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reserved_site_name_in_sidecar_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "pages/index.json", r#"{"site":{}}"#);
    write_file(&dir, "pages/index.html", "<p>Home</p>");

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Diagnostics(_)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn each_binding_is_not_a_missing_page_prop() {
    let dir = make_temp();
    write_file(&dir, "pages/index.json", r#"{"items":["a","b"]}"#);
    write_file(
        &dir,
        "pages/index.html",
        "<p :each=\"item in items\">{{ item }}</p>",
    );

    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn out_set_to_dot_is_refused() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"out":"."}"#);
    write_file(&dir, "pages/index.html", "<p>Home</p>");

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Io(_)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn out_absolute_outside_root_is_refused() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Home</p>");

    let site = Site::load(&dir).unwrap();
    let options = BuildOptions {
        out: Some(std::env::temp_dir()),
        ..Default::default()
    };

    let err = site.build(&options).unwrap_err();
    assert!(matches!(err, SiteError::Io(_)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn island_assets_are_emitted_and_linked() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.html",
        "<!DOCTYPE html>\n\
         <link rel=\"insular-import\" href=\"../components/cart/cart.html\">\n\
         <html><head><title>Shop</title></head>\n\
         <body>\n\
         <cart :island=\"cart\"></cart>\n\
         </body></html>\n",
    );
    write_file(&dir, "components/cart/cart.html", "<button>Cart</button>");
    write_file(&dir, "components/cart/cart.css", "button { color: green; }");
    write_file(
        &dir,
        "components/cart/cart.js",
        "export default {\n  init: () => [{}, { tag: 'none' }],\n  update: (msg, model) => [model, { tag: 'none' }],\n  view: () => null,\n};\n",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    assert_eq!(report.islands, 1);
    assert!(report.out.join("islands/cart.view.js").exists());
    assert!(report.out.join("islands/cart.js").exists());
    assert!(report.out.join("islands/cart.css").exists());
    assert!(report.out.join("islands/runtime.js").exists());
    assert!(report.out.join("islands/vdom.js").exists());
    assert!(report.out.join("islands/expr.js").exists());
    assert!(report.out.join("islands/diffpatch.js").exists());
    assert!(report.out.join("islands/island.js").exists());

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains(r#"<link rel="stylesheet" href="/islands/cart.css">"#));
    assert!(output.contains(r#"<script type="module" src="/islands/cart.js"></script>"#));
    assert!(output.contains(r#""@insular/runtime": "/islands/runtime.js""#));
    assert!(output.contains("mountAll(document, document"));

    let view = std::fs::read_to_string(report.out.join("islands/cart.view.js")).unwrap();
    assert!(view.contains("export default function view(model, send)"));

    let _ = std::fs::remove_dir_all(&dir);
}
