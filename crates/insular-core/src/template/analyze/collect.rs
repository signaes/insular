//! Inferred prop-name collection from expressions across the analyzed tree.

use std::collections::BTreeSet;

use crate::expr::Expr;
use crate::template::ast::{AttrChunk, Directive, Node, TextChunk};

use super::analyzer::Analyzer;

impl<'a, 's> Analyzer<'a, 's> {
    pub(super) fn collect_prop_names(&mut self) {
        let mut seen = BTreeSet::new();
        let mut names = Vec::new();

        self.collect_prop_names_in_nodes(
            &self.roots.clone(),
            &mut seen,
            &mut names,
            &BTreeSet::new(),
        );

        for nodes in self.named_slots.values() {
            self.collect_prop_names_in_nodes(nodes, &mut seen, &mut names, &BTreeSet::new());
        }

        self.prop_names = names;
    }

    fn collect_prop_names_in_nodes(
        &self,
        nodes: &[Node],
        seen: &mut BTreeSet<String>,
        names: &mut Vec<String>,
        locals: &BTreeSet<String>,
    ) {
        for node in nodes {
            self.collect_prop_names_in_node(node, seen, names, locals);
        }
    }

    fn collect_prop_names_in_node(
        &self,
        node: &Node,
        seen: &mut BTreeSet<String>,
        names: &mut Vec<String>,
        locals: &BTreeSet<String>,
    ) {
        match node {
            Node::Text(chunks) => {
                for chunk in chunks {
                    if let TextChunk::Expr(expr) = chunk {
                        self.collect_expr_roots(expr, seen, names, locals);
                    }
                }
            }
            Node::Element(el) => {
                let mut scoped_locals: Option<BTreeSet<String>> = None;

                for directive in &el.directives {
                    match directive {
                        Directive::If(expr) | Directive::ElseIf(expr) | Directive::Html(expr) => {
                            self.collect_expr_roots(expr, seen, names, locals);
                        }
                        Directive::Each {
                            binding,
                            index,
                            expr,
                        } => {
                            self.collect_expr_roots(expr, seen, names, locals);
                            let mut scoped = locals.clone();
                            scoped.insert(binding.clone());

                            if let Some(name) = index {
                                scoped.insert(name.clone());
                            }
                            scoped_locals = Some(scoped);
                        }
                        Directive::Bridge(_)
                        | Directive::BridgeStream(_)
                        | Directive::Else
                        | Directive::Island(_)
                        | Directive::Version(_) => {}
                    }
                }

                let locals = scoped_locals.as_ref().unwrap_or(locals);

                for attr in &el.attributes {
                    for chunk in &attr.value {
                        if let AttrChunk::Expr(expr) = chunk {
                            self.collect_expr_roots(expr, seen, names, locals);
                        }
                    }
                }

                self.collect_prop_names_in_nodes(&el.children, seen, names, locals);
            }
            Node::Component(call) => {
                let mut scoped_locals: Option<BTreeSet<String>> = None;

                for directive in &call.directives {
                    match directive {
                        Directive::If(expr) | Directive::ElseIf(expr) | Directive::Html(expr) => {
                            self.collect_expr_roots(expr, seen, names, locals);
                        }
                        Directive::Each {
                            binding,
                            index,
                            expr,
                        } => {
                            self.collect_expr_roots(expr, seen, names, locals);
                            let mut scoped = locals.clone();
                            scoped.insert(binding.clone());

                            if let Some(name) = index {
                                scoped.insert(name.clone());
                            }
                            scoped_locals = Some(scoped);
                        }
                        Directive::Bridge(_)
                        | Directive::BridgeStream(_)
                        | Directive::Else
                        | Directive::Island(_)
                        | Directive::Version(_) => {}
                    }
                }

                let locals = scoped_locals.as_ref().unwrap_or(locals);

                for chunks in call.props.values() {
                    for chunk in chunks {
                        if let AttrChunk::Expr(expr) = chunk {
                            self.collect_expr_roots(expr, seen, names, locals);
                        }
                    }
                }

                for attr in &call.forwarded {
                    for chunk in &attr.value {
                        if let AttrChunk::Expr(expr) = chunk {
                            self.collect_expr_roots(expr, seen, names, locals);
                        }
                    }
                }

                self.collect_prop_names_in_nodes(&call.default_slot, seen, names, locals);

                for slot in call.named_slots.values() {
                    self.collect_prop_names_in_nodes(slot, seen, names, locals);
                }
            }
            Node::Raw(_) | Node::Doctype(_) | Node::Comment(_) => {}
        }
    }

    fn collect_expr_roots(
        &self,
        expr: &Expr,
        seen: &mut BTreeSet<String>,
        names: &mut Vec<String>,
        locals: &BTreeSet<String>,
    ) {
        for name in expr.root_identifiers() {
            if locals.contains(&name) {
                continue;
            }

            if seen.insert(name.clone()) {
                names.push(name);
            }
        }
    }
}
