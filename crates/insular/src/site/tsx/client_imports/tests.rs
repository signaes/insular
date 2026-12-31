//! Tests for client import resolution and HTML child module generation.

use super::*;
use crate::site::tsx::lower_tsx;
use std::sync::atomic::{AtomicU64, Ordering};

fn temp_dir(name: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "insular-client-imports-{}-{name}-{}",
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
fn discovers_tsx_and_html_child_modules_and_rewrites_imports() {
    let root = temp_dir("discover");
    let components = root.join("components");
    let parent = write(
        &components,
        "parent.tsx",
        r#"import Child from "./child.tsx";
import Rule from "./nested/rule.html";
import Icon from "./icon.svg";
import data from "./data.json";
import type { Skipped } from "./types";
import "./side.tsx";
const render = () => <div><Child /><Rule /><Icon /></div>;
export const Parent = defineComponent({ name: "parent", transitions: {}, render });
"#,
    );
    write(
        &components,
        "child.tsx",
        r#"const render = () => <p>x</p>;
export const Child = defineComponent({ name: "child", transitions: {}, render });
"#,
    );
    write(
        &components,
        "side.tsx",
        "const render = () => <i>s</i>;\nexport const Side = defineComponent({ name: \"side\", transitions: {}, render });\n",
    );
    write(&components, "nested/rule.html", "<hr class=\"rule\" />");
    write(&components, "icon.svg", "<svg viewBox=\"0 0 1 1\"></svg>");
    write(&components, "data.json", "{}");

    let imports = ClientImports::discover(&components);
    let modules = imports.html_modules();
    assert_eq!(modules.len(), 2);
    assert_eq!(modules[0].output, "tsx/icon.svg.js");
    assert_eq!(modules[1].output, "tsx/nested/rule.html.js");
    assert_eq!(modules[1].name, "rule");

    let lowered = lower_tsx(
        r#"import Child from "./child.tsx";
import Rule from "./nested/rule.html";
import Icon from "./icon.svg";
import data from "./data.json";
import type { Skipped } from "./types";
import "./side.tsx";
const render = () => <div><Child /><Rule /><Icon /></div>;
export const Parent = defineComponent({ name: "parent", transitions: {}, render });
"#,
        &parent,
    )
    .expect("lower");
    let island = rewrite_client_imports(&lowered, &parent, "islands/parent.js", &imports);
    assert!(island.contains("from \"../tsx/child.js\""), "{island}");
    assert!(
        island.contains("from \"../tsx/nested/rule.html.js\""),
        "{island}"
    );
    assert!(island.contains("from \"../tsx/icon.svg.js\""), "{island}");
    assert!(island.contains("import \"../tsx/side.js\""), "{island}");
    assert!(!island.contains("data.json"), "{island}");

    let compiled = rewrite_client_imports(&lowered, &parent, "tsx/parent.js", &imports);
    assert!(compiled.contains("from \"./child.js\""), "{compiled}");
    assert!(
        compiled.contains("from \"./nested/rule.html.js\""),
        "{compiled}"
    );
    assert!(compiled.contains("from \"./icon.svg.js\""), "{compiled}");
    assert!(compiled.contains("import \"./side.js\""), "{compiled}");

    let rule = compile_html_client_module(&modules[1]).expect("rule module");
    assert!(rule.contains("name: \"rule\""), "{rule}");
    assert!(rule.contains("from \"../../islands/runtime.js\""), "{rule}");
    assert!(rule.contains("render: ({ props }) => view"), "{rule}");
    assert!(!rule.contains("state:"), "{rule}");
    assert_eq!(rule.matches("export default").count(), 1, "{rule}");
    let icon = compile_html_client_module(&modules[0]).expect("icon module");
    assert!(icon.contains("name: \"icon\""), "{icon}");
    assert!(!icon.contains("state:"), "{icon}");
    assert!(icon.contains("from \"../islands/runtime.js\""), "{icon}");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn resolution_handles_extensionless_missing_and_non_component_imports() {
    let root = temp_dir("edges");
    let components = root.join("components");
    let parent = write(
        &components,
        "parent.tsx",
        r#"import Rule from "./rule.html";
import Child from "./child";
const render = () => <div />;
export const Parent = defineComponent({ name: "parent", transitions: {}, render });
"#,
    );
    write(&components, "child.tsx", "export const x = 1;\n");
    write(&components, "rule.html", "<p>hi</p>");
    let imports = ClientImports::discover(&components);
    let code = "import Rule from \"./rule.html.js\";\nimport Child from \"./child.js\";\nimport Bare from \"./child\";\nimport Helper from \"./helper.js\";\nimport Pkg from \"pkg\";\nimport Broken from \"unterminated";
    let rewritten = rewrite_client_imports(code, &parent, "tsx/parent.js", &imports);
    assert!(rewritten.contains("from \"./rule.html.js\""), "{rewritten}");
    assert!(rewritten.contains("from \"./child.js\""), "{rewritten}");
    assert!(rewritten.contains("from \"./child\""), "{rewritten}");
    assert!(rewritten.contains("from \"./helper.js\""), "{rewritten}");
    assert!(rewritten.contains("from \"pkg\""), "{rewritten}");
    assert!(rewritten.contains("unterminated"), "{rewritten}");

    // Malformed TSX sources are skipped by specifier extraction.
    assert!(import_specifiers("const = ;").is_empty());

    // Non-existent paths fall back to the original path during canonicalization.
    let missing = root.join("does-not-exist");
    assert_eq!(canonical_path(&missing), missing);
    // Only HTML and SVG extensions with a file stem produce client modules.
    assert_eq!(html_module(&components, &components.join("plain")), None);
    assert_eq!(
        html_module(&components, &components.join("notes.txt")),
        None
    );

    // A malformed or missing discovery root yields an empty resolver.
    let empty = ClientImports::discover(&root.join("missing"));
    assert!(empty.html_modules().is_empty());
    let malformed = temp_dir("malformed");
    write(&malformed, "bad.tsx", "const = ;");
    assert!(
        ClientImports::discover(&malformed)
            .html_modules()
            .is_empty()
    );

    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&malformed);
}

#[test]
fn html_client_module_reports_parse_and_codegen_errors() {
    let root = temp_dir("errors");
    let bad = write(&root, "bad.html", "<div");
    let module = ClientModule {
        source: bad,
        output: "tsx/bad.html.js".to_string(),
        name: "bad".to_string(),
    };
    let error = compile_html_client_module(&module).expect_err("parse error");
    assert!(matches!(error, TsxError::Template(_)), "{error}");

    let multi = write(&root, "multi.html", "<p>a</p><p>b</p>");
    let module = ClientModule {
        source: multi,
        output: "tsx/multi.html.js".to_string(),
        name: "multi".to_string(),
    };
    let error = compile_html_client_module(&module).expect_err("codegen error");
    assert!(error.to_string().contains("single root"), "{error}");

    let missing = ClientModule {
        source: root.join("missing.html"),
        output: "tsx/missing.html.js".to_string(),
        name: "missing".to_string(),
    };
    assert!(compile_html_client_module(&missing).is_err());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn rewrite_client_imports_skips_literals_comments_and_keeps_outputs_identical() {
    let root = temp_dir("adversarial");
    let components = root.join("components");
    let parent = write(
        &components,
        "parent.tsx",
        "import Child from \"./child.tsx\";\nconst render = () => <Child />;\nexport const Parent = defineComponent({ name: \"parent\", transitions: {}, render });\n",
    );
    write(
        &components,
        "child.tsx",
        "const render = () => <p>x</p>;\nexport const Child = defineComponent({ name: \"child\", transitions: {}, render });\n",
    );
    let imports = ClientImports::discover(&components);
    let code = r#"import Child from "./child.tsx";
import "./child.tsx";
import { Child as C } from "./child.tsx";
export { C } from "./child.tsx";
const a = "import X from \"./child.tsx\"";
const b = 'from "./child.tsx"';
const c = `import "./child.tsx"; from "./child.tsx"`;
const d = `from "./child.tsx" ${ { x: 1 } }`;
const re = /from ".\/child.tsx"/;
// import Child from "./child.tsx";
/* export { C } from "./child.tsx"; */
import Other from "./missing.tsx";
"#;
    let expected = r#"import Child from "./child.tsx";
import "./child.tsx";
import { Child as C } from "./child.tsx";
export { C } from "./child.tsx";
const a = "import X from \"./child.tsx\"";
const b = 'from "./child.tsx"';
const c = `import "./child.tsx"; from "./child.tsx"`;
const d = `from "./child.tsx" ${ { x: 1 } }`;
const re = /from ".\/child.tsx"/;
// import Child from "./child.tsx";
/* export { C } from "./child.tsx"; */
import Other from "./missing.tsx";
"#;

    let island = rewrite_client_imports(code, &parent, "islands/parent.js", &imports);
    let expected_island = expected.replacen(
        "import Child from \"./child.tsx\";\nimport \"./child.tsx\";\nimport { Child as C } from \"./child.tsx\";\nexport { C } from \"./child.tsx\";",
        "import Child from \"../tsx/child.js\";\nimport \"../tsx/child.js\";\nimport { Child as C } from \"../tsx/child.js\";\nexport { C } from \"../tsx/child.js\";",
        1,
    );
    assert_eq!(island, expected_island);

    let compiled = rewrite_client_imports(code, &parent, "tsx/parent.js", &imports);
    let expected_compiled = expected.replacen(
        "import Child from \"./child.tsx\";\nimport \"./child.tsx\";\nimport { Child as C } from \"./child.tsx\";\nexport { C } from \"./child.tsx\";",
        "import Child from \"./child.js\";\nimport \"./child.js\";\nimport { Child as C } from \"./child.js\";\nexport { C } from \"./child.js\";",
        1,
    );
    assert_eq!(compiled, expected_compiled);

    // The lowered TSX path uses the same scanner and leaves literals alone.
    let lowered = lower_tsx(
        r#"import Child from "./child.tsx";
const text = `from "./child.tsx"`;
const quoted = "from \"./child.tsx\"";
// from "./child.tsx"
const render = () => <div><Child /></div>;
export const Parent = defineComponent({ name: "parent", transitions: {}, render });
"#,
        &parent,
    )
    .expect("lower");
    let rewritten = rewrite_client_imports(&lowered, &parent, "tsx/parent.js", &imports);
    assert!(rewritten.contains("from \"./child.js\""), "{rewritten}");
    assert_eq!(rewritten.matches("./child.tsx").count(), 3, "{rewritten}");
    assert!(rewritten.contains("`from \"./child.tsx\"`"), "{rewritten}");
    assert!(rewritten.contains("// from \"./child.tsx\""), "{rewritten}");
    let _ = std::fs::remove_dir_all(&root);
}
