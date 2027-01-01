use super::*;
use insular_core::JsonError;

#[test]
fn test_runner_error_displays_every_variant() {
    let path = PathBuf::from("tests/a.test.json");
    let cases = vec![
        (
            TestRunnerError::ReadFixture {
                path: path.clone(),
                source: std::io::Error::new(std::io::ErrorKind::NotFound, "missing"),
            },
            "cannot read tests/a.test.json: missing",
        ),
        (
            TestRunnerError::InvalidJson {
                path: path.clone(),
                source: JsonError::UnexpectedEnd,
            },
            "invalid JSON in tests/a.test.json: unexpected end of JSON input",
        ),
        (
            TestRunnerError::FixtureNotObject { path: path.clone() },
            "fixture tests/a.test.json must be a JSON object",
        ),
        (
            TestRunnerError::PropsNotObject { path: path.clone() },
            "'props' in tests/a.test.json must be an object",
        ),
        (
            TestRunnerError::SlotsNotObject { path: path.clone() },
            "'slots' in tests/a.test.json must be an object",
        ),
        (
            TestRunnerError::JsNotBoolean { path: path.clone() },
            "'js' in tests/a.test.json must be a boolean",
        ),
        (
            TestRunnerError::SlotNotString { path: path.clone() },
            "slot value in tests/a.test.json must be a string",
        ),
        (
            TestRunnerError::InvalidSlotHtml {
                path: path.clone(),
                message: "bad html".to_string(),
            },
            "cannot parse slot in tests/a.test.json: bad html",
        ),
        (
            TestRunnerError::TemplateParse {
                path: path.clone(),
                messages: "line 1".to_string(),
            },
            "cannot parse tests/a.test.json: line 1",
        ),
        (
            TestRunnerError::PropValidation {
                findings: vec!["tests/a.test.json: unknown prop `x`".to_string()],
            },
            "prop validation failed: tests/a.test.json: unknown prop `x`",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn test_runner_error_source_reports_io_and_json_causes() {
    let io_error = TestRunnerError::ReadFixture {
        path: PathBuf::from("a.json"),
        source: std::io::Error::new(std::io::ErrorKind::NotFound, "missing"),
    };
    assert!(std::error::Error::source(&io_error).is_some());

    let json_error = TestRunnerError::InvalidJson {
        path: PathBuf::from("a.json"),
        source: JsonError::UnexpectedEnd,
    };
    assert!(std::error::Error::source(&json_error).is_some());

    let other = TestRunnerError::FixtureNotObject {
        path: PathBuf::from("a.json"),
    };
    assert!(std::error::Error::source(&other).is_none());

    let prop_error = TestRunnerError::PropValidation {
        findings: vec!["missing".to_string()],
    };
    assert!(std::error::Error::source(&prop_error).is_none());
}
