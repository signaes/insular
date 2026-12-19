//! Human-readable status formatting.

use std::path::Path;

use super::StatusResult;

pub(super) fn relative_to(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

pub(super) fn format_status(status: &StatusResult) -> String {
    let mut lines = Vec::new();
    lines.push(format!("root: {}", status.root));

    lines.push(format!("\ncomponents ({}):", status.components.len()));

    if status.components.is_empty() {
        lines.push("  none".to_string());
    } else {
        for component in &status.components {
            let extras = [
                Some(component.shape),
                component.has_css.then_some("css"),
                component.has_js.then_some("js"),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(", ");

            lines.push(format!(
                "  {} ({}) at {}",
                component.name, extras, component.path
            ));
        }
    }

    lines.push(format!("\naliases ({}):", status.aliases.len()));

    if status.aliases.is_empty() {
        lines.push("  none".to_string());
    } else {
        for alias in &status.aliases {
            lines.push(format!("  {} -> {}", alias.alias, alias.path));
        }
    }

    lines.push(format!("\nthemes ({}):", status.themes.len()));

    if status.themes.is_empty() {
        lines.push("  none".to_string());
    } else {
        for theme in &status.themes {
            lines.push(format!("  {theme}"));
        }
    }

    lines.push(format!("\nlock entries ({}):", status.lock.len()));

    if status.lock.is_empty() {
        lines.push("  none".to_string());
    } else {
        for entry in &status.lock {
            lines.push(format!(
                "  {}@{} from {} (hash: {})",
                entry.name, entry.version, entry.source, entry.hash
            ));
        }
    }

    lines.push(format!(
        "\npending snapshots ({}):",
        status.pending_snapshots.len()
    ));

    if status.pending_snapshots.is_empty() {
        lines.push("  none".to_string());
    } else {
        for pending in &status.pending_snapshots {
            lines.push(format!(
                "  {} / {} ({}) at {}",
                pending.component, pending.fixture, pending.kind, pending.path
            ));
        }
    }

    lines.join("\n")
}
