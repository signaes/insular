//! Site file indexing: discovers pages, sidecars, layouts, data files, and
//! static assets under a site root.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Indexed site files.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SiteIndex {
    /// Page HTML files keyed by root-relative path.
    pub pages: BTreeMap<PathBuf, PageEntry>,

    /// Dynamic page templates keyed by root-relative path.
    pub dynamic_pages: BTreeMap<PathBuf, DynamicPageEntry>,

    /// Layout HTML files keyed by layout name.
    pub layouts: BTreeMap<String, PathBuf>,

    /// Data JSON files keyed by stem.
    pub data: BTreeMap<String, String>,

    /// Collection records keyed by collection name, then by record filename.
    ///
    /// The outer map holds the collection; the inner map holds individual
    /// records sorted by filename. Values are the raw JSON source so the
    /// build step can produce diagnostics with file paths.
    pub collections: BTreeMap<String, BTreeMap<PathBuf, String>>,

    /// Markdown content pages keyed by root-relative path.
    pub content: BTreeMap<PathBuf, ContentEntry>,

    /// Static files keyed by root-relative path.
    pub static_files: BTreeMap<PathBuf, PathBuf>,
}

/// A static page and its optional sidecar file.
#[derive(Debug, Clone, PartialEq)]
pub struct PageEntry {
    /// Root-relative path to the `.html` file.
    pub html_path: PathBuf,

    /// Contents of the optional `<stem>.json` sidecar, if present.
    pub sidecar: Option<String>,
}

/// A markdown content page and its optional sidecar file.
#[derive(Debug, Clone, PartialEq)]
pub struct ContentEntry {
    /// Root-relative path to the `.md` file.
    pub md_path: PathBuf,

    /// Contents of the optional `<stem>.json` sidecar, if present.
    pub sidecar: Option<String>,
}

/// A dynamic page template and its required sidecar.
#[derive(Debug, Clone, PartialEq)]
pub struct DynamicPageEntry {
    /// Root-relative path to the `.html` file.
    pub html_path: PathBuf,

    /// Contents of the matching `<stem>.json` sidecar.
    pub sidecar: String,
}

/// Errors that can occur while indexing a site.
#[derive(Debug, Clone, PartialEq)]
pub enum IndexError {
    /// A page sidecar has no matching `.html` file.
    OrphanSidecar {
        /// Root-relative path to the sidecar.
        path: PathBuf,
    },

    /// A dynamic page template has no matching sidecar.
    MissingDynamicSidecar {
        /// Root-relative path to the template.
        path: PathBuf,
    },

    /// A dynamic route parameter name is invalid.
    InvalidDynamicParam {
        /// Root-relative path to the template.
        path: PathBuf,

        /// The offending parameter token.
        param: String,
    },

    /// A data file stem is not a valid identifier.
    InvalidDataStem {
        /// Root-relative path to the data file.
        path: PathBuf,
    },

    /// A collection record is not a JSON object.
    InvalidCollectionRecord {
        /// Root-relative path to the record.
        path: PathBuf,
    },
}

impl std::fmt::Display for IndexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IndexError::OrphanSidecar { path } => {
                write!(f, "sidecar `{}` has no matching page", path.display())
            }
            IndexError::MissingDynamicSidecar { path } => {
                write!(
                    f,
                    "dynamic route `{}` is missing its sidecar",
                    path.display()
                )
            }
            IndexError::InvalidDynamicParam { path, param } => {
                write!(
                    f,
                    "dynamic route `{}` has invalid parameter `{}`",
                    path.display(),
                    param
                )
            }
            IndexError::InvalidDataStem { path } => {
                write!(
                    f,
                    "data file `{}` stem is not a valid identifier",
                    path.display()
                )
            }
            IndexError::InvalidCollectionRecord { path } => {
                write!(
                    f,
                    "collection record `{}` must be a JSON object",
                    path.display()
                )
            }
        }
    }
}

impl std::error::Error for IndexError {}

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
                .get(&relative)
                .cloned()
                .map(|path| std::fs::read_to_string(&path).unwrap_or_default());

            site.pages
                .insert(relative, PageEntry { html_path, sidecar });
        }
    }

    for html_relative in sidecars.keys() {
        if !site.pages.contains_key(html_relative)
            && !site.dynamic_pages.contains_key(html_relative)
        {
            return Err(IndexError::OrphanSidecar {
                path: html_relative.with_extension("json"),
            });
        }
    }

    Ok(())
}

fn index_content(root: &Path, site: &mut SiteIndex) -> Result<(), IndexError> {
    let content_dir = root.join("content");
    if !content_dir.exists() {
        return Ok(());
    }

    let mut sidecars: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut pages: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();

    for entry in walk_sorted(&content_dir) {
        let path = entry.path();
        let relative = strip_prefix(&path, root);

        if is_dotfile(&relative) {
            continue;
        }

        if path.extension().and_then(|e| e.to_str()) == Some("md") {
            pages.insert(relative.clone(), path);
        } else if path.extension().and_then(|e| e.to_str()) == Some("json") {
            let md_relative = relative.with_extension("md");
            sidecars.insert(md_relative, path.to_string_lossy().into_owned());
        }
    }

    for (relative, md_path) in pages {
        let sidecar = sidecars
            .get(&relative)
            .cloned()
            .map(|path| std::fs::read_to_string(&path).unwrap_or_default());

        site.content
            .insert(relative, ContentEntry { md_path, sidecar });
    }

    for md_relative in sidecars.keys() {
        if !site.content.contains_key(md_relative) {
            return Err(IndexError::OrphanSidecar {
                path: md_relative.with_extension("json"),
            });
        }
    }

    Ok(())
}

fn index_layouts(root: &Path, site: &mut SiteIndex) {
    let layouts_dir = root.join("layouts");
    if !layouts_dir.exists() {
        return;
    }

    for entry in walk_sorted(&layouts_dir) {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            continue;
        }

        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            site.layouts.insert(stem.to_string(), path);
        }
    }
}

fn index_data(root: &Path, site: &mut SiteIndex) -> Result<(), IndexError> {
    let data_dir = root.join("data");
    if !data_dir.exists() {
        return Ok(());
    }

    for entry in walk_sorted(&data_dir) {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }

        let relative = strip_prefix(&path, root);
        if is_dotfile(&relative) {
            continue;
        }

        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            if !is_valid_identifier(stem) {
                return Err(IndexError::InvalidDataStem { path: relative });
            }

            let content = std::fs::read_to_string(&path).unwrap_or_default();
            site.data.insert(stem.to_string(), content);
        }
    }

    Ok(())
}

fn index_collections(root: &Path, site: &mut SiteIndex) -> Result<(), IndexError> {
    let collections_dir = root.join("collections");
    if !collections_dir.exists() {
        return Ok(());
    }

    for entry in walk_sorted(&collections_dir) {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }

        let relative = strip_prefix(&path, root);
        if is_dotfile(&relative) {
            continue;
        }

        let Some(collection_name) = relative
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
        else {
            continue;
        };

        if !is_valid_identifier(collection_name) {
            return Err(IndexError::InvalidDataStem {
                path: relative.clone(),
            });
        }

        let content = std::fs::read_to_string(&path).unwrap_or_default();
        site.collections
            .entry(collection_name.to_string())
            .or_default()
            .insert(relative, content);
    }

    Ok(())
}

fn index_static(root: &Path, site: &mut SiteIndex) {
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

fn walk_sorted(dir: &Path) -> Vec<std::fs::DirEntry> {
    let mut entries = Vec::new();
    collect_entries(dir, &mut entries);
    entries.sort_by_key(|a| a.path());
    entries
}

fn collect_entries(dir: &Path, out: &mut Vec<std::fs::DirEntry>) {
    let iter = match std::fs::read_dir(dir) {
        Ok(iter) => iter,
        Err(_) => return,
    };

    for entry in iter.filter_map(Result::ok) {
        let path = entry.path();

        if path.is_dir() {
            collect_entries(&path, out);
        } else {
            out.push(entry);
        }
    }
}

fn strip_prefix(path: &Path, root: &Path) -> PathBuf {
    path.strip_prefix(root).unwrap_or(path).to_path_buf()
}

fn is_dotfile(path: &Path) -> bool {
    path.components().any(|c| {
        c.as_os_str()
            .to_str()
            .map(|s| s.starts_with('.') && s != "." && s != "..")
            .unwrap_or(false)
    })
}

fn is_valid_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_dynamic_path(path: &Path) -> bool {
    path.components().any(is_dynamic_component)
}

fn is_dynamic_component(component: std::path::Component) -> bool {
    let name = component.as_os_str().to_string_lossy();
    dynamic_param_name(&name).is_some()
}

fn dynamic_param_name(component: &str) -> Option<&str> {
    let stem = Path::new(component).file_stem().and_then(|s| s.to_str())?;
    let inner = stem.strip_prefix('[')?.strip_suffix(']')?;
    if is_valid_identifier(inner) {
        Some(inner)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_temp() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "insular-site-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_file(dir: &Path, name: &str, content: &str) {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut file = std::fs::File::create(&path).unwrap();
        file.write_all(content.as_bytes()).unwrap();
    }

    #[test]
    fn indexes_pages_and_sidecars() {
        let dir = make_temp();
        write_file(&dir, "pages/index.html", "<h1>Home</h1>");
        write_file(&dir, "pages/about.html", "<h1>About</h1>");
        write_file(&dir, "pages/about.json", r#"{"title":"About"}"#);

        let site = index(&dir).unwrap();
        assert_eq!(site.pages.len(), 2);
        assert!(site.pages[Path::new("pages/about.html")].sidecar.is_some());
        assert!(site.pages[Path::new("pages/index.html")].sidecar.is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn orphan_sidecar_is_an_error() {
        let dir = make_temp();
        write_file(&dir, "pages/missing.json", r#"{}"#);

        let err = index(&dir).unwrap_err();
        assert!(matches!(err, IndexError::OrphanSidecar { .. }));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_data_stem_is_an_error() {
        let dir = make_temp();
        write_file(&dir, "data/my-posts.json", r#"[]"#);

        let err = index(&dir).unwrap_err();
        assert!(matches!(err, IndexError::InvalidDataStem { .. }));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn indexes_layouts_and_static() {
        let dir = make_temp();
        write_file(&dir, "layouts/base.html", "<html></html>");
        write_file(&dir, "static/style.css", "body{}");

        let site = index(&dir).unwrap();
        assert!(site.layouts.contains_key("base"));
        assert!(
            site.static_files
                .contains_key(Path::new("static/style.css"))
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
