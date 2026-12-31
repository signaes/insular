use super::layouts_data::{index_collections, index_data, index_layouts, index_static};
use super::util::{is_dotfile, is_dynamic_path, strip_prefix, walk_sorted};
use super::*;

/// Index a site root directory.
pub fn index(root: &Path) -> Result<SiteIndex, IndexError> {
    let mut site = SiteIndex::default();

    index_pages(root, &mut site)?;
    index_content(root, &mut site)?;
    index_layouts(root, &mut site);
    index_data(root, &mut site)?;
    index_collections(root, &mut site)?;
    index_static(root, &mut site);

    Ok(site)
}

fn index_pages(root: &Path, site: &mut SiteIndex) -> Result<(), IndexError> {
    let pages_dir = root.join("pages");

    if !pages_dir.exists() {
        return Ok(());
    }

    let mut sidecars: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut pages: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();

    for entry in walk_sorted(&pages_dir) {
        let path = entry.path();
        let relative = strip_prefix(&path, root);

        if is_dotfile(&relative) {
            continue;
        }

        if path.extension().and_then(|e| e.to_str()) == Some("html") {
            pages.insert(relative.clone(), path);
        } else if path.extension().and_then(|e| e.to_str()) == Some("json") {
            let html_relative = relative.with_extension("html");
            sidecars.insert(html_relative, path.to_string_lossy().into_owned());
        }
    }

    for (relative, html_path) in pages {
        if is_dynamic_path(&relative) {
            let sidecar_source = match sidecars.remove(&relative) {
                Some(path) => std::fs::read_to_string(&path).unwrap_or_default(),
                None => {
                    return Err(IndexError::MissingDynamicSidecar {
                        path: relative.clone(),
                    });
                }
            };

            site.dynamic_pages.insert(
                relative,
                DynamicPageEntry {
                    html_path,
                    sidecar: sidecar_source,
                },
            );
        } else {
            let sidecar = sidecars
                .remove(&relative)
                .map(|path| std::fs::read_to_string(&path).unwrap_or_default());

            site.pages
                .insert(relative, PageEntry { html_path, sidecar });
        }
    }

    if let Some(html_relative) = sidecars.keys().next() {
        return Err(IndexError::OrphanSidecar {
            path: html_relative.with_extension("json"),
        });
    }

    Ok(())
}

fn index_content(root: &Path, site: &mut SiteIndex) -> Result<(), IndexError> {
    let content_dir = root.join("content");

    if !content_dir.exists() {
        return Ok(());
    }

    let mut sidecars: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
    let mut pages: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();

    for entry in walk_sorted(&content_dir) {
        let path = entry.path();
        let relative = strip_prefix(&path, root);

        if is_dotfile(&relative) {
            continue;
        }

        match path.extension().and_then(|e| e.to_str()) {
            Some("md" | "mdx") => {
                pages.insert(relative.clone(), path);
            }
            Some("json") => {
                let stem = relative.with_extension("");
                sidecars.insert(stem, path);
            }
            _ => {}
        }
    }

    use std::collections::BTreeSet;

    let page_stems: BTreeSet<PathBuf> = pages
        .keys()
        .map(|relative| relative.with_extension(""))
        .collect();

    for (relative, md_path) in pages {
        let sidecar = sidecars
            .get(&relative.with_extension(""))
            .map(|path| std::fs::read_to_string(path).unwrap_or_default());

        site.content
            .insert(relative, ContentEntry { md_path, sidecar });
    }

    for stem in sidecars.keys() {
        if !page_stems.contains(stem) {
            return Err(IndexError::OrphanSidecar {
                path: stem.with_extension("json"),
            });
        }
    }

    Ok(())
}
