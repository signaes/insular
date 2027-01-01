use super::util::{is_dotfile, is_valid_identifier, strip_prefix, walk_sorted, warn_shadowed};
use super::*;

pub(super) fn index_layouts(root: &Path, site: &mut SiteIndex) {
    let layouts_dir = root.join("layouts");

    if !layouts_dir.exists() {
        return;
    }

    let mut html_layouts: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut tsx_layouts: BTreeMap<String, PathBuf> = BTreeMap::new();

    for entry in walk_sorted(&layouts_dir) {
        let path = entry.path();
        let stem = path.file_stem().and_then(|s| s.to_str()).map(String::from);
        let extension = path.extension().and_then(|e| e.to_str());
        match (stem, extension) {
            (Some(stem), Some("html")) => {
                html_layouts.insert(stem, path);
            }
            (Some(stem), Some("tsx")) => {
                tsx_layouts.insert(stem, path);
            }
            _ => {}
        }
    }

    for (stem, path) in tsx_layouts {
        if let Some(html_path) = html_layouts.get(&stem) {
            warn_shadowed(html_path, &path);
            continue;
        }
        html_layouts.insert(stem, path);
    }

    site.layouts = html_layouts;
}

pub(super) fn index_data(root: &Path, site: &mut SiteIndex) -> Result<(), IndexError> {
    let data_dir = root.join("data");

    if !data_dir.exists() {
        return Ok(());
    }

    let files: Vec<_> = walk_sorted(&data_dir)
        .into_iter()
        .filter_map(|entry| {
            let path = entry.path();

            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                return None;
            }
            let relative = strip_prefix(&path, root);

            if is_dotfile(&relative) {
                return None;
            }
            let stem = path.file_stem().and_then(|s| s.to_str())?.to_string();
            Some((path, relative, stem))
        })
        .collect();

    for (path, relative, stem) in files {
        if !is_valid_identifier(&stem) {
            return Err(IndexError::InvalidDataStem { path: relative });
        }

        let content = std::fs::read_to_string(&path).unwrap_or_default();
        site.data.insert(stem, content);
    }

    Ok(())
}

fn collection_name(relative: &Path) -> Option<&str> {
    relative.parent()?.file_name()?.to_str()
}

pub(super) fn index_collections(root: &Path, site: &mut SiteIndex) -> Result<(), IndexError> {
    let collections_dir = root.join("collections");

    if !collections_dir.exists() {
        return Ok(());
    }

    let files: Vec<_> = walk_sorted(&collections_dir)
        .into_iter()
        .filter_map(|entry| {
            let path = entry.path();

            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                return None;
            }
            let relative = strip_prefix(&path, root);

            if is_dotfile(&relative) {
                return None;
            }
            let collection_name = collection_name(&relative)?.to_string();
            Some((path, relative, collection_name))
        })
        .collect();

    for (path, relative, collection_name) in files {
        if !is_valid_identifier(&collection_name) {
            return Err(IndexError::InvalidDataStem {
                path: relative.clone(),
            });
        }

        let content = std::fs::read_to_string(&path).unwrap_or_default();
        site.collections
            .entry(collection_name)
            .or_default()
            .insert(relative, content);
    }

    Ok(())
}

pub(super) fn index_static(root: &Path, site: &mut SiteIndex) {
    let static_dir = root.join("static");

    if !static_dir.exists() {
        return;
    }

    for entry in walk_sorted(&static_dir) {
        let path = entry.path();

        if !path.is_file() {
            continue;
        }

        let relative = strip_prefix(&path, root);

        if is_dotfile(&relative) {
            continue;
        }

        site.static_files.insert(relative, path);
    }
}
