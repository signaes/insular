use super::*;

#[test]
fn content_scoped_imports_and_helper_render_across_surfaces() {
    let dir = make_temp();
    write_file(
        &dir,
        "content/shared/snippet.md",
        "---\ntitle: Shared\nlayout: base\n---\n\n## {{ title }}\n\nSnippet body.\n",
    );
    write_file(
        &dir,
        "content/guide.mdx",
        "---\ntitle: Guide\nlayout: base\n---\n\n# {title}\n\nGuide body.\n",
    );
    write_file(
        &dir,
        "content/nested/page.mdx",
        concat!(
            "---\ntitle: Nested\nlayout: base\n---\n\n",
            "import Guide from \"@insular/content/guide.mdx\";\n",
            "import Snippet from \"@insular/content/shared/snippet.md\";\n\n",
            "<Guide title=\"Scoped guide\" />\n\n",
            "<Snippet title=\"Scoped snippet\" />\n"
        ),
    );
    write_file(
        &dir,
        "content/post.md",
        concat!(
            "---\ntitle: Post\nlayout: base\n---\n\n",
            "<link rel=\"insular-import\" href=\"{{ content('shared/snippet.md') }}\" as=\"snippet\">\n\n",
            "<snippet title=\"Markdown snippet\"></snippet>\n\n",
            "Post body.\n"
        ),
    );
    write_file(
        &dir,
        "components/wrapper.html",
        concat!(
            "<link rel=\"insular-import\" href=\"{{ content('shared/snippet.md') }}\" as=\"snippet\">\n",
            "<section class=\"wrapper\"><snippet title=\"{{ label }}\"></snippet></section>"
        ),
    );
    write_file(
        &dir,
        "layouts/base.html",
        concat!(
            "<!doctype html><html><head><title>{{ title }}</title>",
            "<link rel=\"insular-import\" href=\"{{ content('shared/snippet.md') }}\" as=\"snippet\">",
            "</head><body><main><slot></slot></main>",
            "<footer><snippet title=\"Layout snippet\"></snippet></footer></body></html>"
        ),
    );
    write_file(
        &dir,
        "pages/index.html",
        concat!(
            "<link rel=\"insular-import\" href=\"{{ content('shared/snippet.md') }}\" as=\"snippet\">\n",
            "<link rel=\"insular-import\" href=\"../components/wrapper.html\">\n",
            "<snippet title=\"Page snippet\"></snippet>\n",
            "<wrapper label=\"Component snippet\"></wrapper>"
        ),
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let report = site.build(&BuildOptions::default()).unwrap();

    let index = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(index.contains("Page snippet"), "{index}");
    assert!(index.contains("Component snippet"), "{index}");

    let post = std::fs::read_to_string(report.out.join("post/index.html")).unwrap();
    assert!(post.contains("Markdown snippet"), "{post}");
    assert!(post.contains("Layout snippet"), "{post}");

    let nested = std::fs::read_to_string(report.out.join("nested/page/index.html")).unwrap();
    assert!(nested.contains("Scoped guide"), "{nested}");
    assert!(nested.contains("Scoped snippet"), "{nested}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn content_scoped_import_errors_are_reported_by_site_check() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"{{ content('missing.md') }}\">\n<p>Home</p>",
    );
    write_file(
        &dir,
        "content/bad.mdx",
        "import Secret from \"@insular/content/../secret.md\";\n\n<Secret />\n",
    );
    write_file(
        &dir,
        "content/unsupported.mdx",
        "import Data from \"@insular/content/data.json\";\n\n<Data />\n",
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics.iter().any(|diag| {
            diag.path.as_path() == Path::new("pages/index.html")
                && diag.message.contains("unknown content `missing.md`")
        }),
        "{diagnostics:?}"
    );
    assert!(
        diagnostics.iter().any(|diag| {
            diag.path.as_path() == Path::new("content/bad.mdx")
                && diag.line == 1
                && diag
                    .message
                    .contains("invalid MDX content import `@insular/content/../secret.md`")
        }),
        "{diagnostics:?}"
    );
    assert!(
        diagnostics.iter().any(|diag| {
            diag.path.as_path() == Path::new("content/unsupported.mdx")
                && diag.line == 1
                && diag
                    .message
                    .contains("unsupported MDX content import `@insular/content/data.json`")
        }),
        "{diagnostics:?}"
    );

    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(err.to_string().contains("content/bad.mdx"), "{err}");
    assert!(!dir.join("dist").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tsx_relative_markdown_import_resolves_from_content_root_pipeline() {
    let dir = make_temp();
    write_file(
        &dir,
        "content/note.md",
        "---\ntitle: Note\n---\n\n# Note {{ title }}\n",
    );
    write_file(
        &dir,
        "components/viewer.tsx",
        r#"import Note from "../content/note.md";
export type Props = { title: string };
const render = ({ props }: { props: Props }) => (
  <div><Note title={props.title} /></div>
);
export const Viewer = defineComponent<Props, {}>({
  name: "viewer",
  transitions: {},
  render,
});
"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/viewer.tsx\">\n<viewer title=\"From TSX\"></viewer>",
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(html.contains("Note From TSX"), "{html}");

    let _ = std::fs::remove_dir_all(&dir);
}
