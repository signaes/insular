//! Expression and statement evaluation for the deterministic TSX evaluator.

use oxc_ast::ast::{
    ArrayExpressionElement, ArrowFunctionBody, BindingPattern, CallExpression, Expression,
    FunctionBody, ObjectExpression, ObjectPropertyKind, PropertyKey, Statement, TemplateLiteral,
};
use oxc_span::GetSpan;
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};

use super::ops;
use super::{EvalError, Evaluator};
use crate::site::text::{literal_text, template_value_text};
use crate::site::tsx::TsxValue;

pub(super) fn eval_expression(
    evaluator: &mut Evaluator<'_>,
    expression: &Expression<'_>,
) -> Result<TsxValue, EvalError> {
    let offset = expression.span().start as usize;
    evaluator.step(offset)?;
    match expression {
        Expression::BooleanLiteral(literal) => Ok(TsxValue::Boolean(literal.value)),
        Expression::NullLiteral(_) => Ok(TsxValue::Null),
        Expression::NumericLiteral(literal) => {
            Ok(TsxValue::Number(ops::format_number(literal.value)))
        }
        Expression::StringLiteral(literal) => Ok(TsxValue::String(literal_text(literal))),
        Expression::TemplateLiteral(template) => eval_template(evaluator, template, offset),
        Expression::Identifier(identifier) => {
            evaluator.resolve_identifier(identifier.name.as_str(), offset)
        }
        Expression::ObjectExpression(object) => eval_object(evaluator, object, offset),
        Expression::ArrayExpression(array) => {
            let mut items = Vec::new();
            for element in &array.elements {
                match element {
                    ArrayExpressionElement::SpreadElement(spread) => {
                        let value = evaluator.eval_expression(&spread.argument)?;
                        let TsxValue::Array(spread_items) = value else {
                            return Err(EvalError::new(offset, "array spread requires an array"));
                        };
                        items.extend(spread_items);
                    }
                    ArrayExpressionElement::Elision(_) => {
                        return Err(EvalError::new(offset, "array holes are not supported"));
                    }
                    _ => {
                        let expression = element.to_expression();
                        items.push(evaluator.eval_expression(expression)?);
                    }
                }
            }
            Ok(TsxValue::Array(items))
        }
        Expression::UnaryExpression(unary) => eval_unary(evaluator, unary, offset),
        Expression::BinaryExpression(binary) => eval_binary(evaluator, binary, offset),
        Expression::LogicalExpression(logical) => {
            let left = evaluator.eval_expression(&logical.left)?;
            match logical.operator {
                LogicalOperator::And => {
                    if !ops::truthy(&left) {
                        return Ok(left);
                    }
                    evaluator.eval_expression(&logical.right)
                }
                LogicalOperator::Or => {
                    if ops::truthy(&left) {
                        return Ok(left);
                    }
                    evaluator.eval_expression(&logical.right)
                }
                LogicalOperator::Coalesce => {
                    if left != TsxValue::Null {
                        return Ok(left);
                    }
                    evaluator.eval_expression(&logical.right)
                }
            }
        }
        Expression::ConditionalExpression(conditional) => {
            let test = evaluator.eval_expression(&conditional.test)?;
            if ops::truthy(&test) {
                evaluator.eval_expression(&conditional.consequent)
            } else {
                evaluator.eval_expression(&conditional.alternate)
            }
        }
        Expression::StaticMemberExpression(member) => {
            let object = evaluator.eval_expression(&member.object)?;
            ops::property(&object, member.property.name.as_str())
                .map_err(|message| EvalError::new(offset, message))
        }
        Expression::ComputedMemberExpression(member) => {
            let object = evaluator.eval_expression(&member.object)?;
            let index = evaluator.eval_expression(&member.expression)?;
            ops::computed_index(&object, &index).map_err(|message| EvalError::new(offset, message))
        }
        Expression::CallExpression(call) => eval_call(evaluator, call, offset),
        Expression::ParenthesizedExpression(paren) => evaluator.eval_expression(&paren.expression),
        Expression::TSAsExpression(cast) => evaluator.eval_expression(&cast.expression),
        Expression::TSSatisfiesExpression(satisfies) => {
            evaluator.eval_expression(&satisfies.expression)
        }
        Expression::TSNonNullExpression(non_null) => {
            evaluator.eval_expression(&non_null.expression)
        }
        _ => Err(EvalError::new(
            offset,
            "unsupported expression in the declarative TSX evaluator",
        )),
    }
}

impl Evaluator<'_> {
    pub(super) fn eval_function_body(
        &mut self,
        body: &ArrowFunctionBody<'_>,
    ) -> Result<TsxValue, EvalError> {
        match body {
            ArrowFunctionBody::FunctionBody(body) => self.eval_block_body(body),
            other => {
                let expression = other.to_expression();
                self.scopes.push(std::collections::BTreeMap::new());
                let result = self.eval_expression(expression);
                self.scopes.pop();
                result
            }
        }
    }

    fn eval_block_body(&mut self, body: &FunctionBody<'_>) -> Result<TsxValue, EvalError> {
        let offset = body.span.start as usize;
        self.scopes.push(std::collections::BTreeMap::new());
        let result = self.eval_statements(&body.statements);
        self.scopes.pop();
        match result? {
            Some(value) => Ok(value),
            None => Err(EvalError::new(
                offset,
                "transition body did not return a value",
            )),
        }
    }

    fn eval_statements(
        &mut self,
        statements: &[Statement<'_>],
    ) -> Result<Option<TsxValue>, EvalError> {
        for statement in statements {
            match statement {
                Statement::VariableDeclaration(declaration) => {
                    for declarator in &declaration.declarations {
                        let BindingPattern::BindingIdentifier(identifier) = &declarator.id else {
                            return Err(EvalError::new(
                                declarator.span.start as usize,
                                "destructured local declarations are not supported",
                            ));
                        };
                        let Some(initializer) = &declarator.init else {
                            return Err(EvalError::new(
                                declarator.span.start as usize,
                                "local declaration requires an initializer",
                            ));
                        };
                        let value = self.eval_expression(initializer)?;
                        if let Some(scope) = self.scopes.last_mut() {
                            scope.insert(identifier.name.to_string(), value);
                        }
                    }
                }
                Statement::ReturnStatement(returned) => {
                    let value = match &returned.argument {
                        Some(expression) => self.eval_expression(expression)?,
                        None => TsxValue::Null,
                    };
                    return Ok(Some(value));
                }
                Statement::ExpressionStatement(statement) => {
                    let _ = self.eval_expression(&statement.expression)?;
                }
                _ => {
                    return Err(EvalError::new(
                        statement.span().start as usize,
                        "unsupported statement in transition body",
                    ));
                }
            }
        }
        Ok(None)
    }
}

fn eval_template(
    evaluator: &mut Evaluator<'_>,
    template: &TemplateLiteral<'_>,
    _offset: usize,
) -> Result<TsxValue, EvalError> {
    let mut output = String::new();
    for (index, quasi) in template.quasis.iter().enumerate() {
        output.push_str(&template_value_text(&quasi.value));
        if let Some(expression) = template.expressions.get(index) {
            let value = evaluator.eval_expression(expression)?;
            output.push_str(&ops::to_text(&value));
        }
    }
    Ok(TsxValue::String(output))
}

fn object_key(key: &PropertyKey<'_>) -> Result<String, String> {
    key.static_name()
        .and_then(|name| name.into_cow_str())
        .map(|name| name.into_owned())
        .ok_or_else(|| "unsupported object key in the evaluator".to_string())
}

fn eval_object(
    evaluator: &mut Evaluator<'_>,
    object: &ObjectExpression<'_>,
    offset: usize,
) -> Result<TsxValue, EvalError> {
    let mut map = std::collections::BTreeMap::new();
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let key =
                    object_key(&property.key).map_err(|message| EvalError::new(offset, message))?;
                let value = evaluator.eval_expression(&property.value)?;
                map.insert(key, value);
            }
            ObjectPropertyKind::MethodProperty(_) => {
                return Err(EvalError::new(
                    offset,
                    "unsupported object key in the evaluator",
                ));
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                let value = evaluator.eval_expression(&spread.argument)?;
                let TsxValue::Object(entries) = value else {
                    return Err(EvalError::new(offset, "object spread requires an object"));
                };
                map.extend(entries);
            }
        }
    }
    Ok(TsxValue::Object(map))
}

fn eval_unary(
    evaluator: &mut Evaluator<'_>,
    unary: &oxc_ast::ast::UnaryExpression<'_>,
    offset: usize,
) -> Result<TsxValue, EvalError> {
    let value = evaluator.eval_expression(&unary.argument)?;
    match unary.operator {
        UnaryOperator::UnaryPlus => Ok(TsxValue::Number(ops::format_number(
            ops::as_number(&value).map_err(|message| EvalError::new(offset, message))?,
        ))),
        UnaryOperator::UnaryNegation => {
            let number = ops::as_number(&value).map_err(|m| EvalError::new(offset, m))?;
            Ok(TsxValue::Number(ops::format_number(-number)))
        }
        UnaryOperator::LogicalNot => Ok(TsxValue::Boolean(!ops::truthy(&value))),
        UnaryOperator::Typeof => Ok(TsxValue::String(typeof_value(&value).to_string())),
        UnaryOperator::Void => Ok(TsxValue::Null),
        _ => Err(EvalError::new(offset, "unsupported unary operator")),
    }
}

fn typeof_value(value: &TsxValue) -> &'static str {
    match value {
        TsxValue::Null => "object",
        TsxValue::Boolean(_) => "boolean",
        TsxValue::Number(_) => "number",
        TsxValue::String(_) => "string",
        TsxValue::Array(_) | TsxValue::Object(_) => "object",
    }
}

fn eval_binary(
    evaluator: &mut Evaluator<'_>,
    binary: &oxc_ast::ast::BinaryExpression<'_>,
    offset: usize,
) -> Result<TsxValue, EvalError> {
    let left = evaluator.eval_expression(&binary.left)?;
    let right = evaluator.eval_expression(&binary.right)?;
    let result = match binary.operator {
        BinaryOperator::Equality | BinaryOperator::StrictEquality => {
            TsxValue::Boolean(ops::values_equal(&left, &right))
        }
        BinaryOperator::Inequality | BinaryOperator::StrictInequality => {
            TsxValue::Boolean(!ops::values_equal(&left, &right))
        }
        BinaryOperator::LessThan => {
            compare_result(&left, &right, std::cmp::Ordering::Less, offset)?
        }
        BinaryOperator::LessEqualThan => {
            let ordering = order_of(&left, &right, offset)?;
            TsxValue::Boolean(
                ordering == std::cmp::Ordering::Less || ordering == std::cmp::Ordering::Equal,
            )
        }
        BinaryOperator::GreaterThan => {
            compare_result(&left, &right, std::cmp::Ordering::Greater, offset)?
        }
        BinaryOperator::GreaterEqualThan => {
            let ordering = order_of(&left, &right, offset)?;
            TsxValue::Boolean(
                ordering == std::cmp::Ordering::Greater || ordering == std::cmp::Ordering::Equal,
            )
        }
        BinaryOperator::Addition => add_values(&left, &right, offset)?,
        BinaryOperator::Subtraction => numeric_binary(&left, &right, offset, NumOp::Subtract)?,
        BinaryOperator::Multiplication => numeric_binary(&left, &right, offset, NumOp::Multiply)?,
        BinaryOperator::Division => numeric_binary(&left, &right, offset, NumOp::Divide)?,
        BinaryOperator::Remainder => numeric_binary(&left, &right, offset, NumOp::Remainder)?,
        _ => {
            return Err(EvalError::new(offset, "unsupported binary operator"));
        }
    };
    Ok(result)
}

fn order_of(
    left: &TsxValue,
    right: &TsxValue,
    offset: usize,
) -> Result<std::cmp::Ordering, EvalError> {
    ops::compare(left, right).map_err(|message| EvalError::new(offset, message))
}

fn compare_result(
    left: &TsxValue,
    right: &TsxValue,
    wanted: std::cmp::Ordering,
    offset: usize,
) -> Result<TsxValue, EvalError> {
    Ok(TsxValue::Boolean(order_of(left, right, offset)? == wanted))
}

fn add_values(left: &TsxValue, right: &TsxValue, offset: usize) -> Result<TsxValue, EvalError> {
    if matches!(left, TsxValue::String(_)) || matches!(right, TsxValue::String(_)) {
        return Ok(TsxValue::String(format!(
            "{}{}",
            ops::to_text(left),
            ops::to_text(right)
        )));
    }
    numeric_binary(left, right, offset, NumOp::Add)
}

enum NumOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

fn numeric_binary(
    left: &TsxValue,
    right: &TsxValue,
    offset: usize,
    operation: NumOp,
) -> Result<TsxValue, EvalError> {
    let a = ops::as_number(left).map_err(|message| EvalError::new(offset, message))?;
    let b = ops::as_number(right).map_err(|message| EvalError::new(offset, message))?;
    let result = match operation {
        NumOp::Add => a + b,
        NumOp::Subtract => a - b,
        NumOp::Multiply => a * b,
        NumOp::Divide => {
            if b == 0.0 {
                return Err(EvalError::new(offset, "division by zero"));
            }
            a / b
        }
        NumOp::Remainder => {
            if b == 0.0 {
                return Err(EvalError::new(offset, "remainder by zero"));
            }
            a % b
        }
    };
    if !result.is_finite() {
        return Err(EvalError::new(offset, "non-finite arithmetic result"));
    }
    Ok(TsxValue::Number(ops::format_number(result)))
}

fn eval_call(
    evaluator: &mut Evaluator<'_>,
    call: &CallExpression<'_>,
    offset: usize,
) -> Result<TsxValue, EvalError> {
    let Expression::Identifier(callee) = &call.callee else {
        return Err(EvalError::new(
            offset,
            "only direct named calls are supported",
        ));
    };
    let name = callee.name.to_string();
    let mut args = Vec::with_capacity(call.arguments.len());
    for argument in &call.arguments {
        let Some(expression) = argument.as_expression() else {
            return Err(EvalError::new(
                offset,
                "spread arguments are not supported in the evaluator",
            ));
        };
        args.push(evaluator.eval_expression(expression)?);
    }
    evaluator.eval_named_call(&name, &args, offset)
}
