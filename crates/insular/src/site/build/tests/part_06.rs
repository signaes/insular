use super::*;

#[test]
fn non_island_component_creates_no_island_assets() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/badge.html\">\n<badge></badge>",
    );
    write_file(&dir, "components/badge.html", "<span>Badge</span>");
    write_file(&dir, "components/badge.css", "span { color: blue; }");
    write_file(&dir, "components/badge.js", "export default {};");

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    assert_eq!(report.islands, 0);
    assert!(!report.out.join("islands").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unsupported_island_codegen_reports_diagnostic_and_writes_nothing() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/cart/cart.html\">\n<cart :island=\"cart\"></cart>",
    );
    // Multiple roots are unsupported by the JS view codegen.
    write_file(&dir, "components/cart/cart.html", "<p>A</p><p>B</p>");

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Diagnostics(_)));
    assert!(!dir.join("dist").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn text_only_tsx_island_reports_located_diagnostic_and_writes_nothing() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/label.tsx",
        r##"type Props = { label: string };
const render = ({ props }: { props: Props }) => <>{props.label}</>;
export const Label = defineComponent({ name: "label", transitions: {}, render });
"##,
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/label.tsx\">\n<label :island=\"label\" label=\"Hi\"></label>",
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(
        diagnostics[0].path,
        std::path::Path::new("pages/index.html")
    );
    assert_eq!(diagnostics[0].line, 2);
    assert!(
        diagnostics[0].message.contains("element root"),
        "{}",
        diagnostics[0].message
    );
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Diagnostics(_)));
    assert!(err.to_string().contains("element root"), "{err}");
    assert!(!dir.join("dist").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn salt_bundle_is_emitted_and_linked() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.html",
        "<!DOCTYPE html><html><body>\n<button @click=\"toggle('.menu', 'open')\">Menu</button>\n</body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let usage = SaltUsage {
        actions: BTreeSet::from(["toggle".to_string()]),
        modifiers: BTreeSet::new(),
        scopes: BTreeSet::new(),
        bridge_links: false,
        bridge_stream: false,
    };
    let bundle_name = salt_assets::bundle_name(&usage);
    assert!(report.out.join(&bundle_name).exists());

    let bundle = std::fs::read_to_string(report.out.join(&bundle_name)).unwrap();
    assert!(bundle.contains("function toggle("));
    assert!(!bundle.contains("function send("));
    assert!(bundle.contains("insular:render"));

    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(html.contains(&bundle_name));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn salt_bridge_bundle_is_emitted_and_linked() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.html",
        r#"<!DOCTYPE html><html><body>
<button @click="get('/partials/menu.html', '#menu', 'innerHTML')">Menu</button>
</body></html>"#,
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let usage = SaltUsage {
        actions: BTreeSet::from(["get".to_string()]),
        modifiers: BTreeSet::new(),
        scopes: BTreeSet::new(),
        bridge_links: false,
        bridge_stream: false,
    };
    let bundle_name = salt_assets::bundle_name(&usage);
    assert!(report.out.join(&bundle_name).exists());

    let bundle = std::fs::read_to_string(report.out.join(&bundle_name)).unwrap();
    assert!(bundle.contains("function get("));
    assert!(bundle.contains("function bridgeRequest("));
    assert!(!bundle.contains("function post("));

    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(html.contains(&bundle_name));
    assert!(html.contains("data-insular-salt-click"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn salt_inside_island_emits_bundle_and_view_attribute() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/counter.html",
        "<button @click=\"toggle('.counter','active')\">Toggle</button>",
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/counter.html\">\n<!DOCTYPE html><html><head></head><body><counter :island=\"counter\"></counter></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let usage = SaltUsage {
        actions: BTreeSet::from(["toggle".to_string()]),
        modifiers: BTreeSet::new(),
        scopes: BTreeSet::new(),
        bridge_links: false,
        bridge_stream: false,
    };
    let bundle_name = salt_assets::bundle_name(&usage);
    assert!(report.out.join(&bundle_name).exists());

    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(html.contains("data-insular-salt-click"));
    assert!(html.contains(&bundle_name));

    let view = std::fs::read_to_string(report.out.join("islands/counter.view.js")).unwrap();
    assert!(view.contains("data-insular-salt-click"));

    let _ = std::fs::remove_dir_all(&dir);
}
