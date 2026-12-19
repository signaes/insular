//! Code generation: turn an analyzed `insular` template AST into a
//! typed builder that constructs a static `mrk_components::Component`.
//!
//! The generated builder keeps as much structure as possible in the
//! static `Component` tree. Anything that needs runtime evaluation
//! (interpolation, directives, component calls, slots with fallbacks)
//! is lowered into a synthetic prop and a private helper method that
//! returns `PropType::Nodes` (or `PropType::String` for attributes).

use std::path::PathBuf;

use proc_macro2::TokenStream as TokenStream2;

mod builder;
mod lower;
mod runtime;
mod tokens;
mod util;

pub(crate) use builder::generate_component;
pub(crate) use runtime::branch_condition_tokens;
pub(crate) use tokens::*;
pub(crate) use util::*;

/// Shared code generation state.
pub(crate) struct Codegen {
    /// Root directory of the component tree being compiled.
    pub(crate) root_dir: PathBuf,
    /// Path of the current `.html` file.
    pub(crate) current_file: PathBuf,
    /// Counter for synthetic helper names.
    pub(crate) synth_count: usize,
    /// Ordered list of synthetic helper keys to call from `nodes()`.
    pub(crate) synth_keys: Vec<String>,
    /// Generated helper functions emitted into the builder `impl`.
    pub(crate) helpers: Vec<TokenStream2>,
}

impl Codegen {
    /// Allocate a fresh synthetic helper key.
    pub(crate) fn fresh_synth(&mut self) -> String {
        let n = self.synth_count;
        self.synth_count += 1;
        let key = format!("__synth_{n}");
        self.synth_keys.push(key.clone());
        key
    }
}
