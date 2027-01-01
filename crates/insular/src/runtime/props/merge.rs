use super::*;

/// Merge props for a page.
///
/// Precedence, lowest to highest: `defaults`, `site`, data files, collections,
/// page sidecar, injected `page`.
pub fn merge(
    site: &Value,
    data: &BTreeMap<String, String>,
    collections: &BTreeMap<String, Vec<Value>>,
    sidecar: Option<&str>,
    page: Value,
    page_path: &Path,
) -> Result<BTreeMap<String, Value>, PropError> {
    merge_with_defaults(
        site,
        data,
        collections,
        &BTreeMap::new(),
        sidecar,
        page,
        page_path,
    )
}

/// Merge props for a page with descriptor defaults at the lowest precedence.
pub fn merge_with_defaults(
    site: &Value,
    data: &BTreeMap<String, String>,
    collections: &BTreeMap<String, Vec<Value>>,
    defaults: &BTreeMap<String, Value>,
    sidecar: Option<&str>,
    page: Value,
    page_path: &Path,
) -> Result<BTreeMap<String, Value>, PropError> {
    let mut props = BTreeMap::new();

    for (key, value) in defaults {
        if RESERVED_PROPS.contains(&key.as_str()) {
            return Err(PropError::ReservedName {
                path: format!("defaults `{}`", page_path.display()),
                name: key.clone(),
            });
        }
        props.insert(key.clone(), value.clone());
    }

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
        merge_sidecar(source, page_path, &mut props)?;
    }

    props.insert("page".to_string(), page);

    Ok(props)
}

fn merge_sidecar(
    source: &str,
    page_path: &Path,
    props: &mut BTreeMap<String, Value>,
) -> Result<(), PropError> {
    let value = insular_core::json::decode(source)?;
    let path = page_path.to_string_lossy().into_owned();
    let map = validate_object(value, &path, "sidecar")?;

    for (key, value) in map {
        if key == "layout" {
            continue;
        }
        props.insert(key, value);
    }

    Ok(())
}

fn validate_object(
    value: Value,
    path: &str,
    kind: &str,
) -> Result<BTreeMap<String, Value>, PropError> {
    let Value::Map(map) = value else {
        return Err(PropError::NotAnObject {
            path: format!("{kind} `{path}`"),
        });
    };

    for name in RESERVED_PROPS {
        if map.contains_key(*name) {
            return Err(PropError::ReservedName {
                path: format!("{kind} `{path}`"),
                name: name.to_string(),
            });
        }
    }

    Ok(map)
}
