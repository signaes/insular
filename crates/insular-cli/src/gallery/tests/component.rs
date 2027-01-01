use super::*;

#[tokio::test]
async fn component_handler_renders_variants() {
    let dir = temp_dir();
    let component = dir.join("button.html");
    write_file(&component, "<button>{{ label }}</button>");
    write_file(&dir.join("button.preview.json"), r#"{"label":"hello"}"#);

    let response = component_handler(
        State(GalleryState::new(&dir)),
        AxumPath("button.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("Default variant"));
    assert!(text.contains("<button>hello</button>"));

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn component_handler_escapes_href_paths() {
    let dir = temp_dir();
    let name = "button & \"x\"";
    write_file(&dir.join(format!("{name}.html")), "<button>Hi</button>");
    write_file(&dir.join(format!("{name}.css")), "button {}");
    write_file(&dir.join("themes/acme & \"x\".css"), ":root{}");

    let mut params = BTreeMap::new();
    params.insert("theme".to_string(), "acme & \"x\"".to_string());
    let response = component_handler(
        State(GalleryState::new(&dir)),
        AxumPath(format!("{name}.html")),
        Query(params),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("href=\"/css/button%20%26%20%22x%22.css\""));
    assert!(text.contains("href=\"/raw/button%20%26%20%22x%22.html\""));
    assert!(text.contains("href=\"/css/themes/acme%20%26%20%22x%22.css\""));
    assert!(text.contains("data-theme=\"acme &amp; &quot;x&quot;\""));

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn component_handler_returns_404_for_missing_file() {
    let dir = temp_dir();

    let response = component_handler(
        State(GalleryState::new(&dir)),
        AxumPath("missing.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn component_handler_links_css() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>Hi</button>");
    write_file(&dir.join("button.css"), "button { color: red; }");

    let response = component_handler(
        State(GalleryState::new(&dir)),
        AxumPath("button.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("<link rel=\"stylesheet\" href=\"/css/button.css\">"));

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn component_handler_renders_directory_component_variants() {
    let dir = temp_dir();
    write_file(
        &dir.join("button/button.html"),
        "<button>{{ label }}</button>",
    );
    write_file(
        &dir.join("button/button.preview.json"),
        r#"{"label":"hello"}"#,
    );
    write_file(
        &dir.join("button/button.preview.primary.json"),
        r#"{"label":"primary"}"#,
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
    assert!(text.contains("Default variant"));
    assert!(text.contains("Variant: primary"));
    assert!(text.contains("<button>hello</button>"));
    assert!(text.contains("<button>primary</button>"));

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn component_handler_reports_broken_preview_json_diagnostics() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
    write_file(&dir.join("button.preview.json"), "{bad");
    write_file(&dir.join("button.preview.variant.json"), "[]");

    let response = component_handler(
        State(GalleryState::new(&dir)),
        AxumPath("button.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("Diagnostics"), "{text}");
    assert!(text.contains("invalid preview JSON"), "{text}");
    assert!(text.contains("button.preview.json"), "{text}");
    assert!(text.contains("must be a JSON object"), "{text}");
    assert!(text.contains("button.preview.variant.json"), "{text}");
    assert!(!text.contains("<div class=\"preview\">"), "{text}");

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn component_handler_renders_aliased_nested_component() {
    let dir = temp_dir();
    write_file(
        &dir.join("shadcn/badge/badge.html"),
        "<span class=\"badge\">{{ label }}</span>",
    );
    write_file(
        &dir.join("aliased-demo/aliased-demo.html"),
        "<link rel=\"insular-import\" href=\"../shadcn/badge/badge.html\" as=\"shadcn-badge\"><shadcn-badge label=\"Aliased\"></shadcn-badge>",
    );

    let response = component_handler(
        State(GalleryState::new(&dir)),
        AxumPath("aliased-demo/aliased-demo.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(
        text.contains(
            "<span class=\"badge\" data-insular-component=\"shadcn-badge\">Aliased</span>"
        ),
        "aliased import was not resolved; body was:\n{text}"
    );

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn component_handler_renders_aliased_nested_component_with_relative_dir() {
    let rel = std::path::Path::new("target/gallery-test-rel");
    let _ = std::fs::remove_dir_all(rel);
    write_file(
        &rel.join("shadcn/badge/badge.html"),
        "<span class=\"badge\">{{ label }}</span>",
    );
    write_file(
        &rel.join("aliased-demo/aliased-demo.html"),
        "<link rel=\"insular-import\" href=\"../shadcn/badge/badge.html\" as=\"shadcn-badge\"><shadcn-badge label=\"Aliased\"></shadcn-badge>",
    );

    let response = component_handler(
        State(GalleryState::new(rel)),
        AxumPath("aliased-demo/aliased-demo.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(
        text.contains(
            "<span class=\"badge\" data-insular-component=\"shadcn-badge\">Aliased</span>"
        ),
        "aliased import was not resolved with relative dir; body was:\n{text}"
    );

    std::fs::remove_dir_all(rel).ok();
}

#[tokio::test]
async fn component_handler_injects_motion_runtime_for_motion_previews() {
    let dir = temp_dir();
    write_file(
        &dir.join("motion-card.html"),
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0 } }}" animate="{{ { opacity: 1 } }}" transition="{{ { type: 'spring' } }}" while-hover="{{ { scale: 1.1 } }}" exit="{{ { opacity: 0 } }}">Hi</motion>"#,
    );

    let response = component_handler(
        State(GalleryState::new(&dir)),
        AxumPath("motion-card.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("data-insular-motion"), "{text}");
    assert!(text.contains("data-insular-motion-style=\""), "{text}");
    assert!(text.contains("<style data-insular-motion-rules>"), "{text}");
    assert!(
        text.contains("[data-insular-motion-style=\"9e40c58ddc60b42c\"]{opacity:0}"),
        "{text}"
    );
    assert!(!text.contains(r#"style="opacity:0""#), "{text}");
    assert!(text.contains("prefers-reduced-motion"), "{text}");
    assert!(text.contains("<script type=\"module\">"), "{text}");
    assert!(text.contains("function mountMotion"), "{text}");
    assert!(text.contains("function springAnimate"), "{text}");
    assert!(text.contains("function bindMotionGestures"), "{text}");
    assert!(text.contains("function installMotionExitHook"), "{text}");

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn component_handler_links_directory_component_css() {
    let dir = temp_dir();
    write_file(&dir.join("button/button.html"), "<button>Hi</button>");
    write_file(&dir.join("button/button.css"), "button { color: red; }");

    let response = component_handler(
        State(GalleryState::new(&dir)),
        AxumPath("button/button.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("<link rel=\"stylesheet\" href=\"/css/button/button.css\">"));

    std::fs::remove_dir_all(&dir).ok();
}
