//! Pure rebuild decision for filesystem changes.

use std::path::{Path, PathBuf};

use notify::EventKind;

/// A filesystem change kind that can trigger a rebuild.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    /// A file or directory was created.
    Create,

    /// A file or directory was modified.
    Modify,

    /// A file or directory was removed.
    Remove,

    /// Any other filesystem event.
    Other,
}

/// Decide whether a filesystem change should trigger a rebuild.
///
/// A change triggers a rebuild when its kind is a create, modify, or remove
/// and at least one affected path is outside the output directory and is not
/// an editor swap file. Events with no paths are treated as relevant.
pub fn should_rebuild(kind: ChangeKind, paths: &[PathBuf], root: &Path, out: &Path) -> bool {
    if kind == ChangeKind::Other {
        return false;
    }

    if paths.is_empty() {
        return true;
    }

    paths.iter().any(|path| !is_ignored(path, root, out))
}

pub(super) fn change_kind(kind: &EventKind) -> ChangeKind {
    match kind {
        EventKind::Create(_) => ChangeKind::Create,
        EventKind::Modify(_) => ChangeKind::Modify,
        EventKind::Remove(_) => ChangeKind::Remove,
        _ => ChangeKind::Other,
    }
}

fn is_ignored(path: &Path, root: &Path, out: &Path) -> bool {
    is_in_output_dir(path, root, out) || is_editor_swap_file(path)
}

fn is_in_output_dir(path: &Path, root: &Path, out: &Path) -> bool {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let out = out.strip_prefix(root).unwrap_or(out);

    relative.starts_with(out) || path.starts_with(out)
}

fn is_editor_swap_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };

    name == ".DS_Store"
        || name.starts_with(".#")
        || (name.starts_with('#') && name.ends_with('#'))
        || name.ends_with('~')
        || name.ends_with(".swp")
        || name.ends_with(".swx")
        || name.ends_with(".swo")
}
