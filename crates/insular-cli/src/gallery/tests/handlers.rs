use super::*;

#[tokio::test]
async fn index_handler_lists_components() {
    let dir = temp_dir();
    write_file(&dir.join("card.html"), "<p>card</p>");
    write_file(&dir.join("feedback/alert.html"), "<p>alert</p>");

    let response = index_handler(State(GalleryState::new(&dir))).await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("card.html"));
    assert!(text.contains("feedback"));
    assert!(text.contains("alert.html"));
    assert_eq!(text.matches("<section class=\"group\">").count(), 2);
    assert_eq!(text.matches("</ul></section>").count(), 2);

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn index_handler_escapes_href_paths() {
    let dir = temp_dir();
    write_file(&dir.join("card & \"x\".html"), "<p>x</p>");

    let response = index_handler(State(GalleryState::new(&dir))).await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("href=\"/component/card%20%26%20%22x%22.html\""));
    assert!(text.contains("href=\"/raw/card%20%26%20%22x%22.html\""));
    assert!(text.contains("card &amp; &quot;x&quot;.html"));

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn raw_handler_serves_source() {
    let dir = temp_dir();
    write_file(&dir.join("source.html"), "<p>source</p>");

    let response = raw_handler(
        State(GalleryState::new(&dir)),
        AxumPath("source.html".to_string()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert_eq!(text, "<p>source</p>");

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn css_handler_serves_component_styles() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>Hi</button>");
    write_file(&dir.join("button.css"), "button { color: red; }");

    let response = css_handler(
        State(GalleryState::new(&dir)),
        AxumPath("button.css".to_string()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert_eq!(text, "button { color: red; }");

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn gallery_pages_include_viewport_meta() {
    let dir = temp_dir();
    write_file(&dir.join("card.html"), "<p>card</p>");

    let index = index_handler(State(GalleryState::new(&dir))).await;
    let index_body = to_bytes(index.into_body(), usize::MAX).await.unwrap();
    let index_html = String::from_utf8(index_body.to_vec()).unwrap();
    assert!(
        index_html
            .contains("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">")
    );
    assert!(index_html.contains("<body class=\"gallery\">"));

    let component = component_handler(
        State(GalleryState::new(&dir)),
        AxumPath("card.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    let component_body = to_bytes(component.into_body(), usize::MAX).await.unwrap();
    let component_html = String::from_utf8(component_body.to_vec()).unwrap();
    assert!(
        component_html
            .contains("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">")
    );
    assert!(component_html.contains("<body class=\"gallery\">"));

    std::fs::remove_dir_all(&dir).ok();
}
