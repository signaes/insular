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

#[test]
fn regex_literals_do_not_desync_module_stripping() {
    let cases = [
        (
            r#"export const re=/;import x from ".\/y";/g;const ok=1;"#,
            r#"const re=/;import x from ".\/y";/g;const ok=1;"#,
        ),
        (
            "const re=/[a/b;{}]+/g;export const ok=1;",
            "const re=/[a/b;{}]+/g;const ok=1;",
        ),
        (
            "if (match) /;export const hidden=1;/.test(text);",
            "if (match) /;export const hidden=1;/.test(text);",
        ),
        (
            r#"{ run(); } /;import x from "./y";/.test(text);"#,
            r#"{ run(); } /;import x from "./y";/.test(text);"#,
        ),
        (
            r#"function f(){return /;import x from "./y";/;}"#,
            r#"function f(){return /;import x from "./y";/;}"#,
        ),
        (
            "const x=`${/`;import x from \"./y\";/.test(s)}`;",
            "const x=`${/`;import x from \"./y\";/.test(s)}`;",
        ),
        (
            "function f(){const re=/{/;}export const ok=1;",
            "function f(){const re=/{/;}const ok=1;",
        ),
        (
            "const re=/'/;import x from \"./y\";const ok=1;",
            "const re=/'/;const ok=1;",
        ),
        (
            "const re=/`/;export const ok=1;",
            "const re=/`/;const ok=1;",
        ),
        (
            "const re=/a\\/;export/;const ok=1;",
            "const re=/a\\/;export/;const ok=1;",
        ),
        (
            "const re=/\\[/;export const ok=1;",
            "const re=/\\[/;const ok=1;",
        ),
        (
            "const spread=[.../;import/.source];",
            "const spread=[.../;import/.source];",
        ),
        (
            "const t=`a ${x || /;import/} b`;",
            "const t=`a ${x || /;import/} b`;",
        ),
        (
            "const ratio=a/b;const next=c/2;export const kept=1;",
            "const ratio=a/b;const next=c/2;const kept=1;",
        ),
        ("const value=total / count;", "const value=total / count;"),
        (
            "const o={a:1};const r=o.a/2;",
            "const o={a:1};const r=o.a/2;",
        ),
        ("const f=function(){} / 2;", "const f=function(){} / 2;"),
        ("const arrow=()=>{} / 2;", "const arrow=()=>{} / 2;"),
        (
            "const x=a / /;import/.source.length;",
            "const x=a / /;import/.source.length;",
        ),
        (
            "switch(x){case /;import/:break;default:/export/.test(x);}",
            "switch(x){case /;import/:break;default:/export/.test(x);}",
        ),
        (
            "const asyncFn=async()=>{return /;import/;};",
            "const asyncFn=async()=>{return /;import/;};",
        ),
    ];

    for (source, expected) in cases {
        assert_eq!(strip_module_borders(source), expected, "{source}");
    }
}

#[test]
fn regex_and_division_context_covers_operators_and_literals() {
    let preserved = [
        "const a=/x/;",
        "const a=/é/;",
        "const a=/[\\]/]/;",
        "const a=/unterminated",
        "const a=10/2/5;",
        "const a=total /= /;import/;",
        "const a=(1+2)/3;",
        "const a=[1,2][0]/3;",
        "const a=obj?.value/3;",
        "const a=!flag/2;",
        "const a=value??fallback;",
        "const a=count++;const b=--count;",
        "const a=.5;const b=1e+2/3;const c=1e-2;",
        "const a=`${1/2}`;",
        "const a=/x/.test('y')?1:2;",
        "const a=b? /x/ : /y/;",
        "const a={n:1}/2;",
        "const a=/a\n/;",
        "const a=/[/;",
        "const a=/\\\n/;",
        "async function f(){for await (const x of y) /;import/.test(x);}",
        "if (a) x(); else /;import/.test(a);do /;import/.test(b);while(false);try{run();}finally{cleanup();}",
        "const C=class{} / 2;",
    ];

    for source in preserved {
        assert_eq!(strip_module_borders(source), source, "{source}");
    }

    assert_eq!(
        strip_module_borders("class C { method(){ return /;import/; } }export const ok=1;"),
        "class C { method(){ return /;import/; } }const ok=1;"
    );
}

#[test]
fn scanner_preserves_multibyte_identifiers_and_non_ascii_text() {
    let preserved = [
        "const café=1;",
        "const 漢字=2;const ratio=漢字/2;",
        "const na\u{200c}me=1;const nan\u{200d}=2;",
        "const 　=1;const x=😀;",
        "const a=/[é漢]/;const b=/[😀]/u;",
        "const café = 1;\nconst ratio = café / 2;",
    ];

    for source in preserved {
        assert_eq!(strip_module_borders(source), source, "{source}");
    }

    assert_eq!(
        strip_module_borders("export const café=/[é]/;const after=2;"),
        "const café=/[é]/;const after=2;"
    );
    assert_eq!(
        strip_module_borders("export function f(){return café/2;}const after=1;"),
        "function f(){return café/2;}const after=1;"
    );
}

#[test]
fn skip_literal_advances_over_multibyte_characters_after_escapes() {
    let cases = [
        (
            r#"const a="\é";export const x=1;"#,
            r#"const a="\é";const x=1;"#,
        ),
        (
            r#"const b='\😀';export const y=2;"#,
            r#"const b='\😀';const y=2;"#,
        ),
        (
            r#"const c=`\漢${x}`;export const z=3;"#,
            r#"const c=`\漢${x}`;const z=3;"#,
        ),
        (
            r#"const d="\é\😀";export const w=4;"#,
            r#"const d="\é\😀";const w=4;"#,
        ),
    ];

    for (source, expected) in cases {
        assert_eq!(strip_module_borders(source), expected, "{source}");
    }

    assert_eq!(skip_literal("\"\\😀\"", 0), "\"\\😀\"".len());
    assert_eq!(skip_literal("'\\é", 0), "'\\é".len());
    assert_eq!(skip_literal("`\\漢`", 0), "`\\漢`".len());
}
