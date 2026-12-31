//! Component invocation and definition AST nodes.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

use super::{AttrChunk, Attribute, Directive, Node, SaltBinding, Template};
use crate::Value;

/// Built-in component kinds shipped by Insular itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinComponent {
    /// The generic motion primitive imported from `insular:motion`.
    Motion,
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

    /// Default `state` props for precompiled stateful components (TSX).
    pub default_state: Option<Value>,

    /// When the component requests local CSS scoping, this is the hashed
    /// scope class (e.g. `insular-component-scope-a1b2c3d4`) that is added
    /// to every component root and used to prefix its CSS selectors.
    pub scope_class: Option<String>,

    /// Built-in component kind, absent for ordinary file-backed components.
    pub builtin: Option<BuiltinComponent>,
}
