use super::component_scan::add_component_assets;
use super::functions::normalize_path_arg;
use super::hash::{content_hash, hashed_path, posix_path};
use super::helpers::asset_logical_url;
use super::*;

/// Separator characters used to split a text blob into tokens when rewriting
/// asset references.
const TOKEN_SEPARATORS: &[char] = &[
    ' ', '\t', '\n', '\r', '"', '\'', '(', ')', '<', '>', '=', ';', ',', '{', '}', '[', ']', ':',
    '\\', '|', '&', '?', '#', '!', '*', '+', '~', '@', '`',
];

/// A manifest mapping logical asset URLs to hashed output URLs.
#[derive(Debug, Clone)]
pub struct AssetManifest {
    pub(super) urls: BTreeMap<String, String>,
    pub(super) compiled: BTreeMap<String, String>,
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
            add_component_assets(root, components_root, &mut manifest)?;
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
            if !TOKEN_SEPARATORS.contains(&ch) {
                token.push(ch);
                continue;
            }

            if !token.is_empty() {
                out.push_str(self.urls.get(&token).map_or(&token, |s| s.as_str()));
                token.clear();
            }
            out.push(ch);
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
