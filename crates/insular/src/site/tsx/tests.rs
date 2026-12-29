use std::path::Path;

use super::{TsxError, lower_tsx};

#[test]
fn lowers_static_jsx_to_h_calls() {
    let source = "export function Tag() { return <span class=\"tag\">Novo</span>; }";
    let js = lower_tsx(source, Path::new("components/tag.tsx")).expect("lowering should succeed");
    assert!(js.contains("h(\"span\""), "{js}");
    assert!(js.contains("Novo"), "{js}");
    assert!(!js.contains("<span"), "{js}");
}

#[test]
fn strips_typescript_annotations() {
    let source = "export type Props = { label: string };\nexport const answer: number = 1;\n";
    let js = lower_tsx(source, Path::new("components/tag.tsx")).expect("lowering should succeed");
    assert!(js.contains("answer = 1"), "{js}");
    assert!(!js.contains("Props"), "{js}");
    assert!(!js.contains("number"), "{js}");
}

#[test]
fn lowers_tsx_only_with_the_tsx_extension() {
    let js = lower_tsx(
        "export const answer: number = 1;",
        Path::new("components/tag.ts"),
    )
    .expect("lowering should succeed");
    assert!(js.contains("answer = 1"), "{js}");
}

#[test]
fn rewrites_relative_imports() {
    let source = concat!(
        "import { h } from \"./runtime\";\n",
        "import Rule from \"./rule.html\";\n",
        "import { x } from \"@insular/runtime\";\n",
        "import { y } from \"./already.js\";\n",
        "import { z } from \"../shared\";\n",
        "export const value = [h, Rule, x, y, z];\n",
    );
    let js = lower_tsx(source, Path::new("components/tag.tsx")).expect("lowering should succeed");
    assert!(js.contains("from \"./runtime.js\""), "{js}");
    assert!(js.contains("from \"./rule.html.js\""), "{js}");
    assert!(js.contains("from \"@insular/runtime\""), "{js}");
    assert!(js.contains("from \"./already.js\""), "{js}");
    assert!(js.contains("from \"../shared.js\""), "{js}");
}

#[test]
fn reports_parse_errors() {
    let error = lower_tsx(
        "export function Tag() { return <span>; }",
        Path::new("components/tag.tsx"),
    )
    .expect_err("unclosed JSX should fail parsing");
    match error {
        TsxError::Parse(message) => assert!(!message.is_empty()),
        other => panic!("expected parse error, got {other:?}"),
    }
}

#[test]
fn formats_errors_for_display() {
    let parse = TsxError::Parse("unexpected token".to_string());
    let transform = TsxError::Transform("unsupported syntax".to_string());
    assert_eq!(parse.to_string(), "TSX parse error: unexpected token");
    assert_eq!(
        transform.to_string(),
        "TSX transform error: unsupported syntax"
    );
}
