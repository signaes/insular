//! Helpers used by the `insular::components!` macro codegen.
//!
//! These functions are not part of the public API contract; they are
//! re-exported only so generated builder code can call them without
//! adding a dependency on `insular-core` from the generated crate.

use std::borrow::Cow;
use std::collections::BTreeMap;

use insular_core::json;
use insular_core::template::ast::{AttrChunk, Attribute as InsularAttribute, TextChunk};
use insular_core::template::salt::ast::{SaltArg, SaltBinding, ScopeKind};
use insular_core::{Props, Value};
use mrk::{Attribute, AttributeType, Element, Node, Renderable};

mod attrs;
mod salt;
#[cfg(test)]
mod tests;
mod values;

pub use self::attrs::{apply_component_stamp, apply_forwarded, apply_island};
pub use self::salt::{bridge_directive_value, salt_binding_value};
pub use self::values::{
    eval_expr, render_attribute, render_nodes, render_text_node, render_text_string,
    value_to_attribute, value_to_prop_type,
};
