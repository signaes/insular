//! File planning and writing for generated components.

use std::path::Path;

use insular_core::template::validate_tag_name;

use crate::error::CliError;

use super::GenerateOptions;
use super::templates::{
    css_template, html_template, island_js_template, island_ts_template, plain_js_template,
    plain_ts_template, preview_json, test_json,
};

pub(super) fn validate_name(name: &str) -> Result<(), CliError> {
    validate_tag_name(name)
        .map_err(|message| CliError::message(format!("invalid component name `{name}`: {message}")))
}

pub(super) fn ensure_parent(path: &Path) -> Result<(), CliError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| CliError::create(parent, err))?;
    }
    Ok(())
}

fn write_if_missing(path: &Path, content: &str) -> Result<(), CliError> {
    if path.exists() {
        return Err(CliError::message(format!(
            "file already exists: {}",
            path.display()
        )));
    }
    std::fs::write(path, content).map_err(|err| CliError::write(path, err))
}

pub(super) struct GeneratedPaths<'a> {
    pub(super) html: &'a Path,
    pub(super) css: &'a Path,
    pub(super) js: &'a Path,
    pub(super) preview: &'a Path,
    pub(super) test: &'a Path,
}

pub(super) fn write_generated_files(
    paths: &GeneratedPaths<'_>,
    name: &str,
    options: GenerateOptions,
) -> Result<(), CliError> {
    ensure_parent(paths.html)?;
    ensure_parent(paths.test)?;

    write_if_missing(paths.html, &html_template(name))?;
    write_if_missing(paths.preview, &preview_json(name))?;
    write_if_missing(paths.test, &test_json())?;

    if !options.no_css {
        write_if_missing(paths.css, &css_template(name))?;
    }

    if options.island {
        let template = match options.ts {
            true => island_ts_template(),
            false => island_js_template(),
        };
        write_if_missing(paths.js, &template)?;
    } else if !options.no_js {
        let template = match options.ts {
            true => plain_ts_template(name),
            false => plain_js_template(name),
        };
        write_if_missing(paths.js, &template)?;
    }

    Ok(())
}
