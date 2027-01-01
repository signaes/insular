use super::map::{build_symbol_map, collect_export_names, module_export_name, symbol_map};
use super::rewrite_runtime_imports;
use oxc_allocator::Allocator;
use oxc_ast::ast::Statement;
use oxc_parser::Parser;
use oxc_span::SourceType;

#[test]
fn symbol_map_covers_every_runtime_module() {
    let map = build_symbol_map();
    assert!(std::ptr::eq(symbol_map(), symbol_map()));
    let expected = [
        ("h", "vdom.js"),
        ("motionVNode", "vdom.js"),
        ("setMotionStyleMode", "vdom.js"),
        ("get", "expr.js"),
        ("patchChildren", "diffpatch.js"),
        ("mountAll", "island.js"),
        ("delegateSalt", "events.js"),
        ("focusOn", "effects.js"),
        ("publish", "channel.js"),
        ("installFocusTrap", "focus.js"),
        ("installDragReorder", "drag.js"),
        ("defineComponent", "component.js"),
        ("submitBridge", "bridge.js"),
    ];

    for (symbol, module) in expected {
        assert_eq!(map.get(symbol).copied(), Some(module), "{symbol}");
    }

    assert!(!map.values().any(|module| *module == "runtime.js"));
}

#[test]
fn collect_export_names_handles_every_declaration_shape() {
    let js = r#"export function namedFn() {}
export class NamedClass {}
export const first = 1, second = 2;
export let third = 3;
export const { destructured } = source;
export { local as alias, local2 as "string-name" } from "./other.js";
export { hidden as localAlias };
export * from "./star.js";
export default 1;
const hidden = 1;"#;
    let mut names = collect_export_names(js, SourceType::mjs());
    names.sort();
    assert_eq!(
        names,
        vec![
            "NamedClass",
            "alias",
            "first",
            "localAlias",
            "namedFn",
            "second",
            "string-name",
            "third",
        ]
    );

    let ts =
        "export type Alias = string;\nexport interface Shape { a: number }\nexport enum Kind { A }";
    assert!(collect_export_names(ts, SourceType::ts()).is_empty());
    assert!(collect_export_names("const = ;", SourceType::mjs()).is_empty());

    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, "export { local as alias };", SourceType::mjs()).parse();
    let Statement::ExportNamedDeclaration(export) = &parsed.program.body[0] else {
        panic!("expected export declaration");
    };
    assert_eq!(module_export_name(&export.specifiers[0].local), "local");
    assert_eq!(module_export_name(&export.specifiers[0].exported), "alias");
}

#[test]
fn rewrites_bare_runtime_imports_into_sorted_module_imports() {
    let code = "import {\n  h,\n  get as read,\n  text,\n  truthy,\n} from \"@insular/runtime\";\nexport default function view() { return h(\"p\"); }";
    let rewritten = rewrite_runtime_imports(code, "islands/counter.view.js");
    assert_eq!(
        rewritten,
        "import { get as read, truthy } from \"./expr.js\";\nimport { h, text } from \"./vdom.js\";\nexport default function view() { return h(\"p\"); }"
    );
}

#[test]
fn rewrites_relative_runtime_imports_for_nested_tsx_modules() {
    let island = rewrite_runtime_imports(
        "import { h, Motion } from \"./runtime.js\";\nimport { defineComponent } from \"@insular/runtime\";",
        "islands/parent.js",
    );
    assert_eq!(
        island,
        "import { h, Motion } from \"./vdom.js\";\nimport { defineComponent } from \"./component.js\";"
    );

    let nested = rewrite_runtime_imports(
        "import { h } from \"../../islands/runtime.js\";",
        "tsx/nested/rule.html.js",
    );
    assert_eq!(nested, "import { h } from \"../../islands/vdom.js\";");

    let imported_string = rewrite_runtime_imports(
        "import { \"Motion\" as M } from \"@insular/runtime\";",
        "islands/motion.js",
    );
    assert_eq!(
        imported_string,
        "import { Motion as M } from \"./vdom.js\";"
    );
}

#[test]
fn keeps_fallback_and_unrelated_imports_untouched() {
    let cases = [
        "import { nope } from \"@insular/runtime\";",
        "import * as runtime from \"@insular/runtime\";",
        "import runtime from \"@insular/runtime\";",
        "import \"@insular/runtime\";",
        "import {} from \"@insular/runtime\";",
        "import { h } from \"./other.js\";",
        "import { h } from \"./runtime.js\";",
        "const = ;",
        "const x = 1;",
    ];

    for code in cases {
        assert_eq!(
            rewrite_runtime_imports(code, "tsx/nested/child.js"),
            code,
            "{code}"
        );
    }

    let mixed = "import { h } from \"@insular/runtime\";\nconst x = 1;\nimport { text } from \"@insular/runtime\";";
    let rewritten = rewrite_runtime_imports(mixed, "islands/mixed.js");
    assert_eq!(
        rewritten,
        "import { h } from \"./vdom.js\";\nconst x = 1;\nimport { text } from \"./vdom.js\";"
    );

    let no_semicolon = rewrite_runtime_imports(
        "import { h } from \"@insular/runtime\"\nconst x = 1;",
        "islands/no-semi.js",
    );
    assert_eq!(
        no_semicolon,
        "import { h } from \"./vdom.js\";\nconst x = 1;"
    );
}

#[test]
fn generated_html_island_view_matches_usage_report_fixture() {
    let source = r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0 } }}" animate="{{ { opacity: 1 } }}">x</motion>"#;
    let template = insular_core::template::analyze::analyze(
        source,
        std::path::Path::new("components/counter.html"),
    )
    .unwrap();
    let js = crate::runtime::island_assets::generate_view(&template).unwrap();
    let rewritten = rewrite_runtime_imports(&js, "islands/counter.view.js");
    let fixture = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/js/runtime/tests/fixtures/html-island.view.js"
    ));

    assert_eq!(rewritten, fixture);
}
