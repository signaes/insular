//! Color conversion for CSS and `DESIGN.md` files.
//!
//! Converts hexadecimal colors to OKLCH while preserving the original hex in
//! a comment so the conversion is reversible and auditable.

mod color;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::error::CliError;
use crate::output::Output;

use color::{convert_css, convert_design_md};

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
) -> Result<(), CliError> {
    if path.is_dir() {
        for entry_path in sorted_entry_paths(path)? {
            walk(&entry_path, to, write, output, scanned, changed)?;
        }

        return Ok(());
    }

    if !path.is_file() {
        return Err(CliError::message(format!(
            "path does not exist: {}",
            path.display()
        )));
    }

    *scanned += 1;
    let converted = convert_file(path, to)?;

    if !converted.changed {
        return Ok(());
    }

    *changed += 1;

    match write {
        true => {
            std::fs::write(path, converted.content)
                .map_err(|err| CliError::io(format!("cannot write {}", path.display()), err))?;
            output.print_text(&format!("converted {}", path.display()));
        }
        false => output.print_text(&format!("would convert {}", path.display())),
    }
    Ok(())
}

/// Collect directory entry paths sorted by file name, tie-broken by full path,
/// so traversal, stdout, and write order never depend on `read_dir` order.
fn sorted_entry_paths(path: &Path) -> Result<Vec<PathBuf>, CliError> {
    let entries = std::fs::read_dir(path)
        .map_err(|err| CliError::io(format!("cannot read directory {}", path.display()), err))?;

    let mut paths = Vec::new();

    for entry in entries {
        paths.push(entry_path(entry)?);
    }

    paths.sort_by(|left, right| compare_entry_paths(left, right));

    Ok(paths)
}

fn compare_entry_paths(left: &Path, right: &Path) -> std::cmp::Ordering {
    left.file_name()
        .cmp(&right.file_name())
        .then_with(|| left.cmp(right))
}

fn entry_path(entry: std::io::Result<std::fs::DirEntry>) -> Result<PathBuf, CliError> {
    entry
        .map(|entry| entry.path())
        .map_err(|err| CliError::io("cannot read directory entry", err))
}

struct ConvertedFile {
    content: String,
    changed: bool,
}

fn convert_file(path: &Path, to: ColorSpace) -> Result<ConvertedFile, CliError> {
    let source =
        std::fs::read_to_string(path).map_err(|err| CliError::io("cannot read file", err))?;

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
