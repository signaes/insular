use super::*;
use crate::gallery::assets::{compile_or_read_js, read_asset};

#[test]
fn read_asset_returns_bytes_and_typed_error_with_source() {
    let dir = temp_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("asset.css");
    write_file(&path, "body {}");
    assert_eq!(read_asset(&path).unwrap(), b"body {}");

    let missing = dir.join("missing.css");
    let err = read_asset(&missing).unwrap_err();
    let source = std::error::Error::source(&err).unwrap();
    assert_eq!(
        err.to_string(),
        format!("cannot read `{}`: {source}", missing.display())
    );
    assert!(source.downcast_ref::<std::io::Error>().is_some());

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn compile_or_read_js_returns_bytes_and_typed_errors_with_source() {
    use insular::site::component_assets::SiblingJs;

    let dir = temp_dir();
    std::fs::create_dir_all(&dir).unwrap();

    let js_path = dir.join("button.js");
    write_file(&js_path, "export const x = 1;");
    assert_eq!(
        compile_or_read_js(&SiblingJs::JavaScript(js_path.clone())).unwrap(),
        b"export const x = 1;"
    );

    let missing_js = dir.join("missing.js");
    let err = compile_or_read_js(&SiblingJs::JavaScript(missing_js.clone())).unwrap_err();
    let source = std::error::Error::source(&err).unwrap();
    assert_eq!(
        err.to_string(),
        format!("cannot read `{}`: {source}", missing_js.display())
    );
    assert!(source.downcast_ref::<std::io::Error>().is_some());

    let ts_path = dir.join("button.ts");
    write_file(&ts_path, "export const x: number = 1;");
    let compiled = compile_or_read_js(&SiblingJs::TypeScript(ts_path.clone())).unwrap();
    let compiled = String::from_utf8(compiled).unwrap();
    assert!(compiled.contains("export const x = 1"));
    assert!(!compiled.contains(": number"));

    let missing_ts = dir.join("missing.ts");
    let err = compile_or_read_js(&SiblingJs::TypeScript(missing_ts.clone())).unwrap_err();
    let source = std::error::Error::source(&err).unwrap();
    assert_eq!(
        err.to_string(),
        format!("cannot read `{}`: {source}", missing_ts.display())
    );
    assert!(source.downcast_ref::<std::io::Error>().is_some());

    let bad_ts = dir.join("bad.ts");
    write_file(&bad_ts, "const x: = ;");
    let err = compile_or_read_js(&SiblingJs::TypeScript(bad_ts.clone())).unwrap_err();
    let source = std::error::Error::source(&err).unwrap();
    assert_eq!(
        err.to_string(),
        format!("cannot compile `{}`: {source}", bad_ts.display())
    );
    assert!(
        source
            .downcast_ref::<insular::ts_compile::TsCompileError>()
            .is_some()
    );

    std::fs::remove_dir_all(&dir).ok();
}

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
