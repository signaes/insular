//! Runtime code generation for the `:each` directive.

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

use insular_core::expr::Expr as InsularExpr;
use insular_core::template::ast::Element;

use super::super::expr_tokens;

impl super::super::Codegen {
    pub(crate) fn build_each_runtime(
        &mut self,
        el: &Element,
        binding: &str,
        index: Option<&str>,
        expr: &InsularExpr,
    ) -> TokenStream2 {
        let binding = binding.to_string();
        let index_tokens = match index {
            Some(i) => {
                let i = i.to_string();
                quote! { Some(#i) }
            }
            None => quote! { ::std::option::Option::<&str>::None },
        };
        let expr_tokens = expr_tokens(expr);
        let item_body = self.render_element_runtime(el);
        quote! {
            {
                let list = ::insular::codegen::eval_expr(&#expr_tokens, props, locals);
                let mut out: ::std::vec::Vec<::insular::Node> = ::std::vec::Vec::new();

                if let ::insular::Value::List(items) = list {
                    for (position, item) in items.into_iter().enumerate() {
                        let mut locals = locals.clone();
                        locals.insert(#binding.to_string(), item);

                        match #index_tokens {
                            ::std::option::Option::Some(idx) => {
                                locals.insert(
                                    idx.to_string(),
                                    ::insular::Value::from(position as i64),
                                );
                            }
                            ::std::option::Option::None => {}
                        }

                        let locals = &locals;
                        out.extend(#item_body);
                    }
                }
                out
            }
        }
    }
}
