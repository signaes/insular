//! Component-local configuration loaded from `<name>.config.json` siblings.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::{Diagnostic, JsonError, Value};

/// Local configuration for a single component.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComponentConfig {
    /// CSS scoping settings.
    pub css: CssConfig,
}

/// CSS-specific configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CssConfig {
    /// How this component's CSS should be scoped.
    pub scope: CssScope,
}

/// CSS scoping mode.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum CssScope {
    /// No scoping; selectors are emitted unchanged.
    #[default]
    Global,
    /// Prefix every selector with a component-specific scope class.
    Local,
}

impl CssScope {
    /// Parse a scope string from config.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "global" => Some(CssScope::Global),
            "local" => Some(CssScope::Local),
            _ => None,
        }
    }
}

/// JSON value type named in component config diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonType {
    /// JSON `null`.
    Null,
    /// JSON boolean.
    Boolean,
    /// JSON number.
    Number,
    /// JSON string.
    String,
    /// JSON array.
    Array,
    /// JSON object.
    Object,
}

impl JsonType {
    fn of(value: &Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::Bool(_) => Self::Boolean,
            Value::Int(_) | Value::Float(_) => Self::Number,
            Value::Str(_) => Self::String,
            Value::List(_) => Self::Array,
            Value::Map(_) => Self::Object,
        }
    }
}

impl std::fmt::Display for JsonType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            Self::Null => "null",
            Self::Boolean => "boolean",
            Self::Number => "number",
            Self::String => "string",
            Self::Array => "array",
            Self::Object => "object",
        };
        write!(f, "{name}")
    }
}

/// The kind of problem found in a component config file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComponentConfigProblem {
    /// The config file could not be read.
    Read {
        /// Operating-system error message.
        message: String,
    },
    /// The config file was not valid JSON.
    InvalidJson(JsonError),
    /// The top-level JSON value was not an object.
    NotObject,
    /// An unknown key appeared at the dot-separated config path.
    UnknownKey(String),
    /// A config value had the wrong JSON type.
    WrongType {
        /// Dot-separated field path.
        field: String,
        /// JSON type required by the field.
        expected: JsonType,
        /// JSON type found in the config.
        actual: JsonType,
    },
    /// The `css.scope` value was not `local` or `global`.
    UnknownScope(String),
}

impl std::fmt::Display for ComponentConfigProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read { message } => write!(f, "cannot read component config: {message}"),
            Self::InvalidJson(error) => write!(f, "invalid component config JSON: {error}"),
            Self::NotObject => write!(f, "component config must be a JSON object"),
            Self::UnknownKey(key) => write!(f, "unknown component config key `{key}`"),
            Self::WrongType {
                field,
                expected,
                actual,
            } => write!(
                f,
                "component config `{field}` has wrong type: expected {expected}, got {actual}"
            ),
            Self::UnknownScope(value) => {
                write!(
                    f,
                    "unknown css scope `{value}`; expected `local` or `global`"
                )
            }
        }
    }
}

/// One located problem in a component config file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentConfigFinding {
    line: usize,
    column: usize,
    problem: ComponentConfigProblem,
}

impl ComponentConfigFinding {
    /// One-based line number in the config file.
    pub fn line(&self) -> usize {
        self.line
    }

    /// One-based column number in the config file.
    pub fn column(&self) -> usize {
        self.column
    }

    /// Typed problem kind.
    pub fn problem(&self) -> &ComponentConfigProblem {
        &self.problem
    }
}

impl std::fmt::Display for ComponentConfigFinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.column, self.problem)
    }
}

/// A component config file that could not be loaded or validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentConfigError {
    path: PathBuf,
    findings: Vec<ComponentConfigFinding>,
}

impl ComponentConfigError {
    fn new(path: &Path, findings: Vec<ComponentConfigFinding>) -> Self {
        Self {
            path: path.to_path_buf(),
            findings,
        }
    }

    /// Path of the config file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Located findings in stable key order.
    pub fn findings(&self) -> &[ComponentConfigFinding] {
        &self.findings
    }

    /// Convert findings into analyzer diagnostics at the config location.
    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        self.findings
            .iter()
            .map(|finding| {
                Diagnostic::new(
                    &self.path,
                    finding.line,
                    finding.column,
                    finding.problem.to_string(),
                )
            })
            .collect()
    }
}

impl std::fmt::Display for ComponentConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (index, finding) in self.findings.iter().enumerate() {
            if index > 0 {
                writeln!(f)?;
            }
            write!(
                f,
                "{}:{}:{}: {}",
                self.path.display(),
                finding.line,
                finding.column,
                finding.problem
            )?;
        }
        Ok(())
    }
}

impl std::error::Error for ComponentConfigError {}

/// Load the component config next to `html_path` if it exists.
///
/// For `components/button/button.html` the config is expected at
/// `components/button/button.config.json`; for flat components it is
/// `components/button.config.json`. A missing config file is valid and yields
/// the default (global CSS scope); an unreadable or invalid file returns a
/// located [`ComponentConfigError`].
pub fn load(html_path: &Path) -> Result<ComponentConfig, ComponentConfigError> {
    let path = config_path(html_path);
    let source = match std::fs::read_to_string(&path) {
        Ok(source) => source,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(ComponentConfig::default());
        }
        Err(error) => {
            let finding = ComponentConfigFinding {
                line: 1,
                column: 1,
                problem: ComponentConfigProblem::Read {
                    message: error.to_string(),
                },
            };
            return Err(ComponentConfigError::new(&path, vec![finding]));
        }
    };
    parse(&source, &path)
}

fn config_path(html_path: &Path) -> PathBuf {
    let mut path = PathBuf::from(html_path);
    path.set_extension("config.json");
    path
}

fn parse(source: &str, path: &Path) -> Result<ComponentConfig, ComponentConfigError> {
    let value = match crate::json::decode(source) {
        Ok(value) => value,
        Err(error) => {
            let offset = json_error_offset(&error, source.len());
            let finding = located(source, offset, ComponentConfigProblem::InvalidJson(error));
            return Err(ComponentConfigError::new(path, vec![finding]));
        }
    };

    let Value::Map(map) = value else {
        let offset = first_non_whitespace_offset(source);
        let finding = located(source, offset, ComponentConfigProblem::NotObject);
        return Err(ComponentConfigError::new(path, vec![finding]));
    };

    let layout = scan_layout(source);
    let mut findings = Vec::new();
    let mut scope = CssScope::Global;

    for (key, value) in &map {
        if key != "css" {
            let key_offset = layout
                .field(key)
                .map(|field| field.key_offset)
                .unwrap_or(layout.start);
            findings.push(located(
                source,
                key_offset,
                ComponentConfigProblem::UnknownKey(key.clone()),
            ));
            continue;
        }
        check_css(source, value, &layout, &mut findings, &mut scope);
    }

    if !findings.is_empty() {
        return Err(ComponentConfigError::new(path, findings));
    }

    Ok(ComponentConfig {
        css: CssConfig { scope },
    })
}

fn check_css(
    source: &str,
    value: &Value,
    layout: &LocatedObject,
    findings: &mut Vec<ComponentConfigFinding>,
    scope: &mut CssScope,
) {
    let css_field = layout.field("css");
    let css_value_offset = css_field
        .map(|field| field.value_offset)
        .unwrap_or(layout.start);
    let Value::Map(css) = value else {
        findings.push(located(
            source,
            css_value_offset,
            ComponentConfigProblem::WrongType {
                field: "css".to_string(),
                expected: JsonType::Object,
                actual: JsonType::of(value),
            },
        ));
        return;
    };

    let css_layout = css_field.and_then(|field| field.object.as_deref());

    for (key, value) in css {
        if key != "scope" {
            let key_offset = css_layout
                .and_then(|nested| nested.field(key))
                .map(|field| field.key_offset)
                .unwrap_or(css_value_offset);
            findings.push(located(
                source,
                key_offset,
                ComponentConfigProblem::UnknownKey(format!("css.{key}")),
            ));
            continue;
        }
        check_scope(source, value, css_layout, css_value_offset, findings, scope);
    }
}

fn check_scope(
    source: &str,
    value: &Value,
    css_layout: Option<&LocatedObject>,
    fallback_offset: usize,
    findings: &mut Vec<ComponentConfigFinding>,
    scope: &mut CssScope,
) {
    let value_offset = css_layout
        .and_then(|layout| layout.field("scope"))
        .map(|field| field.value_offset)
        .unwrap_or(fallback_offset);
    let Value::Str(text) = value else {
        findings.push(located(
            source,
            value_offset,
            ComponentConfigProblem::WrongType {
                field: "css.scope".to_string(),
                expected: JsonType::String,
                actual: JsonType::of(value),
            },
        ));
        return;
    };

    match CssScope::parse(text) {
        Some(parsed) => *scope = parsed,
        None => findings.push(located(
            source,
            value_offset,
            ComponentConfigProblem::UnknownScope(text.to_string()),
        )),
    }
}

fn located(source: &str, offset: usize, problem: ComponentConfigProblem) -> ComponentConfigFinding {
    let position = mrk_parse_html::SourceMap::new(source).line_column(offset);
    ComponentConfigFinding {
        line: position.line,
        column: position.column,
        problem,
    }
}

fn json_error_offset(error: &JsonError, end: usize) -> usize {
    match error {
        JsonError::UnexpectedEnd => end,
        JsonError::UnexpectedCharacter { position, .. }
        | JsonError::InvalidNumber { position }
        | JsonError::InvalidEscape { position }
        | JsonError::InvalidUtf8 { position } => *position,
    }
}

fn first_non_whitespace_offset(source: &str) -> usize {
    source
        .bytes()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(source.len())
}

#[derive(Debug, Clone)]
struct LocatedObject {
    start: usize,
    fields: BTreeMap<String, LocatedField>,
}

impl LocatedObject {
    fn field(&self, key: &str) -> Option<&LocatedField> {
        self.fields.get(key)
    }
}

#[derive(Debug, Clone)]
struct LocatedField {
    key_offset: usize,
    value_offset: usize,
    object: Option<Box<LocatedObject>>,
}

fn scan_layout(source: &str) -> LocatedObject {
    let mut scanner = JsonScanner::new(source);
    scanner.pos = first_non_whitespace_offset(source);
    scanner.scan_object()
}

struct JsonScanner<'a> {
    source: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonScanner<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            bytes: source.as_bytes(),
            pos: 0,
        }
    }

    fn skip_whitespace(&mut self) {
        while self
            .bytes
            .get(self.pos)
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.pos += 1;
        }
    }

    fn scan_string(&mut self) -> (usize, usize) {
        let start = self.pos;
        self.pos += 1;

        while let Some(byte) = self.bytes.get(self.pos).copied() {
            if byte == b'\\' {
                self.pos += 2;
                continue;
            }
            self.pos += 1;
            if byte == b'"' {
                break;
            }
        }

        (start, self.pos)
    }

    fn scan_object(&mut self) -> LocatedObject {
        let start = self.pos;
        self.pos += 1;
        let mut fields = BTreeMap::new();

        loop {
            self.skip_whitespace();
            if self.bytes.get(self.pos) != Some(&b'"') {
                break;
            }
            let (key_start, key_end) = self.scan_string();
            let key = decode_key(&self.source[key_start..key_end]);
            self.skip_whitespace();
            self.pos += 1;
            self.skip_whitespace();
            let value_offset = self.pos;
            let object = self.scan_nested_object();
            fields.insert(
                key,
                LocatedField {
                    key_offset: key_start,
                    value_offset,
                    object,
                },
            );
            self.skip_whitespace();

            if self.bytes.get(self.pos) == Some(&b',') {
                self.pos += 1;
                continue;
            }
            if self.bytes.get(self.pos) == Some(&b'}') {
                self.pos += 1;
            }
            break;
        }

        LocatedObject { start, fields }
    }

    fn scan_nested_object(&mut self) -> Option<Box<LocatedObject>> {
        if self.bytes.get(self.pos) == Some(&b'{') {
            return Some(Box::new(self.scan_object()));
        }
        self.skip_value();
        None
    }

    fn skip_value(&mut self) {
        self.skip_whitespace();
        let byte = self.bytes.get(self.pos).copied();

        if byte == Some(b'"') {
            self.scan_string();
            return;
        }
        if matches!(byte, Some(b'{') | Some(b'[')) {
            self.skip_compound();
            return;
        }
        self.skip_scalar();
    }

    fn skip_scalar(&mut self) {
        while let Some(byte) = self.bytes.get(self.pos).copied() {
            if byte.is_ascii_whitespace() || matches!(byte, b',' | b'}' | b']') {
                break;
            }
            self.pos += 1;
        }
    }

    fn skip_compound(&mut self) {
        let mut depth = 0usize;

        while let Some(byte) = self.bytes.get(self.pos).copied() {
            match byte {
                b'"' => {
                    self.scan_string();
                }
                b'{' | b'[' => {
                    depth += 1;
                    self.pos += 1;
                }
                b'}' | b']' => {
                    depth -= 1;
                    self.pos += 1;

                    if depth == 0 {
                        break;
                    }
                }
                _ => self.pos += 1,
            }
        }
    }
}

fn decode_key(raw: &str) -> String {
    let decoded = crate::json::decode(raw).ok();
    let key = decoded.as_ref().and_then(Value::as_str).unwrap_or_default();
    key.to_string()
}

/// Compute a stable, URL-safe hash of `input` using FNV-1a.
///
/// The result is returned as lowercase hex. Collisions are extremely
/// unlikely for component paths and the output is short enough to use
/// as a CSS class suffix.
pub fn fnv1a_hex(input: &str) -> String {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    let mut hash = OFFSET_BASIS;

    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(PRIME);
    }
    format!("{hash:016x}")
}

/// Build the scope class for a component from its stable identifier.
pub fn scope_class(input: &str) -> String {
    format!("insular-component-scope-{}", fnv1a_hex(input))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn parse_source(source: &str) -> Result<ComponentConfig, ComponentConfigError> {
        parse(source, Path::new("card.config.json"))
    }

    fn temp_dir() -> PathBuf {
        let n = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "insular-component-config-test-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn valid_configs_parse_scope() {
        let cases = [
            ("{}", CssScope::Global),
            (r#"{"css":{}}"#, CssScope::Global),
            (r#"{"css":{"scope":"global"}}"#, CssScope::Global),
            (r#"{"css":{"scope":"local"}}"#, CssScope::Local),
            (
                "{\n  \"css\": {\n    \"scope\": \"local\"\n  }\n}",
                CssScope::Local,
            ),
        ];

        for (source, expected) in cases {
            let config = parse_source(source).unwrap();
            assert_eq!(config.css.scope, expected, "{source}");
        }
    }

    #[test]
    fn malformed_json_reports_located_invalid_json() {
        let cases = [
            ("{", 1, 2),
            ("{\n  \"css\": \n}", 3, 1),
            (r#"{"css": 999999999999999999999999999999}"#, 1, 9),
            (r#"{"css": "\q"}"#, 1, 11),
            (r#"{"css": "\uD800"}"#, 1, 10),
        ];

        for (source, line, column) in cases {
            let error = parse_source(source).unwrap_err();
            assert_eq!(error.path(), Path::new("card.config.json"), "{source}");
            assert_eq!(error.findings().len(), 1, "{source}");
            let finding = &error.findings()[0];
            assert_eq!(
                (finding.line(), finding.column()),
                (line, column),
                "{source}"
            );
            assert!(matches!(
                finding.problem(),
                ComponentConfigProblem::InvalidJson(_)
            ));
            assert!(
                finding
                    .to_string()
                    .contains("invalid component config JSON")
            );
        }
    }

    #[test]
    fn non_object_json_reports_located_error() {
        for (source, line, column) in [("[]", 1, 1), ("\n  [1]", 2, 3), ("true", 1, 1)] {
            let error = parse_source(source).unwrap_err();
            let finding = &error.findings()[0];
            assert_eq!(
                (finding.line(), finding.column()),
                (line, column),
                "{source}"
            );
            assert_eq!(finding.problem(), &ComponentConfigProblem::NotObject);
            assert_eq!(
                finding.problem().to_string(),
                "component config must be a JSON object"
            );
        }
    }

    #[test]
    fn wrong_types_report_field_expected_and_actual() {
        let cases = [
            (
                r#"{"css":"local"}"#,
                "css",
                JsonType::Object,
                JsonType::String,
                1,
                8,
            ),
            (
                r#"{"css":null}"#,
                "css",
                JsonType::Object,
                JsonType::Null,
                1,
                8,
            ),
            (
                r#"{"css":[]}"#,
                "css",
                JsonType::Object,
                JsonType::Array,
                1,
                8,
            ),
            (
                r#"{"css":1}"#,
                "css",
                JsonType::Object,
                JsonType::Number,
                1,
                8,
            ),
            (
                r#"{"css":true}"#,
                "css",
                JsonType::Object,
                JsonType::Boolean,
                1,
                8,
            ),
            (
                "{\n  \"css\": {\n    \"scope\": 1\n  }\n}",
                "css.scope",
                JsonType::String,
                JsonType::Number,
                3,
                14,
            ),
            (
                r#"{"css":{"scope":null}}"#,
                "css.scope",
                JsonType::String,
                JsonType::Null,
                1,
                17,
            ),
            (
                r#"{"css":{"scope":false}}"#,
                "css.scope",
                JsonType::String,
                JsonType::Boolean,
                1,
                17,
            ),
            (
                r#"{"css":{"scope":[]}}"#,
                "css.scope",
                JsonType::String,
                JsonType::Array,
                1,
                17,
            ),
            (
                r#"{"css":{"scope":{}}}"#,
                "css.scope",
                JsonType::String,
                JsonType::Object,
                1,
                17,
            ),
        ];

        for (source, field, expected, actual, line, column) in cases {
            let error = parse_source(source).unwrap_err();
            let finding = &error.findings()[0];
            assert_eq!(
                (finding.line(), finding.column()),
                (line, column),
                "{source}"
            );
            assert_eq!(
                finding.problem(),
                &ComponentConfigProblem::WrongType {
                    field: field.to_string(),
                    expected,
                    actual,
                },
                "{source}"
            );
            let message = finding.to_string();
            assert!(message.contains(field), "{message}");
            assert!(message.contains(&expected.to_string()), "{message}");
            assert!(message.contains(&actual.to_string()), "{message}");
        }
    }

    #[test]
    fn unknown_scopes_are_errors_naming_the_value() {
        for value in ["outer-space", "", "LOCAL"] {
            let source = format!(r#"{{"css":{{"scope":"{value}"}}}}"#);
            let error = parse_source(&source).unwrap_err();
            let finding = &error.findings()[0];
            assert_eq!(
                finding.problem(),
                &ComponentConfigProblem::UnknownScope(value.to_string()),
                "{source}"
            );
            assert_eq!((finding.line(), finding.column()), (1, 17), "{source}");
            let message = finding.to_string();
            assert!(message.contains(value), "{message}");
            assert!(message.contains("local"), "{message}");
            assert!(message.contains("global"), "{message}");
        }
    }

    #[test]
    fn unknown_keys_are_errors_at_key_locations() {
        let cases = [
            (r#"{"theme":{}}"#, "theme", 1, 2),
            (
                "{\n  \"css\": {\n    \"tokens\": {}\n  }\n}",
                "css.tokens",
                3,
                5,
            ),
            (
                r#"{"css":{"nested":[{"a":1},["b"]],"scope":"local"},"extra":"x"}"#,
                "css.nested",
                1,
                9,
            ),
        ];

        for (source, key, line, column) in cases {
            let error = parse_source(source).unwrap_err();
            let finding = &error.findings()[0];
            assert_eq!(
                finding.problem(),
                &ComponentConfigProblem::UnknownKey(key.to_string()),
                "{source}"
            );
            assert_eq!(
                (finding.line(), finding.column()),
                (line, column),
                "{source}"
            );
            assert!(
                finding
                    .to_string()
                    .contains(&format!("unknown component config key `{key}`"))
            );
        }
    }

    #[test]
    fn multiple_problems_are_collected_in_stable_key_order() {
        let source = "{\n  \"extra\": 1,\n  \"css\": {\n    \"nested\": true,\n    \"scope\": \"outer-space\"\n  },\n  \"zzz\": 2\n}";
        let error = parse_source(source).unwrap_err();
        let problems: Vec<&ComponentConfigProblem> = error
            .findings()
            .iter()
            .map(ComponentConfigFinding::problem)
            .collect();
        assert_eq!(
            problems,
            vec![
                &ComponentConfigProblem::UnknownKey("css.nested".to_string()),
                &ComponentConfigProblem::UnknownScope("outer-space".to_string()),
                &ComponentConfigProblem::UnknownKey("extra".to_string()),
                &ComponentConfigProblem::UnknownKey("zzz".to_string()),
            ]
        );
        assert_eq!(
            error
                .findings()
                .iter()
                .map(|finding| (finding.line(), finding.column()))
                .collect::<Vec<_>>(),
            vec![(4, 5), (5, 14), (2, 3), (7, 3)]
        );

        let display = error.to_string();
        assert!(display.contains("card.config.json:4:5:"));
        assert!(display.contains("card.config.json:7:3:"));
        assert_eq!(display.lines().count(), 4);

        let diagnostics = error.diagnostics();
        assert_eq!(diagnostics.len(), 4);
        assert!(
            diagnostics
                .iter()
                .all(|diagnostic| diagnostic.path == Path::new("card.config.json"))
        );
    }

    #[test]
    fn escaped_keys_are_located_by_their_decoded_name() {
        let error = parse_source(r#"{"\u0065xtra":1}"#).unwrap_err();
        assert_eq!(
            error.findings()[0].problem(),
            &ComponentConfigProblem::UnknownKey("extra".to_string())
        );
        assert_eq!(
            (error.findings()[0].line(), error.findings()[0].column()),
            (1, 2)
        );
    }

    #[test]
    fn load_handles_missing_valid_and_unreadable_configs() {
        let dir = temp_dir();
        let html = dir.join("button.html");

        assert_eq!(load(&html).unwrap(), ComponentConfig::default());

        std::fs::write(
            dir.join("button.config.json"),
            r#"{"css":{"scope":"local"}}"#,
        )
        .unwrap();
        assert_eq!(load(&html).unwrap().css.scope, CssScope::Local);

        std::fs::remove_file(dir.join("button.config.json")).unwrap();
        std::fs::create_dir(dir.join("button.config.json")).unwrap();
        let error = load(&html).unwrap_err();
        assert_eq!(error.path(), dir.join("button.config.json"));
        assert_eq!(error.findings().len(), 1);
        assert_eq!(error.findings()[0].line(), 1);
        assert_eq!(error.findings()[0].column(), 1);
        assert!(matches!(
            error.findings()[0].problem(),
            ComponentConfigProblem::Read { .. }
        ));

        std::fs::remove_dir(dir.join("button.config.json")).unwrap();
        std::fs::write(dir.join("button.config.json"), [0xff, 0xfe]).unwrap();
        let error = load(&html).unwrap_err();
        assert!(matches!(
            error.findings()[0].problem(),
            ComponentConfigProblem::Read { .. }
        ));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scanner_handles_whitespace_escapes_and_compound_unknown_values() {
        let source = " \n{ \"css\" : { \"unused\" : [ { \"x\" : \"a\\\"b\" } , [] ] } , \"other\" : { \"nested\" : [ true , null ] } } \n";
        let error = parse_source(source).unwrap_err();
        let keys: Vec<&ComponentConfigProblem> = error
            .findings()
            .iter()
            .map(ComponentConfigFinding::problem)
            .collect();
        assert_eq!(
            keys,
            vec![
                &ComponentConfigProblem::UnknownKey("css.unused".to_string()),
                &ComponentConfigProblem::UnknownKey("other".to_string()),
            ]
        );
    }

    #[test]
    fn problem_messages_name_the_issue() {
        let cases = [
            (
                ComponentConfigProblem::Read {
                    message: "denied".to_string(),
                },
                "cannot read component config: denied",
            ),
            (
                ComponentConfigProblem::UnknownKey("css.tokens".to_string()),
                "unknown component config key `css.tokens`",
            ),
            (
                ComponentConfigProblem::UnknownScope("x".to_string()),
                "unknown css scope `x`; expected `local` or `global`",
            ),
        ];

        for (problem, expected) in cases {
            assert_eq!(problem.to_string(), expected);
        }

        for (json_type, name) in [
            (JsonType::Null, "null"),
            (JsonType::Boolean, "boolean"),
            (JsonType::Number, "number"),
            (JsonType::String, "string"),
            (JsonType::Array, "array"),
            (JsonType::Object, "object"),
        ] {
            assert_eq!(json_type.to_string(), name);
        }
    }

    #[test]
    fn error_display_propagates_writer_errors() {
        struct FailingWriter;

        impl std::fmt::Write for FailingWriter {
            fn write_str(&mut self, _s: &str) -> std::fmt::Result {
                Err(std::fmt::Error)
            }
        }

        let error = parse_source("{").unwrap_err();
        let mut writer = FailingWriter;
        assert!(std::fmt::write(&mut writer, format_args!("{error}")).is_err());
    }

    #[test]
    fn fnv1a_is_stable() {
        assert_eq!(fnv1a_hex("button"), fnv1a_hex("button"));
        assert_ne!(fnv1a_hex("button"), fnv1a_hex("card"));
    }

    #[test]
    fn load_without_config_returns_default() {
        let config = load(Path::new("does-not-exist/button.html")).unwrap();
        assert_eq!(config, ComponentConfig::default());
    }
}
