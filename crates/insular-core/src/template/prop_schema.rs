//! Sidecar-derived prop schemas used for template and fixture checking.

use crate::Value;
use crate::template::ast::AttrChunk;

/// The subset of TypeScript types that sidecar checking can enforce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComponentPropKind {
    /// An unconstrained or complex TypeScript type (declaration-only).
    Any,

    /// A string value.
    String,

    /// A numeric value.
    Number,

    /// A boolean value.
    Boolean,

    /// A union of string literal types.
    StringLiterals(Vec<String>),
}

/// One prop declared by a component `types.ts` sidecar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentProp {
    /// Prop name as received by the component template.
    pub name: String,

    /// Whether the prop may be omitted.
    pub optional: bool,

    /// Original TypeScript type text for diagnostics and declarations.
    pub type_text: String,

    /// Checkable type classification extracted from the TypeScript type.
    pub kind: ComponentPropKind,
}

impl ComponentProp {
    /// Check a statically known template attribute value against this prop.
    ///
    /// Returns `None` when the value is valid or dynamic, or a diagnostic
    /// message when a literal value violates the declared type.
    pub fn check_template_value(&self, chunks: &[AttrChunk]) -> Option<String> {
        let mut text = String::new();

        for chunk in chunks {
            match chunk {
                AttrChunk::Static(value) => text.push_str(value),
                AttrChunk::Expr(_) => return None,
            }
        }

        match &self.kind {
            ComponentPropKind::Any => None,
            ComponentPropKind::String if text.is_empty() => {
                Some(format!("prop `{}` must not be empty", self.name))
            }
            ComponentPropKind::String => None,
            ComponentPropKind::Number if is_number_text(&text) => None,
            ComponentPropKind::Number => Some(self.mismatch_message(&format!("{text:?}"))),
            ComponentPropKind::Boolean if is_boolean_text(&text) => None,
            ComponentPropKind::Boolean => Some(self.mismatch_message(&format!("{text:?}"))),
            ComponentPropKind::StringLiterals(values) if values.contains(&text) => None,
            ComponentPropKind::StringLiterals(_) => {
                Some(self.mismatch_message(&format!("{text:?}")))
            }
        }
    }

    /// Check a JSON fixture value against this prop.
    ///
    /// Returns `None` when the value matches, or a diagnostic message when it
    /// violates the declared type.
    pub fn check_fixture_value(&self, value: &Value) -> Option<String> {
        match &self.kind {
            ComponentPropKind::Any => None,
            ComponentPropKind::String => match value {
                Value::Str(_) => None,
                _ => Some(format!("prop `{}` must be a string", self.name)),
            },
            ComponentPropKind::Number => match value {
                Value::Int(_) | Value::Float(_) => None,
                _ => Some(format!("prop `{}` must be a number", self.name)),
            },
            ComponentPropKind::Boolean => match value {
                Value::Bool(_) => None,
                _ => Some(format!("prop `{}` must be a boolean", self.name)),
            },
            ComponentPropKind::StringLiterals(values) => match value {
                Value::Str(text) if values.iter().any(|allowed| allowed == text.as_ref()) => None,
                _ => Some(format!(
                    "prop `{}` must be one of `{}`; got {}",
                    self.name,
                    values.join(", "),
                    value.to_json()
                )),
            },
        }
    }

    /// Format a type mismatch message using a rendered representation of the
    /// rejected value.
    pub fn mismatch_message(&self, actual: &str) -> String {
        match &self.kind {
            ComponentPropKind::StringLiterals(values) => format!(
                "prop `{}` must be one of {}; got {actual}",
                self.name,
                values.join(", ")
            ),
            ComponentPropKind::String => {
                format!("prop `{}` must be a string; got {actual}", self.name)
            }
            ComponentPropKind::Number => {
                format!("prop `{}` must be a number; got {actual}", self.name)
            }
            ComponentPropKind::Boolean => {
                format!("prop `{}` must be a boolean; got {actual}", self.name)
            }
            ComponentPropKind::Any => String::new(),
        }
    }
}

fn is_number_text(text: &str) -> bool {
    text.trim()
        .parse::<f64>()
        .is_ok_and(|number| number.is_finite())
}

fn is_boolean_text(text: &str) -> bool {
    text.is_empty() || text == "true" || text == "false"
}

/// The prop contract extracted from one component sidecar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComponentProps {
    props: Vec<ComponentProp>,
}

impl ComponentProps {
    /// Build a schema from declared props in declaration order.
    pub fn new(props: Vec<ComponentProp>) -> Self {
        Self { props }
    }

    /// Declared props in source order.
    pub fn props(&self) -> &[ComponentProp] {
        &self.props
    }

    /// Find a declared prop by name.
    pub fn prop(&self, name: &str) -> Option<&ComponentProp> {
        self.props.iter().find(|prop| prop.name == name)
    }
}
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
