//! TSX component compilation plan for site builds.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use insular_core::Diagnostic;
use insular_core::template::motion::MotionStyleMode;

use super::SiteError;
use super::output::{has_output_path, insert_output_path};
use crate::site::runtime_imports::rewrite_runtime_imports;
use crate::site::tsx::{CompiledComponent, TsxError, compile_components_in_site};

/// Compile `<root>/components/**/*.tsx` and register artifact outputs.
pub(super) fn plan_tsx_components(
    root: &Path,
    out: &Path,
    output_paths: &mut BTreeSet<PathBuf>,
    diagnostics: &mut Vec<Diagnostic>,
    imports: &crate::site::tsx::ClientImports,
) -> TsxPlan {
    let components_root = root.join("components");
    if !components_root.is_dir() {
        return TsxPlan::default();
    }
    let components: Vec<CompiledComponent> =
        match compile_components_in_site(&components_root, root) {
            Ok(components) => components
                .into_iter()
                .filter(|component| {
                    !crate::site::tsx::is_versioned_tsx_source(&components_root, &component.source)
                })
                .collect(),
            Err(error) => {
                diagnostics.push(tsx_diagnostic(root, &error));
                return TsxPlan::default();
            }
        };
    let mut outputs = Vec::with_capacity(components.len() * 3 + 1);
    for component in &components {
        outputs.push(format!("tsx/{}.js", component.manifest.name));
        outputs.push(format!("tsx/{}.html", component.manifest.name));
        outputs.push(format!("tsx/{}.island.js", component.manifest.name));
    }
    if !components.is_empty() {
        outputs.push("tsx/components.json".to_string());
    }
    let mut html_modules = Vec::new();
    let mut output_paths_list = outputs;
    for module in imports.html_modules() {
        match crate::site::tsx::compile_html_client_module(&module) {
            Ok(content) => {
                output_paths_list.push(module.output.clone());
                html_modules.push((module.output, content));
            }
            Err(error) => diagnostics.push(tsx_diagnostic(root, &error)),
        }
    }
    for relative in output_paths_list {
        let path = out.join(&relative);
        if !insert_output_path(output_paths, &path) {
            diagnostics.push(Diagnostic::new(
                &relative,
                1,
                1,
                format!("output collision at `{}`", path.display()),
            ));
        }
    }
    if !components.is_empty() || !html_modules.is_empty() {
        for (file, _) in crate::runtime::island_assets::RUNTIME_MODULES {
            let path = out.join("islands").join(file);
            if !has_output_path(output_paths, &path) {
                insert_output_path(output_paths, &path);
            }
        }
    }
    TsxPlan {
        components,
        html_modules,
    }
}

/// Planned TSX component and generated HTML child modules.
#[derive(Debug, Default)]
pub(super) struct TsxPlan {
    pub(super) components: Vec<CompiledComponent>,
    pub(super) html_modules: Vec<(String, String)>,
}

/// Write compiled TSX artifacts into the output directory.
pub(super) fn write_tsx_components(
    out: &Path,
    plan: &TsxPlan,
    imports: &crate::site::tsx::ClientImports,
    motion_styles: MotionStyleMode,
) -> Result<(), SiteError> {
    if plan.components.is_empty() && plan.html_modules.is_empty() {
        return Ok(());
    }
    let dir = out.join("tsx");
    std::fs::create_dir_all(&dir)
        .map_err(|error| SiteError::Io(format!("cannot create tsx output: {error}")))?;
    for component in &plan.components {
        let js_path = dir.join(format!("{}.js", component.manifest.name));
        let importer = format!("tsx/{}.js", component.manifest.name);
        let rewritten = crate::site::tsx::rewrite_client_imports(
            &component.js,
            &component.source,
            &importer,
            imports,
        );
        let motion_prefix = match motion_styles {
            MotionStyleMode::Inline => {
                "import { setMotionStyleMode } from \"@insular/runtime\";\nsetMotionStyleMode(\"inline\");\n"
            }
            MotionStyleMode::Stylesheet => "",
        };
        let js =
            format!("{motion_prefix}import {{ h }} from \"../islands/runtime.js\";\n{rewritten}");
        let importer = format!("tsx/{}.js", component.manifest.name);
        let js = rewrite_runtime_imports(&js, &importer);
        std::fs::write(&js_path, js).map_err(|error| {
            SiteError::Io(format!("cannot write `{}`: {error}", js_path.display()))
        })?;
        let html_path = dir.join(format!("{}.html", component.manifest.name));
        std::fs::write(&html_path, &component.template).map_err(|error| {
            SiteError::Io(format!("cannot write `{}`: {error}", html_path.display()))
        })?;
        let adapter_path = dir.join(format!("{}.island.js", component.manifest.name));
        let adapter = format!(
            "import {{ autoMountTsxIslands }} from \"../islands/runtime.js\";\nimport {{ {} }} from \"./{}.js\";\nautoMountTsxIslands({{ \"{}\": {} }}, {{ hydrate: true }});\n",
            component.manifest.export,
            component.manifest.name,
            component.manifest.name,
            component.manifest.export
        );
        let adapter = rewrite_runtime_imports(
            &adapter,
            &format!("tsx/{}.island.js", component.manifest.name),
        );
        std::fs::write(&adapter_path, adapter).map_err(|error| {
            SiteError::Io(format!(
                "cannot write `{}`: {error}",
                adapter_path.display()
            ))
        })?;
    }
    for (relative, content) in &plan.html_modules {
        let path = out.join(relative);
        let parent = path.parent().unwrap_or(out);
        std::fs::create_dir_all(parent).map_err(|error| {
            SiteError::Io(format!("cannot create `{}`: {error}", parent.display()))
        })?;
        let content = rewrite_runtime_imports(content, relative);
        std::fs::write(&path, content).map_err(|error| {
            SiteError::Io(format!("cannot write `{}`: {error}", path.display()))
        })?;
    }
    let islands_dir = out.join("islands");
    std::fs::create_dir_all(&islands_dir)
        .map_err(|error| SiteError::Io(format!("cannot create islands output: {error}")))?;
    for (file, bytes) in crate::runtime::island_assets::RUNTIME_MODULES {
        let path = islands_dir.join(file);
        std::fs::write(&path, bytes).map_err(|error| {
            SiteError::Io(format!("cannot write `{}`: {error}", path.display()))
        })?;
    }
    let manifest_path = dir.join("components.json");
    if !plan.components.is_empty() {
        std::fs::write(
            &manifest_path,
            crate::site::tsx::components_json(&plan.components),
        )
        .map_err(|error| {
            SiteError::Io(format!(
                "cannot write `{}`: {error}",
                manifest_path.display()
            ))
        })?;
    }
    Ok(())
}

fn tsx_diagnostic(_root: &Path, error: &TsxError) -> Diagnostic {
    Diagnostic::new("components", 1, 1, error.to_string())
}
