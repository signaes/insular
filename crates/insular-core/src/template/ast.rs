//! Analyzed AST produced by the template analyzer and consumed by the
//! interpreter.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

use crate::expr::Expr;

/// A fully analyzed template file.
#[derive(Debug, Clone)]
pub struct Template {
    /// Origin file path used for diagnostics and import resolution.
    pub origin: PathBuf,

    /// Top-level nodes of the template.
    pub roots: Vec<Node>,

    /// Imported components keyed by tag name.
    pub imports: BTreeMap<String, Rc<ComponentDef>>,

    /// Inferred prop names, in first-appearance order.
    pub props: Vec<String>,
}

/// A node in the analyzed template tree.
#[derive(Debug, Clone)]
pub enum Node {
    /// A pre-rendered `mrk` node passed in from a caller slot.
    Raw(mrk::Node),

    /// A doctype declaration, kept verbatim.
    Doctype(String),

    /// A literal HTML element.
    Element(Element),

    /// A component invocation.
    Component(ComponentCall),

    /// Text content, possibly containing interpolations.
    Text(Vec<TextChunk>),

    /// A comment node.
    Comment(String),
}

/// A chunk of text: either static or interpolated.
#[derive(Debug, Clone)]
pub enum TextChunk {
    /// Static text emitted as-is.
    Static(String),

    /// An expression evaluated and escaped at render time.
    Expr(Expr),
}

/// A collection of analyzed default and named slot content.
#[derive(Debug, Clone, Default)]
pub struct AnalyzedSlots {
    /// Nodes that fill the default slot.
    pub default: Vec<Node>,

    /// Nodes that fill named slots, keyed by slot name.
    pub named: BTreeMap<String, Vec<Node>>,
}

impl From<&crate::Slots> for AnalyzedSlots {
    fn from(slots: &crate::Slots) -> Self {
        Self {
            default: slots.default.iter().cloned().map(Node::Raw).collect(),
            named: slots
                .named
                .iter()
                .map(|(name, nodes)| (name.clone(), nodes.iter().cloned().map(Node::Raw).collect()))
                .collect(),
        }
    }
}

pub use crate::template::salt::ast::{SaltAction, SaltArg, SaltBinding, ScopeKind};

/// A literal HTML element.
#[derive(Debug, Clone)]
pub struct Element {
    /// Lowercase element tag name used for matching and logic.
    pub name: String,

    /// Element tag name as it should appear in output. Lowercase outside
    /// SVG; original case inside SVG.
    pub local_name: String,

    /// Directives attached to this element.
    pub directives: Vec<Directive>,

    /// Salt bindings attached to this element.
    pub salt: Vec<SaltBinding>,

    /// Element attributes.
    pub attributes: Vec<Attribute>,

    /// Child nodes.
    pub children: Vec<Node>,
}

/// An attribute on a literal element or component invocation.
#[derive(Debug, Clone)]
pub struct Attribute {
    /// Attribute name.
    pub name: String,

    /// Attribute value chunks. A bare attribute has one `Static("")` chunk.
    pub value: Vec<AttrChunk>,
}

/// A chunk of an attribute value.
#[derive(Debug, Clone)]
pub enum AttrChunk {
    /// Static text emitted as-is.
    Static(String),

    /// An expression evaluated and escaped at render time.
    Expr(Expr),
}

/// A component invocation.
#[derive(Debug, Clone)]
pub struct ComponentCall {
    /// The resolved component definition.
    pub def: Rc<ComponentDef>,

    /// Props passed to the component, keyed by prop name.
    pub props: BTreeMap<String, Vec<AttrChunk>>,

    /// Forwarded attributes applied to every component root.
    pub forwarded: Vec<Attribute>,

    /// Other directives applied to the invocation (`:each`, `:if`, ...).
    pub directives: Vec<Directive>,

    /// Salt bindings are not allowed on component invocations in v1, but the
    /// field is preserved so the analyzer can report a clear diagnostic.
    pub salt: Vec<SaltBinding>,

    /// Optional island name.
    pub island: Option<String>,

    /// Default slot content.
    pub default_slot: Vec<Node>,

    /// Named slot content.
    pub named_slots: BTreeMap<String, Vec<Node>>,
}

/// A component definition, produced by analyzing a component file.
#[derive(Debug, Clone)]
pub struct ComponentDef {
    /// Path to the component file used for this definition.
    pub path: PathBuf,

    /// Tag name derived from the file stem.
    pub tag: String,

    /// Analyzed template body.
    pub template: Template,

    /// `true` when the component is versioned (has a `manifest.json`).
    pub versioned: bool,

    /// Component root directory. For versioned components this is the directory
    /// containing `manifest.json`; for non-versioned components it is the parent
    /// of `path`.
    pub root: PathBuf,

    /// Default version from `manifest.json`. `None` for non-versioned components.
    pub default_version: Option<String>,

    /// When the component requests local CSS scoping, this is the hashed
    /// scope class (e.g. `insular-component-scope-a1b2c3d4`) that is added
    /// to every component root and used to prefix its CSS selectors.
    pub scope_class: Option<String>,
}

/// A directive extracted from an element.
#[derive(Debug, Clone)]
pub enum Directive {
    /// `:each="binding in expr"` or `:each="(binding, index) in expr"`.
    Each {
        /// Loop binding name.
        binding: String,
        /// Optional index binding name.
        index: Option<String>,
        /// Expression evaluated to the list being iterated.
        expr: Expr,
    },

    /// `:if="expr"`.
    If(Expr),

    /// `:else-if="expr"`.
    ElseIf(Expr),

    /// `:else`.
    Else,

    /// `:html="expr"`.
    Html(Expr),

    /// `:island="name"`.
    Island(String),

    /// `:version="x.y.z"`.
    Version(String),

    /// `:bridge` on an `<a>` or `<form>` element.
    Bridge(String),

    /// `:bridge-stream="url"` on any element to open an SSE connection.
    BridgeStream(String),
}

impl Element {
    /// Return `true` if the element has the named directive.
    pub fn has_directive(&self, name: &str) -> bool {
        self.directives.iter().any(|d| d.name() == name)
    }
}

impl Directive {
    /// The directive name without the leading colon.
    pub fn name(&self) -> &'static str {
        match self {
            Directive::Each { .. } => "each",
            Directive::If(_) => "if",
            Directive::ElseIf(_) => "else-if",
            Directive::Else => "else",
            Directive::Html(_) => "html",
            Directive::Island(_) => "island",
            Directive::Version(_) => "version",
            Directive::Bridge(_) => "bridge",
            Directive::BridgeStream(_) => "bridge-stream",
        }
    }
}
