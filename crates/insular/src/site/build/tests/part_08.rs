use super::*;

#[test]
fn regular_component_assets_not_linked_when_used_as_island() {
    let dir = make_temp();
    write_file(&dir, "components/counter.html", "<span>{{ count }}</span>");
    write_file(&dir, "components/counter.css", "span { color: blue; }");
    write_file(&dir, "components/counter.js", "export default {};");
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/counter.html\">\n\
         <!DOCTYPE html><html><head></head><body>\n\
         <counter :island=\"counter\"></counter>\n\
         </body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    assert!(report.out.join("islands/counter.css").exists());
    assert!(!report.out.join("components/counter.css").exists());

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains("islands/counter.css"));
    assert!(!output.contains("components/counter.css"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nested_regular_component_assets_are_linked_with_hash() {
    let dir = make_temp();
    write_file(&dir, "components/glyph.html", "<i>i</i>");
    write_file(&dir, "components/glyph.css", "i { color: green; }");
    write_file(
        &dir,
        "components/card.html",
        "<link rel=\"insular-import\" href=\"./glyph.html\"><article><glyph></glyph></article>",
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/card.html\">\n\
         <!DOCTYPE html><html><head></head><body>\n\
         <card></card>\n\
         </body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let css_url = hashed_asset_url(&report.out, "/components/glyph.css").unwrap();
    assert!(report.out.join(css_url.trim_start_matches('/')).exists());

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains(&css_url));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn regular_component_typescript_sibling_is_compiled_to_js_with_hash() {
    let dir = make_temp();
    write_file(&dir, "components/btn.html", "<button>{{ label }}</button>");
    write_file(&dir, "components/btn.css", "button { color: red; }");
    write_file(
        &dir,
        "components/btn.ts",
        "const label: string = 'hello'; console.log(label);",
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/btn.html\">\n\
         <!DOCTYPE html><html><head></head><body>\n\
         <btn></btn>\n\
         </body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let css_url = hashed_asset_url(&report.out, "/components/btn.css").unwrap();
    let js_url = hashed_asset_url(&report.out, "/components/btn.js").unwrap();
    assert!(report.out.join(css_url.trim_start_matches('/')).exists());
    assert!(report.out.join(js_url.trim_start_matches('/')).exists());
    assert!(!report.out.join("components/btn.ts").exists());

    let js = std::fs::read_to_string(report.out.join(js_url.trim_start_matches('/'))).unwrap();
    assert!(js.contains("const label = \"hello\""));
    assert!(!js.contains(": string"));

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains(&format!(r#"src="{js_url}""#)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn island_typescript_sibling_is_compiled_to_js() {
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
        "components/cart/cart.ts",
        "export default {\n\
         init: (): [Record<string, unknown>, { tag: 'none' }] => [{}, { tag: 'none' }],\n\
         update: (msg: string, model: Record<string, unknown>): [Record<string, unknown>, { tag: 'none' }] => [model, { tag: 'none' }],\n\
         view: () => null,\n\
         };\n",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    assert!(report.out.join("islands/cart.js").exists());
    assert!(!report.out.join("islands/cart.ts").exists());

    let js = std::fs::read_to_string(report.out.join("islands/cart.js")).unwrap();
    assert!(!js.contains(": Record<string, unknown>"));
    assert!(js.contains("export default"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nested_flat_component_assets_preserve_path_with_hash() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/about/team.html",
        "<span>{{ name }}</span>",
    );
    write_file(&dir, "components/about/team.css", "span { color: red; }");
    write_file(&dir, "components/about/team.js", "console.log('team');");
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/about/team.html\">\n\
         <!DOCTYPE html><html><head></head><body>
\
         <team></team>
\
         </body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let css_url = hashed_asset_url(&report.out, "/components/about/team.css").unwrap();
    let js_url = hashed_asset_url(&report.out, "/components/about/team.js").unwrap();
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
fn component_asset_plan_logical_urls_match_build_manifest() {
    let dir = make_temp();
    write_file(&dir, "components/leaf.html", "<i>leaf</i>");
    write_file(&dir, "components/leaf.css", "i { color: green; }");
    write_file(&dir, "components/leaf.ts", "export const leaf: number = 1;");
    write_file(
        &dir,
        "components/card.html",
        "<link rel=\"insular-import\" href=\"./leaf.html\"><article><leaf></leaf><slot></slot></article>",
    );
    write_file(&dir, "components/card.css", "article { color: red; }");
    write_file(&dir, "components/side.html", "<aside>side</aside>");
    write_file(&dir, "components/side.css", "aside { color: blue; }");
    write_file(
        &dir,
        "layouts/base.html",
        "<link rel=\"insular-import\" href=\"../components/side.html\"><side></side><slot></slot>",
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/card.html\">\n\
         <link rel=\"insular-import\" href=\"../components/leaf.html\">\n\
         <card><leaf></leaf></card>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let page = insular_core::Template::parse_page_file(&dir.join("pages/index.html")).unwrap();
    let layout = insular_core::Template::parse_file(&dir.join("layouts/base.html")).unwrap();
    let plan = crate::component_assets::plan_page_assets(
        &page.template,
        Some(&layout),
        &dir.join("components"),
    );

    for (stem, asset) in &plan.css {
        assert_eq!(asset.logical_url, format!("/components/{stem}.css"));
        assert!(
            hashed_asset_url(&report.out, &asset.logical_url).is_some(),
            "missing CSS manifest entry {}",
            asset.logical_url
        );
    }
    for (stem, asset) in &plan.js {
        assert_eq!(asset.logical_url, format!("/components/{stem}.js"));
        assert!(
            hashed_asset_url(&report.out, &asset.logical_url).is_some(),
            "missing JS manifest entry {}",
            asset.logical_url
        );
    }
    assert!(plan.css.contains_key("leaf"));
    assert!(plan.css.contains_key("card"));
    assert!(plan.css.contains_key("side"));
    assert!(plan.js.contains_key("leaf"));

    let _ = std::fs::remove_dir_all(&dir);
}
