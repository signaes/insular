//! Island asset planning.
//!
//! Handwritten island `.js` and `.ts`/`.tsx` modules are UTF-8 text: they are
//! read with `read_to_string`, compiled or had their runtime imports rewritten,
//! and emitted as [`IslandAsset::Content`]. A non-UTF-8 island script produces
//! a diagnostic instead of being copied byte-for-byte; copied CSS files and
//! runtime module assets remain raw bytes in [`IslandAsset::Bytes`].

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use insular_core::Diagnostic;
use insular_core::template::ast::ComponentDef;

use super::Site;
use super::output::insert_output_path;
use crate::site::island_assets;
use crate::site::runtime_imports::rewrite_runtime_imports;

/// Either a UTF-8 string or raw bytes for an island asset.
pub(super) enum IslandAsset {
    /// Text content, used for generated view modules.
    Content(String),

    /// Raw bytes, used for copied CSS/JS/runtime files.
    Bytes(Vec<u8>),
}

pub(super) struct IslandPlan {
    pub(super) queue: Vec<(PathBuf, IslandAsset)>,
    pub(super) with_css: BTreeSet<String>,
    pub(super) with_js: BTreeSet<String>,
}

/// Union rendered island markers with every island declared in the analyzed
/// page, layout, and component template graph.
///
/// An island behind a false conditional or a runtime-only state still needs
/// its module emitted so it can hydrate once the browser renders it.
pub(super) fn island_names_for_plan(
    rendered: &BTreeSet<String>,
    declared: &BTreeMap<String, Rc<ComponentDef>>,
) -> BTreeSet<String> {
    rendered
        .iter()
        .cloned()
        .chain(declared.keys().cloned())
        .collect()
}

pub(super) fn plan_islands(
    site: &Site,
    out: &Path,
    all_islands: &BTreeSet<String>,
    island_defs: &BTreeMap<String, Rc<ComponentDef>>,
    output_paths: &mut BTreeSet<PathBuf>,
    diagnostics: &mut Vec<Diagnostic>,
    client_imports: &crate::site::tsx::ClientImports,
) -> IslandPlan {
    let islands_dir = out.join("islands");

    let mut island_queue: Vec<(PathBuf, IslandAsset)> = Vec::new();
    let mut islands_with_css: BTreeSet<String> = BTreeSet::new();
    let mut islands_with_js: BTreeSet<String> = BTreeSet::new();

    for name in all_islands {
        let Some(def) = island_defs.get(name) else {
            diagnostics.push(Diagnostic::new(
                Path::new("components"),
                1,
                1,
                format!("island `{name}` has no matching component"),
            ));
            continue;
        };

        let view_path = islands_dir.join(format!("{name}.view.js"));

        if !insert_output_path(output_paths, &view_path) {
            diagnostics.push(Diagnostic::new(
                site.strip_root(&def.path),
                1,
                1,
                format!("output collision at `{}`", view_path.display()),
            ));
            continue;
        }

        match island_assets::generate_view_with_mode(&def.template, site.config.motion.styles) {
            Ok(js) => {
                let importer = format!("islands/{name}.view.js");
                let js = rewrite_runtime_imports(&js, &importer);
                island_queue.push((view_path, IslandAsset::Content(js)));
            }
            // A TSX island renders its lowered JS view, so template view
            // codegen failures (fragments, nested components, slots) are not
            // errors for TSX components.
            Err(error) => {
                let is_tsx = def.path.extension().and_then(|ext| ext.to_str()) == Some("tsx");
                if !is_tsx {
                    diagnostics.push(Diagnostic::new(
                        site.strip_root(&def.path),
                        1,
                        1,
                        format!("cannot generate JS view for island `{name}`: {error}"),
                    ));
                }
            }
        }

        let css_path = def.path.with_extension("css");

        if css_path.is_file() {
            let output_path = islands_dir.join(format!("{name}.css"));

            match insert_output_path(output_paths, &output_path) {
                true => match std::fs::read(&css_path) {
                    Ok(bytes) => {
                        islands_with_css.insert(name.clone());
                        island_queue.push((output_path, IslandAsset::Bytes(bytes)));
                    }
                    Err(err) => {
                        diagnostics.push(Diagnostic::new(
                            site.strip_root(&css_path),
                            1,
                            1,
                            format!("cannot read island CSS: {err}"),
                        ));
                    }
                },
                false => {
                    diagnostics.push(Diagnostic::new(
                        site.strip_root(&css_path),
                        1,
                        1,
                        format!("output collision at `{}`", output_path.display()),
                    ));
                }
            }
        }

        if def.path.extension().and_then(|ext| ext.to_str()) == Some("tsx") {
            let output_path = islands_dir.join(format!("{name}.js"));

            if !insert_output_path(output_paths, &output_path) {
                diagnostics.push(Diagnostic::new(
                    site.strip_root(&def.path),
                    1,
                    1,
                    format!("output collision at `{}`", output_path.display()),
                ));
                continue;
            }
            match std::fs::read_to_string(&def.path) {
                Ok(source) => match (
                    crate::site::tsx::lower_tsx(&source, &def.path),
                    crate::site::tsx::extract_manifest(&source, &def.path),
                ) {
                    (Ok(js), Ok(manifest)) => {
                        let importer = format!("islands/{name}.js");
                        let js = crate::site::tsx::rewrite_client_imports(
                            &js,
                            &def.path,
                            &importer,
                            client_imports,
                        );
                        let module = crate::site::tsx::island_module_with_features(
                            &js,
                            &manifest.export,
                            &manifest.lifecycle,
                            &manifest.events,
                        );
                        let module = match site.config.motion.styles {
                            insular_core::template::motion::MotionStyleMode::Inline => format!(
                                "import {{ setMotionStyleMode }} from \"@insular/runtime\";\nsetMotionStyleMode(\"inline\");\n{module}"
                            ),
                            insular_core::template::motion::MotionStyleMode::Stylesheet => module,
                        };
                        let module = rewrite_runtime_imports(&module, &importer);
                        islands_with_js.insert(name.clone());
                        island_queue.push((output_path, IslandAsset::Content(module)));
                    }
                    (Err(err), _) | (_, Err(err)) => {
                        diagnostics.push(Diagnostic::new(
                            site.strip_root(&def.path),
                            1,
                            1,
                            format!("cannot compile TSX island `{name}`: {err}"),
                        ));
                    }
                },
                Err(err) => {
                    diagnostics.push(Diagnostic::new(
                        site.strip_root(&def.path),
                        1,
                        1,
                        format!("cannot read TSX island: {err}"),
                    ));
                }
            }
            continue;
        }

        let (_, js_asset) = island_assets::island_sibling_assets(&def.path);
        let Some(js_asset) = js_asset else {
            continue;
        };
        let output_path = islands_dir.join(format!("{name}.js"));

        if !insert_output_path(output_paths, &output_path) {
            diagnostics.push(Diagnostic::new(
                site.strip_root(js_asset.path()),
                1,
                1,
                format!("output collision at `{}`", output_path.display()),
            ));
            continue;
        }

        if js_asset.is_typescript() {
            match std::fs::read_to_string(js_asset.path()) {
                Ok(source) => {
                    match crate::ts_compile::compile_typescript_to_javascript(
                        &source,
                        js_asset.path(),
                    ) {
                        Ok(js) => {
                            islands_with_js.insert(name.clone());
                            let importer = format!("islands/{name}.js");
                            let js = rewrite_runtime_imports(&js, &importer);
                            island_queue.push((output_path, IslandAsset::Content(js)));
                        }
                        Err(err) => {
                            diagnostics.push(Diagnostic::new(
                                site.strip_root(js_asset.path()),
                                1,
                                1,
                                format!("cannot compile island TypeScript: {err}"),
                            ));
                        }
                    }
                }
                Err(err) => {
                    diagnostics.push(Diagnostic::new(
                        site.strip_root(js_asset.path()),
                        1,
                        1,
                        format!("cannot read island TypeScript: {err}"),
                    ));
                }
            }
        } else {
            match std::fs::read_to_string(js_asset.path()) {
                Ok(js) => {
                    islands_with_js.insert(name.clone());
                    let importer = format!("islands/{name}.js");
                    let js = rewrite_runtime_imports(&js, &importer);
                    island_queue.push((output_path, IslandAsset::Content(js)));
                }
                Err(err) => {
                    diagnostics.push(Diagnostic::new(
                        site.strip_root(js_asset.path()),
                        1,
                        1,
                        format!("cannot read island JS: {err}"),
                    ));
                }
            }
        }
    }

    let runtime_modules: &[(&str, &[u8])] = if all_islands.is_empty() {
        &[]
    } else {
        island_assets::RUNTIME_MODULES
    };

    for (file, bytes) in runtime_modules {
        let path = islands_dir.join(file);

        if !insert_output_path(output_paths, &path) {
            diagnostics.push(Diagnostic::new(
                Path::new("islands"),
                1,
                1,
                format!("output collision at `{}`", path.display()),
            ));
            continue;
        }
        island_queue.push((path, IslandAsset::Bytes(bytes.to_vec())));
    }

    IslandPlan {
        queue: island_queue,
        with_css: islands_with_css,
        with_js: islands_with_js,
    }
}
