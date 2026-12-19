//! Sidecar JSON parsing for layout selection.

use std::collections::BTreeMap;
use std::path::Path;

use insular_core::{Diagnostic, Value};

use crate::site::index::PageEntry;

pub(crate) struct SidecarValue {
    pub(crate) layout: Option<Option<String>>,
    pub(super) object: Value,
}

use super::Site;

impl Site {
    pub(crate) fn parse_sidecar_layout(
        &self,
        page_path: &Path,
        entry: &PageEntry,
    ) -> Result<SidecarValue, Diagnostic> {
        self.parse_sidecar_layout_from_source(page_path, entry.sidecar.as_deref())
    }

    pub(crate) fn parse_sidecar_layout_from_source(
        &self,
        page_path: &Path,
        sidecar: Option<&str>,
    ) -> Result<SidecarValue, Diagnostic> {
        let mut value = SidecarValue {
            layout: None,
            object: Value::Map(BTreeMap::new()),
        };

        let Some(source) = sidecar else {
            return Ok(value);
        };

        let parsed = insular_core::json::decode(source).map_err(|err| {
            Diagnostic::new(page_path, 1, 1, format!("sidecar JSON error: {err}"))
        })?;

        let Value::Map(map) = parsed else {
            return Err(Diagnostic::new(
                page_path,
                1,
                1,
                "sidecar must be a JSON object",
            ));
        };

        if let Some(layout) = map.get("layout") {
            value.layout = match layout {
                Value::Null => Some(None),
                Value::Str(name) => Some(Some(name.to_string())),
                _ => {
                    return Err(Diagnostic::new(
                        page_path,
                        1,
                        1,
                        "sidecar `layout` must be a string or null",
                    ));
                }
            };
        }

        value.object = Value::Map(map);

        Ok(value)
    }
}
