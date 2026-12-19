use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::site::build::component_outputs::ComponentAssetsPlan;
use crate::site::build::page_write::{PageOutputs, write_pages};
use crate::site::build::salt_bundles::write_salt_bundles;
use crate::site::build::theme::{ThemePlan, write_theme_files};
use crate::site::build::tokens::{TokensPlan, write_tokens};
use crate::site::build::write::{prepare_output_dir, write_component_assets};
use crate::site::pipeline::render::RenderedPage;
use crate::site::salt_assets::SaltUsage;

#[test]
fn output_helpers_report_io_errors() {
    let dir = make_temp();
    write_file(&dir, "blocker", "x");
    write_file(&dir, "dist/blocker", "x");
    write_file(&dir, "insular.json", "{}");
    let site = Site::load(&dir).unwrap();
    let manifest = crate::site::assets::AssetManifest::for_test(BTreeMap::new());
    let out = dir.join("dist");

    let err = prepare_output_dir(&dir.join("blocker"), true).unwrap_err();
    assert!(err.to_string().contains("cannot clean out"));
    let err = prepare_output_dir(&dir.join("blocker/sub"), false).unwrap_err();
    assert!(err.to_string().contains("cannot create out"));

    let plan = ComponentAssetsPlan {
        tags: Vec::new(),
        files: BTreeMap::from([(out.join("blocker/sub/a.css"), "a{}".to_string())]),
    };
    let err = write_component_assets(&plan).unwrap_err();
    assert!(err.to_string().contains("cannot create directory"));

    let theme = ThemePlan {
        links: String::new(),
        files: BTreeMap::from([(out.join("blocker/sub/a.css"), dir.join("insular.json"))]),
    };
    let err = write_theme_files(&site, &theme, &manifest).unwrap_err();
    assert!(err.to_string().contains("cannot create directory"));

    let tokens = TokensPlan {
        path: Some(dir.join("missing-dir/tokens.css")),
        content: Some(":root{}".to_string()),
    };
    let err = write_tokens(&tokens).unwrap_err();
    assert!(err.to_string().contains("cannot write tokens CSS"));

    let mut bundles = BTreeMap::new();
    bundles.insert(
        "hash".to_string(),
        (dir.join("missing-dir/salt.js"), SaltUsage::default()),
    );
    let err = write_salt_bundles(&bundles).unwrap_err();
    assert!(err.to_string().contains("cannot write salt bundle"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn write_pages_covers_directory_salt_fallback_and_markdown_errors() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"markdown_output":true}"#);
    let site = Site::load(&dir).unwrap();
    write_file(&dir, "out/blocker", "x");
    let page = RenderedPage {
        output_path: PathBuf::from("blocker/page.html"),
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
        page_component_tags: vec![(BTreeSet::new(), BTreeSet::new())],
    };
    let island_plan = crate::site::build::islands::IslandPlan {
        queue: Vec::new(),
        with_css: BTreeSet::new(),
        with_js: BTreeSet::new(),
    };
    let manifest = crate::site::assets::AssetManifest::for_test(BTreeMap::new());
    let err = write_pages(
        &site,
        &dir.join("out"),
        pages,
        "",
        &island_plan,
        &BTreeMap::new(),
        &manifest,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot create directory"));

    let mut salt = SaltUsage::default();
    salt.actions.insert("toggle".to_string());
    let page = RenderedPage {
        output_path: PathBuf::from("index.html"),
        html: "<p>x</p>".to_string(),
        nodes: Vec::new(),
        island_defs: BTreeMap::new(),
        regular_defs: BTreeMap::new(),
        markdown_body: None,
    };
    let pages = PageOutputs {
        rendered_pages: vec![page],
        page_islands: vec![BTreeSet::new()],
        page_salt: vec![salt],
        page_component_tags: vec![(BTreeSet::new(), BTreeSet::new())],
    };
    write_pages(
        &site,
        &dir.join("out"),
        pages,
        "",
        &island_plan,
        &BTreeMap::new(),
        &manifest,
    )
    .unwrap();
    let html = std::fs::read_to_string(dir.join("out/index.html")).unwrap();
    assert!(html.contains("/salt.js"), "{html}");

    std::fs::create_dir_all(dir.join("out2/index.md")).unwrap();
    let page = RenderedPage {
        output_path: PathBuf::from("index.html"),
        html: "<p>x</p>".to_string(),
        nodes: Vec::new(),
        island_defs: BTreeMap::new(),
        regular_defs: BTreeMap::new(),
        markdown_body: Some("# X\n".to_string()),
    };
    let pages = PageOutputs {
        rendered_pages: vec![page],
        page_islands: vec![BTreeSet::new()],
        page_salt: vec![SaltUsage::default()],
        page_component_tags: vec![(BTreeSet::new(), BTreeSet::new())],
    };
    let err = write_pages(
        &site,
        &dir.join("out2"),
        pages,
        "",
        &island_plan,
        &BTreeMap::new(),
        &manifest,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot write markdown page"));

    let _ = std::fs::remove_dir_all(&dir);
}
