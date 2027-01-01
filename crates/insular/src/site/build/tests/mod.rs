//! Site build tests.

use super::*;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::site::config::UrlStyle;
use crate::site::salt_assets::{self, SaltUsage};

fn make_temp() -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();

    for _ in 0..1000 {
        let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("insular-build-test-{pid}-{nanos}-{counter}"));
        if std::fs::create_dir(&dir).is_ok() {
            return dir;
        }
    }

    panic!("cannot create a unique temporary directory")
}

fn write_file(dir: &Path, name: &str, content: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut file = std::fs::File::create(&path).unwrap();
    file.write_all(content.as_bytes()).unwrap();
}

fn write_rgb_jpeg(dir: &Path, name: &str, width: u32, height: u32) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();

    let mut img = image::RgbImage::new(width, height);
    for (x, y, pixel) in img.enumerate_pixels_mut() {
        *pixel = image::Rgb([(x % 256) as u8, (y % 256) as u8, 128]);
    }

    let mut buf = Vec::new();
    image::DynamicImage::ImageRgb8(img)
        .write_to(
            &mut std::io::Cursor::new(&mut buf),
            image::ImageFormat::Jpeg,
        )
        .unwrap();
    std::fs::write(&path, &buf).unwrap();
}

fn hashed_asset_url(out: &Path, logical: &str) -> Option<String> {
    let content = std::fs::read_to_string(out.join("assets.json")).ok()?;
    let value = insular_core::json::decode(&content).ok()?;
    match value.get(logical)? {
        insular_core::Value::Str(s) => Some(s.to_string()),
        _ => None,
    }
}

mod part_01;
mod part_02;
mod part_03;
mod part_04;
mod part_05;
mod part_06;
mod part_07;
mod part_08;
mod part_09;
mod part_10;
mod part_11;
mod part_12;
mod part_13;
mod part_14;
mod part_15;
mod part_16;
mod part_17;
mod part_18;
mod part_19;
mod part_20;
mod part_21;
mod part_22;
mod part_23;
mod part_24;
mod part_25;
mod part_26;
mod part_27;
