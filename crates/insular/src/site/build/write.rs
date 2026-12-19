//! Writing planned build outputs to the output directory.

use std::path::{Path, PathBuf};

use super::component_outputs::ComponentAssetsPlan;
use super::islands::IslandAsset;
use super::salt_bundles::{SaltBundles, write_salt_bundles as write_salt};
use super::theme::{ThemePlan, write_theme_files};
use super::tokens::{TokensPlan, write_tokens};
use super::{Site, SiteError};
use crate::site::assets::AssetManifest;

pub(super) fn prepare_output_dir(out: &Path, clean: bool) -> Result<(), SiteError> {
    if should_clean_output(clean, out) {
        std::fs::remove_dir_all(out)
            .map_err(|err| SiteError::Io(format!("cannot clean out: {err}")))?;
    }

    std::fs::create_dir_all(out)
        .map_err(|err| SiteError::Io(format!("cannot create out: {err}")))?;

    Ok(())
}

fn should_clean_output(clean: bool, out: &Path) -> bool {
    clean && out.exists()
}

pub(super) fn write_theme_and_tokens(
    site: &Site,
    theme: &ThemePlan,
    tokens: &TokensPlan,
    manifest: &AssetManifest,
) -> Result<(), SiteError> {
    write_theme_files(site, theme, manifest)?;
    write_tokens(tokens)
}

pub(super) fn write_component_assets(plan: &ComponentAssetsPlan) -> Result<(), SiteError> {
    super::component_outputs::write_component_assets(plan)
}

pub(super) fn write_salt_bundles(bundles: &SaltBundles) -> Result<(), SiteError> {
    write_salt(bundles)
}

pub(super) fn write_static_files(queue: Vec<(PathBuf, PathBuf)>) -> Result<(), SiteError> {
    for (path, source) in queue {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| SiteError::Io(format!("cannot create directory: {err}")))?;
        }

        std::fs::copy(&source, &path)
            .map_err(|err| SiteError::Io(format!("cannot copy static file: {err}")))?;
    }

    Ok(())
}

pub(super) fn write_images(queue: Vec<(PathBuf, Vec<u8>)>) -> Result<(), SiteError> {
    for (path, bytes) in queue {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| SiteError::Io(format!("cannot create directory: {err}")))?;
        }

        std::fs::write(&path, bytes)
            .map_err(|err| SiteError::Io(format!("cannot write image variant: {err}")))?;
    }

    Ok(())
}

pub(super) fn write_islands(queue: Vec<(PathBuf, IslandAsset)>) -> Result<(), SiteError> {
    for (path, asset) in queue {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| SiteError::Io(format!("cannot create directory: {err}")))?;
        }

        match asset {
            IslandAsset::Content(text) => std::fs::write(&path, text)
                .map_err(|err| SiteError::Io(format!("cannot write island asset: {err}")))?,
            IslandAsset::Bytes(bytes) => std::fs::write(&path, bytes)
                .map_err(|err| SiteError::Io(format!("cannot write island asset: {err}")))?,
        }
    }

    Ok(())
}
