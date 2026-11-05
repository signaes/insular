//! Component discovery for site builds and the component gallery.
//!
//! Components may be flat files (`components/button.html`) or directories
//! (`components/button/button.html`). Flat files take precedence when both
//! shapes exist for the same name. Each component may have optional CSS and
//! JS siblings and preview-prop JSON files.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A discovered component, either flat or inside a directory.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct ComponentEntry {
    /// Component name, used as tag stem and island name.
    pub name: String,

    /// Absolute path to the `.html` template.
    pub html_path: PathBuf,

    /// Absolute path to the optional `<name>.css` file.
    pub css_path: Option<PathBuf>,

    /// Absolute path to the optional `<name>.js` file.
    pub js_path: Option<PathBuf>,
}

/// Discover all components under `root`.
///
/// Flat files win over directory components with the same name. A directory
/// component is recognized when it contains `<name>/<name>.html`. Component
/// directories are not recursively searched for nested components.
pub fn discover(root: &Path) -> Vec<ComponentEntry> {
    let mut out = Vec::new();
    discover_recursive(root, root, &mut out);
    out
}

fn discover_recursive(root: &Path, current: &Path, out: &mut Vec<ComponentEntry>) {
    let Ok(entries) = std::fs::read_dir(current) else {
        return;
    };

    let mut files: Vec<PathBuf> = Vec::new();
    let mut dirs: Vec<PathBuf> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            dirs.push(path);
        } else if path.extension().and_then(|s| s.to_str()) == Some("html") {
            files.push(path);
        }
    }

    files.sort();
    dirs.sort();

    let mut taken: BTreeSet<String> = BTreeSet::new();

    for path in &files {
        let Some(name) = component_name(path) else {
            continue;
        };
        taken.insert(name.clone());
        out.push(entry_for(root, name, path));
    }

    for dir in &dirs {
        let Some(name) = dir.file_stem().and_then(|s| s.to_str()).map(String::from) else {
            continue;
        };

        let html_inside = dir.join(format!("{name}.html"));
        if html_inside.is_file() {
            if !taken.contains(&name) {
                out.push(entry_for(root, name, &html_inside));
            }
            // Do not recurse into component directories; their contents are
            // private assets of that component.
            continue;
        }

        discover_recursive(root, dir, out);
    }
}

fn entry_for(root: &Path, name: String, html_path: &Path) -> ComponentEntry {
    let parent = html_path.parent().unwrap_or(root);
    let css_path = parent.join(format!("{name}.css"));
    let js_path = parent.join(format!("{name}.js"));

    ComponentEntry {
        name,
        html_path: html_path.to_path_buf(),
        css_path: css_path.is_file().then_some(css_path),
        js_path: js_path.is_file().then_some(js_path),
    }
}

fn component_name(path: &Path) -> Option<String> {
    path.file_stem().and_then(|s| s.to_str()).map(String::from)
}

/// Return the component path relative to `root`, using `/` separators.
pub fn relative_path(root: &Path, html_path: &Path) -> Option<String> {
    let relative = html_path.strip_prefix(root).unwrap_or(html_path);
    Some(
        relative
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/"),
    )
}

/// Return the directory group for a relative component path.
pub fn component_group(relative: &str) -> String {
    match relative.rfind('/') {
        Some(idx) => relative[..idx].to_string(),
        None => String::new(),
    }
}

/// Discover preview prop variants for `html_path`.
///
/// `<stem>.preview.json` becomes the default variant; `<stem>.preview.<name>.json`
/// becomes a named variant. Variants are sorted so the default variant is first.
pub fn list_preview_variants(html_path: &Path) -> Vec<Variant> {
    let Some(stem) = html_path.file_stem().and_then(|s| s.to_str()) else {
        return Vec::new();
    };
    let Some(parent) = html_path.parent() else {
        return Vec::new();
    };

    let prefix = format!("{stem}.preview.");
    let default_name = format!("{stem}.preview.json");

    let mut variants = Vec::new();
    let Ok(entries) = std::fs::read_dir(parent) else {
        return variants;
    };

    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if !name.ends_with(".json") {
            continue;
        }

        if name == default_name {
            let props = load_props(&entry.path());
            variants.push(Variant { name: None, props });
        } else if let Some(suffix) = name.strip_prefix(&prefix) {
            let variant_name = suffix.strip_suffix(".json").unwrap_or(suffix);
            let props = load_props(&entry.path());
            variants.push(Variant {
                name: Some(variant_name.to_string()),
                props,
            });
        }
    }

    variants.sort_by(|a, b| match (&a.name, &b.name) {
        (None, _) => std::cmp::Ordering::Less,
        (_, None) => std::cmp::Ordering::Greater,
        (Some(a), Some(b)) => a.cmp(b),
    });
    variants
}

/// Load props from a preview JSON file, returning empty props on any error.
fn load_props(path: &Path) -> insular_core::Props {
    match std::fs::read_to_string(path) {
        Ok(source) => match insular_core::json::decode(&source) {
            Ok(insular_core::Value::Map(map)) => map,
            _ => std::collections::BTreeMap::new(),
        },
        Err(_) => std::collections::BTreeMap::new(),
    }
}

/// A single preview variation of a component.
#[derive(Debug, Clone)]
pub struct Variant {
    /// `None` for the default `<stem>.preview.json`; otherwise the name suffix.
    pub name: Option<String>,
    /// Props deserialized from the preview JSON file.
    pub props: insular_core::Props,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let n = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular_components_{n}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_file(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, content).unwrap();
    }

    #[test]
    fn discovers_flat_component() {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button>Hi</button>");

        let found = discover(&dir);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "button");
        assert_eq!(found[0].html_path, dir.join("button.html"));
        assert!(found[0].css_path.is_none());
        assert!(found[0].js_path.is_none());
    }

    #[test]
    fn discovers_directory_component() {
        let dir = temp_dir();
        write_file(&dir.join("card/card.html"), "<article>Card</article>");

        let found = discover(&dir);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "card");
        assert_eq!(found[0].html_path, dir.join("card/card.html"));
    }

    #[test]
    fn flat_wins_over_directory() {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button>Flat</button>");
        write_file(&dir.join("button/button.html"), "<button>Dir</button>");

        let found = discover(&dir);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].html_path, dir.join("button.html"));
    }

    #[test]
    fn finds_css_and_js_siblings() {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button>Hi</button>");
        write_file(&dir.join("button.css"), "button { color: red; }");
        write_file(&dir.join("button.js"), "export default {};");

        let found = discover(&dir);
        assert_eq!(found[0].css_path, Some(dir.join("button.css")));
        assert_eq!(found[0].js_path, Some(dir.join("button.js")));
    }

    #[test]
    fn finds_css_and_js_inside_directory_component() {
        let dir = temp_dir();
        write_file(&dir.join("card/card.html"), "<article>Card</article>");
        write_file(&dir.join("card/card.css"), "article { color: red; }");
        write_file(&dir.join("card/card.js"), "export default {};");

        let found = discover(&dir);
        assert_eq!(found[0].css_path, Some(dir.join("card/card.css")));
        assert_eq!(found[0].js_path, Some(dir.join("card/card.js")));
    }

    #[test]
    fn does_not_recurse_into_component_directory() {
        let dir = temp_dir();
        write_file(&dir.join("card/card.html"), "<article>Card</article>");
        write_file(&dir.join("card/header.html"), "<header>Header</header>");

        let found = discover(&dir);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "card");
    }

    #[test]
    fn groups_nested_components() {
        let dir = temp_dir();
        write_file(&dir.join("feedback/alert.html"), "<div>Alert</div>");

        let found = discover(&dir);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "alert");
        let rel = relative_path(&dir, &found[0].html_path).unwrap();
        assert_eq!(component_group(&rel), "feedback");
    }

    #[test]
    fn list_preview_variants_finds_default_and_named() {
        let dir = temp_dir();
        let html = dir.join("button.html");
        write_file(&html, "<button>Hi</button>");
        write_file(&dir.join("button.preview.json"), r#"{"label":"default"}"#);
        write_file(
            &dir.join("button.preview.primary.json"),
            r#"{"label":"primary"}"#,
        );

        let variants = list_preview_variants(&html);
        assert_eq!(variants.len(), 2);
        assert!(variants[0].name.is_none());
        assert_eq!(variants[1].name.as_deref(), Some("primary"));
    }

    #[test]
    fn list_preview_variants_finds_directory_component_variants() {
        let dir = temp_dir();
        let html = dir.join("card/card.html");
        write_file(&html, "<article>{{ title }}</article>");
        write_file(
            &dir.join("card/card.preview.json"),
            r#"{"title":"default"}"#,
        );
        write_file(
            &dir.join("card/card.preview.featured.json"),
            r#"{"title":"featured"}"#,
        );

        let variants = list_preview_variants(&html);
        assert_eq!(variants.len(), 2);
        assert!(variants[0].name.is_none());
        assert_eq!(variants[0].props.get("title").unwrap().to_text(), "default");
        assert_eq!(variants[1].name.as_deref(), Some("featured"));
        assert_eq!(
            variants[1].props.get("title").unwrap().to_text(),
            "featured"
        );
    }
}
