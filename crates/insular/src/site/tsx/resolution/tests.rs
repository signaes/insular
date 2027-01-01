//! Tests for the Insular-only TSX module-resolution boundary.

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

fn temp_dir(name: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "insular-tsx-resolution-{}-{name}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn write(dir: &Path, relative: &str, content: &str) -> PathBuf {
    let path = dir.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("parent");
    }
    std::fs::write(&path, content).expect("write");
    path
}

#[test]
fn classifies_allowed_specifiers() {
    let cases = [
        ("@insular/runtime", ImportClass::Runtime),
        ("./helper", ImportClass::Relative),
        ("./helper.ts", ImportClass::Relative),
        ("../shared/model.tsx", ImportClass::Relative),
        ("./data.json", ImportClass::Relative),
        ("./rule.html", ImportClass::Relative),
        ("./icon.svg", ImportClass::Relative),
        ("./already.js", ImportClass::Relative),
        ("./nested/dir/helper.ts", ImportClass::Relative),
    ];
    for (specifier, expected) in cases {
        assert_eq!(
            classify_specifier(specifier),
            Ok(expected),
            "case {specifier}"
        );
    }
}

#[test]
fn rejects_specifiers_outside_the_insular_boundary() {
    let cases: &[(&str, &str)] = &[
        ("lodash", "bare package specifiers"),
        ("pkg/data.json", "must be a relative path"),
        ("@scope/pkg", "bare package specifiers"),
        ("@insular/other", "only the `@insular/runtime`"),
        ("@insular/runtime/extra", "only the `@insular/runtime`"),
        ("./node_modules/pkg.ts", "node_modules"),
        ("../node_modules/pkg/x.ts", "node_modules"),
        ("node_modules/pkg.ts", "node_modules"),
        ("/absolute/path.ts", "relative path inside the site"),
        ("file:///tmp/x.ts", "relative path inside the site"),
        ("https://example.com/x.ts", "relative path inside the site"),
        ("node:fs", "relative path inside the site"),
        ("./style.css", "unsupported module extension `.css`"),
        ("./script.mjs", "unsupported module extension `.mjs`"),
        ("./archive.tar.gz", "unsupported module extension `.gz`"),
    ];
    for (specifier, expected) in cases {
        let error = classify_specifier(specifier).expect_err("specifier must be rejected");
        assert!(
            error.contains(expected),
            "case {specifier}: expected `{expected}` in `{error}`"
        );
    }
}

#[test]
fn collects_import_and_export_sites() {
    let source = r#"import a from "./a.ts";
import type { B } from "./b.ts";
export { c } from "./c.ts";
export type { D } from "./d.ts";
export * from "./e.ts";
export const value = 1;
"#;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    let sites = collect_import_sites(&parsed.program);
    let summary: Vec<(String, bool)> = sites
        .iter()
        .map(|site| (site.specifier.clone(), site.type_only))
        .collect();
    assert_eq!(
        summary,
        vec![
            ("./a.ts".to_string(), false),
            ("./b.ts".to_string(), true),
            ("./c.ts".to_string(), false),
            ("./d.ts".to_string(), true),
            ("./e.ts".to_string(), false),
        ]
    );
    assert!(sites.first().is_some_and(|site| site.offset == 0));
    assert!(sites.iter().skip(1).all(|site| site.offset > 0));
}

#[test]
fn resolves_valid_relative_imports_inside_the_site() {
    let root = temp_dir("valid");
    let component = write(
        &root,
        "components/a.tsx",
        r#"import { defineComponent } from "@insular/runtime";
import helper from "./helper";
import data from "./data.json";
import Rule from "./nested/rule.html";
import Icon from "./icon.svg";
import Child from "./child.tsx";
import already from "./already.js";
"#,
    );
    write(&root, "components/helper.ts", "export default 1;");
    write(&root, "components/data.json", "{}");
    write(&root, "components/nested/rule.html", "<hr />");
    write(&root, "components/icon.svg", "<svg></svg>");
    write(&root, "components/child.tsx", "export default 1;");
    write(&root, "components/already.js", "export default 1;");

    let source = std::fs::read_to_string(&component).expect("source");
    assert_eq!(
        validate_source_imports(&source, &component, Some(&root)),
        Ok(())
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn reports_unresolved_escaped_and_node_modules_imports_with_locations() {
    let root = temp_dir("errors");
    let component = root.join("components/a.tsx");
    std::fs::create_dir_all(root.join("components")).expect("dir");

    let missing_source = "import x from \"./missing\";\n";
    let error = validate_source_imports(missing_source, &component, Some(&root))
        .expect_err("missing import must fail");
    let message = error.to_string();
    assert!(message.contains("TSX import error"), "{message}");
    assert!(
        message.contains("cannot resolve relative import `./missing`"),
        "{message}"
    );
    assert!(message.contains("a.tsx:1:1"), "{message}");

    let escaped = "const a = 1;\nimport x from \"../../outside.ts\";\n";
    let error = validate_source_imports(escaped, &component, Some(&root))
        .expect_err("escaped import must fail");
    assert!(
        error.to_string().contains("outside the site root"),
        "{error}"
    );

    let node_modules = "import x from \"./node_modules/pkg.ts\";";
    let error = validate_source_imports(node_modules, &component, Some(&root))
        .expect_err("node_modules import must fail");
    assert!(error.to_string().contains("node_modules"), "{error}");

    let ground = root.join("outside.ts");
    std::fs::write(&ground, "export default 1;").expect("outside");
    let escape_existing = "import x from \"../../outside.ts\";";
    let error = validate_source_imports(escape_existing, &component, Some(&root))
        .expect_err("existing outside file is still rejected");
    assert!(
        error.to_string().contains("outside the site root"),
        "{error}"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn shape_only_validation_accepts_relative_imports_without_a_site_root() {
    let path = Path::new("components/a.tsx");
    let source = "import x from \"./missing.ts\";\nimport y from \"@insular/runtime\";\n";
    assert_eq!(validate_source_imports(source, path, None), Ok(()));

    let bare = "const ok = 1;\nimport y from \"bare\";\n";
    let error = validate_source_imports(bare, path, None).expect_err("bare must fail");
    match error {
        TsxError::Import(message) => {
            assert!(message.contains("components/a.tsx:2:1"), "{message}");
            assert!(message.contains("must be a relative path"), "{message}");
        }
        other => panic!("expected import error, got {other:?}"),
    }
}

#[test]
fn parse_errors_are_reported_from_validation() {
    let error = validate_source_imports("import x from", Path::new("a.tsx"), None)
        .expect_err("malformed source must fail");
    assert!(matches!(error, TsxError::Parse(_)), "{error}");
}

#[test]
fn resolve_relative_import_rejects_node_modules_and_unresolvable_explicit_extensions() {
    let root = temp_dir("resolve-edges");
    let importer = root.join("components/a.tsx");
    std::fs::create_dir_all(importer.parent().unwrap()).expect("dir");
    assert!(
        resolve_relative_import(&importer, "./node_modules/x.ts", &root)
            .expect_err("node_modules")
            .contains("node_modules")
    );
    assert!(
        resolve_relative_import(&importer, "./missing.tsx", &root)
            .expect_err("missing")
            .contains("cannot resolve")
    );
    let helper = write(&root, "components/helper.ts", "export const x = 1;");
    assert_eq!(
        resolve_relative_import(&importer, "./helper", &root).expect("resolved"),
        helper
    );
    assert_eq!(
        resolve_relative_import(&importer, "./helper.ts", &root).expect("resolved"),
        helper
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn lexical_normalization_handles_dot_and_parent_segments() {
    assert_eq!(
        normalize_lexical(Path::new("/site/components/../components/./a.ts")),
        PathBuf::from("/site/components/a.ts")
    );
    assert_eq!(
        normalize_lexical(Path::new("a/../../b")),
        PathBuf::from("../b")
    );
    assert_eq!(
        normalize_lexical(Path::new("./a/b/c")),
        PathBuf::from("a/b/c")
    );
}

#[test]
fn source_type_chooses_tsx_for_tsx_paths() {
    let allocator = Allocator::default();
    let parse = |path: &Path| {
        Parser::new(&allocator, "export const x = 1;", source_type(path))
            .parse()
            .diagnostics
            .len()
    };
    assert_eq!(parse(Path::new("a.tsx")), 0);
    assert_eq!(parse(Path::new("a.ts")), 0);
}

#[test]
fn validates_helper_module_graph_and_reports_helper_import_errors() {
    let root = temp_dir("graph");
    let component = write(
        &root,
        "components/a.tsx",
        "import helper from \"./helper\";\nimport data from \"./data.json\";\n",
    );
    write(
        &root,
        "components/helper.ts",
        "import sub from \"./nested/sub\";\nexport default sub;\n",
    );
    write(
        &root,
        "components/nested/sub.ts",
        "import back from \"../helper\";\nexport default back;\n",
    );
    write(&root, "components/data.json", "{}");

    let source = std::fs::read_to_string(&component).expect("source");
    assert_eq!(validate_module_graph(&source, &component, &root), Ok(()));

    write(
        &root,
        "components/nested/sub.ts",
        "import pkg from \"lodash\";\nexport default pkg;\n",
    );
    let error = validate_module_graph(&source, &component, &root)
        .expect_err("helper bare import must fail");
    let message = error.to_string();
    assert!(message.contains("TSX import error"), "{message}");
    assert!(message.contains("nested/sub.ts:1:1"), "{message}");
    assert!(message.contains("must be a relative path"), "{message}");

    write(
        &root,
        "components/nested/sub.ts",
        "import missing from \"./missing\";\n",
    );
    let error = validate_module_graph(&source, &component, &root)
        .expect_err("helper missing import must fail");
    assert!(
        error
            .to_string()
            .contains("cannot resolve relative import `./missing`"),
        "{error}"
    );

    write(&root, "components/nested/sub.ts", "export default 1;\n");
    write(
        &root,
        "components/helper.ts",
        "import bad from \"node_modules/pkg.ts\";\nexport default bad;\n",
    );
    let error = validate_module_graph(&source, &component, &root)
        .expect_err("helper node_modules import must fail");
    assert!(error.to_string().contains("node_modules"), "{error}");

    write(
        &root,
        "components/helper.ts",
        "import data from \"../data.json\";\nexport default data;\n",
    );
    write(&root, "data.json", "{}");
    assert_eq!(validate_module_graph(&source, &component, &root), Ok(()));
    std::fs::write(root.join("components/helper.ts"), [0xff, 0xfe]).expect("invalid utf8 helper");
    let error =
        validate_module_graph(&source, &component, &root).expect_err("non-utf8 helper read error");
    assert!(error.to_string().contains("TSX io error"), "{error}");
    let _ = std::fs::remove_dir_all(&root);
}
