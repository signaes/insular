use super::*;
use std::io::Write;

fn make_temp() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "insular-site-test-{}-{}-{counter}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_file(dir: &Path, name: &str, content: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut file = std::fs::File::create(&path).unwrap();
    file.write_all(content.as_bytes()).unwrap();
}

#[test]
fn indexes_pages_and_sidecars() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<h1>Home</h1>");
    write_file(&dir, "pages/about.html", "<h1>About</h1>");
    write_file(&dir, "pages/about.json", r#"{"title":"About"}"#);

    let site = index(&dir).unwrap();
    assert_eq!(site.pages.len(), 2);
    assert!(site.pages[Path::new("pages/about.html")].sidecar.is_some());
    assert!(site.pages[Path::new("pages/index.html")].sidecar.is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn orphan_sidecar_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "pages/missing.json", r#"{}"#);

    let err = index(&dir).unwrap_err();
    assert!(matches!(err, IndexError::OrphanSidecar { .. }));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn invalid_data_stem_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "data/my-posts.json", r#"[]"#);

    let err = index(&dir).unwrap_err();
    assert!(matches!(err, IndexError::InvalidDataStem { .. }));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn indexes_mdx_content_sidecars_and_other_extensions() {
    let dir = make_temp();
    write_file(&dir, "content/note.mdx", "# Note\n");
    write_file(&dir, "content/note.json", r#"{"title":"Note"}"#);
    write_file(&dir, "content/plain.md", "# Plain\n");
    write_file(&dir, "content/asset.png", "bytes");

    let site = index(&dir).unwrap();
    assert_eq!(site.content.len(), 2);
    assert!(
        site.content[Path::new("content/note.mdx")]
            .sidecar
            .is_some()
    );
    assert!(
        site.content[Path::new("content/plain.md")]
            .sidecar
            .is_none()
    );
    assert!(!site.content.contains_key(Path::new("content/asset.png")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn indexes_layouts_and_static() {
    let dir = make_temp();
    write_file(&dir, "layouts/base.html", "<html></html>");
    write_file(&dir, "static/style.css", "body{}");

    let site = index(&dir).unwrap();
    assert!(site.layouts.contains_key("base"));
    assert!(
        site.static_files
            .contains_key(Path::new("static/style.css"))
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn index_error_displays_every_variant() {
    let cases = vec![
        (
            IndexError::OrphanSidecar {
                path: PathBuf::from("pages/a.json"),
            },
            "sidecar `pages/a.json` has no matching page",
        ),
        (
            IndexError::MissingDynamicSidecar {
                path: PathBuf::from("pages/[id].html"),
            },
            "dynamic route `pages/[id].html` is missing its sidecar",
        ),
        (
            IndexError::InvalidDynamicParam {
                path: PathBuf::from("pages/[1bad].html"),
                param: "1bad".to_string(),
            },
            "dynamic route `pages/[1bad].html` has invalid parameter `1bad`",
        ),
        (
            IndexError::InvalidDataStem {
                path: PathBuf::from("data/1bad.json"),
            },
            "data file `data/1bad.json` stem is not a valid identifier",
        ),
        (
            IndexError::InvalidCollectionRecord {
                path: PathBuf::from("collections/posts/a.json"),
            },
            "collection record `collections/posts/a.json` must be a JSON object",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn index_skips_irrelevant_and_dot_files() {
    let dir = make_temp();
    write_file(&dir, "pages/.hidden.html", "<p>x</p>");
    write_file(&dir, "pages/index.html", "<p>ok</p>");
    write_file(&dir, "pages/notes.txt", "ignored");
    write_file(&dir, "content/.hidden.md", "# x");
    write_file(&dir, "layouts/notes.txt", "x");
    write_file(&dir, "layouts/base.html", "<html></html>");
    write_file(&dir, "data/notes.txt", "x");
    write_file(&dir, "data/.hidden.json", "{}");
    write_file(&dir, "data/nav.json", "{}");
    write_file(&dir, "collections/blog/notes.txt", "x");
    write_file(&dir, "collections/blog/.hidden.json", "{}");
    write_file(&dir, "collections/blog/a.json", "{}");
    write_file(&dir, "static/.hidden.css", "x");
    write_file(&dir, "static/style.css", "body{}");

    let site = index(&dir).unwrap();
    assert_eq!(site.pages.len(), 1);
    assert!(site.pages.contains_key(Path::new("pages/index.html")));
    assert!(site.content.is_empty());
    assert!(site.layouts.contains_key("base"));
    assert!(site.data.contains_key("nav"));
    assert!(site.collections["blog"].contains_key(Path::new("collections/blog/a.json")));
    assert!(
        site.static_files
            .contains_key(Path::new("static/style.css"))
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn indexes_tsx_pages_layouts_dynamic_routes_and_sidecars_with_html_precedence() {
    let dir = make_temp();
    write_file(&dir, "pages/about.tsx", "export const Page = 1;");
    write_file(&dir, "pages/about.json", r#"{"title":"About"}"#);
    write_file(&dir, "pages/shadow.html", "<p>HTML</p>");
    write_file(&dir, "pages/shadow.tsx", "<p>TSX</p>");
    write_file(&dir, "pages/blog/[slug].tsx", "export const Page = 1;");
    write_file(
        &dir,
        "pages/blog/[slug].json",
        r#"[{"params":{"slug":"a"}}]"#,
    );
    write_file(&dir, "layouts/base.tsx", "<html></html>");
    write_file(&dir, "layouts/both.html", "<html></html>");
    write_file(&dir, "layouts/both.tsx", "<html></html>");

    let site = index(&dir).unwrap();
    assert_eq!(
        site.pages[Path::new("pages/about.tsx")].source_path,
        dir.join("pages/about.tsx")
    );
    assert!(
        site.pages[Path::new("pages/about.tsx")]
            .sidecar
            .as_deref()
            .is_some_and(|source| source.contains("About"))
    );
    assert!(site.pages.contains_key(Path::new("pages/shadow.html")));
    assert!(!site.pages.contains_key(Path::new("pages/shadow.tsx")));
    assert_eq!(
        site.dynamic_pages[Path::new("pages/blog/[slug].tsx")].source_path,
        dir.join("pages/blog/[slug].tsx")
    );
    assert!(
        site.dynamic_pages[Path::new("pages/blog/[slug].tsx")]
            .sidecar
            .contains("slug")
    );
    assert_eq!(
        site.layouts.get("base"),
        Some(&dir.join("layouts/base.tsx"))
    );
    assert_eq!(
        site.layouts.get("both"),
        Some(&dir.join("layouts/both.html"))
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn index_reports_invalid_collection_stem_and_orphan_content_sidecar() {
    let dir = make_temp();
    write_file(&dir, "collections/my-posts/a.json", "{}");
    let err = index(&dir).unwrap_err();
    assert!(matches!(err, IndexError::InvalidDataStem { .. }));
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(&dir, "content/post.json", "{}");
    let err = index(&dir).unwrap_err();
    assert!(matches!(err, IndexError::OrphanSidecar { .. }));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn index_skips_broken_symlinks_and_non_utf8_names() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let dir = make_temp();
    write_file(&dir, "static/ok.css", "body{}");
    std::os::unix::fs::symlink("missing", dir.join("static/broken")).unwrap();
    write_file(&dir, "data/ok.json", "{}");
    let weird = dir
        .join("data")
        .join(OsString::from_vec(vec![0xff, b'.', b'j', b's', b'o', b'n']));
    let _ = std::fs::write(&weird, "{}");
    let weird_collection_dir = dir.join("collections").join(OsString::from_vec(vec![0xff]));
    let _ = std::fs::create_dir_all(&weird_collection_dir);
    let _ = std::fs::write(weird_collection_dir.join("a.json"), "{}");
    let weird_layout = dir
        .join("layouts")
        .join(OsString::from_vec(vec![0xff, b'.', b'h', b't', b'm', b'l']));
    let _ = std::fs::create_dir_all(dir.join("layouts"));
    let _ = std::fs::write(weird_layout, "<html></html>");
    write_file(&dir, "collections/blog/a.json", "{}");

    let site = index(&dir).unwrap();
    assert!(site.static_files.contains_key(Path::new("static/ok.css")));
    assert!(!site.static_files.contains_key(Path::new("static/broken")));
    assert!(site.data.contains_key("ok"));
    assert!(site.collections.contains_key("blog"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn index_util_handles_missing_dirs_and_invalid_identifiers() {
    assert!(super::util::walk_sorted(Path::new("/nonexistent-insular-dir")).is_empty());
    assert!(!super::util::is_valid_identifier(""));
    assert!(!super::util::is_valid_identifier("1bad"));
    assert!(super::util::is_valid_identifier("_ok1"));
    assert!(!super::util::is_dynamic_path(Path::new(
        "pages/[1bad].html"
    )));
    assert!(super::util::is_dynamic_path(Path::new("pages/[slug].html")));
}
