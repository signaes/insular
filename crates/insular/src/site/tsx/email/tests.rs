use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::*;

const BUILTINS: &[&str] = &[
    "email-container",
    "email-section",
    "email-text",
    "email-button",
];

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(name: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "insular-email-tsx-{}-{name}-{n}",
        std::process::id()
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

fn compile(source: &str) -> Result<CompiledEmailTsx, Vec<Diagnostic>> {
    compile_email_tsx(source, Path::new("emails/mail.tsx"), BUILTINS)
}

fn diagnostics(source: &str) -> Vec<Diagnostic> {
    compile(source).expect_err("source should fail")
}

fn assert_located(diagnostic: &Diagnostic, expected: &str) {
    assert!(
        diagnostic.message.contains(expected),
        "expected `{expected}` in {diagnostic:?}"
    );
    assert!(
        diagnostic.line >= 1 && diagnostic.column >= 1,
        "{diagnostic:?}"
    );
}

#[test]
fn compiles_builtin_imports_direct_tags_props_conditionals_lists_and_slots() {
    let source = r#"
import { defineEmail, EmailButton, "EmailText" as Text } from "@insular/email";
export type Props = { name: string; items: string[]; show: boolean };
const render = ({ props }: { props: Props }) => (
  <>
    <email-container>
      <Text>Hi {props.name}</Text>
      <EmailButton href="https://example.com">Go</EmailButton>
      {props.show ? <email-text>Shown</email-text> : null}
      <ul>{props.items.map((item, index) => <li data-index={index}>{item}</li>)}</ul>
      <slot />
    </email-container>
    <template slot="footer"><p>Footer</p></template>
  </>
);
export const Mail = defineEmail<Props>({ name: "welcome-email", render });
export default Mail;
"#;
    let compiled = compile(source).expect("valid template");
    assert_eq!(compiled.components.len(), 0);
    let template = &compiled.template;
    assert!(
        template.contains(r#"<link rel="insular-import" href="email-container">"#),
        "{template}"
    );
    assert!(
        template.contains(r#"<link rel="insular-import" href="email-button">"#),
        "{template}"
    );
    assert!(template.contains("<email-container>"), "{template}");
    assert!(
        template.contains("<email-text>Hi {{ name }}</email-text>"),
        "{template}"
    );
    assert!(
        template.contains(r#"<email-button href="https://example.com">Go</email-button>"#),
        "{template}"
    );
    assert!(template.contains(":if=\""), "{template}");
    assert!(
        template.contains(r#":each="(item, index) in items""#),
        "{template}"
    );
    assert!(
        template.contains("data-index=\"{{ index }}\""),
        "{template}"
    );
    assert!(template.contains("<slot>"), "{template}");
    assert!(
        template.contains(r#"<template slot="footer"><p>Footer</p></template>"#),
        "{template}"
    );
    assert!(!template.contains("EmailButton"), "{template}");
    assert!(!template.contains("defineEmail"), "{template}");
}

#[test]
fn compiles_block_body_expression_statement_render() {
    let source = r#"
import { defineEmail } from "@insular/email";
export const Mail = defineEmail({
  name: "mail",
  render: () => { <p>ok</p>; },
});
"#;
    let compiled = compile(source).expect("block expression statement render");
    assert!(
        compiled.template.contains("<p>ok</p>"),
        "{}",
        compiled.template
    );
}

#[test]
fn compiles_local_tsx_html_and_json_imports() {
    let dir = temp_dir("local");
    let card = write(
        &dir,
        "card.tsx",
        r#"
import { defineEmail } from "@insular/email";
export type Props = { title: string };
export const Card = defineEmail<Props>({
  name: "email-card",
  render: ({ props }: { props: Props }) => (
    <email-section>
      <email-text>{props.title}</email-text>
      <slot />
    </email-section>
  ),
});
export default Card;
"#,
    );
    write(&dir, "footer.html", "<footer><p>{{ label }}</p></footer>");
    write(&dir, "data.json", r#"{"title":"Hello"}"#);
    let main = write(
        &dir,
        "main.tsx",
        r#"
import { defineEmail } from "@insular/email";
import Card from "./card";
import Footer from "./footer.html";
import data from "./data.json";
const render = ({ props }: { props: { title: string; label: string } }) => (
  <email-container>
    <Card title={props.title}><email-text>Body</email-text></Card>
    <Footer label={data.title} />
    <Card title={props.label} />
  </email-container>
);
export const Mail = defineEmail({ name: "mail", render });
export default Mail;
"#,
    );
    let source = std::fs::read_to_string(&main).expect("source");
    let compiled = compile_email_tsx(&source, &main, BUILTINS).expect("valid local composition");
    assert!(
        compiled
            .template
            .contains("<email-card title=\"{{ title }}\">")
    );
    assert!(
        compiled
            .template
            .contains("<footer label=\"{{ 'Hello' }}\">"),
        "{}",
        compiled.template
    );
    assert_eq!(compiled.components.len(), 1);
    let (path, template) = compiled.components.iter().next().expect("card template");
    assert!(path.ends_with("card.tsx"), "{}", path.display());
    assert!(template.contains("<email-section>"), "{template}");
    assert!(
        template.contains("<email-text>{{ title }}</email-text>"),
        "{template}"
    );
    assert!(template.contains("<slot>"), "{template}");
    assert!(card.is_file());
}

#[test]
fn compiles_nested_local_components_and_deduplicates_imports() {
    let dir = temp_dir("nested");
    write(
        &dir,
        "leaf.tsx",
        r#"
import { defineEmail } from "@insular/email";
export const Leaf = defineEmail({
  name: "leaf",
  render: () => <email-text>Leaf</email-text>,
});
export default Leaf;
"#,
    );
    write(
        &dir,
        "branch.tsx",
        r#"
import { defineEmail } from "@insular/email";
import Leaf from "./leaf.tsx";
export const Branch = defineEmail({
  name: "branch",
  render: () => <email-section><Leaf /></email-section>,
});
export default Branch;
"#,
    );
    let main = write(
        &dir,
        "main.tsx",
        r#"
import { defineEmail } from "@insular/email";
import Branch from "./branch.tsx";
import Other from "./branch";
const render = () => <email-container><Branch /><Other /></email-container>;
export const Mail = defineEmail({ name: "mail", render });
export default Mail;
"#,
    );
    let source = std::fs::read_to_string(&main).expect("source");
    let compiled = compile_email_tsx(&source, &main, BUILTINS).expect("nested local components");
    assert_eq!(compiled.components.len(), 2);
    assert!(
        compiled
            .components
            .keys()
            .any(|path| path.ends_with("leaf.tsx"))
    );
    assert!(
        compiled
            .components
            .keys()
            .any(|path| path.ends_with("branch.tsx"))
    );
}

#[test]
fn reports_descriptor_and_options_diagnostics_in_one_pass() {
    let cases: &[(&str, &str)] = &[
        (
            "export const X = 1;",
            "no exported defineEmail component found",
        ),
        (
            "export const X = defineEmail(1);",
            "defineEmail options must be an object literal",
        ),
        (
            "const extra = {}; export const X = defineEmail({ ...extra, name: \"a\", render: () => <p>x</p> });",
            "spread properties are not supported in defineEmail options",
        ),
        (
            "const name = \"a\"; export const X = defineEmail({ [name]: 1, name: \"a\", render: () => <p>x</p> });",
            "unsupported defineEmail option key",
        ),
        (
            "const value = \"a\"; export const X = defineEmail({ name: value, render: () => <p>x</p> });",
            "requires a static string name",
        ),
        (
            "export const X = defineEmail({ name: \"Bad_Name\", render: () => <p>x</p> });",
            "must use lowercase letters, digits and hyphens",
        ),
        (
            "export const X = defineEmail({ render: () => <p>x</p> });",
            "defineEmail requires a static name",
        ),
        (
            "export const X = defineEmail({ name: \"a\" });",
            "defineEmail requires render",
        ),
        (
            "export const X = defineEmail({ name: \"a\", render: missing });",
            "render `missing` not found",
        ),
        (
            "const render = 1; export const X = defineEmail({ name: \"a\", render });",
            "render must be a function",
        ),
        (
            "export const X = defineEmail({ name: \"a\", state: 1, render: () => <p>x</p> });",
            "does not support `state`",
        ),
        (
            "export const X = defineEmail({ name: \"a\", transitions: {}, render: () => <p>x</p> });",
            "does not support `transitions`",
        ),
        (
            "export const X = defineEmail({ name: \"a\", lifecycle: {}, render: () => <p>x</p> });",
            "does not support `lifecycle`",
        ),
        (
            "export const X = defineEmail({ name: \"a\", events: {}, render: () => <p>x</p> });",
            "does not support `events`",
        ),
        (
            "export const X = defineEmail({ name: \"a\", extra: 1, render: () => <p>x</p> });",
            "unknown defineEmail option `extra`",
        ),
    ];
    for (source, expected) in cases {
        let diagnostics = diagnostics(source);
        assert!(
            diagnostics.iter().any(|d| d.message.contains(expected)),
            "case {expected}: {diagnostics:?}"
        );
        assert!(
            diagnostics.iter().all(|d| d.line >= 1 && d.column >= 1),
            "{diagnostics:?}"
        );
    }
}

#[test]
fn reports_import_diagnostics_with_locations() {
    let dir = temp_dir("imports");
    write(
        &dir,
        "card.tsx",
        "import { defineEmail } from \"@insular/email\";\nexport const Card = defineEmail({ name: \"card\", render: () => <p>x</p> });\nexport default Card;\n",
    );
    write(&dir, "bad.json", "{not json");
    let cases: &[(&str, &str)] = &[
        (
            "import \"@insular/email\";",
            "must name `defineEmail` or a built-in",
        ),
        (
            "import Email from \"@insular/email\";",
            "default import from `@insular/email` is not supported",
        ),
        (
            "import * as mail from \"@insular/email\";",
            "namespace import from `@insular/email` is not supported",
        ),
        (
            "import { Nope } from \"@insular/email\";",
            "`Nope` is not exported from `@insular/email`",
        ),
        ("import x from \"lodash\";", "bare package specifiers"),
        (
            "import x from \"@insular/runtime\";",
            "`@insular/runtime` is not supported in email TSX",
        ),
        (
            "import x from \"node_modules/pkg\";",
            "imports from node_modules",
        ),
        (
            "import x from \"/absolute.tsx\";",
            "not allowed in email TSX",
        ),
        (
            "import x from \"./node_modules/pkg.tsx\";",
            "resolves inside node_modules",
        ),
        (
            "import x from \"./style.css\";",
            "relative imports must be .tsx, .html, or .json",
        ),
        (
            "import x from \"./missing.tsx\";",
            "cannot resolve relative import `./missing.tsx`",
        ),
        (
            "import x from \"./missing\";",
            "cannot resolve relative import `./missing`",
        ),
        (
            "import d from \"./missing.json\";",
            "cannot read JSON import",
        ),
        (
            "import d from \"./bad.json\";",
            "invalid JSON import `./bad.json`",
        ),
        (
            "import type Card from \"./card.tsx\";",
            "type-only component import",
        ),
        (
            "import \"./card.tsx\";",
            "component import `./card.tsx` must use a default import",
        ),
        (
            "import { card } from \"./card.tsx\";",
            "component import `./card.tsx` must use a default import",
        ),
        (
            "export { x } from \"./card.tsx\";",
            "re-exports are not supported in email TSX",
        ),
        (
            "export * from \"./card.tsx\";",
            "re-exports are not supported in email TSX",
        ),
    ];
    for (prefix, expected) in cases {
        let source = format!(
            "{prefix}\nconst render = () => <p>x</p>;\nexport const X = defineEmail({{ name: \"a\", render }});"
        );
        let path = dir.join("mail.tsx");
        let diagnostics = compile_email_tsx(&source, &path, BUILTINS)
            .expect_err("invalid import should fail")
            .into_iter()
            .next()
            .expect("diagnostic");
        assert_located(&diagnostics, expected);
        let _ = &diagnostics.path;
    }
}

#[test]
fn reports_jsx_tag_and_attribute_diagnostics_with_locations() {
    let cases: &[(&str, &str)] = &[
        (
            "<script>alert(1)</script>",
            "`<script>` is not allowed in email TSX",
        ),
        (
            "<button>Go</button>",
            "`<button>` is not allowed in email TSX",
        ),
        (
            "<iframe></iframe>",
            "`<iframe>` is not allowed in email TSX",
        ),
        ("<svg></svg>", "`<svg>` is not allowed in email TSX"),
        (
            "<email-missing />",
            "unknown email component `<email-missing>`",
        ),
        ("<widget />", "tag `<widget>` is not supported in email TSX"),
        ("<Missing />", "component tag `<Missing>` is not imported"),
        ("<Ui.Button />", "unsupported JSX element name in email TSX"),
        (
            "<div {...rest} />",
            "spread attributes are not supported in email TSX",
        ),
        (
            "<div xlink:href=\"x\" />",
            "namespaced attributes are not supported in email TSX",
        ),
        (
            "<div island=\"x\" />",
            "islands are not supported in email TSX",
        ),
        (
            "<div salt={{ click: \"go\" }} />",
            "salt bindings are not supported in email TSX",
        ),
        (
            "<div bridge={{ target: \"#x\" }} />",
            "bridge bindings are not supported in email TSX",
        ),
        (
            "<div data-insular-component=\"x\" />",
            "insular runtime attributes are not supported in email TSX",
        ),
        (
            "<div onClick={() => 1} />",
            "event handler attributes are not supported in email TSX",
        ),
        (
            "<div style={{ color: \"red\" }} />",
            "`style` objects are not supported",
        ),
        (
            "<p>{props.items.filter(Boolean)}</p>",
            "only .map() calls are supported",
        ),
    ];
    for (jsx, expected) in cases {
        let source = format!(
            "const render = ({{ props }}: any) => {jsx};\nexport const X = defineEmail({{ name: \"a\", render }});"
        );
        let diagnostics = diagnostics(&source);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains(expected)),
            "case {jsx}: expected `{expected}` in {diagnostics:?}"
        );
        let diagnostic = diagnostics
            .iter()
            .find(|diagnostic| diagnostic.message.contains(expected))
            .expect("expected diagnostic");
        assert_located(diagnostic, expected);
    }
}

#[test]
fn accepts_safe_markup_fragments_conditionals_and_map_forms() {
    let source = r#"
import { defineEmail } from "@insular/email";
const render = ({ props }: any) => {
  const item = props.item;
  return (
    <table role="presentation">
      <tbody>
        <tr>
          <td>
            {props.show ? <span>yes</span> : null}
            {props.ok && <strong>{item ?? "none"}</strong>}
            {props.items.map((entry) => (
              <tr data-v={entry}><td>{entry}</td></tr>
            ))}
            {props.items.map((entry) => {
              return <li>{entry}</li>;
            })}
          </td>
        </tr>
      </tbody>
    </table>
  );
};
export const Mail = defineEmail({ name: "mail", render });
"#;
    let compiled = compile(source).expect("safe markup");
    assert!(compiled.template.contains("<table role=\"presentation\">"));
    assert!(compiled.template.contains("yes"), "{}", compiled.template);
    assert!(compiled.template.contains(":each="));
    assert!(
        compiled.template.contains(":each=\"entry in items\""),
        "{}",
        compiled.template
    );
    assert!(
        compiled.template.contains("{{ entry }}"),
        "{}",
        compiled.template
    );
}

#[test]
fn reports_parse_errors_with_locations() {
    let diagnostics =
        diagnostics("export const X = defineEmail({ name: \"a\", render: () => <p>; });");
    assert!(!diagnostics.is_empty());
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| diagnostic.message.starts_with("TSX parse error: ")),
        "{diagnostics:?}"
    );
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| diagnostic.line >= 1 && diagnostic.column >= 1),
        "{diagnostics:?}"
    );
}

#[test]
fn propagates_child_diagnostics_and_cycles() {
    let dir = temp_dir("children");
    write(
        &dir,
        "bad.tsx",
        "import { defineEmail } from \"@insular/email\";\nexport const Bad = defineEmail({ name: \"bad\", render: () => <button>Bad</button> });\nexport default Bad;\n",
    );
    let main = write(
        &dir,
        "main.tsx",
        "import { defineEmail } from \"@insular/email\";\nimport Bad from \"./bad.tsx\";\nconst render = () => <email-container><Bad /></email-container>;\nexport const Mail = defineEmail({ name: \"mail\", render });\n",
    );
    let source = std::fs::read_to_string(&main).expect("source");
    let diagnostics =
        compile_email_tsx(&source, &main, BUILTINS).expect_err("child error should fail");
    assert!(
        diagnostics
            .iter()
            .any(|d| d.path.ends_with("bad.tsx") && d.message.contains("`<button>`")),
        "{diagnostics:?}"
    );

    write(
        &dir,
        "a.tsx",
        "import { defineEmail } from \"@insular/email\";\nimport B from \"./b.tsx\";\nexport const A = defineEmail({ name: \"a\", render: () => <email-container><B /></email-container> });\nexport default A;\n",
    );
    write(
        &dir,
        "b.tsx",
        "import { defineEmail } from \"@insular/email\";\nimport A from \"./a.tsx\";\nexport const B = defineEmail({ name: \"b\", render: () => <email-container><A /></email-container> });\nexport default B;\n",
    );
    let a = dir.join("a.tsx");
    let a_source = std::fs::read_to_string(&a).expect("source");
    let cycle = compile_email_tsx(&a_source, &a, BUILTINS).expect_err("cycle should fail");
    assert!(
        cycle
            .iter()
            .any(|d| d.message.contains("cyclic TSX email component import")),
        "{cycle:?}"
    );
}

#[test]
fn reports_unreadable_child_import_and_child_descriptor_error() {
    let dir = temp_dir("unreadable");
    let broken = dir.join("broken.tsx");
    std::fs::write(&broken, [0xffu8, 0xfeu8]).expect("invalid utf8");
    let main = write(
        &dir,
        "main.tsx",
        "import { defineEmail } from \"@insular/email\";\nimport Broken from \"./broken.tsx\";\nconst render = () => <email-container><Broken /></email-container>;\nexport const Mail = defineEmail({ name: \"mail\", render });\n",
    );
    let source = std::fs::read_to_string(&main).expect("source");
    let diagnostics =
        compile_email_tsx(&source, &main, BUILTINS).expect_err("unreadable child should fail");
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("cannot read component import")),
        "{diagnostics:?}"
    );

    write(
        &dir,
        "component.tsx",
        "export const C = defineComponent({ name: \"c\", render: () => <p>x</p> });\nexport default C;\n",
    );
    let main2 = write(
        &dir,
        "main2.tsx",
        "import { defineEmail } from \"@insular/email\";\nimport C from \"./component.tsx\";\nconst render = () => <email-container><C /></email-container>;\nexport const Mail = defineEmail({ name: \"mail\", render });\n",
    );
    let source2 = std::fs::read_to_string(&main2).expect("source");
    let child =
        compile_email_tsx(&source2, &main2, BUILTINS).expect_err("child descriptor should fail");
    assert!(
        child
            .iter()
            .any(|d| d.path.ends_with("component.tsx")
                && d.message.contains("no exported defineEmail")),
        "{child:?}"
    );
}

#[test]
fn checks_child_props_in_email_mode() {
    let dir = temp_dir("props");
    write(
        &dir,
        "card.tsx",
        r#"
import { defineEmail } from "@insular/email";
export type Props = { title: string };
export const Card = defineEmail<Props>({
  name: "card",
  render: ({ props }: { props: Props }) => <email-text>{props.title}</email-text>,
});
export default Card;
"#,
    );
    let main = write(
        &dir,
        "main.tsx",
        r#"
import { defineEmail } from "@insular/email";
import Card from "./card.tsx";
const render = () => <email-container><Card extra="x" /></email-container>;
export const Mail = defineEmail({ name: "mail", render });
export default Mail;
"#,
    );
    let source = std::fs::read_to_string(&main).expect("source");
    let diagnostics = compile_email_tsx(&source, &main, BUILTINS).expect_err("props should fail");
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("missing required prop `title`")),
        "{diagnostics:?}"
    );
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("unknown prop `extra`")),
        "{diagnostics:?}"
    );
}

#[test]
fn builtin_export_names_follow_tag_names() {
    assert_eq!(builtin_export_name("email-button"), "EmailButton");
    assert_eq!(builtin_export_name("email-container"), "EmailContainer");
    assert!(is_builtin_export("EmailButton", BUILTINS));
    assert!(!is_builtin_export("EmailMissing", BUILTINS));
}

#[test]
fn accepts_named_builtin_and_runtime_rejection_in_email_mode() {
    // Component mode must still reject `@insular/email` in the shared lowering.
    let source = "import { defineEmail } from \"@insular/email\";\nconst render = () => <p>x</p>;\nexport const A = defineComponent({ name: \"a\", transitions: {}, render });";
    let error = super::super::lower_template(source, Path::new("components/a.tsx"))
        .expect_err("component lowering rejects email specifier");
    assert!(error.to_string().contains("@insular/email"), "{error}");

    let rejected = diagnostics(
        "import { defineComponent } from \"@insular/runtime\";\nconst render = () => <p>x</p>;\nexport const A = defineComponent({ name: \"a\", render });",
    );
    assert!(
        rejected
            .iter()
            .any(|d| d.message.contains("no exported defineEmail")),
        "{rejected:?}"
    );
}
#[test]
fn covers_validation_keys_unwrapping_and_jsx_walker_branches() {
    let string_keys = diagnostics(
        "const render = () => <p>x</p>;\nexport const X = defineEmail({ \"name\": \"a\", \"render\": render, \"extra\": 1 });",
    );
    assert!(
        string_keys
            .iter()
            .any(|d| d.message.contains("unknown defineEmail option `extra`")),
        "{string_keys:?}"
    );

    let valid_wrapped = compile(
        "const render = () => <p>x</p>;\nexport const X = defineEmail({ name: (\"a\" as const), render: (render) });",
    )
    .expect("wrapped expressions");
    assert!(valid_wrapped.template.contains("<p>x</p>"));

    let satisfies = compile(
        "export const X = defineEmail({ name: \"a\" satisfies string, render: () => <p>x</p> });",
    )
    .expect("satisfies name");
    assert!(satisfies.template.contains("<p>x</p>"));

    let statement = diagnostics(
        "const render = () => { if (true) {} return <p>x</p>; };\nexport const X = defineEmail({ name: \"a\", render });",
    );
    assert!(
        statement
            .iter()
            .any(|d| d.message.contains("unsupported render statement")),
        "{statement:?}"
    );

    let walker = diagnostics(
        r#"
const render = ({ props }: any) => (
  <p>
    <>
      <i>x</i>
    </>
    {([<b>y</b>, ...[<u>z</u>], , <em>w</em>])}
    {((<strong>s</strong> as any))}
    {((<span>t</span>) satisfies any)}
    {(props.name!)}
  </p>
);
export const X = defineEmail({ name: "a", render });
"#,
    );
    assert!(
        !walker
            .iter()
            .any(|d| d.message.starts_with("TSX parse error")),
        "{walker:?}"
    );
    assert!(!walker.is_empty());
}

#[test]
fn email_lowering_handles_email_import_edge_cases() {
    let mode = super::super::template::LowerMode {
        descriptor: "defineEmail",
        email_builtins: Some(BUILTINS),
    };
    let side_effect = "import \"@insular/email\";\nconst render = () => <email-text>x</email-text>;\nexport const A = defineEmail({ name: \"a\", render });";
    let template =
        super::super::template::lower_template_with(side_effect, Path::new("mail.tsx"), mode)
            .expect("side-effect email import lowers");
    assert!(
        template.contains("<email-text>x</email-text>"),
        "{template}"
    );

    let defaults = "import Email, { defineEmail } from \"@insular/email\";\nconst render = () => <p>x</p>;\nexport const A = defineEmail({ name: \"a\", render });";
    let lowered_defaults =
        super::super::template::lower_template_with(defaults, Path::new("mail.tsx"), mode)
            .expect("default specifier is ignored by lowering");
    assert!(lowered_defaults.contains("<p>x</p>"), "{lowered_defaults}");

    let unknown = "import { Nope } from \"@insular/email\";\nconst render = () => <p>x</p>;\nexport const A = defineEmail({ name: \"a\", render });";
    let error = super::super::template::lower_template_with(unknown, Path::new("mail.tsx"), mode)
        .expect_err("unknown email export fails lowering");
    assert!(
        error
            .to_string()
            .contains("`Nope` is not exported from `@insular/email`"),
        "{error}"
    );
}

#[test]
fn component_typecheck_ignores_email_import_bindings() {
    let source = "import { defineComponent } from \"@insular/email\";\nconst render = () => <p>x</p>;\nexport const A = defineComponent({ name: \"a\", transitions: {}, render });";
    let diagnostics = super::super::typecheck_source(source, Path::new("components/a.tsx"), None);
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("@insular/email")),
        "{diagnostics:?}"
    );
}
