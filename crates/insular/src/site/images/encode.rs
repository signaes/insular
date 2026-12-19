use super::*;

/// Error returned when an image variant cannot be encoded.
#[derive(Debug)]
pub(super) enum ImageEncodeError {
    /// The configured format is not supported.
    UnsupportedFormat(String),

    /// The encoder failed.
    Failed(String),
}

impl std::fmt::Display for ImageEncodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedFormat(format) => {
                write!(f, "unsupported image format `{format}`")
            }
            Self::Failed(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for ImageEncodeError {}

pub(super) fn encode(img: &DynamicImage, format: &str) -> Result<Vec<u8>, ImageEncodeError> {
    match format {
        "jpg" | "jpeg" => encode_jpeg(img),
        "png" => encode_png(img),
        "webp" => encode_webp(img),
        "avif" => encode_avif(img),
        _ => Err(ImageEncodeError::UnsupportedFormat(format.to_string())),
    }
}

fn encode_jpeg(img: &DynamicImage) -> Result<Vec<u8>, ImageEncodeError> {
    let mut buf = Vec::new();
    let mut cursor = Cursor::new(&mut buf);
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, 85);
    encoder
        .encode_image(img)
        .map_err(|err| ImageEncodeError::Failed(err.to_string()))?;
    Ok(buf)
}

fn encode_png(img: &DynamicImage) -> Result<Vec<u8>, ImageEncodeError> {
    let mut buf = Vec::new();
    img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
        .map_err(|err| ImageEncodeError::Failed(err.to_string()))?;
    Ok(buf)
}

fn encode_webp(img: &DynamicImage) -> Result<Vec<u8>, ImageEncodeError> {
    let mut buf = Vec::new();
    img.write_to(&mut Cursor::new(&mut buf), ImageFormat::WebP)
        .map_err(|err| ImageEncodeError::Failed(err.to_string()))?;
    Ok(buf)
}

fn encode_avif(img: &DynamicImage) -> Result<Vec<u8>, ImageEncodeError> {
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
        .map_err(|err| ImageEncodeError::Failed(err.to_string()))?;

    Ok(encoded.avif_file)
}
