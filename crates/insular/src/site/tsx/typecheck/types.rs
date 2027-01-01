//! Semantic type model and a focused TypeScript-subset type parser.

use std::collections::{BTreeMap, BTreeSet};

use oxc_ast::ast::{
    ArrayExpressionElement, Declaration, Expression, ObjectPropertyKind, Program, Statement,
    TSLiteral, TSSignature, TSType, UnaryOperator,
};
use oxc_syntax::operator::BinaryOperator;

use crate::site::text::literal_text;
use crate::site::tsx::TsxValue;
use crate::site::tsx::manifest::property_key;

/// Type aliases visible in the component module.
pub(super) type Aliases<'a> = BTreeMap<String, &'a TSType<'a>>;

/// One property of an object semantic type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SemProp {
    pub(super) optional: bool,
    pub(super) ty: SemType,
}

/// The TypeScript subset the Insular semantic pass reasons about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SemType {
    Unknown,
    Null,
    Boolean,
    BooleanLiteral(bool),
    Number,
    String,
    StringLiteral(String),
    Array(Box<SemType>),
    Object(BTreeMap<String, SemProp>),
    Union(Vec<SemType>),
}

/// Collect module-level type aliases by name (first declaration wins).
pub(super) fn collect_aliases<'a>(program: &'a Program<'a>) -> Aliases<'a> {
    let mut aliases = BTreeMap::new();
    for statement in &program.body {
        let declaration = match statement {
            Statement::TSTypeAliasDeclaration(alias) => Some(alias.as_ref()),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::TSTypeAliasDeclaration(alias) => Some(alias.as_ref()),
                _ => None,
            },
            _ => None,
        };
        if let Some(alias) = declaration {
            aliases
                .entry(alias.id.name.to_string())
                .or_insert(&alias.type_annotation);
        }
    }
    aliases
}

/// Convert a TypeScript AST type into the semantic subset.
pub(super) fn convert_type(ty: &TSType<'_>, aliases: &Aliases<'_>) -> SemType {
    convert_type_at(ty, aliases, 8)
}

fn convert_type_at(ty: &TSType<'_>, aliases: &Aliases<'_>, depth: u8) -> SemType {
    if depth == 0 {
        return SemType::Unknown;
    }
    match ty {
        TSType::TSStringKeyword(_) => SemType::String,
        TSType::TSNumberKeyword(_) => SemType::Number,
        TSType::TSBooleanKeyword(_) => SemType::Boolean,
        TSType::TSNullKeyword(_) => SemType::Null,
        TSType::TSArrayType(array) => SemType::Array(Box::new(convert_type_at(
            &array.element_type,
            aliases,
            depth - 1,
        ))),
        TSType::TSTupleType(tuple) => {
            let items = tuple
                .element_types
                .iter()
                .map(|element| convert_tuple_element(element, aliases, depth - 1))
                .collect();
            SemType::Array(Box::new(SemType::Union(items)))
        }
        TSType::TSUnionType(union) => SemType::Union(
            union
                .types
                .iter()
                .map(|member| convert_type_at(member, aliases, depth - 1))
                .collect(),
        ),
        TSType::TSTypeLiteral(literal) => object_type(literal, aliases, depth - 1),
        TSType::TSTypeOperatorType(operator) => {
            convert_type_at(&operator.type_annotation, aliases, depth - 1)
        }
        TSType::TSParenthesizedType(paren) => {
            convert_type_at(&paren.type_annotation, aliases, depth - 1)
        }
        TSType::TSLiteralType(literal) => match &literal.literal {
            TSLiteral::StringLiteral(text) => SemType::StringLiteral(literal_text(text)),
            TSLiteral::BooleanLiteral(flag) => SemType::BooleanLiteral(flag.value),
            TSLiteral::NumericLiteral(_) => SemType::Number,
            _ => SemType::Unknown,
        },
        TSType::TSTypeReference(reference) => convert_reference(reference, aliases, depth - 1),
        _ => SemType::Unknown,
    }
}

fn convert_tuple_element(
    element: &oxc_ast::ast::TSTupleElement<'_>,
    aliases: &Aliases<'_>,
    depth: u8,
) -> SemType {
    match element.as_ts_type() {
        Some(ty) => convert_type_at(ty, aliases, depth),
        None => SemType::Unknown,
    }
}

fn convert_reference(
    reference: &oxc_ast::ast::TSTypeReference<'_>,
    aliases: &Aliases<'_>,
    depth: u8,
) -> SemType {
    let oxc_ast::ast::TSTypeName::IdentifierReference(identifier) = &reference.type_name else {
        return SemType::Unknown;
    };
    let name = identifier.name.as_str();
    if name == "Array" || name == "Readonly" {
        let Some(argument) = reference
            .type_arguments
            .as_ref()
            .and_then(|arguments| arguments.params.first())
        else {
            return SemType::Unknown;
        };
        let inner = convert_type_at(argument, aliases, depth);
        if name == "Array" {
            return SemType::Array(Box::new(inner));
        }
        return inner;
    }
    let Some(alias) = aliases.get(name) else {
        return SemType::Unknown;
    };
    if depth == 0 {
        return SemType::Unknown;
    }
    convert_type_at(alias, aliases, depth - 1)
}

fn object_type(
    literal: &oxc_ast::ast::TSTypeLiteral<'_>,
    aliases: &Aliases<'_>,
    depth: u8,
) -> SemType {
    let mut props = BTreeMap::new();
    for member in &literal.members {
        let TSSignature::TSPropertySignature(property) = member else {
            return SemType::Unknown;
        };
        let Some(name) = property_key(&property.key) else {
            return SemType::Unknown;
        };
        let ty = property
            .type_annotation
            .as_ref()
            .map(|annotation| convert_type_at(&annotation.type_annotation, aliases, depth))
            .unwrap_or(SemType::Unknown);
        props.insert(
            name,
            SemProp {
                optional: property.optional,
                ty,
            },
        );
    }
    SemType::Object(props)
}

fn string_literals(ty: &SemType) -> Vec<String> {
    match ty {
        SemType::StringLiteral(text) => vec![text.clone()],
        SemType::Union(members) => {
            let mut values = Vec::new();
            for member in members {
                let literals = string_literals(member);
                if literals.is_empty() {
                    return Vec::new();
                }
                values.extend(literals);
            }
            values
        }
        _ => Vec::new(),
    }
}

/// Whether an evaluated value structurally matches a semantic type.
pub(super) fn value_matches(value: &TsxValue, ty: &SemType) -> bool {
    match ty {
        SemType::Unknown => true,
        SemType::Null => matches!(value, TsxValue::Null),
        SemType::Boolean => matches!(value, TsxValue::Boolean(_)),
        SemType::BooleanLiteral(expected) => {
            matches!(value, TsxValue::Boolean(actual) if actual == expected)
        }
        SemType::Number => matches!(value, TsxValue::Number(_)),
        SemType::String => matches!(value, TsxValue::String(_)),
        SemType::StringLiteral(expected) => {
            matches!(value, TsxValue::String(actual) if actual == expected)
        }
        SemType::Array(element) => match value {
            TsxValue::Array(items) => items.iter().all(|item| value_matches(item, element)),
            _ => false,
        },
        SemType::Object(props) => {
            let TsxValue::Object(map) = value else {
                return false;
            };
            let all_required = props
                .iter()
                .all(|(key, prop)| prop.optional || map.contains_key(key));
            let all_typed = props.iter().all(|(key, prop)| match map.get(key) {
                Some(item) => value_matches(item, &prop.ty),
                None => prop.optional,
            });
            let no_extra = map.keys().all(|key| props.contains_key(key));
            all_required && all_typed && no_extra
        }
        SemType::Union(members) => members.iter().any(|member| value_matches(value, member)),
    }
}

/// Detect a common string-literal discriminant field across state variants.
pub(super) fn discriminant_expectations(ty: &SemType) -> Option<(String, Vec<String>)> {
    let variants: Vec<&SemType> = match ty {
        SemType::Union(members) => members.iter().collect(),
        other => vec![other],
    };
    let objects: Vec<&BTreeMap<String, SemProp>> = variants
        .iter()
        .map(|variant| match variant {
            SemType::Object(props) => Some(props),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let first = objects.first()?;
    let mut common: BTreeSet<String> = first.keys().cloned().collect();
    for object in &objects[1..] {
        common.retain(|key| object.contains_key(key));
    }
    let mut candidates: Vec<String> = Vec::new();
    if common.contains("kind") {
        candidates.push("kind".to_string());
    }
    candidates.extend(common.into_iter().filter(|key| key != "kind"));
    for key in candidates {
        let mut values = BTreeSet::new();
        let mut literal = true;
        for object in &objects {
            let literals = object
                .get(&key)
                .map(|prop| string_literals(&prop.ty))
                .unwrap_or_default();
            if literals.is_empty() {
                literal = false;
                break;
            }
            values.extend(literals);
        }
        if literal && !values.is_empty() {
            return Some((key, values.into_iter().collect()));
        }
    }
    None
}

/// Whether the actual type is assignable to the expected type.
pub(super) fn types_assignable(actual: &SemType, expected: &SemType) -> bool {
    if matches!(actual, SemType::Unknown) || matches!(expected, SemType::Unknown) {
        return true;
    }
    if let SemType::Union(members) = actual {
        return members
            .iter()
            .all(|member| types_assignable(member, expected));
    }
    if let SemType::Union(members) = expected {
        return members
            .iter()
            .any(|member| types_assignable(actual, member));
    }
    match (actual, expected) {
        (SemType::Null, SemType::Null) => true,
        (SemType::Boolean, SemType::Boolean) => true,
        (SemType::BooleanLiteral(actual), SemType::Boolean) => {
            let _ = actual;
            true
        }
        (SemType::BooleanLiteral(actual), SemType::BooleanLiteral(expected)) => actual == expected,
        (SemType::Number, SemType::Number) => true,
        (SemType::String, SemType::String) => true,
        (SemType::StringLiteral(_), SemType::String) => true,
        (SemType::StringLiteral(actual), SemType::StringLiteral(expected)) => actual == expected,
        (SemType::Array(actual), SemType::Array(expected)) => types_assignable(actual, expected),
        (SemType::Object(actual), SemType::Object(expected)) => {
            expected
                .iter()
                .all(|(key, expected_prop)| match actual.get(key) {
                    Some(actual_prop) => {
                        if actual_prop.optional && !expected_prop.optional {
                            return false;
                        }
                        types_assignable(&actual_prop.ty, &expected_prop.ty)
                    }
                    None => expected_prop.optional,
                })
        }
        _ => false,
    }
}

/// Infer a semantic type from a declarative expression (best effort).
pub(super) fn infer_expression_type(expression: &Expression<'_>, aliases: &Aliases<'_>) -> SemType {
    match expression {
        Expression::BooleanLiteral(literal) => SemType::BooleanLiteral(literal.value),
        Expression::NullLiteral(_) => SemType::Null,
        Expression::NumericLiteral(_) => SemType::Number,
        Expression::StringLiteral(literal) => SemType::StringLiteral(literal_text(literal)),
        Expression::TemplateLiteral(_) => SemType::String,
        Expression::ObjectExpression(object) => infer_object_type(object, aliases),
        Expression::ArrayExpression(array) => infer_array_type(array, aliases),
        Expression::UnaryExpression(unary) => match unary.operator {
            UnaryOperator::LogicalNot => SemType::Boolean,
            UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus => SemType::Number,
            UnaryOperator::Typeof => SemType::String,
            _ => SemType::Unknown,
        },
        Expression::BinaryExpression(binary) => infer_binary_type(binary, aliases),
        Expression::ConditionalExpression(conditional) => SemType::Union(vec![
            infer_expression_type(&conditional.consequent, aliases),
            infer_expression_type(&conditional.alternate, aliases),
        ]),
        Expression::TSAsExpression(cast) => infer_expression_type(&cast.expression, aliases),
        Expression::ParenthesizedExpression(paren) => {
            infer_expression_type(&paren.expression, aliases)
        }
        Expression::TSSatisfiesExpression(satisfies) => {
            infer_expression_type(&satisfies.expression, aliases)
        }
        Expression::TSNonNullExpression(non_null) => {
            infer_expression_type(&non_null.expression, aliases)
        }
        Expression::TSInstantiationExpression(instantiation) => {
            infer_expression_type(&instantiation.expression, aliases)
        }
        _ => SemType::Unknown,
    }
}

fn infer_object_type(
    object: &oxc_ast::ast::ObjectExpression<'_>,
    aliases: &Aliases<'_>,
) -> SemType {
    let mut props = BTreeMap::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return SemType::Unknown;
        };
        if property.key.is_computed() {
            return SemType::Unknown;
        }
        let Some(name) = property_key(&property.key) else {
            return SemType::Unknown;
        };
        props.insert(
            name,
            SemProp {
                optional: false,
                ty: infer_expression_type(&property.value, aliases),
            },
        );
    }
    SemType::Object(props)
}

fn infer_array_type(array: &oxc_ast::ast::ArrayExpression<'_>, aliases: &Aliases<'_>) -> SemType {
    let mut items = Vec::new();
    for element in &array.elements {
        let ArrayExpressionElement::SpreadElement(_) = element else {
            if let Some(expression) = element.as_expression() {
                items.push(infer_expression_type(expression, aliases));
            }
            continue;
        };
        return SemType::Unknown;
    }
    let element = if items.is_empty() {
        SemType::Unknown
    } else {
        SemType::Union(items)
    };
    SemType::Array(Box::new(element))
}

fn infer_binary_type(
    binary: &oxc_ast::ast::BinaryExpression<'_>,
    aliases: &Aliases<'_>,
) -> SemType {
    match binary.operator {
        BinaryOperator::Equality
        | BinaryOperator::StrictEquality
        | BinaryOperator::Inequality
        | BinaryOperator::StrictInequality
        | BinaryOperator::LessThan
        | BinaryOperator::LessEqualThan
        | BinaryOperator::GreaterThan
        | BinaryOperator::GreaterEqualThan => SemType::Boolean,
        BinaryOperator::Addition => {
            let left = infer_expression_type(&binary.left, aliases);
            let right = infer_expression_type(&binary.right, aliases);
            let string_like =
                |ty: &SemType| matches!(ty, SemType::String | SemType::StringLiteral(_));
            let number_like = |ty: &SemType| matches!(ty, SemType::Number);
            if string_like(&left) || string_like(&right) {
                SemType::String
            } else if number_like(&left) && number_like(&right) {
                SemType::Number
            } else {
                SemType::Unknown
            }
        }
        BinaryOperator::Subtraction
        | BinaryOperator::Multiplication
        | BinaryOperator::Division
        | BinaryOperator::Remainder
        | BinaryOperator::Exponential
        | BinaryOperator::BitwiseOR
        | BinaryOperator::BitwiseXOR
        | BinaryOperator::BitwiseAnd
        | BinaryOperator::ShiftLeft
        | BinaryOperator::ShiftRight
        | BinaryOperator::ShiftRightZeroFill => SemType::Number,
        _ => SemType::Unknown,
    }
}
