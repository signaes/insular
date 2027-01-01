//! Props assembly for page and markdown content rendering.

use std::collections::BTreeMap;
use std::path::Path;

use insular_core::{Diagnostic, Props, Value};

use super::{ViewEngine, ViewEngineError};

impl ViewEngine {
    pub(super) fn content_props(
        &self,
        content_path: &Path,
        parsed: &crate::runtime::markdown::ParsedMarkdown,
        caller_props: &Props,
    ) -> Result<(Props, Option<Option<String>>), ViewEngineError> {
        reject_reserved_props(content_path, caller_props)?;

        let url = crate::runtime::paths::url_for_page(content_path, self.config.url_style);
        let mut page_map = BTreeMap::new();
        page_map.insert(
            "path".to_string(),
            Value::from(crate::runtime::paths::posix_path(content_path)),
        );
        page_map.insert("url".to_string(), Value::from(url));
        page_map.insert("content".to_string(), Value::from(parsed.body_html.clone()));
        page_map.insert(
            "markdown".to_string(),
            Value::from(parsed.body_markdown.clone()),
        );
        let page = Value::Map(page_map);

        let mut merged_frontmatter = parsed.frontmatter.clone();
        let sidecar_source = self
            .content
            .get(content_path)
            .and_then(|e| e.sidecar.as_deref());

        if let Some(source) = sidecar_source {
            let sidecar = insular_core::json::decode(source).map_err(|err| {
                ViewEngineError::Diagnostics(vec![Diagnostic::new(
                    content_path,
                    1,
                    1,
                    format!("content sidecar JSON error: {err}"),
                )])
            })?;
            let Value::Map(map) = sidecar else {
                return Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
                    content_path,
                    1,
                    1,
                    "content sidecar must be a JSON object",
                )]));
            };

            for (key, value) in map {
                merged_frontmatter.insert(key, value);
            }
        }

        let layout = merged_frontmatter
            .remove("layout")
            .map(|value| match value {
                Value::Null => None,
                Value::Str(name) => Some(name.into_owned()),
                _ => None,
            });

        let sidecar_source = if merged_frontmatter.is_empty() {
            None
        } else {
            Some(insular_core::json::encode(&Value::Map(merged_frontmatter)))
        };

        let mut props = crate::runtime::props::merge(
            &self.config.site,
            &self.data,
            &self.collections,
            sidecar_source.as_deref(),
            page.clone(),
            content_path,
        )
        .map_err(|err| {
            ViewEngineError::Diagnostics(vec![Diagnostic::new(content_path, 1, 1, err.to_string())])
        })?;

        for (key, value) in caller_props {
            props.insert(key.clone(), value.clone());
        }

        props.insert("page".to_string(), page);
        Ok((props, layout))
    }

    pub(super) fn page_props(
        &self,
        page_path: &Path,
        caller_props: &Props,
        defaults: &BTreeMap<String, Value>,
    ) -> Result<Props, ViewEngineError> {
        reject_reserved_props(page_path, caller_props)?;

        let url = crate::runtime::paths::url_for_page(page_path, self.config.url_style);
        let mut page_map = BTreeMap::new();
        page_map.insert(
            "path".to_string(),
            Value::from(crate::runtime::paths::posix_path(page_path)),
        );
        page_map.insert("url".to_string(), Value::from(url));
        let page = Value::Map(page_map);

        let sidecar_source = self.pages.get(page_path).and_then(|e| e.sidecar.as_deref());

        let mut props = crate::runtime::props::merge_with_defaults(
            &self.config.site,
            &self.data,
            &self.collections,
            defaults,
            sidecar_source,
            page.clone(),
            page_path,
        )
        .map_err(|err| {
            ViewEngineError::Diagnostics(vec![Diagnostic::new(page_path, 1, 1, err.to_string())])
        })?;

        for (key, value) in caller_props {
            props.insert(key.clone(), value.clone());
        }

        // Re-insert page so injected metadata wins over caller props.
        props.insert("page".to_string(), page);
        Ok(props)
    }
}

fn reject_reserved_props(path: &Path, caller_props: &Props) -> Result<(), ViewEngineError> {
    for name in &["site", "page", "collections"] {
        if caller_props.contains_key(*name) {
            return Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
                path,
                1,
                1,
                format!("reserved prop name `{name}` cannot be supplied by caller"),
            )]));
        }
    }

    Ok(())
}
