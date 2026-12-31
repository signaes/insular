//! Template expression asset reference checking.

use std::path::Path;

use insular_core::{Diagnostic, Template, Value};

use super::Site;

fn is_asset_helper_name(name: &str) -> bool {
    name == "static" || name == "components"
}

impl Site {
    pub(super) fn check_template_assets(
        &self,
        template: &Template,
        path: &Path,
        manifest: &crate::site::assets::AssetManifest,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        use insular_core::template::ast::{AttrChunk, Directive, Node, TextChunk};

        let mut queue: Vec<&Node> = template.analyzed().roots.iter().collect();

        while let Some(node) = queue.pop() {
            match node {
                Node::Element(el) => {
                    for directive in &el.directives {
                        if let Directive::Each { expr, .. }
                        | Directive::If(expr)
                        | Directive::ElseIf(expr)
                        | Directive::Html(expr) = directive
                        {
                            Self::check_expr_assets(expr, path, manifest, diagnostics);
                        }
                    }

                    for attr in &el.attributes {
                        for chunk in &attr.value {
                            if let AttrChunk::Expr(expr) = chunk {
                                Self::check_expr_assets(expr, path, manifest, diagnostics);
                            }
                        }
                    }
                    queue.extend(el.children.iter());
                }
                Node::Component(cc) => {
                    for attr in &cc.forwarded {
                        for chunk in &attr.value {
                            if let AttrChunk::Expr(expr) = chunk {
                                Self::check_expr_assets(expr, path, manifest, diagnostics);
                            }
                        }
                    }

                    for chunks in cc.props.values() {
                        for chunk in chunks {
                            if let AttrChunk::Expr(expr) = chunk {
                                Self::check_expr_assets(expr, path, manifest, diagnostics);
                            }
                        }
                    }

                    for directive in &cc.directives {
                        if let Directive::Each { expr, .. }
                        | Directive::If(expr)
                        | Directive::ElseIf(expr)
                        | Directive::Html(expr) = directive
                        {
                            Self::check_expr_assets(expr, path, manifest, diagnostics);
                        }
                    }
                    queue.extend(cc.default_slot.iter());

                    for children in cc.named_slots.values() {
                        queue.extend(children.iter());
                    }
                }
                Node::Text(chunks) => {
                    for chunk in chunks {
                        if let TextChunk::Expr(expr) = chunk {
                            Self::check_expr_assets(expr, path, manifest, diagnostics);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn check_call_asset(
        name: &str,
        args: &[insular_core::expr::Expr],
        path: &Path,
        manifest: &crate::site::assets::AssetManifest,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        if !is_asset_helper_name(name) {
            return;
        }

        if args.len() != 1 {
            return;
        }

        let insular_core::expr::Expr::Literal(Value::Str(arg)) = &args[0] else {
            return;
        };

        let exists = if name == "static" {
            manifest.static_url(arg).is_some()
        } else {
            manifest.component_url(arg).is_some()
        };

        if !exists {
            diagnostics.push(Diagnostic::new(
                path,
                1,
                1,
                format!("missing asset `{name}('{arg}')`"),
            ));
        }
    }

    fn check_expr_assets(
        expr: &insular_core::expr::Expr,
        path: &Path,
        manifest: &crate::site::assets::AssetManifest,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        use insular_core::expr::Expr;

        match expr {
            Expr::Call { name, args } => {
                Self::check_call_asset(name, args, path, manifest, diagnostics);

                for arg in args {
                    Self::check_expr_assets(arg, path, manifest, diagnostics);
                }
            }
            Expr::Not(inner) => Self::check_expr_assets(inner, path, manifest, diagnostics),
            Expr::Conditional {
                test,
                consequent,
                alternate,
            } => {
                Self::check_expr_assets(test, path, manifest, diagnostics);
                Self::check_expr_assets(consequent, path, manifest, diagnostics);
                Self::check_expr_assets(alternate, path, manifest, diagnostics);
            }
            Expr::Array(items) => {
                for item in items {
                    Self::check_expr_assets(item, path, manifest, diagnostics);
                }
            }
            Expr::Object(entries) => {
                for value in entries.values() {
                    Self::check_expr_assets(value, path, manifest, diagnostics);
                }
            }
            Expr::Or(left, right)
            | Expr::And(left, right)
            | Expr::Eq(left, right)
            | Expr::Ne(left, right)
            | Expr::Lt(left, right)
            | Expr::Le(left, right)
            | Expr::Gt(left, right)
            | Expr::Ge(left, right)
            | Expr::Coalesce(left, right) => {
                Self::check_expr_assets(left, path, manifest, diagnostics);
                Self::check_expr_assets(right, path, manifest, diagnostics);
            }
            _ => {}
        }
    }
}
