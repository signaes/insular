//! Template analyzer: turns an `mrk-html` parse tree into an analyzed template
//! with resolved imports, validated directives, and classified tags.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::Diagnostic;
use crate::error::TemplateError;
use crate::expr::{Expr, parse as parse_expr};
use crate::template::ast::{
    AnalyzedSlots, AttrChunk, Attribute, ComponentCall, ComponentDef, Directive, Element, Node,
    SaltAction, SaltArg, SaltBinding, Template, TextChunk,
};
use crate::template::render;

/// Resolved global aliases for component imports.
///
/// Keys are the alias names used in `href` attributes; values are absolute
/// component paths resolved by the site loader.
pub type Aliases = BTreeMap<String, PathBuf>;

/// Tag names that are reserved for Insular internals and cannot be used for
/// components or aliases.
const RESERVED_NAMES: &[&str] = &["slot", "template"];

/// Standard HTML element tag names.
///
/// This list is used to reject component and alias names that would collide
/// with built-in HTML elements.
pub const STANDARD_HTML_ELEMENTS: &[&str] = &[
    "a",
    "abbr",
    "address",
    "area",
    "article",
    "aside",
    "audio",
    "b",
    "base",
    "bdi",
    "bdo",
    "blockquote",
    "body",
    "br",
    "button",
    "canvas",
    "caption",
    "cite",
    "code",
    "col",
    "colgroup",
    "data",
    "datalist",
    "dd",
    "del",
    "details",
    "dfn",
    "dialog",
    "div",
    "dl",
    "dt",
    "em",
    "embed",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hgroup",
    "hr",
    "html",
    "i",
    "iframe",
    "img",
    "input",
    "ins",
    "kbd",
    "label",
    "legend",
    "li",
    "link",
    "main",
    "map",
    "mark",
    "math",
    "menu",
    "menuitem",
    "meta",
    "meter",
    "nav",
    "noscript",
    "object",
    "ol",
    "optgroup",
    "option",
    "output",
    "p",
    "param",
    "picture",
    "pre",
    "progress",
    "q",
    "rp",
    "rt",
    "ruby",
    "s",
    "samp",
    "script",
    "search",
    "section",
    "select",
    "slot",
    "small",
    "source",
    "span",
    "strong",
    "style",
    "sub",
    "summary",
    "sup",
    "svg",
    "table",
    "tbody",
    "td",
    "template",
    "textarea",
    "tfoot",
    "th",
    "thead",
    "time",
    "title",
    "tr",
    "track",
    "u",
    "ul",
    "var",
    "video",
    "wbr",
];

/// Validate a user-supplied component tag or alias name.
///
/// The name must be non-empty, must not contain whitespace or path separators,
/// must not start with `insular-`, and must not collide with a reserved name
/// or a standard HTML element.
pub fn validate_tag_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("name must not be empty".to_string());
    }
    if name
        .chars()
        .any(|c| c.is_whitespace() || c == '/' || c == '\\')
    {
        return Err("name must not contain whitespace or path separators".to_string());
    }
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("insular-") {
        return Err("name must not start with `insular-`".to_string());
    }
    if RESERVED_NAMES.contains(&lower.as_str()) {
        return Err(format!("`{name}` is a reserved name"));
    }
    if STANDARD_HTML_ELEMENTS.contains(&lower.as_str()) {
        return Err(format!(
            "`{name}` collides with a standard HTML element; choose a different name"
        ));
    }
    Ok(())
}

/// Default and named slot content extracted from a component invocation.
type SlotContents = (Vec<Node>, BTreeMap<String, Vec<Node>>);

/// Analyzed page template, separating the page body from top-level named
/// slot fillers intended for a layout.
#[derive(Debug, Clone)]
pub struct PageAnalysis {
    /// The page body template, with top-level `<template slot="...">` fillers
    /// removed.
    pub template: crate::Template,

    /// Named slot content extracted from top-level `<template slot="name">`
    /// elements, keyed by slot name.
    pub named_slots: BTreeMap<String, Vec<Node>>,
}

impl PageAnalysis {
    /// Render a named slot filler to `mrk` nodes using the page's props.
    pub fn named_slot_nodes(&self, name: &str, props: &crate::Props) -> Vec<mrk::Node> {
        self.named_slots
            .get(name)
            .map(|nodes| render::render_nodes(nodes, props, &AnalyzedSlots::default()))
            .unwrap_or_default()
    }
}

/// Analyze a template source string.
pub fn analyze(source: &str, origin: &Path) -> Result<Template, TemplateError> {
    analyze_with_aliases(source, origin, &Aliases::new())
}

/// Analyze a template source string with global aliases.
pub fn analyze_with_aliases(
    source: &str,
    origin: &Path,
    aliases: &Aliases,
) -> Result<Template, TemplateError> {
    analyze_with_stack(source, origin, &mut ImportStack::new(), aliases)
}

/// Analyze a page source string.
///
/// Pages may contain top-level `<template slot="name">` elements that fill a
/// layout's named slots. These are extracted into [`PageAnalysis::named_slots`]
/// and are not part of the page body.
pub fn analyze_page(source: &str, origin: &Path) -> Result<PageAnalysis, TemplateError> {
    analyze_page_with_aliases(source, origin, &Aliases::new())
}

/// Analyze a page source string with global aliases.
pub fn analyze_page_with_aliases(
    source: &str,
    origin: &Path,
    aliases: &Aliases,
) -> Result<PageAnalysis, TemplateError> {
    analyze_page_with_stack(source, origin, &mut ImportStack::new(), aliases)
}

fn analyze_page_with_stack(
    source: &str,
    origin: &Path,
    stack: &mut ImportStack,
    aliases: &Aliases,
) -> Result<PageAnalysis, TemplateError> {
    let source_map = mrk_html::SourceMap::new(source);
    let document = mrk_html::parse_document(source).map_err(|err| {
        let span = err.span;
        let (line, column) = source_map.line_column(span.start);
        TemplateError::new(Diagnostic::new(origin, line, column, err.to_string()))
    })?;

    let mut analyzer = Analyzer::new(source, origin, stack, aliases);

    let (imports, content): (Vec<_>, Vec<_>) = document.nodes.iter().cloned().partition(|node| {
        matches!(
            node,
            mrk_html::Node::Element(el) if analyzer.is_import_element(el)
        )
    });

    for import in imports {
        if let mrk_html::Node::Element(el) = import {
            analyzer.register_import(&el)?;
        }
    }

    let mut named_slots: BTreeMap<String, Vec<Node>> = BTreeMap::new();
    let mut body_content: Vec<mrk_html::Node> = Vec::new();

    for node in content {
        if let mrk_html::Node::Element(el) = &node {
            if el.name == "template" {
                if let Some(slot_attr) = el.attributes.iter().find(|a| a.name == "slot") {
                    let name = slot_attr.value.clone().unwrap_or_default();
                    let children = analyzer.analyze_children(&el.children)?;
                    named_slots.insert(name, children);
                    continue;
                }
            }
        }

        body_content.push(node);
    }

    analyzer.roots = analyzer.analyze_children(&body_content)?;
    analyzer.named_slots = named_slots.clone();

    if page_contains_slot(&analyzer.roots)
        || named_slots.values().any(|nodes| page_contains_slot(nodes))
    {
        analyzer.diagnostics.push(Diagnostic::new(
            origin,
            1,
            1,
            "pages cannot contain `<slot>`",
        ));
    }

    if analyzer.diagnostics.is_empty() {
        Ok(PageAnalysis {
            template: crate::Template::from(analyzer.finish()),
            named_slots,
        })
    } else {
        Err(TemplateError {
            diagnostics: analyzer.diagnostics,
        })
    }
}

fn page_contains_slot(nodes: &[Node]) -> bool {
    for node in nodes {
        match node {
            Node::Element(el) if el.name == "slot" => return true,
            Node::Element(el) => {
                if page_contains_slot(&el.children) {
                    return true;
                }
            }
            Node::Component(call) => {
                // Slot definitions inside a component definition are allowed;
                // do not recurse into the component body. Slot content passed
                // to a component is in the page scope, so check it.
                if page_contains_slot(&call.default_slot)
                    || call
                        .named_slots
                        .values()
                        .any(|nodes| page_contains_slot(nodes))
                {
                    return true;
                }
            }
            _ => {}
        }
    }

    false
}

fn analyze_with_stack(
    source: &str,
    origin: &Path,
    stack: &mut ImportStack,
    aliases: &Aliases,
) -> Result<Template, TemplateError> {
    let source_map = mrk_html::SourceMap::new(source);
    let document = mrk_html::parse_document(source).map_err(|err| {
        let span = err.span;
        let (line, column) = source_map.line_column(span.start);
        TemplateError::new(Diagnostic::new(origin, line, column, err.to_string()))
    })?;

    let mut analyzer = Analyzer::new(source, origin, stack, aliases);
    analyzer.analyze_document(&document.nodes)?;

    if analyzer.diagnostics.is_empty() {
        Ok(analyzer.finish())
    } else {
        Err(TemplateError {
            diagnostics: analyzer.diagnostics,
        })
    }
}

/// Tracks the import chain to detect cycles.
#[derive(Debug, Default)]
struct ImportStack {
    paths: Vec<PathBuf>,
}

impl ImportStack {
    fn new() -> Self {
        Self { paths: Vec::new() }
    }

    fn contains(&self, path: &Path) -> bool {
        self.paths.iter().any(|p| p == path)
    }

    fn push(&mut self, path: &Path) {
        self.paths.push(path.to_path_buf());
    }

    fn pop(&mut self) {
        self.paths.pop();
    }
}

/// Directives, salt bindings, and regular attributes extracted from an element.
type ExtractedAttrs = (Vec<Directive>, Vec<SaltBinding>, Vec<Attribute>);

/// Origin location of the first successful import for a tag.
///
/// Used to report both conflicting imports when a duplicate tag is imported.
#[derive(Debug, Clone)]
struct ImportOrigin {
    /// File containing the first import.
    path: PathBuf,

    /// One-based line number of the first import.
    line: usize,

    /// One-based column number of the first import.
    column: usize,
}

struct Analyzer<'a, 's> {
    origin: PathBuf,
    source_map: mrk_html::SourceMap<'a>,
    imports: BTreeMap<String, Rc<ComponentDef>>,
    /// Origin location of the first successful import for each tag.
    import_origins: BTreeMap<String, ImportOrigin>,
    roots: Vec<Node>,
    diagnostics: Vec<Diagnostic>,
    prop_names: Vec<String>,
    named_slots: BTreeMap<String, Vec<Node>>,
    /// Cache for versioned component definitions keyed by (root, version).
    versioned_defs: BTreeMap<(PathBuf, String), Rc<ComponentDef>>,
    /// Import stack for detecting cycles across versioned component loads.
    stack: &'s mut ImportStack,
    /// Global aliases for component imports, resolved to absolute paths.
    aliases: Aliases,
}

/// Tracks whether the current sibling element is part of an `:if`/`:else-if`/`:else` chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BranchState {
    /// No conditional branch is open.
    None,
    /// The previous sibling opened an `:if` branch.
    If,
    /// The previous sibling opened an `:else-if` branch.
    ElseIf,
    /// The previous sibling opened an `:else` branch, which must end the chain.
    Else,
}

impl<'a, 's> Analyzer<'a, 's> {
    fn new(source: &'a str, origin: &Path, stack: &'s mut ImportStack, aliases: &Aliases) -> Self {
        Self {
            origin: origin.to_path_buf(),
            source_map: mrk_html::SourceMap::new(source),
            imports: BTreeMap::new(),
            import_origins: BTreeMap::new(),
            roots: Vec::new(),
            diagnostics: Vec::new(),
            prop_names: Vec::new(),
            named_slots: BTreeMap::new(),
            versioned_defs: BTreeMap::new(),
            stack,
            aliases: aliases.clone(),
        }
    }

    fn finish(mut self) -> Template {
        self.collect_prop_names();

        Template {
            origin: self.origin,
            roots: self.roots,
            imports: self.imports,
            props: self.prop_names,
        }
    }

    fn validate_branch_state(&mut self, node: &Node, state: BranchState) -> BranchState {
        let Node::Element(el) = node else {
            return BranchState::None;
        };

        if el.has_directive("else") {
            if !matches!(state, BranchState::If | BranchState::ElseIf) {
                self.diagnostics
                    .push(self.diagnostic_at_node(node, "`:else` must follow `:if` or `:else-if`"));
            }
            return BranchState::Else;
        }

        if el.has_directive("else-if") {
            if !matches!(state, BranchState::If | BranchState::ElseIf) {
                self.diagnostics.push(
                    self.diagnostic_at_node(node, "`:else-if` must follow `:if` or `:else-if`"),
                );
            }
            return BranchState::ElseIf;
        }

        if el.has_directive("if") {
            return BranchState::If;
        }

        BranchState::None
    }

    fn diagnostic_at_node(&self, node: &Node, message: &str) -> Diagnostic {
        let span = node_span(node);
        let (line, column) = self.source_map.line_column(span.start);
        Diagnostic::new(&self.origin, line, column, message)
    }

    /// Compute the origin location of the current import element.
    fn import_origin(&self, el: &mrk_html::Element) -> ImportOrigin {
        let (line, column) = self.source_map.line_column(el.span.start);
        ImportOrigin {
            path: self.origin.clone(),
            line,
            column,
        }
    }

    /// Report a duplicate import if `tag` has already been registered.
    ///
    /// Returns `true` when a duplicate was found and a diagnostic was emitted.
    fn report_duplicate_import(&mut self, el: &mrk_html::Element, tag: &str) -> bool {
        let Some(first) = self.import_origins.get(tag) else {
            return false;
        };

        let (line, column) = self.source_map.line_column(el.span.start);
        self.diagnostics.push(Diagnostic::new(
            &self.origin,
            line,
            column,
            format!(
                "duplicate import for tag `{tag}`: first imported at {}:{}:{}",
                first.path.display(),
                first.line,
                first.column
            ),
        ));
        true
    }

    fn collect_prop_names(&mut self) {
        let mut seen = BTreeSet::new();
        let mut names = Vec::new();

        self.collect_prop_names_in_nodes(
            &self.roots.clone(),
            &mut seen,
            &mut names,
            &BTreeSet::new(),
        );

        for nodes in self.named_slots.values() {
            self.collect_prop_names_in_nodes(nodes, &mut seen, &mut names, &BTreeSet::new());
        }

        self.prop_names = names;
    }

    fn collect_prop_names_in_nodes(
        &self,
        nodes: &[Node],
        seen: &mut BTreeSet<String>,
        names: &mut Vec<String>,
        locals: &BTreeSet<String>,
    ) {
        for node in nodes {
            self.collect_prop_names_in_node(node, seen, names, locals);
        }
    }

    fn collect_prop_names_in_node(
        &self,
        node: &Node,
        seen: &mut BTreeSet<String>,
        names: &mut Vec<String>,
        locals: &BTreeSet<String>,
    ) {
        match node {
            Node::Text(chunks) => {
                for chunk in chunks {
                    if let TextChunk::Expr(expr) = chunk {
                        self.collect_expr_roots(expr, seen, names, locals);
                    }
                }
            }
            Node::Element(el) => {
                let mut scoped_locals: Option<BTreeSet<String>> = None;

                for directive in &el.directives {
                    match directive {
                        Directive::If(expr) | Directive::ElseIf(expr) | Directive::Html(expr) => {
                            self.collect_expr_roots(expr, seen, names, locals);
                        }
                        Directive::Each {
                            binding,
                            index,
                            expr,
                        } => {
                            self.collect_expr_roots(expr, seen, names, locals);
                            let mut scoped = locals.clone();
                            scoped.insert(binding.clone());
                            if let Some(name) = index {
                                scoped.insert(name.clone());
                            }
                            scoped_locals = Some(scoped);
                        }
                        Directive::Else | Directive::Island(_) | Directive::Version(_) => {}
                    }
                }

                let locals = scoped_locals.as_ref().unwrap_or(locals);

                for attr in &el.attributes {
                    for chunk in &attr.value {
                        if let AttrChunk::Expr(expr) = chunk {
                            self.collect_expr_roots(expr, seen, names, locals);
                        }
                    }
                }

                self.collect_prop_names_in_nodes(&el.children, seen, names, locals);
            }
            Node::Component(call) => {
                let mut scoped_locals: Option<BTreeSet<String>> = None;

                for directive in &call.directives {
                    match directive {
                        Directive::If(expr) | Directive::ElseIf(expr) | Directive::Html(expr) => {
                            self.collect_expr_roots(expr, seen, names, locals);
                        }
                        Directive::Each {
                            binding,
                            index,
                            expr,
                        } => {
                            self.collect_expr_roots(expr, seen, names, locals);
                            let mut scoped = locals.clone();
                            scoped.insert(binding.clone());
                            if let Some(name) = index {
                                scoped.insert(name.clone());
                            }
                            scoped_locals = Some(scoped);
                        }
                        Directive::Else | Directive::Island(_) | Directive::Version(_) => {}
                    }
                }

                let locals = scoped_locals.as_ref().unwrap_or(locals);

                for chunks in call.props.values() {
                    for chunk in chunks {
                        if let AttrChunk::Expr(expr) = chunk {
                            self.collect_expr_roots(expr, seen, names, locals);
                        }
                    }
                }

                for attr in &call.forwarded {
                    for chunk in &attr.value {
                        if let AttrChunk::Expr(expr) = chunk {
                            self.collect_expr_roots(expr, seen, names, locals);
                        }
                    }
                }

                self.collect_prop_names_in_nodes(&call.default_slot, seen, names, locals);
                for slot in call.named_slots.values() {
                    self.collect_prop_names_in_nodes(slot, seen, names, locals);
                }
            }
            Node::Raw(_) | Node::Doctype(_) | Node::Comment(_) => {}
        }
    }

    fn collect_expr_roots(
        &self,
        expr: &Expr,
        seen: &mut BTreeSet<String>,
        names: &mut Vec<String>,
        locals: &BTreeSet<String>,
    ) {
        for name in expr.root_identifiers() {
            if !locals.contains(&name) && seen.insert(name.clone()) {
                names.push(name);
            }
        }
    }

    fn analyze_document(&mut self, nodes: &[mrk_html::Node]) -> Result<(), TemplateError> {
        let (imports, content): (Vec<_>, Vec<_>) = nodes.iter().cloned().partition(|node| {
            matches!(
                node,
                mrk_html::Node::Element(el) if self.is_import_element(el)
            )
        });

        for import in imports {
            if let mrk_html::Node::Element(el) = import {
                if !el.children.is_empty() {
                    self.diagnostics.push(self.diagnostic(
                        &el.span,
                        "imports are void elements and must not have children",
                    ));
                    continue;
                }

                if let Some(rel) = el.attributes.iter().find(|attr| attr.name == "rel") {
                    if let Some(value) = &rel.value {
                        let lower = value.to_ascii_lowercase();
                        if lower.starts_with("insular-import") && !lower.eq("insular-import") {
                            self.diagnostics.push(self.diagnostic(
                                &rel.span,
                                "import `rel` must be exactly `insular-import`",
                            ));
                            continue;
                        }
                    }
                }

                self.register_import(&el)?;
            }
        }

        let analyzed = self.analyze_children(&content)?;
        self.roots = analyzed;

        Ok(())
    }

    fn is_import_element(&self, el: &mrk_html::Element) -> bool {
        el.name == "link"
            && el.attributes.iter().any(|attr| {
                attr.name == "rel"
                    && attr
                        .value
                        .as_ref()
                        .map(|v| v.to_ascii_lowercase().starts_with("insular-import"))
                        .unwrap_or(false)
            })
    }

    fn register_import(&mut self, el: &mrk_html::Element) -> Result<(), TemplateError> {
        let Some(href) = el.attributes.iter().find(|attr| attr.name == "href") else {
            self.diagnostics.push(
                self.diagnostic(&el.name_span, "import is missing required `href` attribute"),
            );
            return Ok(());
        };

        let Some(href) = &href.value else {
            self.diagnostics
                .push(self.diagnostic(&href.name_span, "import `href` must have a value"));
            return Ok(());
        };

        let as_name = el
            .attributes
            .iter()
            .find(|attr| attr.name == "as")
            .and_then(|attr| attr.value.as_deref());

        if let Some(as_name) = as_name {
            if let Err(message) = validate_tag_name(as_name) {
                self.diagnostics.push(self.diagnostic(
                    &el.span,
                    &format!("invalid import name `{as_name}`: {message}"),
                ));
                return Ok(());
            }
        }

        let is_alias = self.aliases.contains_key(href);
        let target = if let Some(aliased) = self.aliases.get(href) {
            aliased.clone()
        } else {
            self.origin.parent().unwrap_or(Path::new("")).join(href)
        };

        if target.is_dir() && target.join("manifest.json").is_file() {
            return self.register_versioned_import(el, &target, as_name, href, is_alias);
        }

        if target.is_dir() {
            let dir_name = target
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            let tag = as_name.map(|a| a.to_ascii_lowercase()).unwrap_or_else(|| {
                if is_alias {
                    href.to_ascii_lowercase()
                } else {
                    dir_name.clone()
                }
            });
            let html_path = target.join(format!("{dir_name}.html"));
            if html_path.is_file() {
                return self.register_directory_import(el, &target, &html_path, &tag);
            }
        }

        self.register_file_import(el, &target, as_name, href, is_alias)
    }

    fn register_versioned_import(
        &mut self,
        el: &mrk_html::Element,
        root: &Path,
        as_name: Option<&str>,
        href: &str,
        is_alias: bool,
    ) -> Result<(), TemplateError> {
        let manifest_path = root.join("manifest.json");

        let (name, version) = match read_manifest(&manifest_path) {
            Ok(pair) => pair,
            Err(message) => {
                self.diagnostics.push(
                    self.diagnostic(&el.span, &format!("invalid component manifest: {message}")),
                );
                return Ok(());
            }
        };

        let tag = as_name.map(|a| a.to_ascii_lowercase()).unwrap_or_else(|| {
            if is_alias {
                href.to_ascii_lowercase()
            } else {
                name.to_ascii_lowercase()
            }
        });

        if self.report_duplicate_import(el, &tag) {
            return Ok(());
        }

        let root_html = root.join(format!("{name}.html"));
        let versioned_html = root
            .join("dist")
            .join(format!("v{version}"))
            .join(format!("{name}.html"));

        let html_path = if root_html.is_file() {
            root_html
        } else if versioned_html.is_file() {
            versioned_html
        } else {
            self.diagnostics.push(self.diagnostic(
                &el.span,
                &format!(
                    "versioned component `{name}` has no template (expected `{name}.html` or `dist/v{version}/{name}.html`)"
                ),
            ));
            return Ok(());
        };

        if self.stack.contains(&html_path) {
            self.diagnostics
                .push(self.diagnostic(&el.span, &format!("cyclic import `{tag}`")));
            return Ok(());
        }

        let source = match std::fs::read_to_string(&html_path) {
            Ok(source) => source,
            Err(err) => {
                self.diagnostics
                    .push(self.diagnostic(&el.span, &format!("cannot read import `{tag}`: {err}")));
                return Ok(());
            }
        };

        self.stack.push(&html_path);
        let template = analyze_with_stack(&source, &html_path, &mut *self.stack, &self.aliases)?;
        self.stack.pop();

        let origin = self.import_origin(el);
        let def = Rc::new(ComponentDef {
            path: html_path,
            tag: tag.clone(),
            template,
            versioned: true,
            root: root.to_path_buf(),
            default_version: Some(version),
        });

        self.imports.insert(tag.clone(), def);
        self.import_origins.insert(tag, origin);
        Ok(())
    }

    fn register_directory_import(
        &mut self,
        el: &mrk_html::Element,
        root: &Path,
        html_path: &Path,
        tag: &str,
    ) -> Result<(), TemplateError> {
        if self.report_duplicate_import(el, tag) {
            return Ok(());
        }

        if self.stack.contains(html_path) {
            self.diagnostics
                .push(self.diagnostic(&el.span, &format!("cyclic import `{tag}`")));
            return Ok(());
        }

        let source = match std::fs::read_to_string(html_path) {
            Ok(source) => source,
            Err(err) => {
                self.diagnostics
                    .push(self.diagnostic(&el.span, &format!("cannot read import `{tag}`: {err}")));
                return Ok(());
            }
        };

        self.stack.push(html_path);
        let template = analyze_with_stack(&source, html_path, &mut *self.stack, &self.aliases)?;
        self.stack.pop();

        let origin = self.import_origin(el);
        let tag = tag.to_string();
        let def = Rc::new(ComponentDef {
            path: html_path.to_path_buf(),
            tag: tag.clone(),
            template,
            versioned: false,
            root: root.to_path_buf(),
            default_version: None,
        });

        self.imports.insert(tag.clone(), def);
        self.import_origins.insert(tag, origin);
        Ok(())
    }

    fn register_file_import(
        &mut self,
        el: &mrk_html::Element,
        resolved: &Path,
        as_name: Option<&str>,
        href: &str,
        is_alias: bool,
    ) -> Result<(), TemplateError> {
        let tag = as_name.map(|a| a.to_ascii_lowercase()).unwrap_or_else(|| {
            if is_alias {
                href.to_ascii_lowercase()
            } else {
                resolved
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_lowercase()
            }
        });

        if self.report_duplicate_import(el, &tag) {
            return Ok(());
        }

        if self.stack.contains(resolved) {
            self.diagnostics
                .push(self.diagnostic(&el.span, &format!("cyclic import `{tag}`")));
            return Ok(());
        }

        let source = match std::fs::read_to_string(resolved) {
            Ok(source) => source,
            Err(err) => {
                self.diagnostics
                    .push(self.diagnostic(&el.span, &format!("cannot read import `{tag}`: {err}")));
                return Ok(());
            }
        };

        self.stack.push(resolved);
        let template = analyze_with_stack(&source, resolved, &mut *self.stack, &self.aliases)?;
        self.stack.pop();

        let origin = self.import_origin(el);
        let root = resolved.parent().unwrap_or(Path::new("")).to_path_buf();
        let def = Rc::new(ComponentDef {
            path: resolved.to_path_buf(),
            tag: tag.clone(),
            template,
            versioned: false,
            root,
            default_version: None,
        });

        self.imports.insert(tag.clone(), def);
        self.import_origins.insert(tag, origin);
        Ok(())
    }

    fn analyze_children(&mut self, nodes: &[mrk_html::Node]) -> Result<Vec<Node>, TemplateError> {
        let mut result = Vec::new();
        let mut branch_state = BranchState::None;

        for node in nodes {
            if let Some(analyzed) = self.analyze_node(node)? {
                let new_state = self.validate_branch_state(&analyzed, branch_state);
                if new_state != BranchState::None {
                    branch_state = new_state;
                } else if !is_whitespace_text(&analyzed) {
                    branch_state = BranchState::None;
                }
                result.push(analyzed);
            }
        }

        Ok(result)
    }

    fn analyze_node(&mut self, node: &mrk_html::Node) -> Result<Option<Node>, TemplateError> {
        match node {
            mrk_html::Node::Doctype(dt) => Ok(Some(Node::Doctype(dt.value.clone()))),
            mrk_html::Node::Comment(c) => Ok(Some(Node::Comment(c.value.clone()))),
            mrk_html::Node::Text(t) => Ok(self.analyze_text(&t.value)),
            mrk_html::Node::Element(el) => self.analyze_element(el),
        }
    }

    fn analyze_text(&mut self, text: &str) -> Option<Node> {
        let chunks = parse_text(text);
        if chunks.is_empty() {
            None
        } else {
            Some(Node::Text(chunks))
        }
    }

    fn analyze_element(&mut self, el: &mrk_html::Element) -> Result<Option<Node>, TemplateError> {
        if self.is_import_element(el) {
            return Ok(None);
        }

        if el.name == "template" {
            return self.analyze_template_element(el);
        }

        if let Some(def) = self.imports.get(&el.name).cloned() {
            return self.analyze_component_call(el, &def);
        }

        let (directives, salt, attributes) = self.extract_directives_and_salt(el)?;

        if directives.iter().any(|d| matches!(d, Directive::Island(_))) {
            self.diagnostics.push(self.diagnostic(
                &el.span,
                "`:island` is only allowed on component invocations",
            ));
        }

        let children = self.analyze_children(&el.children)?;

        Ok(Some(Node::Element(Element {
            name: el.name.clone(),
            directives,
            salt,
            attributes,
            children,
        })))
    }

    fn analyze_template_element(
        &mut self,
        el: &mrk_html::Element,
    ) -> Result<Option<Node>, TemplateError> {
        if el.attributes.iter().any(|attr| attr.name == "slot") {
            self.diagnostics.push(self.diagnostic(
                &el.span,
                "<template slot=...> may only appear inside a component invocation",
            ));
            return Ok(None);
        }

        let (directives, salt, _) = self.extract_directives_and_salt(el)?;
        let children = self.analyze_children(&el.children)?;

        Ok(Some(Node::Element(Element {
            name: "template".to_string(),
            directives,
            salt,
            attributes: Vec::new(),
            children,
        })))
    }

    fn analyze_component_call(
        &mut self,
        el: &mrk_html::Element,
        def: &Rc<ComponentDef>,
    ) -> Result<Option<Node>, TemplateError> {
        let (directives, salt, attributes) = self.extract_directives_and_salt(el)?;

        if !salt.is_empty() {
            self.diagnostics.push(self.diagnostic(
                &el.span,
                "salt bindings on component invocations are not supported",
            ));
        }

        let mut island = None;
        let mut version = None;
        let mut other_directives = Vec::new();

        for directive in directives {
            match directive {
                Directive::Island(name) => island = Some(name),
                Directive::Version(v) => version = Some(v),
                _ => other_directives.push(directive),
            }
        }

        let def = match version {
            Some(v) => self.resolve_versioned_component(def, &v),
            None => Rc::clone(def),
        };

        let mut props = BTreeMap::new();
        let mut forwarded = Vec::new();
        let mut prop_names_seen = BTreeSet::new();

        for attr in attributes {
            if is_forwarded_attribute(&attr.name) {
                forwarded.push(attr);
            } else {
                let prop_name = attr.name.replace('-', "_");
                if !prop_names_seen.insert(prop_name.clone()) {
                    self.diagnostics.push(self.diagnostic(
                        &el.span,
                        &format!("prop `{prop_name}` is set more than once"),
                    ));
                }
                props.insert(prop_name, attr.value);
            }
        }

        let (default_slot, named_slots) = self.extract_slots(&el.children)?;
        self.validate_slots(&default_slot, &named_slots, &def);

        Ok(Some(Node::Component(ComponentCall {
            def: Rc::clone(&def),
            props,
            forwarded,
            directives: other_directives,
            salt: Vec::new(),
            island,
            default_slot,
            named_slots,
        })))
    }

    fn resolve_versioned_component(
        &mut self,
        def: &Rc<ComponentDef>,
        version: &str,
    ) -> Rc<ComponentDef> {
        if !def.versioned {
            self.diagnostics.push(self.diagnostic(
                &mrk_html::Span::new(0, 0),
                &format!(
                    "`:version` is not allowed on non-versioned component `<{}>`",
                    def.tag
                ),
            ));
            return Rc::clone(def);
        }

        let key = (def.root.clone(), version.to_string());
        if let Some(cached) = self.versioned_defs.get(&key) {
            return Rc::clone(cached);
        }

        let html_path = def
            .root
            .join("dist")
            .join(format!("v{version}"))
            .join(format!("{}.html", def.tag));

        if !html_path.is_file() {
            self.diagnostics.push(self.diagnostic(
                &mrk_html::Span::new(0, 0),
                &format!(
                    "version `{version}` of component `<{}>` is not available at `{}`",
                    def.tag,
                    html_path.display()
                ),
            ));
            return Rc::clone(def);
        }

        if self.stack.contains(&html_path) {
            self.diagnostics.push(self.diagnostic(
                &mrk_html::Span::new(0, 0),
                &format!(
                    "cyclic import of version `{version}` of component `<{}>`",
                    def.tag
                ),
            ));
            return Rc::clone(def);
        }

        let source = match std::fs::read_to_string(&html_path) {
            Ok(source) => source,
            Err(err) => {
                self.diagnostics.push(self.diagnostic(
                    &mrk_html::Span::new(0, 0),
                    &format!(
                        "cannot read version `{version}` of component `<{}>`: {err}",
                        def.tag
                    ),
                ));
                return Rc::clone(def);
            }
        };

        let result = (|| -> Result<Template, TemplateError> {
            self.stack.push(&html_path);
            let template =
                analyze_with_stack(&source, &html_path, &mut *self.stack, &self.aliases)?;
            self.stack.pop();
            Ok(template)
        })();

        let template = match result {
            Ok(template) => template,
            Err(err) => {
                self.diagnostics.extend(err.diagnostics);
                return Rc::clone(def);
            }
        };

        let versioned = Rc::new(ComponentDef {
            path: html_path.clone(),
            tag: def.tag.clone(),
            template,
            versioned: true,
            root: def.root.clone(),
            default_version: Some(version.to_string()),
        });

        self.versioned_defs.insert(key, Rc::clone(&versioned));
        versioned
    }

    fn validate_slots(
        &mut self,
        default_slot: &[Node],
        named_slots: &BTreeMap<String, Vec<Node>>,
        def: &ComponentDef,
    ) {
        let available = collect_slot_names(&def.template.roots);

        if !default_slot.is_empty() && !available.contains("default") {
            self.diagnostics.push(self.diagnostic(
                &mrk_html::Span::new(0, 0),
                &format!("component `<{}>` has no default `<slot>`", def.tag),
            ));
        }

        for name in named_slots.keys() {
            if !available.contains(name.as_str()) {
                self.diagnostics.push(self.diagnostic(
                    &mrk_html::Span::new(0, 0),
                    &format!("component `<{}>` has no `<slot name=\"{name}\">`", def.tag),
                ));
            }
        }
    }

    fn extract_slots(
        &mut self,
        children: &[mrk_html::Node],
    ) -> Result<SlotContents, TemplateError> {
        let mut default_slot = Vec::new();
        let mut named_slots: BTreeMap<String, Vec<Node>> = BTreeMap::new();

        let mut i = 0;
        while i < children.len() {
            if let mrk_html::Node::Element(template_el) = &children[i] {
                if template_el.name == "template" {
                    if let Some(slot_attr) =
                        template_el.attributes.iter().find(|a| a.name == "slot")
                    {
                        let slot_name = slot_attr.value.clone().unwrap_or_default();
                        let mut slot_content = Vec::new();

                        for grandchild in &template_el.children {
                            if let Some(node) = self.analyze_node(grandchild)? {
                                slot_content.push(node);
                            }
                        }

                        named_slots.insert(slot_name, slot_content);
                        i += 1;
                        continue;
                    }
                }
            }

            if let Some(node) = self.analyze_node(&children[i])? {
                default_slot.push(node);
            }
            i += 1;
        }

        Ok((default_slot, named_slots))
    }

    fn extract_directives_and_salt(
        &mut self,
        el: &mrk_html::Element,
    ) -> Result<ExtractedAttrs, TemplateError> {
        let mut directives = Vec::new();
        let mut salt = Vec::new();
        let mut attributes = Vec::new();

        for attr in &el.attributes {
            if let Some(stripped) = attr.name.strip_prefix(':') {
                let directive = self.parse_directive(stripped, attr)?;
                directives.push(directive);
            } else if attr.name.starts_with('@') {
                if let Some(binding) = self.parse_salt_binding(attr) {
                    salt.push(binding);
                }
            } else {
                attributes.push(self.analyze_attribute(attr)?);
            }
        }

        Ok((directives, salt, attributes))
    }

    fn parse_directive(
        &mut self,
        name: &str,
        attr: &mrk_html::Attribute,
    ) -> Result<Directive, TemplateError> {
        let value = attr.value.as_deref().unwrap_or("");

        match name {
            "each" => self.parse_each(value, &attr.value_span),
            "if" => self.parse_expr_directive(value, &attr.value_span, Directive::If),
            "else-if" => self.parse_expr_directive(value, &attr.value_span, Directive::ElseIf),
            "else" => Ok(Directive::Else),
            "html" => self.parse_expr_directive(value, &attr.value_span, Directive::Html),
            "island" => Ok(Directive::Island(value.to_string())),
            "version" => Ok(Directive::Version(value.to_string())),
            _ => {
                let message = format!("unknown directive `:{name}`");
                self.diagnostics
                    .push(self.diagnostic(&attr.name_span, &message));
                Ok(Directive::Island(String::new()))
            }
        }
    }

    fn parse_salt_binding(&mut self, attr: &mrk_html::Attribute) -> Option<SaltBinding> {
        let source = &attr.name[1..];

        let (head, filters) = if let Some(open) = source.find('[') {
            let rest = &source[open..];
            if !rest.ends_with(']') {
                self.diagnostics.push(
                    self.diagnostic(&attr.name_span, "salt filter expression must end with `]`"),
                );
                return None;
            }
            let filters_str = &rest[1..rest.len() - 1];
            let filters: Vec<String> = filters_str
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect();
            (&source[..open], filters)
        } else {
            (source, Vec::new())
        };

        let parts: Vec<&str> = head.split('.').collect();
        if parts.is_empty() || parts[0].is_empty() {
            self.diagnostics
                .push(self.diagnostic(&attr.name_span, "salt binding is missing an event name"));
            return None;
        }

        let event = parts[0].to_string();
        let modifiers: Vec<String> = parts[1..].iter().map(|s| s.to_string()).collect();

        const ALLOWED_MODIFIERS: &[&str] = &[
            "prevent-default",
            "stop-propagation",
            "stop-immediate-propagation",
        ];
        for modifier in &modifiers {
            if !ALLOWED_MODIFIERS.contains(&modifier.as_str()) {
                self.diagnostics.push(self.diagnostic(
                    &attr.name_span,
                    &format!("unknown salt modifier `.{modifier}`"),
                ));
            }
        }

        if !filters.is_empty() && !is_key_event(&event) {
            self.diagnostics.push(self.diagnostic(
                &attr.name_span,
                "salt filters are only allowed on keyboard events",
            ));
        }

        for filter in &filters {
            if !is_valid_salt_filter(filter) {
                self.diagnostics.push(self.diagnostic(
                    &attr.name_span,
                    &format!("unknown salt filter `[{filter}]`"),
                ));
            }
        }

        let action = match attr.value.as_deref() {
            None | Some("") => None,
            Some(value) => self.parse_salt_action(value, &attr.value_span),
        };

        if modifiers.is_empty() && action.is_none() {
            self.diagnostics.push(self.diagnostic(
                &attr.name_span,
                "salt binding must have at least one modifier or one action",
            ));
        }

        Some(SaltBinding {
            event,
            modifiers,
            filters,
            action,
        })
    }

    fn parse_salt_action(
        &mut self,
        value: &str,
        span: &Option<mrk_html::Span>,
    ) -> Option<SaltAction> {
        let value = value.trim();

        if value.is_empty() {
            return None;
        }

        if value.contains("{{") || value.contains("}}") {
            self.diagnostics.push(self.diagnostic(
                &span.unwrap_or_default(),
                "salt action values must be static",
            ));
            return None;
        }

        let Some(open) = value.find('(') else {
            self.diagnostics.push(self.diagnostic(
                &span.unwrap_or_default(),
                "salt action must use function-call syntax",
            ));
            return None;
        };

        if !value.ends_with(')') {
            self.diagnostics
                .push(self.diagnostic(&span.unwrap_or_default(), "salt action must end with `)`"));
            return None;
        }

        let name = value[..open].trim();
        if name.is_empty() {
            self.diagnostics
                .push(self.diagnostic(&span.unwrap_or_default(), "salt action is missing a name"));
            return None;
        }

        const ALLOWED_ACTIONS: &[(&str, usize)] = &[
            ("toggle", 2),
            ("show", 1),
            ("hide", 1),
            ("add-class", 2),
            ("remove-class", 2),
            ("send", 2),
            ("get", 1),
            ("post", 1),
            ("request", 1),
        ];

        let Some((_, min_args)) = ALLOWED_ACTIONS.iter().find(|(n, _)| *n == name) else {
            self.diagnostics.push(self.diagnostic(
                &span.unwrap_or_default(),
                &format!("unknown salt action `{name}`"),
            ));
            return None;
        };

        let args_str = &value[open + 1..value.len() - 1];
        let args = self.parse_salt_args(args_str, span);

        if args.len() < *min_args {
            self.diagnostics.push(self.diagnostic(
                &span.unwrap_or_default(),
                &format!("salt action `{name}` requires at least {min_args} argument(s)"),
            ));
            return None;
        }

        Some(SaltAction {
            name: name.to_string(),
            args,
        })
    }

    fn parse_salt_args(&mut self, source: &str, span: &Option<mrk_html::Span>) -> Vec<SaltArg> {
        let tokens = split_salt_args(source);
        let mut args = Vec::with_capacity(tokens.len());

        for token in tokens {
            let token = token.trim();
            if token.is_empty() {
                continue;
            }

            if let Some(arg) = self.parse_salt_arg(token, span) {
                args.push(arg);
            }
        }

        args
    }

    fn parse_salt_arg(&mut self, token: &str, span: &Option<mrk_html::Span>) -> Option<SaltArg> {
        let token = token.trim();

        if token.starts_with('[') {
            if !token.ends_with(']') {
                self.diagnostics.push(self.diagnostic(
                    &span.unwrap_or_default(),
                    "salt array argument must end with `]`",
                ));
                return None;
            }
            let inner = &token[1..token.len() - 1];
            let items = split_salt_args(inner)
                .into_iter()
                .filter(|s| !s.trim().is_empty())
                .map(|s| self.parse_salt_string(s.trim(), span))
                .collect::<Option<Vec<_>>>()?;
            return Some(SaltArg::Strings(items));
        }

        if token.starts_with('{') {
            if !token.ends_with('}') {
                self.diagnostics.push(self.diagnostic(
                    &span.unwrap_or_default(),
                    "salt object argument must end with `}`",
                ));
                return None;
            }
            return self.parse_salt_object(token, span);
        }

        if token.starts_with("scope(") && token.ends_with(')') {
            return self.parse_salt_scope(token, span);
        }

        self.parse_salt_string(token, span).map(SaltArg::String)
    }

    fn parse_salt_scope(&mut self, token: &str, span: &Option<mrk_html::Span>) -> Option<SaltArg> {
        let inner = &token[6..token.len() - 1];
        let args = split_salt_args(inner);

        if args.is_empty() {
            self.diagnostics.push(self.diagnostic(
                &span.unwrap_or_default(),
                "salt scope argument requires a kind",
            ));
            return None;
        }

        let kind_str = self.parse_salt_string(args[0].trim(), span)?;
        let kind = match kind_str.as_str() {
            "parent" => crate::template::ast::ScopeKind::Parent,
            "closest" => crate::template::ast::ScopeKind::Closest,
            "children" => crate::template::ast::ScopeKind::Children,
            "siblings" => crate::template::ast::ScopeKind::Siblings,
            _ => {
                self.diagnostics.push(self.diagnostic(
                    &span.unwrap_or_default(),
                    &format!("unknown salt scope kind `{kind_str}`"),
                ));
                return None;
            }
        };

        let selector = if args.len() > 1 {
            Some(self.parse_salt_string(args[1].trim(), span)?)
        } else {
            None
        };

        Some(SaltArg::Scope { kind, selector })
    }

    fn parse_salt_object(&mut self, token: &str, span: &Option<mrk_html::Span>) -> Option<SaltArg> {
        // Convert single-quoted strings inside the object to double-quoted
        // strings so the result is valid JSON.
        let mut out = String::with_capacity(token.len());
        let mut chars = token.chars().peekable();
        let mut in_string: Option<char> = None;

        while let Some(ch) = chars.next() {
            if let Some(quote) = in_string {
                if ch == '\\' {
                    if let Some(next) = chars.next() {
                        if quote == '\'' && next == '\'' {
                            out.push('\'');
                        } else {
                            out.push('\\');
                            out.push(next);
                        }
                    } else {
                        self.diagnostics.push(self.diagnostic(
                            &span.unwrap_or_default(),
                            "unterminated string in salt object argument",
                        ));
                        return None;
                    }
                    continue;
                }
                if ch == quote {
                    in_string = None;
                    out.push('"');
                    continue;
                }
                out.push(ch);
                continue;
            }

            match ch {
                '\'' | '"' => {
                    in_string = Some(ch);
                    out.push('"');
                }
                _ => out.push(ch),
            }
        }

        if in_string.is_some() {
            self.diagnostics.push(self.diagnostic(
                &span.unwrap_or_default(),
                "unterminated string in salt object argument",
            ));
            return None;
        }

        if crate::json::decode(&out).is_err() {
            self.diagnostics.push(self.diagnostic(
                &span.unwrap_or_default(),
                "salt object argument must be valid JSON",
            ));
            return None;
        }

        Some(SaltArg::Object(out))
    }

    fn parse_salt_string(&mut self, token: &str, span: &Option<mrk_html::Span>) -> Option<String> {
        let token = token.trim();

        let (quote, rest) = match token.chars().next() {
            Some('\'') => ('\'', &token[1..]),
            Some('"') => ('"', &token[1..]),
            _ => {
                self.diagnostics.push(self.diagnostic(
                    &span.unwrap_or_default(),
                    "salt action arguments must be quoted strings",
                ));
                return None;
            }
        };

        let mut out = String::new();
        let mut chars = rest.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next() {
                    Some('\\') => out.push('\\'),
                    Some('"') if quote == '"' => out.push('"'),
                    Some('\'') if quote == '\'' => out.push('\''),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => {
                        self.diagnostics.push(self.diagnostic(
                            &span.unwrap_or_default(),
                            "unterminated string in salt action argument",
                        ));
                        return None;
                    }
                }
                continue;
            }

            if ch == quote {
                if chars.next().is_some() {
                    self.diagnostics.push(self.diagnostic(
                        &span.unwrap_or_default(),
                        "trailing characters after string literal",
                    ));
                    return None;
                }
                return Some(out);
            }

            out.push(ch);
        }

        self.diagnostics.push(self.diagnostic(
            &span.unwrap_or_default(),
            "unterminated string in salt action argument",
        ));
        None
    }

    fn parse_each(
        &mut self,
        value: &str,
        span: &Option<mrk_html::Span>,
    ) -> Result<Directive, TemplateError> {
        let parts: Vec<&str> = value.splitn(2, " in ").collect();

        if parts.len() != 2 {
            self.diagnostics.push(self.diagnostic(
                &span.unwrap_or_default(),
                "`:each` requires `binding in expression`",
            ));
            return Ok(Directive::Each {
                binding: String::new(),
                index: None,
                expr: Expr::Literal(crate::Value::Null),
            });
        }

        let binding_part = parts[0].trim();
        let stripped = binding_part
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(binding_part);
        let mut bindings = stripped.split(',').map(str::trim).filter(|s| !s.is_empty());
        let binding = bindings.next().unwrap_or("").to_string();
        let index = bindings.next().map(ToString::to_string);

        let expr = parse_expr(parts[1].trim()).map_err(|err| {
            TemplateError::new(self.diagnostic(&span.unwrap_or_default(), &err.to_string()))
        })?;

        Ok(Directive::Each {
            binding,
            index,
            expr,
        })
    }

    fn parse_expr_directive<F>(
        &mut self,
        value: &str,
        span: &Option<mrk_html::Span>,
        ctor: F,
    ) -> Result<Directive, TemplateError>
    where
        F: FnOnce(Expr) -> Directive,
    {
        let expr = parse_expr(value).map_err(|err| {
            TemplateError::new(self.diagnostic(&span.unwrap_or_default(), &err.to_string()))
        })?;

        Ok(ctor(expr))
    }

    fn analyze_attribute(
        &mut self,
        attr: &mrk_html::Attribute,
    ) -> Result<Attribute, TemplateError> {
        let value = match &attr.value {
            Some(value) => parse_attr_value(value),
            None => vec![AttrChunk::Static(String::new())],
        };

        Ok(Attribute {
            name: attr.name.clone(),
            value,
        })
    }

    fn diagnostic(&self, span: &mrk_html::Span, message: &str) -> Diagnostic {
        let (line, column) = self.source_map.line_column(span.start);
        Diagnostic::new(&self.origin, line, column, message)
    }
}

fn is_forwarded_attribute(name: &str) -> bool {
    name == "class"
        || name == "id"
        || name == "style"
        || name.starts_with("data-")
        || name.starts_with("aria-")
}

fn is_whitespace_text(node: &Node) -> bool {
    matches!(
        node,
        Node::Text(chunks) if chunks.iter().all(|c| matches!(c, TextChunk::Static(s) if s.trim().is_empty()))
    )
}

fn parse_text(text: &str) -> Vec<TextChunk> {
    let mut chunks = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '{' && chars.peek() == Some(&'{') {
            chars.next();

            if !current.is_empty() {
                chunks.push(TextChunk::Static(current.clone()));
                current.clear();
            }

            let mut expr = String::new();
            let mut depth = 0;
            let mut closed = false;

            while let Some(ch) = chars.next() {
                if ch == '{' {
                    depth += 1;
                    expr.push(ch);
                } else if ch == '}' {
                    if depth == 0 {
                        if chars.peek() == Some(&'}') {
                            chars.next();
                            closed = true;
                            break;
                        }
                    } else {
                        depth -= 1;
                        expr.push(ch);
                    }
                } else {
                    expr.push(ch);
                }
            }

            if closed {
                if let Ok(parsed) = parse_expr(&expr) {
                    chunks.push(TextChunk::Expr(parsed));
                } else {
                    chunks.push(TextChunk::Static(format!("{{{{{expr}}}}}")));
                }
            } else {
                chunks.push(TextChunk::Static(format!("{{{{{expr}}}")));
            }
        } else {
            current.push(ch);
        }
    }

    if !current.is_empty() {
        chunks.push(TextChunk::Static(current));
    }

    chunks
}

fn parse_attr_value(value: &str) -> Vec<AttrChunk> {
    parse_text(value)
        .into_iter()
        .map(|chunk| match chunk {
            TextChunk::Static(s) => AttrChunk::Static(s),
            TextChunk::Expr(e) => AttrChunk::Expr(e),
        })
        .collect()
}

fn collect_slot_names(nodes: &[Node]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();

    for node in nodes {
        if let Node::Element(el) = node {
            if el.name == "slot" {
                let name = el
                    .attributes
                    .iter()
                    .find(|attr| attr.name == "name")
                    .and_then(|attr| attr.value.first())
                    .and_then(|chunk| match chunk {
                        AttrChunk::Static(s) => Some(s.clone()),
                        AttrChunk::Expr(_) => None,
                    });
                names.insert(name.unwrap_or_else(|| "default".to_string()));
            }
            names.extend(collect_slot_names(&el.children));
        }
    }

    names
}

fn is_key_event(event: &str) -> bool {
    event == "keydown" || event == "keyup" || event == "keypress"
}

fn is_valid_salt_filter(filter: &str) -> bool {
    if filter.is_empty() {
        return false;
    }

    const MODIFIERS: &[&str] = &["ctrl", "alt", "shift", "meta"];
    if MODIFIERS.contains(&filter) {
        return true;
    }

    const NAMED_KEYS: &[&str] = &[
        "esc",
        "enter",
        "space",
        "tab",
        "up",
        "down",
        "left",
        "right",
        "backspace",
        "del",
    ];
    if NAMED_KEYS.contains(&filter) {
        return true;
    }

    filter.len() == 1
        && filter
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
}

fn split_salt_args(source: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut start = 0;
    let mut depth = 0i32;
    let mut in_string: Option<char> = None;
    let mut chars = source.char_indices().peekable();

    while let Some((i, ch)) = chars.next() {
        if let Some(quote) = in_string {
            if ch == '\\' {
                chars.next();
                continue;
            }
            if ch == quote {
                in_string = None;
            }
            continue;
        }

        match ch {
            '\'' | '"' => in_string = Some(ch),
            '[' | '{' | '(' => depth += 1,
            ']' | '}' | ')' => depth -= 1,
            ',' if depth == 0 => {
                tokens.push(&source[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }

    tokens.push(&source[start..]);
    tokens
}

fn read_manifest(path: &Path) -> Result<(String, String), String> {
    let source = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    let value = crate::json::decode(&source).map_err(|err| err.to_string())?;

    let crate::Value::Map(map) = value else {
        return Err("manifest must be a JSON object".to_string());
    };

    let name = match map.get("name") {
        Some(crate::Value::Str(s)) => s.to_string(),
        Some(_) => return Err("manifest `name` must be a string".to_string()),
        None => return Err("manifest is missing `name`".to_string()),
    };

    let version = match map.get("version") {
        Some(crate::Value::Str(s)) => s.to_string(),
        Some(_) => return Err("manifest `version` must be a string".to_string()),
        None => return Err("manifest is missing `version`".to_string()),
    };

    Ok((name, version))
}

fn node_span(_node: &Node) -> mrk_html::Span {
    // The analyzed AST does not carry source spans, so we return an empty span.
    // Diagnostic line/column therefore falls back to (1, 1) for these checks.
    mrk_html::Span::new(0, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn make_temp() -> std::path::PathBuf {
        let n = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular-test-{n}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_file(dir: &std::path::Path, name: &str, content: &str) {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        let mut file = std::fs::File::create(&path).unwrap();
        file.write_all(content.as_bytes()).unwrap();
    }

    #[test]
    fn infers_prop_names_from_text_and_attributes() {
        let template = analyze(
            "<p>{{ user.name }}</p><span class=\"{{ mode }}\"></span>",
            Path::new("page.html"),
        )
        .unwrap();

        assert_eq!(template.props, vec!["user".to_string(), "mode".to_string()]);
    }

    #[test]
    fn excludes_each_binding_from_prop_names() {
        let template = analyze(
            "<ul><li :each=\"item in items\">{{ item.label }}</li></ul>",
            Path::new("page.html"),
        )
        .unwrap();

        assert_eq!(template.props, vec!["items".to_string()]);
    }

    #[test]
    fn unknown_directive_is_an_error() {
        let err = analyze("<p :nope=\"x\"></p>", Path::new("page.html")).unwrap_err();
        assert!(err.to_string().contains("unknown directive `:nope`"));
    }

    #[test]
    fn else_without_if_is_an_error() {
        let err = analyze("<p :else></p>", Path::new("page.html")).unwrap_err();
        assert!(err.to_string().contains(":else"));
    }

    #[test]
    fn imports_resolve_component_tags() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<article>{{ title }}</article>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><card title=\"Hi\"></card>",
        );

        let template = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        assert!(template.imports.contains_key("card"));
        assert!(template.props.is_empty());
        assert_eq!(
            template.imports["card"].template.props,
            vec!["title".to_string()]
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_import_is_an_error() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<span></span>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><link rel=\"insular-import\" href=\"./card.html\">",
        );

        let err = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();

        let text = err.to_string();
        assert!(text.contains("duplicate import for tag `card`"));
        assert!(text.contains("first imported at"));
        assert!(text.contains("page.html"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_as_renames_tag() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<article>{{ title }}</article>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\" as=\"my-card\"><my-card title=\"Hi\"></my-card>",
        );

        let template = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        assert!(template.imports.contains_key("my-card"));
        assert!(!template.imports.contains_key("card"));
        assert_eq!(
            template.imports["my-card"].template.props,
            vec!["title".to_string()]
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_as_rejects_html_element_name() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<span></span>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\" as=\"button\"><button></button>",
        );

        let err = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();

        assert!(err.to_string().contains("standard HTML element"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_as_rejects_reserved_name() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<span></span>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\" as=\"template\"><template></template>",
        );

        let err = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();

        assert!(err.to_string().contains("reserved"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_alias_is_an_error() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<span></span>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\" as=\"my-card\"><link rel=\"insular-import\" href=\"./card.html\" as=\"my-card\">",
        );

        let err = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();

        let text = err.to_string();
        assert!(text.contains("duplicate import for tag `my-card`"));
        assert!(text.contains("first imported at"));
        assert!(text.contains("page.html"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn as_default_tag_collision_is_an_error() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<span></span>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><link rel=\"insular-import\" href=\"./card.html\" as=\"card\">",
        );

        let err = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();

        let text = err.to_string();
        assert!(text.contains("duplicate import for tag `card`"));
        assert!(text.contains("first imported at"));
        assert!(text.contains("page.html"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nested_components_with_same_stem_collide_without_as() {
        let dir = make_temp();
        write_file(&dir, "about/team.html", "<span>About</span>");
        write_file(&dir, "home/team.html", "<span>Home</span>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./about/team.html\"><link rel=\"insular-import\" href=\"./home/team.html\"><team></team>",
        );

        let err = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();

        let text = err.to_string();
        assert!(text.contains("duplicate import for tag `team`"));
        assert!(text.contains("first imported at"));
        assert!(text.contains("page.html"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nested_components_with_same_stem_resolve_with_as() {
        let dir = make_temp();
        write_file(&dir, "about/team.html", "<span>About</span>");
        write_file(&dir, "home/team.html", "<span>Home</span>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./about/team.html\" as=\"about-team\"><link rel=\"insular-import\" href=\"./home/team.html\" as=\"home-team\"><about-team></about-team><home-team></home-team>",
        );

        let template = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        assert!(template.imports.contains_key("about-team"));
        assert!(template.imports.contains_key("home-team"));
        assert!(!template.imports.contains_key("team"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_import_across_files_is_allowed() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<span></span>");
        write_file(
            &dir,
            "page1.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><card></card>",
        );
        write_file(
            &dir,
            "page2.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><card></card>",
        );

        let t1 = analyze(
            &std::fs::read_to_string(dir.join("page1.html")).unwrap(),
            &dir.join("page1.html"),
        )
        .unwrap();
        let t2 = analyze(
            &std::fs::read_to_string(dir.join("page2.html")).unwrap(),
            &dir.join("page2.html"),
        )
        .unwrap();

        assert!(t1.imports.contains_key("card"));
        assert!(t2.imports.contains_key("card"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_import_between_page_and_layout_is_allowed() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<span></span>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><card></card>",
        );
        write_file(
            &dir,
            "layout.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><card></card><slot></slot>",
        );

        let page = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();
        let layout = analyze(
            &std::fs::read_to_string(dir.join("layout.html")).unwrap(),
            &dir.join("layout.html"),
        )
        .unwrap();

        assert!(page.imports.contains_key("card"));
        assert!(layout.imports.contains_key("card"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn global_alias_resolves_import() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<article>{{ title }}</article>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"my-card\"><my-card title=\"Hi\"></my-card>",
        );

        let mut aliases = Aliases::new();
        aliases.insert("my-card".to_string(), dir.join("card.html"));

        let template = analyze_with_aliases(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
            &aliases,
        )
        .unwrap();

        assert!(template.imports.contains_key("my-card"));
        assert!(!template.imports.contains_key("card"));
        assert_eq!(
            template.imports["my-card"].template.props,
            vec!["title".to_string()]
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn global_alias_to_directory_component_resolves() {
        let dir = make_temp();
        write_file(&dir, "button/button.html", "<button>{{ label }}</button>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"shadcn-button\"><shadcn-button label=\"Go\"></shadcn-button>",
        );

        let mut aliases = Aliases::new();
        aliases.insert("shadcn-button".to_string(), dir.join("button"));

        let template = analyze_with_aliases(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
            &aliases,
        )
        .unwrap();

        assert!(template.imports.contains_key("shadcn-button"));
        assert_eq!(
            template.imports["shadcn-button"].template.props,
            vec!["label".to_string()]
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_tag_without_import_renders_literally() {
        let template = analyze("<card></card>", Path::new("page.html")).unwrap();
        assert!(template.imports.is_empty());
        assert_eq!(template.roots.len(), 1);
    }

    #[test]
    fn island_on_literal_is_an_error() {
        let err = analyze("<div :island=\"x\"></div>", Path::new("page.html")).unwrap_err();
        assert!(err.to_string().contains(":island"));
    }

    #[test]
    fn text_directive_is_unknown() {
        let err = analyze("<p :text=\"x\"></p>", Path::new("page.html")).unwrap_err();
        assert!(err.to_string().contains(":text"));
    }

    #[test]
    fn duplicate_prop_kebab_and_snake_is_an_error() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<span></span>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><card user-name=\"a\" user_name=\"b\"></card>",
        );

        let err = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();

        assert!(err.to_string().contains("user_name"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_rel_is_an_error() {
        let err = analyze(
            "<link rel=\"insular-import preload\" href=\"./x.html\">",
            Path::new("page.html"),
        )
        .unwrap_err();
        assert!(err.to_string().contains("rel"));
    }

    #[test]
    fn cyclic_import_is_an_error() {
        let dir = make_temp();
        write_file(
            &dir,
            "a.html",
            "<link rel=\"insular-import\" href=\"./b.html\"><b></b>",
        );
        write_file(
            &dir,
            "b.html",
            "<link rel=\"insular-import\" href=\"./a.html\"><a></a>",
        );
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./a.html\"><a></a>",
        );

        let err = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();

        assert!(err.to_string().contains("cyclic"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn slot_without_matching_component_slot_is_an_error() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<article></article>");
        write_file(
            &dir,
            "page.html",
            "<link rel=\"insular-import\" href=\"./card.html\"><card>Hi</card>",
        );

        let err = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();

        assert!(err.to_string().contains("default `<slot>`"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn page_mode_extracts_top_level_named_slots() {
        let page = analyze_page(
            "<template slot=\"aside\"><p>Aside</p></template><h1>Home</h1>",
            Path::new("page.html"),
        )
        .unwrap();

        assert!(page.named_slots.contains_key("aside"));
        assert_eq!(page.named_slots["aside"].len(), 1);
        assert_eq!(page.template.props(), Vec::<String>::new());
    }

    #[test]
    fn page_mode_rejects_top_level_slot() {
        let err = analyze_page("<slot></slot>", Path::new("page.html")).unwrap_err();
        assert!(err.to_string().contains("pages cannot contain `<slot>`"));
    }

    #[test]
    fn page_mode_keeps_fragment_templates() {
        let page = analyze_page(
            "<template><p>One</p><p>Two</p></template>",
            Path::new("page.html"),
        )
        .unwrap();

        assert!(page.named_slots.is_empty());
        assert_eq!(page.template.props().len(), 0);
    }

    #[test]
    fn salt_binding_parses_action_and_modifiers() {
        let template = analyze(
            r#"<button @click.prevent-default="toggle('.menu', 'open')">Menu</button>"#,
            Path::new("page.html"),
        )
        .unwrap();

        let Node::Element(el) = &template.roots[0] else {
            panic!("expected element");
        };
        assert_eq!(el.salt.len(), 1);
        assert_eq!(el.salt[0].event, "click");
        assert_eq!(el.salt[0].modifiers, vec!["prevent-default"]);
        assert!(el.salt[0].filters.is_empty());

        let action = el.salt[0].action.as_ref().unwrap();
        assert_eq!(action.name, "toggle");
        assert_eq!(action.args.len(), 2);
    }

    #[test]
    fn salt_modifiers_only_binding_is_valid() {
        let template = analyze(
            r#"<a href="/" @click.stop-propagation>Home</a>"#,
            Path::new("page.html"),
        )
        .unwrap();

        let Node::Element(el) = &template.roots[0] else {
            panic!("expected element");
        };
        assert_eq!(el.salt[0].modifiers, vec!["stop-propagation"]);
        assert!(el.salt[0].action.is_none());
    }

    #[test]
    fn salt_filters_only_on_keyboard_events() {
        let err = analyze(
            r#"<button @click[esc]="show('.panel')">x</button>"#,
            Path::new("page.html"),
        )
        .unwrap_err();
        assert!(err.to_string().contains("keyboard events"));
    }

    #[test]
    fn salt_unknown_modifier_is_an_error() {
        let err = analyze(
            r#"<button @click.once="toggle('.menu', 'open')">x</button>"#,
            Path::new("page.html"),
        )
        .unwrap_err();
        assert!(err.to_string().contains("unknown salt modifier"));
    }

    #[test]
    fn salt_unknown_action_is_an_error() {
        let err = analyze(
            r#"<button @click="noop('.menu')">x</button>"#,
            Path::new("page.html"),
        )
        .unwrap_err();
        assert!(err.to_string().contains("unknown salt action"));
    }

    #[test]
    fn salt_bridge_get_action_parses() {
        let template = analyze(
            r#"<button @mouseover="get('/preview.html', '#tooltip', 'innerHTML')">x</button>"#,
            Path::new("page.html"),
        )
        .unwrap();

        let Node::Element(el) = &template.roots[0] else {
            panic!("expected element");
        };
        let action = el.salt[0].action.as_ref().unwrap();
        assert_eq!(action.name, "get");
        assert_eq!(action.args.len(), 3);
    }

    #[test]
    fn salt_bridge_post_action_parses() {
        let template = analyze(
            r#"<form @submit.prevent-default="post('/api/contact', '#result')">x</form>"#,
            Path::new("page.html"),
        )
        .unwrap();

        let Node::Element(el) = &template.roots[0] else {
            panic!("expected element");
        };
        let action = el.salt[0].action.as_ref().unwrap();
        assert_eq!(action.name, "post");
        assert_eq!(action.args.len(), 2);
    }

    #[test]
    fn salt_bridge_request_action_parses_object() {
        let template = analyze(
            r#"<button @click="request({'method': 'DELETE', 'url': '/api/items/1'})">x</button>"#,
            Path::new("page.html"),
        )
        .unwrap();

        let Node::Element(el) = &template.roots[0] else {
            panic!("expected element");
        };
        let action = el.salt[0].action.as_ref().unwrap();
        assert_eq!(action.name, "request");
        assert_eq!(action.args.len(), 1);

        let SaltArg::Object(obj) = &action.args[0] else {
            panic!("expected object argument");
        };
        assert!(obj.contains("\"method\""));
        assert!(obj.contains("\"DELETE\""));
    }

    #[test]
    fn salt_bridge_request_rejects_invalid_json() {
        let err = analyze(
            r#"<button @click="request({'method': 'DELETE', 'url': })">x</button>"#,
            Path::new("page.html"),
        )
        .unwrap_err();
        assert!(err.to_string().contains("valid JSON"));
    }

    #[test]
    fn salt_scope_parent_parses() {
        let template = analyze(
            r#"<button @click="toggle(scope('parent', '.menu'), 'open')">x</button>"#,
            Path::new("page.html"),
        )
        .unwrap();

        let Node::Element(el) = &template.roots[0] else {
            panic!("expected element");
        };
        let action = el.salt[0].action.as_ref().unwrap();
        assert_eq!(action.name, "toggle");
        assert_eq!(action.args.len(), 2);

        let SaltArg::Scope { kind, selector } = &action.args[0] else {
            panic!("expected scope argument");
        };
        assert_eq!(*kind, crate::template::ast::ScopeKind::Parent);
        assert_eq!(selector.as_deref(), Some(".menu"));
    }

    #[test]
    fn salt_scope_without_selector_parses() {
        let template = analyze(
            r#"<button @click="send(scope('siblings'), 'close')">x</button>"#,
            Path::new("page.html"),
        )
        .unwrap();

        let Node::Element(el) = &template.roots[0] else {
            panic!("expected element");
        };
        let action = el.salt[0].action.as_ref().unwrap();

        let SaltArg::Scope { kind, selector } = &action.args[0] else {
            panic!("expected scope argument");
        };
        assert_eq!(*kind, crate::template::ast::ScopeKind::Siblings);
        assert_eq!(selector.as_deref(), None);
    }

    #[test]
    fn salt_scope_unknown_kind_is_an_error() {
        let err = analyze(
            r#"<button @click="toggle(scope('ancestor', '.menu'), 'open')">x</button>"#,
            Path::new("page.html"),
        )
        .unwrap_err();
        assert!(err.to_string().contains("unknown salt scope kind"));
    }

    #[test]
    fn salt_on_component_invocation_is_an_error() {
        let dir = make_temp();
        write_file(&dir, "card.html", "<span></span>");
        write_file(
            &dir,
            "page.html",
            r#"<link rel="insular-import" href="./card.html"><card @click="toggle('.x','y')"></card>"#,
        );

        let err = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();
        assert!(err.to_string().contains("component invocations"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn salt_inside_island_template_is_allowed() {
        let dir = make_temp();
        write_file(
            &dir,
            "card.html",
            "<button @click=\"toggle('.x','y')\">x</button>",
        );
        write_file(
            &dir,
            "page.html",
            r#"<link rel="insular-import" href="./card.html"><card :island="c"></card>"#,
        );

        let template = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        let Node::Component(call) = &template.roots[0] else {
            panic!("expected component call");
        };
        assert_eq!(call.island, Some("c".to_string()));
        let has_salt = matches!(
            &call.def.template.roots[0],
            Node::Element(el) if !el.salt.is_empty()
        );
        assert!(has_salt);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn versioned_component_import_uses_root_file_when_present() {
        let dir = make_temp();
        write_file(
            &dir,
            "button/manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(&dir, "button/button.html", "<button>dev</button>");
        write_file(
            &dir,
            "button/dist/v1.0.0/button.html",
            "<button>v1</button>",
        );
        write_file(
            &dir,
            "page.html",
            r#"<link rel="insular-import" href="./button"><button></button>"#,
        );

        let template = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        let Node::Component(call) = &template.roots[0] else {
            panic!("expected component call");
        };
        assert!(call.def.versioned);
        assert_eq!(call.def.path, dir.join("button/button.html"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn versioned_component_import_uses_default_version_when_no_root_file() {
        let dir = make_temp();
        write_file(
            &dir,
            "button/manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(
            &dir,
            "button/dist/v1.0.0/button.html",
            "<button>v1</button>",
        );
        write_file(
            &dir,
            "page.html",
            r#"<link rel="insular-import" href="./button"><button></button>"#,
        );

        let template = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        let Node::Component(call) = &template.roots[0] else {
            panic!("expected component call");
        };
        assert!(call.def.versioned);
        assert_eq!(call.def.path, dir.join("button/dist/v1.0.0/button.html"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn version_directive_selects_specific_version() {
        let dir = make_temp();
        write_file(
            &dir,
            "button/manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(
            &dir,
            "button/dist/v1.0.0/button.html",
            "<button>v1</button>",
        );
        write_file(
            &dir,
            "button/dist/v2.0.0/button.html",
            "<button>v2</button>",
        );
        write_file(
            &dir,
            "page.html",
            r#"<link rel="insular-import" href="./button"><button :version="2.0.0"></button>"#,
        );

        let template = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        let Node::Component(call) = &template.roots[0] else {
            panic!("expected component call");
        };
        assert_eq!(call.def.path, dir.join("button/dist/v2.0.0/button.html"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn version_directive_on_non_versioned_component_is_an_error() {
        let dir = make_temp();
        write_file(&dir, "button.html", "<button>plain</button>");
        write_file(
            &dir,
            "page.html",
            r#"<link rel="insular-import" href="./button.html"><button :version="2.0.0"></button>"#,
        );

        let err = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();
        assert!(err.to_string().contains(":version"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_version_directory_is_an_error() {
        let dir = make_temp();
        write_file(
            &dir,
            "button/manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(&dir, "button/button.html", "<button>dev</button>");
        write_file(
            &dir,
            "page.html",
            r#"<link rel="insular-import" href="./button"><button :version="9.9.9"></button>"#,
        );

        let err = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();
        assert!(err.to_string().contains("version `9.9.9`"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn directory_import_resolves_normal_directory_component() {
        let dir = make_temp();
        write_file(&dir, "card/card.html", "<article>Card</article>");
        write_file(
            &dir,
            "page.html",
            r#"<link rel="insular-import" href="./card"><card></card>"#,
        );

        let template = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap();

        let Node::Component(call) = &template.roots[0] else {
            panic!("expected component call");
        };
        assert!(!call.def.versioned);
        assert_eq!(call.def.path, dir.join("card/card.html"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_manifest_is_an_error() {
        let dir = make_temp();
        write_file(&dir, "button/manifest.json", r#"{"name":"button"}"#);
        write_file(&dir, "button/button.html", "<button>dev</button>");
        write_file(
            &dir,
            "page.html",
            r#"<link rel="insular-import" href="./button"><button></button>"#,
        );

        let err = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();
        assert!(err.to_string().contains("manifest"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
