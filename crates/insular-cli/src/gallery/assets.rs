//! Island and sibling asset planning for gallery previews.

use std::collections::BTreeSet;
use std::path::Path;

use insular::site::island_assets;
use insular_core::Template;

use crate::error::CliError;

/// A cached asset: file name, bytes, and HTTP content type.
type CachedAsset = (String, Vec<u8>, &'static str);

/// Read a file from disk into bytes, keeping the I/O failure as a typed CLI error.
pub(super) fn read_asset(path: &Path) -> Result<Vec<u8>, CliError> {
    std::fs::read(path).map_err(|err| CliError::read(path, err))
}

/// Read a JavaScript file verbatim, or compile a TypeScript sibling to JS first.
pub(super) fn compile_or_read_js(
    asset: &insular::site::component_assets::SiblingJs,
) -> Result<Vec<u8>, CliError> {
    match asset {
        insular::site::component_assets::SiblingJs::JavaScript(path) => read_asset(path),
        insular::site::component_assets::SiblingJs::TypeScript(path) => {
            let source = std::fs::read_to_string(path).map_err(|err| CliError::read(path, err))?;

            insular::ts_compile::compile_typescript_to_javascript(&source, path)
                .map(|js| js.into_bytes())
                .map_err(|err| {
                    CliError::with_source(format!("cannot compile `{}`", path.display()), err)
                })
        }
    }
}

/// Synchronously plan the island assets needed for a rendered preview page.
///
/// The returned tuple contains:
/// 1. generated view modules (`<name>.view.js`) ready to cache;
/// 2. sibling assets already loaded into memory (`<name>.css`/`<name>.js`);
/// 3. diagnostic messages for problems that do not prevent rendering.
///
/// This work is intentionally synchronous so that the `Rc<ComponentDef>`
/// references inside the analyzed template never cross an await point in the
/// async handler, keeping the handler future `Send`.
pub(super) fn plan_island_assets(
    template: &Template,
    names: &BTreeSet<String>,
) -> (Vec<CachedAsset>, Vec<CachedAsset>, Vec<String>) {
    let defs = island_assets::collect_island_defs(template.analyzed());
    let mut generated = Vec::new();
    let mut sibling_assets = Vec::new();
    let mut diagnostics = Vec::new();

    for name in names {
        let Some(def) = defs.get(name) else {
            continue;
        };

        match island_assets::generate_view(&def.template) {
            Ok(js) => {
                generated.push((
                    format!("{name}.view.js"),
                    js.into_bytes(),
                    "application/javascript",
                ));
            }
            Err(err) => {
                diagnostics.push(format!(
                    "cannot generate JS view for island `{name}`: {err}"
                ));
                continue;
            }
        }

        let (css, js) = island_assets::island_sibling_assets(&def.path);

        if let Some(css_asset) = css {
            match read_asset(&css_asset) {
                Ok(bytes) => sibling_assets.push((name.clone(), bytes, "text/css")),
                Err(err) => diagnostics.push(err.to_string()),
            }
        }

        if let Some(js_asset) = js {
            match compile_or_read_js(&js_asset) {
                Ok(bytes) => sibling_assets.push((name.clone(), bytes, "application/javascript")),
                Err(err) => diagnostics.push(err.to_string()),
            }
        }
    }

    (generated, sibling_assets, diagnostics)
}

pub(super) fn collect_self_island_assets(
    template: &Template,
    file_path: &Path,
    name: &str,
    generated_assets: &mut Vec<CachedAsset>,
    sibling_assets: &mut Vec<CachedAsset>,
    asset_diagnostics: &mut Vec<String>,
) {
    match island_assets::generate_view(template.analyzed()) {
        Ok(js) => {
            generated_assets.push((
                format!("{name}.view.js"),
                js.into_bytes(),
                "application/javascript",
            ));
        }
        Err(err) => {
            asset_diagnostics.push(format!(
                "cannot generate JS view for self-island `{name}`: {err}"
            ));
        }
    }

    let (css, js) = island_assets::island_sibling_assets(file_path);

    if let Some(css_asset) = css {
        match read_asset(&css_asset) {
            Ok(bytes) => sibling_assets.push((name.to_string(), bytes, "text/css")),
            Err(err) => asset_diagnostics.push(err.to_string()),
        }
    }

    if let Some(js_asset) = js {
        match compile_or_read_js(&js_asset) {
            Ok(bytes) => {
                sibling_assets.push((name.to_string(), bytes, "application/javascript"));
            }
            Err(err) => asset_diagnostics.push(err.to_string()),
        }
    }
}
