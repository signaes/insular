//! The `insular component generate` command.

mod files;
mod templates;

#[cfg(test)]
mod tests;

use std::path::Path;
use std::process::ExitCode;

use serde::Serialize;

use crate::error::CliError;
use crate::output::Output;

use files::{GeneratedPaths, validate_name, write_generated_files};

/// Structured output for `insular component generate`.
#[derive(Serialize)]
struct GenerateResult {
    ok: bool,
    name: String,
    components_dir: String,
    flat: bool,
}

/// Options for `insular component generate`.
#[derive(Debug, Default, Clone, Copy)]
pub struct GenerateOptions {
    /// Create a flat component instead of a directory component.
    pub flat: bool,

    /// Skip generating a script file.
    pub no_js: bool,

    /// Skip generating a stylesheet.
    pub no_css: bool,

    /// Generate an island component with client-side state.
    pub island: bool,

    /// Generate TypeScript instead of JavaScript.
    pub ts: bool,

    /// Print what would happen without writing files.
    pub dry_run: bool,
}

/// Run `insular component generate <name>`.
pub fn run(name: &str, components_dir: &Path, options: GenerateOptions, out: Output) -> ExitCode {
    if let Err(err) = generate_component(name, components_dir, options, out) {
        out.error(&err.to_string());
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn generate_component(
    name: &str,
    components_dir: &Path,
    options: GenerateOptions,
    out: Output,
) -> Result<(), CliError> {
    let GenerateOptions {
        flat,
        no_js,
        island,
        ts,
        dry_run,
        ..
    } = options;
    validate_name(name)?;

    if island_without_js(island, no_js) {
        return Err(CliError::message("--island cannot be used with --no-js"));
    }

    if ts_without_js(ts, no_js) {
        return Err(CliError::message("--ts cannot be used with --no-js"));
    }

    let js_ext = if ts { "ts" } else { "js" };

    let (html_path, css_path, js_path, preview_path, test_path) = if flat {
        let base = components_dir.join(name);
        (
            base.with_extension("html"),
            base.with_extension("css"),
            base.with_extension(js_ext),
            base.with_extension("preview.json"),
            components_dir
                .join("tests")
                .join(name)
                .join("default.test.json"),
        )
    } else {
        let dir = components_dir.join(name);
        (
            dir.join(format!("{name}.html")),
            dir.join(format!("{name}.css")),
            dir.join(format!("{name}.{js_ext}")),
            dir.join(format!("{name}.preview.json")),
            dir.join("tests").join("default.test.json"),
        )
    };

    if !dry_run {
        let paths = GeneratedPaths {
            html: &html_path,
            css: &css_path,
            js: &js_path,
            preview: &preview_path,
            test: &test_path,
        };
        write_generated_files(&paths, name, options)?;
    }

    let verb = if dry_run {
        "Would generate"
    } else {
        "Generated"
    };
    out.print(
        &format!(
            "{verb} component `{name}` in `{}`",
            components_dir.display()
        ),
        &GenerateResult {
            ok: true,
            name: name.to_string(),
            components_dir: components_dir.display().to_string(),
            flat,
        },
    );
    Ok(())
}

fn island_without_js(island: bool, no_js: bool) -> bool {
    island && no_js
}

fn ts_without_js(ts: bool, no_js: bool) -> bool {
    ts && no_js
}
