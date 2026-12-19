//! Project-level CSS checks for the example sites and gallery.

use std::path::{Path, PathBuf};

use crate::error::CliError;

use super::at_rules::{has_media_print_rule, has_page_rule, has_prefers_reduced_motion};
use super::contrast::check_contrast;
use super::dark::check_dark_theme;
use super::files::check_project_file;
use super::report::Report;
use super::source::CleanSource;
use super::tokens::parse_custom_properties_clean;
use super::waivers::{BACKEND_AXUM_WAIVERS, SITE_WAIVERS, Waiver};
use super::walk::{read_text, relative_display};

pub(super) struct Project {
    pub(super) name: &'static str,
    pub(super) prefix: &'static str,
    pub(super) token_file: &'static str,
    pub(super) dark_file: Option<&'static str>,
    pub(super) component_dir: Option<&'static str>,
    pub(super) waivers: &'static [Waiver],
}

pub(super) const PROJECTS: &[Project] = &[
    Project {
        name: "gallery",
        prefix: "examples/gallery/",
        token_file: "examples/gallery/themes/default.css",
        dark_file: Some("examples/gallery/themes/dark.css"),
        component_dir: Some("examples/gallery/components"),
        waivers: &[],
    },
    Project {
        name: "backend-axum",
        prefix: "examples/backend-axum/",
        token_file: "examples/backend-axum/static/style.css",
        dark_file: None,
        component_dir: Some("examples/backend-axum/components"),
        waivers: BACKEND_AXUM_WAIVERS,
    },
    Project {
        name: "site",
        prefix: "examples/site/",
        token_file: "examples/site/static/style.css",
        dark_file: None,
        component_dir: None,
        waivers: SITE_WAIVERS,
    },
];

const TOKEN_FILES: &[&str] = &[
    "examples/gallery/themes/default.css",
    "examples/site/static/style.css",
    "examples/backend-axum/static/style.css",
];

pub(super) fn is_token_definition_file(relative: &str) -> bool {
    TOKEN_FILES.contains(&relative)
}

/// Run all project checks against the collected stylesheets.
pub(super) fn check_projects(
    root: &Path,
    css_files: &[PathBuf],
    report: &mut Report,
) -> Result<(), CliError> {
    for project in PROJECTS {
        check_project(root, project, css_files, report)?;
    }

    Ok(())
}

fn check_project(
    root: &Path,
    project: &Project,
    css_files: &[PathBuf],
    report: &mut Report,
) -> Result<(), CliError> {
    let token_path = root.join(project.token_file);
    let token_source = read_text(&token_path)?;
    let token_clean = CleanSource::new(&token_source);
    let token_properties = parse_custom_properties_clean(&token_clean);
    let token_rel = project.token_file;

    if token_properties.is_empty() {
        report.fail(token_rel, 1, 1, "no custom properties found");
        return Ok(());
    }

    for file in css_files {
        let rel = relative_display(root, file);

        if !rel.starts_with(project.prefix) {
            continue;
        }

        check_project_file(root, project, file, &rel, &token_properties, report)?;
    }

    check_contrast(
        report,
        &format!("{} light", project.name),
        token_rel,
        &token_properties,
        project.waivers,
    );

    if let Some(dark_file) = project.dark_file {
        check_dark_theme(root, project, dark_file, &token_properties, report)?;
    }

    check_token_rules(&token_clean, token_rel, report);
    Ok(())
}

fn check_token_rules(token_clean: &CleanSource, token_rel: &str, report: &mut Report) {
    if !has_prefers_reduced_motion(token_clean.text()) {
        report.fail(token_rel, 1, 1, "missing prefers-reduced-motion guard");
    }

    if !has_page_rule(token_clean.text()) {
        report.fail(token_rel, 1, 1, "missing @page rule");
    }

    if !has_media_print_rule(token_clean.text()) {
        report.fail(token_rel, 1, 1, "missing @media print rule");
    }
}
