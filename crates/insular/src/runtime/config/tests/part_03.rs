use super::*;

#[test]
fn config_error_displays_every_variant() {
    let cases = vec![
        (
            ConfigError::Io("denied".to_string()),
            "cannot read config: denied",
        ),
        (
            ConfigError::Json(JsonError::UnexpectedEnd),
            "config JSON error: unexpected end of JSON input",
        ),
        (ConfigError::NotAnObject, "config must be a JSON object"),
        (
            ConfigError::UnknownKey("extra".to_string()),
            "unknown config key `extra`",
        ),
        (
            ConfigError::InvalidValue {
                field: "out".to_string(),
                message: "must be relative".to_string(),
            },
            "invalid value for `out`: must be relative",
        ),
        (
            ConfigError::Findings(vec![
                ConfigError::UnknownKey("extra".to_string()),
                ConfigError::InvalidValue {
                    field: "out".to_string(),
                    message: "must be relative".to_string(),
                },
            ]),
            "unknown config key `extra`; invalid value for `out`: must be relative",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn config_error_from_json_error() {
    assert_eq!(
        ConfigError::from(JsonError::UnexpectedEnd),
        ConfigError::Json(JsonError::UnexpectedEnd)
    );
}
