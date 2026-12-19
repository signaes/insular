use super::hash::content_hash;
use super::helpers::{component_logical_url, insert_hash_into_url, is_component_asset_extension};
use super::*;

pub(super) fn add_component_assets(
    root: &Path,
    components_root: &Path,
    manifest: &mut AssetManifest,
) -> Result<(), crate::SiteError> {
    for entry in walk_sorted(components_root) {
        let path = entry.path();
        let Some(ext) = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_string())
        else {
            continue;
        };

        if !is_component_file_extension(&ext) {
            continue;
        }

        // If both `.ts` and `.js` exist, the TypeScript sibling wins.
        if typescript_sibling_wins(&path, &ext) {
            continue;
        }

        let relative = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
        let output_ext: &str = if ext == "ts" { "js" } else { ext.as_str() };
        let logical = component_logical_url(&relative, &ext, output_ext);

        let content: Vec<u8> = if ext == "ts" {
            let source = std::fs::read_to_string(&path).map_err(|err| {
                crate::SiteError::Io(format!(
                    "cannot read component TypeScript `{}`: {err}",
                    path.display()
                ))
            })?;
            let compiled = crate::ts_compile::compile_typescript_to_javascript(&source, &path)
                .map_err(|err| {
                    crate::SiteError::Io(format!(
                        "cannot compile component TypeScript `{}`: {err}",
                        path.display()
                    ))
                })?;
            manifest.compiled.insert(logical.clone(), compiled.clone());
            compiled.into_bytes()
        } else {
            std::fs::read(&path).map_err(|err| {
                crate::SiteError::Io(format!(
                    "cannot read component asset `{}`: {err}",
                    path.display()
                ))
            })?
        };

        let hash = content_hash(&content);
        let hashed_url = insert_hash_into_url(&logical, output_ext, &hash);
        manifest.urls.insert(logical, hashed_url);
    }

    Ok(())
}

fn is_component_file_extension(ext: &str) -> bool {
    is_component_source_extension(ext) || is_component_asset_extension(ext)
}

fn is_component_source_extension(ext: &str) -> bool {
    matches!(ext, "css" | "js" | "ts")
}

fn typescript_sibling_wins(path: &Path, ext: &str) -> bool {
    ext == "js" && path.with_extension("ts").is_file()
}
