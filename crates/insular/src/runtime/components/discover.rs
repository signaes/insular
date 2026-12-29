use super::*;

/// Discover all components under `root`.
///
/// Flat `.html` and `.svg` files win over directory components with the same
/// name. A directory component is recognized when it contains
/// `<name>/<name>.html`. Component directories are not recursively searched
/// for nested components. When both `<name>.html` and `<name>.svg` exist, the
/// `.html` component wins and a warning is printed to stderr.
pub fn discover(root: &Path) -> Vec<ComponentEntry> {
    let mut out = Vec::new();
    discover_recursive(root, &mut out);
    out
}

fn discover_recursive(current: &Path, out: &mut Vec<ComponentEntry>) {
    let Ok(entries) = std::fs::read_dir(current) else {
        return;
    };

    let mut files: Vec<PathBuf> = Vec::new();
    let mut dirs: Vec<PathBuf> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            dirs.push(path);
        } else if is_component_file(&path) {
            files.push(path);
        }
    }

    files.sort();
    dirs.sort();

    let mut taken: BTreeSet<String> = BTreeSet::new();

    for (path, name) in files
        .iter()
        .filter_map(|path| component_name(path).map(|name| (path, name)))
    {
        if is_svg_file(path) {
            let html_sibling = path.with_extension("html");

            if html_sibling.is_file() {
                warn_svg_shadowed(&html_sibling, path);
                continue;
            }
        }

        taken.insert(name.clone());
        out.push(entry_for(name, path));
    }

    for (dir, name) in dirs.iter().filter_map(|dir| {
        dir.file_stem()
            .and_then(|s| s.to_str())
            .map(String::from)
            .map(|name| (dir, name))
    }) {
        let html_inside = dir.join(format!("{name}.html"));

        if !html_inside.is_file() {
            discover_recursive(dir, out);
            continue;
        }

        if !taken.contains(&name) {
            out.push(entry_for(name, &html_inside));
        }

        // Do not recurse into component directories; their contents are
        // private assets of that component.
    }
}

fn is_component_file(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|s| s.to_str()),
        Some("html" | "svg")
    )
}

fn is_svg_file(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()) == Some("svg")
}

fn warn_svg_shadowed(html_path: &Path, svg_path: &Path) {
    eprintln!(
        "warning: both `{}` and `{}` exist; using HTML",
        html_path.display(),
        svg_path.display()
    );
}

fn entry_for(name: String, html_path: &Path) -> ComponentEntry {
    let (css_path, script) = crate::runtime::component_assets::resolve_sibling_assets(html_path);

    ComponentEntry {
        name,
        html_path: html_path.to_path_buf(),
        css_path,
        script,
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
