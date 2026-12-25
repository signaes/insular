//! Element, template, and document analysis.

use crate::error::TemplateError;
use crate::template::ast::{Directive, Element, Node, TextChunk};

use super::analyzer::{Analyzer, BranchState};
use super::bridge::validate_bridge_element;
use super::component::analyze_component_call;
use super::directive::extract_directives_and_salt;
use super::import::{has_invalid_import_rel, is_import_element, register_import};
use super::literal::{has_literal_content, literal_nodes};
use super::text::parse_text;

impl<'a, 's> Analyzer<'a, 's> {
    pub(super) fn analyze_document(
        &mut self,
        nodes: &[mrk_parse_html::Node],
    ) -> Result<(), TemplateError> {
        let mut imports = Vec::new();
        let mut content = Vec::new();

        for node in nodes {
            if let mrk_parse_html::Node::Element(el) = node
                && is_import_element(el)
            {
                imports.push(el.clone());
                continue;
            }

            content.push(node.clone());
        }

        for el in &imports {
            if !el.children.is_empty() {
                self.diagnostics.push(self.diagnostic(
                    &el.span,
                    "imports are void elements and must not have children",
                ));
                continue;
            }

            if let Some(rel) = invalid_import_rel(el) {
                self.diagnostics.push(
                    self.diagnostic(&rel.span, "import `rel` must be exactly `insular-import`"),
                );
                continue;
            }

            register_import(self, el)?;
        }

        let analyzed = self.analyze_children(&content)?;
        self.roots = analyzed;

        Ok(())
    }

    pub(super) fn analyze_children(
        &mut self,
        nodes: &[mrk_parse_html::Node],
    ) -> Result<Vec<Node>, TemplateError> {
        let mut result = Vec::new();
        let mut branch_state = BranchState::None;

        for node in nodes {
            let Some(analyzed) = self.analyze_node(node)? else {
                continue;
            };

            let new_state = self.validate_branch_state(&analyzed, branch_state);

            if new_state != BranchState::None {
                branch_state = new_state;
            } else if !is_whitespace_text(&analyzed) {
                branch_state = BranchState::None;
            }

            result.push(analyzed);
        }

        Ok(result)
    }

    pub(super) fn analyze_node(
        &mut self,
        node: &mrk_parse_html::Node,
    ) -> Result<Option<Node>, TemplateError> {
        match node {
            mrk_parse_html::Node::Doctype(dt) => Ok(Some(Node::Doctype(dt.value.clone()))),
            mrk_parse_html::Node::Comment(c) => Ok(Some(Node::Comment(c.value.clone()))),
            mrk_parse_html::Node::Text(t) => Ok(self.analyze_text(&t.value)),
            mrk_parse_html::Node::Element(el) => self.analyze_element(el),
        }
    }

    fn analyze_text(&mut self, text: &str) -> Option<Node> {
        let chunks = parse_text(text);

        if chunks.is_empty() {
            None
        } else {
            Some(Node::Text(chunks))
        }
    }

    fn analyze_element(
        &mut self,
        el: &mrk_parse_html::Element,
    ) -> Result<Option<Node>, TemplateError> {
        if is_import_element(el) {
            return Ok(None);
        }

        if el.name == "template" {
            return self.analyze_template_element(el);
        }

        if let Some(def) = self.imports.get(&el.name).cloned() {
            return analyze_component_call(self, el, &def);
        }

        let (directives, salt, attributes) = extract_directives_and_salt(self, el)?;

        if directives.iter().any(|d| matches!(d, Directive::Island(_))) {
            self.diagnostics.push(self.diagnostic(
                &el.span,
                "`:island` is only allowed on component invocations",
            ));
        }

        if directives.iter().any(|d| matches!(d, Directive::Bridge(_))) {
            validate_bridge_element(self, el);
        }

        let children = if has_literal_content(&el.name) {
            literal_nodes(&el.children)
        } else {
            self.analyze_children(&el.children)?
        };

        Ok(Some(Node::Element(Element {
            name: el.name.clone(),
            local_name: el.local_name.clone(),
            directives,
            salt,
            attributes,
            children,
        })))
    }

    fn analyze_template_element(
        &mut self,
        el: &mrk_parse_html::Element,
    ) -> Result<Option<Node>, TemplateError> {
        if el.attributes.iter().any(|attr| attr.name == "slot") {
            self.diagnostics.push(self.diagnostic(
                &el.span,
                "<template slot=...> may only appear inside a component invocation",
            ));
            return Ok(None);
        }

        let (directives, salt, _) = extract_directives_and_salt(self, el)?;
        let children = self.analyze_children(&el.children)?;

        Ok(Some(Node::Element(Element {
            name: "template".to_string(),
            local_name: "template".to_string(),
            directives,
            salt,
            attributes: Vec::new(),
            children,
        })))
    }
}

fn is_whitespace_text(node: &Node) -> bool {
    matches!(
        node,
        Node::Text(chunks) if chunks.iter().all(|c| matches!(c, TextChunk::Static(s) if s.trim().is_empty()))
    )
}

fn invalid_import_rel(el: &mrk_parse_html::Element) -> Option<&mrk_parse_html::Attribute> {
    let rel = el.attributes.iter().find(|attr| attr.name == "rel")?;
    let value = rel.value.as_deref()?;

    if !has_invalid_import_rel(value) {
        return None;
    }

    Some(rel)
}
