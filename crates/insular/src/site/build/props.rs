//! Page and markdown prop preparation.

use std::collections::BTreeMap;
use std::path::Path;

use insular_core::Value;

use super::page::page_url;
use super::sidecar::SidecarValue;
use crate::runtime::paths::posix_path;
use crate::site::index::PageEntry;
use crate::site::props::{self as prop_ops, PropError};

use super::Site;

impl Site {
    pub(crate) fn page_props(
        &self,
        page_path: &Path,
        entry: &PageEntry,
        sidecar_value: &SidecarValue,
        defaults: &BTreeMap<String, Value>,
    ) -> Result<insular_core::Props, PropError> {
        let _ = sidecar_value;
        let url = page_url(page_path, self.config.url_style, &self.config.site);
        let mut page_map = BTreeMap::new();
        page_map.insert("path".to_string(), Value::from(posix_path(page_path)));
        page_map.insert("url".to_string(), Value::from(url));
        let page = Value::Map(page_map);

        let sidecar_source = entry.sidecar.as_deref();
        prop_ops::merge_with_defaults(
            &self.config.site,
            &self.index.data,
            &self.collections,
            defaults,
            sidecar_source,
            page,
            page_path,
        )
    }

    pub(crate) fn markdown_props(
        &self,
        page_path: &Path,
        parsed: &crate::site::markdown::ParsedMarkdown,
        sidecar_value: &SidecarValue,
    ) -> Result<insular_core::Props, PropError> {
        let url = page_url(page_path, self.config.url_style, &self.config.site);
        let mut page_map = BTreeMap::new();
        page_map.insert("path".to_string(), Value::from(posix_path(page_path)));
        page_map.insert("url".to_string(), Value::from(url));
        page_map.insert("content".to_string(), Value::from(parsed.body_html.clone()));
        page_map.insert(
            "markdown".to_string(),
            Value::from(parsed.body_markdown.clone()),
        );
        let page = Value::Map(page_map);

        let mut merged = parsed.frontmatter.clone();

        if let Value::Map(map) = &sidecar_value.object {
            for (key, value) in map {
                merged.insert(key.clone(), value.clone());
            }
        }
        let sidecar_source = insular_core::json::encode(&Value::Map(merged));

        prop_ops::merge(
            &self.config.site,
            &self.index.data,
            &self.collections,
            Some(&sidecar_source),
            page,
            page_path,
        )
    }
}
