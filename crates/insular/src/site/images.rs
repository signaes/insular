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

/// Process every image under `assets/images/` and return the generated variants.
pub fn process_images(
    root: &Path,
    config: &ImageConfig,
) -> Result<Vec<ImageVariant>, crate::SiteError> {
    let images_dir = root.join("assets/images");
    if !images_dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut variants = Vec::new();

    for entry in crate::site::assets::walk_sorted(&images_dir) {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }

        let relative = path.strip_prefix(root).unwrap_or(&path);
        if is_dotfile(relative) {
            continue;
        }

        let Some(ext) = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
        else {
            continue;
        };

        if !SUPPORTED_EXTENSIONS.contains(&ext.as_str()) {
            continue;
        }

        process_image(&path, relative, config, &mut variants)?;
    }

    variants.sort_by(|a, b| a.logical_url.cmp(&b.logical_url));
    Ok(variants)
}

fn process_image(
    path: &Path,
    relative: &Path,
    config: &ImageConfig,
    variants: &mut Vec<ImageVariant>,
) -> Result<(), crate::SiteError> {
    let reader = ImageReader::open(path).map_err(|err| {
        crate::SiteError::Io(format!("cannot open image `{}`: {err}", relative.display()))
    })?;

    let img = reader.decode().map_err(|err| {
        crate::SiteError::Io(format!(
            "cannot decode image `{}`: {err}",
            relative.display()
        ))
    })?;

    let base_relative = relative
        .strip_prefix("assets/images/")
        .unwrap_or(relative)
        .to_path_buf();
    let default_format = default_format_for_path(&base_relative);

    // Original-size variants.
    let original_width = img.width();
    add_variants_for_image(
        &img,
        &base_relative,
        None,
        original_width,
        default_format,
        config,
        variants,
    )?;

    // Resized-width variants.
    for &width in &config.widths {
        if width >= original_width {
            continue;
        }
        add_variants_for_image(
            &img,
            &base_relative,
            Some(width),
            original_width,
            default_format,
            config,
            variants,
        )?;
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn add_variants_for_image(
    img: &DynamicImage,
    base_relative: &Path,
    width: Option<u32>,
    original_width: u32,
    default_format: &str,
    config: &ImageConfig,
    variants: &mut Vec<ImageVariant>,
) -> Result<(), crate::SiteError> {
    let resized = match width {
        Some(w) => {
            let ratio = f64::from(w) / f64::from(original_width);
            let height = (f64::from(img.height()) * ratio).round() as u32;
            img.resize(w, height, image::imageops::FilterType::Lanczos3)
        }
        None => img.clone(),
    };

    let mut formats = vec![default_format.to_string()];
    for format in &config.formats {
        if !formats.contains(format) {
            formats.push(format.clone());
        }
    }

    for format in formats {
        let bytes = match encode(&resized, &format) {
            Ok(bytes) => bytes,
            Err(err) => {
                return Err(crate::SiteError::Io(format!(
                    "cannot encode `{}` as {format}: {err}",
                    base_relative.display()
                )));
            }
        };

        let logical = logical_url_for(base_relative, width, &format);
        let hash = content_hash(&bytes);
        let relative_path = Path::new(logical.trim_start_matches('/'));
        let hashed_relative = hashed_path(relative_path, &hash);
        let hashed_url = format!("/{}", posix_path(&hashed_relative));
        let output_path = PathBuf::from(hashed_url.trim_start_matches('/'));

        variants.push(ImageVariant {
            logical_url: logical,
            hashed_url,
            output_path,
            bytes,
        });
    }

    Ok(())
}

fn encode(img: &DynamicImage, format: &str) -> Result<Vec<u8>, String> {
    match format {
        "jpg" | "jpeg" => encode_jpeg(img),
        "png" => encode_png(img),
        "webp" => encode_webp(img),
        "avif" => encode_avif(img),
        _ => Err(format!("unsupported image format `{format}`")),
    }
}

fn encode_jpeg(img: &DynamicImage) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    let mut cursor = Cursor::new(&mut buf);
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, 85);
    encoder.encode_image(img).map_err(|err| format!("{err}"))?;
    Ok(buf)
}

fn encode_png(img: &DynamicImage) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
        .map_err(|err| format!("{err}"))?;
    Ok(buf)
}

fn encode_webp(img: &DynamicImage) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    img.write_to(&mut Cursor::new(&mut buf), ImageFormat::WebP)
        .map_err(|err| format!("{err}"))?;
    Ok(buf)
}

fn encode_avif(img: &DynamicImage) -> Result<Vec<u8>, String> {
    let rgba = img.to_rgba8();
    let width = rgba.width();
    let height = rgba.height();

    let pixels: Vec<RGBA8> = rgba
        .pixels()
        .map(|p| RGBA8::new(p[0], p[1], p[2], p[3]))
        .collect();

    let img_ref = ravif::Img::new(pixels.as_slice(), width as usize, height as usize);

    let encoded = ravif::Encoder::new()
        .with_quality(80.0)
        .with_speed(4)
        .encode_rgba(img_ref)
        .map_err(|err| format!("{err}"))?;

    Ok(encoded.avif_file)
}

fn logical_url_for(base_relative: &Path, width: Option<u32>, format: &str) -> String {
    let stem = base_relative
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let dir = base_relative
        .parent()
        .and_then(|p| {
            let s = posix_path(p);
            if s.is_empty() { None } else { Some(s) }
        })
        .unwrap_or_default();

    let prefix = if dir.is_empty() {
        "/static/images".to_string()
    } else {
        format!("/static/images/{dir}")
    };

    match width {
        Some(w) => format!("{prefix}/{stem}.{w}.{format}"),
        None => format!("{prefix}/{stem}.{format}"),
    }
}

fn default_format_for_path(path: &Path) -> &str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ALPHA_EXTENSIONS.contains(&ext.as_str()) {
        "png"
    } else {
        "jpg"
    }
}

fn is_dotfile(path: &Path) -> bool {
    path.components().any(|c| {
        c.as_os_str()
            .to_str()
            .map(|s| s.starts_with('.') && s != "." && s != "..")
            .unwrap_or(false)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_rgb_image(width: u32, height: u32) -> DynamicImage {
        let mut img = image::RgbImage::new(width, height);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            *pixel = image::Rgb([(x % 256) as u8, (y % 256) as u8, 128]);
        }
        DynamicImage::ImageRgb8(img)
    }

    #[test]
    fn default_format_is_jpg_for_jpeg_source() {
        assert_eq!(default_format_for_path(Path::new("hero.jpg")), "jpg");
        assert_eq!(default_format_for_path(Path::new("hero.jpeg")), "jpg");
    }

    #[test]
    fn default_format_is_png_for_alpha_source() {
        assert_eq!(default_format_for_path(Path::new("hero.png")), "png");
        assert_eq!(default_format_for_path(Path::new("hero.gif")), "png");
    }

    #[test]
    fn logical_url_includes_width_and_format() {
        assert_eq!(
            logical_url_for(Path::new("hero.jpg"), Some(800), "webp"),
            "/static/images/hero.800.webp"
        );
    }

    #[test]
    fn logical_url_perserves_subdirectories() {
        assert_eq!(
            logical_url_for(Path::new("projects/2026/cover.jpg"), None, "jpg"),
            "/static/images/projects/2026/cover.jpg"
        );
    }

    #[test]
    fn process_images_generates_default_and_optional_formats() {
        let dir = std::env::temp_dir().join(format!("insular-image-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("assets/images")).unwrap();

        let img = make_rgb_image(100, 50);
        let mut buf = Vec::new();
        img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Jpeg)
            .unwrap();
        std::fs::write(dir.join("assets/images/hero.jpg"), &buf).unwrap();

        let config = ImageConfig {
            widths: vec![50],
            formats: vec!["webp".to_string()],
        };

        let variants = process_images(&dir, &config).unwrap();

        let logicals: Vec<_> = variants.iter().map(|v| v.logical_url.clone()).collect();
        assert!(logicals.contains(&"/static/images/hero.jpg".to_string()));
        assert!(logicals.contains(&"/static/images/hero.50.jpg".to_string()));
        assert!(logicals.contains(&"/static/images/hero.50.webp".to_string()));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn process_images_respects_original_width() {
        let dir =
            std::env::temp_dir().join(format!("insular-image-width-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("assets/images")).unwrap();

        let img = make_rgb_image(100, 50);
        let mut buf = Vec::new();
        img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Jpeg)
            .unwrap();
        std::fs::write(dir.join("assets/images/hero.jpg"), &buf).unwrap();

        let config = ImageConfig {
            widths: vec![200],
            formats: Vec::new(),
        };

        let variants = process_images(&dir, &config).unwrap();

        let logicals: Vec<_> = variants.iter().map(|v| v.logical_url.clone()).collect();
        assert!(logicals.contains(&"/static/images/hero.jpg".to_string()));
        assert!(!logicals.contains(&"/static/images/hero.200.jpg".to_string()));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
