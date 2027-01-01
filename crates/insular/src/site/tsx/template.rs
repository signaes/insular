//! Lower a TSX component `render` function into an Insular HTML template.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, Expression,
    ImportDeclarationSpecifier, JSXAttributeItem, JSXAttributeName, JSXAttributeValue, JSXChild,
    JSXElement, JSXElementName, JSXExpression, JSXExpressionContainer, ModuleExportName,
    ObjectExpression, ObjectPropertyKind, PropertyKey, Statement,
};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};

use super::TsxError;
use crate::site::text::{literal_text, template_value_text};

type Locals = BTreeMap<String, String>;

const COMPONENT_PREFIX: &str = "\u{1e}component:";

/// Which exported `define*` descriptor a TSX module is lowered from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TemplateDescriptor {
    Component,
    Page,
    Layout,
}

impl TemplateDescriptor {
    fn helper(self) -> &'static str {
        match self {
            Self::Component => "defineComponent",
            Self::Page => "definePage",
            Self::Layout => "defineLayout",
        }
    }
}

#[derive(Debug, Clone)]
struct ComponentImport {
    tag: String,
    href: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct LowerMode<'a> {
    pub(super) descriptor: &'a str,
    pub(super) email_builtins: Option<&'a [&'a str]>,
}

impl LowerMode<'_> {
    fn component_descriptor(self) -> &'static str {
        if self.descriptor == "defineEmail" {
            "defineEmail"
        } else {
            "defineComponent"
        }
    }
}

/// Lower the `render` function of a TSX component into an Insular HTML template.
pub fn lower_template(source: &str, path: &Path) -> Result<String, TsxError> {
    lower_descriptor_template(source, path, TemplateDescriptor::Component)
}

pub(super) fn lower_template_with(
    source: &str,
    path: &Path,
    mode: LowerMode<'_>,
) -> Result<String, TsxError> {
    super::resolution::validate_source_imports(source, path, None)
        .or_else(ignore_email_specifier(mode))?;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    let options = find_component_options(&parsed.program, path, mode.descriptor)?;
    let helper = mode.descriptor;
    let Some(render_value) = property_value(options, "render") else {
        return Err(TsxError::Template(format!(
            "{}: {helper} requires render",
            path.display()
        )));
    };
    let render_init = match unwrap_expression(render_value) {
        Expression::Identifier(identifier) => {
            variable_initializer(&parsed.program, identifier.name.as_str()).ok_or_else(|| {
                TsxError::Template(format!(
                    "{}: render `{}` not found",
                    path.display(),
                    identifier.name
                ))
            })?
        }
        other => other,
    };
    let body: &ArrowFunctionBody = match unwrap_expression(render_init) {
        Expression::ArrowFunctionExpression(arrow) => &arrow.body,
        _ => {
            return Err(TsxError::Template(format!(
                "{}: render must be a function",
                path.display()
            )));
        }
    };
    let mut locals = collect_json_locals(source, &parsed.program, path)?;
    let imports = collect_component_imports(&parsed.program, path, source, mode)?;
    for (local, component) in &imports {
        locals.insert(format!("{COMPONENT_PREFIX}{local}"), component.tag.clone());
    }
    let return_expression = function_return(body, &mut locals, path)?;
    let rendered = match unwrap_expression(return_expression) {
        Expression::JSXElement(element) => {
            lower_element_with(element, None, &locals, path, source)?
        }
        Expression::JSXFragment(fragment) => lower_fragment(fragment, &locals, path, source)?,
        _ => {
            return Err(TsxError::Template(format!(
                "{}: render must return a JSX element",
                path.display()
            )));
        }
    };
    let mut links = String::new();
    let link_entries = imports
        .values()
        .filter_map(|component| {
            component
                .href
                .as_ref()
                .map(|href| (href.clone(), component.tag.clone()))
        })
        .collect::<BTreeSet<_>>();
    for (href, tag) in link_entries {
        let _ = writeln!(
            links,
            "<link rel=\"insular-import\" href=\"{}\" as=\"{}\" />",
            escape_attribute(&href),
            escape_attribute(&tag)
        );
    }
    Ok(format!("{links}{rendered}"))
}

/// Lower the render function of a TSX component, page, or layout descriptor
/// into an Insular HTML template.
pub(crate) fn lower_descriptor_template(
    source: &str,
    path: &Path,
    descriptor: TemplateDescriptor,
) -> Result<String, TsxError> {
    lower_template_with(
        source,
        path,
        LowerMode {
            descriptor: descriptor.helper(),
            email_builtins: None,
        },
    )
}

fn ignore_email_specifier(mode: LowerMode<'_>) -> impl FnOnce(TsxError) -> Result<(), TsxError> {
    move |error| match error {
        TsxError::Import(message)
            if mode.email_builtins.is_some()
                && message.contains("`@insular/email` is not supported") =>
        {
            Ok(())
        }
        other => Err(other),
    }
}

fn collect_component_imports(
    program: &oxc_ast::ast::Program<'_>,
    path: &Path,
    source: &str,
    mode: LowerMode<'_>,
) -> Result<BTreeMap<String, ComponentImport>, TsxError> {
    let mut imports = BTreeMap::new();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        let specifier = literal_text(&import.source);
        if specifier == "@insular/runtime" {
            collect_runtime_motion_imports(import, source, &mut imports);
            continue;
        }
        if specifier == "@insular/email" {
            collect_email_imports(
                import,
                source,
                path,
                mode.email_builtins.unwrap_or(&[]),
                &mut imports,
            )?;
            continue;
        }
        if !(specifier.starts_with("./") || specifier.starts_with("../"))
            || specifier.ends_with(".json")
        {
            continue;
        }
        let Some(specifiers) = &import.specifiers else {
            continue;
        };
        let Some(component) =
            resolve_component_import(path, &specifier, mode.component_descriptor())?
        else {
            continue;
        };
        for item in specifiers {
            if let ImportDeclarationSpecifier::ImportDefaultSpecifier(default) = item {
                let mut entry = component.clone();
                if specifier.ends_with(".md") || specifier.ends_with(".mdx") {
                    entry.tag = default.local.name.to_string().to_ascii_lowercase();
                }
                imports.insert(default.local.name.to_string(), entry);
            }
        }
    }
    Ok(imports)
}

fn collect_email_imports(
    import: &oxc_ast::ast::ImportDeclaration<'_>,
    source: &str,
    path: &Path,
    builtins: &[&str],
    imports: &mut BTreeMap<String, ComponentImport>,
) -> Result<(), TsxError> {
    let Some(specifiers) = &import.specifiers else {
        return Ok(());
    };
    for item in specifiers {
        let ImportDeclarationSpecifier::ImportSpecifier(named) = item else {
            continue;
        };
        let imported = match &named.imported {
            ModuleExportName::StringLiteral(literal) => literal_text(literal),
            _ => source[named.imported.span().start as usize..named.imported.span().end as usize]
                .trim()
                .to_string(),
        };
        if imported == "defineEmail" {
            continue;
        }
        let Some(tag) = builtins
            .iter()
            .copied()
            .find(|tag| super::email::builtin_export_name(tag) == imported)
        else {
            return Err(TsxError::Template(format!(
                "{}: `{imported}` is not exported from `@insular/email`",
                path.display()
            )));
        };
        imports.insert(
            named.local.name.to_string(),
            ComponentImport {
                tag: tag.to_string(),
                href: None,
            },
        );
    }
    Ok(())
}

fn collect_runtime_motion_imports(
    import: &oxc_ast::ast::ImportDeclaration<'_>,
    source: &str,
    imports: &mut BTreeMap<String, ComponentImport>,
) {
    let Some(specifiers) = &import.specifiers else {
        return;
    };
    for item in specifiers {
        let ImportDeclarationSpecifier::ImportSpecifier(named) = item else {
            continue;
        };
        let imported = match &named.imported {
            ModuleExportName::StringLiteral(literal) => literal_text(literal),
            _ => source[named.imported.span().start as usize..named.imported.span().end as usize]
                .trim()
                .to_string(),
        };
        if imported == "Motion" {
            imports.insert(
                named.local.name.to_string(),
                ComponentImport {
                    tag: "motion".to_string(),
                    href: Some("insular:motion".to_string()),
                },
            );
        }
    }
}

fn resolve_component_import(
    path: &Path,
    specifier: &str,
    descriptor: &str,
) -> Result<Option<ComponentImport>, TsxError> {
    let parent = path.parent().unwrap_or(Path::new(""));
    if is_markup_component_specifier(specifier) {
        let resolved = parent.join(specifier);
        if !resolved.is_file() {
            return Ok(None);
        }
        let tag = resolved
            .file_stem()
            .and_then(|stem| stem.to_str())
            .map(str::to_lowercase)
            .unwrap_or_default();
        return Ok(Some(ComponentImport {
            tag,
            href: Some(specifier.to_string()),
        }));
    }
    let is_explicit = specifier.ends_with(".tsx");
    if !is_explicit {
        let candidate = parent.join(format!("{specifier}.tsx"));
        if !candidate.is_file() {
            return Ok(None);
        }
        let source = std::fs::read_to_string(&candidate).map_err(|error| {
            TsxError::Io(format!(
                "cannot read component import `{}`: {error}",
                candidate.display()
            ))
        })?;
        let manifest = super::manifest::extract_manifest_for(&source, &candidate, descriptor)?;
        return Ok(Some(ComponentImport {
            tag: manifest.name,
            href: Some(format!("{specifier}.tsx")),
        }));
    }
    let resolved = parent.join(specifier);
    if !resolved.is_file() {
        return Ok(None);
    }
    let source = std::fs::read_to_string(&resolved).map_err(|error| {
        TsxError::Io(format!(
            "cannot read component import `{}`: {error}",
            resolved.display()
        ))
    })?;
    let manifest = super::manifest::extract_manifest_for(&source, &resolved, descriptor)?;
    Ok(Some(ComponentImport {
        tag: manifest.name,
        href: Some(specifier.to_string()),
    }))
}

fn is_markup_component_specifier(specifier: &str) -> bool {
    specifier.ends_with(".html") || specifier.ends_with(".md") || specifier.ends_with(".mdx")
}

fn lower_fragment(
    fragment: &oxc_ast::ast::JSXFragment<'_>,
    locals: &Locals,
    path: &Path,
    source: &str,
) -> Result<String, TsxError> {
    let mut output = String::new();
    for child in &fragment.children {
        output.push_str(&lower_child(child, locals, path, source)?);
    }
    Ok(output)
}

fn find_component_options<'a>(
    program: &'a oxc_ast::ast::Program<'a>,
    path: &Path,
    descriptor: &str,
) -> Result<&'a ObjectExpression<'a>, TsxError> {
    let allow_default = descriptor != "defineComponent" && descriptor != "defineEmail";
    match super::manifest::find_exported_call(program, descriptor, allow_default) {
        Ok(call) => Ok(call.options),
        Err(error) => {
            let message = error.to_string();
            let mut core = message
                .strip_prefix("TSX manifest error: ")
                .unwrap_or(&message)
                .to_string();
            if !allow_default && core.starts_with(&format!("no exported {descriptor} descriptor")) {
                core = format!("no exported {descriptor} component found");
            }
            Err(TsxError::Template(format!("{}: {core}", path.display())))
        }
    }
}

fn function_return<'a>(
    body: &'a ArrowFunctionBody<'a>,
    locals: &mut Locals,
    path: &Path,
) -> Result<&'a Expression<'a>, TsxError> {
    let body = match body {
        ArrowFunctionBody::FunctionBody(body) => body,
        other => return Ok(other.to_expression()),
    };
    let mut result: Option<&'a Expression<'a>> = None;
    for statement in &body.statements {
        match statement {
            Statement::VariableDeclaration(declaration) => {
                for declarator in &declaration.declarations {
                    let BindingPattern::BindingIdentifier(identifier) = &declarator.id else {
                        continue;
                    };
                    let Some(init) = &declarator.init else {
                        continue;
                    };
                    let lowered = lower_expression(init, locals, path)?;
                    locals.insert(identifier.name.to_string(), lowered);
                }
            }
            Statement::ReturnStatement(return_statement) => {
                let Some(argument) = &return_statement.argument else {
                    return Err(TsxError::Template(format!(
                        "{}: render return is empty",
                        path.display()
                    )));
                };
                result = Some(argument);
            }
            Statement::ExpressionStatement(expression_statement) => {
                result = Some(&expression_statement.expression);
            }
            other => {
                return Err(TsxError::Template(format!(
                    "{}: unsupported render statement: {other:?}",
                    path.display()
                )));
            }
        }
    }
    result.ok_or_else(|| {
        TsxError::Template(format!("{}: render does not return JSX", path.display()))
    })
}

const JSON_MARKER: &str = "\u{1e}json:";

fn collect_json_locals(
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    path: &Path,
) -> Result<Locals, TsxError> {
    let mut locals = Locals::new();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        let specifier = literal_text(&import.source);
        if !specifier.ends_with(".json") {
            continue;
        }
        let json_path = path.parent().unwrap_or(Path::new("")).join(&specifier);
        let raw = std::fs::read_to_string(&json_path).map_err(|error| {
            TsxError::Io(format!(
                "cannot read JSON import `{}`: {error}",
                json_path.display()
            ))
        })?;
        let value = insular_core::json::decode(&raw).map_err(|error| {
            TsxError::Template(format!(
                "{}: invalid JSON import `{specifier}`: {error}",
                path.display()
            ))
        })?;
        if let Some(specifiers) = &import.specifiers {
            for item in specifiers {
                match item {
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                        locals.insert(default.local.name.to_string(), encode_json_local(&value));
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                        locals.insert(namespace.local.name.to_string(), encode_json_local(&value));
                    }
                    ImportDeclarationSpecifier::ImportSpecifier(named) => {
                        let imported = match &named.imported {
                            ModuleExportName::StringLiteral(literal) => literal_text(literal),
                            _ => source[named.imported.span().start as usize
                                ..named.imported.span().end as usize]
                                .trim()
                                .to_string(),
                        };
                        let insular_core::Value::Map(map) = &value else {
                            return Err(TsxError::Template(format!(
                                "{}: JSON import `{specifier}` has no export `{imported}`",
                                path.display()
                            )));
                        };
                        let Some(field) = map.get(&imported) else {
                            return Err(TsxError::Template(format!(
                                "{}: JSON import `{specifier}` has no export `{imported}`",
                                path.display()
                            )));
                        };
                        locals.insert(named.local.name.to_string(), encode_json_local(field));
                    }
                }
            }
        }
    }
    Ok(locals)
}

fn encode_json_local(value: &insular_core::Value) -> String {
    format!("{JSON_MARKER}{}", insular_core::json::encode(value))
}

fn decode_json_local(value: &str) -> Option<insular_core::Value> {
    let raw = value.strip_prefix(JSON_MARKER)?;
    insular_core::json::decode(raw).ok()
}

fn resolve_json_value(expression: &Expression<'_>, locals: &Locals) -> Option<insular_core::Value> {
    match unwrap_expression(expression) {
        Expression::Identifier(identifier) => locals
            .get(identifier.name.as_str())
            .and_then(|value| decode_json_local(value)),
        Expression::StaticMemberExpression(member) => {
            let value = resolve_json_value(&member.object, locals)?;
            let insular_core::Value::Map(map) = value else {
                return None;
            };
            map.get(member.property.name.as_str()).cloned()
        }
        _ => None,
    }
}

fn json_value_expression(value: &insular_core::Value) -> Result<String, TsxError> {
    match value {
        insular_core::Value::Null => Ok("null".to_string()),
        insular_core::Value::Bool(flag) => Ok(flag.to_string()),
        insular_core::Value::Int(number) => Ok(number.to_string()),
        insular_core::Value::Float(number) => Ok(number.to_string()),
        insular_core::Value::Str(text) => Ok(single_quoted(text.as_ref())),
        insular_core::Value::List(_) | insular_core::Value::Map(_) => Err(TsxError::Template(
            "JSON arrays/objects are not supported directly in template expressions".to_string(),
        )),
    }
}

fn local_expression(name: &str, locals: &Locals, path: &Path) -> Result<String, TsxError> {
    if let Some(value) = locals.get(name) {
        if let Some(json) = decode_json_local(value) {
            return json_value_expression(&json);
        }
        return Ok(value.clone());
    }
    let _ = path;
    Ok(name.to_string())
}

fn lower_element_with(
    element: &JSXElement<'_>,
    directive: Option<(&str, String)>,
    locals: &Locals,
    path: &Path,
    source: &str,
) -> Result<String, TsxError> {
    let tag = element_name(&element.opening_element.name, locals, path)?;
    let mut attributes = String::new();
    if let Some((name, value)) = directive {
        if value.is_empty() {
            let _ = write!(attributes, " {name}");
        } else {
            let _ = write!(attributes, " {name}=\"{value}\"");
        }
    }
    for item in &element.opening_element.attributes {
        let JSXAttributeItem::Attribute(attribute) = item else {
            return Err(TsxError::Template(format!(
                "{}: spread attributes are not supported",
                path.display()
            )));
        };
        let JSXAttributeName::Identifier(name) = &attribute.name else {
            return Err(TsxError::Template(format!(
                "{}: namespaced attributes are not supported",
                path.display()
            )));
        };
        if name.name == "key" {
            continue;
        }
        if name.name == "style" && style_collection_value(attribute.value.as_ref(), locals, path) {
            let (line, column) = source_position(source, attribute.span.start as usize);
            return Err(TsxError::Template(format!(
                "{}:{line}:{column}: `style` objects are not supported in TSX templates; arrays and conditional values that may evaluate to objects are rejected too; use design tokens, classes, or motion instead",
                path.display()
            )));
        }
        match &attribute.value {
            None => {
                let _ = write!(attributes, " {}", name.name);
            }
            Some(JSXAttributeValue::StringLiteral(literal)) => {
                let attribute_name = if name.name == "island" {
                    ":island".to_string()
                } else {
                    name.name.to_string()
                };
                let _ = write!(
                    attributes,
                    " {}=\"{}\"",
                    attribute_name,
                    escape_attribute(&literal_text(literal))
                );
            }
            Some(JSXAttributeValue::ExpressionContainer(container)) => {
                if let Some(rendered) =
                    lower_special_attribute(name.name.as_str(), &container.expression)?
                {
                    attributes.push_str(&rendered);
                    continue;
                }
                reject_unsupported_special_attribute(
                    name.name.as_str(),
                    &container.expression,
                    path,
                )?;
                attributes.push_str(&lower_attribute_expression(
                    name.name.as_str(),
                    &container.expression,
                    locals,
                    path,
                )?);
            }
            Some(_) => {
                return Err(TsxError::Template(format!(
                    "{}: unsupported attribute value for `{}`",
                    path.display(),
                    name.name
                )));
            }
        }
    }
    let mut children = String::new();
    for child in &element.children {
        children.push_str(&lower_child(child, locals, path, source)?);
    }
    if is_void(tag.as_str()) {
        return Ok(format!("<{tag}{attributes}>"));
    }
    Ok(format!("<{tag}{attributes}>{children}</{tag}>"))
}

fn lower_special_attribute(
    name: &str,
    expression: &JSXExpression<'_>,
) -> Result<Option<String>, TsxError> {
    if name == "class" {
        let JSXExpression::ArrayExpression(array) = expression else {
            return Ok(None);
        };
        let mut classes = Vec::new();
        for element in &array.elements {
            let oxc_ast::ast::ArrayExpressionElement::StringLiteral(literal) = element else {
                return Ok(None);
            };
            classes.push(literal_text(literal));
        }
        return Ok(Some(format!(
            " class=\"{}\"",
            escape_attribute(&classes.join(" "))
        )));
    }
    if name != "salt" && name != "bridge" {
        return Ok(None);
    }
    let JSXExpression::ObjectExpression(object) = expression else {
        return Ok(None);
    };
    if name == "bridge" {
        let mut fields = Vec::new();
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return Ok(None);
            };
            let Some(key) = property_key_name(&property.key) else {
                return Ok(None);
            };
            let Some(value) = literal_json_value(&property.value)? else {
                return Ok(None);
            };
            fields.push(format!("{}:{}", json_string(&key), value));
        }
        return Ok(Some(format!(
            " data-insular-bridge-link='{{{}}}'",
            fields.join(",")
        )));
    }
    let mut rendered = String::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return Ok(None);
        };
        let Some(event) = property_key_name(&property.key) else {
            return Ok(None);
        };
        let spec = match &property.value {
            Expression::StringLiteral(action) => {
                format!("{{\"a\":[{}]}}", json_string(&literal_text(action)))
            }
            Expression::ObjectExpression(action) => {
                let mut action_name = None;
                let mut action_arg = None;
                for inner in &action.properties {
                    let ObjectPropertyKind::ObjectProperty(inner) = inner else {
                        continue;
                    };
                    let Some(key) = property_key_name(&inner.key) else {
                        continue;
                    };
                    if key == "click" {
                        if let Expression::StringLiteral(value) = &inner.value {
                            action_name = Some(literal_text(value));
                        }
                    } else if key == "arg" {
                        action_arg = literal_json_value(&inner.value)?;
                    }
                }
                let Some(action_name) = action_name else {
                    return Ok(None);
                };
                match action_arg {
                    Some(arg) => format!("{{\"a\":[{} ,{}]}}", json_string(&action_name), arg),
                    None => format!("{{\"a\":[{}]}}", json_string(&action_name)),
                }
            }
            _ => return Ok(None),
        };
        let _ = write!(
            rendered,
            " data-insular-salt-{}='{}'",
            escape_single_quote(&event),
            spec
        );
    }
    Ok(Some(rendered))
}

fn property_key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        PropertyKey::StaticStringLiteral(literal) => Some(literal_text(literal)),
        _ => None,
    }
}

fn literal_json_value(expression: &Expression<'_>) -> Result<Option<String>, TsxError> {
    match unwrap_expression(expression) {
        Expression::StringLiteral(literal) => Ok(Some(json_string(&literal_text(literal)))),
        Expression::NumericLiteral(literal) => Ok(Some(literal.value.to_string())),
        Expression::BooleanLiteral(literal) => Ok(Some(literal.value.to_string())),
        Expression::NullLiteral(_) => Ok(Some("null".to_string())),
        Expression::ObjectExpression(object) => {
            let mut fields = Vec::new();
            for property in &object.properties {
                let ObjectPropertyKind::ObjectProperty(property) = property else {
                    return Ok(None);
                };
                let Some(key) = property_key_name(&property.key) else {
                    return Ok(None);
                };
                let Some(value) = literal_json_value(&property.value)? else {
                    return Ok(None);
                };
                fields.push(format!("{}:{}", json_string(&key), value));
            }
            Ok(Some(format!("{{{}}}", fields.join(","))))
        }
        Expression::Identifier(identifier) => Ok(Some(json_string(identifier.name.as_str()))),
        _ => Ok(None),
    }
}

fn json_string(value: &str) -> String {
    let mut out = String::from("\"");
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '&' => out.push_str("&amp;"),
            '\'' => out.push_str("&#39;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn escape_single_quote(value: &str) -> String {
    value.replace('&', "&amp;").replace('\'', "&#39;")
}

fn lower_attribute_expression(
    name: &str,
    expression: &JSXExpression<'_>,
    locals: &Locals,
    path: &Path,
) -> Result<String, TsxError> {
    match expression {
        JSXExpression::StringLiteral(literal) => Ok(format!(
            " {name}=\"{}\"",
            escape_attribute(&literal_text(literal))
        )),
        JSXExpression::NumericLiteral(literal) => Ok(format!(" {name}=\"{}\"", literal.value)),
        JSXExpression::BooleanLiteral(literal) => {
            if literal.value {
                Ok(format!(" {name}"))
            } else {
                Ok(String::new())
            }
        }
        JSXExpression::NullLiteral(_) => Ok(String::new()),
        JSXExpression::TemplateLiteral(template) => Ok(format!(
            " {name}=\"{}\"",
            lower_template_literal(template, locals, path, escape_attribute)?
        )),
        _ => {
            let lowered = lower_jsx_expression(expression, locals, path)?;
            Ok(format!(" {name}=\"{{{{ {lowered} }}}}\""))
        }
    }
}

fn lower_child(
    child: &JSXChild<'_>,
    locals: &Locals,
    path: &Path,
    source: &str,
) -> Result<String, TsxError> {
    match child {
        JSXChild::Text(text) => Ok(escape_text(&normalize_jsx_text(text.value.as_str()))),
        JSXChild::Element(element) => lower_element_with(element, None, locals, path, source),
        JSXChild::Fragment(fragment) => lower_fragment(fragment, locals, path, source),
        JSXChild::Spread(_) => Err(TsxError::Template(format!(
            "{}: JSX spread children are not supported",
            path.display()
        ))),
        JSXChild::ExpressionContainer(container) => {
            lower_child_expression(container, locals, path, source)
        }
    }
}

fn lower_child_expression(
    container: &JSXExpressionContainer<'_>,
    locals: &Locals,
    path: &Path,
    source: &str,
) -> Result<String, TsxError> {
    match &container.expression {
        JSXExpression::EmptyExpression(_) => Ok(String::new()),
        JSXExpression::NullLiteral(_) => Ok(String::new()),
        JSXExpression::BooleanLiteral(literal) if !literal.value => Ok(String::new()),
        JSXExpression::StringLiteral(literal) => Ok(escape_text(&literal_text(literal))),
        JSXExpression::ConditionalExpression(conditional) => {
            lower_conditional_child(conditional, locals, path, source)
        }
        JSXExpression::LogicalExpression(logical) if logical.operator == LogicalOperator::And => {
            lower_and_child(logical, locals, path, source)
        }
        JSXExpression::CallExpression(call) => lower_map_call(call, locals, path, source),
        JSXExpression::TemplateLiteral(template) => {
            lower_template_literal(template, locals, path, escape_text)
        }
        other => {
            let lowered = lower_jsx_expression(other, locals, path)?;
            Ok(format!("{{{{ {lowered} }}}}"))
        }
    }
}

#[derive(Clone, Copy)]
enum ChildKind {
    Element,
    NullOrFalse,
    Text,
}

fn child_kind(expression: &Expression<'_>) -> ChildKind {
    match unwrap_expression(expression) {
        Expression::JSXElement(_) => ChildKind::Element,
        Expression::NullLiteral(_) => ChildKind::NullOrFalse,
        Expression::BooleanLiteral(literal) if !literal.value => ChildKind::NullOrFalse,
        _ => ChildKind::Text,
    }
}

fn lower_conditional_child(
    conditional: &oxc_ast::ast::ConditionalExpression<'_>,
    locals: &Locals,
    path: &Path,
    source: &str,
) -> Result<String, TsxError> {
    let consequent = child_kind(&conditional.consequent);
    let alternate = child_kind(&conditional.alternate);
    let has_text = matches!(consequent, ChildKind::Text) || matches!(alternate, ChildKind::Text);
    let has_element =
        matches!(consequent, ChildKind::Element) || matches!(alternate, ChildKind::Element);

    if has_text && has_element {
        return Err(TsxError::Template(format!(
            "{}: conditional branch must be a JSX element or null",
            path.display()
        )));
    }

    if has_text {
        return lower_text_conditional(conditional, locals, path);
    }

    lower_element_conditional(conditional, locals, path, source)
}

fn lower_text_conditional(
    conditional: &oxc_ast::ast::ConditionalExpression<'_>,
    locals: &Locals,
    path: &Path,
) -> Result<String, TsxError> {
    let test = lower_expression(&conditional.test, locals, path)?;
    let consequent = lower_expression(&conditional.consequent, locals, path)?;
    let alternate = lower_expression(&conditional.alternate, locals, path)?;
    Ok(format!("{{{{ ({test} ? {consequent} : {alternate}) }}}}"))
}

fn lower_element_conditional(
    conditional: &oxc_ast::ast::ConditionalExpression<'_>,
    locals: &Locals,
    path: &Path,
    source: &str,
) -> Result<String, TsxError> {
    let condition = lower_expression(&conditional.test, locals, path)?;
    let consequent = element_branch(&conditional.consequent);
    let alternate = element_branch(&conditional.alternate);
    match (consequent, alternate) {
        (Some(c), Some(a)) => Ok(format!(
            "{}{}",
            lower_element_with(c, Some((":if", condition)), locals, path, source)?,
            lower_element_with(a, Some((":else", String::new())), locals, path, source)?
        )),
        (Some(c), None) => lower_element_with(c, Some((":if", condition)), locals, path, source),
        (None, Some(a)) => lower_element_with(
            a,
            Some((":if", format!("!({condition})"))),
            locals,
            path,
            source,
        ),
        (None, None) => Ok(String::new()),
    }
}

fn element_branch<'a>(expression: &'a Expression<'a>) -> Option<&'a JSXElement<'a>> {
    match unwrap_expression(expression) {
        Expression::JSXElement(element) => Some(element),
        _ => None,
    }
}

fn lower_and_child(
    logical: &oxc_ast::ast::LogicalExpression<'_>,
    locals: &Locals,
    path: &Path,
    source: &str,
) -> Result<String, TsxError> {
    let condition = lower_expression(&logical.left, locals, path)?;
    match unwrap_expression(&logical.right) {
        Expression::JSXElement(element) => {
            lower_element_with(element, Some((":if", condition)), locals, path, source)
        }
        Expression::NullLiteral(_) => Ok(String::new()),
        Expression::BooleanLiteral(literal) if !literal.value => Ok(String::new()),
        _ => {
            let right = lower_expression(&logical.right, locals, path)?;
            Ok(format!("{{{{ ({condition} ? {right} : null) }}}}"))
        }
    }
}

fn lower_map_call(
    call: &oxc_ast::ast::CallExpression<'_>,
    locals: &Locals,
    path: &Path,
    source: &str,
) -> Result<String, TsxError> {
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return Err(TsxError::Template(format!(
            "{}: only .map() calls are supported in JSX children",
            path.display()
        )));
    };
    if member.property.name != "map" {
        return Err(TsxError::Template(format!(
            "{}: only .map() calls are supported in JSX children",
            path.display()
        )));
    }
    let collection = lower_expression(&member.object, locals, path)?;
    let Some(Argument::ArrowFunctionExpression(arrow)) = call.arguments.first() else {
        return Err(TsxError::Template(format!(
            "{}: .map() callback must be an arrow function",
            path.display()
        )));
    };
    let mut bindings = Vec::new();
    for parameter in &arrow.params.items {
        let BindingPattern::BindingIdentifier(identifier) = &parameter.pattern else {
            return Err(TsxError::Template(format!(
                "{}: .map() parameters must be identifiers",
                path.display()
            )));
        };
        bindings.push(identifier.name.to_string());
    }
    if bindings.is_empty() {
        return Err(TsxError::Template(format!(
            "{}: .map() callback must accept the item parameter",
            path.display()
        )));
    }
    let mut scoped = locals.clone();
    for binding in &bindings {
        scoped.insert(binding.clone(), binding.clone());
    }
    let expression = arrow_expression(arrow)?;
    let Expression::JSXElement(element) = unwrap_expression(expression) else {
        return Err(TsxError::Template(format!(
            "{}: .map() must return JSX",
            path.display()
        )));
    };
    let each = if bindings.len() >= 2 {
        format!("({}, {}) in {}", bindings[0], bindings[1], collection)
    } else {
        format!("{} in {}", bindings[0], collection)
    };
    lower_element_with(element, Some((":each", each)), &scoped, path, source)
}

fn arrow_expression<'a>(
    arrow: &'a ArrowFunctionExpression<'a>,
) -> Result<&'a Expression<'a>, TsxError> {
    let body = match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => body,
        other => return Ok(other.to_expression()),
    };
    let mut found = None;
    for statement in &body.statements {
        match statement {
            Statement::ReturnStatement(return_statement) => {
                let Some(argument) = &return_statement.argument else {
                    continue;
                };
                found = Some(argument);
                break;
            }
            Statement::ExpressionStatement(expression_statement) => {
                found = Some(&expression_statement.expression);
                break;
            }
            _ => {}
        }
    }
    found.ok_or_else(|| TsxError::Template("arrow body does not return".to_string()))
}

fn lower_jsx_expression(
    expression: &JSXExpression<'_>,
    locals: &Locals,
    path: &Path,
) -> Result<String, TsxError> {
    lower_expression(expression.to_expression(), locals, path)
}

fn lower_expression(
    expression: &Expression<'_>,
    locals: &Locals,
    path: &Path,
) -> Result<String, TsxError> {
    match unwrap_expression(expression) {
        Expression::StringLiteral(literal) => Ok(single_quoted(&literal_text(literal))),
        Expression::NumericLiteral(literal) => Ok(literal.value.to_string()),
        Expression::BooleanLiteral(literal) => Ok(literal.value.to_string()),
        Expression::NullLiteral(_) => Ok("null".to_string()),
        Expression::Identifier(identifier) => {
            local_expression(identifier.name.as_str(), locals, path)
        }
        Expression::StaticMemberExpression(member) => {
            if let Some(value) =
                resolve_json_value(&member.object, locals).and_then(|value| match &value {
                    insular_core::Value::Map(map) => {
                        map.get(member.property.name.as_str()).cloned()
                    }
                    _ => None,
                })
            {
                return json_value_expression(&value);
            }
            let object = lower_expression(&member.object, locals, path)?;
            if object == "props" {
                Ok(member.property.name.to_string())
            } else {
                Ok(format!("{object}.{}", member.property.name))
            }
        }
        Expression::BinaryExpression(binary) => {
            let left = lower_expression(&binary.left, locals, path)?;
            let right = lower_expression(&binary.right, locals, path)?;
            let operator = binary_operator(binary.operator, path)?;
            Ok(format!("({left} {operator} {right})"))
        }
        Expression::LogicalExpression(logical) => {
            let left = lower_expression(&logical.left, locals, path)?;
            let right = lower_expression(&logical.right, locals, path)?;
            let operator = logical_operator(logical.operator);
            Ok(format!("({left} {operator} {right})"))
        }
        Expression::UnaryExpression(unary) => {
            let argument = lower_expression(&unary.argument, locals, path)?;
            unary_operator(unary.operator, &argument, path)
        }
        Expression::ConditionalExpression(conditional) => {
            let test = lower_expression(&conditional.test, locals, path)?;
            let consequent = lower_expression(&conditional.consequent, locals, path)?;
            let alternate = lower_expression(&conditional.alternate, locals, path)?;
            Ok(format!("({test} ? {consequent} : {alternate})"))
        }
        Expression::ArrayExpression(array) => {
            let mut items = Vec::with_capacity(array.elements.len());
            for element in &array.elements {
                let Some(item) = element.as_expression() else {
                    return Err(TsxError::Template(format!(
                        "{}: spread elements and holes are not supported in template array literals",
                        path.display()
                    )));
                };
                items.push(lower_expression(item, locals, path)?);
            }
            Ok(format!("[{}]", items.join(", ")))
        }
        Expression::ObjectExpression(object) => lower_object_expression(object, locals, path),
        other => Err(TsxError::Template(format!(
            "{}: unsupported template expression: {other:?}",
            path.display()
        ))),
    }
}

fn lower_object_expression(
    object: &ObjectExpression<'_>,
    locals: &Locals,
    path: &Path,
) -> Result<String, TsxError> {
    let mut entries = BTreeMap::new();
    for property in &object.properties {
        let property = match property {
            ObjectPropertyKind::ObjectProperty(property) => property,
            ObjectPropertyKind::SpreadProperty(_) => {
                return Err(TsxError::Template(format!(
                    "{}: object spread properties are not supported in template expressions",
                    path.display()
                )));
            }
            ObjectPropertyKind::MethodProperty(_) => {
                return Err(TsxError::Template(format!(
                    "{}: object methods and accessors are not supported in template expressions",
                    path.display()
                )));
            }
        };
        if property.key.is_computed() {
            return Err(TsxError::Template(format!(
                "{}: object keys must be identifiers, strings, or numbers",
                path.display()
            )));
        }
        let Some(key) = object_literal_key(&property.key) else {
            return Err(TsxError::Template(format!(
                "{}: object keys must be identifiers, strings, or numbers",
                path.display()
            )));
        };
        let value = lower_expression(&property.value, locals, path)?;
        entries.insert(key, value);
    }
    let rendered = entries
        .iter()
        .map(|(key, value)| format!("{}: {value}", single_quoted(key)))
        .collect::<Vec<_>>()
        .join(", ");
    Ok(format!("{{ {rendered} }}"))
}

fn object_literal_key(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        PropertyKey::StaticStringLiteral(literal) => Some(literal_text(literal)),
        PropertyKey::StaticNumericLiteral(literal) => Some(literal.value.to_string()),
        _ => None,
    }
}

fn style_collection_value(
    value: Option<&JSXAttributeValue<'_>>,
    locals: &Locals,
    path: &Path,
) -> bool {
    let Some(JSXAttributeValue::ExpressionContainer(container)) = value else {
        return false;
    };
    let Ok(lowered) = lower_expression(container.expression.to_expression(), locals, path) else {
        return false;
    };
    lowered_expression_may_be_collection(&lowered)
}

fn lowered_expression_may_be_collection(lowered: &str) -> bool {
    match insular_core::expr::parse(lowered) {
        Ok(expr) => expression_may_be_collection(&expr),
        Err(_) => true,
    }
}

fn expression_may_be_collection(expr: &insular_core::expr::Expr) -> bool {
    use insular_core::expr::Expr;

    match expr {
        Expr::Object(_) | Expr::Array(_) => true,
        Expr::Conditional {
            consequent,
            alternate,
            ..
        } => expression_may_be_collection(consequent) || expression_may_be_collection(alternate),
        Expr::And(left, right) | Expr::Or(left, right) | Expr::Coalesce(left, right) => {
            expression_may_be_collection(left) || expression_may_be_collection(right)
        }
        _ => false,
    }
}

fn is_object_expression(expression: &JSXExpression<'_>) -> bool {
    expression
        .as_expression()
        .is_some_and(|inner| matches!(unwrap_expression(inner), Expression::ObjectExpression(_)))
}

fn reject_unsupported_special_attribute(
    name: &str,
    expression: &JSXExpression<'_>,
    path: &Path,
) -> Result<(), TsxError> {
    if (name == "salt" || name == "bridge") && is_object_expression(expression) {
        return Err(TsxError::Template(format!(
            "{}: unsupported `{name}` attribute object",
            path.display()
        )));
    }
    Ok(())
}

pub(super) fn source_position(source: &str, offset: usize) -> (usize, usize) {
    let mut line = 1;
    let mut column = 1;
    let mut position = 0;
    for ch in source.chars() {
        if position >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
        position += ch.len_utf8();
    }
    (line, column)
}

fn binary_operator(operator: BinaryOperator, path: &Path) -> Result<&'static str, TsxError> {
    match operator {
        BinaryOperator::Equality | BinaryOperator::StrictEquality => Ok("=="),
        BinaryOperator::Inequality | BinaryOperator::StrictInequality => Ok("!="),
        BinaryOperator::LessThan => Ok("<"),
        BinaryOperator::LessEqualThan => Ok("<="),
        BinaryOperator::GreaterThan => Ok(">"),
        BinaryOperator::GreaterEqualThan => Ok(">="),
        _ => Err(TsxError::Template(format!(
            "{}: unsupported binary operator in template expression",
            path.display()
        ))),
    }
}

fn logical_operator(operator: LogicalOperator) -> &'static str {
    match operator {
        LogicalOperator::And => "&&",
        LogicalOperator::Or => "||",
        _ => "??",
    }
}

fn unary_operator(
    operator: UnaryOperator,
    argument: &str,
    path: &Path,
) -> Result<String, TsxError> {
    match operator {
        UnaryOperator::LogicalNot => Ok(format!("!({argument})")),
        UnaryOperator::UnaryNegation => Ok(format!("-({argument})")),
        _ => Err(TsxError::Template(format!(
            "{}: unsupported unary operator in template expression",
            path.display()
        ))),
    }
}

fn element_name(
    name: &JSXElementName<'_>,
    locals: &Locals,
    path: &Path,
) -> Result<String, TsxError> {
    match name {
        JSXElementName::Identifier(identifier) => Ok(identifier.name.to_string()),
        JSXElementName::IdentifierReference(identifier) => locals
            .get(&format!("{COMPONENT_PREFIX}{}", identifier.name))
            .cloned()
            .ok_or_else(|| {
                TsxError::Template(format!(
                    "{}: component tag `<{}>` is not imported",
                    path.display(),
                    identifier.name
                ))
            }),
        _ => Err(TsxError::Template(format!(
            "{}: unsupported JSX element name",
            path.display()
        ))),
    }
}

fn property_value<'a>(object: &'a ObjectExpression<'a>, name: &str) -> Option<&'a Expression<'a>> {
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

fn property_key(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        PropertyKey::StaticStringLiteral(literal) => Some(literal_text(literal)),
        _ => None,
    }
}

fn variable_initializer<'a>(
    program: &'a oxc_ast::ast::Program<'a>,
    name: &str,
) -> Option<&'a Expression<'a>> {
    for statement in &program.body {
        let Statement::VariableDeclaration(declaration) = statement else {
            continue;
        };
        for declarator in &declaration.declarations {
            let BindingPattern::BindingIdentifier(identifier) = &declarator.id else {
                continue;
            };
            if identifier.name == name {
                return declarator.init.as_ref();
            }
        }
    }
    None
}

fn unwrap_expression<'a>(mut expression: &'a Expression<'a>) -> &'a Expression<'a> {
    loop {
        match expression {
            Expression::TSSatisfiesExpression(inner) => expression = &inner.expression,
            Expression::TSAsExpression(inner) => expression = &inner.expression,
            Expression::ParenthesizedExpression(inner) => expression = &inner.expression,
            _ => return expression,
        }
    }
}

fn normalize_jsx_text(text: &str) -> String {
    if !text.contains('\n') {
        return text.to_string();
    }
    let lines: Vec<String> = text
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect();
    lines.join(" ")
}

fn lower_template_literal(
    template: &oxc_ast::ast::TemplateLiteral<'_>,
    locals: &Locals,
    path: &Path,
    escape: fn(&str) -> String,
) -> Result<String, TsxError> {
    let mut output = String::new();
    for (index, quasi) in template.quasis.iter().enumerate() {
        output.push_str(&escape(&template_value_text(&quasi.value)));
        if let Some(expression) = template.expressions.get(index) {
            let lowered = lower_expression(expression, locals, path)?;
            output.push_str(&format!("{{{{ {lowered} }}}}"));
        }
    }
    Ok(output)
}

fn escape_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('{', "&#123;")
        .replace('}', "&#125;")
}

fn escape_attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('{', "&#123;")
        .replace('}', "&#125;")
}

fn single_quoted(value: &str) -> String {
    let mut out = String::from("'");
    for character in value.chars() {
        match character {
            '\'' => out.push_str("\\'"),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('\'');
    out
}

fn is_void(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}
