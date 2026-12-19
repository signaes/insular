//! Theme stylesheet planning and writing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use insular_core::Diagnostic;

use super::output::insert_output_path;
use super::{Site, SiteError};
use crate::site::assets::AssetManifest;

pub(super) struct ThemePlan {
    pub(super) links: String,
    pub(super) files: BTreeMap<PathBuf, PathBuf>,
}

pub(super) fn plan_theme(
    site: &Site,
    out: &Path,
    output_paths: &mut BTreeSet<PathBuf>,
    diagnostics: &mut Vec<Diagnostic>,
) -> ThemePlan {
    let mut theme_links = String::new();
    let mut theme_files_to_copy: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();

    for path in &site.config.theme {
        let relative = match path.strip_prefix(&site.root) {
            Ok(rel) => rel,
            Err(_) => {
                diagnostics.push(Diagnostic::new(
                    path,
                    1,
                    1,
                    format!("theme path `{}` is outside the site root", path.display()),
                ));
                continue;
            }
        };

        if !path.is_file() {
            diagnostics.push(Diagnostic::new(
                relative,
                1,
                1,
                format!("theme file `{}` does not exist", relative.display()),
            ));
            continue;
        }
        let href = format!("/{}", relative.to_string_lossy().replace('\\', "/"));
        theme_links.push_str(&format!("<link rel=\"stylesheet\" href=\"{href}\">\n"));
        let dst = out.join(relative);

        if !insert_output_path(output_paths, &dst) {
            diagnostics.push(Diagnostic::new(
                relative,
                1,
                1,
                format!("output collision at `{}`", dst.display()),
            ));
        } else {
            theme_files_to_copy.insert(dst, path.clone());
        }
    }

    ThemePlan {
        links: theme_links,
        files: theme_files_to_copy,
    }
}

pub(super) fn write_theme_files(
    site: &Site,
    theme: &ThemePlan,
    manifest: &AssetManifest,
) -> Result<(), SiteError> {
    for (dst, src) in &theme.files {
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| SiteError::Io(format!("cannot create directory: {err}")))?;
        }
        let css_relative = site.strip_root(src);
        let content = std::fs::read_to_string(src)
            .map_err(|err| SiteError::Io(format!("cannot read theme file: {err}")))?;
        let content = crate::site::css::rewrite_urls(&content, &css_relative, manifest);
        std::fs::write(dst, content)
            .map_err(|err| SiteError::Io(format!("cannot write theme file: {err}")))?;
    }

    Ok(())
}
