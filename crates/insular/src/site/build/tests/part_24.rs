use super::*;

fn write_mdx_site(dir: &Path) {
    write_file(
        dir,
        "components/card.html",
        "<article class=\"card\"><h2>{{ title }}</h2><slot></slot></article>",
    );
    write_file(
        dir,
        "components/counter.tsx",
        r#"export type Props = { label: string; count?: number };
const render = ({ props }: { props: Props }) => <span>{props.label}:{props.count ?? 0}</span>;
export const Counter = defineComponent<Props, {}>({
  name: "counter-card",
  transitions: {},
  render,
});
"#,
    );
    write_file(
        dir,
        "layouts/base.html",
        "<!doctype html><html><head><title>{{ title }}</title></head><body><main><slot></slot><aside><slot name=\"aside\"></slot></aside></main></body></html>",
    );
}

#[test]
fn mdx_content_page_renders_components_mapping_assets_and_slots() {
    let dir = make_temp();
    write_mdx_site(&dir);
    write_file(&dir, "static/img/hero.jpg", "bytes");
    write_file(
        &dir,
        "content/post.mdx",
        concat!(
            "---\n",
            "title: Hello\n",
            "layout: base\n",
            "count: 2\n",
            "components:\n",
            "  h1: card\n",
            "---\n\n",
            "import Card from \"../components/card.html\";\n",
            "import Counter from \"../components/counter.tsx\";\n\n",
            "# {title}\n\n",
            "![Hero](img/hero.jpg)\n\n",
            "<Counter label={title} count={count} />\n\n",
            "<template slot=\"aside\"><p>Side</p></template>\n"
        ),
    );
    write_file(&dir, "content/post.json", r#"{"title":"Sidecar"}"#);

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("post/index.html")).unwrap();
    assert!(html.contains("<title>Sidecar</title>"), "{html}");
    assert!(html.contains("data-insular-component=\"card\""), "{html}");
    assert!(html.contains("Sidecar"), "{html}");
    assert!(
        html.contains("data-insular-component=\"counter-card\""),
        "{html}"
    );
    assert!(html.contains("Sidecar:2"), "{html}");
    assert!(html.contains("<p>Side</p>"), "{html}");
    let hashed = hashed_asset_url(&report.out, "/static/img/hero.jpg").unwrap();
    assert!(html.contains(&hashed), "{html}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mdx_check_reports_errors_at_mdx_lines_without_writing_output() {
    let dir = make_temp();
    write_mdx_site(&dir);
    write_file(
        &dir,
        "content/bad.mdx",
        concat!(
            "---\ntitle: Hi\n---\n\n",
            "import Counter from \"../components/counter.tsx\";\n\n",
            "<Counter count={1} />\n\n",
            "{count % 2}\n"
        ),
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|diag| diag.path.as_path() == Path::new("content/bad.mdx")
                && diag.line == 7
                && diag.message.contains("missing required prop `label`")),
        "{diagnostics:?}"
    );
    let unsupported = diagnostics
        .iter()
        .find(|diag| diag.message.contains("unsupported binary operator"))
        .expect("unsupported operator diagnostic");
    assert_eq!(unsupported.path, PathBuf::from("content/bad.mdx"));
    assert_eq!(unsupported.line, 9, "{unsupported:?}");

    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(err.to_string().contains("content/bad.mdx:9:"), "{err}");
    assert!(!dir.join("dist").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mdx_asset_and_layout_checks_cover_missing_references() {
    let dir = make_temp();
    write_mdx_site(&dir);
    write_file(
        &dir,
        "content/missing.mdx",
        "---\nlayout: absent\n---\n\n![Hero](img/missing.jpg)\n",
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|diag| diag.message.contains("missing static asset")
                && diag.message.contains("missing.jpg")),
        "{diagnostics:?}"
    );
    assert!(
        diagnostics
            .iter()
            .any(|diag| diag.message.contains("missing layout `absent`")),
        "{diagnostics:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_and_mdx_components_render_from_html_and_tsx() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/note.mdx",
        concat!(
            "---\ntitle: Default\n---\n\n",
            "import Card from \"./card.html\";\n\n",
            "# {title}\n\n",
            "<Card title={title}><p>Inner</p></Card>\n\n",
            "<slot></slot>\n\n{subtitle}\n"
        ),
    );
    write_file(
        &dir,
        "components/note.md",
        "---\ntitle: Plain\n---\n\nHello **{{ name }}** from markdown.\n",
    );
    write_file(
        &dir,
        "components/card.html",
        "<article><h2>{{ title }}</h2><slot></slot></article>",
    );
    write_file(
        &dir,
        "components/wrapper.tsx",
        r#"import Note from "./note.mdx";
import Plain from "./note.md";
export type Props = { title: string; subtitle: string; name: string };
const render = ({ props }: { props: Props }) => (
  <section>
    <Note title={props.title} subtitle={props.subtitle}><p>Child</p></Note>
    <Plain name={props.name} />
  </section>
);
export const Wrapper = defineComponent<Props, {}>({
  name: "wrapper",
  transitions: {},
  render,
});
"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/note.mdx\">\n\
         <note title=\"From HTML\" subtitle=\"Below\"><p>Slot</p></note>",
    );
    write_file(
        &dir,
        "pages/wrap.html",
        "<link rel=\"insular-import\" href=\"../components/wrapper.tsx\">\n\
         <wrapper title=\"From TSX\" subtitle=\"Sub\" name=\"Ada\"></wrapper>",
    );

    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(
        html.contains("data-insular-component=\"note\"") && html.contains("From HTML"),
        "{html}"
    );
    assert!(html.contains("Below"), "{html}");
    assert!(html.contains("Slot"), "{html}");
    let wrapped = std::fs::read_to_string(report.out.join("wrap/index.html")).unwrap();
    assert!(wrapped.contains("From TSX"), "{wrapped}");
    assert!(wrapped.contains("Child"), "{wrapped}");
    assert!(
        wrapped.contains("Hello <strong>Ada</strong> from markdown."),
        "{wrapped}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn invalid_markdown_component_diagnostics_are_reported_once() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/broken.mdx",
        "import Missing from \"pkg/missing\";\n",
    );
    write_file(&dir, "pages/index.html", "<p>Home</p>");
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let matching: Vec<_> = diagnostics
        .iter()
        .filter(|diag| diag.message.contains("must be relative paths"))
        .collect();
    assert_eq!(matching.len(), 1, "{diagnostics:?}");
    assert_eq!(matching[0].path, PathBuf::from("components/broken.mdx"));
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(err.to_string().contains("components/broken.mdx"), "{err}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mdx_builds_are_deterministic_and_support_markdown_output() {
    let dir = make_temp();
    write_mdx_site(&dir);
    write_file(&dir, "insular.json", r#"{"markdown_output":true}"#);
    write_file(
        &dir,
        "content/doc.mdx",
        "---\ntitle: Doc\n---\n\n# {title}\n\nParagraph with `code`.\n",
    );
    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let first = std::fs::read_to_string(report.out.join("doc/index.html")).unwrap();
    let companion = std::fs::read_to_string(report.out.join("doc/index.md")).unwrap();
    assert!(companion.contains("# {title}"), "{companion}");
    let report = site.build(&BuildOptions::default()).unwrap();
    let second = std::fs::read_to_string(report.out.join("doc/index.html")).unwrap();
    assert_eq!(first, second);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tsx_template_import_of_markdown_components_resolves_local_tags() {
    let dir = make_temp();
    write_file(&dir, "components/a.md", "# A {{ title }}");
    write_file(&dir, "components/b.md", "# B {{ title }}");
    write_file(
        &dir,
        "components/viewer.tsx",
        r#"import First from "./a.md";
import Second from "./b.md";
export type Props = { title: string };
const render = ({ props }: { props: Props }) => <div><First title={props.title} /><Second title={props.title} /></div>;
export const Viewer = defineComponent<Props, {}>({ name: "viewer", transitions: {}, render });
"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/viewer.tsx\">\n<viewer title=\"Both\"></viewer>",
    );
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(html.contains("A Both"), "{html}");
    assert!(html.contains("B Both"), "{html}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mdx_strict_prop_check_relocates_missing_prop_to_mdx_line() {
    let dir = make_temp();
    write_file(
        &dir,
        "content/props.mdx",
        "---\ntitle: Hi\n---\n\nParagraph {missing}\n",
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let missing = diagnostics
        .iter()
        .find(|diag| diag.message.contains("missing prop `missing`"))
        .expect("missing prop diagnostic");
    assert_eq!(missing.path, PathBuf::from("content/props.mdx"));
    assert_eq!(missing.line, 5, "{missing:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mdx_scoped_component_imports_resolve_from_components_root() {
    let dir = make_temp();
    write_mdx_site(&dir);
    write_file(
        &dir,
        "components/note.md",
        "---\ntitle: Note\n---\n\n# {{ title }}\n",
    );
    write_file(
        &dir,
        "components/guide.mdx",
        r#"---
title: Guide
---

import Card from "@insular/components/card.html";

# {title}

<Card title={title}><p>Guide child</p></Card>
"#,
    );
    write_file(
        &dir,
        "content/deep/post.mdx",
        r#"import Card from "@insular/components/card.html";
import Counter from "@insular/components/counter.tsx";
import Note from "@insular/components/note.md";

<Card title="Scoped"><Counter label="N" count={2} /></Card>

<Note title="Nested" />
"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/guide.mdx"><guide title="Page"></guide>"#,
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let report = site.build(&BuildOptions::default()).unwrap();
    let post = std::fs::read_to_string(report.out.join("deep/post/index.html")).unwrap();
    assert!(post.contains(r#"data-insular-component="card""#), "{post}");
    assert!(post.contains("Scoped"), "{post}");
    assert!(post.contains("N:2"), "{post}");
    assert!(post.contains("Nested"), "{post}");
    let index = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(index.contains("Guide child"), "{index}");
    assert!(index.contains("Page"), "{index}");
    let _ = std::fs::remove_dir_all(&dir);
}
