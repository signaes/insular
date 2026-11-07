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

#[cfg(test)]
mod tests {
    use super::*;
    use insular_core::Diagnostic;

    #[test]
    fn print_includes_source_line_and_caret() {
        let dir =
            std::env::temp_dir().join(format!("insular-diagnostic-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("page.html"), "<div>\n  <bad>\n</div>\n").unwrap();

        let diagnostic = Diagnostic {
            path: dir.join("page.html"),
            line: 2,
            column: 3,
            message: "unknown element `bad`".to_string(),
        };

        let mut buf = Vec::new();
        print_to(&diagnostic, &dir, &mut buf);
        let output = String::from_utf8(buf).unwrap();

        assert!(output.contains("error: page.html:2:3: unknown element `bad`"));
        assert!(output.contains("  2 |   <bad>"));
        assert!(output.contains("   |   ^"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn print_to(diagnostic: &Diagnostic, root: &Path, writer: &mut dyn std::io::Write) {
        let path = make_relative(&diagnostic.path, root);
        writeln!(
            writer,
            "error: {}:{}:{}: {}",
            path.display(),
            diagnostic.line,
            diagnostic.column,
            diagnostic.message
        )
        .unwrap();

        if let Some(line) = read_line(root.join(&diagnostic.path), diagnostic.line) {
            writeln!(writer, "   |").unwrap();
            writeln!(writer, "{:>3} | {}", diagnostic.line, line).unwrap();
            writeln!(
                writer,
                "   | {}^",
                " ".repeat(diagnostic.column.saturating_sub(1))
            )
            .unwrap();
            writeln!(writer, "   |").unwrap();
        }
    }
}
