use super::*;

#[test]
fn fnv1a64_is_stable() {
    let mut hasher = Fnv1a64::new();
    hasher.write(b"salt");
    assert_eq!(hasher.finish(), 0x097f_5318_bf97_c581);
    assert_eq!(Fnv1a64::new().finish(), 0xcbf2_9ce4_8422_2325);
}

#[test]
fn strips_formatted_and_minified_imports_and_exports() {
    let formatted = "import { a, b as c } from \"./a.js\";\nconst x = a(c);\nexport function f() { return x; }\nexport { x as y };\nexport * from \"./b.js\";\n";
    let stripped = strip_module_borders(formatted);
    assert!(!stripped.contains("import"), "{stripped}");
    assert!(!stripped.contains("export"), "{stripped}");
    assert!(stripped.contains("const x = a(c);"), "{stripped}");
    assert!(
        stripped.contains("function f() { return x; }"),
        "{stripped}"
    );

    let minified = "import{applyStyle as e}from\"./style.js\";export function run(t){return e(t)}export const value=run(1);";
    assert_eq!(
        strip_module_borders(minified),
        "function run(t){return e(t)}const value=run(1);"
    );

    let reexports = "export{a as b}from\"./x.js\";export*from\"./y.js\";const z=1;";
    assert_eq!(strip_module_borders(reexports), "const z=1;");

    let side_effects =
        "import\"./side.js\";import x from\"./m.js\";import*as ns from\"./n.js\";const x2=2;";
    assert_eq!(strip_module_borders(side_effects), "const x2=2;");

    let unterminated = "import \"./never\"";
    assert_eq!(strip_module_borders(unterminated), "");

    let commented = "/* lead */ import /* c */ \"./side.js\";\nexport const x = 1;";
    assert_eq!(strip_module_borders(commented), "/* lead */ \nconst x = 1;");
}

#[test]
fn preserves_code_strings_templates_comments_and_identifiers() {
    let source = r#"const text="import { a } from './a'; export function f() {}";const single='export const x=1;';const tpl=`export ${text} import ${`${1}`}`;const tmp=`a\`b${ {x:1} }`;const escaped="quote\" export";const word=exportedFunction(imported);const trailing="unterminated"#;
    let stripped = strip_module_borders(source);
    assert_eq!(stripped, source);

    let comment_only = "// export value\n/* import x from './x'; */ const y = 1;";
    assert_eq!(strip_module_borders(comment_only), comment_only);

    let block_open = "/* unterminated";
    assert_eq!(strip_module_borders(block_open), block_open);

    let template_expression = "const x = `${`inner ${a}` + \"}\" + /* } */ 1}`;";
    assert_eq!(
        strip_module_borders(template_expression),
        template_expression
    );

    let unterminated_template = "const x = `abc";
    assert_eq!(
        strip_module_borders(unterminated_template),
        unterminated_template
    );

    let unterminated_expression = "const x = `${abc";
    assert_eq!(
        strip_module_borders(unterminated_expression),
        unterminated_expression
    );
}

#[test]
fn ignores_dynamic_imports_nested_keywords_and_edge_characters() {
    let source = "import(\"./dynamic.js\");const x=1;{const y=`{`;}x;}\nconst emoji = \"😀\";";
    let stripped = strip_module_borders(source);
    assert_eq!(stripped, source);

    assert_eq!(strip_module_borders("true"), "true");
    assert_eq!(strip_module_borders("a;b"), "a;b");
    assert_eq!(strip_module_borders("  const x = 1;  "), "  const x = 1;  ");
    assert_eq!(strip_module_borders(""), "");
}
