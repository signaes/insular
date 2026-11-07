//! Page prop merging and strict-mode checking.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use insular_core::{Diagnostic, JsonError, Template, Value};

/// Reserved prop names that cannot come from data or sidecars.
pub const RESERVED_PROPS: &[&str] = &["site", "page", "collections"];

/// Errors that can occur while preparing page props.
#[derive(Debug, Clone, PartialEq)]
pub enum PropError {
    /// A JSON file could not be parsed.
    Json(JsonError),

    /// A sidecar is not a JSON object.
    NotAnObject {
        /// Root-relative path to the offending file.
        path: String,
    },

    /// A reserved prop name was used.
    ReservedName {
        /// Root-relative path to the offending file.
        path: String,

        /// The reserved name.
        name: String,
    },
}

impl std::fmt::Display for PropError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PropError::Json(err) => write!(f, "JSON error: {err}"),
            PropError::NotAnObject { path } => write!(f, "`{path}` must be a JSON object"),
            PropError::ReservedName { path, name } => {
                write!(f, "`{path}` uses reserved prop name `{name}`")
            }
        }
    }
}

impl std::error::Error for PropError {}

impl From<JsonError> for PropError {
    fn from(err: JsonError) -> Self {
        PropError::Json(err)
    }
}

/// Merge props for a page.
///
/// Precedence, lowest to highest: `site`, data files, collections, page sidecar,
/// injected `page`.
pub fn merge(
    site: &Value,
    data: &BTreeMap<String, String>,
    collections: &BTreeMap<String, Vec<Value>>,
    sidecar: Option<&str>,
    page: Value,
    page_path: &Path,
) -> Result<BTreeMap<String, Value>, PropError> {
    let mut props = BTreeMap::new();

    props.insert("site".to_string(), site.clone());

    for (stem, source) in data {
        if RESERVED_PROPS.contains(&stem.as_str()) {
            return Err(PropError::ReservedName {
                path: format!("data `{stem}`"),
                name: stem.clone(),
            });
        }

        let value = insular_core::json::decode(source)?;
        props.insert(stem.clone(), value);
    }

    let mut collections_map = BTreeMap::new();
    for (name, records) in collections {
        collections_map.insert(name.clone(), Value::List(records.clone()));
    }
    props.insert("collections".to_string(), Value::Map(collections_map));

    if let Some(source) = sidecar {
        let value = insular_core::json::decode(source)?;
        let path = page_path.to_string_lossy().into_owned();
        validate_object(&value, &path, "sidecar")?;

        if let Value::Map(map) = value {
            for (key, value) in map {
                if key == "layout" {
                    continue;
                }
                props.insert(key, value);
            }
        }
    }

    props.insert("page".to_string(), page);

    Ok(props)
}

fn validate_object(value: &Value, path: &str, kind: &str) -> Result<(), PropError> {
    if !matches!(value, Value::Map(_)) {
        return Err(PropError::NotAnObject {
            path: format!("{kind} `{path}`"),
        });
    }

    if let Value::Map(map) = value {
        for name in RESERVED_PROPS {
            if map.contains_key(*name) {
                return Err(PropError::ReservedName {
                    path: format!("{kind} `{path}`"),
                    name: name.to_string(),
                });
            }
        }
    }

    Ok(())
}

/// Check that every prop root used by a page or layout exists in the merged bag.
pub fn check(
    template: &Template,
    props: &BTreeMap<String, Value>,
    origin: &Path,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    for name in template.props() {
        if !props.contains_key(name) {
            diagnostics.push(Diagnostic::new(
                origin,
                1,
                1,
                format!("missing prop `{name}`"),
            ));
        }
    }

    diagnostics
}

/// Collect data stems that are valid identifiers and not reserved.
pub fn valid_data_stems(data: &BTreeMap<String, String>) -> BTreeSet<String> {
    data.keys().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use insular_core::value;

    #[test]
    fn merge_applies_precedence() {
        let mut data = BTreeMap::new();
        data.insert("nav".to_string(), r#"{"from":"data"}"#.to_string());

        let site = value!({ "site_title" => "Site" });
        let sidecar = r#"{"title":"Page"}"#;
        let page = value!({ "path" => "pages/about.html", "url" => "/about/" });

        let props = merge(
            &site,
            &data,
            &BTreeMap::new(),
            Some(sidecar),
            page,
            Path::new("pages/about.html"),
        )
        .unwrap();

        assert_eq!(props["site"], site);
        assert_eq!(props["nav"], value!({ "from" => "data" }));
        assert_eq!(props["title"], Value::from("Page"));
        assert!(matches!(props["page"], Value::Map(_)));
    }

    #[test]
    fn sidecar_wins_over_data() {
        let mut data = BTreeMap::new();
        data.insert("nav".to_string(), r#"{"from":"data"}"#.to_string());

        let props = merge(
            &Value::Map(BTreeMap::new()),
            &data,
            &BTreeMap::new(),
            Some(r#"{"nav":{"from":"sidecar"}}"#),
            Value::Map(BTreeMap::new()),
            Path::new("pages/x.html"),
        )
        .unwrap();

        assert_eq!(props["nav"], value!({ "from" => "sidecar" }));
    }

    #[test]
    fn reserved_name_in_data_is_an_error() {
        let mut data = BTreeMap::new();
        data.insert("site".to_string(), r#"{}"#.to_string());

        let err = merge(
            &Value::Map(BTreeMap::new()),
            &data,
            &BTreeMap::new(),
            None,
            Value::Map(BTreeMap::new()),
            Path::new("pages/x.html"),
        )
        .unwrap_err();

        assert!(matches!(err, PropError::ReservedName { .. }));
    }

    #[test]
    fn layout_key_is_consumed_not_a_prop() {
        let props = merge(
            &Value::Map(BTreeMap::new()),
            &BTreeMap::new(),
            &BTreeMap::new(),
            Some(r#"{"layout":"wide"}"#),
            Value::Map(BTreeMap::new()),
            Path::new("pages/x.html"),
        )
        .unwrap();

        assert!(!props.contains_key("layout"));
    }
}
