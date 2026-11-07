//! Abstract syntax tree for Salt bindings.

/// A salt scope kind for resolving a target relative to the triggering element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScopeKind {
    /// Parent of the trigger, optionally filtered by a selector.
    Parent,

    /// Closest matching ancestor of the trigger.
    Closest,

    /// Children of the trigger, optionally filtered by a selector.
    Children,

    /// Siblings of the trigger, optionally filtered by a selector.
    Siblings,
}

/// A salt action argument.
#[derive(Debug, Clone)]
pub enum SaltArg {
    /// A single string literal.
    String(String),

    /// An array of string literals.
    Strings(Vec<String>),

    /// A JSON object literal, stored as a valid JSON string.
    Object(String),

    /// A scoped target relative to the triggering element.
    Scope {
        /// Scope kind (parent, closest, children, siblings).
        kind: ScopeKind,

        /// Optional selector to filter the scoped elements.
        selector: Option<String>,
    },
}

/// A salt action parsed from an `@event` attribute value.
#[derive(Debug, Clone)]
pub struct SaltAction {
    /// Action name, e.g. `toggle` or `send`.
    pub name: String,

    /// Positional action arguments.
    pub args: Vec<SaltArg>,
}

/// A salt binding parsed from an `@event.modifier[filter]` attribute.
#[derive(Debug, Clone)]
pub struct SaltBinding {
    /// DOM event name.
    pub event: String,

    /// Modifier names from `@event.modifier1.modifier2`.
    pub modifiers: Vec<String>,

    /// Filter values from `@event[filter1,filter2]`.
    pub filters: Vec<String>,

    /// Optional action; bindings with only modifiers are allowed.
    pub action: Option<SaltAction>,
}
