//! Content-hashed static assets and component asset helpers.
//!
//! This module builds a manifest that maps logical asset URLs (e.g.
//! `/img/logo.png`) to hashed output URLs (e.g.
//! `/static/img/logo.a1b2c3d4.png`) and exposes the `static()`, `components()`,
//! and `root()` helpers used by template expressions.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::Value;
use insular_core::expr::ExprFunctions;
use sha2::{Digest, Sha256};

use crate::site::config::UrlStyle;

/// Separator characters used to split a text blob into tokens when rewriting
/// asset references.
const TOKEN_SEPARATORS: &[char] = &[
    ' ', '\t', '\n', '\r', '"', '\'', '(', ')', '<', '>', '=', ';', ',', '{', '}', '[', ']', ':',
    '\\', '|', '&', '?', '#', '!', '*', '+', '~', '@', '`',
];

/// A manifest mapping logical asset URLs to hashed output URLs.
#[derive(Debug, Clone)]
pub struct AssetManifest {
    urls: BTreeMap<String, String>,
    compiled: BTreeMap<String, String>,
}

impl AssetManifest {
    /// Build a manifest from the site's `static/` tree and component assets.
    ///
    /// `static_files` is the root-relative map produced by the site indexer.
    pub fn build(
        root: &Path,
        components_root: &Path,
        static_files: &BTreeMap<PathBuf, PathBuf>,
    ) -> Result<Self, crate::SiteError> {
        let mut manifest = Self {
            urls: BTreeMap::new(),
            compiled: BTreeMap::new(),
        };

        for relative in static_files.keys() {
            let src = root.join(relative);
            let bytes = std::fs::read(&src).map_err(|err| {
                crate::SiteError::Io(format!(
                    "cannot read static file `{}`: {err}",
                    relative.display()
                ))
            })?;
            let hash = content_hash(&bytes);
            let logical = format!("/{}", posix_path(relative));
            let hashed_path = hashed_path(relative, &hash);
            let hashed_url = format!("/{}", posix_path(&hashed_path));
            manifest.urls.insert(logical, hashed_url);
        }

        if components_root.is_dir() {
            for entry in walk_sorted(components_root) {
                let path = entry.path();
                let Some(ext) = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_string())
                else {
                    continue;
                };
                let is_source = ext == "css" || ext == "js" || ext == "ts";
                let is_asset = is_component_asset_extension(&ext);
                if !is_source && !is_asset {
                    continue;
                }
                // If both `.ts` and `.js` exist, the TypeScript sibling wins.
                if ext == "js" && path.with_extension("ts").is_file() {
                    continue;
                }

                let relative = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
                let output_ext: &str = if ext == "ts" { "js" } else { ext.as_str() };
                let logical = component_logical_url(&relative, &ext, output_ext);

                let content: Vec<u8> = if ext == "ts" {
                    let source = std::fs::read_to_string(&path).map_err(|err| {
                        crate::SiteError::Io(format!(
                            "cannot read component TypeScript `{}`: {err}",
                            path.display()
                        ))
                    })?;
                    let compiled =
                        crate::ts_compile::compile_typescript_to_javascript(&source, &path)
                            .map_err(|err| {
                                crate::SiteError::Io(format!(
                                    "cannot compile component TypeScript `{}`: {err}",
                                    path.display()
                                ))
                            })?;
                    manifest.compiled.insert(logical.clone(), compiled.clone());
                    compiled.into_bytes()
                } else {
                    std::fs::read(&path).map_err(|err| {
                        crate::SiteError::Io(format!(
                            "cannot read component asset `{}`: {err}",
                            path.display()
                        ))
                    })?
                };

                let hash = content_hash(&content);
                let hashed_url = insert_hash_into_url(&logical, output_ext, &hash);
                manifest.urls.insert(logical, hashed_url);
            }
        }

        Ok(manifest)
    }

    /// Resolve `static('img/logo.png')` to its hashed URL.
    pub fn static_url(&self, path: &str) -> Option<&str> {
        let logical = format!("/static/{}", normalize_path_arg(path));
        self.urls.get(&logical).map(|s| s.as_str())
    }

    /// Resolve `components('button.css')` to its hashed URL.
    pub fn component_url(&self, path: &str) -> Option<&str> {
        let logical = format!("/components/{}", normalize_path_arg(path));
        self.urls.get(&logical).map(|s| s.as_str())
    }

    /// Resolve `root('/about')` to a site URL.
    pub fn root_url(&self, path: &str, url_style: UrlStyle) -> String {
        let trimmed = path.trim_start_matches('/');
        crate::site::build::url_for_page(Path::new(trimmed), url_style)
    }

    /// Output path on disk for a component asset stem and extension.
    pub fn component_output_path(&self, stem: &str, ext: &str) -> Option<PathBuf> {
        let logical = format!("/components/{stem}.{ext}");
        self.urls
            .get(&logical)
            .map(|url| PathBuf::from(url.trim_start_matches('/')))
    }

    /// Compiled JavaScript for a component logical URL, if any.
    pub fn compiled_js(&self, logical: &str) -> Option<&str> {
        self.compiled.get(logical).map(|s| s.as_str())
    }

    /// Rewrite logical static/component URLs in a text blob to hashed URLs.
    pub fn rewrite_refs(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut token = String::new();

        for ch in text.chars() {
            if TOKEN_SEPARATORS.contains(&ch) {
                if !token.is_empty() {
                    out.push_str(self.urls.get(&token).map_or(&token, |s| s.as_str()));
                    token.clear();
                }
                out.push(ch);
            } else {
                token.push(ch);
            }
        }

        if !token.is_empty() {
            out.push_str(self.urls.get(&token).map_or(&token, |s| s.as_str()));
        }

        out
    }

    /// Write the `assets.json` manifest to the output directory.
    pub fn write_assets_json(&self, out: &Path) -> Result<(), crate::SiteError> {
        let value = Value::Map(
            self.urls
                .iter()
                .map(|(k, v)| (k.clone(), Value::from(v.clone())))
                .collect(),
        );
        let encoded = insular_core::json::encode(&value);
        std::fs::write(out.join("assets.json"), encoded)
            .map_err(|err| crate::SiteError::Io(format!("cannot write assets.json: {err}")))?;
        Ok(())
    }

    /// All logical URLs known by the manifest.
    pub fn logical_urls(&self) -> &BTreeMap<String, String> {
        &self.urls
    }

    #[cfg(test)]
    pub(crate) fn for_test(urls: BTreeMap<String, String>) -> Self {
        Self {
            urls,
            compiled: BTreeMap::new(),
        }
    }

    /// Add processed image variant URLs to the manifest.
    pub fn add_image_variants(&mut self, variants: &[crate::site::images::ImageVariant]) {
        for variant in variants {
            self.urls
                .insert(variant.logical_url.clone(), variant.hashed_url.clone());
        }
    }

    /// Resolve `asset('images/hero.jpg', 800, 'webp')` to its hashed URL.
    pub fn asset_url(&self, path: &str, width: Option<u32>, format: Option<&str>) -> Option<&str> {
        let normalized = normalize_path_arg(path);
        let logical = asset_logical_url(&normalized, width, format)?;
        self.urls.get(&logical).map(|s| s.as_str())
    }
}

/// Function registry supplied to template expressions during rendering.
#[derive(Debug, Clone)]
pub struct AssetFunctions {
    manifest: AssetManifest,
    url_style: UrlStyle,
    missing: RefCell<Vec<String>>,
}

impl AssetFunctions {
    /// Create a new registry backed by a manifest.
    pub fn new(manifest: AssetManifest, url_style: UrlStyle) -> Self {
        Self {
            manifest,
            url_style,
            missing: RefCell::new(Vec::new()),
        }
    }

    /// Clear the list of missing asset references.
    pub fn clear_missing(&self) {
        self.missing.borrow_mut().clear();
    }

    /// Take the list of missing asset references.
    pub fn take_missing(&self) -> Vec<String> {
        self.missing.borrow_mut().drain(..).collect()
    }

    /// Rewrite a URL found inside a markdown link or image.
    ///
    /// Absolute URLs, anchors, and mail/tel links are left unchanged. Insular
    /// helper calls such as `static('img/hero.jpg')` are evaluated. Plain
    /// relative paths are resolved against `static/` and rewritten to their
    /// hashed URLs when the file exists; otherwise the reference is recorded
    /// as missing.
    pub fn rewrite_markdown_url(
        &self,
        url: &str,
        props: &std::collections::BTreeMap<String, Value>,
    ) -> String {
        if Self::is_absolute_url(url) {
            return url.to_string();
        }

        if Self::looks_like_helper(url) {
            if let Some(value) = self.eval_url_expression(url, props) {
                return value;
            }
            self.missing.borrow_mut().push(url.to_string());
            return url.to_string();
        }

        let logical = self.static_logical_for_relative_url(url);
        if let Some(hashed) = self.manifest.urls.get(&logical) {
            return hashed.clone();
        }

        self.missing.borrow_mut().push(logical);
        url.to_string()
    }

    fn is_absolute_url(url: &str) -> bool {
        url.starts_with("http://")
            || url.starts_with("https://")
            || url.starts_with("//")
            || url.starts_with('#')
            || url.starts_with("mailto:")
            || url.starts_with("tel:")
    }

    fn looks_like_helper(url: &str) -> bool {
        url.starts_with("static(") || url.starts_with("components(") || url.starts_with("root(")
    }

    fn eval_url_expression(&self, url: &str, props: &BTreeMap<String, Value>) -> Option<String> {
        let expr = insular_core::expr::parse(url).ok()?;
        let value = insular_core::expr::eval_with_functions(&expr, props, &BTreeMap::new(), self);
        match value {
            Value::Str(s) => Some(s.into_owned()),
            _ => None,
        }
    }

    fn static_logical_for_relative_url(&self, url: &str) -> String {
        let trimmed = url.trim_start_matches("./").replace('\\', "/");
        let rest = if let Some(stripped) = trimmed.strip_prefix("/static/") {
            stripped
        } else if let Some(stripped) = trimmed.strip_prefix("static/") {
            stripped
        } else {
            &trimmed
        };
        format!("/static/{}", normalize_path_arg(rest))
    }
}

impl ExprFunctions for AssetFunctions {
    fn call(&self, name: &str, args: &[Value]) -> Option<Value> {
        match name {
            "static" => {
                let path = single_string_arg(args)?;
                self.manifest
                    .static_url(path)
                    .map(|url| Value::from(url.to_string()))
                    .or_else(|| {
                        self.missing.borrow_mut().push(path.to_string());
                        Some(Value::Null)
                    })
            }
            "components" => {
                let path = single_string_arg(args)?;
                self.manifest
                    .component_url(path)
                    .map(|url| Value::from(url.to_string()))
                    .or_else(|| {
                        self.missing.borrow_mut().push(path.to_string());
                        Some(Value::Null)
                    })
            }
            "root" => {
                let path = single_string_arg(args)?;
                Some(Value::from(self.manifest.root_url(path, self.url_style)))
            }
            "asset" => {
                let path = single_string_arg(args)?;
                let width = args.get(1).and_then(|value| match value {
                    Value::Int(n) if *n > 0 => Some(*n as u32),
                    Value::Float(f) if *f > 0.0 => Some(*f as u32),
                    _ => None,
                });
                let format = args.get(2).and_then(|value| match value {
                    Value::Str(s) => Some(s.as_ref()),
                    _ => None,
                });
                self.manifest
                    .asset_url(path, width, format)
                    .map(|url| Value::from(url.to_string()))
                    .or_else(|| {
                        self.missing.borrow_mut().push(path.to_string());
                        Some(Value::Null)
                    })
            }
            _ => None,
        }
    }
}

fn single_string_arg(args: &[Value]) -> Option<&str> {
    args.first().and_then(|value| match value {
        Value::Str(s) => Some(s.as_ref()),
        _ => None,
    })
}

fn normalize_path_arg(path: &str) -> String {
    path.trim_start_matches('/').replace('\\', "/")
}

fn asset_logical_url(path: &str, width: Option<u32>, format: Option<&str>) -> Option<String> {
    let trimmed = path
        .trim_start_matches('/')
        .strip_prefix("images/")
        .or_else(|| path.strip_prefix("images/"))?;

    let p = Path::new(trimmed);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(trimmed);
    let dir = p
        .parent()
        .and_then(|parent| {
            let s = posix_path(parent);
            if s.is_empty() { None } else { Some(s) }
        })
        .unwrap_or_default();
    let default = default_image_format_for_path(trimmed);
    let ext = format.unwrap_or(default);

    let prefix = if dir.is_empty() {
        "/static/images".to_string()
    } else {
        format!("/static/images/{dir}")
    };

    Some(match width {
        Some(w) => format!("{prefix}/{stem}.{w}.{ext}"),
        None => format!("{prefix}/{stem}.{ext}"),
    })
}

fn default_image_format_for_path(path: &str) -> &str {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "png"
        || ext == "gif"
        || ext == "webp"
        || ext == "avif"
        || ext == "bmp"
        || ext == "tiff"
        || ext == "tif"
    {
        "png"
    } else {
        "jpg"
    }
}

fn is_component_asset_extension(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "svg"
            | "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "avif"
            | "bmp"
            | "ico"
            | "woff"
            | "woff2"
            | "ttf"
            | "otf"
            | "eot"
    )
}

fn component_logical_url(relative: &Path, source_ext: &str, output_ext: &str) -> String {
    let normalized = posix_path(relative);
    let without_prefix = normalized
        .strip_prefix("components/")
        .unwrap_or(&normalized);
    let stem = without_prefix
        .strip_suffix(&format!(".{source_ext}"))
        .unwrap_or(without_prefix);
    format!("/components/{stem}.{output_ext}")
}

pub(crate) fn hashed_path(relative: &Path, hash: &str) -> PathBuf {
    let mut result = PathBuf::new();
    for component in relative.parent().unwrap_or(Path::new("")).components() {
        result.push(component.as_os_str());
    }
    let file_name = relative
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("asset");
    let hashed_name = if let Some(stem) = relative.file_stem().and_then(|s| s.to_str()) {
        if let Some(ext) = relative.extension().and_then(|s| s.to_str()) {
            format!("{stem}.{hash}.{ext}")
        } else {
            format!("{stem}.{hash}")
        }
    } else {
        format!("{file_name}.{hash}")
    };
    result.push(hashed_name);
    result
}

fn insert_hash_into_url(url: &str, ext: &str, hash: &str) -> String {
    let base = url.trim_end_matches(&format!(".{ext}"));
    format!("{base}.{hash}.{ext}")
}

pub(crate) fn content_hash(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    // 16 hex characters give 64 bits of the digest, enough for cache busting
    // while keeping URLs short.
    hex_encode(&digest[..8])
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

pub(crate) fn posix_path(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

pub(crate) fn walk_sorted(dir: &Path) -> Vec<std::fs::DirEntry> {
    let mut entries = Vec::new();
    let mut stack = vec![dir.to_path_buf()];

    while let Some(current) = stack.pop() {
        let mut dir_entries: Vec<_> = std::fs::read_dir(&current)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .collect();
        dir_entries.sort_by_key(|b| std::cmp::Reverse(b.path().clone()));
        for entry in dir_entries {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                entries.push(entry);
            }
        }
    }

    entries.sort_by_key(|a| a.path().clone());
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_are_reproducible() {
        let bytes = b"hello";
        assert_eq!(content_hash(bytes), content_hash(bytes));
    }

    #[test]
    fn rewrite_replaces_logical_urls() {
        let mut urls = BTreeMap::new();
        urls.insert(
            "/img/logo.png".to_string(),
            "/static/img/logo.a1b2c3d4.png".to_string(),
        );
        let manifest = AssetManifest {
            urls,
            compiled: BTreeMap::new(),
        };

        let input = r#"<img src="/img/logo.png">"#;
        assert_eq!(
            manifest.rewrite_refs(input),
            r#"<img src="/static/img/logo.a1b2c3d4.png">"#
        );
    }

    #[test]
    fn asset_url_resolves_original_variant() {
        let mut urls = BTreeMap::new();
        urls.insert(
            "/static/images/hero.jpg".to_string(),
            "/static/images/hero.a1b2c3d4.jpg".to_string(),
        );
        let manifest = AssetManifest {
            urls,
            compiled: BTreeMap::new(),
        };

        assert_eq!(
            manifest.asset_url("images/hero.jpg", None, None),
            Some("/static/images/hero.a1b2c3d4.jpg")
        );
    }

    #[test]
    fn asset_url_resolves_width_and_format_variant() {
        let mut urls = BTreeMap::new();
        urls.insert(
            "/static/images/hero.800.webp".to_string(),
            "/static/images/hero.800.a1b2c3d4.webp".to_string(),
        );
        let manifest = AssetManifest {
            urls,
            compiled: BTreeMap::new(),
        };

        assert_eq!(
            manifest.asset_url("images/hero.jpg", Some(800), Some("webp")),
            Some("/static/images/hero.800.a1b2c3d4.webp")
        );
    }

    #[test]
    fn asset_url_preserves_subdirectories() {
        let mut urls = BTreeMap::new();
        urls.insert(
            "/static/images/projects/2026/cover.800.webp".to_string(),
            "/static/images/projects/2026/cover.800.a1b2c3d4.webp".to_string(),
        );
        let manifest = AssetManifest {
            urls,
            compiled: BTreeMap::new(),
        };

        assert_eq!(
            manifest.asset_url("images/projects/2026/cover.jpg", Some(800), Some("webp")),
            Some("/static/images/projects/2026/cover.800.a1b2c3d4.webp")
        );
    }

    #[test]
    fn asset_url_returns_none_for_missing_variant() {
        let manifest = AssetManifest {
            urls: BTreeMap::new(),
            compiled: BTreeMap::new(),
        };

        assert_eq!(manifest.asset_url("images/hero.jpg", None, None), None);
    }

    #[test]
    fn asset_function_records_missing_asset() {
        let manifest = AssetManifest {
            urls: BTreeMap::new(),
            compiled: BTreeMap::new(),
        };
        let functions = AssetFunctions::new(manifest, UrlStyle::Pretty);

        let result = functions.call("asset", &[Value::from("images/missing.jpg")]);
        assert_eq!(result, Some(Value::Null));
        assert_eq!(functions.take_missing(), vec!["images/missing.jpg"]);
    }

    #[test]
    fn rewrite_does_not_partial_match_hashed_url() {
        let mut urls = BTreeMap::new();
        urls.insert(
            "/img/logo.png".to_string(),
            "/static/img/logo.a1b2c3d4.png".to_string(),
        );
        let manifest = AssetManifest {
            urls,
            compiled: BTreeMap::new(),
        };

        let input = r#"<img src="/static/img/logo.a1b2c3d4.png">"#;
        assert_eq!(manifest.rewrite_refs(input), input);
    }
}
