//! Spike lowerer: TSX/TS -> JS with oxc (no Node, no tsc).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    CallExpression, Expression, IdentifierReference, ImportOrExportKind, JSXAttribute,
    JSXAttributeName, JSXAttributeValue, JSXExpression, MemberExpression,
    NewExpression, ObjectExpression, PropertyKey,
};
use std::collections::BTreeSet;
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;
use oxc_codegen::{Codegen, CodegenOptions};
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{JsxOptions, JsxRuntime, Module, TransformOptions, Transformer};

fn compile(source: &str, path: &Path) -> Result<String, String> {
    let allocator = Allocator::default();
    let source_type = if path.extension().and_then(|e| e.to_str()) == Some("tsx") {
        SourceType::tsx()
    } else {
        SourceType::ts()
    };
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if !parsed.errors.is_empty() {
        return Err(format!("parse: {:?}", parsed.errors));
    }
    let mut program = parsed.program;
    let scoping = SemanticBuilder::new()
        .build(&program)
        .semantic
        .into_scoping();
    let mut options = TransformOptions::default();
    options.jsx = JsxOptions {
        runtime: JsxRuntime::Classic,
        pragma: Some("h".to_string()),
        pragma_frag: Some("h".to_string()),
        ..JsxOptions::default()
    };
    options.env.module = Module::CommonJS;
    let ret = Transformer::new(&allocator, path, &options).build_with_scoping(scoping, &mut program);
    if !ret.errors.is_empty() {
        return Err(format!("transform: {:?}", ret.errors));
    }
    let options = CodegenOptions {
        indent_char: oxc_codegen::IndentChar::Space,
        indent_width: 2,
        ..CodegenOptions::default()
    };
    let code = Codegen::new().with_options(options).build(&program).code;
    Ok(rewrite_relative_imports(&code))
}

const NODE_BUILTINS: &[&str] = &[
    "assert", "async_hooks", "buffer", "child_process", "cluster", "console", "crypto",
    "dgram", "diagnostics_channel", "dns", "domain", "events", "fs", "http", "http2",
    "https", "inspector", "module", "net", "os", "path", "perf_hooks", "process",
    "punycode", "querystring", "readline", "repl", "stream", "string_decoder", "sys",
    "timers", "tls", "trace_events", "tty", "url", "util", "v8", "vm", "wasi",
    "worker_threads", "zlib",
];

fn check_imports(source: &str, path: &Path) -> Result<Vec<String>, String> {
    let allocator = Allocator::default();
    let ext = path.extension().and_then(|e| e.to_str());
    let source_type = if ext == Some("tsx") || ext == Some("jsx") {
        SourceType::tsx()
    } else {
        SourceType::ts()
    };
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if !parsed.errors.is_empty() {
        return Err(format!("parse: {:?}", parsed.errors));
    }
    let mut imports = Vec::new();
    let mut errors = Vec::new();
    for statement in &parsed.program.body {
        let oxc_ast::ast::Statement::ImportDeclaration(decl) = statement else {
            continue;
        };
        if decl.import_kind == ImportOrExportKind::Type {
            continue;
        }
        let specifier = decl.source.value.as_str();
        imports.push(specifier.to_string());
        let bare = specifier.strip_prefix("node:").unwrap_or(specifier);
        let root = bare.split('/').next().unwrap_or(bare);
        if specifier.starts_with("node:") || NODE_BUILTINS.contains(&root) {
            errors.push(format!(
                "{}: Node built-in import {specifier:?} is not browser-safe for components",
                path.display()
            ));
        }
        if decl.specifiers.is_none() {
            errors.push(format!(
                "{}: side-effect-only import {specifier:?} is not allowed in components",
                path.display()
            ));
        }
    }
    if errors.is_empty() {
        Ok(imports)
    } else {
        Err(errors.join("\n"))
    }
}


fn rewrite_relative_imports(code: &str) -> String {
    let mut out = String::with_capacity(code.len() + 32);
    let mut rest = code;
    while let Some(index) = rest.find("from \"") {
        let (before, after_marker) = rest.split_at(index);
        out.push_str(before);
        out.push_str("from \"");
        let after = &after_marker[6..];
        if let Some(end) = after.find('"') {
            let specifier = &after[..end];
            let rewritten = if specifier.starts_with("./") || specifier.starts_with("../") {
                if specifier.ends_with(".html") {
                    format!("{specifier}.js")
                } else {
                    let last = specifier.rsplit('/').next().unwrap_or(specifier);
                    if last.contains('.') {
                        specifier.to_string()
                    } else {
                        format!("{specifier}.js")
                    }
                }
            } else {
                specifier.to_string()
            };
            out.push_str(&rewritten);
            out.push('"');
            rest = &after[end + 1..];
        } else {
            out.push_str(after);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}


struct PurityChecker<'a> {
    path: &'a str,
    errors: Vec<String>,
}

impl<'a> PurityChecker<'a> {
    fn flag(&mut self, message: String) {
        self.errors.push(format!("{}: {message}", self.path));
    }

    fn member_chain(member: &oxc_ast::ast::StaticMemberExpression<'_>) -> Option<String> {
        let mut parts = vec![member.property.name.to_string()];
        let mut current = &member.object;
        loop {
            match current {
                Expression::Identifier(ident) => {
                    parts.push(ident.name.to_string());
                    break;
                }
                Expression::StaticMemberExpression(nested) => {
                    parts.push(nested.property.name.to_string());
                    current = &nested.object;
                }
                _ => return None,
            }
        }
        parts.reverse();
        Some(parts.join("."))
    }
}

impl<'a> Visit<'a> for PurityChecker<'a> {
    fn visit_member_expression(&mut self, it: &MemberExpression<'a>) {
        if let MemberExpression::StaticMemberExpression(member) = it {
            if let Some(chain) = Self::member_chain(member) {
                for banned in [
                    "Math.random",
                    "Date.now",
                    "performance.now",
                    "process.env",
                    "Deno.env",
                    "crypto.randomUUID",
                    "crypto.getRandomValues",
                ] {
                    if chain == banned {
                        self.flag(format!("non-deterministic access `{chain}` is not allowed in components"));
                    }
                }
            }
            let prop = member.property.name.as_str();
            if matches!(prop, "toLocaleString" | "toLocaleDateString" | "toLocaleTimeString" | "localeCompare") {
                self.flag(format!("locale-dependent `{prop}` is not allowed in components; pass formatted values as props"));
            }
        }
        walk::walk_member_expression(self, it);
    }

    fn visit_new_expression(&mut self, it: &NewExpression<'a>) {
        if let Expression::Identifier(ident) = &it.callee {
            if ident.name == "Date" && it.arguments.is_empty() {
                self.flag("non-deterministic `new Date()` without explicit timestamp is not allowed".to_string());
            }
        }
        walk::walk_new_expression(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if let Expression::Identifier(ident) = &it.callee {
            if matches!(ident.name.as_str(), "fetch" | "setTimeout" | "setInterval") {
                self.flag(format!("impure call `{}()` is not allowed in components", ident.name));
            }
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        if matches!(it.name.as_str(), "process" | "Deno" | "Intl" | "performance" | "navigator" | "window" | "document" | "crypto") {
            self.flag(format!(
                "environment/locale global `{}` is not allowed in components; pass values as props or fixtures",
                it.name
            ));
        }
        walk::walk_identifier_reference(self, it);
    }
}

fn check_purity(source: &str, path: &Path) -> Result<(), String> {
    let allocator = Allocator::default();
    let ext = path.extension().and_then(|e| e.to_str());
    let source_type = if ext == Some("tsx") || ext == Some("jsx") {
        SourceType::tsx()
    } else {
        SourceType::ts()
    };
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if !parsed.errors.is_empty() {
        return Err(format!("parse: {:?}", parsed.errors));
    }
    let mut checker = PurityChecker { path: &path.display().to_string(), errors: Vec::new() };
    checker.visit_program(&parsed.program);
    if checker.errors.is_empty() { Ok(()) } else { Err(checker.errors.join("\n")) }
}


fn unwrap_expression<'a>(mut expr: &'a Expression<'a>) -> &'a Expression<'a> {
    loop {
        match expr {
            Expression::TSSatisfiesExpression(inner) => expr = &inner.expression,
            Expression::TSAsExpression(inner) => expr = &inner.expression,
            Expression::ParenthesizedExpression(inner) => expr = &inner.expression,
            _ => return expr,
        }
    }
}

struct ComponentLinter {
    path: String,
    transitions: BTreeSet<String>,
    transition_vars: std::collections::BTreeMap<String, BTreeSet<String>>,
    pending_transition_vars: Vec<String>,
    salt_actions: Vec<(String, String)>,
    errors: Vec<String>,
}

impl ComponentLinter {
    fn key_name(key: &PropertyKey<'_>) -> Option<String> {
        match key {
            PropertyKey::StaticIdentifier(ident) => Some(ident.name.to_string()),
            PropertyKey::StringLiteral(lit) => Some(lit.value.to_string()),
            _ => None,
        }
    }

    fn static_string(expr: &Expression<'_>) -> Option<String> {
        match expr {
            Expression::StringLiteral(lit) => Some(lit.value.to_string()),
            _ => None,
        }
    }

    fn salt_object_literal(&mut self, object: &ObjectExpression<'_>) {
        for property in &object.properties {
            let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(property) = property else {
                continue;
            };
            let Some(event) = Self::key_name(&property.key) else { continue };
            match &property.value {
                Expression::StringLiteral(action) => {
                    self.salt_actions.push((event, action.value.to_string()));
                }
                Expression::ObjectExpression(inner) => {
                    let mut found = None;
                    for nested in &inner.properties {
                        let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(nested) = nested else { continue };
                        if let Some(key) = Self::key_name(&nested.key) {
                            if key == "click" || key == "submit" {
                                if let Some(action) = Self::static_string(&nested.value) {
                                    found = Some(action);
                                }
                            }
                        }
                    }
                    if let Some(action) = found {
                        self.salt_actions.push((event, action));
                    } else {
                        self.errors.push(format!("{}: salt `{event}` binding must name a string action", self.path));
                    }
                }
                _ => self.errors.push(format!(
                    "{}: salt `{event}` binding must be a literal action name",
                    self.path
                )),
            }
        }
    }

    fn check_bridge(&mut self, object: &ObjectExpression<'_>) {
        let mut seen = BTreeSet::new();
        for property in &object.properties {
            let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(property) = property else { continue };
            let Some(key) = Self::key_name(&property.key) else { continue };
            seen.insert(key.clone());
            if !matches!(key.as_str(), "target" | "swap" | "history" | "url") {
                self.errors.push(format!("{}: unknown bridge property `{key}`", self.path));
                continue;
            }
            let value = Self::static_string(&property.value);
            let Some(value) = value else {
                self.errors.push(format!("{}: bridge `{key}` must be a literal string", self.path));
                continue;
            };
            match key.as_str() {
                "target" if value.trim().is_empty() => {
                    self.errors.push(format!("{}: bridge target must not be empty", self.path));
                }
                "swap" if !matches!(value.as_str(), "innerHTML" | "outerHTML" | "morph") => {
                    self.errors.push(format!("{}: unknown bridge swap `{value}`", self.path));
                }
                "history" if !matches!(value.as_str(), "push" | "replace" | "none") => {
                    self.errors.push(format!("{}: unknown bridge history `{value}`", self.path));
                }
                _ => {}
            }
        }
        for required in ["target", "swap", "history"] {
            if !seen.contains(required) {
                self.errors.push(format!("{}: bridge is missing required property `{required}`", self.path));
            }
        }
    }

    fn check_attribute(&mut self, attribute: &JSXAttribute<'_>) {
        let JSXAttributeName::Identifier(name) = &attribute.name else { return };
        let attr_name = name.name.as_str();
        if attr_name != "salt" && attr_name != "bridge" {
            return;
        }
        let Some(JSXAttributeValue::ExpressionContainer(container)) = &attribute.value else {
            self.errors.push(format!("{}: `{attr_name}` must be an object expression", self.path));
            return;
        };
        let JSXExpression::ObjectExpression(object) = &container.expression else {
            self.errors.push(format!("{}: `{attr_name}` must be an object expression", self.path));
            return;
        };
        if attr_name == "salt" {
            self.salt_object_literal(object);
        } else {
            self.check_bridge(object);
        }
    }

    fn finish(&mut self) -> Vec<String> {
        for name in std::mem::take(&mut self.pending_transition_vars) {
            if let Some(keys) = self.transition_vars.get(&name) {
                self.transitions.extend(keys.iter().cloned());
            }
        }
        for (event, action) in &self.salt_actions {
            if !self.transitions.contains(action) {
                let declared = self.transitions.iter().cloned().collect::<Vec<_>>().join(", ");
                self.errors.push(format!(
                    "{}: salt {event} action `{action}` is not declared in transitions ({declared})",
                    self.path
                ));
            }
        }
        std::mem::take(&mut self.errors)
    }
}

fn is_react_hook(name: &str) -> bool {
    matches!(
        name,
        "useState"
            | "useEffect"
            | "useMemo"
            | "useRef"
            | "useCallback"
            | "useContext"
            | "useReducer"
            | "useLayoutEffect"
            | "useImperativeHandle"
            | "useId"
            | "useSyncExternalStore"
    ) || (name.starts_with("use") && name.chars().nth(3).is_some_and(char::is_uppercase))
}

impl<'a> Visit<'a> for ComponentLinter {
    fn visit_variable_declarator(&mut self, it: &oxc_ast::ast::VariableDeclarator<'a>) {
        if let oxc_ast::ast::BindingPatternKind::BindingIdentifier(ident) = &it.id.kind {
            let init = it.init.as_ref().map(unwrap_expression);
            if let Some(Expression::ObjectExpression(object)) = init {
                let mut keys = BTreeSet::new();
                for property in &object.properties {
                    let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(property) = property else { continue };
                    if let Some(key) = ComponentLinter::key_name(&property.key) {
                        keys.insert(key);
                    }
                }
                self.transition_vars.insert(ident.name.to_string(), keys);
            }
        }
        walk::walk_variable_declarator(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if let Expression::Identifier(ident) = &it.callee {
            if is_react_hook(ident.name.as_str()) {
                self.errors.push(format!(
                    "{}: hook `{}` is not allowed in Insular components; use defineComponent transitions/state",
                    self.path, ident.name
                ));
            }
            if ident.name == "defineComponent" {
                if let Some(oxc_ast::ast::Argument::ObjectExpression(options)) = it.arguments.first() {
                    for property in &options.properties {
                        let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(property) = property else { continue };
                        if ComponentLinter::key_name(&property.key).as_deref() == Some("transitions") {
                            match &property.value {
                                Expression::ObjectExpression(transitions) => {
                                    for entry in &transitions.properties {
                                        let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(entry) = entry else { continue };
                                        if let Some(key) = ComponentLinter::key_name(&entry.key) {
                                            self.transitions.insert(key);
                                        }
                                    }
                                }
                                Expression::Identifier(ident) => {
                                    let name = ident.name.to_string();
                                    if let Some(keys) = self.transition_vars.get(&name) {
                                        self.transitions.extend(keys.iter().cloned());
                                    } else {
                                        self.pending_transition_vars.push(name);
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_jsx_attribute(&mut self, it: &JSXAttribute<'a>) {
        self.check_attribute(it);
        walk::walk_jsx_attribute(self, it);
    }
}

fn lint_component(source: &str, path: &Path) -> Result<(), String> {
    let allocator = Allocator::default();
    let ext = path.extension().and_then(|e| e.to_str());
    let source_type = if ext == Some("tsx") || ext == Some("jsx") {
        SourceType::tsx()
    } else {
        SourceType::ts()
    };
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if !parsed.errors.is_empty() {
        return Err(format!("parse: {:?}", parsed.errors));
    }
    let mut linter = ComponentLinter {
        path: path.display().to_string(),
        transitions: BTreeSet::new(),
        transition_vars: std::collections::BTreeMap::new(),
        pending_transition_vars: Vec::new(),
        salt_actions: Vec::new(),
        errors: Vec::new(),
    };
    linter.visit_program(&parsed.program);
    let errors = linter.finish();
    if errors.is_empty() { Ok(()) } else { Err(errors.join("\n")) }
}


fn props_metadata(source: &str, path: &Path) -> Result<String, String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    if !parsed.errors.is_empty() {
        return Err(format!("parse: {:?}", parsed.errors));
    }
    let mut fields: Vec<(String, bool, String)> = Vec::new();
    let mut found = false;
    for statement in &parsed.program.body {
        let oxc_ast::ast::Statement::ExportNamedDeclaration(export) = statement else { continue };
        let Some(oxc_ast::ast::Declaration::TSTypeAliasDeclaration(alias)) = &export.declaration else { continue };
        if alias.id.name != "Props" {
            continue;
        }
        found = true;
        let oxc_ast::ast::TSType::TSTypeLiteral(literal) = &alias.type_annotation else {
            return Err(format!("{}: Props must be an object type literal", path.display()));
        };
        for member in &literal.members {
            let oxc_ast::ast::TSSignature::TSPropertySignature(prop) = member else { continue };
            let name = match &prop.key {
                PropertyKey::StaticIdentifier(ident) => ident.name.to_string(),
                PropertyKey::StringLiteral(lit) => lit.value.to_string(),
                _ => return Err(format!("{}: unsupported prop key", path.display())),
            };
            let type_text = prop
                .type_annotation
                .as_ref()
                .map(|annotation| {
                    let span = annotation.type_annotation.span();
                    source[span.start as usize..span.end as usize].trim().to_string()
                })
                .unwrap_or_else(|| "unknown".to_string());
            fields.push((name, prop.optional, type_text));
        }
    }
    if !found {
        return Err(format!("{}: missing exported `type Props`", path.display()));
    }
    let mut out = String::from("{\"props\":[");
    for (index, (name, optional, type_text)) in fields.iter().enumerate() {
        if index > 0 { out.push(','); }
        let escape = |value: &str| value.replace('\\', "\\\\").replace('"', "\\\"");
        out.push_str(&format!(
            "{{\"name\":\"{}\",\"optional\":{},\"type\":\"{}\"}}",
            escape(name), optional, escape(type_text)
        ));
    }
    out.push_str("]}\n");
    Ok(out)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--props-metadata") {
        let Some(input) = args.get(1) else {
            eprintln!("usage: --props-metadata <types.ts>");
            return ExitCode::from(2);
        };
        let source = match std::fs::read_to_string(input) {
            Ok(source) => source,
            Err(err) => { eprintln!("read {input}: {err}"); return ExitCode::from(1); }
        };
        return match props_metadata(&source, Path::new(input)) {
            Ok(json) => { print!("{json}"); ExitCode::SUCCESS }
            Err(err) => { eprintln!("{err}"); ExitCode::from(1) }
        };
    } else if args.first().map(String::as_str) == Some("--lint-components") {
        let mut failed = false;
        for input in &args[1..] {
            let path = Path::new(input);
            let source = match std::fs::read_to_string(path) {
                Ok(source) => source,
                Err(err) => { eprintln!("error reading {input}: {err}"); return ExitCode::from(1); }
            };
            match lint_component(&source, path) {
                Ok(()) => println!("component lint ok: {input}"),
                Err(err) => { eprintln!("{err}"); failed = true; }
            }
        }
        return if failed { ExitCode::from(1) } else { ExitCode::SUCCESS };
    }
    if args.first().map(String::as_str) == Some("--check-purity") {
        let mut failed = false;
        for input in &args[1..] {
            let path = Path::new(input);
            let source = match std::fs::read_to_string(path) {
                Ok(source) => source,
                Err(err) => { eprintln!("error reading {input}: {err}"); return ExitCode::from(1); }
            };
            match check_purity(&source, path) {
                Ok(()) => println!("pure component: {input}"),
                Err(err) => { eprintln!("{err}"); failed = true; }
            }
        }
        return if failed { ExitCode::from(1) } else { ExitCode::SUCCESS };
    }
    if args.first().map(String::as_str) == Some("--check-imports") {
        let mut failed = false;
        for input in &args[1..] {
            let path = Path::new(input);
            let source = match std::fs::read_to_string(path) {
                Ok(source) => source,
                Err(err) => {
                    eprintln!("error reading {input}: {err}");
                    return ExitCode::from(1);
                }
            };
            match check_imports(&source, path) {
                Ok(imports) => {
                    println!("allowed imports in {input}: {}", imports.join(", "));
                }
                Err(err) => {
                    eprintln!("{err}");
                    failed = true;
                }
            }
        }
        return if failed { ExitCode::from(1) } else { ExitCode::SUCCESS };
    }
    if args.len() < 2 {
        eprintln!("usage: spike-oxc-lower <out_dir> <file>...");
        return ExitCode::from(2);
    }
    let out_dir = PathBuf::from(&args[0]);
    if let Err(err) = std::fs::create_dir_all(&out_dir) {
        eprintln!("error: {err}");
        return ExitCode::from(1);
    }
    for input in &args[1..] {
        let path = Path::new(input);
        let source = match std::fs::read_to_string(path) {
            Ok(source) => source,
            Err(err) => {
                eprintln!("error reading {input}: {err}");
                return ExitCode::from(1);
            }
        };
        match compile(&source, path) {
            Ok(code) => {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("out");
                let out_path = out_dir.join(format!("{stem}.js"));
                if let Err(err) = std::fs::write(&out_path, code) {
                    eprintln!("error writing {}: {err}", out_path.display());
                    return ExitCode::from(1);
                }
                println!("lowered {} -> {}", path.display(), out_path.display());
            }
            Err(err) => {
                eprintln!("error lowering {}: {err}", path.display());
                return ExitCode::from(1);
            }
        }
    }
    ExitCode::SUCCESS
}
