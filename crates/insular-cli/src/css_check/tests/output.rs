//! Tests for text and JSON output modes.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

#[test]
fn emit_failure_text_and_json_modes_cover_output() {
    let root = temp_root("output");
    write_valid_repo(&root);
    write(
        &root.join("examples/site/static/style.css"),
        ":root { --color-text: #fff; }\n",
    );
    let result = check_repository(&root).unwrap();
    assert!(!result.ok);
    assert_eq!(emit_result(result, Output::Text), ExitCode::FAILURE);

    let root = temp_root("output-json");
    write_valid_repo(&root);
    write(
        &root.join("examples/site/static/style.css"),
        ":root { --color-text: #fff; }\n",
    );
    let result = check_repository(&root).unwrap();
    assert_eq!(emit_result(result, Output::Json), ExitCode::FAILURE);

    assert_eq!(run(&root, Output::Text), ExitCode::FAILURE);
    assert_eq!(
        run(&temp_root("empty-root"), Output::Text),
        ExitCode::FAILURE
    );
}
