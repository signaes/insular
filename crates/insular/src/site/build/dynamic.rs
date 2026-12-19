//! Dynamic route sidecar parsing.

use std::collections::BTreeMap;
use std::path::Path;

use insular_core::{Diagnostic, Value};

use super::dynamic_path::{expected_dynamic_params, validate_dynamic_param_value};

/// A single route parsed from a dynamic route sidecar.
pub(super) struct DynamicRoute {
    /// Parameter values for this route, e.g. `{ "slug": "hello" }`.
    pub(super) params: BTreeMap<String, String>,

    /// Extra props declared for this route.
    pub(super) props: BTreeMap<String, Value>,
}

pub(super) fn parse_dynamic_routes(
    page_path: &Path,
    sidecar_source: &str,
) -> Result<Vec<DynamicRoute>, Diagnostic> {
    let parsed = insular_core::json::decode(sidecar_source).map_err(|err| {
        Diagnostic::new(
            page_path,
            1,
            1,
            format!("dynamic route sidecar must be a JSON array: {err}"),
        )
    })?;

    let Value::List(entries) = parsed else {
        return Err(Diagnostic::new(
            page_path,
            1,
            1,
            "dynamic route sidecar must be a JSON array",
        ));
    };

    let expected = expected_dynamic_params(page_path);
    let mut routes = Vec::with_capacity(entries.len());

    for entry in entries {
        let Value::Map(map) = entry else {
            return Err(Diagnostic::new(
                page_path,
                1,
                1,
                "dynamic route sidecar entries must be objects",
            ));
        };

        let params_value = map.get("params").ok_or_else(|| {
            Diagnostic::new(
                page_path,
                1,
                1,
                "dynamic route sidecar entry is missing `params`",
            )
        })?;

        let Value::Map(params_map) = params_value else {
            return Err(Diagnostic::new(
                page_path,
                1,
                1,
                "dynamic route `params` must be an object",
            ));
        };

        let mut params = BTreeMap::new();

        for (name, value) in params_map {
            let Value::Str(v) = value else {
                return Err(Diagnostic::new(
                    page_path,
                    1,
                    1,
                    format!("dynamic route param `{name}` must be a string"),
                ));
            };
            validate_dynamic_param_value(page_path, name, v.as_ref())?;
            params.insert(name.clone(), v.to_string());
        }

        for name in &expected {
            if !params.contains_key(name) {
                return Err(Diagnostic::new(
                    page_path,
                    1,
                    1,
                    format!("dynamic route entry is missing param `{name}`"),
                ));
            }
        }

        let props = match map.get("props") {
            Some(Value::Map(props_map)) => props_map.clone(),
            Some(_) => {
                return Err(Diagnostic::new(
                    page_path,
                    1,
                    1,
                    "dynamic route `props` must be an object",
                ));
            }
            None => BTreeMap::new(),
        };

        routes.push(DynamicRoute { params, props });
    }

    Ok(routes)
}

pub(super) fn build_synthetic_sidecar(route: &DynamicRoute) -> String {
    let mut map = route.props.clone();

    for (name, value) in &route.params {
        map.insert(name.clone(), Value::from(value.clone()));
    }
    insular_core::json::encode(&Value::Map(map))
}

impl DynamicRoute {
    pub(super) fn canonical_key(&self) -> String {
        self.params
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(",")
    }
}
