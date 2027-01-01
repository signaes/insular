//! Writing rendered pages with injected assets.

use std::collections::BTreeSet;
use std::path::Path;

use super::islands::IslandPlan;
use super::motion_bundles::{MotionBundles, MotionStyleBundles};
use super::page::{inject_head_start, inject_theme_links};
use super::salt_bundles::SaltBundles;
use super::{Site, SiteError};
use crate::site::assets::AssetManifest;
use crate::site::component_assets;
use crate::site::island_assets;
use crate::site::motion_assets::{self, MotionUsage};
use crate::site::pipeline::render::RenderedPage;
use crate::site::salt_assets::{self, SaltUsage};

pub(super) struct PageOutputs {
    pub(super) rendered_pages: Vec<RenderedPage>,
    pub(super) page_islands: Vec<BTreeSet<String>>,
    pub(super) page_salt: Vec<SaltUsage>,
    pub(super) page_motion: Vec<MotionUsage>,
    pub(super) page_component_tags: Vec<(BTreeSet<String>, BTreeSet<String>)>,
}

/// Client bundles injected into each rendered page.
pub(super) struct PageBundles<'a> {
    pub(super) salt: &'a SaltBundles,
    pub(super) motion: &'a MotionBundles,
    pub(super) motion_styles: &'a MotionStyleBundles,
}

pub(super) fn write_pages(
    site: &Site,
    out: &Path,
    pages: PageOutputs,
    theme_links: &str,
    island_plan: &IslandPlan,
    bundles: &PageBundles<'_>,
    manifest: &AssetManifest,
) -> Result<(), SiteError> {
    let PageOutputs {
        rendered_pages,
        page_islands,
        page_salt,
        page_motion,
        page_component_tags,
    } = pages;

    for ((((page, names), salt), motion), (css_tags, js_tags)) in rendered_pages
        .into_iter()
        .zip(page_islands)
        .zip(page_salt)
        .zip(page_motion)
        .zip(page_component_tags)
    {
        let path = out.join(&page.output_path);

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| SiteError::Io(format!("cannot create directory: {err}")))?;
        }

        let mut html = page.html;
        let page_motion_styles = motion_assets::collect_styles_from_nodes(&page.nodes);

        if !page_motion_styles.is_empty() {
            let hash = page_motion_styles.hash();
            let src = bundles
                .motion_styles
                .get(&hash)
                .and_then(|(path, _)| path.file_name())
                .map(|name| format!("/{}", name.to_string_lossy()))
                .unwrap_or_else(|| "/motion.css".to_string());
            html = inject_head_start(
                &html,
                &format!("<link rel=\"stylesheet\" href=\"{src}\">\n"),
            );
        }

        if has_component_assets(&css_tags, &js_tags) {
            html = component_assets::inject_component_assets(&html, &css_tags, &js_tags);
        }

        let html = if theme_links.is_empty() {
            html
        } else {
            inject_theme_links(&html, theme_links)
        };

        let html = if names.is_empty() {
            html
        } else {
            island_assets::inject_island_assets(
                &html,
                &names,
                &island_plan.with_css,
                &island_plan.with_js,
                "/islands/",
            )
        };

        let html = if salt.is_empty() {
            html
        } else {
            let hash = salt.hash();
            let src = bundles
                .salt
                .get(&hash)
                .and_then(|(path, _)| path.file_name())
                .map(|name| format!("/{}", name.to_string_lossy()))
                .unwrap_or_else(|| "/salt.js".to_string());
            salt_assets::inject_salt_script(&html, &src)
        };

        let html = if motion.is_empty() {
            html
        } else {
            let hash = motion.hash();
            let src = bundles
                .motion
                .get(&hash)
                .and_then(|(path, _)| path.file_name())
                .map(|name| format!("/{}", name.to_string_lossy()))
                .unwrap_or_else(|| "/motion.js".to_string());
            let html = motion_assets::inject_motion_styles(&html);
            motion_assets::inject_motion_script(&html, &src)
        };

        let html = manifest.rewrite_refs(&html);

        std::fs::write(&path, html)
            .map_err(|err| SiteError::Io(format!("cannot write page: {err}")))?;

        if let Some(body) =
            markdown_body_for_output(site.config.markdown_output, page.markdown_body)
        {
            let md_path = path.with_extension("md");
            std::fs::write(&md_path, body)
                .map_err(|err| SiteError::Io(format!("cannot write markdown page: {err}")))?;
        }
    }

    Ok(())
}

fn has_component_assets(css_tags: &BTreeSet<String>, js_tags: &BTreeSet<String>) -> bool {
    !css_tags.is_empty() || !js_tags.is_empty()
}

fn markdown_body_for_output(enabled: bool, body: Option<String>) -> Option<String> {
    if enabled { body } else { None }
}
