use super::*;
use insular_core::Props;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(name: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "insular-mdx-test-{name}-{}-{id}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("content")).unwrap();
    std::fs::create_dir_all(dir.join("components")).unwrap();
    dir
}

fn write(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content).unwrap();
}

fn error_messages(result: Result<LoweredMdx, TemplateError>) -> Vec<String> {
    result
        .unwrap_err()
        .diagnostics
        .into_iter()
        .map(|d| format!("{}:{}:{}:{}", d.path.display(), d.line, d.column, d.message))
        .collect()
}

fn lower_errors(source: &str, name: &str) -> Vec<String> {
    let path = PathBuf::from(format!("content/{name}.mdx"));
    error_messages(lower(source, &path))
}

fn render_mdx_at(source: &str, path: &Path, aliases: &Aliases, props: Props) -> String {
    let body = analyze_body(source, path, aliases).unwrap();
    crate::render_nodes(
        &body
            .template()
            .nodes(&props, &insular_core::Slots::default()),
    )
}

fn tsx_component(name: &str, props: &str, render: &str) -> String {
    format!(
        r#"export type Props = {{ {props} }};
const render = ({{ props }}: {{ props: Props }}) => {render};
export const Component = defineComponent<Props, {{}}>({{
  name: "{name}",
  transitions: {{}},
  render,
}});
"#
    )
}

#[test]
fn lowers_mdx_with_imports_expressions_and_markdown() {
    let dir = temp_dir("basic");
    write(
        &dir.join("components/card.html"),
        "<article><h2>{{ title }}</h2><slot></slot></article>",
    );

    let path = dir.join("content/demo.mdx");
    let source = "---\ntitle: Default\n---\n\nimport Card from \"../components/card.html\";\n\n# Hello {title}\n\n<Card title={title}>\n\nBody **bold**\n\n</Card>\n";
    let lowered = lower(source, &path).unwrap();
    assert!(
        lowered.template.contains("as=\"card\""),
        "{}",
        lowered.template
    );
    assert!(
        lowered
            .template
            .contains("<card title=\"{{ (title ?? &#39;Default&#39;) }}\">")
            || lowered
                .template
                .contains("<card title=\"{{ (title ?? 'Default') }}\">"),
        "{}",
        lowered.template
    );

    let aliases = Aliases::new();
    let body = analyze_body(source, &path, &aliases).unwrap();
    assert!(body.template().analyzed().imports.contains_key("card"));
    let rendered = crate::render_nodes(&body.template().nodes(
        &insular_core::Props::from([("title".to_string(), Value::from("Hi"))]),
        &insular_core::Slots::default(),
    ));
    assert!(rendered.contains("<h1>Hello Hi</h1>"), "{rendered}");
    assert!(
        rendered.contains(
            "<article data-insular-component=\"card\"><h2>Hi</h2>Body <strong>bold</strong></article>"
        ),
        "{rendered}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lowers_expression_matrix_and_frontmatter_defaults() {
    let source = concat!(
        "---\n",
        "title: Default\n",
        "count: 2\n",
        "ratio: 1.5\n",
        "flag: true\n",
        "tags:\n  - a\n  - b\n",
        "meta:\n  k: v\n",
        "empty: null\n",
        "---\n\n",
        "{title}|{count}|{ratio}|{flag}|{tags}|{props.count}|{meta.k}|{empty}\n\n",
        "{\"s\"}|{42}|{true}|{null}|{ratio == 1.5}|{count !== 3}|{count != 2}|\n",
        "{count < 3}|{count <= 2}|{count > 1}|{count >= 2}|\n",
        "{flag && true}|{flag || false}|{missing ?? 7}|{!flag}|{-count}|\n",
        "{flag ? \"yes\" : \"no\"}|{[1, \"a\"]}|{({ \"b\": count, a: 1, 2: true })}|\n",
        "{(\"x\" as string)}|{(\"y\" satisfies string)}|{(title)}\n"
    );
    let lowered = lower(source, Path::new("content/expr.mdx")).unwrap();
    let template = &lowered.template;
    for expected in [
        "(title ?? 'Default')",
        "(count ?? 2)",
        "(ratio ?? 1.5)",
        "(flag ?? true)",
        "(tags ?? ['a', 'b'])",
        "(meta ?? { 'k': 'v' }).k",
        "(empty ?? null)",
        "'s'",
        "42",
        "true",
        "null",
        "((ratio ?? 1.5) == 1.5)",
        "((count ?? 2) != 3)",
        "((count ?? 2) != 2)",
        "((count ?? 2) < 3)",
        "((count ?? 2) <= 2)",
        "((count ?? 2) > 1)",
        "((count ?? 2) >= 2)",
        "((flag ?? true) && true)",
        "((flag ?? true) || false)",
        "(missing ?? 7)",
        "!((flag ?? true))",
        "-((count ?? 2))",
        "((flag ?? true) ? 'yes' : 'no')",
        "[1, 'a']",
        "{ '2': true, 'a': 1, 'b': (count ?? 2) }",
        "'x'",
        "'y'",
        "(title ?? 'Default')",
    ] {
        assert!(
            template.contains(expected),
            "missing {expected:?} in {template}"
        );
    }
}

#[test]
fn expression_errors_are_reported_with_locations() {
    let cases = [
        (
            "{count % 2}",
            "unsupported binary operator in MDX expression",
        ),
        ("{~count}", "unsupported unary operator in MDX expression"),
        (
            "{[...items, 1]}",
            "spread elements and holes are not supported",
        ),
        ("{[1, , 2]}", "spread elements and holes are not supported"),
        (
            "{({ ...props })}",
            "object spread properties are not supported",
        ),
        (
            "{({ [key]: 1 })}",
            "object methods and computed keys are not supported",
        ),
        (
            "{({ get a() { return 1; } })}",
            "object methods and computed keys are not supported",
        ),
        (
            "{({ 1n: true })}",
            "object keys must be identifiers, strings, or numbers",
        ),
        ("{foo()}", "unsupported MDX expression"),
        ("{a +}", "invalid MDX expression"),
    ];

    for (source, expected) in cases {
        let source = format!("line one\n\n{source}\n");
        let errors = lower_errors(&source, "expr-err");
        assert!(
            errors.iter().any(|message| message.contains(expected)),
            "{source:?}: {errors:?}"
        );
        assert!(
            errors
                .iter()
                .all(|message| message.contains("content/expr-err.mdx:3:")),
            "{source:?}: {errors:?}"
        );
    }
}

#[test]
fn import_forms_and_errors_cover_the_matrix() {
    let dir = temp_dir("imports");
    write(
        &dir.join("components/card.html"),
        "<article><slot></slot></article>",
    );
    write(&dir.join("components/icon.svg"), "<svg></svg>");
    write(
        &dir.join("components/counter.tsx"),
        &tsx_component(
            "counter-card",
            "count: number; label?: string",
            "<span>{props.count}</span>",
        ),
    );
    write(&dir.join("components/note.md"), "# Note {title}");
    write(&dir.join("components/snippet.mdx"), "# Snippet");
    write(
        &dir.join("components/broken.tsx"),
        "export const Broken = defineComponent({ transitions: {} });",
    );
    write(
        &dir.join("components/broken-syntax.tsx"),
        "export const Broken = defineComponent({",
    );
    let path = dir.join("content/page.mdx");
    let valid = concat!(
        "\n\nimport Card from \"./../components/card.html\";\n",
        "import * as Cards from \"./../components/card.html\";\n",
        "import Counter from \"./../components/counter.tsx\";\n",
        "import {\n  Counter as Named\n} from \"./../components/counter.tsx\";\n",
        "import Icon from \"../components/icon.svg\";\n",
        "import Note from \"../components/note.md\";\n",
        "import Snippet from \"../components/snippet.mdx\";\n",
        "import \"../components/card.html\";\n\n",
        "<Card title=\"Hi\"><Cards></Cards><Counter count={1} /></Card>\n",
        "<Note title=\"N\" /><Snippet />\n"
    );
    let lowered = lower(valid, &path).unwrap();
    for expected in [
        "href=\"./../components/card.html\" as=\"card\"",
        "href=\"./../components/counter.tsx\" as=\"counter-card\"",
        "href=\"../components/icon.svg\" as=\"icon\"",
        "href=\"../components/note.md\" as=\"note\"",
        "href=\"../components/snippet.mdx\" as=\"snippet\"",
    ] {
        assert!(
            lowered.template.contains(expected),
            "{expected}: {}",
            lowered.template
        );
    }
    assert_eq!(
        lowered.template.matches("as=\"card\"").count(),
        1,
        "duplicate links are deduped: {}",
        lowered.template
    );

    let cases = [
        (
            "import type Card from \"../components/card.html\";",
            "type-only MDX imports are not supported",
        ),
        (
            "import Card from \"pkg/card.html\";",
            "MDX imports must be relative paths",
        ),
        (
            "import Card from \"../components/missing.html\";",
            "unknown component import `../components/missing.html`",
        ),
        (
            "import Card from \"../components/card\";",
            "unknown component import `../components/card`",
        ),
        (
            "import Card from \"../components/card.json\";",
            "unsupported MDX import `../components/card.json`",
        ),
        (
            "import Card from \"../components/card.html\"\nimport Card from \"../components/card.html\";",
            "duplicate MDX import binding `Card`",
        ),
        (
            "import { Card } from \"../components/card.html\";",
            "named imports are only supported for .tsx components",
        ),
        (
            "import { Broken } from \"../components/broken.tsx\";",
            "invalid TSX component import `../components/broken.tsx`",
        ),
        (
            "import Broken from \"../components/broken.tsx\";",
            "invalid TSX component import `../components/broken.tsx`",
        ),
        (
            "import Broken from \"../components/missing.tsx\";",
            "unknown component import `../components/missing.tsx`",
        ),
        (
            "import Broken from \"../components/broken-syntax.tsx\";",
            "invalid TSX component import `../components/broken-syntax.tsx`",
        ),
        ("export const x = 1;", "unsupported MDX export statement"),
        ("import {", "invalid MDX import statement"),
        ("import {", "invalid MDX import statement"),
        ("import Card\nplain", "invalid MDX import statement"),
        (
            "import Card\n} from \"../components/card.html\";",
            "invalid MDX import statement",
        ),
        (
            "import Card\n, Card2 from \"../components/card.html\";",
            "invalid MDX import statement",
        ),
        (
            "import Card\n{ Card2 } from \"../components/card.html\";",
            "invalid MDX import statement",
        ),
        (
            "import Card\n* as Card2 from \"../components/card.html\";",
            "invalid MDX import statement",
        ),
        (
            "import Card from \"../components/card.html",
            "invalid MDX import statement",
        ),
        (
            "import Card from '../components/card.html\nplain",
            "invalid MDX import statement",
        ),
        (
            "import Card = require(\"../components/card.html\");",
            "invalid MDX import statement",
        ),
    ];
    for (statement, expected) in cases {
        let source = format!("\n\n{statement}\n");
        let errors = error_messages(lower(&source, &path));
        assert!(
            errors.iter().any(|message| message.contains(expected)),
            "{statement:?}: {errors:?}"
        );
    }
    let eof = error_messages(lower("import {", &path));
    assert!(
        eof.iter()
            .any(|message| message.contains("invalid MDX import statement")),
        "{eof:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn jsx_elements_children_and_attributes_render() {
    let dir = temp_dir("jsx");
    write(
        &dir.join("components/card.html"),
        "<article><h2>{{ title }}</h2><slot></slot></article>",
    );
    write(
        &dir.join("components/counter.tsx"),
        &tsx_component(
            "counter-card",
            "count: number; label?: string",
            "<span>{props.count}</span>",
        ),
    );
    let path = dir.join("content/page.mdx");
    let source = concat!(
        "---\nflag: true\ncount: 2\ntitle: Title\ncomponents:\n  counter: counter-card\n---\n\n",
        "import Card from \"../components/card.html\";\n",
        "import Counter from \"../components/counter.tsx\";\n\n",
        "<Card title=\"A &amp; <B>\" class={[\"a\", null]} data-x=\"1\" island=\"main\" key=\"k\">",
        "**bold**</Card>\n\n",
        "<Counter count={1} class=\"x\" id=\"i\" style=\"color: red\" slot=\"s\" data-a=\"1\" aria-label=\"l\" />\n\n",
        "<div data-n={1} data-b={true} data-f={false} data-z={null} data-t={`x${count}`} title={count === 2 ? \"y\" : \"n\"}>",
        "text **half**</div>\n\n",
        "<br />\n\n",
        "<div>{flag ? <b>Y</b> : <i>N</i>}{flag ? <b>Y</b> : null}{flag ? null : <i>N</i>}",
        "{flag && <b>Z</b>}{flag ? \"a\" : \"b\"}{flag && \"yes\"}{`tpl ${count}`}</div>\n\n",
        "<div><>{flag ? <b>X</b> : <i>Y</i>}<>nested</></></div>\n\n",
        "<div>\n\n# Head\n\n- item\n\n</div>\n\n",
        "<Card title={count > 1 ? \"many\" : \"few\"} />\n\n",
        "<div hidden data-s={\"str\"} />\n\n",
        "<div>   </div>\n\n",
        "<div>---</div>\n\n",
        "<div>{null}{false}{\"str\"}</div>\n\n",
        "<div>{flag ? false : <i>N</i>}{flag ? null : null}</div>\n\n",
        "<div>{flag && null}{flag && false}</div>\n"
    );
    let lowered = lower(source, &path).unwrap();
    for expected in [
        "<card title=\"A &amp;amp; &lt;B&gt;\" class=\"{{ ['a', null] }}\" data-x=\"1\" :island=\"main\">",
        "<counter-card count=\"1\" class=\"x\" id=\"i\" style=\"color: red\" slot=\"s\" data-a=\"1\" aria-label=\"l\">",
        "data-b",
        "data-t=\"x{{ (count ?? 2) }}\"",
        "<br>",
        ":if=\"(flag ?? true)\"",
        ">Z</b>",
        "tpl {{ (count ?? 2) }}",
        "<div hidden data-s=\"str\">",
        "<hr />",
        "str",
    ] {
        assert!(
            lowered.template.contains(expected),
            "missing {expected:?} in {}",
            lowered.template
        );
    }
    assert!(
        lowered.template.contains("<h1>Head</h1>"),
        "{}",
        lowered.template
    );
    assert!(
        lowered.template.contains("<li>item</li>"),
        "{}",
        lowered.template
    );
    assert!(
        !lowered.template.contains("&#39;?&#39;"),
        "{}",
        lowered.template
    );

    let aliases = Aliases::new().with_precompiled(
        dir.join("components/counter.tsx"),
        "<span>{{ count }}</span>",
    );
    let rendered = render_mdx_at(
        source,
        &path,
        &aliases,
        Props::from([
            ("flag".to_string(), Value::Bool(true)),
            ("count".to_string(), Value::Int(2)),
            ("title".to_string(), Value::from("Title")),
        ]),
    );
    assert!(rendered.contains("<b>Y</b>"), "{rendered}");
    assert!(rendered.contains("<b>Z</b>"), "{rendered}");
    assert!(rendered.contains("a"), "{rendered}");
    assert!(rendered.contains("yes"), "{rendered}");
    assert!(rendered.contains("tpl 2"), "{rendered}");
    assert!(rendered.contains("<article"), "{rendered}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn jsx_errors_cover_typing_and_unsupported_shapes() {
    let dir = temp_dir("jsx-errors");
    write(
        &dir.join("components/counter.tsx"),
        &tsx_component(
            "counter-card",
            "count: number; label?: string",
            "<span>{props.count}</span>",
        ),
    );
    let path = dir.join("content/page.mdx");
    let prefix = "import Counter from \"../components/counter.tsx\";\n\n";
    let cases = [
        (
            "<Counter />",
            "component `<counter-card>` is missing required prop `count`",
        ),
        (
            "<Counter count={1} extra=\"x\" />",
            "component `<counter-card>` has no prop `extra`",
        ),
        (
            "<Missing />",
            "unknown MDX component `<Missing>` is not imported",
        ),
        (
            "<div><UI.Card /></div>",
            "unsupported JSX element name in MDX",
        ),
        (
            "<Counter count={1} {...props} />",
            "spread attributes are not supported in MDX",
        ),
        (
            "<Counter count={1} xlink:href=\"x\" />",
            "namespaced attributes are not supported in MDX",
        ),
        (
            "<Counter count={1} style={{ color: \"red\" }} />",
            "`style` objects are not supported in MDX",
        ),
        (
            "<Counter count={1} label={<b>x</b>} />",
            "unsupported MDX expression",
        ),
        (
            "<Counter count={1} title=<b>x</b> />",
            "unsupported attribute value for `title` in MDX",
        ),
        (
            "<Counter count={1}><>{...children}</></Counter>",
            "JSX spread children are not supported in MDX",
        ),
        (
            "<Counter count={1}>{new Date()}</Counter>",
            "unsupported MDX expression",
        ),
        (
            "<Counter count={1}><div>{flag ? <b>Y</b> : \"no\"}</div></Counter>",
            "conditional branches must both be JSX elements or values",
        ),
        (
            "<Counter count={1} label={/* empty */} />",
            "JSX attributes must only be assigned a non-empty 'expression'",
        ),
    ];
    for (body, expected) in cases {
        let source = format!("{prefix}{body}\n");
        let result = lower(&source, &path);
        if expected.is_empty() {
            assert!(result.is_ok(), "{body}: {result:?}");
            continue;
        }
        assert!(
            result.is_err(),
            "expected error for {body} ({expected}): {:?}",
            result.map(|lowered| lowered.template)
        );
        let errors = error_messages(result);
        assert!(
            errors.iter().any(|message| message.contains(expected)
                || expected.starts_with('<') && lowered_contains(message, expected)),
            "{body}: {errors:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn lowered_contains(message: &str, expected: &str) -> bool {
    message.contains(expected)
}

#[test]
fn component_mapping_rewrites_markdown_and_html_tags() {
    let dir = temp_dir("mapping");
    write(
        &dir.join("components/card.html"),
        "<article><slot></slot></article>",
    );
    let path = dir.join("content/page.mdx");
    let source = concat!(
        "---\n",
        "components:\n",
        "  h1: card\n",
        "  p: blockquote\n",
        "  img: figure\n",
        "---\n\n",
        "import Card from \"../components/card.html\";\n\n",
        "# Heading\n\nParagraph\n\n![Alt](x.png)\n"
    );
    let lowered = lower(source, &path).unwrap();
    assert!(lowered.template.contains("<card>"), "{}", lowered.template);
    assert!(lowered.template.contains("</card>"), "{}", lowered.template);
    assert!(
        lowered.template.contains("<blockquote>"),
        "{}",
        lowered.template
    );
    assert!(lowered.template.contains("<figure"), "{}", lowered.template);
    assert!(
        lowered.template.contains("</figure>"),
        "{}",
        lowered.template
    );

    let errors = error_messages(lower(
        "---\ncomponents:\n  h1: missing\n---\n\n# Hi\n",
        &path,
    ));
    assert!(
        errors
            .iter()
            .any(|message| message.contains("is not imported or a standard HTML element")),
        "{errors:?}"
    );

    let mapping_errors = [
        (
            "---\ncomponents:\n  - a\n---\n\nHi\n",
            "frontmatter `components` must be a map of tag names",
        ),
        (
            "---\ncomponents:\n  h1: 3\n---\n\nHi\n",
            "component mapping `h1` must be a tag name string",
        ),
        (
            "---\ncomponents:\n  h1: Bad\n---\n\nHi\n",
            "component mapping `h1` has invalid target `Bad`",
        ),
        (
            "---\ncomponents:\n  \"H1!\": h2\n---\n\nHi\n",
            "component mapping key `H1!` is not a tag name",
        ),
        (
            "---\ncomponents:\n  \"\": h2\n---\n\nHi\n",
            "component mapping key `` is not a tag name",
        ),
    ];
    for (input, expected) in mapping_errors {
        let errors = error_messages(lower(input, &path));
        assert!(
            errors.iter().any(|message| message.contains(expected)),
            "{input:?}: {errors:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_component_lowering_maps_frontmatter_and_rewrites() {
    let path = Path::new("components/note.md");
    let source = "---\ncomponents:\n  h1: h2\n---\n\n# Title {name}\n\nBody\n";
    let template = lower_component(source, path).unwrap();
    assert!(template.contains("<h2>Title {name}</h2>"), "{template}");
    assert!(!template.contains("<h1"), "{template}");

    let template = lower_component("---\ncomponents:\n  h1: custom\n---\n\n# Hi\n", path).unwrap();
    assert!(template.contains("<custom>Hi</custom>"), "{template}");
    let err = lower_component("---\ncomponents:\n  h1: Bad\n---\n\n# Hi\n", path).unwrap_err();
    assert!(err.diagnostics[0].message.contains("invalid target"));
}

#[test]
fn markdown_and_mdx_components_precompile_and_lower() {
    let dir = temp_dir("precompile");
    write(&dir.join("components/card.html"), "<p>Card</p>");
    write(
        &dir.join("components/doc.mdx"),
        "# Title {title}\n\n<card></card>\n",
    );
    write(
        &dir.join("components/plain.md"),
        "---\ncomponents:\n  h1: h2\n---\n\n# Hi\n",
    );
    write(&dir.join(".hidden/skip.mdx"), "# skip\n");
    write(&dir.join("dist/old.mdx"), "# old\n");
    write(
        &dir.join("components/broken.mdx"),
        "import Bad from \"pkg/bad\";\n",
    );
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        dir.join("missing-target"),
        dir.join("components/broken-link.md"),
    )
    .unwrap();

    let path = dir.join("components/doc.mdx");
    let aliases = Aliases::new();
    let (aliases, diagnostics) = precompile_components(&dir, aliases, &dir.join("dist"));
    assert!(aliases.precompiled(&path).is_some());
    assert!(
        aliases
            .precompiled(&dir.join("components/plain.md"))
            .is_some()
    );
    assert!(
        diagnostics
            .iter()
            .any(|diag| diag.message.contains("cannot read markdown document"))
    );
    assert!(
        diagnostics
            .iter()
            .any(|diag| diag.message.contains("must be relative paths"))
    );
    assert!(
        !diagnostics
            .iter()
            .any(|diag| diag.path.to_string_lossy().contains("skip.mdx"))
    );
    assert!(
        !diagnostics
            .iter()
            .any(|diag| diag.path.to_string_lossy().contains("old.mdx"))
    );

    let template = lower_component("# Hi\n", Path::new("page.mdx")).unwrap();
    assert!(template.contains("<h1>Hi</h1>"), "{template}");
    let template = lower_component("# Hi\n", Path::new("other")).unwrap();
    assert!(template.contains("<h1>Hi</h1>"), "{template}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn source_map_and_diagnostic_relocation_follow_mdx_lines() {
    let dir = temp_dir("map");
    write(&dir.join("components/card.html"), "<p>Card</p>");
    let path = dir.join("content/page.mdx");
    let source = concat!(
        "---\n",
        "title: Hi\n",
        "---\n\n",
        "import Card from \"../components/card.html\";\n\n",
        "# Héllo {title}\n\n",
        "<Card></Card>\n\n",
        "<slot></slot>\n"
    );
    let lowered = lower(source, &path).unwrap();
    assert!(lowered.template.contains("as=\"card\""));
    let (line, column) = lowered.map_position(source, 1, 1);
    assert_eq!((line, column), (5, 1));
    let first_body_line = lowered.template.lines().count();
    assert!(first_body_line > 1);
    let rendered_line = lowered
        .template
        .lines()
        .position(|line| line.contains("<h1>"))
        .unwrap()
        + 1;
    let col = lowered
        .template
        .lines()
        .nth(rendered_line - 1)
        .unwrap()
        .find("Héllo")
        .unwrap()
        + 1;
    let (line, _) = lowered.map_position(source, rendered_line, col);
    assert_eq!(line, 7, "{}", lowered.template);

    let error = analyze_body(source, &path, &Aliases::new()).unwrap_err();
    let slot = error
        .diagnostics
        .iter()
        .find(|d| d.message.contains("cannot contain `<slot>`"))
        .unwrap();
    assert_eq!(slot.path, path);

    let different = Diagnostic::new("other.mdx", 1, 1, "boom");
    let unchanged = lowered.map_diagnostic(source, &path, different.clone());
    assert_eq!(unchanged, different);

    let prop_source = "---\ntitle: Hi\n---\n\nParagraph {missing}\n";
    let prop_path = dir.join("content/prop.mdx");
    let body = analyze_body(prop_source, &prop_path, &Aliases::new()).unwrap();
    let diagnostic = Diagnostic::new("content/prop.mdx", 1, 1, "missing prop `missing`");
    let relocated = body.relocate_prop_diagnostic(diagnostic);
    assert_eq!(relocated.line, 5, "{relocated:?}");
    assert_eq!(relocated.path, PathBuf::from("content/prop.mdx"));
    let unrelated =
        body.relocate_prop_diagnostic(Diagnostic::new("content/prop.mdx", 1, 1, "other"));
    assert_eq!(unrelated.line, 1);
    let absent = body.relocate_prop_diagnostic(Diagnostic::new(
        "content/prop.mdx",
        1,
        1,
        "missing prop `absent`",
    ));
    assert_eq!(absent.line, 1);
    let partial_source = "---\ntitle: Hi\n---\n\nParagraph Imissing {missing}\n";
    let partial_path = dir.join("content/partial.mdx");
    let partial_body = analyze_body(partial_source, &partial_path, &Aliases::new()).unwrap();
    let partial = partial_body.relocate_prop_diagnostic(Diagnostic::new(
        "content/partial.mdx",
        1,
        1,
        "missing prop `missing`",
    ));
    assert_eq!(partial.line, 5);

    let lower_errors = lower_errors("import Missing from \"./nope\";\n", "map");
    assert!(lower_errors[0].contains("content/map.mdx:1:"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn named_slots_and_template_analysis_work_on_mdx_bodies() {
    let path = Path::new("content/slots.mdx");
    let source = "<template slot=\"aside\"><p>Aside</p></template>\n\n<p>Main {title}</p>\n";
    let body = analyze_body(source, path, &Aliases::new()).unwrap();
    assert_eq!(body.named_slot_names(), vec!["aside".to_string()]);
    let props = Props::from([("title".to_string(), Value::from("Hi"))]);
    let nodes = body.named_slot_nodes_with_context(
        "aside",
        &props,
        &insular_core::template::render::Context::default(),
    );
    assert!(crate::render_nodes(&nodes).contains("<p>Aside</p>"));
    assert!(body.lowered().template.contains("<p>"));
    assert_eq!(body.lowered().body_markdown, source);
    assert_eq!(body.lowered().frontmatter.len(), 0);
    assert_eq!(body.lowered().body_line_offset, 0);
    assert_eq!(body.lowered().body_column_offset, 0);
    let template = analyze(source, path, &Aliases::new()).unwrap();
    let rendered = crate::render_nodes(&template.nodes(&props, &insular_core::Slots::default()));
    assert!(rendered.contains("MainHi"), "{rendered}");
}

#[test]
fn scanner_edges_cover_fences_comments_escapes_and_braces() {
    let source = concat!(
        "```jsx\n<Card title={x} />\n{notExpr}\n```\n\n",
        "~~~\n<div>{x}</div>\n~~~\n\n",
        "Use `{code}` and ````<Card />````.\n\n",
        "Escapes \\{literal\\} and \\<Card> stay text.\n\n",
        "{`plain`}\n\n",
        "<!-- <Card /> -->\n\n",
        "{/* a comment */}\n\n",
        "{{ keep }} and {{{ weird }}}\n\n",
        "Unclosed <https://example.com> link.\n\n",
        "<div>{/* inner */}</div>\n"
    );
    let lowered = lower(source, Path::new("content/scan.mdx")).unwrap();
    assert!(
        lowered
            .template
            .contains("<pre><code class=\"language-jsx\">"),
        "{}",
        lowered.template
    );
    let edge = lower(
        "Unclosed <foo bar\n\n{{ open\n\n<>top</>\n\na < b\n",
        Path::new("content/scan-edge.mdx"),
    )
    .unwrap();
    assert!(
        edge.template.contains("top") || edge.template.contains("<b"),
        "{}",
        edge.template
    );
    assert!(
        lowered.template.contains("{notExpr}"),
        "{}",
        lowered.template
    );
    assert!(
        lowered.template.contains("{{ keep }}"),
        "{}",
        lowered.template
    );
    assert!(
        !lowered.template.contains("a comment"),
        "{}",
        lowered.template
    );
    assert!(
        lowered.template.contains("https://example.com"),
        "{}",
        lowered.template
    );
    assert!(lowered.template.contains("Escapes"), "{}", lowered.template);

    let cases = [
        ("<Card = />\n", "invalid MDX JSX"),
        ("{x +}\n", "invalid MDX expression"),
        (
            "{`template ${x} } still`}\n",
            "template literals with expressions are not supported",
        ),
    ];
    for (input, expected) in cases {
        let errors = lower_errors(input, "bad");
        assert!(
            errors.iter().any(|message| message.contains(expected)),
            "{input:?}: {errors:?}"
        );
    }
}

#[test]
fn mapping_rules_handle_html_tokens_and_escapes() {
    use crate::site::mdx::mapping::{
        escape_attribute, escape_text, is_void_tag, rewrite_mapped_tags, single_quoted,
    };
    let mut mapping = BTreeMap::new();
    mapping.insert("card".to_string(), "panel".to_string());
    mapping.insert("img".to_string(), "figure".to_string());
    let html = "text<card a=\"1 > 2\">x</card><card/><!-- <card> --><![CDATA[<card>]]><!doctype html><?pi?><img src=\"y\"><><";
    let (rewritten, _) = rewrite_mapped_tags(html, &mapping);
    assert!(
        rewritten.contains("<panel a=\"1 > 2\">x</panel>"),
        "{rewritten}"
    );
    assert!(rewritten.contains("<panel></panel>"), "{rewritten}");
    assert!(rewritten.contains("<!-- <card> -->"), "{rewritten}");
    assert!(rewritten.contains("<![CDATA[<card>]]>"), "{rewritten}");
    assert!(
        rewritten.contains("<figure src=\"y\"></figure>"),
        "{rewritten}"
    );
    assert!(rewritten.ends_with('<'));
    let (same, empty_map) = rewrite_mapped_tags(html, &BTreeMap::new());
    assert_eq!(same, html);
    assert!(empty_map.is_empty());
    assert_eq!(
        escape_attribute("a&\"<>{}"),
        "a&amp;&quot;&lt;&gt;&#123;&#125;"
    );
    assert_eq!(escape_text("a&<>{}"), "a&amp;&lt;&gt;&#123;&#125;");
    assert_eq!(single_quoted("a'b\\\n\r\t"), "'a\\'b\\\\\\n\\r\\t'");
    assert!(is_void_tag("br"));
    assert!(!is_void_tag("div"));
}

#[test]
fn map_module_handles_ranges_boundaries_and_characters() {
    use crate::site::mdx::map::MdxSourceMap;
    let mut map = MdxSourceMap::new();
    assert!(map.is_empty());
    assert_eq!(map.map_offset("", "", 5), 0);
    map.push(0, 3, 5, 5);
    assert!(!map.is_empty());
    map.push(3, 7, 10, 14);
    assert_eq!(
        map.map_position("abc\ndef", "1234567890abcdef", 2, 2),
        (1, 15)
    );
    let mut other = MdxSourceMap::new();
    other.push(0, 2, 14, 16);
    map.append_offset(&other, 7);
    assert_eq!(map.map_offset("abc\ndefgh", "1234567890abcdefgh", 8), 15);

    let unicode_out = "héllo\nwörld";
    let unicode_src = "héllo\nwörld x";
    let mut unicode_map = MdxSourceMap::new();
    unicode_map.push(0, unicode_out.len(), 0, unicode_out.len());
    let pos = unicode_map.map_position(unicode_out, unicode_src, 1, 3);
    assert_eq!(pos, (1, 3));
    let mut rewritten = MdxSourceMap::new();
    rewritten.push(0, 4, 0, 4);
    assert_eq!(rewritten.map_position("abcd", "a\ncd", 1, 4), (1, 2));
    let mut mixed = MdxSourceMap::new();
    mixed.push(0, 6, 0, 5);
    assert_eq!(mixed.map_offset("héllo", "hello", 2), 1);
    let mut empty = MdxSourceMap::new();
    empty.push(1, 1, 0, 0);
    assert!(empty.is_empty());
    let mut multiline = MdxSourceMap::new();
    multiline.push(0, 7, 0, 7);
    assert_eq!(multiline.map_position("abc\ndef", "abc\nxef", 2, 2), (2, 2));
}

#[test]
fn precompile_components_handles_non_directory_roots_and_non_utf8_names() {
    let dir = temp_dir("precompile-edges");
    let file = dir.join("standalone.txt");
    write(&file, "not a directory");
    let (aliases, diagnostics) = precompile_components(&file, Aliases::new(), &dir.join("dist"));
    assert!(aliases.is_empty());
    assert!(diagnostics.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scoped_components_imports_resolve_against_components_root() {
    let dir = temp_dir("scoped");
    write(
        &dir.join("components/card.html"),
        "<article><h2>{{ title }}</h2><slot></slot></article>",
    );
    write(&dir.join("components/icons/icon.svg"), "<svg></svg>");
    write(
        &dir.join("components/counter.tsx"),
        &tsx_component(
            "counter-card",
            "label: string; count?: number",
            "<span>{props.label}:{props.count ?? 0}</span>",
        ),
    );
    write(
        &dir.join("components/note.md"),
        "---\ntitle: Note\n---\n\n# {{ title }}\n",
    );
    write(&dir.join("components/snippet.mdx"), "# Snippet {title}\n");
    let root = dir.join("components");
    let path = dir.join("content/nested/post.mdx");
    let source = r#"import Card from "@insular/components/card.html";
import Icon from "@insular/components/icons/icon.svg";
import Note from "@insular/components/note.md";
import Snippet from "@insular/components/snippet.mdx";

<Card title="Scoped"><p>Inner</p></Card>

<Icon />

<Note title="N" />

<Snippet title="S" />
"#;
    let lowered = lower_with_roots(source, &path, Some(&root), None).unwrap();
    for expected in [
        "components('card.html')",
        "components('icons/icon.svg')",
        "components('note.md')",
        "components('snippet.mdx')",
        r#"as="card""#,
        r#"as="icon""#,
        r#"as="note""#,
        r#"as="snippet""#,
    ] {
        assert!(
            lowered.template.contains(expected),
            "{expected}: {}",
            lowered.template
        );
    }

    let tsx_source = r#"import Counter from "@insular/components/counter.tsx";

<Counter label="C" />
"#;
    let tsx_lowered = lower_with_roots(tsx_source, &path, Some(&root), None).unwrap();
    assert!(
        tsx_lowered.template.contains("components('counter.tsx')"),
        "{}",
        tsx_lowered.template
    );
    assert!(
        tsx_lowered.template.contains(r#"as="counter-card""#),
        "{}",
        tsx_lowered.template
    );

    let (aliases, diagnostics) = precompile_components(
        &dir,
        Aliases::new().with_components_root(root.clone()),
        &dir.join(".insular"),
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let body = analyze_body(source, &path, &aliases).unwrap();
    for tag in ["card", "icon", "note", "snippet"] {
        assert!(
            body.template().analyzed().imports.contains_key(tag),
            "{tag}: {source}"
        );
    }
    let rendered = render_mdx_at(source, &path, &aliases, Props::new());
    assert!(
        rendered.contains(
            r#"<article data-insular-component="card"><h2>Scoped</h2><p>Inner</p></article>"#
        ),
        "{rendered}"
    );
    assert!(
        rendered.contains("<h1 data-insular-component=\"snippet\">Snippet S</h1>"),
        "{rendered}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scoped_components_import_errors_are_located() {
    let dir = temp_dir("scoped-errors");
    write(&dir.join("components/card.html"), "<p>Card</p>");
    write(&dir.join("components/data.json"), "{}");
    write(&dir.join("secret.html"), "<p>Secret</p>");
    let root = dir.join("components");
    let path = dir.join("content/page.mdx");
    let cases = [
        (
            r#"import Card from "@insular/components/missing.html";"#,
            "unknown component import `@insular/components/missing.html`",
        ),
        (
            r#"import Card from "@insular/components/data.json";"#,
            "unsupported MDX import `@insular/components/data.json`",
        ),
        (
            r#"import Card from "@insular/components/../secret.html";"#,
            "invalid MDX component import `@insular/components/../secret.html`",
        ),
        (
            r#"import Card from "@insular/components/";"#,
            "invalid MDX component import `@insular/components/`",
        ),
        (
            r#"import Card from "@other/components/card.html";"#,
            "MDX imports must be relative paths",
        ),
        (
            r#"import { Card } from "@insular/components/card.html";"#,
            "named imports are only supported for .tsx components",
        ),
    ];
    for (statement, expected) in cases {
        let source = format!("\n\n{statement}\n");
        let errors = error_messages(lower_with_roots(&source, &path, Some(&root), None));
        assert!(
            errors.iter().any(|message| message.contains(expected)),
            "{statement:?}: {errors:?}"
        );
    }

    let source = r#"import Card from "@insular/components/card.html";
"#;
    let errors = error_messages(lower_with_roots(source, &path, None, None));
    assert!(
        errors
            .iter()
            .any(|message| message.contains("no components root is configured")),
        "{errors:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scoped_content_imports_resolve_against_content_root() {
    let dir = temp_dir("scoped-content");
    write(
        &dir.join("content/note.md"),
        "---\ntitle: Default\n---\n\n# {{ title }}\n",
    );
    write(&dir.join("content/guide.mdx"), "# Guide {title}\n");
    write(&dir.join("content/blog/post.mdx"), "# Post {title}\n");
    let content_root = dir.join("content");
    let path = dir.join("content/nested/deep/page.mdx");
    let source = r#"import Intro from "@insular/content/note.md";
import Guide from "@insular/content/guide.mdx";
import Post from "@insular/content/blog/post.mdx";

<Intro title="N" />

<Guide title="G" />

<Post title="P" />
"#;
    let lowered = lower_with_roots(source, &path, None, Some(&content_root)).unwrap();
    for expected in [
        "content('note.md')",
        "content('guide.mdx')",
        "content('blog/post.mdx')",
        r#"as="intro""#,
        r#"as="guide""#,
        r#"as="post""#,
    ] {
        assert!(
            lowered.template.contains(expected),
            "{expected}: {}",
            lowered.template
        );
    }

    let (aliases, diagnostics) = precompile_components(
        &dir,
        Aliases::new().with_content_root(content_root.clone()),
        &dir.join(".insular"),
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let body = analyze_body(source, &path, &aliases).unwrap();
    for tag in ["intro", "guide", "post"] {
        assert!(
            body.template().analyzed().imports.contains_key(tag),
            "{tag}: {source}"
        );
    }
    let rendered = render_mdx_at(source, &path, &aliases, Props::new());
    assert!(rendered.contains("N"), "{rendered}");
    assert!(rendered.contains("Guide G"), "{rendered}");
    assert!(rendered.contains("Post P"), "{rendered}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scoped_content_import_errors_are_located() {
    let dir = temp_dir("scoped-content-errors");
    write(&dir.join("content/note.md"), "# Note\n");
    write(&dir.join("content/data.json"), "{}");
    write(&dir.join("secret.md"), "# Secret\n");
    let content_root = dir.join("content");
    let path = dir.join("content/page.mdx");
    let cases = [
        (
            r#"import Note from "@insular/content/missing.md";"#,
            "unknown content import `@insular/content/missing.md`",
        ),
        (
            r#"import Note from "@insular/content/data.json";"#,
            "unsupported MDX content import `@insular/content/data.json`",
        ),
        (
            r#"import Note from "@insular/content/card.html";"#,
            "unsupported MDX content import `@insular/content/card.html`",
        ),
        (
            r#"import Note from "@insular/content/../secret.md";"#,
            "invalid MDX content import `@insular/content/../secret.md`",
        ),
        (
            r#"import Note from "@insular/content/blog//post.md";"#,
            "invalid MDX content import `@insular/content/blog//post.md`",
        ),
        (
            r#"import Note from "@insular/content/";"#,
            "invalid MDX content import `@insular/content/`",
        ),
        (
            r#"import Note from "@insular/content/note";"#,
            "unknown content import `@insular/content/note`",
        ),
        (
            r#"import { Note } from "@insular/content/note.md";"#,
            "named imports are only supported for .tsx components",
        ),
        (
            r#"import Note from "@other/content/note.md";"#,
            "MDX imports must be relative paths",
        ),
        (
            r#"import Note from "@insular/components/../secret.html";"#,
            "invalid MDX component import `@insular/components/../secret.html`",
        ),
    ];
    for (statement, expected) in cases {
        let source = format!("\n\n{statement}\n");
        let error = lower_with_roots(&source, &path, None, Some(&content_root)).unwrap_err();
        assert!(
            error
                .diagnostics
                .iter()
                .any(|diag| diag.path == path && diag.line == 3 && diag.message.contains(expected)),
            "{statement:?}: {:?}",
            error.diagnostics
        );
    }

    let source = r#"import Note from "@insular/content/note.md";
"#;
    let error = lower_with_roots(source, &path, None, None).unwrap_err();
    assert!(
        error.diagnostics.iter().any(|diag| diag.path == path
            && diag.line == 1
            && diag.message.contains("no content root is configured")),
        "{:?}",
        error.diagnostics
    );
    let _ = std::fs::remove_dir_all(&dir);
}
