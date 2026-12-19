use super::*;

#[test]
fn discover_themes_finds_css_files() {
    let dir = temp_dir();
    write_file(&dir.join("themes/acme.css"), ":root{--a:1}");
    write_file(&dir.join("themes/branding.css"), ":root{--b:2}");
    write_file(&dir.join("themes/README.md"), "notes");

    let themes = discover_themes(&dir);
    assert_eq!(themes.len(), 2);
    assert_eq!(themes[0].0, "acme");
    assert_eq!(themes[1].0, "branding");

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn component_handler_shows_theme_toolbar() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>Hi</button>");
    write_file(&dir.join("themes/acme.css"), ":root{--a:1}");
    write_file(&dir.join("themes/branding.css"), ":root{--b:2}");

    let response = component_handler(
        State(GalleryState::new(&dir)),
        AxumPath("button.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("<form class=\"theme-toolbar\" method=\"get\">"));
    assert!(text.contains("<select name=\"theme\""));
    assert!(text.contains("<button type=\"submit\">Apply</button>"));
    assert!(text.contains("value=\"acme\""));
    assert!(text.contains("value=\"branding\""));

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn component_handler_applies_selected_theme() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>Hi</button>");
    write_file(&dir.join("themes/acme.css"), ":root{--a:1}");

    let mut params = BTreeMap::new();
    params.insert("theme".to_string(), "acme".to_string());
    let response = component_handler(
        State(GalleryState::new(&dir)),
        AxumPath("button.html".to_string()),
        Query(params),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("data-theme=\"acme\""));
    assert!(text.contains("<link rel=\"stylesheet\" href=\"/css/themes/acme.css\">"));

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn component_handler_wraps_self_island_preview() {
    let dir = temp_dir();
    write_file(
        &dir.join("button/button.html"),
        "<button>{{ label }}</button>",
    );
    write_file(
        &dir.join("button/button.js"),
        "export default { init: () => [{}, { tag: 'none' }] };\n",
    );
    write_file(
        &dir.join("button/button.preview.json"),
        r#"{"label":"click"}"#,
    );

    let state = GalleryState::new(&dir);
    let response = component_handler(
        State(state.clone()),
        AxumPath("button/button.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();

    assert!(text.contains(r#"<div data-insular-island="button""#));
    assert!(text.contains(r#"data-insular-props='{&quot;label&quot;:&quot;click&quot;}'"#));
    assert!(text.contains(r#"src="/__gallery_islands/button.js""#));
    assert!(text.contains(r#"mountAll(document, document, "/__gallery_islands/")"#));

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn component_handler_escapes_single_quoted_props() {
    let dir = temp_dir();
    write_file(
        &dir.join("button/button.html"),
        "<button>{{ label }}</button>",
    );
    write_file(
        &dir.join("button/button.js"),
        "export default { init: () => [{}, { tag: 'none' }] };\n",
    );
    write_file(
        &dir.join("button/button.preview.json"),
        r#"{"label":"it's <b>"}"#,
    );

    let response = component_handler(
        State(GalleryState::new(&dir)),
        AxumPath("button/button.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(
        text.contains("data-insular-props='{&quot;label&quot;:&quot;it&#39;s &lt;b&gt;&quot;}'")
    );
    assert!(!text.contains(r#"data-insular-props='{"label":"it's"#));

    std::fs::remove_dir_all(&dir).ok();
}
