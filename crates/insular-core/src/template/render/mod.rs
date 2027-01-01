//! Interpreter: renders an analyzed template to `mrk::Node` trees.

mod attribute;
mod branch;
mod component;
mod each;
mod element;
mod motion;
mod node;
mod salt;
mod slot;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use mrk::Renderable;

use crate::Value;
use crate::expr::{ExprFunctions, NoFunctions};
use crate::template::ast::{AnalyzedSlots, Node, Template};
use crate::template::motion::MotionStyleMode;

/// Context passed through rendering.
///
/// The context carries the expression function registry so that calls such as
/// `static(...)` can resolve without relying on thread-local state, plus the
/// motion style delivery mode.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    /// Function registry available to expressions during rendering.
    pub functions: &'a dyn ExprFunctions,

    /// How motion components deliver their initial declarations.
    pub motion_styles: MotionStyleMode,
}

impl Default for Context<'_> {
    fn default() -> Self {
        static NO_FUNCTIONS: NoFunctions = NoFunctions;
        Self {
            functions: &NO_FUNCTIONS,
            motion_styles: MotionStyleMode::default(),
        }
    }
}

/// Render a template to a string.
pub fn render(
    template: &Template,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
) -> String {
    render_with_context(template, props, slots, &Context::default())
}

/// Render a template to a string with an explicit function registry.
pub fn render_with_context(
    template: &Template,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    ctx: &Context,
) -> String {
    let nodes = render_nodes_with_context(&template.roots, props, slots, ctx);
    nodes.iter().map(mrk::Node::render).collect()
}

/// Render a sequence of analyzed nodes.
pub fn render_nodes(
    nodes: &[Node],
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
) -> Vec<mrk::Node> {
    render_nodes_with_context(nodes, props, slots, &Context::default())
}

/// Render a sequence of analyzed nodes with an explicit function registry.
pub fn render_nodes_with_context(
    nodes: &[Node],
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    ctx: &Context,
) -> Vec<mrk::Node> {
    node::render_node_list(nodes, props, slots, &BTreeMap::new(), ctx)
}
