//! Semantic checks for the Insular TSX authoring contract.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use oxc_ast::ast::{
    Argument, ArrayExpressionElement, ArrowFunctionBody, ArrowFunctionExpression, Expression,
    JSXAttribute, JSXAttributeItem, JSXAttributeName, JSXAttributeValue, JSXChild, JSXElement,
    JSXElementName, JSXExpression, ObjectExpression, ObjectPropertyKind, Program, Statement,
    TSType,
};
use oxc_span::GetSpan;

use crate::site::text::literal_text;
use insular_core::Diagnostic;
use insular_core::template::prop_schema::{ComponentPropKind, ComponentProps};

use super::super::{eval, manifest, resolution};
use super::types::{
    Aliases, SemProp, SemType, discriminant_expectations, infer_expression_type, types_assignable,
    value_matches,
};

struct StateAst<'a> {
    state_value: &'a Expression<'a>,
    state_type: Option<&'a TSType<'a>>,
    initial: &'a Expression<'a>,
    variants: &'a Expression<'a>,
}

fn state_spec_ast<'a>(
    options: &'a ObjectExpression<'a>,
    program: &'a Program<'a>,
) -> Option<StateAst<'a>> {
    let value = manifest::property_value(options, "state")?;
    let Expression::Identifier(identifier) = manifest::unwrap_expression(value) else {
        return None;
    };
    let initializer = manifest::variable_initializer(program, identifier.name.as_str())?;
    let Expression::CallExpression(outer) = manifest::unwrap_expression(initializer) else {
        return None;
    };
    let Expression::CallExpression(inner) = &outer.callee else {
        return None;
    };
    let Expression::Identifier(callee) = &inner.callee else {
        return None;
    };
    if callee.name != "state" {
        return None;
    }
    let Some(Argument::ObjectExpression(spec)) = outer.arguments.first() else {
        return None;
    };
    let initial = manifest::property_value(spec, "initial")?;
    let variants = manifest::property_value(spec, "variants")?;
    let state_type = inner
        .type_arguments
        .as_ref()
        .and_then(|arguments| arguments.params.first());
    Some(StateAst {
        state_value: value,
        state_type,
        initial,
        variants,
    })
}

fn state_semantic_type(
    options: &ObjectExpression<'_>,
    program: &Program<'_>,
    aliases: &Aliases<'_>,
) -> SemType {
    let Some(ast) = state_spec_ast(options, program) else {
        return SemType::Unknown;
    };
    match ast.state_type {
        Some(ty) => super::types::convert_type(ty, aliases),
        None => SemType::Unknown,
    }
}

pub(super) struct ComponentCheck<'a> {
    pub(super) program: &'a Program<'a>,
    pub(super) source: &'a str,
    pub(super) path: &'a Path,
    pub(super) options: &'a ObjectExpression<'a>,
    pub(super) aliases: &'a Aliases<'a>,
    pub(super) site_root: Option<&'a Path>,
    pub(super) mode: super::Mode<'a>,
}

impl ComponentCheck<'_> {
    pub(super) fn run(&self, diagnostics: &mut Vec<Diagnostic>) {
        if matches!(self.mode, super::Mode::Component) {
            check_state(
                self.program,
                self.source,
                self.path,
                self.options,
                self.aliases,
                diagnostics,
            );
            check_transitions(
                self.program,
                self.source,
                self.path,
                self.options,
                self.aliases,
                diagnostics,
            );
        }
        RenderCheck {
            program: self.program,
            source: self.source,
            origin: self.path,
            display: self.path,
            options: self.options,
            site_root: self.site_root,
        }
        .run(self.mode, diagnostics);
    }
}

fn check_state(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    options: &ObjectExpression<'_>,
    aliases: &Aliases<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(ast) = state_spec_ast(options, program) else {
        return;
    };
    let Some(state_type_ast) = ast.state_type else {
        return;
    };
    let state_type = super::types::convert_type(state_type_ast, aliases);
    let spec = match eval::state_spec_from_options(program, source, path, ast.state_value) {
        Ok(spec) => spec,
        Err(error) => {
            push_located(diagnostics, path, source, 0, &error.to_string());
            return;
        }
    };
    let initial_offset = ast.initial.span().start as usize;
    if !value_matches(&spec.initial, &state_type) {
        push_located(
            diagnostics,
            path,
            source,
            initial_offset,
            "state initial value does not match the declared state type",
        );
    }
    let variant_spans = variant_offsets(ast.variants);
    for (index, variant) in spec.variants.iter().enumerate() {
        if value_matches(variant, &state_type) {
            continue;
        }
        let offset = variant_spans
            .get(index)
            .copied()
            .unwrap_or(ast.variants.span().start as usize);
        push_located(
            diagnostics,
            path,
            source,
            offset,
            &format!("state variant {index} does not match the declared state type"),
        );
    }
    let Some((field, expected)) = discriminant_expectations(&state_type) else {
        return;
    };
    for value in expected {
        let covered = spec.variants.iter().any(|variant| {
            matches!(
                variant,
                crate::site::tsx::TsxValue::Object(map)
                    if matches!(map.get(&field), Some(crate::site::tsx::TsxValue::String(text)) if *text == value)
            )
        });
        if covered {
            continue;
        }
        push_located(
            diagnostics,
            path,
            source,
            ast.variants.span().start as usize,
            &format!("state variants must include variant `{field}: \"{value}\"`"),
        );
    }
}

fn variant_offsets(expression: &Expression<'_>) -> Vec<usize> {
    let Some(Expression::ArrayExpression(array)) = Some(manifest::unwrap_expression(expression))
    else {
        return Vec::new();
    };
    array
        .elements
        .iter()
        .filter_map(|element| match element {
            ArrayExpressionElement::SpreadElement(_) => None,
            other => other.as_expression().map(|item| item.span().start as usize),
        })
        .collect()
}

fn check_transitions(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    options: &ObjectExpression<'_>,
    aliases: &Aliases<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(transitions_value) = manifest::property_value(options, "transitions") else {
        return;
    };
    let object = match manifest::unwrap_expression(transitions_value) {
        Expression::ObjectExpression(object) => object,
        Expression::Identifier(identifier) => {
            let Some(initializer) =
                manifest::variable_initializer(program, identifier.name.as_str())
            else {
                return;
            };
            let Expression::ObjectExpression(object) = manifest::unwrap_expression(initializer)
            else {
                return;
            };
            object
        }
        _ => return,
    };
    let state_type = state_semantic_type(options, program, aliases);
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        let Some(action) = manifest::property_key(&property.key) else {
            continue;
        };
        let handler = manifest::unwrap_expression(&property.value);
        let Expression::ArrowFunctionExpression(arrow) = handler else {
            continue;
        };
        let return_type = transition_return_type(arrow, aliases);
        if let Err(message) = validate_transition_return(&return_type, &state_type) {
            push_located(
                diagnostics,
                path,
                source,
                arrow.span.start as usize,
                &format!("transition `{action}` {message}"),
            );
        }
    }
}

fn transition_return_type(arrow: &ArrowFunctionExpression<'_>, aliases: &Aliases<'_>) -> SemType {
    if let Some(annotation) = &arrow.return_type {
        return super::types::convert_type(&annotation.type_annotation, aliases);
    }
    let mut returns = Vec::new();
    match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => {
            for statement in &body.statements {
                if let Statement::ReturnStatement(returned) = statement
                    && let Some(argument) = &returned.argument
                {
                    returns.push(infer_expression_type(argument, aliases));
                }
            }
        }
        other => returns.push(infer_expression_type(other.to_expression(), aliases)),
    }
    if returns.is_empty() {
        return SemType::Unknown;
    }
    SemType::Union(returns)
}

fn validate_transition_return(actual: &SemType, state: &SemType) -> Result<(), String> {
    let mut errors = Vec::new();
    validate_result_member(actual, state, &mut errors);
    match errors.first() {
        Some(message) => Err(message.clone()),
        None => Ok(()),
    }
}

fn validate_result_member(actual: &SemType, state: &SemType, errors: &mut Vec<String>) {
    match actual {
        SemType::Unknown => {}
        SemType::Union(members) => {
            for member in members {
                validate_result_member(member, state, errors);
            }
        }
        SemType::Object(props) if props.contains_key("state") || props.contains_key("bridge") => {
            validate_wrapper(props, state, errors);
        }
        other => {
            if !types_assignable(other, state) {
                errors.push(
                    "must return the declared state, { state, effects? } or { bridge, effects? }"
                        .to_string(),
                );
            }
        }
    }
}

fn validate_wrapper(props: &BTreeMap<String, SemProp>, state: &SemType, errors: &mut Vec<String>) {
    if let Some(state_prop) = props.get("state")
        && !types_assignable(&state_prop.ty, state)
    {
        errors.push("state field does not match the declared state type".to_string());
    }
    if let Some(bridge_prop) = props.get("bridge") {
        let expected_bridge = SemType::Object(BTreeMap::from([
            (
                "target".to_string(),
                SemProp {
                    optional: false,
                    ty: SemType::String,
                },
            ),
            (
                "swap".to_string(),
                SemProp {
                    optional: false,
                    ty: SemType::String,
                },
            ),
            (
                "history".to_string(),
                SemProp {
                    optional: false,
                    ty: SemType::String,
                },
            ),
            (
                "url".to_string(),
                SemProp {
                    optional: true,
                    ty: SemType::String,
                },
            ),
        ]));
        if !types_assignable(&bridge_prop.ty, &expected_bridge) {
            errors.push("bridge must declare target, swap and history strings".to_string());
        }
    }
    if let Some(effects_prop) = props.get("effects")
        && !matches!(effects_prop.ty, SemType::Array(_) | SemType::Unknown)
    {
        errors.push("effects must be an array".to_string());
    }
}

#[derive(Clone)]
enum ComponentBinding {
    Props(Vec<manifest::PropSpec>),
    Schema(ComponentProps),
    Any,
}

pub(super) struct RenderCheck<'a> {
    pub(super) program: &'a Program<'a>,
    pub(super) source: &'a str,
    pub(super) origin: &'a Path,
    pub(super) display: &'a Path,
    pub(super) options: &'a ObjectExpression<'a>,
    pub(super) site_root: Option<&'a Path>,
}

impl RenderCheck<'_> {
    pub(super) fn run(&self, mode: super::Mode<'_>, diagnostics: &mut Vec<Diagnostic>) {
        let Some(render_value) = manifest::property_value(self.options, "render") else {
            return;
        };
        let render_init = match manifest::unwrap_expression(render_value) {
            Expression::Identifier(identifier) => {
                let Some(initializer) =
                    manifest::variable_initializer(self.program, identifier.name.as_str())
                else {
                    return;
                };
                initializer
            }
            other => other,
        };
        let Expression::ArrowFunctionExpression(arrow) = manifest::unwrap_expression(render_init)
        else {
            return;
        };
        let bindings = component_bindings(self.program, self.origin, self.site_root, mode);
        walk_body(
            &arrow.body,
            &bindings,
            self.source,
            self.display,
            diagnostics,
        );
    }
}

fn component_bindings(
    program: &Program<'_>,
    path: &Path,
    site_root: Option<&Path>,
    mode: super::Mode<'_>,
) -> BTreeMap<String, ComponentBinding> {
    let mut bindings = BTreeMap::new();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        let specifier = literal_text(&import.source);
        let Some(specifiers) = &import.specifiers else {
            continue;
        };
        if specifier == resolution::RUNTIME_SPECIFIER {
            if matches!(mode, super::Mode::Component) {
                for item in specifiers {
                    if let oxc_ast::ast::ImportDeclarationSpecifier::ImportSpecifier(named) = item
                        && named.imported.name() == "Motion"
                    {
                        bindings.insert(named.local.name.to_string(), ComponentBinding::Any);
                    }
                }
            }
            continue;
        }
        if specifier == super::super::email::EMAIL_SPECIFIER {
            if let super::Mode::Email { builtins } = mode {
                for item in specifiers {
                    let oxc_ast::ast::ImportDeclarationSpecifier::ImportSpecifier(named) = item
                    else {
                        continue;
                    };
                    let imported = named.imported.name().to_string();
                    if super::super::email::is_builtin_export(&imported, builtins) {
                        bindings.insert(named.local.name.to_string(), ComponentBinding::Any);
                    }
                }
            }
            continue;
        }
        if !specifier.starts_with("./") && !specifier.starts_with("../") {
            continue;
        }
        if specifier.ends_with(".json") {
            continue;
        }
        let root = site_root.unwrap_or_else(|| path.parent().unwrap_or(Path::new("")));
        let Ok(resolved) = resolution::resolve_relative_import(path, &specifier, root) else {
            continue;
        };
        let binding = match resolved.extension().and_then(|ext| ext.to_str()) {
            Some("tsx") => {
                let source = std::fs::read_to_string(&resolved).unwrap_or_default();
                let manifest = match mode {
                    super::Mode::Component => manifest::extract_manifest(&source, &resolved),
                    super::Mode::Email { .. } => {
                        manifest::extract_manifest_for(&source, &resolved, "defineEmail")
                    }
                };
                match manifest {
                    Ok(manifest) if !manifest.props.is_empty() => {
                        ComponentBinding::Props(manifest.props)
                    }
                    Ok(_) => ComponentBinding::Any,
                    Err(_) => continue,
                }
            }
            Some("html" | "svg") => match crate::site::types_sidecar::load_props(&resolved) {
                Some(schema) => ComponentBinding::Schema(schema),
                None => ComponentBinding::Any,
            },
            Some("md" | "mdx") => ComponentBinding::Any,
            _ => continue,
        };
        for item in specifiers {
            if let oxc_ast::ast::ImportDeclarationSpecifier::ImportDefaultSpecifier(default) = item
            {
                bindings.insert(default.local.name.to_string(), binding.clone());
            }
        }
    }
    bindings
}

fn walk_body(
    body: &ArrowFunctionBody<'_>,
    bindings: &BTreeMap<String, ComponentBinding>,
    source: &str,
    path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) {
    // Walk the body for JSX without relying on source order for diagnostics:
    // child elements are visited before checking their parent's props.
    let mut elements = Vec::new();
    match body {
        ArrowFunctionBody::FunctionBody(body) => {
            for statement in &body.statements {
                match statement {
                    Statement::ReturnStatement(returned) => {
                        if let Some(argument) = &returned.argument {
                            collect_jsx_expression(argument, &mut elements);
                        }
                    }
                    Statement::ExpressionStatement(statement) => {
                        collect_jsx_expression(&statement.expression, &mut elements);
                    }
                    Statement::VariableDeclaration(declaration) => {
                        for declarator in &declaration.declarations {
                            if let Some(initializer) = &declarator.init {
                                collect_jsx_expression(initializer, &mut elements);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        other => collect_jsx_expression(other.to_expression(), &mut elements),
    }
    for element in elements {
        check_element(element, bindings, source, path, diagnostics);
    }
}

fn collect_jsx_expression<'a>(expression: &'a Expression<'a>, out: &mut Vec<&'a JSXElement<'a>>) {
    match expression {
        Expression::JSXElement(element) => {
            out.push(element);
            collect_jsx_children(&element.children, out);
        }
        Expression::JSXFragment(fragment) => collect_jsx_children(&fragment.children, out),
        Expression::ConditionalExpression(conditional) => {
            collect_jsx_expression(&conditional.consequent, out);
            collect_jsx_expression(&conditional.alternate, out);
        }
        Expression::LogicalExpression(logical) => {
            collect_jsx_expression(&logical.left, out);
            collect_jsx_expression(&logical.right, out);
        }
        Expression::CallExpression(call) => {
            for argument in &call.arguments {
                let Some(expression) = argument.as_expression() else {
                    continue;
                };
                if let Expression::ArrowFunctionExpression(arrow) = expression {
                    match &arrow.body {
                        ArrowFunctionBody::FunctionBody(body) => {
                            for statement in &body.statements {
                                if let Statement::ReturnStatement(returned) = statement
                                    && let Some(argument) = &returned.argument
                                {
                                    collect_jsx_expression(argument, out);
                                }
                            }
                        }
                        other => collect_jsx_expression(other.to_expression(), out),
                    }
                }
            }
        }
        Expression::ArrayExpression(array) => {
            for element in &array.elements {
                match element {
                    ArrayExpressionElement::SpreadElement(_)
                    | ArrayExpressionElement::Elision(_) => {}
                    _ => collect_jsx_expression(element.to_expression(), out),
                }
            }
        }
        Expression::ParenthesizedExpression(paren) => {
            collect_jsx_expression(&paren.expression, out);
        }
        Expression::TSAsExpression(cast) => collect_jsx_expression(&cast.expression, out),
        Expression::TSSatisfiesExpression(satisfies) => {
            collect_jsx_expression(&satisfies.expression, out);
        }
        Expression::TSNonNullExpression(non_null) => {
            collect_jsx_expression(&non_null.expression, out);
        }
        _ => {}
    }
}

fn collect_jsx_children<'a>(children: &'a [JSXChild<'a>], out: &mut Vec<&'a JSXElement<'a>>) {
    for child in children {
        match child {
            JSXChild::Element(element) => {
                out.push(element);
                collect_jsx_children(&element.children, out);
            }
            JSXChild::Fragment(fragment) => collect_jsx_children(&fragment.children, out),
            JSXChild::ExpressionContainer(container) => match &container.expression {
                JSXExpression::EmptyExpression(_) => {}
                other => collect_jsx_expression(other.to_expression(), out),
            },
            JSXChild::Text(_) | JSXChild::Spread(_) => {}
        }
    }
}

fn check_element(
    element: &JSXElement<'_>,
    bindings: &BTreeMap<String, ComponentBinding>,
    source: &str,
    path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let JSXElementName::IdentifierReference(identifier) = &element.opening_element.name else {
        return;
    };
    let name = identifier.name.as_str();
    let Some(binding) = bindings.get(name) else {
        push_located(
            diagnostics,
            path,
            source,
            identifier.span.start as usize,
            &format!("component tag `<{name}>` is not imported"),
        );
        return;
    };
    let mut provided = BTreeSet::new();
    let mut attrs = Vec::new();
    let mut has_spread = false;

    for item in &element.opening_element.attributes {
        match item {
            JSXAttributeItem::Attribute(attribute) => {
                let JSXAttributeName::Identifier(attr) = &attribute.name else {
                    continue;
                };
                provided.insert(attr.name.to_string());
                attrs.push(Attrs {
                    name: attr.name.to_string(),
                    offset: attribute.span.start as usize,
                    attribute,
                });
            }
            JSXAttributeItem::SpreadAttribute(_) => has_spread = true,
        }
    }

    let context = PropCheckContext {
        element,
        name,
        source,
        path,
    };

    match binding {
        ComponentBinding::Any => {}
        ComponentBinding::Props(props) => {
            check_manifest_props(&context, props, &provided, &attrs, has_spread, diagnostics);
        }
        ComponentBinding::Schema(schema) => {
            check_schema_props(&context, schema, &provided, &attrs, has_spread, diagnostics);
        }
    }
}

struct PropCheckContext<'a, 'b> {
    element: &'a JSXElement<'b>,
    name: &'a str,
    source: &'a str,
    path: &'a Path,
}

struct Attrs<'a, 'b> {
    name: String,
    offset: usize,
    attribute: &'a JSXAttribute<'b>,
}

fn check_manifest_props(
    context: &PropCheckContext<'_, '_>,
    props: &[manifest::PropSpec],
    provided: &BTreeSet<String>,
    attrs: &[Attrs<'_, '_>],
    has_spread: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !has_spread {
        for prop in props {
            if prop.optional || prop.name == "children" || provided.contains(&prop.name) {
                continue;
            }
            push_located(
                diagnostics,
                context.path,
                context.source,
                context.element.opening_element.span.start as usize,
                &format!(
                    "missing required prop `{}` on component `<{}>`",
                    prop.name, context.name
                ),
            );
        }
    }

    for attr in attrs {
        if forwarded_component_attr(&attr.name) {
            continue;
        }
        if props.iter().any(|prop| prop.name == attr.name) {
            continue;
        }
        push_located(
            diagnostics,
            context.path,
            context.source,
            attr.offset,
            &format!(
                "unknown prop `{}` on component `<{}>`",
                attr.name, context.name
            ),
        );
    }
}

fn check_schema_props(
    context: &PropCheckContext<'_, '_>,
    schema: &ComponentProps,
    provided: &BTreeSet<String>,
    attrs: &[Attrs<'_, '_>],
    has_spread: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !has_spread {
        for prop in schema.props() {
            if prop.optional || prop.name == "children" || provided.contains(&prop.name) {
                continue;
            }
            push_located(
                diagnostics,
                context.path,
                context.source,
                context.element.opening_element.span.start as usize,
                &format!(
                    "missing required prop `{}` on component `<{}>`",
                    prop.name, context.name
                ),
            );
        }
    }

    for attr in attrs {
        if forwarded_component_attr(&attr.name) {
            continue;
        }
        let Some(prop) = schema.prop(&attr.name) else {
            push_located(
                diagnostics,
                context.path,
                context.source,
                attr.offset,
                &format!(
                    "unknown prop `{}` on component `<{}>`",
                    attr.name, context.name
                ),
            );
            continue;
        };
        let actual = jsx_attr_sem_type(attr.attribute);
        let expected = schema_kind_sem_type(&prop.kind);
        if types_assignable(&actual, &expected) {
            continue;
        }
        let actual_text = attr_source(attr.attribute, context.source);
        push_located(
            diagnostics,
            context.path,
            context.source,
            attr.offset,
            &format!(
                "prop `{}` on component `<{}>` {}",
                prop.name,
                context.name,
                prop.mismatch_message(&actual_text)
                    .strip_prefix(&format!("prop `{}` ", prop.name))
                    .unwrap_or("does not match its declared type")
            ),
        );
    }
}

fn jsx_attr_sem_type(attribute: &JSXAttribute<'_>) -> SemType {
    let Some(value) = &attribute.value else {
        return SemType::BooleanLiteral(true);
    };

    match value {
        JSXAttributeValue::StringLiteral(literal) => SemType::StringLiteral(literal_text(literal)),
        JSXAttributeValue::ExpressionContainer(container) => container
            .expression
            .as_expression()
            .map_or(SemType::Unknown, |expression| {
                infer_expression_type(expression, &Aliases::new())
            }),
        _ => SemType::Unknown,
    }
}

fn schema_kind_sem_type(kind: &ComponentPropKind) -> SemType {
    match kind {
        ComponentPropKind::Any => SemType::Unknown,
        ComponentPropKind::String => SemType::String,
        ComponentPropKind::Number => SemType::Number,
        ComponentPropKind::Boolean => SemType::Boolean,
        ComponentPropKind::StringLiterals(values) => SemType::Union(
            values
                .iter()
                .map(|value| SemType::StringLiteral(value.clone()))
                .collect(),
        ),
    }
}

fn attr_source(attribute: &JSXAttribute<'_>, source: &str) -> String {
    let span = match &attribute.value {
        Some(value) => value.span(),
        None => attribute.span,
    };
    source[span.start as usize..span.end as usize]
        .trim()
        .to_string()
}

fn forwarded_component_attr(name: &str) -> bool {
    matches!(
        name,
        "key"
            | "island"
            | "state"
            | "slot"
            | "class"
            | "style"
            | "id"
            | "salt"
            | "bridge"
            | "children"
    ) || name.starts_with("data-")
        || name.starts_with("aria-")
}

fn push_located(
    diagnostics: &mut Vec<Diagnostic>,
    path: &Path,
    source: &str,
    offset: usize,
    message: &str,
) {
    let (line, column) = crate::runtime::markdown::line_column_at(source, offset);
    diagnostics.push(Diagnostic::new(path, line, column, message));
}
