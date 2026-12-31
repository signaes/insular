use super::*;

fn rewrite(code: &str) -> String {
    rewrite_module_specifiers(code, |specifier| {
        (specifier == "./child.tsx").then(|| "./resolved.js".to_string())
    })
}

#[test]
fn rewrites_real_import_forms_and_preserves_quotes_and_trivia() {
    let cases = [
        (
            "import Child from \"./child.tsx\";",
            "import Child from \"./resolved.js\";",
        ),
        (
            "import Child from './child.tsx';",
            "import Child from './resolved.js';",
        ),
        ("import \"./child.tsx\";", "import \"./resolved.js\";"),
        ("import './child.tsx';", "import './resolved.js';"),
        (
            "import /* keep */ \"./child.tsx\";",
            "import /* keep */ \"./resolved.js\";",
        ),
        (
            "import // keep\n\"./child.tsx\";",
            "import // keep\n\"./resolved.js\";",
        ),
        ("import / \"./child.tsx\";", "import / \"./child.tsx\";"),
        (
            "export { a as b } from \"./child.tsx\";",
            "export { a as b } from \"./resolved.js\";",
        ),
        (
            "export * from \"./child.tsx\";",
            "export * from \"./resolved.js\";",
        ),
        (
            "import { from } from './child.tsx';",
            "import { from } from './resolved.js';",
        ),
        (
            "import from from \"./child.tsx\";",
            "import from from \"./resolved.js\";",
        ),
        (
            "import {\n  x,\n} from\n\t\"./child.tsx\";",
            "import {\n  x,\n} from\n\t\"./resolved.js\";",
        ),
        (
            "const x = 1;import Child from \"./child.tsx\";",
            "const x = 1;import Child from \"./resolved.js\";",
        ),
        (
            "import { \"./child.tsx\" as x } from \"./child.tsx\";",
            "import { \"./child.tsx\" as x } from \"./resolved.js\";",
        ),
        (
            "import Other from \"./other.tsx\";",
            "import Other from \"./other.tsx\";",
        ),
    ];

    for (input, expected) in cases {
        assert_eq!(rewrite(input), expected, "input: {input}");
    }
}

#[test]
fn skips_comments_strings_templates_regexes_and_expressions() {
    let cases = [
        (
            "// import Child from \"./child.tsx\";\nconst x = 1;",
            "// import Child from \"./child.tsx\";\nconst x = 1;",
        ),
        (
            "/* from \"./child.tsx\" */ const x = 1;",
            "/* from \"./child.tsx\" */ const x = 1;",
        ),
        (
            "// side-effect\nimport \"./child.tsx\";",
            "// side-effect\nimport \"./resolved.js\";",
        ),
        ("/* unterminated comment", "/* unterminated comment"),
        (
            "const text = \"import Child from \\\"./child.tsx\\\";\";",
            "const text = \"import Child from \\\"./child.tsx\\\";\";",
        ),
        (
            "const text = 'from \"./child.tsx\"';\nimport Child from \"./child.tsx\";",
            "const text = 'from \"./child.tsx\"';\nimport Child from \"./resolved.js\";",
        ),
        (
            "const tpl = `import Child from \"./child.tsx\";`;",
            "const tpl = `import Child from \"./child.tsx\";`;",
        ),
        (
            "const tpl = `a \\` ${ { x: 1 } } ${ `inner ${ \"}\" }` }`; import Child from './child.tsx';",
            "const tpl = `a \\` ${ { x: 1 } } ${ `inner ${ \"}\" }` }`; import Child from './resolved.js';",
        ),
        (
            "const tpl = `// keep ${ /* } */ 1 }`;",
            "const tpl = `// keep ${ /* } */ 1 }`;",
        ),
        (
            "const tpl = `${ 1 // }\n }`; import \"./child.tsx\";",
            "const tpl = `${ 1 // }\n }`; import \"./resolved.js\";",
        ),
        (
            "const tpl = `${ a / b }`; import \"./child.tsx\";",
            "const tpl = `${ a / b }`; import \"./resolved.js\";",
        ),
        (
            "const tpl = `${`inner ${a}`} import \"./child.tsx\"`;",
            "const tpl = `${`inner ${a}`} import \"./child.tsx\"`;",
        ),
        (
            r#"const re = /from ".\/child.tsx"/;"#,
            r#"const re = /from ".\/child.tsx"/;"#,
        ),
        (
            r#"const re = /[a/b]\/c/gi; import Child from "./child.tsx";"#,
            r#"const re = /[a/b]\/c/gi; import Child from "./resolved.js";"#,
        ),
        (
            "const re = /unterminated\nimport Child from \"./child.tsx\";",
            "const re = /unterminated\nimport Child from \"./resolved.js\";",
        ),
        ("const re = /abc", "const re = /abc"),
        (
            "const n = 123; import Child from \"./child.tsx\";",
            "const n = 123; import Child from \"./resolved.js\";",
        ),
        (
            r#"function f() { return /from ".\/child.tsx"/; }"#,
            r#"function f() { return /from ".\/child.tsx"/; }"#,
        ),
        (
            "const ratio = a / b; import Child from \"./child.tsx\";",
            "const ratio = a / b; import Child from \"./resolved.js\";",
        ),
        (
            "const ratio = a++ / b; import Child from \"./child.tsx\";",
            "const ratio = a++ / b; import Child from \"./resolved.js\";",
        ),
        (
            "const ratio = a-- / b; import Child from \"./child.tsx\";",
            "const ratio = a-- / b; import Child from \"./resolved.js\";",
        ),
        (
            "const obj = { from: \"./child.tsx\" }; obj.from(\"./child.tsx\");",
            "const obj = { from: \"./child.tsx\" }; obj.from(\"./child.tsx\");",
        ),
        (
            "import(\"./child.tsx\"); reimport \"./child.tsx\";",
            "import(\"./child.tsx\"); reimport \"./child.tsx\";",
        ),
        (
            "import Child from \"./child.tsx",
            "import Child from \"./child.tsx",
        ),
        ("const s = \"unterminated", "const s = \"unterminated"),
        (
            "const s = `unterminated ${ value",
            "const s = `unterminated ${ value",
        ),
        ("", ""),
        (
            "const emoji = \"😀\"; import Child from \"./child.tsx\";",
            "const emoji = \"😀\"; import Child from \"./resolved.js\";",
        ),
        (
            "const café = 1; import Child from \"./child.tsx\";",
            "const café = 1; import Child from \"./resolved.js\";",
        ),
        (
            "import Child from \"./child.tsx\";const x = 1;",
            "import Child from \"./resolved.js\";const x = 1;",
        ),
    ];

    for (input, expected) in cases {
        assert_eq!(rewrite(input), expected, "input: {input}");
    }
}

#[test]
fn leaves_unresolved_specifiers_byte_identical() {
    let input = "import Child from \"./other.tsx\";\nimport \"./other.tsx\";\nexport { x } from \"./other.tsx\";\n";
    assert_eq!(rewrite(input), input);
}
