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
fn merge_with_defaults_stays_below_site_data_and_sidecar_and_rejects_reserved() {
    let mut data = BTreeMap::new();
    data.insert("data_only".to_string(), r#""from data""#.to_string());
    let mut defaults = BTreeMap::new();
    defaults.insert("title".to_string(), Value::from("Default"));
    defaults.insert("data_only".to_string(), Value::from("default"));
    defaults.insert("also_default".to_string(), Value::from("kept"));

    let props = merge_with_defaults(
        &value!({ "title" => "Site" }),
        &data,
        &BTreeMap::new(),
        &defaults,
        Some(r#"{"title":"Sidecar"}"#),
        value!({ "path" => "pages/about.tsx" }),
        Path::new("pages/about.tsx"),
    )
    .unwrap();
    assert_eq!(props["title"], Value::from("Sidecar"));
    assert_eq!(props["data_only"], Value::from("from data"));
    assert_eq!(props["also_default"], Value::from("kept"));

    let props = merge_with_defaults(
        &value!({ "title" => "Site" }),
        &data,
        &BTreeMap::new(),
        &defaults,
        None,
        value!({}),
        Path::new("pages/about.tsx"),
    )
    .unwrap();
    assert_eq!(props["title"], Value::from("Default"));
    assert_eq!(props["data_only"], Value::from("from data"));
    assert_eq!(props["site"], value!({ "title" => "Site" }));

    let mut reserved = BTreeMap::new();
    reserved.insert("site".to_string(), Value::Null);
    let err = merge_with_defaults(
        &Value::Map(BTreeMap::new()),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &reserved,
        None,
        value!({}),
        Path::new("pages/about.tsx"),
    )
    .unwrap_err();
    assert!(matches!(err, PropError::ReservedName { .. }));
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

#[test]
fn prop_error_displays_every_variant_and_converts_from_json() {
    let cases = vec![
        (
            PropError::Json(JsonError::UnexpectedEnd),
            "JSON error: unexpected end of JSON input",
        ),
        (
            PropError::NotAnObject {
                path: "a.json".to_string(),
            },
            "`a.json` must be a JSON object",
        ),
        (
            PropError::ReservedName {
                path: "a.json".to_string(),
                name: "site".to_string(),
            },
            "`a.json` uses reserved prop name `site`",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }

    assert_eq!(
        PropError::from(JsonError::UnexpectedEnd),
        PropError::Json(JsonError::UnexpectedEnd)
    );
}

#[test]
fn merge_rejects_non_object_sidecar_and_valid_data_stems() {
    let err = merge(
        &Value::Map(BTreeMap::new()),
        &BTreeMap::new(),
        &BTreeMap::new(),
        Some("[]"),
        Value::Map(BTreeMap::new()),
        Path::new("pages/x.html"),
    )
    .unwrap_err();
    assert!(matches!(err, PropError::NotAnObject { .. }));

    let data = BTreeMap::from([
        ("nav".to_string(), "{}".to_string()),
        ("footer".to_string(), "{}".to_string()),
    ]);
    assert_eq!(
        valid_data_stems(&data),
        BTreeSet::from(["nav".to_string(), "footer".to_string()])
    );
}
