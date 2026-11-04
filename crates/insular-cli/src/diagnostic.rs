//! Diagnostic printing for the CLI.

use std::path::{Path, PathBuf};

use insular_core::Diagnostic;

/// Print a diagnostic in rustc style, relative to `root`.
pub fn print(diagnostic: &Diagnostic, root: &Path) {
    let path = make_relative(&diagnostic.path, root);
    eprintln!(
        "error: {}:{}:{}: {}",
        path.display(),
        diagnostic.line,
        diagnostic.column,
        diagnostic.message
    );

    if let Some(line) = read_line(root.join(&diagnostic.path), diagnostic.line) {
        eprintln!("   |");
        eprintln!("{:>3} | {}", diagnostic.line, line);
        eprintln!("   | {}^", " ".repeat(diagnostic.column.saturating_sub(1)));
        eprintln!("   |");
    }
}

fn make_relative(path: &Path, root: &Path) -> PathBuf {
    path.strip_prefix(root).unwrap_or(path).to_path_buf()
}

fn read_line(path: PathBuf, line: usize) -> Option<String> {
    let source = std::fs::read_to_string(path).ok()?;
    source
        .lines()
        .nth(line.saturating_sub(1))
        .map(|s| s.to_string())
}
