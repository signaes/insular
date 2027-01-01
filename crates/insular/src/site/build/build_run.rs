//! Site build orchestration.

use super::component_outputs::plan_component_assets;
use super::islands::{island_names_for_plan, plan_islands};
use super::motion_bundles::{
    plan_motion_bundles, plan_motion_style_bundles, write_motion_bundles as write_motion,
    write_motion_style_bundles,
};
use super::page_write::{PageBundles, PageOutputs, write_pages};
use super::prepare::prepare_build;
use super::salt_bundles::plan_salt_bundles;
use super::sitemap::generate_sitemap_and_robots;
use super::theme::plan_theme;
use super::tokens::plan_tokens;
use super::tsx_components::{plan_tsx_components, write_tsx_components};
use super::usage::collect_page_usage;
use super::write::{
    prepare_output_dir, write_component_assets, write_images, write_islands, write_salt_bundles,
    write_static_files, write_theme_and_tokens,
};
use super::{BuildOptions, BuildReport, Site, SiteError};
use crate::site::tsx::ClientImports;

impl Site {
    /// Build the site to the configured output directory.
    pub fn build(&self, options: &BuildOptions) -> Result<BuildReport, SiteError> {
        let mut plan = prepare_build(self, options)?;
        let client_imports = ClientImports::discover(&plan.components_root);
        let usage = collect_page_usage(&plan.rendered_pages);
        let island_names = island_names_for_plan(&usage.all_islands, &plan.island_defs);
        let island_plan = plan_islands(
            self,
            &plan.out,
            &island_names,
            &plan.island_defs,
            &mut plan.output_paths,
            &mut plan.diagnostics,
            &client_imports,
        );
        let salt_bundles = plan_salt_bundles(
            &plan.out,
            &usage.page_salt,
            usage.any_salt,
            &mut plan.output_paths,
            &mut plan.diagnostics,
        );
        let motion_bundles = plan_motion_bundles(
            &plan.out,
            &usage.page_motion,
            usage.any_motion,
            &mut plan.output_paths,
            &mut plan.diagnostics,
        );
        let motion_style_bundles = plan_motion_style_bundles(
            &plan.out,
            &usage.page_motion_styles,
            &mut plan.output_paths,
            &mut plan.diagnostics,
        );
        let mut theme = plan_theme(
            self,
            &plan.out,
            &mut plan.output_paths,
            &mut plan.diagnostics,
        );
        let tokens = plan_tokens(
            self,
            &plan.out,
            &mut plan.output_paths,
            &mut theme.links,
            &mut plan.diagnostics,
        );
        let components = plan_component_assets(
            self,
            &plan.rendered_pages,
            &plan.components_root,
            &plan.out,
            &plan.manifest,
            &mut plan.output_paths,
            &mut plan.diagnostics,
        );
        let tsx_plan = plan_tsx_components(
            &self.root,
            &plan.out,
            &mut plan.output_paths,
            &mut plan.diagnostics,
            &client_imports,
        );

        if !plan.diagnostics.is_empty() {
            return Err(SiteError::Diagnostics(plan.diagnostics));
        }

        if options.dry_run {
            return Ok(BuildReport {
                pages: plan.tasks.len(),
                assets: self.index.static_files.len() + plan.image_variants.len(),
                islands: island_names.len(),
                out: plan.out,
            });
        }

        prepare_output_dir(&plan.out, options.clean)?;
        write_theme_and_tokens(self, &theme, &tokens, &plan.manifest)?;
        write_component_assets(&components)?;
        write_tsx_components(
            &plan.out,
            &tsx_plan,
            &client_imports,
            self.config.motion.styles,
        )?;
        write_pages(
            self,
            &plan.out,
            PageOutputs {
                rendered_pages: plan.rendered_pages,
                page_islands: usage.page_islands,
                page_salt: usage.page_salt,
                page_motion: usage.page_motion,
                page_component_tags: components.tags,
            },
            &theme.links,
            &island_plan,
            &PageBundles {
                salt: &salt_bundles,
                motion: &motion_bundles,
                motion_styles: &motion_style_bundles,
            },
            &plan.manifest,
        )?;
        generate_sitemap_and_robots(
            &plan.out,
            &self.config.site,
            &plan.tasks,
            self.config.url_style,
        )?;
        plan.manifest.write_assets_json(&plan.out)?;
        write_salt_bundles(&salt_bundles)?;
        write_motion(&motion_bundles)?;
        write_motion_style_bundles(&motion_style_bundles)?;
        write_static_files(plan.static_queue)?;
        write_images(plan.image_queue)?;
        write_islands(island_plan.queue)?;

        Ok(BuildReport {
            pages: plan.tasks.len(),
            assets: self.index.static_files.len(),
            islands: island_names.len(),
            out: plan.out,
        })
    }
}
