//! Static TSX component descriptor extraction for build discovery.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, Declaration, Expression, ObjectExpression, ObjectPropertyKind, Program, PropertyKey,
    Statement, TSSignature, TSType,
};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};

use super::TsxError;
use super::template::source_position;

/// JSON-compatible value with deterministic numbers preserved as source text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TsxValue {
    /// JSON null.
    Null,
    /// JSON boolean.
    Boolean(bool),
    /// JSON number preserved as source text.
    Number(String),
    /// JSON string.
    String(String),
    /// JSON array.
    Array(Vec<TsxValue>),
    /// JSON object with sorted keys.
    Object(BTreeMap<String, TsxValue>),
}

impl TsxValue {
    /// Convert this literal value into a template [`insular_core::Value`].
    pub fn to_template_value(&self) -> insular_core::Value {
        use insular_core::Value;

        match self {
            TsxValue::Null => Value::Null,
            TsxValue::Boolean(value) => Value::Bool(*value),
            TsxValue::Number(text) => match text.parse::<i64>() {
                Ok(value) => Value::Int(value),
                Err(_) => match text.parse::<f64>() {
                    Ok(value) => Value::Float(value),
                    Err(_) => Value::from(text.clone()),
                },
            },
            TsxValue::String(value) => Value::from(value.clone()),
            TsxValue::Array(items) => {
                Value::List(items.iter().map(TsxValue::to_template_value).collect())
            }
            TsxValue::Object(map) => Value::Map(
                map.iter()
                    .map(|(key, value)| (key.clone(), value.to_template_value()))
                    .collect(),
            ),
        }
    }
}

/// One declared prop from the component `Props` type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropSpec {
    /// Prop name.
    pub name: String,
    /// Whether the prop is optional.
    pub optional: bool,
    /// Source text of the declared type.
    pub type_text: String,
}

/// Component state declaration: initial value and matrix variants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateSpec {
    /// Initial state value.
    pub initial: TsxValue,
    /// Representative state variants for the matrix.
    pub variants: Vec<TsxValue>,
}

/// One statically declared delegated event binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsxEventSpec {
    /// DOM event name.
    pub event: String,
    /// Transition action to dispatch.
    pub action: String,
    /// Optional CSS selector the event must originate from.
    pub selector: Option<String>,
}

/// Static metadata extracted from a TSX component module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsxComponentManifest {
    /// Component name from `defineComponent`.
    pub name: String,
    /// Export binding of the component descriptor.
    pub export: String,
    /// Declared props from `Props`.
    pub props: Vec<PropSpec>,
    /// Declared state spec, when present.
    pub state: Option<StateSpec>,
    /// Sorted transition names.
    pub transitions: Vec<String>,
    /// Declared lifecycle hooks in canonical order (`mount`, `updated`,
    /// `unmount`).
    pub lifecycle: Vec<String>,
    /// Sorted delegated event declarations.
    pub events: Vec<TsxEventSpec>,
}

/// A discovered TSX component file and its manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredComponent {
    /// Path to the `.tsx` file.
    pub source: PathBuf,
    /// Source text read during discovery.
    pub source_text: String,
    /// Extracted component manifest.
    pub manifest: TsxComponentManifest,
}

/// Extract the component manifest from TSX source without executing it.
pub fn extract_manifest(source: &str, path: &Path) -> Result<TsxComponentManifest, TsxError> {
    extract_manifest_for(source, path, "defineComponent")
}

/// Extract a manifest from TSX source using a specific descriptor call name.
pub(super) fn extract_manifest_for(
    source: &str,
    path: &Path,
    descriptor: &str,
) -> Result<TsxComponentManifest, TsxError> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    if !parsed.errors.is_empty() {
        let message = parsed
            .errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ");
        return Err(TsxError::Parse(message));
    }
    let props = extract_props(source, &parsed.program, path)?;
    let (export, options) = find_descriptor_for(&parsed.program, descriptor)?;
    let name = string_property(options, "name").ok_or_else(|| {
        TsxError::Manifest(format!(
            "{}: {descriptor} requires a static name",
            path.display()
        ))
    })?;
    validate_component_name(&name, path)?;
    let state =
        super::eval::evaluate_state_spec_in_program_for(&parsed.program, source, path, descriptor)?;
    let transitions = transitions_property(options, &parsed.program)?;
    let lifecycle = lifecycle_property(options, &parsed.program, path)?;
    let events = events_property(options, &parsed.program, path, source)?;
    Ok(TsxComponentManifest {
        name,
        export,
        props,
        state,
        transitions,
        lifecycle,
        events,
    })
}

pub(super) fn validate_component_name(name: &str, path: &Path) -> Result<(), TsxError> {
    let valid = !name.is_empty()
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
        });
    if valid {
        Ok(())
    } else {
        Err(TsxError::Manifest(format!(
            "{}: component name `{name}` must use lowercase letters, digits and hyphens",
            path.display()
        )))
    }
}

/// Discover `.tsx` components in a directory recursively, sorted by path.
pub fn discover_tsx_components(dir: &Path) -> Result<Vec<DiscoveredComponent>, TsxError> {
    let mut paths = Vec::new();
    collect_tsx_paths(dir, &mut paths)?;
    paths.sort();
    let mut components = Vec::new();
    for path in paths {
        let source_text = match std::fs::read_to_string(&path) {
            Ok(source) => source,
            Err(error) => {
                return Err(TsxError::Io(format!("{}: {error}", path.display())));
            }
        };
        let manifest = extract_manifest(&source_text, &path)?;
        components.push(DiscoveredComponent {
            source: path,
            source_text,
            manifest,
        });
    }
    Ok(components)
}

pub(super) fn collect_tsx_paths(dir: &Path, paths: &mut Vec<PathBuf>) -> Result<(), TsxError> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            return Err(TsxError::Io(format!("{}: {error}", dir.display())));
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_tsx_paths(&path, paths)?;
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("tsx") {
            paths.push(path);
        }
    }
    Ok(())
}

/// Render a manifest as deterministic JSON text.
pub fn manifest_json(manifest: &TsxComponentManifest) -> String {
    let mut output = String::from("{\"name\":");
    write_json_string(&mut output, &manifest.name);
    output.push_str(",\"export\":");
    write_json_string(&mut output, &manifest.export);
    output.push_str(",\"props\":[");
    for (index, prop) in manifest.props.iter().enumerate() {
        if index > 0 {
            output.push(',');
        }
        output.push_str("{\"name\":");
        write_json_string(&mut output, &prop.name);
        let _ = write!(output, ",\"optional\":{}", prop.optional);
        output.push_str(",\"type\":");
        write_json_string(&mut output, &prop.type_text);
        output.push('}');
    }
    output.push_str("],\"state\":");
    match &manifest.state {
        None => output.push_str("null"),
        Some(state) => {
            output.push_str("{\"initial\":");
            write_json_value(&mut output, &state.initial);
            output.push_str(",\"variants\":[");
            for (index, variant) in state.variants.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_json_value(&mut output, variant);
            }
            output.push_str("]}");
        }
    }
    output.push_str(",\"transitions\":[");
    for (index, transition) in manifest.transitions.iter().enumerate() {
        if index > 0 {
            output.push(',');
        }
        write_json_string(&mut output, transition);
    }
    output.push(']');
    if !manifest.lifecycle.is_empty() {
        output.push_str(",\"lifecycle\":[");
        for (index, hook) in manifest.lifecycle.iter().enumerate() {
            if index > 0 {
                output.push(',');
            }
            write_json_string(&mut output, hook);
        }
        output.push(']');
    }
    if !manifest.events.is_empty() {
        output.push_str(",\"events\":[");
        for (index, event) in manifest.events.iter().enumerate() {
            if index > 0 {
                output.push(',');
            }
            output.push_str("{\"event\":");
            write_json_string(&mut output, &event.event);
            output.push_str(",\"action\":");
            write_json_string(&mut output, &event.action);
            if let Some(selector) = &event.selector {
                output.push_str(",\"selector\":");
                write_json_string(&mut output, selector);
            }
            output.push('}');
        }
        output.push(']');
    }
    output.push('}');
    output
}

fn write_json_value(output: &mut String, value: &TsxValue) {
    match value {
        TsxValue::Null => output.push_str("null"),
        TsxValue::Boolean(value) => {
            let _ = write!(output, "{value}");
        }
        TsxValue::Number(value) => output.push_str(value),
        TsxValue::String(value) => write_json_string(output, value),
        TsxValue::Array(items) => {
            output.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_json_value(output, item);
            }
            output.push(']');
        }
        TsxValue::Object(map) => {
            output.push('{');
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_json_string(output, key);
                output.push(':');
                write_json_value(output, item);
            }
            output.push('}');
        }
    }
}

fn write_json_string(output: &mut String, value: &str) {
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            other => output.push(other),
        }
    }
    output.push('"');
}

fn extract_props(
    source: &str,
    program: &Program<'_>,
    path: &Path,
) -> Result<Vec<PropSpec>, TsxError> {
    for statement in &program.body {
        let Statement::ExportNamedDeclaration(export) = statement else {
            continue;
        };
        let Some(Declaration::TSTypeAliasDeclaration(alias)) = &export.declaration else {
            continue;
        };
        if alias.id.name != "Props" {
            continue;
        }
        let TSType::TSTypeLiteral(literal) = &alias.type_annotation else {
            return Err(TsxError::Manifest(format!(
                "{}: Props must be an object type literal",
                path.display()
            )));
        };
        let mut props = Vec::new();
        for member in &literal.members {
            let TSSignature::TSPropertySignature(property) = member else {
                return Err(TsxError::Manifest(format!(
                    "{}: unsupported prop signature",
                    path.display()
                )));
            };
            let Some(name) = property_key(&property.key) else {
                return Err(TsxError::Manifest(format!(
                    "{}: unsupported prop key",
                    path.display()
                )));
            };
            let type_text = property
                .type_annotation
                .as_ref()
                .map(|annotation| {
                    let span = annotation.type_annotation.span();
                    source[span.start as usize..span.end as usize]
                        .trim()
                        .to_string()
                })
                .unwrap_or_else(|| "unknown".to_string());
            props.push(PropSpec {
                name,
                optional: property.optional,
                type_text,
            });
        }
        return Ok(props);
    }
    Ok(Vec::new())
}

pub(super) fn find_descriptor<'a>(
    program: &'a Program<'a>,
) -> Result<(String, &'a ObjectExpression<'a>), TsxError> {
    find_descriptor_for(program, "defineComponent")
}

pub(super) fn find_descriptor_for<'a>(
    program: &'a Program<'a>,
    descriptor: &str,
) -> Result<(String, &'a ObjectExpression<'a>), TsxError> {
    match find_exported_call(program, descriptor, false) {
        Ok(call) => Ok((call.export, call.options)),
        Err(TsxError::Manifest(message)) if message.starts_with("no exported ") => Err(
            TsxError::Manifest(format!("no exported {descriptor} component found")),
        ),
        Err(error) => Err(error),
    }
}

/// An exported define* descriptor call and its options object.
pub(super) struct DescriptorCall<'a> {
    pub(super) export: String,
    pub(super) options: &'a ObjectExpression<'a>,
    pub(super) call_span: u32,
}

/// Find an exported call to helper with an object-literal options argument.
///
/// Named exports (export const X = helper({...})) are always accepted.
/// Default exports (export default helper({...})) are accepted when
/// allow_default is true.
pub(super) fn find_exported_call<'a>(
    program: &'a Program<'a>,
    helper: &str,
    allow_default: bool,
) -> Result<DescriptorCall<'a>, TsxError> {
    for statement in &program.body {
        match statement {
            Statement::ExportNamedDeclaration(export) => {
                let Some(Declaration::VariableDeclaration(declaration)) = &export.declaration
                else {
                    continue;
                };
                for declarator in &declaration.declarations {
                    let oxc_ast::ast::BindingPatternKind::BindingIdentifier(ident) =
                        &declarator.id.kind
                    else {
                        continue;
                    };
                    let Some(initializer) = &declarator.init else {
                        continue;
                    };
                    let Some(call) = descriptor_call(initializer, helper) else {
                        continue;
                    };
                    return descriptor_options(call, helper, ident.name.to_string());
                }
            }
            Statement::ExportDefaultDeclaration(export) if allow_default => {
                let Some(Expression::CallExpression(call)) = export.declaration.as_expression()
                else {
                    continue;
                };
                if !callee_is(call, helper) {
                    continue;
                }
                return descriptor_options(call, helper, "default".to_string());
            }
            _ => {}
        }
    }
    Err(TsxError::Manifest(format!(
        "no exported {helper} descriptor found"
    )))
}

fn descriptor_call<'a>(
    expression: &'a Expression<'a>,
    helper: &str,
) -> Option<&'a oxc_ast::ast::CallExpression<'a>> {
    let Expression::CallExpression(call) = unwrap_expression(expression) else {
        return None;
    };
    callee_is(call, helper).then_some(call)
}

fn callee_is(call: &oxc_ast::ast::CallExpression<'_>, helper: &str) -> bool {
    matches!(&call.callee, Expression::Identifier(callee) if callee.name == helper)
}

fn descriptor_options<'a>(
    call: &'a oxc_ast::ast::CallExpression<'a>,
    helper: &str,
    export: String,
) -> Result<DescriptorCall<'a>, TsxError> {
    let Some(Argument::ObjectExpression(options)) = call.arguments.first() else {
        return Err(TsxError::Manifest(format!(
            "{helper} options must be an object literal"
        )));
    };
    Ok(DescriptorCall {
        export,
        options,
        call_span: call.span.start,
    })
}

fn transitions_property<'a>(
    options: &'a ObjectExpression<'a>,
    program: &'a Program<'a>,
) -> Result<Vec<String>, TsxError> {
    let Some(value) = property_value(options, "transitions") else {
        return Ok(Vec::new());
    };
    let object = match unwrap_expression(value) {
        Expression::ObjectExpression(object) => object,
        Expression::Identifier(identifier) => {
            let Some(initializer) = variable_initializer(program, identifier.name.as_str()) else {
                return Err(TsxError::Manifest(format!(
                    "transitions declaration `{}` not found",
                    identifier.name
                )));
            };
            let Expression::ObjectExpression(object) = unwrap_expression(initializer) else {
                return Err(TsxError::Manifest(format!(
                    "transitions declaration `{}` must be an object literal",
                    identifier.name
                )));
            };
            object
        }
        _ => {
            return Err(TsxError::Manifest(
                "transitions must be an object literal".to_string(),
            ));
        }
    };
    let mut names = Vec::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        if let Some(name) = property_key(&property.key) {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

fn lifecycle_property<'a>(
    options: &'a ObjectExpression<'a>,
    program: &'a Program<'a>,
    path: &Path,
) -> Result<Vec<String>, TsxError> {
    let Some(value) = property_value(options, "lifecycle") else {
        return Ok(Vec::new());
    };
    let object = resolve_object(value, program, "lifecycle", path)?;
    let mut declared = BTreeSet::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return Err(TsxError::Manifest(format!(
                "{}: lifecycle spread properties are not supported",
                path.display()
            )));
        };
        let Some(key) = property_key(&property.key) else {
            return Err(TsxError::Manifest(format!(
                "{}: unsupported lifecycle hook key",
                path.display()
            )));
        };
        if !matches!(key.as_str(), "mount" | "updated" | "unmount") {
            return Err(TsxError::Manifest(format!(
                "{}: unknown lifecycle hook `{key}`",
                path.display()
            )));
        }
        declared.insert(key);
    }
    Ok(["mount", "updated", "unmount"]
        .into_iter()
        .filter(|name| declared.contains(*name))
        .map(str::to_string)
        .collect())
}

fn events_property<'a>(
    options: &'a ObjectExpression<'a>,
    program: &'a Program<'a>,
    path: &Path,
    source: &str,
) -> Result<Vec<TsxEventSpec>, TsxError> {
    let Some(value) = property_value(options, "events") else {
        return Ok(Vec::new());
    };
    let object = resolve_object(value, program, "events", path)?;
    let mut events = BTreeMap::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return Err(TsxError::Manifest(format!(
                "{}: events spread properties are not supported",
                path.display()
            )));
        };
        let Some(event) = property_key(&property.key) else {
            return Err(TsxError::Manifest(format!(
                "{}: unsupported event key",
                path.display()
            )));
        };
        if event.is_empty() {
            return Err(TsxError::Manifest(format!(
                "{}: event name must not be empty",
                path.display()
            )));
        }
        if is_salt_reserved_event(&event) {
            let (line, column) = source_position(source, property.key.span().start as usize);
            return Err(TsxError::Manifest(format!(
                "{}:{line}:{column}: event `{event}` is reserved for salt bindings; use a salt binding or a custom event name",
                path.display()
            )));
        }
        let spec = parse_event_spec(&event, &property.value, path)?;
        events.insert(event, spec);
    }
    Ok(events.into_values().collect())
}

fn is_salt_reserved_event(event: &str) -> bool {
    matches!(event, "click" | "input" | "change" | "keydown" | "submit")
}

fn parse_event_spec(
    event: &str,
    value: &Expression<'_>,
    path: &Path,
) -> Result<TsxEventSpec, TsxError> {
    match unwrap_expression(value) {
        Expression::StringLiteral(action) => {
            if action.value.is_empty() {
                return Err(TsxError::Manifest(format!(
                    "{}: event `{event}` action must not be empty",
                    path.display()
                )));
            }
            Ok(TsxEventSpec {
                event: event.to_string(),
                action: action.value.to_string(),
                selector: None,
            })
        }
        Expression::ObjectExpression(spec) => {
            let mut action = None;
            let mut selector = None;
            for property in &spec.properties {
                let ObjectPropertyKind::ObjectProperty(property) = property else {
                    return Err(TsxError::Manifest(format!(
                        "{}: events spread properties are not supported",
                        path.display()
                    )));
                };
                let Some(key) = property_key(&property.key) else {
                    return Err(TsxError::Manifest(format!(
                        "{}: unsupported event option key",
                        path.display()
                    )));
                };
                match key.as_str() {
                    "action" => action = Some(parse_event_action(event, &property.value, path)?),
                    "selector" => {
                        selector = Some(parse_event_selector(event, &property.value, path)?)
                    }
                    other => {
                        return Err(TsxError::Manifest(format!(
                            "{}: unsupported event option `{other}`",
                            path.display()
                        )));
                    }
                }
            }
            let Some(action) = action else {
                return Err(TsxError::Manifest(format!(
                    "{}: event `{event}` requires a static action",
                    path.display()
                )));
            };
            Ok(TsxEventSpec {
                event: event.to_string(),
                action,
                selector,
            })
        }
        _ => Err(TsxError::Manifest(format!(
            "{}: events entry `{event}` must be a string or object literal",
            path.display()
        ))),
    }
}

fn parse_event_action(
    event: &str,
    value: &Expression<'_>,
    path: &Path,
) -> Result<String, TsxError> {
    match unwrap_expression(value) {
        Expression::StringLiteral(action) if action.value.is_empty() => {
            Err(TsxError::Manifest(format!(
                "{}: event `{event}` action must not be empty",
                path.display()
            )))
        }
        Expression::StringLiteral(action) => Ok(action.value.to_string()),
        _ => Err(TsxError::Manifest(format!(
            "{}: event `{event}` action must be a string literal",
            path.display()
        ))),
    }
}

fn parse_event_selector(
    event: &str,
    value: &Expression<'_>,
    path: &Path,
) -> Result<String, TsxError> {
    match unwrap_expression(value) {
        Expression::StringLiteral(selector) if selector.value.is_empty() => {
            Err(TsxError::Manifest(format!(
                "{}: event `{event}` selector must not be empty",
                path.display()
            )))
        }
        Expression::StringLiteral(selector) => Ok(selector.value.to_string()),
        _ => Err(TsxError::Manifest(format!(
            "{}: event `{event}` selector must be a string literal",
            path.display()
        ))),
    }
}

pub(super) fn resolve_object<'a>(
    value: &'a Expression<'a>,
    program: &'a Program<'a>,
    label: &str,
    path: &Path,
) -> Result<&'a ObjectExpression<'a>, TsxError> {
    match unwrap_expression(value) {
        Expression::ObjectExpression(object) => Ok(object),
        Expression::Identifier(identifier) => {
            let Some(initializer) = variable_initializer(program, identifier.name.as_str()) else {
                return Err(TsxError::Manifest(format!(
                    "{label} declaration `{}` not found",
                    identifier.name
                )));
            };
            match unwrap_expression(initializer) {
                Expression::ObjectExpression(object) => Ok(object),
                _ => Err(TsxError::Manifest(format!(
                    "{}: {label} declaration `{}` must be an object literal",
                    path.display(),
                    identifier.name
                ))),
            }
        }
        _ => Err(TsxError::Manifest(format!(
            "{}: {label} must be an object literal",
            path.display()
        ))),
    }
}

pub(super) fn variable_initializer<'a>(
    program: &'a Program<'a>,
    name: &str,
) -> Option<&'a Expression<'a>> {
    for statement in &program.body {
        let Statement::VariableDeclaration(declaration) = statement else {
            continue;
        };
        for declarator in &declaration.declarations {
            let oxc_ast::ast::BindingPatternKind::BindingIdentifier(ident) = &declarator.id.kind
            else {
                continue;
            };
            if ident.name == name {
                return declarator.init.as_ref();
            }
        }
    }
    None
}

pub(super) fn property_value<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
) -> Option<&'a Expression<'a>> {
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        if property_key(&property.key).as_deref() == Some(name) {
            return Some(&property.value);
        }
    }
    None
}

fn string_property(object: &ObjectExpression<'_>, name: &str) -> Option<String> {
    match property_value(object, name).map(unwrap_expression) {
        Some(Expression::StringLiteral(value)) => Some(value.value.to_string()),
        _ => None,
    }
}

pub(super) fn property_key(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(ident) => Some(ident.name.to_string()),
        PropertyKey::StringLiteral(lit) => Some(lit.value.to_string()),
        _ => None,
    }
}

pub(super) fn unwrap_expression<'a>(mut expression: &'a Expression<'a>) -> &'a Expression<'a> {
    loop {
        match expression {
            Expression::TSSatisfiesExpression(inner) => expression = &inner.expression,
            Expression::TSAsExpression(inner) => expression = &inner.expression,
            Expression::ParenthesizedExpression(inner) => expression = &inner.expression,
            _ => return expression,
        }
    }
}
