//! Text access helpers for oxc string nodes.
//!
//! Oxc stores JavaScript string values as WTF-8 so lone surrogates survive a
//! parse. `JSStr::as_str` returns `None` for those values; diagnostics and
//! template lowering still need deterministic text, so fall back to the
//! escaped display form.

use oxc_ast::ast::{StringLiteral, TemplateElementValue};

/// Text of a string literal, escaping lone surrogates.
pub(crate) fn literal_text(literal: &StringLiteral<'_>) -> String {
    match literal.value.as_str() {
        Some(text) => text.to_owned(),
        None => literal.value.display().to_string(),
    }
}

/// Text of a template element, preferring the cooked value when valid.
pub(crate) fn template_value_text(value: &TemplateElementValue<'_>) -> String {
    match &value.cooked {
        Some(cooked) => match cooked.as_str() {
            Some(text) => text.to_owned(),
            None => cooked.display().to_string(),
        },
        None => value.raw.as_str().to_owned(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use oxc_allocator::Allocator;
    use oxc_ast::ast::{Expression, Statement};
    use oxc_parser::Parser;
    use oxc_span::SourceType;

    use super::{literal_text, template_value_text};

    #[rustfmt::skip]
    fn string_text(source: &str) -> String {
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
        let Statement::VariableDeclaration(declaration) = &parsed.program.body[0] else { panic!() };
        let Some(initializer) = &declaration.declarations[0].init else { panic!() };
        let Expression::StringLiteral(literal) = initializer else { panic!() };
        literal_text(literal)
    }

    #[rustfmt::skip]
    fn template_text(source: &str) -> String {
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
        let Statement::VariableDeclaration(declaration) = &parsed.program.body[0] else { panic!() };
        let Some(initializer) = &declaration.declarations[0].init else { panic!() };
        let Expression::TemplateLiteral(template) = initializer else { panic!() };
        template_value_text(&template.quasis[0].value)
    }

    #[test]
    fn literal_text_uses_utf8_and_escapes_lone_surrogates() {
        assert_eq!(string_text(r#"const a = "plain";"#), "plain");
        assert_eq!(string_text(r#"const a = "\uD800";"#), r"\ud800");
    }

    #[test]
    fn template_value_text_prefers_cooked_and_falls_back() {
        assert_eq!(template_text("const a = `cooked`;"), "cooked");
        assert_eq!(template_text(r#"const a = `\uD800`;"#), r"\ud800");
        assert_eq!(template_text(r#"const a = `\unicode`;"#), r"\unicode");
    }
}
