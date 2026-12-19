use super::urls::{default_format_for_path, logical_url_for};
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
    let dir = std::env::temp_dir().join(format!("insular-image-width-test-{}", std::process::id()));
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

#[test]
fn encode_supports_all_formats_and_errors() {
    let img = make_rgb_image(4, 4);
    assert!(super::encode::encode(&img, "png").unwrap().len() > 8);
    assert!(super::encode::encode(&img, "webp").unwrap().len() > 8);
    assert!(super::encode::encode(&img, "avif").unwrap().len() > 8);

    let err = super::encode::encode(&img, "gif").unwrap_err();
    assert_eq!(err.to_string(), "unsupported image format `gif`");
    let failed = super::encode::ImageEncodeError::Failed("boom".to_string());
    assert_eq!(failed.to_string(), "boom");
}

fn image_temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("insular-image-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/images")).unwrap();
    dir
}

#[test]
fn process_images_skips_irrelevant_files() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let dir = image_temp_dir("skip");
    std::fs::write(dir.join("assets/images/README"), "x").unwrap();
    std::fs::write(dir.join("assets/images/notes.txt"), "x").unwrap();
    std::fs::write(dir.join("assets/images/.hidden.jpg"), "x").unwrap();
    std::os::unix::fs::symlink("missing", dir.join("assets/images/broken.jpg")).unwrap();
    let weird = dir
        .join("assets/images")
        .join(OsString::from_vec(vec![0xff]));
    let _ = std::fs::write(&weird, "x");

    let variants = process_images(&dir, &ImageConfig::default()).unwrap();
    assert!(variants.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn process_images_reports_open_decode_and_encode_errors() {
    use std::os::unix::fs::PermissionsExt;

    let dir = image_temp_dir("open-error");
    let path = dir.join("assets/images/hero.jpg");
    std::fs::write(&path, "x").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    let err = process_images(&dir, &ImageConfig::default()).unwrap_err();
    assert!(err.to_string().contains("cannot open image"));
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    let dir = image_temp_dir("decode-error");
    std::fs::write(dir.join("assets/images/hero.jpg"), "not an image").unwrap();
    let err = process_images(&dir, &ImageConfig::default()).unwrap_err();
    assert!(err.to_string().contains("cannot decode image"));
    let _ = std::fs::remove_dir_all(&dir);

    let dir = image_temp_dir("encode-error");
    let img = make_rgb_image(4, 4);
    let mut buf = Vec::new();
    img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Jpeg)
        .unwrap();
    std::fs::write(dir.join("assets/images/hero.jpg"), &buf).unwrap();
    let config = ImageConfig {
        widths: Vec::new(),
        formats: vec!["gif".to_string()],
    };
    let err = process_images(&dir, &config).unwrap_err();
    assert!(err.to_string().contains("cannot encode"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn encode_zero_size_images_fail() {
    let img = DynamicImage::ImageRgb8(image::RgbImage::new(0, 0));
    for format in ["jpg", "png", "webp"] {
        let result = super::encode::encode(&img, format);
        assert!(result.is_err(), "{format} unexpectedly succeeded");
    }
}

#[test]
fn encode_avif_reports_ravif_errors() {
    let wide = DynamicImage::ImageRgba8(image::RgbaImage::new(70000, 1));
    let result = super::encode::encode(&wide, "avif");
    assert!(result.is_err(), "expected ravif error");
}
