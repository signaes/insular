use super::*;

#[tokio::test]
async fn island_asset_handler_serves_generated_assets() {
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
    let _ = component_handler(
        State(state.clone()),
        AxumPath("button/button.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;

    let runtime =
        island_asset_handler(State(state.clone()), AxumPath("runtime.js".to_string())).await;
    assert_eq!(runtime.status(), StatusCode::OK);
    let runtime_body = to_bytes(runtime.into_body(), usize::MAX).await.unwrap();
    let runtime_text = String::from_utf8(runtime_body.to_vec()).unwrap();
    assert!(runtime_text.contains("export") || runtime_text.contains("mountAll"));

    let island =
        island_asset_handler(State(state.clone()), AxumPath("island.js".to_string())).await;
    assert_eq!(island.status(), StatusCode::OK);
    let island_body = to_bytes(island.into_body(), usize::MAX).await.unwrap();
    assert!(
        String::from_utf8(island_body.to_vec())
            .unwrap()
            .contains("mountAll")
    );

    let view =
        island_asset_handler(State(state.clone()), AxumPath("button.view.js".to_string())).await;
    assert_eq!(view.status(), StatusCode::OK);
    let view_body = to_bytes(view.into_body(), usize::MAX).await.unwrap();
    assert!(
        String::from_utf8(view_body.to_vec())
            .unwrap()
            .contains("export default function view")
    );

    let module = island_asset_handler(State(state), AxumPath("button.js".to_string())).await;
    assert_eq!(module.status(), StatusCode::OK);

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn island_asset_handler_returns_404_for_unknown() {
    let dir = temp_dir();
    let state = GalleryState::new(&dir);

    let response = island_asset_handler(State(state), AxumPath("missing.js".to_string())).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    std::fs::remove_dir_all(&dir).ok();
}
