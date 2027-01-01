#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use super::color::{convert_css, convert_design_md};
use super::*;

#[test]
fn converts_hex_in_css() {
    let source = ":root { --primary: #1A1C2E; }";
    let converted = convert_css(source, ColorSpace::Oklch);
    assert!(converted.contains("oklch("));
    assert!(converted.contains("/* hex: #1A1C2E */"));
    assert!(!converted.contains("#1A1C2E;"));
}

#[test]
fn converts_quoted_hex_in_design_md_front_matter() {
    let source = "---\ncolors:\n  primary: '#1A1C2E'\n---\n# Body\n";
    let converted = convert_design_md(source);
    assert!(converted.contains("oklch("));
    assert!(converted.contains("# hex: #1A1C2E"));
    assert!(!converted.contains("'#1A1C2E'"));
}

#[test]
fn leaves_design_md_body_unchanged() {
    let source = "---\ncolors:\n  primary: '#1A1C2E'\n---\n# Body\nUse `#6C7278` here.\n";
    let converted = convert_design_md(source);
    assert!(converted.contains("Use `#6C7278` here."));
}

#[test]
fn preserves_unquoted_hex_in_design_md() {
    let source = "---\ncolors:\n  primary: #1A1C2E\n---\n";
    let converted = convert_design_md(source);
    assert!(converted.contains("primary: oklch("));
    assert!(converted.contains("# hex: #1A1C2E"));
}

#[test]
fn short_hex_is_converted() {
    let source = ".x { color: #fff; }";
    let converted = convert_css(source, ColorSpace::Oklch);
    assert!(converted.contains("oklch("));
    assert!(converted.contains("/* hex: #fff */"));
}

#[test]
fn quoted_and_invalid_hex_candidates_are_left_unchanged() {
    let css = ".x { color: '#1A1C2E'; other: #12345; bad: #1234g; bare: #; }";
    let converted = convert_css(css, ColorSpace::Oklch);
    assert_eq!(converted, css);

    let design = "---\na: '#1A1C2E'\nb: #12345\nc: #1234g\nd: '#zzz'\n---\nbody #fff\n";
    let converted = convert_design_md(design);
    assert!(converted.contains("a: oklch("));
    assert!(converted.contains("# hex: #1A1C2E"));
    assert!(converted.contains("b: #12345"));
    assert!(converted.contains("c: #1234g"));
    assert!(converted.contains("d: '#zzz'"));
    assert!(converted.contains("body #fff"));

    assert_eq!(
        convert_design_md("# no front matter\n"),
        "# no front matter\n"
    );
    let double = "---\na: \"#fff\"\n---\n";
    assert!(convert_design_md(double).contains("a: oklch("));
    let unclosed = ".x { color: '#fff; }";
    assert!(convert_css(unclosed, ColorSpace::Oklch).contains("oklch("));
    let odd = ".x { color: '#fff g'; }";
    assert!(convert_css(odd, ColorSpace::Oklch).contains("oklch("));
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("insular-convert-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_file(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content).unwrap();
}

#[test]
fn run_reports_missing_paths_and_empty_paths() {
    assert_eq!(
        run(&[], ColorSpace::Oklch, false, Output::Text),
        ExitCode::FAILURE
    );

    let dir = temp_dir("missing");
    let missing = dir.join("nope.css");
    assert_eq!(
        run(&[missing], ColorSpace::Oklch, false, Output::Text),
        ExitCode::FAILURE
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_walks_directories_in_dry_run_and_write_modes() {
    let dir = temp_dir("walk");
    let css = dir.join("sub/style.css");
    let design = dir.join("DESIGN.md");
    let plain = dir.join("plain.txt");
    write_file(&css, ".x { color: #1A1C2E; }");
    write_file(&design, "---\ncolors:\n  primary: '#1A1C2E'\n---\n# Body\n");
    write_file(&plain, "nothing to convert");

    let paths = vec![dir.clone()];
    assert_eq!(
        run(&paths, ColorSpace::Oklch, false, Output::Text),
        ExitCode::SUCCESS
    );
    assert!(std::fs::read_to_string(&css).unwrap().contains("#1A1C2E"));
    assert_eq!(
        run(&paths, ColorSpace::Oklch, false, Output::Json),
        ExitCode::SUCCESS
    );
    assert_eq!(
        run(&paths, ColorSpace::Oklch, true, Output::Text),
        ExitCode::SUCCESS
    );
    assert!(std::fs::read_to_string(&css).unwrap().contains("oklch("));
    assert!(std::fs::read_to_string(&design).unwrap().contains("oklch("));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn walk_reports_unreadable_and_unwritable_files() {
    let dir = temp_dir("errors");
    let invalid = dir.join("invalid.css");
    std::fs::write(&invalid, [0xffu8]).unwrap();
    let err = walk(
        &invalid,
        ColorSpace::Oklch,
        false,
        Output::Text,
        &mut 0,
        &mut 0,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot read file"));

    let readonly = dir.join("readonly.css");
    write_file(&readonly, ".x { color: #fff; }");
    let mut permissions = std::fs::metadata(&readonly).unwrap().permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        permissions.set_mode(0o444);
    }
    std::fs::set_permissions(&readonly, permissions).unwrap();
    let mut scanned = 0;
    let mut changed = 0;
    let err = walk(
        &readonly,
        ColorSpace::Oklch,
        true,
        Output::Text,
        &mut scanned,
        &mut changed,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot write"));

    let locked_dir = dir.join("locked");
    std::fs::create_dir_all(&locked_dir).unwrap();
    let mut dir_permissions = std::fs::metadata(&locked_dir).unwrap().permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        dir_permissions.set_mode(0o000);
    }
    std::fs::set_permissions(&locked_dir, dir_permissions).unwrap();
    let mut scanned = 0;
    let mut changed = 0;
    let err = walk(
        &locked_dir,
        ColorSpace::Oklch,
        false,
        Output::Text,
        &mut scanned,
        &mut changed,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot read directory"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut dir_permissions = std::fs::metadata(&locked_dir).unwrap().permissions();
        dir_permissions.set_mode(0o755);
        std::fs::set_permissions(&locked_dir, dir_permissions).unwrap();
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn entry_path_maps_directory_entry_error() {
    let err = entry_path(Err(std::io::Error::other("bad entry"))).unwrap_err();
    assert!(err.to_string().contains("cannot read directory entry"));
}

#[test]
fn compare_entry_paths_orders_by_file_name_then_full_path() {
    use std::cmp::Ordering;

    let a = Path::new("/dir/a.css");
    let b = Path::new("/dir/b.css");
    assert_eq!(compare_entry_paths(a, b), Ordering::Less);
    assert_eq!(compare_entry_paths(b, a), Ordering::Greater);
    assert_eq!(compare_entry_paths(a, a), Ordering::Equal);

    let first = Path::new("/alpha/same.css");
    let second = Path::new("/beta/same.css");
    assert_eq!(compare_entry_paths(first, second), Ordering::Less);
    assert_eq!(compare_entry_paths(second, first), Ordering::Greater);
}

#[test]
fn sorted_entry_paths_orders_entries_by_file_name() {
    let dir = temp_dir("sorted");
    write_file(&dir.join("zeta.css"), ".x { color: #fff; }");
    write_file(&dir.join("alpha.css"), ".x { color: #fff; }");
    write_file(&dir.join("DESIGN.md"), "---\na: #fff\n---\n");
    write_file(&dir.join("middle/child.css"), ".x { color: #fff; }");

    let names: Vec<String> = sorted_entry_paths(&dir)
        .unwrap()
        .into_iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["DESIGN.md", "alpha.css", "middle", "zeta.css"]);

    let _ = std::fs::remove_dir_all(&dir);
}
