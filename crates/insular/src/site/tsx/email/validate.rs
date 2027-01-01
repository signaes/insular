//! AST validation for the email-safe TSX subset.
//!
//! Email templates are static: controls, scripts, islands, salt/bridge
//! bindings, runtime imports and other browser-only constructs are rejected
//! with located diagnostics before lowering.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use oxc_ast::ast::{
    Argument, ArrayExpressionElement, ArrowFunctionBody, Expression, ImportDeclaration,
    ImportDeclarationSpecifier, JSXAttributeItem, JSXAttributeName, JSXChild, JSXElement,
    JSXElementName, ModuleExportName, ObjectExpression, ObjectPropertyKind, Program, PropertyKey,
    Statement,
};
use oxc_span::GetSpan;

use crate::site::text::literal_text;
use insular_core::Diagnostic;

use super::super::TsxError;

/// Email authoring specifier.
pub(super) const EMAIL_SPECIFIER: &str = "@insular/email";

/// One resolved local `.tsx` component import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LocalImport {
    /// Resolved source path.
    pub(super) path: PathBuf,
    /// Byte offset of the import declaration.
    pub(super) offset: usize,
}

/// Validation result: diagnostics plus local component imports to compile.
pub(super) struct Validation {
    pub(super) diagnostics: Vec<Diagnostic>,
    pub(super) imports: Vec<LocalImport>,
}

struct Bindings {
    builtin_locals: BTreeSet<String>,
    component_locals: BTreeSet<String>,
}

const FORBIDDEN_TAGS: &[&str] = &[
    "applet", "audio", "base", "button", "canvas", "dialog", "embed", "fieldset", "form", "frame",
    "frameset", "iframe", "input", "label", "legend", "link", "math", "menu", "meta", "meter",
    "noscript", "object", "optgroup", "option", "output", "param", "progress", "script", "select",
    "source", "style", "svg", "textarea", "track", "video",
];

const SAFE_HTML_TAGS: &[&str] = &[
    "a",
    "abbr",
    "address",
    "article",
    "aside",
    "b",
    "bdi",
    "bdo",
    "blockquote",
    "body",
    "br",
    "caption",
    "cite",
    "code",
    "col",
    "colgroup",
    "dd",
    "del",
    "div",
    "dl",
    "dt",
    "em",
    "figcaption",
    "figure",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "i",
    "img",
    "ins",
    "kbd",
    "li",
    "main",
    "mark",
    "nav",
    "ol",
    "p",
    "pre",
    "q",
    "rp",
    "rt",
    "ruby",
    "s",
    "samp",
    "small",
    "span",
    "strong",
    "sub",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "time",
    "title",
    "tr",
    "u",
    "ul",
    "var",
    "wbr",
];

pub(super) fn validate(
    source: &str,
    program: &Program<'_>,
    path: &Path,
    builtins: &[&str],
) -> Validation {
    let mut diagnostics = Vec::new();
    let mut imports = Vec::new();
    let bindings = validate_imports(
        source,
        program,
        path,
        builtins,
        &mut diagnostics,
        &mut imports,
    );
    validate_program_statements(source, program, path, &mut diagnostics);
    match super::super::manifest::find_descriptor_for(program, "defineEmail") {
        Ok((_export, options)) => {
            validate_options(source, options, path, &mut diagnostics);
            validate_render(
                source,
                options,
                program,
                path,
                builtins,
                &bindings,
                &mut diagnostics,
            );
        }
        Err(error) => diagnostics.push(diag(path, source, 0, core_tsx_error(&error))),
    }

    Validation {
        diagnostics,
        imports,
    }
}

fn core_tsx_error(error: &TsxError) -> String {
    let message = error.to_string();
    message
        .strip_prefix("TSX manifest error: ")
        .unwrap_or(&message)
        .to_string()
}

fn diag(path: &Path, source: &str, offset: usize, message: impl Into<String>) -> Diagnostic {
    let (line, column) = crate::runtime::markdown::line_column_at(source, offset);
    Diagnostic::new(path, line, column, message)
}

fn validate_program_statements(
    source: &str,
    program: &Program<'_>,
    path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for statement in &program.body {
        match statement {
            Statement::ExportFromDeclaration(export) => {
                diagnostics.push(diag(
                    path,
                    source,
                    export.span.start as usize,
                    "re-exports are not supported in email TSX",
                ));
            }
            Statement::ExportAllDeclaration(export) => {
                diagnostics.push(diag(
                    path,
                    source,
                    export.span.start as usize,
                    "re-exports are not supported in email TSX",
                ));
            }
            _ => {}
        }
    }
}

fn validate_imports(
    source: &str,
    program: &Program<'_>,
    path: &Path,
    builtins: &[&str],
    diagnostics: &mut Vec<Diagnostic>,
    imports: &mut Vec<LocalImport>,
) -> Bindings {
    let mut bindings = Bindings {
        builtin_locals: BTreeSet::new(),
        component_locals: BTreeSet::new(),
    };
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        let specifier = literal_text(&import.source);
        if specifier == EMAIL_SPECIFIER {
            validate_email_import(
                source,
                import,
                path,
                builtins,
                &mut bindings.builtin_locals,
                diagnostics,
            );
            continue;
        }
        if is_relative(&specifier) {
            validate_relative_import(
                source,
                import,
                path,
                diagnostics,
                imports,
                &mut bindings.component_locals,
            );
            continue;
        }
        diagnostics.push(diag(
            path,
            source,
            import.span.start as usize,
            non_relative_message(&specifier),
        ));
    }
    bindings
}

fn is_relative(specifier: &str) -> bool {
    specifier.starts_with("./") || specifier.starts_with("../")
}

fn non_relative_message(specifier: &str) -> String {
    if specifier.starts_with("@insular/") {
        return format!(
            "`{specifier}` is not supported in email TSX; only `{EMAIL_SPECIFIER}` and relative `.tsx`, `.html` or `.json` imports are allowed"
        );
    }

    if has_node_modules(specifier) {
        return format!("`{specifier}` imports from node_modules, which is not supported");
    }

    if is_absolute_or_url(specifier) {
        return format!(
            "`{specifier}` is not allowed in email TSX; imports must be relative, `{EMAIL_SPECIFIER}`, or a declared JSON import"
        );
    }

    format!("`{specifier}` is not allowed in email TSX; bare package specifiers are not supported")
}

fn has_node_modules(specifier: &str) -> bool {
    specifier
        .split('/')
        .any(|segment| segment.eq_ignore_ascii_case("node_modules"))
}

fn is_absolute_or_url(specifier: &str) -> bool {
    specifier.starts_with('/')
        || specifier.starts_with("file:")
        || specifier.starts_with("http:")
        || specifier.starts_with("https:")
        || specifier.starts_with("data:")
        || specifier.starts_with("node:")
}

fn validate_email_import(
    source: &str,
    import: &ImportDeclaration<'_>,
    path: &Path,
    builtins: &[&str],
    builtin_locals: &mut BTreeSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(specifiers) = &import.specifiers else {
        diagnostics.push(diag(
            path,
            source,
            import.span.start as usize,
            format!(
                "`{EMAIL_SPECIFIER}` import must name `defineEmail` or a built-in email component"
            ),
        ));
        return;
    };
    for item in specifiers {
        match item {
            ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                diagnostics.push(diag(
                    path,
                    source,
                    default.span.start as usize,
                    format!("default import from `{EMAIL_SPECIFIER}` is not supported"),
                ));
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                diagnostics.push(diag(
                    path,
                    source,
                    namespace.span.start as usize,
                    format!("namespace import from `{EMAIL_SPECIFIER}` is not supported"),
                ));
            }
            ImportDeclarationSpecifier::ImportSpecifier(named) => {
                let imported = export_name(named, source);
                if imported == "defineEmail" {
                    continue;
                }
                if super::is_builtin_export(&imported, builtins) {
                    builtin_locals.insert(named.local.name.to_string());
                    continue;
                }
                diagnostics.push(diag(
                    path,
                    source,
                    named.span.start as usize,
                    format!("`{imported}` is not exported from `{EMAIL_SPECIFIER}`"),
                ));
            }
        }
    }
}

fn export_name(named: &oxc_ast::ast::ImportSpecifier<'_>, source: &str) -> String {
    match &named.imported {
        ModuleExportName::StringLiteral(literal) => literal_text(literal),
        _ => {
            let span = named.imported.span();
            source[span.start as usize..span.end as usize]
                .trim()
                .to_string()
        }
    }
}

fn validate_relative_import(
    source: &str,
    import: &ImportDeclaration<'_>,
    path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
    imports: &mut Vec<LocalImport>,
    component_locals: &mut BTreeSet<String>,
) {
    let specifier = literal_text(&import.source);
    let offset = import.span.start as usize;
    if has_node_modules(&specifier) {
        diagnostics.push(diag(
            path,
            source,
            offset,
            format!(
                "`{specifier}` resolves inside node_modules; node_modules imports are not supported"
            ),
        ));
        return;
    }
    if specifier.ends_with(".json") {
        validate_json_import(source, import, path, diagnostics);
        return;
    }
    let (resolved, is_tsx) = match resolve_local_component(path, &specifier) {
        Some(found) => found,
        None => {
            diagnostics.push(diag(
                path,
                source,
                offset,
                format!(
                    "`{specifier}` is not supported in email TSX; relative imports must be .tsx, .html, or .json"
                ),
            ));
            return;
        }
    };
    if !resolved.is_file() {
        diagnostics.push(diag(
            path,
            source,
            offset,
            format!(
                "cannot resolve relative import `{specifier}` from `{}`",
                path.display()
            ),
        ));
        return;
    }
    if import.import_kind.is_type() {
        diagnostics.push(diag(
            path,
            source,
            offset,
            format!("type-only component import `{specifier}` is not supported in email TSX"),
        ));
        return;
    }
    let Some(specifiers) = &import.specifiers else {
        diagnostics.push(diag(
            path,
            source,
            offset,
            format!("component import `{specifier}` must use a default import"),
        ));
        return;
    };
    for item in specifiers {
        match item {
            ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                component_locals.insert(default.local.name.to_string());
            }
            _ => diagnostics.push(diag(
                path,
                source,
                item.span().start as usize,
                format!("component import `{specifier}` must use a default import"),
            )),
        }
    }
    if is_tsx {
        imports.push(LocalImport {
            path: resolved,
            offset,
        });
    }
}

fn resolve_local_component(path: &Path, specifier: &str) -> Option<(PathBuf, bool)> {
    let parent = path.parent().unwrap_or(Path::new(""));
    if specifier.ends_with(".tsx") {
        return Some((parent.join(specifier), true));
    }
    if specifier.ends_with(".html") {
        return Some((parent.join(specifier), false));
    }
    if has_extension(specifier) {
        return None;
    }
    Some((parent.join(format!("{specifier}.tsx")), true))
}

fn has_extension(specifier: &str) -> bool {
    let last = specifier.rsplit('/').next().unwrap_or(specifier);
    last.rfind('.')
        .is_some_and(|dot| dot > 0 && last[dot + 1..].chars().all(|c| c.is_ascii_alphanumeric()))
}

fn validate_json_import(
    source: &str,
    import: &ImportDeclaration<'_>,
    path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let specifier = literal_text(&import.source);
    let json_path = path.parent().unwrap_or(Path::new("")).join(&specifier);
    let offset = import.span.start as usize;
    let raw = match std::fs::read_to_string(&json_path) {
        Ok(raw) => raw,
        Err(error) => {
            diagnostics.push(diag(
                path,
                source,
                offset,
                format!("cannot read JSON import `{}`: {error}", json_path.display()),
            ));
            return;
        }
    };
    if let Err(error) = insular_core::json::decode(&raw) {
        diagnostics.push(diag(
            path,
            source,
            offset,
            format!("invalid JSON import `{specifier}`: {error}"),
        ));
    }
}

fn validate_options(
    source: &str,
    options: &ObjectExpression<'_>,
    path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut has_name = false;
    for property in &options.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            diagnostics.push(diag(
                path,
                source,
                property.span().start as usize,
                "spread properties are not supported in defineEmail options",
            ));
            continue;
        };
        let Some(key) = property_key(&property.key) else {
            diagnostics.push(diag(
                path,
                source,
                property.key.span().start as usize,
                "unsupported defineEmail option key",
            ));
            continue;
        };
        let offset = property.key.span().start as usize;
        match key.as_str() {
            "name" => {
                has_name = true;
                match unwrap(&property.value) {
                    Expression::StringLiteral(literal) => {
                        let name = literal_text(literal);
                        if !valid_email_name(&name) {
                            diagnostics.push(diag(
                                path,
                                source,
                                property.value.span().start as usize,
                                format!(
                                    "component name `{name}` must use lowercase letters, digits and hyphens"
                                ),
                            ));
                        }
                    }
                    _ => diagnostics.push(diag(
                        path,
                        source,
                        property.value.span().start as usize,
                        "defineEmail requires a static string name",
                    )),
                }
            }
            "render" => {}
            "state" | "transitions" | "lifecycle" | "events" => diagnostics.push(diag(
                path,
                source,
                offset,
                format!("email TSX does not support `{key}`; email templates are static"),
            )),
            _ => diagnostics.push(diag(
                path,
                source,
                offset,
                format!("unknown defineEmail option `{key}`"),
            )),
        }
    }
    if !has_name {
        diagnostics.push(diag(
            path,
            source,
            options.span.start as usize,
            "defineEmail requires a static name",
        ));
    }
}

fn valid_email_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn property_key(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        PropertyKey::StaticStringLiteral(literal) => Some(literal_text(literal)),
        _ => None,
    }
}

fn validate_render(
    source: &str,
    options: &ObjectExpression<'_>,
    program: &Program<'_>,
    path: &Path,
    builtins: &[&str],
    bindings: &Bindings,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(render_value) = property_value(options, "render") else {
        diagnostics.push(diag(
            path,
            source,
            options.span.start as usize,
            "defineEmail requires render",
        ));
        return;
    };
    let initializer = match unwrap(render_value) {
        Expression::Identifier(identifier) => {
            match super::super::manifest::variable_initializer(program, identifier.name.as_str()) {
                Some(initializer) => initializer,
                None => {
                    diagnostics.push(diag(
                        path,
                        source,
                        render_value.span().start as usize,
                        format!("render `{}` not found", identifier.name),
                    ));
                    return;
                }
            }
        }
        other => other,
    };
    let Expression::ArrowFunctionExpression(arrow) = unwrap(initializer) else {
        diagnostics.push(diag(
            path,
            source,
            render_value.span().start as usize,
            "render must be a function",
        ));
        return;
    };
    let mut elements = Vec::new();
    match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => {
            for statement in &body.statements {
                collect_statement_jsx(statement, &mut elements);
            }
        }
        other => collect_jsx_expression(other.to_expression(), &mut elements),
    }
    for element in elements {
        check_element(source, element, path, builtins, bindings, diagnostics);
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

fn unwrap<'a>(mut expression: &'a Expression<'a>) -> &'a Expression<'a> {
    loop {
        match expression {
            Expression::TSSatisfiesExpression(inner) => expression = &inner.expression,
            Expression::TSAsExpression(inner) => expression = &inner.expression,
            Expression::ParenthesizedExpression(inner) => expression = &inner.expression,
            _ => return expression,
        }
    }
}

fn collect_statement_jsx<'a>(statement: &'a Statement<'a>, out: &mut Vec<&'a JSXElement<'a>>) {
    match statement {
        Statement::ReturnStatement(returned) => {
            if let Some(argument) = &returned.argument {
                collect_jsx_expression(argument, out);
            }
        }
        Statement::ExpressionStatement(expression) => {
            collect_jsx_expression(&expression.expression, out);
        }
        Statement::VariableDeclaration(declaration) => {
            for declarator in &declaration.declarations {
                if let Some(initializer) = &declarator.init {
                    collect_jsx_expression(initializer, out);
                }
            }
        }
        _ => {}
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
                let Argument::ArrowFunctionExpression(arrow) = argument else {
                    continue;
                };
                match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => {
                        for statement in &body.statements {
                            collect_statement_jsx(statement, out);
                        }
                    }
                    other => collect_jsx_expression(other.to_expression(), out),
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
            JSXChild::ExpressionContainer(container) => {
                if let Some(expression) = container.expression.as_expression() {
                    collect_jsx_expression(expression, out);
                }
            }
            JSXChild::Text(_) | JSXChild::Spread(_) => {}
        }
    }
}

fn check_element(
    source: &str,
    element: &JSXElement<'_>,
    path: &Path,
    builtins: &[&str],
    bindings: &Bindings,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let name = &element.opening_element.name;
    match name {
        JSXElementName::Identifier(identifier) => {
            let tag = identifier.name.as_str();
            if !is_allowed_tag(tag, builtins, bindings) {
                check_tag_name(
                    source,
                    tag,
                    path,
                    identifier.span.start as usize,
                    diagnostics,
                );
            }
        }
        JSXElementName::IdentifierReference(identifier) => {
            let local = identifier.name.as_str();
            if !bindings.builtin_locals.contains(local)
                && !bindings.component_locals.contains(local)
            {
                diagnostics.push(diag(
                    path,
                    source,
                    identifier.span.start as usize,
                    format!("component tag `<{local}>` is not imported"),
                ));
            }
        }
        other => diagnostics.push(diag(
            path,
            source,
            other.span().start as usize,
            "unsupported JSX element name in email TSX",
        )),
    }
    check_attributes(source, element, path, diagnostics);
}

fn is_allowed_tag(tag: &str, builtins: &[&str], bindings: &Bindings) -> bool {
    tag == "slot"
        || tag == "template"
        || builtins.contains(&tag)
        || bindings.builtin_locals.contains(tag)
        || SAFE_HTML_TAGS.contains(&tag)
}

fn check_tag_name(
    source: &str,
    tag: &str,
    path: &Path,
    offset: usize,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if FORBIDDEN_TAGS.contains(&tag) {
        diagnostics.push(diag(
            path,
            source,
            offset,
            format!(
                "`<{tag}>` is not allowed in email TSX; email clients do not support this element"
            ),
        ));
        return;
    }
    if tag.starts_with("email-") {
        diagnostics.push(diag(
            path,
            source,
            offset,
            format!("unknown email component `<{tag}>`"),
        ));
        return;
    }
    diagnostics.push(diag(
        path,
        source,
        offset,
        format!("tag `<{tag}>` is not supported in email TSX"),
    ));
}

fn check_attributes(
    source: &str,
    element: &JSXElement<'_>,
    path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for item in &element.opening_element.attributes {
        match item {
            JSXAttributeItem::SpreadAttribute(spread) => diagnostics.push(diag(
                path,
                source,
                spread.span.start as usize,
                "spread attributes are not supported in email TSX",
            )),
            JSXAttributeItem::Attribute(attribute) => {
                let JSXAttributeName::Identifier(name) = &attribute.name else {
                    diagnostics.push(diag(
                        path,
                        source,
                        attribute.name.span().start as usize,
                        "namespaced attributes are not supported in email TSX",
                    ));
                    continue;
                };
                check_attribute_name(
                    source,
                    name.name.as_str(),
                    name.span.start as usize,
                    path,
                    diagnostics,
                );
            }
        }
    }
}

fn check_attribute_name(
    source: &str,
    name: &str,
    offset: usize,
    path: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let message = if name == "island" {
        Some("islands are not supported in email TSX")
    } else if name == "salt" {
        Some("salt bindings are not supported in email TSX")
    } else if name == "bridge" {
        Some("bridge bindings are not supported in email TSX")
    } else if name.starts_with("data-insular-") {
        Some("insular runtime attributes are not supported in email TSX")
    } else if is_event_handler(name) {
        Some("event handler attributes are not supported in email TSX")
    } else {
        None
    };
    if let Some(message) = message {
        diagnostics.push(diag(path, source, offset, message));
    }
}

fn is_event_handler(name: &str) -> bool {
    name.strip_prefix("on")
        .and_then(|rest| rest.chars().next())
        .is_some_and(|c| c.is_ascii_alphabetic())
}
