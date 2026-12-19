//! Tests for the CSS static checks and their fixtures.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

mod contrast;
mod declarations;
mod gallery;
mod output;
mod repository;
mod rules;
mod source;
mod walk;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_root(name: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "insular-css-check-{name}-{}-{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn valid_token_file(extra: &str) -> String {
    format!(
        ":root {{\n  --palette-light: oklch(100% 0 0);\n  --palette-dark: oklch(0% 0 0);\n  --color-text: oklch(20% 0 0);\n  --color-bg: oklch(100% 0 0);\n  --color-surface: oklch(100% 0 0);\n  --color-surface-muted: oklch(98% 0 0);\n  --color-surface-hover: oklch(97% 0 0);\n  --color-text-muted: oklch(40% 0 0);\n  --color-primary: oklch(20% 0 0);\n  --color-primary-foreground: oklch(100% 0 0);\n  --color-accent: oklch(30% 0 0);\n  --color-accent-foreground: oklch(100% 0 0);\n  --color-danger: oklch(35% 0 0);\n  --color-danger-foreground: oklch(100% 0 0);\n  --color-danger-surface: oklch(95% 0 0);\n  --color-danger-text: oklch(30% 0 0);\n  --color-disabled-bg: oklch(40% 0 0);\n  --color-disabled-foreground: oklch(100% 0 0);\n  --color-border: oklch(55% 0 0);\n  --color-danger-border: oklch(35% 0 0);\n  --color-focus: oklch(30% 0 0);\n{extra}}}\n@media (prefers-reduced-motion: reduce) {{ * {{ transition: none; }} }}\n@page {{ margin: 2cm; }}\n@media print {{ :root {{ color-scheme: light; }} }}\n"
    )
}

fn write_valid_repo(root: &Path) {
    let token = valid_token_file("");
    write(&root.join("examples/gallery/themes/default.css"), &token);
    write(
        &root.join("examples/gallery/themes/dark.css"),
        ":root {\n  --color-text: var(--palette-light);\n  --color-bg: var(--palette-dark);\n  --color-surface: var(--palette-dark);\n  --color-surface-muted: var(--palette-dark);\n  --color-surface-hover: var(--palette-dark);\n  --color-text-muted: var(--palette-light);\n  --color-primary: var(--palette-dark);\n  --color-primary-foreground: var(--palette-light);\n  --color-accent: var(--palette-dark);\n  --color-accent-foreground: var(--palette-light);\n  --color-danger: var(--palette-dark);\n  --color-danger-foreground: var(--palette-light);\n  --color-danger-surface: var(--palette-dark);\n  --color-danger-text: var(--palette-light);\n  --color-disabled-bg: var(--palette-dark);\n  --color-disabled-foreground: var(--palette-light);\n  --color-border: var(--palette-light);\n  --color-danger-border: var(--palette-light);\n  --color-focus: var(--palette-light);\n}\n@media print {\n  :root { --color-text: var(--palette-dark); }\n}\n",
    );
    write(
        &root.join("examples/gallery/components/button/button.css"),
        "@import url(\"../../themes/default.css\");\n.button { color: var(--color-text); }\n",
    );
    write(
        &root.join("examples/backend-axum/static/style.css"),
        ":root {\n  --color-text: oklch(20% 0 0);\n  --color-bg: oklch(100% 0 0);\n  --color-surface: oklch(100% 0 0);\n  --color-text-muted: oklch(40% 0 0);\n  --color-border: oklch(55% 0 0);\n  --color-focus: oklch(30% 0 0);\n}\n@media (prefers-reduced-motion: reduce) {}\n@page { margin: 2cm; }\n@media print {}\n",
    );
    write(
        &root.join("examples/backend-axum/components/card.css"),
        ".card { color: var(--color-text); }\n",
    );
    write(
        &root.join("examples/site/static/style.css"),
        ":root {\n  --color-text: oklch(20% 0 0);\n  --color-bg: oklch(100% 0 0);\n  --color-text-muted: oklch(40% 0 0);\n  --color-border: oklch(55% 0 0);\n  --color-focus: oklch(30% 0 0);\n}\n@media (prefers-reduced-motion: reduce) {}\n@page { margin: 2cm; }\n@media print {}\n",
    );
    write(
        &root.join("crates/insular-cli/src/gallery/styles.rs"),
        "const GALLERY_CSS: &str = r#\"\n:root {\n  --gallery-text: oklch(20% 0 0);\n  --gallery-bg: oklch(100% 0 0);\n}\n.a { color: var(--gallery-text); background: var(--gallery-bg); }\n@media (prefers-reduced-motion: reduce) {}\n@page { margin: 2cm; }\n@media print {}\n\"#;\n",
    );
}

fn diagnostics_for(result: &CssCheckResult) -> Vec<String> {
    result
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.message.clone())
        .collect()
}
