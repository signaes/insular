use super::*;

#[test]
fn rewrites_component_asset_urls_in_component_css() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/card/card.html",
        "<article class=\"card\"><slot></slot></article>",
    );
    write_file(
        &dir,
        "components/card/card.css",
        ".icon { background: url('/components/card/icon.svg'); }",
    );
    write_file(&dir, "components/card/icon.svg", "<svg></svg>");
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/card/card.html\"><card></card>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let icon_url =
        hashed_asset_url(&report.out, "/components/card/icon.svg").expect("hashed icon exists");
    let css_url =
        hashed_asset_url(&report.out, "/components/card/card.css").expect("hashed card css exists");

    let css = std::fs::read_to_string(report.out.join(&css_url[1..])).unwrap();
    assert!(css.contains(&format!("url({icon_url})")));

    let _ = std::fs::remove_dir_all(&dir);
}
