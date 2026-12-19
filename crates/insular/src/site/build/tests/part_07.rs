use super::*;

#[test]
fn per_page_salt_bundles_are_shared_by_usage() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/toggle.html",
        "<!DOCTYPE html><html><body>\n<button @click=\"toggle('.menu', 'open')\">Menu</button>\n</body></html>",
    );
    write_file(
        &dir,
        "pages/send.html",
        "<!DOCTYPE html><html><body>\n<button @click=\"send('.menu', 'open')\">Send</button>\n</body></html>",
    );
    write_file(
        &dir,
        "pages/toggle-copy.html",
        "<!DOCTYPE html><html><body>\n<button @click=\"toggle('.menu', 'open')\">Menu</button>\n</body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let toggle_usage = SaltUsage {
        actions: BTreeSet::from(["toggle".to_string()]),
        modifiers: BTreeSet::new(),
        scopes: BTreeSet::new(),
        bridge_links: false,
        bridge_stream: false,
    };
    let send_usage = SaltUsage {
        actions: BTreeSet::from(["send".to_string()]),
        modifiers: BTreeSet::new(),
        scopes: BTreeSet::new(),
        bridge_links: false,
        bridge_stream: false,
    };
    let toggle_bundle = salt_assets::bundle_name(&toggle_usage);
    let send_bundle = salt_assets::bundle_name(&send_usage);

    assert_ne!(toggle_bundle, send_bundle);
    assert!(report.out.join(&toggle_bundle).exists());
    assert!(report.out.join(&send_bundle).exists());

    let toggle_html = std::fs::read_to_string(report.out.join("toggle/index.html")).unwrap();
    assert!(toggle_html.contains(&toggle_bundle));
    assert!(!toggle_html.contains(&send_bundle));

    let toggle_copy_html =
        std::fs::read_to_string(report.out.join("toggle-copy/index.html")).unwrap();
    assert!(toggle_copy_html.contains(&toggle_bundle));
    assert!(!toggle_copy_html.contains(&send_bundle));

    let send_html = std::fs::read_to_string(report.out.join("send/index.html")).unwrap();
    assert!(send_html.contains(&send_bundle));
    assert!(!send_html.contains(&toggle_bundle));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn salt_is_skipped_when_not_used() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.html",
        "<!DOCTYPE html><html><body><p>hi</p></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let entries: Vec<_> = std::fs::read_dir(&report.out)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.path()
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with("salt-"))
                .unwrap_or(false)
        })
        .collect();
    assert!(entries.is_empty());

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(!output.contains("salt-"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bridge_links_emits_attribute_and_bundle() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.html",
        r#"<!DOCTYPE html><html><body>
<a href="/about" :bridge>About</a>
</body></html>"#,
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(html.contains("data-insular-bridge-link"));

    let usage = SaltUsage {
        actions: BTreeSet::new(),
        modifiers: BTreeSet::new(),
        scopes: BTreeSet::new(),
        bridge_links: true,
        bridge_stream: false,
    };
    let bundle_name = salt_assets::bundle_name(&usage);
    assert!(report.out.join(&bundle_name).exists());

    let bundle = std::fs::read_to_string(report.out.join(&bundle_name)).unwrap();
    assert!(bundle.contains("function mountBridgeLinks("));
    assert!(bundle.contains("function bridgeRequest("));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn regular_component_sibling_assets_are_linked_with_hash() {
    let dir = make_temp();
    write_file(&dir, "components/btn.html", "<button>{{ label }}</button>");
    write_file(&dir, "components/btn.css", "button { color: red; }");
    write_file(&dir, "components/btn.js", "console.log('btn');");
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/btn.html\">\n\
         <!DOCTYPE html><html><head></head><body>\n\
         <btn></btn>\n\
         <btn></btn>\n\
         </body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let css_url = hashed_asset_url(&report.out, "/components/btn.css").unwrap();
    let js_url = hashed_asset_url(&report.out, "/components/btn.js").unwrap();
    assert!(report.out.join(css_url.trim_start_matches('/')).exists());
    assert!(report.out.join(js_url.trim_start_matches('/')).exists());

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    let css_count = output.matches(&css_url).count();
    let js_count = output.matches(&js_url).count();
    assert_eq!(css_count, 1, "expected one CSS link, got {css_count}");
    assert_eq!(js_count, 1, "expected one JS script, got {js_count}");

    let _ = std::fs::remove_dir_all(&dir);
}
