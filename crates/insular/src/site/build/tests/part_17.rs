use super::*;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use insular_core::template::ast::ComponentDef;
use insular_core::{Template, Value};

use crate::site::assets::AssetManifest;
use crate::site::build::component_outputs::{ComponentAssetsPlan, plan_component_assets};
use crate::site::build::dynamic::{build_synthetic_sidecar, parse_dynamic_routes};
use crate::site::build::dynamic_path::{
    expected_dynamic_params, substitute_dynamic_path, validate_dynamic_param_value,
};
use crate::site::build::islands::{IslandAsset, IslandPlan, plan_islands};
use crate::site::build::output::{normalize_path as normalize_output_path, validate_out};
use crate::site::build::page_write::{PageBundles, PageOutputs, write_pages};
use crate::site::build::salt_bundles::plan_salt_bundles;
use crate::site::build::sitemap::generate_sitemap_and_robots;
use crate::site::build::theme::{ThemePlan, plan_theme, write_theme_files};
use crate::site::build::tokens::plan_tokens;
use crate::site::build::write::{
    write_component_assets, write_images, write_islands, write_static_files,
};
use crate::site::config::UrlStyle;
use crate::site::index::{ContentEntry, SiteIndex};
use crate::site::pipeline::render::{RenderSource, RenderTask, RenderedPage};
use crate::site::salt_assets::{self, SaltUsage};

fn def_at(path: &Path, tag: &str, source: &str) -> Rc<ComponentDef> {
    let template = Template::parse(source, path).unwrap().analyzed().clone();
    Rc::new(ComponentDef {
        path: path.to_path_buf(),
        tag: tag.to_string(),
        template,
        versioned: false,
        root: path.parent().unwrap().to_path_buf(),
        default_version: None,
        default_state: None,
        scope_class: None,
        builtin: None,
    })
}

fn manifest_for(entries: &[(&str, &str)]) -> AssetManifest {
    let urls = entries
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    AssetManifest::for_test(urls)
}

fn chmod(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn write_helpers_cover_success_and_io_errors() {
    let dir = make_temp();
    let source = dir.join("source.txt");
    write_file(&dir, "source.txt", "hello");
    let out = dir.join("out");

    write_static_files(Vec::new()).unwrap();
    write_static_files(vec![(out.join("nested/copy.txt"), source.clone())]).unwrap();
    assert_eq!(
        std::fs::read_to_string(out.join("nested/copy.txt")).unwrap(),
        "hello"
    );

    write_file(&dir, "out/blocker", "x");
    let blocked = out.join("blocker/sub/copy.txt");
    let err = write_static_files(vec![(blocked, source.clone())]).unwrap_err();
    assert!(err.to_string().contains("cannot create directory"));
    let err = write_static_files(vec![(PathBuf::new(), source)]).unwrap_err();
    assert!(err.to_string().contains("cannot copy static file"));

    write_images(Vec::new()).unwrap();
    write_images(vec![(out.join("img/a.bin"), vec![1, 2, 3])]).unwrap();
    assert_eq!(std::fs::read(out.join("img/a.bin")).unwrap(), vec![1, 2, 3]);
    let err = write_images(vec![(out.join("blocker/sub/a.bin"), vec![1])]).unwrap_err();
    assert!(err.to_string().contains("cannot create directory"));
    let err = write_images(vec![(PathBuf::new(), vec![1])]).unwrap_err();
    assert!(err.to_string().contains("cannot write image variant"));

    write_islands(Vec::new()).unwrap();
    write_islands(vec![
        (
            out.join("islands/a.txt"),
            IslandAsset::Content("text".to_string()),
        ),
        (out.join("islands/b.bin"), IslandAsset::Bytes(vec![9])),
    ])
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(out.join("islands/a.txt")).unwrap(),
        "text"
    );
    assert_eq!(std::fs::read(out.join("islands/b.bin")).unwrap(), vec![9]);
    let err = write_islands(vec![(
        out.join("blocker/sub/a.txt"),
        IslandAsset::Content("x".to_string()),
    )])
    .unwrap_err();
    assert!(err.to_string().contains("cannot create directory"));
    let err = write_islands(vec![(
        PathBuf::new(),
        IslandAsset::Content("x".to_string()),
    )])
    .unwrap_err();
    assert!(err.to_string().contains("cannot write island asset"));
    let err = write_islands(vec![(PathBuf::new(), IslandAsset::Bytes(vec![1]))]).unwrap_err();
    assert!(err.to_string().contains("cannot write island asset"));

    let ok_plan = ComponentAssetsPlan {
        tags: Vec::new(),
        files: BTreeMap::from([(out.join("components/a.css"), "a{}".to_string())]),
    };
    write_component_assets(&ok_plan).unwrap();
    assert_eq!(
        std::fs::read_to_string(out.join("components/a.css")).unwrap(),
        "a{}"
    );
    let bad_plan = ComponentAssetsPlan {
        tags: Vec::new(),
        files: BTreeMap::from([(PathBuf::new(), "x".to_string())]),
    };
    let err = write_component_assets(&bad_plan).unwrap_err();
    assert!(err.to_string().contains("cannot write component asset"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn theme_write_reports_read_and_write_errors() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"theme":["themes/a.css"]}"#);
    write_file(&dir, "themes/a.css", ".a { color: red; }");
    let site = Site::load(&dir).unwrap();
    let manifest = manifest_for(&[]);
    let out = dir.join("dist");

    let ok_plan = ThemePlan {
        links: String::new(),
        files: BTreeMap::from([(out.join("themes/a.css"), dir.join("themes/a.css"))]),
    };
    write_theme_files(&site, &ok_plan, &manifest).unwrap();
    assert!(out.join("themes/a.css").exists());

    let parentless = ThemePlan {
        links: String::new(),
        files: BTreeMap::from([(PathBuf::new(), dir.join("themes/a.css"))]),
    };
    let err = write_theme_files(&site, &parentless, &manifest).unwrap_err();
    assert!(err.to_string().contains("cannot write theme file"));

    let missing_src = ThemePlan {
        links: String::new(),
        files: BTreeMap::from([(out.join("themes/b.css"), dir.join("themes/missing.css"))]),
    };
    let err = write_theme_files(&site, &missing_src, &manifest).unwrap_err();
    assert!(err.to_string().contains("cannot read theme file"));

    write_file(&dir, "dist/blocker", "x");
    let blocked = ThemePlan {
        links: String::new(),
        files: BTreeMap::from([(out.join("blocker/sub/a.css"), dir.join("themes/a.css"))]),
    };
    let err = write_theme_files(&site, &blocked, &manifest).unwrap_err();
    assert!(err.to_string().contains("cannot create directory"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn output_validation_covers_relative_absolute_and_safety_guards() {
    let dir = make_temp();
    let root = dir.canonicalize().unwrap();
    let home = root.join("home");

    validate_out(&dir, Path::new("./dist"), None).unwrap();
    validate_out(&dir, &root.join("nested/out"), Some(&home)).unwrap();
    validate_out(&dir, Path::new("home"), None).unwrap();
    validate_out(&dir, Path::new("home"), Some(&root.join("other"))).unwrap();

    assert_eq!(normalize_output_path(Path::new("./x")), PathBuf::from("x"));
    assert_eq!(
        normalize_output_path(Path::new("a/../b")),
        PathBuf::from("b")
    );

    std::fs::create_dir_all(dir.join("dist/.git")).unwrap();
    let cases = [
        (
            PathBuf::from("../outside"),
            Some(home.clone()),
            "outside the site root",
        ),
        (PathBuf::from("."), Some(home.clone()), "site root"),
        (PathBuf::from("dist"), Some(home.clone()), ".git"),
        (PathBuf::from("home"), Some(home.clone()), "home directory"),
    ];

    for (out, home, expected) in &cases {
        let err = validate_out(&dir, out, home.as_deref()).unwrap_err();
        assert!(
            err.to_string().contains(expected),
            "{out:?} expected `{expected}`, got {err}"
        );
    }

    let err = validate_out(
        Path::new("/nonexistent-insular-root"),
        Path::new("dist"),
        None,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot canonicalize root"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_honors_injected_home_directory() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Hi</p>");
    let home = dir.canonicalize().unwrap().join("home");
    let site = Site::load(&dir).unwrap();
    let options = BuildOptions {
        out: Some(PathBuf::from("home")),
        dry_run: true,
        home: Some(home),
        ..Default::default()
    };

    let err = site.build(&options).unwrap_err();
    assert!(err.to_string().contains("home directory"), "{err}");
    assert!(!dir.join("home").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn site_read_file_reports_relative_and_outside_paths() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Hi</p>");
    let site = Site::load(&dir).unwrap();

    let err = site.read_file(&dir.join("missing.html")).unwrap_err();
    assert_eq!(err.path, PathBuf::from("missing.html"));
    assert!(err.message.contains("cannot read file"));

    let outside = PathBuf::from("/nonexistent/outside.html");
    let err = site.read_file(&outside).unwrap_err();
    assert_eq!(err.path, outside);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sidecar_layout_reports_json_and_shape_errors() {
    let dir = make_temp();
    let site = Site::load(&dir).unwrap();
    let path = Path::new("pages/a.html");

    let err = site
        .parse_sidecar_layout_from_source(path, Some("{bad"))
        .err()
        .unwrap();
    assert!(err.message.contains("sidecar JSON error"));

    let err = site
        .parse_sidecar_layout_from_source(path, Some(r#"{"layout":5}"#))
        .err()
        .unwrap();
    assert!(err.message.contains("must be a string or null"));

    let value = site
        .parse_sidecar_layout_from_source(path, Some(r#"{"layout":null}"#))
        .unwrap();
    assert_eq!(value.layout, Some(None));

    let value = site
        .parse_sidecar_layout_from_source(path, Some(r#"{"layout":"base"}"#))
        .unwrap();
    assert_eq!(value.layout, Some(Some("base".to_string())));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_props_merges_sidecar_object() {
    let dir = make_temp();
    write_file(&dir, "content/post.md", "---\ntitle: T\n---\n\nBody\n");
    let site = Site::load(&dir).unwrap();
    let parsed =
        crate::site::markdown::parse("---\ntitle: T\n---\n\nBody\n", Path::new("content/post.md"))
            .unwrap();
    let sidecar = site
        .parse_sidecar_layout_from_source(Path::new("content/post.md"), Some(r#"{"author":"Ada"}"#))
        .unwrap();
    let props = site
        .markdown_props(Path::new("content/post.md"), &parsed, &sidecar)
        .unwrap();
    assert_eq!(props.get("author"), Some(&Value::from("Ada")));
    assert_eq!(props.get("title"), Some(&Value::from("T")));

    let no_object = crate::site::build::sidecar::SidecarValue {
        layout: None,
        object: Value::Null,
    };
    let props = site
        .markdown_props(Path::new("content/post.md"), &parsed, &no_object)
        .unwrap();
    assert_eq!(props.get("title"), Some(&Value::from("T")));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn theme_plan_reports_outside_paths_and_collisions() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"theme":["themes/a.css"]}"#);
    write_file(&dir, "themes/a.css", ".a { color: red; }");
    let mut site = Site::load(&dir).unwrap();
    let out = dir.join("dist");

    site.config.theme = vec![PathBuf::from("/outside/theme.css")];
    let mut paths = BTreeSet::new();
    let mut diagnostics = Vec::new();
    let plan = plan_theme(&site, &out, &mut paths, &mut diagnostics);
    assert!(diagnostics[0].message.contains("outside the site root"));
    assert!(plan.files.is_empty());

    site.config.theme = vec![dir.join("themes/a.css")];
    let mut paths = BTreeSet::from([out.join("themes/a.css")]);
    let mut diagnostics = Vec::new();
    let plan = plan_theme(&site, &out, &mut paths, &mut diagnostics);
    assert!(diagnostics[0].message.contains("output collision"));
    assert!(plan.files.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tokens_plan_reports_collision() {
    let dir = make_temp();
    write_file(
        &dir,
        "insular.json",
        r#"{"css":{"tokens":{"brand":"red"}}}"#,
    );
    let site = Site::load(&dir).unwrap();
    let out = dir.join("dist");
    let mut paths = BTreeSet::from([out.join("insular-tokens.css")]);
    let mut links = String::new();
    let mut diagnostics = Vec::new();
    let plan = plan_tokens(&site, &out, &mut paths, &mut links, &mut diagnostics);
    assert!(diagnostics[0].message.contains("output collision"));
    assert!(plan.path.is_none());
    assert!(links.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn salt_bundle_plan_skips_empty_usage_and_reports_collision() {
    let dir = make_temp();
    let out = dir.join("dist");
    let mut diagnostics = Vec::new();
    let mut paths = BTreeSet::new();
    let bundles = plan_salt_bundles(
        &out,
        &[SaltUsage::default()],
        true,
        &mut paths,
        &mut diagnostics,
    );
    assert!(bundles.is_empty());
    assert!(diagnostics.is_empty());

    let mut usage = SaltUsage::default();
    usage.actions.insert("toggle".to_string());
    let name = salt_assets::bundle_name(&usage);
    let mut paths = BTreeSet::from([out.join(&name)]);
    let bundles = plan_salt_bundles(
        &out,
        std::slice::from_ref(&usage),
        true,
        &mut paths,
        &mut diagnostics,
    );
    assert!(bundles.is_empty());
    assert!(diagnostics[0].message.contains("output collision"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn write_pages_reports_parentless_io_error() {
    let dir = make_temp();
    let site = Site::load(&dir).unwrap();
    let page = RenderedPage {
        output_path: PathBuf::new(),
        html: "<p>x</p>".to_string(),
        nodes: Vec::new(),
        island_defs: BTreeMap::new(),
        regular_defs: BTreeMap::new(),
        markdown_body: None,
    };
    let pages = PageOutputs {
        rendered_pages: vec![page],
        page_islands: vec![BTreeSet::new()],
        page_salt: vec![SaltUsage::default()],
        page_motion: vec![crate::site::motion_assets::MotionUsage::default()],
        page_component_tags: vec![(BTreeSet::new(), BTreeSet::new())],
    };
    let island_plan = IslandPlan {
        queue: Vec::new(),
        with_css: BTreeSet::new(),
        with_js: BTreeSet::new(),
    };
    let manifest = manifest_for(&[]);
    let err = write_pages(
        &site,
        &PathBuf::new(),
        pages,
        "",
        &island_plan,
        &PageBundles {
            salt: &BTreeMap::new(),
            motion: &BTreeMap::new(),
            motion_styles: &BTreeMap::new(),
        },
        &manifest,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot write page"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_dry_run_reports_without_writing() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Hi</p>");
    write_file(&dir, "static/a.txt", "asset");
    let site = Site::load(&dir).unwrap();
    let options = BuildOptions {
        dry_run: true,
        ..Default::default()
    };
    let report = site.build(&options).unwrap();
    assert_eq!(report.pages, 1);
    assert_eq!(report.assets, 1);
    assert_eq!(report.islands, 0);
    assert!(!report.out.exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_reports_page_and_sitemap_write_errors() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Hi</p>");
    write_file(
        &dir,
        "insular.json",
        r#"{"site":{"url":"https://example.com"}}"#,
    );
    std::fs::create_dir_all(dir.join("dist/index.html")).unwrap();
    let site = Site::load(&dir).unwrap();
    let options = BuildOptions {
        clean: false,
        ..Default::default()
    };
    let err = site.build(&options).unwrap_err();
    assert!(err.to_string().contains("cannot write page"), "{err}");

    std::fs::remove_dir_all(dir.join("dist")).unwrap();
    std::fs::create_dir_all(dir.join("dist/sitemap.xml")).unwrap();
    let err = site.build(&options).unwrap_err();
    assert!(err.to_string().contains("cannot write sitemap"), "{err}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn page_urls_and_output_paths_cover_all_styles() {
    assert_eq!(
        url_for_page(Path::new("pages/index.html"), UrlStyle::File),
        "/"
    );
    assert_eq!(
        url_for_page(Path::new("content/about.md"), UrlStyle::File),
        "/about.html"
    );
    assert_eq!(
        url_for_page(Path::new("pages/about.html"), UrlStyle::File),
        "/about.html"
    );
    assert_eq!(
        output_path_for_page(Path::new("pages/index.html"), UrlStyle::File),
        PathBuf::from("index.html")
    );
    assert_eq!(
        output_path_for_page(Path::new("content/about.md"), UrlStyle::File),
        PathBuf::from("about.html")
    );
    assert_eq!(
        output_path_for_page(Path::new("pages/thing"), UrlStyle::Pretty),
        PathBuf::from("thing/index.html")
    );
    assert_eq!(
        url_for_page(Path::new("content/about.mdx"), UrlStyle::Pretty),
        "/about/"
    );
    assert_eq!(
        output_path_for_page(Path::new("content/about.mdx"), UrlStyle::Pretty),
        PathBuf::from("about/index.html")
    );
    assert_eq!(
        url_for_page(Path::new("content/about.mdx"), UrlStyle::File),
        "/about.html"
    );
    assert_eq!(
        output_path_for_page(Path::new("content/about.mdx"), UrlStyle::File),
        PathBuf::from("about.html")
    );
    assert_eq!(
        url_for_page(Path::new("pages/thing"), UrlStyle::File),
        "/thing"
    );
    assert_eq!(
        output_path_for_page(Path::new("pages/thing"), UrlStyle::File),
        PathBuf::from("thing")
    );

    let comment = Template::parse("<!-- c --><p>x</p>", Path::new("a.html")).unwrap();
    assert!(!is_full_document(&comment));
}

#[test]
fn dynamic_routes_parse_errors_and_round_trip() {
    let path = Path::new("pages/[slug].html");
    let cases = [
        ("{bad", "must be a JSON array"),
        ("{}", "must be a JSON array"),
        ("[1]", "entries must be objects"),
        ("[{}]", "missing `params`"),
        (r#"[{"params":[]}]"#, "`params` must be an object"),
        (r#"[{"params":{"slug":1}}]"#, "must be a string"),
        (r#"[{"params":{"slug":"a b"}}]"#, "not URL-safe"),
        (
            r#"[{"params":{"slug":"hello"},"props":1}]"#,
            "`props` must be an object",
        ),
        (r#"[{"params":{}}]"#, "missing param `slug`"),
    ];
    for (source, expected) in cases {
        let err = parse_dynamic_routes(path, source).err().unwrap();
        assert!(err.message.contains(expected), "{source}: {}", err.message);
    }

    let routes = parse_dynamic_routes(
        path,
        r#"[{"params":{"slug":"hello"},"props":{"title":"Hi"}}]"#,
    )
    .unwrap();
    assert_eq!(routes.len(), 1);
    assert_eq!(routes[0].canonical_key(), "slug=hello");
    let sidecar = build_synthetic_sidecar(&routes[0]);
    assert!(sidecar.contains("\"slug\":\"hello\""));
    assert!(sidecar.contains("\"title\":\"Hi\""));
}

#[test]
fn dynamic_path_substitution_covers_missing_and_extensionless_params() {
    let mut params = BTreeMap::new();
    params.insert("slug".to_string(), "hello".to_string());
    params.insert("section".to_string(), "docs".to_string());

    assert_eq!(
        substitute_dynamic_path(Path::new("pages/[slug].html"), &params).unwrap(),
        PathBuf::from("pages/hello.html")
    );
    assert_eq!(
        substitute_dynamic_path(Path::new("pages/[slug]"), &params).unwrap(),
        PathBuf::from("pages/hello")
    );
    assert_eq!(
        substitute_dynamic_path(Path::new("pages/index.html"), &params).unwrap(),
        PathBuf::from("pages/index.html")
    );
    assert_eq!(
        substitute_dynamic_path(Path::new("pages/[section]/index.html"), &params).unwrap(),
        PathBuf::from("pages/docs/index.html")
    );

    let err =
        substitute_dynamic_path(Path::new("pages/[slug].html"), &BTreeMap::new()).unwrap_err();
    assert!(err.message.contains("missing dynamic route param `slug`"));
    let err = substitute_dynamic_path(Path::new("pages/[section]/index.html"), &BTreeMap::new())
        .unwrap_err();
    assert!(
        err.message
            .contains("missing dynamic route param `section`")
    );
    let err = validate_dynamic_param_value(Path::new("pages/[slug].html"), "slug", "bad value")
        .unwrap_err();
    assert!(err.message.contains("not URL-safe"));
    assert_eq!(
        expected_dynamic_params(Path::new("pages/[section]/[slug].html")),
        vec!["section".to_string(), "slug".to_string()]
    );
}

#[test]
fn build_collections_reports_record_and_content_errors() {
    let dir = make_temp();
    let mut index = SiteIndex::default();
    index.collections.insert(
        "bad".to_string(),
        BTreeMap::from([(PathBuf::from("collections/bad/a.json"), "{bad".to_string())]),
    );
    let err = super::collections::parse_collections(&dir, &index, UrlStyle::Pretty, &Value::Null)
        .unwrap_err();
    assert!(err.to_string().contains("collection record JSON error"));

    index.collections.insert(
        "bad".to_string(),
        BTreeMap::from([(PathBuf::from("collections/bad/a.json"), "[]".to_string())]),
    );
    let err = super::collections::parse_collections(&dir, &index, UrlStyle::Pretty, &Value::Null)
        .unwrap_err();
    assert!(err.to_string().contains("must be a JSON object"));

    let mut orphan = SiteIndex::default();
    orphan.content.insert(
        PathBuf::from("orphan.md"),
        ContentEntry {
            md_path: dir.join("orphan.md"),
            sidecar: None,
        },
    );
    let collections =
        super::collections::parse_collections(&dir, &orphan, UrlStyle::Pretty, &Value::Null)
            .unwrap();
    assert!(collections.is_empty());

    let mut missing = SiteIndex::default();
    missing.content.insert(
        PathBuf::from("content/blog/missing.md"),
        ContentEntry {
            md_path: dir.join("content/blog/missing.md"),
            sidecar: None,
        },
    );
    let err = super::collections::parse_collections(&dir, &missing, UrlStyle::Pretty, &Value::Null)
        .unwrap_err();
    assert!(
        err.to_string()
            .contains("cannot read markdown content page")
    );

    write_file(&dir, "content/blog/bad.md", "---\nlayout: [\n---\n\nx\n");
    let mut malformed = SiteIndex::default();
    malformed.content.insert(
        PathBuf::from("content/blog/bad.md"),
        ContentEntry {
            md_path: dir.join("content/blog/bad.md"),
            sidecar: None,
        },
    );
    let err =
        super::collections::parse_collections(&dir, &malformed, UrlStyle::Pretty, &Value::Null)
            .unwrap_err();
    assert!(err.to_string().contains("invalid YAML frontmatter"));

    write_file(&dir, "content/blog/b.md", "---\ntitle: B\n---\n\nB\n");
    write_file(&dir, "content/blog/a.md", "---\ntitle: A\n---\n\nA\n");
    let mut ordered = SiteIndex::default();
    for name in ["b", "a"] {
        ordered.content.insert(
            PathBuf::from(format!("content/blog/{name}.md")),
            ContentEntry {
                md_path: dir.join(format!("content/blog/{name}.md")),
                sidecar: None,
            },
        );
    }
    let collections =
        super::collections::parse_collections(&dir, &ordered, UrlStyle::Pretty, &Value::Null)
            .unwrap();
    let records = &collections["blog"];
    assert_eq!(records[0].get("title"), Some(&Value::from("A")));
    assert_eq!(records[1].get("title"), Some(&Value::from("B")));
    assert_eq!(records[0].get("url"), Some(&Value::from("/blog/a/")));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_assets_walks_every_expression_position() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/card.html",
        r#"<div title="{{ title }}"><slot></slot><slot name="body"></slot></div>"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/card.html">
<div :if="static('n1.png')"></div>
<div :else-if="static('n2.png') || static('n3.png')" :html="static('n4.png')"></div>
<p :if="!static('n5.png')">{{ static('n6.png') }}</p>
<card class="{{ static('n7.png') }}" title="{{ static('n8.png') }}" :if="static('n9.png')" :each="x in static('n10.png')">
  {{ static('n11.png') }}
  <template slot="body">{{ static('n12.png') }}</template>
</card>
<div :if="true"></div>
<card :else-if="static('n13.png')"></card>
<p :if="(static('n14.png') == static('n15.png')) || (static('n16.png') != static('n17.png')) || (static('n18.png') &lt; static('n19.png')) || (static('n20.png') &lt;= static('n21.png')) || (static('n22.png') &gt; static('n23.png')) || (static('n24.png') &gt;= static('n25.png')) || (static('n26.png') && static('n27.png')) || (static('n28.png') ?? static('n29.png'))">ops</p>
<p>{{ static('missing-a.png') }} {{ components('missing.css') }} {{ static('one.png', 'two') }} {{ static(name) }} {{ root('/about') }}</p>
<p>{{ static('n32.png') ? static('n33.png') : static('n34.png') }}</p>
<p class="{{ [static('n35.png'), { 'a': static('n36.png') }] }}"></p>"#,
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let text = diagnostics
        .iter()
        .map(|d| d.message.clone())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        text.contains("missing asset `static('missing-a.png')`"),
        "{text}"
    );
    assert!(
        text.contains("missing asset `components('missing.css')`"),
        "{text}"
    );
    assert!(text.contains("missing asset `static('n1.png')`"), "{text}");
    assert!(text.contains("missing asset `static('n12.png')`"), "{text}");
    assert!(text.contains("missing asset `static('n33.png')`"), "{text}");
    assert!(text.contains("missing asset `static('n35.png')`"), "{text}");
    assert!(text.contains("missing asset `static('n36.png')`"), "{text}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_reports_html_page_errors() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Hi</p>");
    write_file(&dir, "pages/index.json", "{bad");
    let site = Site::load(&dir).unwrap();
    assert!(site.check()[0].message.contains("sidecar JSON error"));

    write_file(&dir, "pages/index.json", r#"{"layout":5}"#);
    let site = Site::load(&dir).unwrap();
    assert!(site.check()[0].message.contains("must be a string or null"));

    write_file(&dir, "pages/index.json", r#"{"site":{}}"#);
    let site = Site::load(&dir).unwrap();
    assert!(
        site.check()[0]
            .message
            .contains("reserved prop name `site`")
    );

    write_file(&dir, "pages/index.json", "{}");
    let site = Site::load(&dir).unwrap();
    std::fs::remove_file(dir.join("pages/index.html")).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("cannot read file"))
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_reports_layout_slots_full_document_and_missing_layout() {
    let dir = make_temp();
    write_file(&dir, "layouts/base.html", "<main><slot></slot></main>");
    write_file(
        &dir,
        "pages/slots.html",
        r#"<template slot="header"><span>H</span></template><p>Hi</p>"#,
    );
    write_file(
        &dir,
        "pages/full.html",
        "<!DOCTYPE html><html><body><p>Hi</p></body></html>",
    );
    write_file(&dir, "pages/plain.html", "<p>Hi</p>");
    write_file(&dir, "pages/plain.json", r#"{"layout":"base"}"#);
    write_file(&dir, "pages/optout.html", "<p>Hi</p>");
    write_file(&dir, "pages/optout.json", r#"{"layout":null}"#);
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let text = diagnostics
        .iter()
        .map(|d| d.message.clone())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("no layout is selected"), "{text}");

    write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let text = diagnostics
        .iter()
        .map(|d| d.message.clone())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!text.contains("no layout is selected"));
    assert!(
        text.contains("full-document pages cannot use a layout"),
        "{text}"
    );

    write_file(&dir, "insular.json", r#"{"layout":"missing"}"#);
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("missing layout `missing`")),
        "{diagnostics:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_reports_markdown_errors_and_strict_layout_checks() {
    let dir = make_temp();
    write_file(&dir, "layouts/base.html", "<main><slot></slot></main>");
    write_file(&dir, "content/post.md", "---\ntitle: Hi\n---\n\nBody\n");
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    write_file(&dir, "content/post.md", "---\nlayout: base\n---\n\nBody\n");
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty());

    write_file(
        &dir,
        "content/post.md",
        "---\nlayout: missing\n---\n\nBody\n",
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("missing layout `missing`")),
        "{diagnostics:?}"
    );

    write_file(&dir, "content/post.md", "---\ntitle: Hi\n---\n\nBody\n");
    write_file(&dir, "content/post.json", r#"{"site":{}}"#);
    let site = Site::load(&dir).unwrap();
    assert!(
        site.check()[0]
            .message
            .contains("reserved prop name `site`")
    );

    write_file(&dir, "content/post.json", r#"{"layout":5}"#);
    let site = Site::load(&dir).unwrap();
    assert!(site.check()[0].message.contains("must be a string or null"));

    write_file(&dir, "content/post.json", "{bad");
    let site = Site::load(&dir).unwrap();
    assert!(site.check()[0].message.contains("sidecar JSON error"));

    std::fs::remove_file(dir.join("content/post.json")).unwrap();
    let site = Site::load(&dir).unwrap();
    write_file(&dir, "content/post.md", "---\nlayout: [\n---\n\nBody\n");
    let diagnostics = site.check();
    assert!(diagnostics[0].message.contains("invalid YAML frontmatter"));

    write_file(&dir, "content/post.md", "---\ntitle: Hi\n---\n\nBody\n");
    let site = Site::load(&dir).unwrap();
    std::fs::remove_file(dir.join("content/post.md")).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("cannot read file"))
    );

    write_file(&dir, "content/post.md", "---\ntitle: Hi\n---\n\nBody\n");
    write_file(&dir, "insular.json", r#"{"prop_check":"lenient"}"#);
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_reports_dynamic_route_manifest_and_css_read_errors() {
    let dir = make_temp();
    write_file(&dir, "pages/[slug].html", "<p>{{ slug }}</p>");
    write_file(&dir, "pages/[slug].json", "{bad");
    let site = Site::load(&dir).unwrap();
    assert!(site.check()[0].message.contains("must be a JSON array"));

    let dir2 = make_temp();
    write_file(&dir2, "pages/index.html", "<p>Hi</p>");
    write_file(&dir2, "static/a.txt", "asset");
    let site = Site::load(&dir2).unwrap();
    std::fs::remove_file(dir2.join("static/a.txt")).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("cannot build asset manifest")),
        "{diagnostics:?}"
    );

    let dir3 = make_temp();
    write_file(
        &dir3,
        "insular.json",
        r#"{"theme":["themes/missing.css"],"css":{"validate":true}}"#,
    );
    let site = Site::load(&dir3).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("cannot read file")),
        "{diagnostics:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
    let _ = std::fs::remove_dir_all(&dir3);
}

#[test]
fn component_asset_plan_reports_all_errors() {
    let dir = make_temp();
    write_file(&dir, "insular.json", "{}");
    write_file(&dir, "components/card.html", "<div></div>");
    write_file(&dir, "components/card.css", ".card { color: red; }");
    write_file(&dir, "components/card.js", "export {};");
    let site = Site::load(&dir).unwrap();
    let out = dir.join("dist");
    let def = def_at(&dir.join("components/card.html"), "card", "<div></div>");
    let mut regular = BTreeMap::new();
    regular.insert("card".to_string(), def.clone());
    let page = RenderedPage {
        output_path: PathBuf::from("index.html"),
        html: String::new(),
        nodes: Vec::new(),
        island_defs: BTreeMap::new(),
        regular_defs: regular.clone(),
        markdown_body: None,
    };

    let empty_manifest = manifest_for(&[]);
    let mut diagnostics = Vec::new();
    let plan = plan_component_assets(
        &site,
        std::slice::from_ref(&page),
        &dir.join("components"),
        &out,
        &empty_manifest,
        &mut BTreeSet::new(),
        &mut diagnostics,
    );
    let text = diagnostics
        .iter()
        .map(|d| d.message.clone())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("cannot hash component CSS"), "{text}");
    assert!(text.contains("cannot hash component JS"), "{text}");
    assert!(plan.files.is_empty());

    let manifest = manifest_for(&[
        ("/components/card.css", "/components/card.h.css"),
        ("/components/card.js", "/components/card.h.js"),
    ]);
    let mut diagnostics = Vec::new();
    let mut paths = BTreeSet::from([
        out.join("components/card.h.css"),
        out.join("components/card.h.js"),
    ]);
    let plan = plan_component_assets(
        &site,
        std::slice::from_ref(&page),
        &dir.join("components"),
        &out,
        &manifest,
        &mut paths,
        &mut diagnostics,
    );
    let text = diagnostics
        .iter()
        .map(|d| d.message.clone())
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(text.matches("output collision").count(), 2, "{text}");
    assert!(plan.files.is_empty());

    write_file(&dir, "components/bad.css", ".a {");
    let mut bad_def = (*def_at(&dir.join("components/bad.html"), "bad", "<div></div>")).clone();
    bad_def.path = dir.join("components/bad.html");
    bad_def.scope_class = Some("scope-x".to_string());
    let bad = Rc::new(bad_def);
    let mut bad_regular = BTreeMap::new();
    bad_regular.insert("bad".to_string(), bad);
    let bad_page = RenderedPage {
        output_path: PathBuf::from("index.html"),
        html: String::new(),
        nodes: Vec::new(),
        island_defs: BTreeMap::new(),
        regular_defs: bad_regular,
        markdown_body: None,
    };
    let bad_manifest = manifest_for(&[("/components/bad.css", "/components/bad.h.css")]);
    let mut diagnostics = Vec::new();
    let plan = plan_component_assets(
        &site,
        std::slice::from_ref(&bad_page),
        &dir.join("components"),
        &out,
        &bad_manifest,
        &mut BTreeSet::new(),
        &mut diagnostics,
    );
    assert!(
        diagnostics[0]
            .message
            .contains("cannot scope component CSS"),
        "{diagnostics:?}"
    );
    assert!(plan.files.is_empty());

    let css_path = dir.join("components/card.css");
    chmod(&css_path, 0o000);
    let mut diagnostics = Vec::new();
    let plan = plan_component_assets(
        &site,
        std::slice::from_ref(&page),
        &dir.join("components"),
        &out,
        &manifest,
        &mut BTreeSet::new(),
        &mut diagnostics,
    );
    chmod(&css_path, 0o644);
    let text = diagnostics
        .iter()
        .map(|d| d.message.clone())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("cannot read component CSS"), "{text}");
    assert!(!plan.files.contains_key(&out.join("components/card.h.css")));

    let js_path = dir.join("components/card.js");
    chmod(&js_path, 0o000);
    let mut diagnostics = Vec::new();
    let plan = plan_component_assets(
        &site,
        std::slice::from_ref(&page),
        &dir.join("components"),
        &out,
        &manifest,
        &mut BTreeSet::new(),
        &mut diagnostics,
    );
    chmod(&js_path, 0o644);
    let text = diagnostics
        .iter()
        .map(|d| d.message.clone())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("cannot read component JS"), "{text}");
    assert!(!plan.files.contains_key(&out.join("components/card.h.js")));

    write_file(&dir, "components/ts-card.html", "<div></div>");
    write_file(&dir, "components/ts-card.ts", "export const x: number = 1;");
    let ts_def = def_at(
        &dir.join("components/ts-card.html"),
        "ts-card",
        "<div></div>",
    );
    let mut ts_regular = BTreeMap::new();
    ts_regular.insert("ts-card".to_string(), ts_def);
    let ts_page = RenderedPage {
        output_path: PathBuf::from("index.html"),
        html: String::new(),
        nodes: Vec::new(),
        island_defs: BTreeMap::new(),
        regular_defs: ts_regular,
        markdown_body: None,
    };
    let ts_manifest = manifest_for(&[("/components/ts-card.js", "/components/ts-card.h.js")]);
    let mut diagnostics = Vec::new();
    let plan = plan_component_assets(
        &site,
        std::slice::from_ref(&ts_page),
        &dir.join("components"),
        &out,
        &ts_manifest,
        &mut BTreeSet::new(),
        &mut diagnostics,
    );
    assert!(
        diagnostics[0]
            .message
            .contains("cannot find compiled component JS"),
        "{diagnostics:?}"
    );
    assert!(plan.files.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn island_plan_reports_missing_collisions_and_read_errors() {
    let dir = make_temp();
    write_file(&dir, "insular.json", "{}");
    let site = Site::load(&dir).unwrap();
    let out = dir.join("dist");
    let components = dir.join("components");
    write_file(&dir, "components/card.html", "<div></div>");

    let mut diagnostics = Vec::new();
    let plan = plan_islands(
        &site,
        &out,
        &BTreeSet::from(["ghost".to_string()]),
        &BTreeMap::new(),
        &mut BTreeSet::new(),
        &mut diagnostics,
        &crate::site::tsx::ClientImports::default(),
    );
    assert!(diagnostics[0].message.contains("has no matching component"));
    assert!(!plan.queue.is_empty());

    let def = def_at(&components.join("card.html"), "card", "<div></div>");
    let mut defs = BTreeMap::new();
    defs.insert("card".to_string(), def.clone());
    let mut diagnostics = Vec::new();
    let mut paths = BTreeSet::from([out.join("islands/card.view.js")]);
    let plan = plan_islands(
        &site,
        &out,
        &BTreeSet::from(["card".to_string()]),
        &defs,
        &mut paths,
        &mut diagnostics,
        &crate::site::tsx::ClientImports::default(),
    );
    assert!(diagnostics[0].message.contains("output collision"));
    assert!(
        !plan
            .queue
            .iter()
            .any(|(path, _)| path.ends_with("card.view.js"))
    );

    write_file(&dir, "components/card.css", ".card { color: red; }");
    write_file(&dir, "components/card.js", "export {};");
    let mut diagnostics = Vec::new();
    let mut paths = BTreeSet::from([
        out.join("islands/card.css"),
        out.join("islands/card.js"),
        out.join("islands/runtime.js"),
    ]);
    let plan = plan_islands(
        &site,
        &out,
        &BTreeSet::from(["card".to_string()]),
        &defs,
        &mut paths,
        &mut diagnostics,
        &crate::site::tsx::ClientImports::default(),
    );
    let text = diagnostics
        .iter()
        .map(|d| d.message.clone())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.matches("output collision").count() >= 3, "{text}");
    assert!(plan.with_css.is_empty());
    assert!(plan.with_js.is_empty());

    let css_path = dir.join("components/card.css");
    chmod(&css_path, 0o000);
    let mut diagnostics = Vec::new();
    let plan = plan_islands(
        &site,
        &out,
        &BTreeSet::from(["card".to_string()]),
        &defs,
        &mut BTreeSet::new(),
        &mut diagnostics,
        &crate::site::tsx::ClientImports::default(),
    );
    chmod(&css_path, 0o644);
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("cannot read island CSS")),
        "{diagnostics:?}"
    );
    assert!(plan.with_css.is_empty());

    let js_path = dir.join("components/card.js");
    chmod(&js_path, 0o000);
    let mut diagnostics = Vec::new();
    let plan = plan_islands(
        &site,
        &out,
        &BTreeSet::from(["card".to_string()]),
        &defs,
        &mut BTreeSet::new(),
        &mut diagnostics,
        &crate::site::tsx::ClientImports::default(),
    );
    chmod(&js_path, 0o644);
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("cannot read island JS")),
        "{diagnostics:?}"
    );
    assert!(plan.with_js.is_empty());

    write_file(&dir, "components/bad.html", "<div></div>");
    write_file(&dir, "components/bad.ts", "const = ;");
    let bad_def = def_at(&components.join("bad.html"), "bad", "<div></div>");
    let mut bad_defs = BTreeMap::new();
    bad_defs.insert("bad".to_string(), bad_def);
    let mut diagnostics = Vec::new();
    let plan = plan_islands(
        &site,
        &out,
        &BTreeSet::from(["bad".to_string()]),
        &bad_defs,
        &mut BTreeSet::new(),
        &mut diagnostics,
        &crate::site::tsx::ClientImports::default(),
    );
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("cannot compile island TypeScript")),
        "{diagnostics:?}"
    );
    assert!(plan.with_js.is_empty());

    let ts_path = dir.join("components/bad.ts");
    chmod(&ts_path, 0o000);
    let mut diagnostics = Vec::new();
    let plan = plan_islands(
        &site,
        &out,
        &BTreeSet::from(["bad".to_string()]),
        &bad_defs,
        &mut BTreeSet::new(),
        &mut diagnostics,
        &crate::site::tsx::ClientImports::default(),
    );
    chmod(&ts_path, 0o644);
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("cannot read island TypeScript")),
        "{diagnostics:?}"
    );
    assert!(plan.with_js.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn island_plan_rejects_non_utf8_handwritten_island_sources() {
    let cases = [
        ("js", "components/card.html", "cannot read island JS"),
        (
            "ts",
            "components/card.html",
            "cannot read island TypeScript",
        ),
        ("tsx", "components/card.tsx", "cannot read TSX island"),
    ];

    for (extension, component_path, expected) in cases {
        let dir = make_temp();
        write_file(&dir, "insular.json", "{}");
        let site = Site::load(&dir).unwrap();
        let out = dir.join("dist");
        let components = dir.join("components");
        let component = dir.join(component_path);
        write_file(&dir, component_path, "<div></div>");
        let source = components.join(format!("card.{extension}"));

        std::fs::write(&source, [0xff, 0xfe, b'e']).unwrap();
        let mut defs = BTreeMap::new();
        defs.insert(
            "card".to_string(),
            def_at(&component, "card", "<div></div>"),
        );
        let mut diagnostics = Vec::new();
        let plan = plan_islands(
            &site,
            &out,
            &BTreeSet::from(["card".to_string()]),
            &defs,
            &mut BTreeSet::new(),
            &mut diagnostics,
            &crate::site::tsx::ClientImports::default(),
        );
        let text = diagnostics
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains(expected), "{extension}: {text}");
        assert!(text.contains("valid UTF-8"), "{extension}: {text}");
        assert!(plan.with_js.is_empty(), "{extension}");
        assert!(
            !plan
                .queue
                .iter()
                .any(|(path, _)| path.ends_with("islands/card.js")),
            "{extension}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn task(logical: &str) -> RenderTask {
    RenderTask {
        logical_path: PathBuf::from(logical),
        template_path: PathBuf::from(logical),
        sidecar: None,
        source: RenderSource::Html,
    }
}

#[test]
fn sitemap_glob_matching_and_xml_escaping() {
    let dir = make_temp();
    let out = dir.join("dist");
    std::fs::create_dir_all(&out).unwrap();

    let mut sitemap = BTreeMap::new();
    sitemap.insert(
        "exclude".to_string(),
        Value::List(vec![
            Value::from("/blog/**"),
            Value::from("/**/draft*"),
            Value::from("/a/*c"),
            Value::from("/x/**/z"),
            Value::from("*"),
            Value::Int(1),
            Value::from("/tail/**"),
            Value::from("/draft*"),
            Value::from("/dbl**"),
        ]),
    );
    let mut site = BTreeMap::new();
    site.insert("url".to_string(), Value::from("https://example.com/"));
    site.insert("sitemap".to_string(), Value::Map(sitemap));
    let site = Value::Map(site);

    let tasks = vec![
        task("pages/index.html"),
        task("pages/blog/post.html"),
        task("pages/a/draft-1.html"),
        task("pages/a/b/c.html"),
        task("pages/x/a/b.html"),
        task("pages/a/index.html"),
        task("pages/draft.html"),
        task("pages/a&b<c>d\"e'f.html"),
        task("pages/dbl.html"),
    ];
    generate_sitemap_and_robots(&out, &site, &tasks, UrlStyle::Pretty).unwrap();
    let sitemap = std::fs::read_to_string(out.join("sitemap.xml")).unwrap();
    let robots = std::fs::read_to_string(out.join("robots.txt")).unwrap();

    assert!(sitemap.contains("https://example.com/a/b/c/"), "{sitemap}");
    assert!(sitemap.contains("https://example.com/x/a/b/"), "{sitemap}");
    assert!(
        sitemap.contains("https://example.com/a&amp;b&lt;c&gt;d&quot;e&apos;f/"),
        "{sitemap}"
    );
    assert!(!sitemap.contains("blog/post"), "{sitemap}");
    assert!(!sitemap.contains("draft-1"), "{sitemap}");
    assert!(!sitemap.contains("example.com/draft/"), "{sitemap}");
    assert!(!sitemap.contains("example.com/dbl/"), "{sitemap}");

    assert!(robots.contains("Disallow: /blog/\n"), "{robots}");
    assert!(robots.contains("Disallow: /a/\n"), "{robots}");
    assert!(robots.contains("Disallow: /x/\n"), "{robots}");
    assert!(robots.contains("Disallow: /tail/\n"), "{robots}");
    assert!(robots.contains("Disallow: /draft/\n"), "{robots}");
    assert!(
        robots.contains("Sitemap: https://example.com/sitemap.xml\n"),
        "{robots}"
    );

    let mut site_no_exclude = BTreeMap::new();
    site_no_exclude.insert("url".to_string(), Value::from("https://example.com"));
    site_no_exclude.insert(
        "sitemap".to_string(),
        Value::Map(BTreeMap::from([("exclude".to_string(), Value::from("/x"))])),
    );
    generate_sitemap_and_robots(
        &out,
        &Value::Map(site_no_exclude.clone()),
        &[task("pages/index.html")],
        UrlStyle::Pretty,
    )
    .unwrap();

    std::fs::remove_file(out.join("robots.txt")).unwrap();
    std::fs::create_dir(out.join("robots.txt")).unwrap();
    let err = generate_sitemap_and_robots(
        &out,
        &Value::Map(site_no_exclude),
        &[task("pages/index.html")],
        UrlStyle::Pretty,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot write robots.txt"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn prepare_build_reports_static_and_image_collisions() {
    let dir = make_temp();
    let static_content = "<p>static</p>";
    write_file(&dir, "static/foo.html", static_content);
    let hash = crate::site::assets::content_hash(static_content.as_bytes());
    write_file(
        &dir,
        &format!("pages/static/foo.{hash}.html"),
        "<p>page</p>",
    );
    write_file(&dir, "insular.json", r#"{"url_style":"file"}"#);
    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(err.to_string().contains("output collision"), "{err}");

    let dir2 = make_temp();
    write_file(
        &dir2,
        "insular.json",
        r#"{"images":{"widths":[],"formats":[]}}"#,
    );
    write_file(&dir2, "pages/index.html", "<p>Hi</p>");
    let mut img = image::RgbImage::new(2, 2);
    for (x, y, pixel) in img.enumerate_pixels_mut() {
        *pixel = image::Rgb([(x * 100) as u8, (y * 100) as u8, 128]);
    }
    let mut buf = Vec::new();
    image::DynamicImage::ImageRgb8(img)
        .write_to(
            &mut std::io::Cursor::new(&mut buf),
            image::ImageFormat::Jpeg,
        )
        .unwrap();
    write_file(&dir2, "assets/images/hero.jpg", "");
    std::fs::write(dir2.join("assets/images/hero.jpg"), &buf).unwrap();
    write_file(&dir2, "assets/images/hero.jpeg", "");
    std::fs::write(dir2.join("assets/images/hero.jpeg"), &buf).unwrap();
    let site = Site::load(&dir2).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(err.to_string().contains("output collision"), "{err}");

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}
