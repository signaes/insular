use super::encode::encode;
use super::urls::{default_format_for_path, is_dotfile, logical_url_for};
use super::*;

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
    let source = SourceImage {
        image: &img,
        base_relative: &base_relative,
        original_width: img.width(),
        default_format,
    };

    // Original-size variants.
    add_variants_for_image(&source, None, config, variants)?;

    // Resized-width variants.
    for &width in &config.widths {
        if width >= source.original_width {
            continue;
        }
        add_variants_for_image(&source, Some(width), config, variants)?;
    }

    Ok(())
}

/// The decoded source image and the metadata shared by every variant.
struct SourceImage<'a> {
    image: &'a DynamicImage,
    base_relative: &'a Path,
    original_width: u32,
    default_format: &'a str,
}

fn add_variants_for_image(
    source: &SourceImage,
    width: Option<u32>,
    config: &ImageConfig,
    variants: &mut Vec<ImageVariant>,
) -> Result<(), crate::SiteError> {
    let resized = match width {
        Some(w) => {
            let ratio = f64::from(w) / f64::from(source.original_width);
            let height = (f64::from(source.image.height()) * ratio).round() as u32;
            source
                .image
                .resize(w, height, image::imageops::FilterType::Lanczos3)
        }
        None => source.image.clone(),
    };

    let mut formats = vec![source.default_format.to_string()];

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
                    source.base_relative.display()
                )));
            }
        };

        let logical = logical_url_for(source.base_relative, width, &format);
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
