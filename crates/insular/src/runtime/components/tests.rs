use super::*;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular_components_{n}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_file(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

#[test]
fn discovers_flat_component() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>Hi</button>");

    let found = discover(&dir);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "button");
    assert_eq!(found[0].html_path, dir.join("button.html"));
    assert!(found[0].css_path.is_none());
    assert!(found[0].script.is_none());
}

#[test]
fn discovers_directory_component() {
    let dir = temp_dir();
    write_file(&dir.join("card/card.html"), "<article>Card</article>");

    let found = discover(&dir);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "card");
    assert_eq!(found[0].html_path, dir.join("card/card.html"));
}

#[test]
fn flat_wins_over_directory() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>Flat</button>");
    write_file(&dir.join("button/button.html"), "<button>Dir</button>");

    let found = discover(&dir);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].html_path, dir.join("button.html"));
}

#[test]
fn finds_css_and_js_siblings() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>Hi</button>");
    write_file(&dir.join("button.css"), "button { color: red; }");
    write_file(&dir.join("button.js"), "export default {};");

    let found = discover(&dir);
    assert_eq!(found[0].css_path, Some(dir.join("button.css")));
    assert_eq!(
        found[0].script,
        Some(SiblingJs::JavaScript(dir.join("button.js")))
    );
}

#[test]
fn finds_css_and_js_inside_directory_component() {
    let dir = temp_dir();
    write_file(&dir.join("card/card.html"), "<article>Card</article>");
    write_file(&dir.join("card/card.css"), "article { color: red; }");
    write_file(&dir.join("card/card.js"), "export default {};");

    let found = discover(&dir);
    assert_eq!(found[0].css_path, Some(dir.join("card/card.css")));
    assert_eq!(
        found[0].script,
        Some(SiblingJs::JavaScript(dir.join("card/card.js")))
    );
}

#[test]
fn finds_typescript_sibling_for_flat_component() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>Hi</button>");
    write_file(&dir.join("button.ts"), "export default {};");

    let found = discover(&dir);
    assert_eq!(
        found[0].script,
        Some(SiblingJs::TypeScript(dir.join("button.ts")))
    );
}

#[test]
fn finds_typescript_sibling_inside_directory_component() {
    let dir = temp_dir();
    write_file(&dir.join("card/card.html"), "<article>Card</article>");
    write_file(&dir.join("card/card.ts"), "export default {};");

    let found = discover(&dir);
    assert_eq!(
        found[0].script,
        Some(SiblingJs::TypeScript(dir.join("card/card.ts")))
    );
}

#[test]
fn prefers_typescript_over_javascript_for_flat_component() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>Hi</button>");
    write_file(&dir.join("button.ts"), "export default {};");
    write_file(&dir.join("button.js"), "export default {};");

    let found = discover(&dir);
    assert_eq!(
        found[0].script,
        Some(SiblingJs::TypeScript(dir.join("button.ts")))
    );
}

#[test]
fn prefers_typescript_over_javascript_inside_directory_component() {
    let dir = temp_dir();
    write_file(&dir.join("card/card.html"), "<article>Card</article>");
    write_file(&dir.join("card/card.ts"), "export default {};");
    write_file(&dir.join("card/card.js"), "export default {};");

    let found = discover(&dir);
    assert_eq!(
        found[0].script,
        Some(SiblingJs::TypeScript(dir.join("card/card.ts")))
    );
}

#[test]
fn directory_component_without_siblings_has_no_script() {
    let dir = temp_dir();
    write_file(&dir.join("card/card.html"), "<article>Card</article>");

    let found = discover(&dir);
    assert!(found[0].css_path.is_none());
    assert!(found[0].script.is_none());
}

#[test]
fn does_not_recurse_into_component_directory() {
    let dir = temp_dir();
    write_file(&dir.join("card/card.html"), "<article>Card</article>");
    write_file(&dir.join("card/header.html"), "<header>Header</header>");

    let found = discover(&dir);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "card");
}

#[test]
fn groups_nested_components() {
    let dir = temp_dir();
    write_file(&dir.join("feedback/alert.html"), "<div>Alert</div>");

    let found = discover(&dir);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "alert");
    let rel = relative_path(&dir, &found[0].html_path).unwrap();
    assert_eq!(component_group(&rel), "feedback");
}

#[test]
fn list_preview_variants_finds_default_and_named() {
    let dir = temp_dir();
    let html = dir.join("button.html");
    write_file(&html, "<button>Hi</button>");
    write_file(&dir.join("button.preview.json"), r#"{"label":"default"}"#);
    write_file(
        &dir.join("button.preview.primary.json"),
        r#"{"label":"primary"}"#,
    );

    let variants = list_preview_variants(&html).unwrap();
    assert_eq!(variants.len(), 2);
    assert!(variants[0].name.is_none());
    assert_eq!(variants[1].name.as_deref(), Some("primary"));
}

#[test]
fn list_preview_variants_finds_directory_component_variants() {
    let dir = temp_dir();
    let html = dir.join("card/card.html");
    write_file(&html, "<article>{{ title }}</article>");
    write_file(
        &dir.join("card/card.preview.json"),
        r#"{"title":"default"}"#,
    );
    write_file(
        &dir.join("card/card.preview.featured.json"),
        r#"{"title":"featured"}"#,
    );

    let variants = list_preview_variants(&html).unwrap();
    assert_eq!(variants.len(), 2);
    assert!(variants[0].name.is_none());
    assert_eq!(variants[0].props.get("title").unwrap().to_text(), "default");
    assert_eq!(variants[1].name.as_deref(), Some("featured"));
    assert_eq!(
        variants[1].props.get("title").unwrap().to_text(),
        "featured"
    );
}

#[test]
fn load_props_reads_valid_object() {
    let dir = temp_dir();
    let path = dir.join("button.preview.json");
    write_file(&path, r#"{"label":"hello","count":2}"#);

    let props = preview::load_props(&path).unwrap();
    assert_eq!(props.get("label").unwrap().to_text(), "hello");
    assert_eq!(props.get("count").unwrap().to_text(), "2");
}

#[test]
fn load_props_reports_missing_file_with_path() {
    let dir = temp_dir();
    let path = dir.join("missing.preview.json");

    let error = preview::load_props(&path).unwrap_err();
    assert!(matches!(error, PreviewError::Io { .. }));
    let message = error.to_string();
    assert!(message.contains("missing.preview.json"), "{message}");
    assert!(message.contains("cannot read preview props"), "{message}");
}

#[test]
fn load_props_reports_invalid_json_with_path() {
    let dir = temp_dir();
    let path = dir.join("button.preview.json");
    write_file(&path, "{bad");

    let error = preview::load_props(&path).unwrap_err();
    assert!(matches!(error, PreviewError::Json { .. }));
    let message = error.to_string();
    assert!(message.contains("button.preview.json"), "{message}");
    assert!(message.contains("invalid preview JSON"), "{message}");
}

#[test]
fn load_props_rejects_non_object_json_values() {
    let dir = temp_dir();
    let path = dir.join("button.preview.json");

    for source in ["[]", r#""text""#, "1", "true", "null"] {
        write_file(&path, source);
        let error = preview::load_props(&path).unwrap_err();
        assert!(matches!(error, PreviewError::NotAnObject { .. }));
        let message = error.to_string();
        assert!(message.contains("button.preview.json"), "{message}");
        assert!(message.contains("must be a JSON object"), "{message}");
    }
}

#[test]
fn preview_variants_cover_sorting_and_missing_dirs() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    assert!(list_preview_variants(Path::new("")).unwrap().is_empty());
    assert!(
        list_preview_variants(Path::new("/nonexistent-insular/button.html"))
            .unwrap()
            .is_empty()
    );

    let dir = temp_dir();
    let html = dir.join("button.html");
    write_file(&html, "<button>Hi</button>");
    write_file(&dir.join("button.preview.json"), r#"{"label":"default"}"#);
    write_file(&dir.join("button.preview.zeta.json"), r#"{"label":"zeta"}"#);
    write_file(&dir.join("button.preview.alpha.json"), r#"{"x":1}"#);
    write_file(&dir.join("button.preview.beta.json"), "{}");
    write_file(&dir.join("button.other.json"), "{}");
    write_file(&dir.join("notes.txt"), "x");
    let _ = fs::write(
        dir.join(OsString::from_vec(vec![0xff, b'.', b'j', b's', b'o', b'n'])),
        "{}",
    );

    let variants = list_preview_variants(&html).unwrap();
    let names: Vec<_> = variants.iter().map(|v| v.name.as_deref()).collect();
    assert_eq!(names, vec![None, Some("alpha"), Some("beta"), Some("zeta")]);
    assert_eq!(variants[0].props.get("label").unwrap().to_text(), "default");
    assert_eq!(variants[3].props.get("label").unwrap().to_text(), "zeta");
    assert!(variants[1].props.contains_key("x"));
}

#[test]
fn preview_variants_accepts_component_without_preview_files() {
    let dir = temp_dir();
    let html = dir.join("button.html");
    write_file(&html, "<button>Hi</button>");

    assert!(list_preview_variants(&html).unwrap().is_empty());
}

#[test]
fn preview_variants_report_every_broken_preview_file_in_order() {
    let dir = temp_dir();
    let html = dir.join("button.html");
    write_file(&html, "<button>Hi</button>");
    write_file(&dir.join("button.preview.json"), "{bad");
    write_file(&dir.join("button.preview.beta.json"), "{bad");
    write_file(&dir.join("button.preview.alpha.json"), r#"{"x":1}"#);
    write_file(&dir.join("button.preview.zeta.json"), "[]");

    let errors = list_preview_variants(&html).unwrap_err();
    assert_eq!(errors.len(), 3);
    assert!(matches!(errors[0], PreviewError::Json { .. }));
    assert!(errors[0].to_string().contains("button.preview.json"));
    assert!(matches!(errors[1], PreviewError::Json { .. }));
    assert!(errors[1].to_string().contains("button.preview.beta.json"));
    assert!(matches!(errors[2], PreviewError::NotAnObject { .. }));
    assert!(errors[2].to_string().contains("button.preview.zeta.json"));
}

#[test]
fn preview_variants_report_unreadable_preview_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_dir();
    let html = dir.join("button.html");
    write_file(&html, "<button>Hi</button>");
    let preview = dir.join("button.preview.json");
    write_file(&preview, r#"{"label":"x"}"#);
    fs::set_permissions(&preview, fs::Permissions::from_mode(0o000)).unwrap();
    let errors = list_preview_variants(&html).unwrap_err();
    fs::set_permissions(&preview, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(errors.len(), 1);
    assert!(matches!(errors[0], PreviewError::Io { .. }));
    assert!(errors[0].to_string().contains("button.preview.json"));
}

#[test]
fn discover_skips_non_utf8_component_names_and_groups_flat() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    let dir = temp_dir();
    write_file(&dir.join("ok.html"), "<p>ok</p>");
    let weird_file = dir.join(OsString::from_vec(vec![0xff, b'.', b'h', b't', b'm', b'l']));
    let _ = fs::write(&weird_file, "<p>weird</p>");
    let weird_dir = dir.join(OsString::from_vec(vec![0xff]));
    let _ = fs::create_dir_all(&weird_dir);
    let _ = fs::write(weird_dir.join("other.html"), "<p>other</p>");

    let found = discover(&dir);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "ok");
    assert_eq!(component_group("ok.html"), "");
}

#[test]
fn discovers_flat_svg_component() {
    let dir = temp_dir();
    write_file(&dir.join("arrow.svg"), "<svg viewBox=\"0 0 1 1\"></svg>");

    let found = discover(&dir);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "arrow");
    assert_eq!(found[0].html_path, dir.join("arrow.svg"));
}

#[test]
fn discovers_svg_component_in_plain_subdirectory() {
    let dir = temp_dir();
    write_file(
        &dir.join("icons/arrow.svg"),
        "<svg viewBox=\"0 0 1 1\"></svg>",
    );

    let found = discover(&dir);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "arrow");
    assert_eq!(found[0].html_path, dir.join("icons/arrow.svg"));
    let rel = relative_path(&dir, &found[0].html_path).unwrap();
    assert_eq!(component_group(&rel), "icons");
}

#[test]
fn html_component_wins_over_svg_with_warning() {
    let dir = temp_dir();
    write_file(&dir.join("icon.html"), "<span>html</span>");
    write_file(&dir.join("icon.svg"), "<svg viewBox=\"0 0 1 1\"></svg>");

    let found = discover(&dir);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "icon");
    assert_eq!(found[0].html_path, dir.join("icon.html"));
}
