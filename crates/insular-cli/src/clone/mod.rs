//! The `insular component clone` command.
//!
//! Copies the root development files of a versioned component into the local
//! `components/<name>/` directory as an editable fork. No hash verification is
//! performed and no lock-file entry is written.

mod files;

#[cfg(test)]
mod tests;

use std::path::Path;
use std::process::ExitCode;

use serde::Serialize;

use crate::add::{Source, resolve_manifests};
use crate::error::CliError;
use crate::output::Output;

use files::{write_file, write_if_present};

/// Structured output for `insular component clone`.
#[derive(Serialize)]
struct CloneResult {
    ok: bool,
    name: String,
    version: String,
    target_dir: String,
}

/// Run `insular component clone <url-or-path> [--dir <components-dir>] [--as <name>]`.
pub fn run(
    source: &str,
    components_dir: &Path,
    as_name: Option<&str>,
    dry_run: bool,
    out: Output,
) -> ExitCode {
    if let Err(err) = clone_component(source, components_dir, as_name, dry_run, out) {
        out.error(&err.to_string());
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn fetch_root_sidecar(
    source: &crate::add::ResolvedSource,
    original_name: &str,
) -> Result<Option<Vec<u8>>, CliError> {
    if let Some(bytes) = source.fetch_root_file("types.ts")? {
        return Ok(Some(bytes));
    }

    source.fetch_root_file(&format!("{original_name}.types.ts"))
}

fn clone_component(
    source: &str,
    components_dir: &Path,
    as_name: Option<&str>,
    dry_run: bool,
    out: Output,
) -> Result<(), CliError> {
    let source = Source::parse(source)?;
    let resolved_source = source.resolve()?;
    let resolved = resolve_manifests(&resolved_source)?;
    let original_name = resolved.name;
    let name = as_name.unwrap_or(&original_name).to_string();
    let version = resolved.version;

    if let Some(as_name) = as_name {
        crate::add::validate_as_name(as_name)?;
    }

    let target_dir = components_dir.join(&name);

    if target_dir.exists() {
        return Err(CliError::message(format!(
            "component directory `{}` already exists; remove it before cloning",
            target_dir.display()
        )));
    }

    if !dry_run {
        std::fs::create_dir_all(&target_dir).map_err(|err| CliError::create(&target_dir, err))?;
    }

    let src_html_name = format!("{original_name}.html");
    let src_css_name = format!("{original_name}.css");
    let src_tsx_name = format!("{original_name}.tsx");
    let src_ts_name = format!("{original_name}.ts");
    let src_js_name = format!("{original_name}.js");
    let out_html_name = format!("{name}.html");
    let out_css_name = format!("{name}.css");
    let out_tsx_name = format!("{name}.tsx");
    let out_ts_name = format!("{name}.ts");
    let out_js_name = format!("{name}.js");

    if dry_run {
        let _ = resolved_source.fetch_root_file(&src_html_name)?;
        let _ = resolved_source.fetch_root_file(&src_css_name)?;
        let _ = resolved_source.fetch_root_file(&src_tsx_name)?;
        let _ = resolved_source.fetch_root_file(&src_ts_name)?;
        let _ = resolved_source.fetch_root_file(&src_js_name)?;
        let _ = fetch_root_sidecar(&resolved_source, &original_name)?;
    } else {
        write_if_present(
            &resolved_source,
            &target_dir,
            &src_html_name,
            &out_html_name,
        )?;
        write_if_present(&resolved_source, &target_dir, &src_css_name, &out_css_name)?;
        write_if_present(&resolved_source, &target_dir, &src_tsx_name, &out_tsx_name)?;

        let ts_bytes = resolved_source.fetch_root_file(&src_ts_name)?;
        let js_bytes = resolved_source.fetch_root_file(&src_js_name)?;

        match (ts_bytes, js_bytes) {
            (Some(ts), Some(_)) => {
                match out {
                    Output::Text => {
                        eprintln!(
                            "warning: both `{src_ts_name}` and `{src_js_name}` exist; using `{src_ts_name}`"
                        );
                    }
                    Output::Json => {}
                }
                write_file(&target_dir, &out_ts_name, &ts)?;
            }
            (Some(ts), None) => write_file(&target_dir, &out_ts_name, &ts)?,
            (None, Some(js)) => write_file(&target_dir, &out_js_name, &js)?,
            (None, None) => {}
        }

        if let Some(sidecar) = fetch_root_sidecar(&resolved_source, &original_name)? {
            write_file(&target_dir, "types.ts", &sidecar)?;
        }
    }

    let verb = if dry_run { "Would clone" } else { "Cloned" };
    let target_dir_string = target_dir.display().to_string();
    out.print(
        &format!(
            "{verb} `{name}` version `{version}` into `{}`",
            target_dir.display()
        ),
        &CloneResult {
            ok: true,
            name: name.clone(),
            version: version.clone(),
            target_dir: target_dir_string,
        },
    );

    Ok(())
}
