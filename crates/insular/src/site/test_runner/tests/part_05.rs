use super::*;

#[test]
fn run_snapshots_markdown_and_mdx_components() {
    let dir = temp_dir();
    write_file(
        &dir.join("note.mdx"),
        "---\ntitle: Default\n---\n\n# {title}\n\n<slot></slot>\n",
    );
    write_file(
        &dir.join("tests/note/default.test.json"),
        r#"{"props":{"title":"Snap"},"slots":{"default":"<p>Child</p>"},"js":false}"#,
    );
    write_file(
        &dir.join("card/card.md"),
        "---\ntitle: Plain\n---\n\n# {{ title }}\n",
    );
    write_file(
        &dir.join("card/tests/default.test.json"),
        r#"{"props":{"title":"Card"},"js":false}"#,
    );
    write_file(&dir.join(".hidden.mdx"), "# hidden\n");

    let created = run(&dir, true).unwrap();
    assert!(created.failures.is_empty(), "{:?}", created.failures);
    let note_snapshot = fs::read_to_string(dir.join("tests/note/default.snapshot.html")).unwrap();
    assert!(note_snapshot.contains("<h1"), "{note_snapshot}");
    assert!(note_snapshot.contains("Snap"), "{note_snapshot}");
    let card_snapshot = fs::read_to_string(dir.join("card/tests/default.snapshot.html")).unwrap();
    assert!(card_snapshot.contains("Card"), "{card_snapshot}");

    let matched = run(&dir, false).unwrap();
    assert!(matched.failures.is_empty(), "{:?}", matched.failures);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn markdown_component_name_collision_prefers_html_and_ignores_non_markdown() {
    let dir = temp_dir();
    write_file(&dir.join("plain.html"), "<p>HTML</p>");
    write_file(&dir.join("plain.mdx"), "# Markdown\n");
    write_file(&dir.join("notes.txt"), "text\n");
    write_file(
        &dir.join("tests/plain/default.test.json"),
        r#"{"props":{}}"#,
    );
    write_file(
        &dir.join("tests/plain/default.snapshot.html"),
        "<p>HTML</p>",
    );

    let result = run(&dir, false).unwrap();
    assert!(result.failures.is_empty(), "{:?}", result.failures);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn markdown_component_discovery_reports_lower_parse_and_read_errors() {
    let dir = temp_dir();
    write_file(&dir.join("bad.mdx"), "import Bad from \"pkg/bad\";\n");
    let err = run(&dir, false).unwrap_err();
    assert!(err.to_string().contains("must be relative paths"), "{err}");
    let _ = fs::remove_dir_all(&dir);

    let dir = temp_dir();
    write_file(
        &dir.join("broken.mdx"),
        "import Missing from \"./missing.html\";\n",
    );
    let err = run(&dir, false).unwrap_err();
    assert!(err.to_string().contains("unknown component"), "{err}");
    let _ = fs::remove_dir_all(&dir);

    let dir = temp_dir();
    write_file(
        &dir.join("broken-attr.md"),
        "---\ntitle: T\n---\n\n<div :foo=\"x\"></div>\n",
    );
    let err = run(&dir, false).unwrap_err();
    assert!(err.to_string().contains("unknown directive"), "{err}");
    let _ = fs::remove_dir_all(&dir);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir();
        write_file(&dir.join("locked.md"), "# Locked\n");
        let path = dir.join("locked.md");
        let mut perms = fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o000);
        fs::set_permissions(&path, perms).unwrap();
        let err = run(&dir, false).unwrap_err();
        assert!(err.to_string().contains("cannot parse"), "{err}");
        let mut perms = fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o644);
        fs::set_permissions(&path, perms).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn run_in_site_with_tsx_pages_and_layouts_ignores_them_and_tests_components() {
    let site = temp_dir();
    write_file(&site.join("insular.json"), r#"{"layout":"base"}"#);
    write_file(
        &site.join("layouts/base.tsx"),
        r#"import { defineLayout } from "@insular/runtime";
const render = () => <main><slot></slot></main>;
export const Base = defineLayout({ render });
"#,
    );
    write_file(
        &site.join("pages/index.tsx"),
        r#"import { definePage } from "@insular/runtime";
const render = () => <h1>Home</h1>;
export const Page = definePage({ render });
"#,
    );
    write_file(
        &site.join("components/badge.tsx"),
        r#"import { defineComponent } from "@insular/runtime";
export type Props = { label: string };
const render = ({ props }: { props: Props }) => <span>{props.label}</span>;
export const Badge = defineComponent({ name: "badge", transitions: {}, render });
"#,
    );
    write_file(
        &site.join("components/tests/badge/default.test.json"),
        r#"{"props":{"label":"Hi"},"js":false}"#,
    );
    let result = run(&site.join("components"), true).unwrap();
    assert!(result.failures.is_empty(), "{:?}", result.failures);
    assert_eq!(
        fs::read_to_string(site.join("components/tests/badge/default.snapshot.html")).unwrap(),
        "<span>Hi</span>"
    );
    let _ = fs::remove_dir_all(&site);
}

#[test]
fn run_resolves_scoped_components_imports_from_components_root() {
    let dir = temp_dir();
    write_file(&dir.join("note.mdx"), "# Note {title}\n");
    write_file(
        &dir.join("card.mdx"),
        r#"import Note from "@insular/components/note.mdx";

<Note title="One" />
"#,
    );
    write_file(
        &dir.join("tests/card/default.test.json"),
        r#"{"props":{},"js":false}"#,
    );
    let created = run(&dir, true).unwrap();
    assert!(created.failures.is_empty(), "{:?}", created.failures);
    let snapshot = fs::read_to_string(dir.join("tests/card/default.snapshot.html")).unwrap();
    assert!(snapshot.contains("Note One"), "{snapshot}");
    let matched = run(&dir, false).unwrap();
    assert!(matched.failures.is_empty(), "{:?}", matched.failures);
    let _ = fs::remove_dir_all(&dir);
}
