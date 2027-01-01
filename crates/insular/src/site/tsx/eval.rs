//! Deterministic Rust evaluator for the declarative Insular TSX subset.
//!
//! The evaluator reads only relative `.json` imports declared by the module
//! and evaluates a closed expression/transition subset. It has no filesystem
//! access beyond those declared JSON files, no network, clock, randomness, or
//! arbitrary function calls, and enforces a step budget against adversarial
//! expressions or cyclic declarations.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, BindingPatternKind, Expression, FormalParameters, FunctionBody, ObjectExpression,
    Program, Statement,
};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};

mod expr;
mod ops;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

use super::TsxError;
use super::manifest::{
    StateSpec, TsxValue, find_descriptor_for, property_key, property_value, unwrap_expression,
    variable_initializer,
};

const MAX_STEPS: usize = 4096;

/// Result of evaluating a declared transition for a state/props/event context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionOutcome {
    /// The transition returned a plain next state.
    State(TsxValue),
    /// The transition returned a `{ state, effects? }` or `{ bridge, effects? }`
    /// wrapper; `state` and/or `bridge` is present and `effects` is the
    /// evaluated effect list.
    Wrapper {
        /// Next state from the wrapper, when present.
        state: Option<TsxValue>,
        /// Bridge command from the wrapper, when present.
        bridge: Option<TsxValue>,
        /// Evaluated effects list; empty when omitted.
        effects: Vec<TsxValue>,
    },
}

/// One located evaluation failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct EvalError {
    pub(super) offset: usize,
    pub(super) message: String,
}

impl EvalError {
    pub(super) fn new(offset: usize, message: impl Into<String>) -> Self {
        Self {
            offset,
            message: message.into(),
        }
    }
}

/// Pure evaluator over one parsed module.
pub(super) struct Evaluator<'a> {
    pub(super) program: &'a Program<'a>,
    pub(super) source: &'a str,
    pub(super) path: &'a Path,
    pub(super) steps: usize,
    pub(super) scopes: Vec<BTreeMap<String, TsxValue>>,
    json: BTreeMap<String, TsxValue>,
    json_loaded: bool,
    resolving: BTreeSet<String>,
}

impl<'a> Evaluator<'a> {
    pub(super) fn new(program: &'a Program<'a>, source: &'a str, path: &'a Path) -> Self {
        Self {
            program,
            source,
            path,
            steps: MAX_STEPS,
            scopes: Vec::new(),
            json: BTreeMap::new(),
            json_loaded: false,
            resolving: BTreeSet::new(),
        }
    }

    pub(super) fn step(&mut self, offset: usize) -> Result<(), EvalError> {
        if self.steps == 0 {
            return Err(EvalError::new(offset, "evaluation step budget exceeded"));
        }
        self.steps -= 1;
        Ok(())
    }

    pub(super) fn resolve_identifier(
        &mut self,
        name: &str,
        offset: usize,
    ) -> Result<TsxValue, EvalError> {
        self.step(offset)?;
        if let Some(value) = self.lookup_scope(name) {
            return Ok(value);
        }

        self.ensure_json_loaded(offset)?;
        if let Some(value) = self.json.get(name) {
            return Ok(value.clone());
        }

        let Some(initializer) = variable_initializer(self.program, name) else {
            return Err(EvalError::new(
                offset,
                format!("unknown identifier `{name}`"),
            ));
        };

        if !self.resolving.insert(name.to_string()) {
            return Err(EvalError::new(
                offset,
                format!("cyclic constant reference `{name}`"),
            ));
        }

        let initializer = unwrap_expression(initializer);
        let saved_scopes = std::mem::take(&mut self.scopes);
        let result = self.eval_expression(initializer);
        self.scopes = saved_scopes;
        self.resolving.remove(name);
        result
    }

    fn lookup_scope(&self, name: &str) -> Option<TsxValue> {
        for scope in self.scopes.iter().rev() {
            if let Some(value) = scope.get(name) {
                return Some(value.clone());
            }
        }
        None
    }

    fn ensure_json_loaded(&mut self, offset: usize) -> Result<(), EvalError> {
        if self.json_loaded {
            return Ok(());
        }
        let mut bindings = BTreeMap::new();
        for statement in &self.program.body {
            let Statement::ImportDeclaration(import) = statement else {
                continue;
            };
            if import.import_kind.is_type() {
                continue;
            }
            let specifier = import.source.value.as_str();
            if !specifier.ends_with(".json") {
                continue;
            }
            let value = self.read_json_import(specifier, import.span.start as usize)?;
            if let Some(specifiers) = &import.specifiers {
                for specifier in specifiers {
                    self.bind_json_specifier(specifier, &value, &mut bindings, offset)?;
                }
            }
        }
        self.json = bindings;
        self.json_loaded = true;
        Ok(())
    }

    fn read_json_import(&self, specifier: &str, offset: usize) -> Result<TsxValue, EvalError> {
        super::resolution::classify_specifier(specifier)
            .map_err(|message| EvalError::new(offset, message))?;
        let json_path = self.path.parent().unwrap_or(Path::new("")).join(specifier);
        let raw = std::fs::read_to_string(&json_path).map_err(|error| {
            EvalError::new(
                offset,
                format!("cannot read JSON import `{}`: {error}", json_path.display()),
            )
        })?;
        let decoded = insular_core::json::decode(&raw).map_err(|error| {
            EvalError::new(
                offset,
                format!("invalid JSON import `{specifier}`: {error}"),
            )
        })?;
        Ok(ops::from_core_value(&decoded))
    }

    fn bind_json_specifier(
        &mut self,
        specifier: &oxc_ast::ast::ImportDeclarationSpecifier<'_>,
        value: &TsxValue,
        bindings: &mut BTreeMap<String, TsxValue>,
        offset: usize,
    ) -> Result<(), EvalError> {
        use oxc_ast::ast::{ImportDeclarationSpecifier, ModuleExportName};
        match specifier {
            ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                bindings.insert(default.local.name.to_string(), value.clone());
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                bindings.insert(namespace.local.name.to_string(), value.clone());
            }
            ImportDeclarationSpecifier::ImportSpecifier(named) => {
                let imported = match &named.imported {
                    ModuleExportName::StringLiteral(literal) => literal.value.to_string(),
                    _ => {
                        let span = named.imported.span();
                        self.source[span.start as usize..span.end as usize]
                            .trim()
                            .to_string()
                    }
                };
                let field = ops::property(value, &imported)
                    .map_err(|message| EvalError::new(offset, message))?;
                if field == TsxValue::Null && !json_has_field(value, &imported) {
                    return Err(EvalError::new(
                        offset,
                        format!("JSON import has no export `{imported}`"),
                    ));
                }
                bindings.insert(named.local.name.to_string(), field);
            }
        }
        Ok(())
    }

    pub(super) fn eval_expression(
        &mut self,
        expression: &Expression<'_>,
    ) -> Result<TsxValue, EvalError> {
        expr::eval_expression(self, expression)
    }

    pub(super) fn eval_named_call(
        &mut self,
        name: &str,
        args: &[TsxValue],
        offset: usize,
    ) -> Result<TsxValue, EvalError> {
        match name {
            "Number" => {
                let value = single_arg(args, offset, "Number")?;
                Ok(TsxValue::Number(ops::format_number(
                    ops::as_number(value).map_err(|message| EvalError::new(offset, message))?,
                )))
            }
            "String" => {
                let value = single_arg(args, offset, "String")?;
                Ok(TsxValue::String(ops::to_text(value)))
            }
            "Boolean" => {
                let value = single_arg(args, offset, "Boolean")?;
                Ok(TsxValue::Boolean(ops::truthy(value)))
            }
            _ => self.eval_effect_constructor(name, args, offset),
        }
    }

    fn eval_effect_constructor(
        &self,
        name: &str,
        args: &[TsxValue],
        offset: usize,
    ) -> Result<TsxValue, EvalError> {
        let string_arg = |index: usize, label: &str| -> Result<String, EvalError> {
            match args.get(index) {
                Some(TsxValue::String(text)) => Ok(text.clone()),
                _ => Err(EvalError::new(
                    offset,
                    format!("{name} requires a string {label}"),
                )),
            }
        };
        let number_arg = |index: usize, label: &str| -> Result<String, EvalError> {
            match args.get(index) {
                Some(TsxValue::Number(text)) => Ok(text.clone()),
                _ => Err(EvalError::new(
                    offset,
                    format!("{name} requires a numeric {label}"),
                )),
            }
        };
        let optional = |index: usize| args.get(index).cloned();
        match name {
            "focusOn" => {
                let mut entries = vec![
                    ("t", TsxValue::String("focus".to_string())),
                    ("selector", TsxValue::String(string_arg(0, "selector")?)),
                ];
                if let Some(options) = optional(1) {
                    let select = ops::property(&options, "select")
                        .map_err(|message| EvalError::new(offset, message))?;
                    if select != TsxValue::Null {
                        entries.push(("select", select));
                    }
                }
                Ok(ops::object(entries))
            }
            "scrollIntoView" => {
                let mut entries = vec![
                    ("t", TsxValue::String("scrollIntoView".to_string())),
                    ("selector", TsxValue::String(string_arg(0, "selector")?)),
                ];
                if let Some(options) = optional(1) {
                    let block = ops::property(&options, "block")
                        .map_err(|message| EvalError::new(offset, message))?;
                    if block != TsxValue::Null {
                        entries.push(("block", block));
                    }
                }
                Ok(ops::object(entries))
            }
            "after" => {
                let mut entries = vec![
                    ("t", TsxValue::String("after".to_string())),
                    ("ms", TsxValue::Number(number_arg(0, "duration")?)),
                    ("action", TsxValue::String(string_arg(1, "action")?)),
                ];
                if let Some(arg) = optional(2) {
                    entries.push(("arg", arg));
                }
                Ok(ops::object(entries))
            }
            "animationEnd" => Ok(ops::object(vec![
                ("t", TsxValue::String("animationend".to_string())),
                ("selector", TsxValue::String(string_arg(0, "selector")?)),
                ("action", TsxValue::String(string_arg(1, "action")?)),
            ])),
            "request" | "submitForm" => {
                let Some(TsxValue::Object(mut map)) = optional(0) else {
                    return Err(EvalError::new(
                        offset,
                        format!("{name} requires an options object"),
                    ));
                };
                map.insert("t".to_string(), TsxValue::String("request".to_string()));
                Ok(TsxValue::Object(map))
            }
            "historyPush" | "historyReplace" => {
                let mode = if name == "historyPush" {
                    "push"
                } else {
                    "replace"
                };
                Ok(ops::object(vec![
                    ("t", TsxValue::String("history".to_string())),
                    ("url", TsxValue::String(string_arg(0, "url")?)),
                    ("mode", TsxValue::String(mode.to_string())),
                ]))
            }
            "storageSet" => Ok(ops::object(vec![
                ("t", TsxValue::String("storage".to_string())),
                ("area", TsxValue::String(string_arg(0, "area")?)),
                ("op", TsxValue::String("set".to_string())),
                ("key", TsxValue::String(string_arg(1, "key")?)),
                ("value", TsxValue::String(string_arg(2, "value")?)),
            ])),
            "storageRemove" => Ok(ops::object(vec![
                ("t", TsxValue::String("storage".to_string())),
                ("area", TsxValue::String(string_arg(0, "area")?)),
                ("op", TsxValue::String("remove".to_string())),
                ("key", TsxValue::String(string_arg(1, "key")?)),
            ])),
            "emitEvent" | "broadcast" => {
                let kind = if name == "emitEvent" {
                    "emit"
                } else {
                    "broadcast"
                };
                let mut entries = vec![
                    ("t", TsxValue::String(kind.to_string())),
                    ("name", TsxValue::String(string_arg(0, "name")?)),
                ];
                if let Some(detail) = optional(1) {
                    entries.push(("detail", detail));
                }
                Ok(ops::object(entries))
            }
            _ => Err(EvalError::new(offset, format!("unsupported call `{name}`"))),
        }
    }
}

fn json_has_field(value: &TsxValue, key: &str) -> bool {
    matches!(value, TsxValue::Object(map) if map.contains_key(key))
}

fn single_arg<'a>(
    args: &'a [TsxValue],
    offset: usize,
    name: &str,
) -> Result<&'a TsxValue, EvalError> {
    if args.len() != 1 {
        return Err(EvalError::new(
            offset,
            format!("{name} requires exactly one argument"),
        ));
    }
    Ok(&args[0])
}

fn eval_at_start(path: &Path, source: &str, message: &str) -> TsxError {
    let (line, column) = crate::runtime::markdown::line_column_at(source, 0);
    TsxError::Eval(format!("{}:{}:{}: {message}", path.display(), line, column))
}

fn shape_error(path: &Path, source: &str, message: &str) -> TsxError {
    let (line, column) = crate::runtime::markdown::line_column_at(source, 0);
    TsxError::Manifest(format!("{}:{}:{}: {message}", path.display(), line, column))
}

fn with_program<R>(
    source: &str,
    path: &Path,
    check: impl FnOnce(&Program<'_>) -> Result<R, TsxError>,
) -> Result<R, TsxError> {
    let allocator = Allocator::default();
    let source_type = if path.extension().and_then(|ext| ext.to_str()) == Some("tsx") {
        SourceType::tsx()
    } else {
        SourceType::ts()
    };
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if !parsed.errors.is_empty() {
        let message = parsed
            .errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ");
        return Err(TsxError::Parse(message));
    }
    check(&parsed.program)
}

fn located_error(path: &Path, source: &str, error: EvalError) -> TsxError {
    let (line, column) = crate::runtime::markdown::line_column_at(source, error.offset);
    TsxError::Eval(format!(
        "{}:{}:{}: {}",
        path.display(),
        line,
        column,
        error.message
    ))
}

/// Evaluate a component's `state<State>()` spec, resolving top-level constants
/// and declared relative JSON imports.
pub fn evaluate_state_spec(source: &str, path: &Path) -> Result<Option<StateSpec>, TsxError> {
    with_program(source, path, |program| {
        evaluate_state_spec_in_program(program, source, path)
    })
}

pub(super) fn evaluate_state_spec_in_program(
    program: &Program<'_>,
    source: &str,
    path: &Path,
) -> Result<Option<StateSpec>, TsxError> {
    evaluate_state_spec_in_program_for(program, source, path, "defineComponent")
}

pub(super) fn evaluate_state_spec_in_program_for(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    descriptor: &str,
) -> Result<Option<StateSpec>, TsxError> {
    let (_export, options) = find_descriptor_for(program, descriptor)
        .map_err(|error| wrap_tsx_error(path, source, error))?;
    let Some(state_value) = property_value(options, "state") else {
        return Ok(None);
    };
    state_spec_from_options(program, source, path, state_value).map(Some)
}

pub(super) fn evaluate_value_expression(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    expression: &Expression<'_>,
) -> Result<TsxValue, TsxError> {
    let mut evaluator = Evaluator::new(program, source, path);
    evaluator
        .eval_expression(expression)
        .map_err(|error| located_error(path, source, error))
}

pub(super) fn state_spec_from_options(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    state_value: &Expression<'_>,
) -> Result<StateSpec, TsxError> {
    let Expression::Identifier(identifier) = unwrap_expression(state_value) else {
        return Err(shape_error(
            path,
            source,
            "state must reference a state<State>() declaration",
        ));
    };
    let Some(initializer) = variable_initializer(program, identifier.name.as_str()) else {
        return Err(shape_error(
            path,
            source,
            &format!("state declaration `{}` not found", identifier.name),
        ));
    };
    let Expression::CallExpression(outer) = unwrap_expression(initializer) else {
        return Err(shape_error(
            path,
            source,
            &format!(
                "state declaration `{}` must call state<State>()",
                identifier.name
            ),
        ));
    };
    let Expression::CallExpression(inner) = &outer.callee else {
        return Err(shape_error(
            path,
            source,
            &format!(
                "state declaration `{}` must call state<State>()",
                identifier.name
            ),
        ));
    };
    let Expression::Identifier(callee) = &inner.callee else {
        return Err(shape_error(
            path,
            source,
            &format!(
                "state declaration `{}` must call state<State>()",
                identifier.name
            ),
        ));
    };
    if callee.name != "state" {
        return Err(shape_error(
            path,
            source,
            &format!(
                "state declaration `{}` must call state<State>()",
                identifier.name
            ),
        ));
    }
    let Some(Argument::ObjectExpression(spec)) = outer.arguments.first() else {
        return Err(shape_error(
            path,
            source,
            "state<State>() requires an object literal",
        ));
    };
    let Some(initial_expr) = property_value(spec, "initial") else {
        return Err(shape_error(
            path,
            source,
            "state spec requires an initial value",
        ));
    };
    let Some(variants_expr) = property_value(spec, "variants") else {
        return Err(shape_error(path, source, "state spec requires variants"));
    };
    let mut evaluator = Evaluator::new(program, source, path);
    let initial = evaluator
        .eval_expression(initial_expr)
        .map_err(|error| located_error(path, source, error))?;
    let variants_value = evaluator
        .eval_expression(variants_expr)
        .map_err(|error| located_error(path, source, error))?;
    let TsxValue::Array(variants) = variants_value else {
        return Err(shape_error(
            path,
            source,
            "state variants must be an array literal",
        ));
    };
    Ok(StateSpec { initial, variants })
}

fn wrap_tsx_error(path: &Path, source: &str, error: TsxError) -> TsxError {
    let message = error.to_string();
    let core = message
        .strip_prefix("TSX manifest error: ")
        .unwrap_or(&message);
    shape_error(path, source, core)
}

/// Evaluate one declared transition for an explicit context map.
///
/// `context` supplies `state`, `props`, `event`, and `arg` (missing keys are
/// `null`). The result is the plain next state or the `{ state, effects? }` /
/// `{ bridge, effects? }` wrapper recognized by the runtime.
pub fn evaluate_transition(
    source: &str,
    path: &Path,
    action: &str,
    context: &BTreeMap<String, TsxValue>,
) -> Result<TransitionOutcome, TsxError> {
    with_program(source, path, |program| {
        evaluate_transition_in_program(program, source, path, action, context)
    })
}

fn evaluate_transition_in_program(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    action: &str,
    context: &BTreeMap<String, TsxValue>,
) -> Result<TransitionOutcome, TsxError> {
    let (_export, options) = find_descriptor_for(program, "defineComponent")
        .map_err(|error| wrap_tsx_error(path, source, error))?;
    let Some(transitions_value) = property_value(options, "transitions") else {
        return Err(eval_at_start(
            path,
            source,
            "component declares no transitions",
        ));
    };
    let object = resolve_object(transitions_value, program, "transitions")
        .map_err(|message| eval_at_start(path, source, message.as_str()))?;
    let Some(handler) = property_value(object, action) else {
        return Err(eval_at_start(
            path,
            source,
            &format!("transition `{action}` is not declared"),
        ));
    };
    let handler = unwrap_expression(handler);
    let (params, body, expression_body) = transition_function(handler)
        .map_err(|message| eval_at_start(path, source, message.as_str()))?;

    let mut evaluator = Evaluator::new(program, source, path);
    let mut scope = BTreeMap::new();
    bind_transition_params(&mut scope, params, context);
    evaluator.scopes.push(scope);

    let value = evaluator
        .eval_function_body(body, expression_body)
        .map_err(|error| located_error(path, source, error))?;
    transition_outcome(path, source, value, handler.span().start as usize)
}

fn resolve_object<'a>(
    value: &'a Expression<'a>,
    program: &'a Program<'a>,
    label: &str,
) -> Result<&'a ObjectExpression<'a>, String> {
    match unwrap_expression(value) {
        Expression::ObjectExpression(object) => Ok(object),
        Expression::Identifier(identifier) => {
            let Some(initializer) = variable_initializer(program, identifier.name.as_str()) else {
                return Err(format!(
                    "{label} declaration `{}` not found",
                    identifier.name
                ));
            };
            match unwrap_expression(initializer) {
                Expression::ObjectExpression(object) => Ok(object),
                _ => Err(format!(
                    "{label} declaration `{}` must be an object literal",
                    identifier.name
                )),
            }
        }
        _ => Err(format!("{label} must be an object literal")),
    }
}

type TransitionFunction<'a> = (&'a FormalParameters<'a>, &'a FunctionBody<'a>, bool);

fn transition_function<'a>(handler: &'a Expression<'a>) -> Result<TransitionFunction<'a>, String> {
    let Expression::ArrowFunctionExpression(arrow) = handler else {
        return Err("transition handler must be an arrow function".to_string());
    };
    Ok((&arrow.params, &arrow.body, arrow.expression))
}

fn bind_transition_params(
    scope: &mut BTreeMap<String, TsxValue>,
    params: &FormalParameters<'_>,
    context: &BTreeMap<String, TsxValue>,
) {
    let context_value = TsxValue::Object(context.clone());
    let Some(first) = params.items.first() else {
        return;
    };
    match &first.pattern.kind {
        BindingPatternKind::BindingIdentifier(identifier) => {
            scope.insert(identifier.name.to_string(), context_value);
        }
        BindingPatternKind::ObjectPattern(pattern) => {
            for property in &pattern.properties {
                let Some(key) = property_key(&property.key) else {
                    continue;
                };
                let BindingPatternKind::BindingIdentifier(local) = &property.value.kind else {
                    continue;
                };
                let value = context.get(&key).cloned().unwrap_or(TsxValue::Null);
                scope.insert(local.name.to_string(), value);
            }
        }
        _ => {}
    }
}

fn transition_outcome(
    path: &Path,
    source: &str,
    value: TsxValue,
    offset: usize,
) -> Result<TransitionOutcome, TsxError> {
    let TsxValue::Object(map) = &value else {
        return Ok(TransitionOutcome::State(value));
    };
    let is_wrapper = map.contains_key("state") || map.contains_key("bridge");
    if !is_wrapper {
        return Ok(TransitionOutcome::State(value));
    }
    let effects = match map.get("effects") {
        None => Vec::new(),
        Some(TsxValue::Array(items)) => items.clone(),
        Some(_) => {
            return Err(located_error(
                path,
                source,
                EvalError::new(offset, "effects must be an array"),
            ));
        }
    };
    Ok(TransitionOutcome::Wrapper {
        state: map.get("state").cloned(),
        bridge: map.get("bridge").cloned(),
        effects,
    })
}
