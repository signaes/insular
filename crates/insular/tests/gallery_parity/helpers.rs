//! Shared helpers for gallery parity tests.

use std::collections::BTreeMap;
use std::path::PathBuf;

use insular::{Slots, Template, Value};

pub fn gallery_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/gallery/components")
}

pub fn component_path(rel: &str) -> PathBuf {
    gallery_dir().join(rel)
}

pub fn preview_path(rel: &str) -> PathBuf {
    let mut path = component_path(rel);
    let file_name = path.file_stem().unwrap().to_string_lossy().to_string();
    path.set_file_name(format!("{file_name}.preview.json"));
    path
}

fn json_to_value(value: serde_json::Value) -> Value {
    match value {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(b),
        serde_json::Value::Number(n) => n
            .as_i64()
            .map(Value::Int)
            .unwrap_or_else(|| Value::Float(n.as_f64().unwrap_or(0.0))),
        serde_json::Value::String(s) => Value::from(s),
        serde_json::Value::Array(items) => {
            Value::from(items.into_iter().map(json_to_value).collect::<Vec<_>>())
        }
        serde_json::Value::Object(map) => {
            let mut out = BTreeMap::new();
            for (k, v) in map {
                out.insert(k, json_to_value(v));
            }
            Value::from(out)
        }
    }
}

pub fn load_preview(rel: &str) -> BTreeMap<String, Value> {
    let path = preview_path(rel);
    if !path.is_file() {
        return BTreeMap::new();
    }
    let content = std::fs::read_to_string(&path).expect("read preview");
    let value: serde_json::Value = serde_json::from_str(&content).expect("parse preview");
    match json_to_value(value) {
        Value::Map(map) => map,
        _ => BTreeMap::new(),
    }
}

pub fn preview_with(
    rel: &str,
    extra: impl IntoIterator<Item = (String, Value)>,
) -> BTreeMap<String, Value> {
    let mut props = load_preview(rel);
    for (k, v) in extra {
        props.insert(k, v);
    }
    props
}

pub fn interpreter_render(rel: &str, props: BTreeMap<String, Value>, slots: &Slots) -> String {
    let template = Template::parse_file(&component_path(rel)).unwrap();
    template.render(&props, slots)
}
