//! Build preparation: output validation, tasks, manifest, and page rendering.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;

use insular_core::Diagnostic;
use insular_core::template::ast::ComponentDef;

use super::output::{insert_output_path, validate_out};
use super::{BuildOptions, RenderTask, Site, SiteError};
use crate::runtime::paths::posix_path;
use crate::site::assets::{AssetFunctions, AssetManifest};
use crate::site::images::{ImageVariant, process_images};
use crate::site::pipeline::render::RenderedPage;

pub(super) struct BuildPlan {
    pub(super) out: PathBuf,
    pub(super) tasks: Vec<RenderTask>,
    pub(super) manifest: AssetManifest,
    pub(super) components_root: PathBuf,
    pub(super) image_variants: Vec<ImageVariant>,
    pub(super) rendered_pages: Vec<RenderedPage>,
    pub(super) static_queue: Vec<(PathBuf, PathBuf)>,
    pub(super) image_queue: Vec<(PathBuf, Vec<u8>)>,
    pub(super) output_paths: BTreeSet<PathBuf>,
    pub(super) island_defs: BTreeMap<String, Rc<ComponentDef>>,
    pub(super) diagnostics: Vec<Diagnostic>,
}

pub(super) fn prepare_build(site: &Site, options: &BuildOptions) -> Result<BuildPlan, SiteError> {
    let out = options.out.as_ref().unwrap_or(&site.config.out);

    validate_out(&site.root, out, options.home.as_deref())?;

    let out = site.root.join(out);

    let mut diagnostics = Vec::new();
    diagnostics.extend(site.component_sidecar_diagnostics.iter().cloned());

    let tasks = match site.collect_render_tasks() {
        Ok(tasks) => tasks,
        Err(err) => {
            diagnostics.push(err);
            return Err(SiteError::Diagnostics(diagnostics));
        }
    };

    let components_root = site.root.join("components");
    let mut manifest =
        AssetManifest::build(&site.root, &components_root, &site.index.static_files)?;
    let image_variants = process_images(&site.root, &site.config.images)?;
    manifest.add_image_variants(&image_variants);
    let asset_functions = Rc::new(
        AssetFunctions::new(manifest.clone(), site.config.url_style).with_json_root(&site.root),
    );

    let mut static_queue: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut image_queue: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    let mut output_paths: BTreeSet<PathBuf> = BTreeSet::new();
    let mut island_defs: BTreeMap<String, Rc<ComponentDef>> = BTreeMap::new();

    let (rendered_pages, mut render_diagnostics) =
        crate::site::pipeline::render::render_pages(site, &tasks, &asset_functions);
    diagnostics.append(&mut render_diagnostics);
    site.append_markdown_component_diagnostics(&mut diagnostics);

    for page in &rendered_pages {
        let output_path = out.join(&page.output_path);

        if !insert_output_path(&mut output_paths, &output_path) {
            diagnostics.push(Diagnostic::new(
                &page.output_path,
                1,
                1,
                format!("output collision at `{}`", output_path.display()),
            ));
        }
        island_defs.extend(page.island_defs.clone());
    }

    for (relative, source) in &site.index.static_files {
        let logical = format!("/{}", posix_path(relative));
        // The manifest is built from the same static-file keys, so every key
        // has a hashed URL.
        let hashed_url = &manifest.logical_urls()[&logical];
        let output_path = out.join(hashed_url.trim_start_matches('/'));

        if !insert_output_path(&mut output_paths, &output_path) {
            diagnostics.push(Diagnostic::new(
                relative,
                1,
                1,
                format!("output collision at `{}`", output_path.display()),
            ));
            continue;
        }

        static_queue.push((output_path, source.clone()));
    }

    for variant in &image_variants {
        let output_path = out.join(&variant.output_path);

        if !insert_output_path(&mut output_paths, &output_path) {
            diagnostics.push(Diagnostic::new(
                &variant.output_path,
                1,
                1,
                format!("output collision at `{}`", output_path.display()),
            ));
            continue;
        }
        image_queue.push((output_path, variant.bytes.clone()));
    }

    Ok(BuildPlan {
        out,
        tasks,
        manifest,
        components_root,
        image_variants,
        rendered_pages,
        static_queue,
        image_queue,
        output_paths,
        island_defs,
        diagnostics,
    })
}
