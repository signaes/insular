//! Analyzed AST produced by the template analyzer and consumed by the
//! interpreter.

mod component;
mod directive;
mod element;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

use crate::expr::Expr;

pub use self::component::{BuiltinComponent, ComponentCall, ComponentDef};
pub use self::directive::Directive;
pub use self::element::{AttrChunk, Attribute, Element};
pub use crate::template::salt::ast::{SaltAction, SaltArg, SaltBinding, ScopeKind};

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
