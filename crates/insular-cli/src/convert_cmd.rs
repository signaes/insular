//! Color conversion for CSS and `DESIGN.md` files.
//!
//! Converts hexadecimal colors to OKLCH while preserving the original hex in
//! a comment so the conversion is reversible and auditable.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use regex::Regex;

use crate::output::Output;

/// Target color space for conversion.
#[derive(Clone, Copy, Debug, Default, clap::ValueEnum)]
pub enum ColorSpace {
    /// OKLCH perceptual color space.
    #[default]
    Oklch,
}

/// Run `insular convert colors`.
pub fn run(paths: &[PathBuf], to: ColorSpace, write: bool, output: Output) -> ExitCode {
    if paths.is_empty() {
        output.error("at least one file or directory path is required");
        return ExitCode::FAILURE;
    }

    let mut changed = 0usize;
    let mut scanned = 0usize;
    let mut errors = Vec::new();

    for path in paths {
        match walk(path, to, write, output, &mut scanned, &mut changed) {
            Ok(()) => {}
            Err(err) => errors.push(format!("{}: {err}", path.display())),
        }
    }

    if !errors.is_empty() {
        for err in &errors {
            output.error(err);
        }
    }

    if !write {
        output.print_text(&format!(
            "scanned {scanned} file(s), would convert {changed} file(s) (dry run; use --write to apply)"
        ));
    } else {
        output.print_text(&format!(
            "scanned {scanned} file(s), converted {changed} file(s)"
        ));
    }

    if errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn walk(
    path: &Path,
    to: ColorSpace,
    write: bool,
    output: Output,
    scanned: &mut usize,
    changed: &mut usize,
) -> Result<(), String> {
    if path.is_file() {
        *scanned += 1;
        let converted = convert_file(path, to)?;
        if converted.changed {
            *changed += 1;
            if write {
                std::fs::write(path, converted.content)
                    .map_err(|err| format!("cannot write {}: {err}", path.display()))?;
                output.print_text(&format!("converted {}", path.display()));
            } else {
                output.print_text(&format!("would convert {}", path.display()));
            }
        }
        return Ok(());
    }

    if path.is_dir() {
        for entry in std::fs::read_dir(path)
            .map_err(|err| format!("cannot read directory {}: {err}", path.display()))?
        {
            let entry = entry.map_err(|err| format!("cannot read directory entry: {err}"))?;
            walk(&entry.path(), to, write, output, scanned, changed)?;
        }
        return Ok(());
    }

    Err(format!("path does not exist: {}", path.display()))
}

struct ConvertedFile {
    content: String,
    changed: bool,
}

fn convert_file(path: &Path, to: ColorSpace) -> Result<ConvertedFile, String> {
    let source = std::fs::read_to_string(path).map_err(|err| format!("cannot read file: {err}"))?;

    let converted = if path.file_name().is_some_and(|n| n == "DESIGN.md") {
        convert_design_md(&source)
    } else {
        convert_css(&source, to)
    };

    Ok(ConvertedFile {
        changed: converted != source,
        content: converted,
    })
}

fn convert_css(source: &str, _space: ColorSpace) -> String {
    hex_regex()
        .replace_all(source, |caps: &regex::Captures| {
            let hex = caps.get(0).unwrap().as_str();
            match hex_to_oklch(hex) {
                Some(oklch) => format!("{oklch} /* hex: {hex} */"),
                None => hex.to_string(),
            }
        })
        .into_owned()
}

fn convert_design_md(source: &str) -> String {
    let Some((start, end)) = insular::site::design::front_matter_range(source) else {
        return source.to_string();
    };

    let front = &source[start..end];
    let converted_front = hex_regex().replace_all(front, |caps: &regex::Captures| {
        let matched = caps.get(0).unwrap().as_str();
        let (hex, _quote) = strip_optional_quotes(matched);
        match hex_to_oklch(hex) {
            Some(oklch) => format!("{oklch} # hex: {hex}"),
            None => matched.to_string(),
        }
    });

    format!("{}{}{}", &source[..start], converted_front, &source[end..])
}

fn strip_optional_quotes(matched: &str) -> (&str, Option<char>) {
    let bytes = matched.as_bytes();
    if bytes.len() >= 2 {
        let first = bytes[0] as char;
        let last = bytes[bytes.len() - 1] as char;
        if matches!(first, '\'' | '"') && first == last {
            return (&matched[1..matched.len() - 1], Some(first));
        }
    }
    (matched, None)
}

fn hex_to_oklch(hex: &str) -> Option<String> {
    let color = mrk_css::css::values::Color::hex(hex)?;
    let oklch = color.into_oklch().ok()?;
    Some(oklch.to_string())
}

fn hex_regex() -> &'static Regex {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r##"'#[0-9A-Fa-f]{8}'|'#[0-9A-Fa-f]{6}'|'#[0-9A-Fa-f]{4}'|'#[0-9A-Fa-f]{3}'|"#[0-9A-Fa-f]{8}"|"#[0-9A-Fa-f]{6}"|"#[0-9A-Fa-f]{4}"|"#[0-9A-Fa-f]{3}"|#(?:[0-9A-Fa-f]{8}|[0-9A-Fa-f]{6}|[0-9A-Fa-f]{4}|[0-9A-Fa-f]{3})\b"##,
        )
        .expect("hex color regex is valid")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_hex_in_css() {
        let source = ":root { --primary: #1A1C2E; }";
        let converted = convert_css(source, ColorSpace::Oklch);
        assert!(converted.contains("oklch("));
        assert!(converted.contains("/* hex: #1A1C2E */"));
        assert!(!converted.contains("#1A1C2E;"));
    }

    #[test]
    fn converts_quoted_hex_in_design_md_front_matter() {
        let source = "---\ncolors:\n  primary: '#1A1C2E'\n---\n# Body\n";
        let converted = convert_design_md(source);
        assert!(converted.contains("oklch("));
        assert!(converted.contains("# hex: #1A1C2E"));
        assert!(!converted.contains("'#1A1C2E'"));
    }

    #[test]
    fn leaves_design_md_body_unchanged() {
        let source = "---\ncolors:\n  primary: '#1A1C2E'\n---\n# Body\nUse `#6C7278` here.\n";
        let converted = convert_design_md(source);
        assert!(converted.contains("Use `#6C7278` here."));
    }

    #[test]
    fn preserves_unquoted_hex_in_design_md() {
        let source = "---\ncolors:\n  primary: #1A1C2E\n---\n";
        let converted = convert_design_md(source);
        assert!(converted.contains("primary: oklch("));
        assert!(converted.contains("# hex: #1A1C2E"));
    }

    #[test]
    fn short_hex_is_converted() {
        let source = ".x { color: #fff; }";
        let converted = convert_css(source, ColorSpace::Oklch);
        assert!(converted.contains("oklch("));
        assert!(converted.contains("/* hex: #fff */"));
    }
}
