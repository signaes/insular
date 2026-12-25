//! Regular component asset planning and writing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use insular_core::Diagnostic;
use insular_core::template::ast::ComponentDef;

use super::output::insert_output_path;
use super::{Site, SiteError};
use crate::site::assets::AssetManifest;
use crate::site::component_assets;
use crate::site::pipeline::render::RenderedPage;

type PageComponentDefs = (
    BTreeMap<String, Rc<ComponentDef>>,
    BTreeMap<String, Rc<ComponentDef>>,
);

pub(super) struct ComponentAssetsPlan {
    pub(super) tags: Vec<(BTreeSet<String>, BTreeSet<String>)>,
    pub(super) files: BTreeMap<PathBuf, String>,
}

pub(super) fn plan_component_assets(
    site: &Site,
    rendered_pages: &[RenderedPage],
    components_root: &Path,
    out: &Path,
    manifest: &AssetManifest,
    output_paths: &mut BTreeSet<PathBuf>,
    diagnostics: &mut Vec<Diagnostic>,
) -> ComponentAssetsPlan {
    let mut page_component_tags: Vec<(BTreeSet<String>, BTreeSet<String>)> =
        Vec::with_capacity(rendered_pages.len());
    let page_components: Vec<PageComponentDefs> = rendered_pages
        .iter()
        .map(|page| (page.island_defs.clone(), page.regular_defs.clone()))
        .collect();
    let mut component_assets_to_write: BTreeMap<PathBuf, String> = BTreeMap::new();
    // Pages share component definitions, so each asset stem is planned once
    // per build; planning it again for another page would report the same
    // hashed output path as a collision while every page still gets its URLs.
    let mut planned_css: BTreeSet<String> = BTreeSet::new();
    let mut planned_js: BTreeSet<String> = BTreeSet::new();

    for (island_defs, regular_defs) in &page_components {
        let (css_stems, js_stems) =
            component_assets::regular_asset_stems(island_defs, regular_defs, components_root);
        let mut css_urls: BTreeSet<String> = BTreeSet::new();
        let mut js_urls: BTreeSet<String> = BTreeSet::new();

        for (stem, def) in &css_stems {
            let Some(url) = manifest.component_url(&format!("{stem}.css")) else {
                diagnostics.push(Diagnostic::new(
                    &def.path,
                    1,
                    1,
                    format!("cannot hash component CSS `{stem}.css`"),
                ));
                continue;
            };
            css_urls.insert(url.to_string());

            if !planned_css.insert(stem.clone()) {
                continue;
            }

            let src = def.path.with_extension("css");
            let dst = out.join(url.trim_start_matches('/'));

            if !insert_output_path(output_paths, &dst) {
                diagnostics.push(Diagnostic::new(
                    &def.path,
                    1,
                    1,
                    format!("output collision at `{}`", dst.display()),
                ));
                continue;
            }
            let css_relative = site.strip_root(&src);
            let content = match std::fs::read_to_string(&src) {
                Ok(content) => {
                    let rewritten =
                        crate::site::css::rewrite_urls(&content, &css_relative, manifest);
                    let scoped = match &def.scope_class {
                        Some(scope_class) => {
                            match crate::site::css::scope_css(&rewritten, scope_class) {
                                Ok(scoped) => scoped,
                                Err(err) => {
                                    diagnostics.push(Diagnostic::new(
                                        site.strip_root(&src),
                                        1,
                                        1,
                                        format!("cannot scope component CSS: {err}"),
                                    ));
                                    continue;
                                }
                            }
                        }
                        None => rewritten,
                    };
                    manifest.rewrite_refs(&scoped)
                }
                Err(err) => {
                    diagnostics.push(Diagnostic::new(
                        site.strip_root(&src),
                        1,
                        1,
                        format!("cannot read component CSS: {err}"),
                    ));
                    continue;
                }
            };
            component_assets_to_write.insert(dst, content);
        }

        for (stem, def) in &js_stems {
            let Some(url) = manifest.component_url(&format!("{stem}.js")) else {
                diagnostics.push(Diagnostic::new(
                    &def.path,
                    1,
                    1,
                    format!("cannot hash component JS `{stem}.js`"),
                ));
                continue;
            };
            js_urls.insert(url.to_string());

            if !planned_js.insert(stem.clone()) {
                continue;
            }

            let ts_path = def.path.with_extension("ts");
            let is_typescript = ts_path.is_file();
            let js_path = if is_typescript {
                ts_path
            } else {
                def.path.with_extension("js")
            };
            let dst = out.join(url.trim_start_matches('/'));

            if !insert_output_path(output_paths, &dst) {
                diagnostics.push(Diagnostic::new(
                    &def.path,
                    1,
                    1,
                    format!("output collision at `{}`", dst.display()),
                ));
                continue;
            }
            let js_logical = format!("/components/{stem}.js");
            let content = if is_typescript {
                match manifest.compiled_js(&js_logical) {
                    Some(content) => content.to_string(),
                    None => {
                        diagnostics.push(Diagnostic::new(
                            site.strip_root(&js_path),
                            1,
                            1,
                            format!("cannot find compiled component JS for `{stem}`"),
                        ));
                        continue;
                    }
                }
            } else {
                match std::fs::read_to_string(&js_path) {
                    Ok(content) => content,
                    Err(err) => {
                        diagnostics.push(Diagnostic::new(
                            site.strip_root(&js_path),
                            1,
                            1,
                            format!("cannot read component JS: {err}"),
                        ));
                        continue;
                    }
                }
            };
            component_assets_to_write.insert(dst, manifest.rewrite_refs(&content));
        }

        page_component_tags.push((css_urls, js_urls));
    }

    ComponentAssetsPlan {
        tags: page_component_tags,
        files: component_assets_to_write,
    }
}

pub(super) fn write_component_assets(plan: &ComponentAssetsPlan) -> Result<(), SiteError> {
    for (dst, content) in &plan.files {
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| SiteError::Io(format!("cannot create directory: {err}")))?;
        }
        std::fs::write(dst, content)
            .map_err(|err| SiteError::Io(format!("cannot write component asset: {err}")))?;
    }

    Ok(())
}
