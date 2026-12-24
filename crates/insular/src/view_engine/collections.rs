//! Collection loading and sorting for `ViewEngine`.

use std::collections::BTreeMap;
use std::path::Path;

use insular_core::{Diagnostic, Value};

use super::ViewEngineError;

pub(super) fn parse_collections(
    _root: &Path,
    index: &crate::runtime::index::SiteIndex,
    url_style: crate::runtime::config::UrlStyle,
    _site: &Value,
) -> Result<BTreeMap<String, Vec<Value>>, ViewEngineError> {
    let mut collections: BTreeMap<String, Vec<Value>> = BTreeMap::new();

    for (name, records) in &index.collections {
        let mut parsed = Vec::with_capacity(records.len());

        for (path, source) in records {
            let value = insular_core::json::decode(source).map_err(|err| {
                ViewEngineError::Diagnostics(vec![Diagnostic::new(
                    path,
                    1,
                    1,
                    format!("collection record JSON error: {err}"),
                )])
            })?;

            if !matches!(value, Value::Map(_)) {
                return Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
                    path,
                    1,
                    1,
                    "collection record must be a JSON object",
                )]));
            }

            parsed.push(value);
        }
        collections.insert(name.clone(), parsed);
    }

    for (relative, entry) in &index.content {
        let Some(collection_name) = relative
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
        else {
            continue;
        };

        let md_source = std::fs::read_to_string(&entry.md_path).map_err(|err| {
            ViewEngineError::Diagnostics(vec![Diagnostic::new(
                relative,
                1,
                1,
                format!("cannot read markdown content page: {err}"),
            )])
        })?;

        let parsed = crate::runtime::markdown::parse(&md_source, relative).map_err(|err| {
            ViewEngineError::Diagnostics(vec![Diagnostic::new(
                relative,
                err.line,
                err.column,
                err.message,
            )])
        })?;

        let mut record = parsed.frontmatter;
        record.insert(
            "url".to_string(),
            Value::from(crate::runtime::paths::url_for_page(relative, url_style)),
        );
        record.insert(
            "path".to_string(),
            Value::from(crate::runtime::paths::posix_path(relative)),
        );
        record.insert("content".to_string(), Value::from(parsed.body_html));

        collections
            .entry(collection_name.to_string())
            .or_default()
            .push(Value::Map(record));
    }

    for records in collections.values_mut() {
        records.sort_by(|a, b| record_path(a).cmp(record_path(b)));
    }

    Ok(collections)
}

fn record_path(record: &Value) -> &str {
    record.get("path").and_then(Value::as_str).unwrap_or("")
}
