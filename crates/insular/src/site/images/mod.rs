//! Image processing pipeline for `assets/images/`.
//!
//! Source images are resized to the configured widths and encoded in the default
//! fallback format plus any opt-in modern formats (`webp`, `avif`). Each output
//! file is content-hashed and registered in the asset manifest so that
//! `asset('images/hero.jpg', 800, 'webp')` resolves to the correct URL.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::{DynamicImage, ImageFormat, ImageReader};
use ravif::RGBA8;

use crate::site::assets::{content_hash, hashed_path, posix_path};
use crate::site::config::ImageConfig;

mod encode;
mod process;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
mod urls;

pub use self::process::process_images;

/// A single processed image variant ready to be written to the output directory.
#[derive(Debug, Clone)]
pub struct ImageVariant {
    /// Logical URL before hashing, e.g. `/static/images/hero.800.webp`.
    pub logical_url: String,

    /// Content-hashed URL, e.g. `/static/images/hero.800.a1b2c3d4.webp`.
    pub hashed_url: String,

    /// Output path relative to the site `dist` directory.
    pub output_path: PathBuf,

    /// Encoded image bytes.
    pub bytes: Vec<u8>,
}

const SUPPORTED_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "tiff", "tif", "avif",
];

const ALPHA_EXTENSIONS: &[&str] = &["png", "gif", "webp", "bmp", "tiff", "tif", "avif"];
