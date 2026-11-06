//! The `insular status` command.
//!
//! Reports a high-level view of a project: its root directory, discovered
//! components, configured aliases and themes, lock-file entries, and any
//! snapshot baselines that are still pending.

use std::path::Path;
use std::process::ExitCode;

use insular::site::{components, config, test_runner};
use serde::Serialize;

use crate::lock::{LOCK_FILE_NAME, LockFile};
use crate::output::Output;

/// Structured output for `insular status`.
#[derive(Serialize)]
struct StatusResult {
    ok: bool,
    root: String,
    components: Vec<ComponentStatus>,
    aliases: Vec<AliasStatus>,
    themes: Vec<String>,
    lock: Vec<LockStatus>,
    pending_snapshots: Vec<PendingSnapshot>,
}

#[derive(Serialize)]
struct ComponentStatus {
    name: String,
    path: String,
    shape: &'static str,
    has_css: bool,
    has_js: bool,
}

#[derive(Serialize)]
struct AliasStatus {
    alias: String,
    path: String,
}

#[derive(Serialize)]
struct LockStatus {
    name: String,
    version: String,
    source: String,
    hash: String,
    dependents: Vec<String>,
}

#[derive(Serialize)]
struct PendingSnapshot {
    component: String,
    fixture: String,
    kind: &'static str,
    path: String,
}

/// Run `insular status` against a directory.
pub fn run(dir: &Path, output: Output) -> ExitCode {
    match gather_status(dir) {
        Ok(status) => {
            let text = format_status(&status);
            output.print(&text, &status);
            ExitCode::SUCCESS
        }
        Err(err) => {
            output.error(&err);
            ExitCode::FAILURE
        }
    }
}

fn gather_status(dir: &Path) -> Result<StatusResult, String> {
    let root = std::fs::canonicalize(dir)
        .map_err(|err| format!("cannot resolve `{}`: {err}", dir.display()))?;

    let config = config::load(&root).map_err(|err| err.to_string())?;
    let components_dir = root.join("components");

    let component_entries = if components_dir.is_dir() {
        components::discover(&components_dir)
    } else {
        Vec::new()
    };

    let component_status: Vec<ComponentStatus> = component_entries
        .iter()
        .map(|entry| {
            let relative =
                components::relative_path(&components_dir, &entry.html_path).unwrap_or_default();
            let shape = if relative.contains('/') {
                "directory"
            } else {
                "flat"
            };

            ComponentStatus {
                name: entry.name.clone(),
                path: relative,
                shape,
                has_css: entry.css_path.is_some(),
                has_js: entry.js_path.is_some(),
            }
        })
        .collect();

    let aliases: Vec<AliasStatus> = config
        .aliases
        .iter()
        .map(|(alias, path)| AliasStatus {
            alias: alias.clone(),
            path: relative_to(&root, path),
        })
        .collect();

    let themes: Vec<String> = config
        .theme
        .iter()
        .map(|path| relative_to(&root, path))
        .collect();

    let lock = if components_dir.is_dir() {
        LockFile::load(&components_dir.join(LOCK_FILE_NAME))
            .map(|lock| {
                lock.components
                    .values()
                    .map(|entry| LockStatus {
                        name: entry.name.clone(),
                        version: entry.version.clone(),
                        source: entry.source.clone(),
                        hash: entry.hash.clone(),
                        dependents: entry.dependents.clone(),
                    })
                    .collect()
            })
            .map_err(|err| err.to_string())?
    } else {
        Vec::new()
    };

    let pending_snapshots = if components_dir.is_dir() {
        pending_snapshots(&components_dir, &component_entries)?
    } else {
        Vec::new()
    };

    Ok(StatusResult {
        ok: true,
        root: root.display().to_string(),
        components: component_status,
        aliases,
        themes,
        lock,
        pending_snapshots,
    })
}

fn pending_snapshots(
    components_dir: &Path,
    entries: &[components::ComponentEntry],
) -> Result<Vec<PendingSnapshot>, String> {
    let mut pending = Vec::new();

    for entry in entries {
        let fixtures = test_runner::discover_fixtures(components_dir, entry)?;

        let template = match insular_core::Template::parse_file(&entry.html_path) {
            Ok(t) => t,
            Err(err) => {
                return Err(format!(
                    "cannot parse {}: {}",
                    entry.html_path.display(),
                    err.diagnostics
                        .into_iter()
                        .map(|d| d.message)
                        .collect::<Vec<_>>()
                        .join("; ")
                ));
            }
        };

        for fixture in fixtures {
            if !fixture.html_snapshot_path.is_file() {
                pending.push(PendingSnapshot {
                    component: entry.name.clone(),
                    fixture: fixture.name.clone(),
                    kind: "html",
                    path: relative_to(components_dir, &fixture.html_snapshot_path),
                });
            }

            if fixture.js && !fixture.js_snapshot_path.is_file() {
                pending.push(PendingSnapshot {
                    component: entry.name.clone(),
                    fixture: fixture.name.clone(),
                    kind: "js",
                    path: relative_to(components_dir, &fixture.js_snapshot_path),
                });
            }

            let rendered = template.render(&fixture.props, &fixture.slots);
            let salt_usage = insular::site::salt_assets::collect_usage(&rendered);

            if !salt_usage.is_empty() && !fixture.salt_snapshot_path.is_file() {
                pending.push(PendingSnapshot {
                    component: entry.name.clone(),
                    fixture: fixture.name.clone(),
                    kind: "salt",
                    path: relative_to(components_dir, &fixture.salt_snapshot_path),
                });
            }
        }
    }

    Ok(pending)
}

fn relative_to(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn format_status(status: &StatusResult) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular-status-{n}"));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn write_file(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, content).unwrap();
    }

    #[test]
    fn status_reports_components_and_pending_snapshots() {
        let dir = temp_dir();
        let components_dir = dir.join("components");
        write_file(
            &components_dir.join("button/button.html"),
            "<button>Hi</button>",
        );
        write_file(
            &components_dir.join("button/button.css"),
            "button { color: red; }",
        );
        write_file(
            &components_dir.join("button/tests/default.test.json"),
            r#"{"props":{},"js":false}"#,
        );

        let status = gather_status(&dir).unwrap();
        assert_eq!(status.components.len(), 1);
        assert_eq!(status.components[0].name, "button");
        assert_eq!(status.components[0].shape, "directory");
        assert!(status.components[0].has_css);
        assert!(!status.components[0].has_js);
        assert_eq!(status.pending_snapshots.len(), 1);
        assert_eq!(status.pending_snapshots[0].kind, "html");
    }

    #[test]
    fn status_reports_aliases_themes_and_lock() {
        let dir = temp_dir();
        write_file(
            &dir.join("insular.json"),
            r#"{
                "aliases": {"shadcn-button": "components/shadcn/button"},
                "theme": ["themes/acme.css"]
            }"#,
        );
        std::fs::create_dir_all(dir.join("themes")).unwrap();
        write_file(&dir.join("themes/acme.css"), ":root{--a:1}");

        let components_dir = dir.join("components");
        std::fs::create_dir_all(&components_dir).unwrap();
        write_file(
            &components_dir.join("insular.lock.json"),
            r#"{
                "version": 1,
                "components": {
                    "button@1.0.0": {
                        "name": "button",
                        "version": "1.0.0",
                        "source": "https://example.com/components/button",
                        "hash": "sha256:abc",
                        "dependents": []
                    }
                },
                "graph": {}
            }"#,
        );

        let status = gather_status(&dir).unwrap();
        assert_eq!(status.aliases.len(), 1);
        assert_eq!(status.aliases[0].alias, "shadcn-button");
        assert_eq!(status.themes.len(), 1);
        assert_eq!(status.themes[0], "themes/acme.css");
        assert_eq!(status.lock.len(), 1);
        assert_eq!(status.lock[0].name, "button");
    }
}
