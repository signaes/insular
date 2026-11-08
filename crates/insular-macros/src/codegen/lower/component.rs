//! Lower component invocations into runtime helper calls.

use proc_macro2::{Ident, Span, TokenStream as TokenStream2};
use quote::quote;

use insular_core::template::ast::ComponentCall;

impl super::super::Codegen {
    pub(crate) fn lower_component(&mut self, call: &ComponentCall) -> TokenStream2 {
        let key = self.fresh_synth();
        let helper = self.component_helper(&key, call);
        self.helpers.push(helper);
        let key_ident = Ident::new(&key, Span::call_site());
        quote! {
            ::insular::mrk_components::Expr::Eval {
                key: ::std::borrow::Cow::Borrowed(stringify!(#key_ident)),
                path: ::std::vec::Vec::new(),
            }
        }
    }
}
