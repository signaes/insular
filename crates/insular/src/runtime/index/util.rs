use super::*;

pub(super) fn walk_sorted(dir: &Path) -> Vec<std::fs::DirEntry> {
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

pub(super) fn strip_prefix(path: &Path, root: &Path) -> PathBuf {
    path.strip_prefix(root).unwrap_or(path).to_path_buf()
}

pub(super) fn is_dotfile(path: &Path) -> bool {
    path.components()
        .any(|c| c.as_os_str().to_str().is_some_and(is_dot_segment))
}

fn is_dot_segment(segment: &str) -> bool {
    segment.starts_with('.') && segment != "." && segment != ".."
}

pub(super) fn is_valid_identifier(s: &str) -> bool {
    let mut chars = s.chars();

    match chars.next() {
        Some(c) if is_identifier_start(c) => {}
        _ => return false,
    }
    chars.all(is_identifier_continue)
}

fn is_identifier_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_identifier_continue(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

pub(super) fn warn_shadowed(html: &Path, tsx: &Path) {
    eprintln!(
        "warning: both `{}` and `{}` exist; using HTML",
        html.display(),
        tsx.display()
    );
}

pub(super) fn is_dynamic_path(path: &Path) -> bool {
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
