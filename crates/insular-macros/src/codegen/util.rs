//! Small helper predicates and name utilities used by both lowering and
//! runtime code generation.

mod naming;
mod path;
mod predicates;

pub(crate) use naming::{pascal_case, safe_ident};
pub(crate) use path::{component_path, normalize_path};
pub(crate) use predicates::{
    as_element, has_runtime_directives, is_branch_continuation, is_branch_continuation_at,
    is_if_lead, is_single_non_branch_node, needs_runtime_element, simple_path,
};
