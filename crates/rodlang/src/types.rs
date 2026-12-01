//! Inferência estática para expressões globais da fase Genesis.
use crate::{ast::Program, diagnostic::{Diagnostic, Severity}, expression::{Expression, ExpressionKind}};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    Int,
    Float,
    String,
    Bool,
    Null,
    Unknown,
}

/// A inferência usa um mapa de tipos conhecidos. Unknown representa
/// uma dependência ainda não resolvida, evitando erros em cascata.
pub fn analyze(program: &Program) -> Vec<Diagnostic> {
    let mut expressions = BTreeMap::new();
    for declaration in &program.declarations {
        if let (Some(name), Some(expression)) = (&declaration.name, &declaration.expression) {
            expressions.entry(name.as_str()).or_insert(expression);
        }
        for binding in &declaration.bindings {
            expressions.entry(binding.name.as_str()).or_insert(&binding.expression);
        }
    }
    let mut types = BTreeMap::new();
    // Cada passagem pode resolver mais uma camada de dependências.
    // O limite pelo número de símbolos impede loops em grafos circulares.
    for _ in 0..expressions.len() {
        let mut changed = false;
        for (&name, expression) in &expressions {
            let inferred = infer(expression, &types, &mut Vec::new());
            if inferred != Type::Unknown && types.insert(name, inferred) != Some(inferred) {
                changed = true;
            }
        }
        if !changed { break; }
    }
    let mut diagnostics = Vec::new();
    for expression in expressions.values() {
        infer(expression, &types, &mut diagnostics);
    }
    diagnostics.sort_by_key(|d| (d.span.start, d.span.end));
    diagnostics
}

fn infer(expression: &Expression, types: &BTreeMap<&str, Type>, diagnostics: &mut Vec<Diagnostic>) -> Type {
    match &expression.kind {
        ExpressionKind::Integer(_) => Type::Int,
        ExpressionKind::Float(_) => Type::Float,
        ExpressionKind::StringLiteral(_) => Type::String,
        ExpressionKind::Boolean(_) => Type::Bool,
        ExpressionKind::Null => Type::Null,
        ExpressionKind::Identifier(_) => Type::Unknown,
        ExpressionKind::Reference(name) => types.get(name.as_str()).copied().unwrap_or(Type::Unknown),
        ExpressionKind::Call { arguments, .. } => {
            for arg in arguments { infer(arg, types, diagnostics); }
            Type::Unknown
        }
        ExpressionKind::Binary { operator, left, right } => {
            // O empréstimo dos filhos evita clonar a AST durante a análise.
            let lhs = infer(left, types, diagnostics);
            let rhs = infer(right, types, diagnostics);
            match (lhs, rhs) {
                (Type::Unknown, _) | (_, Type::Unknown) => Type::Unknown,
                (Type::String, Type::String) if *operator == crate::expression::BinaryOperator::Add => Type::String,
                (Type::Int, Type::Int) => Type::Int,
                (Type::Int | Type::Float, Type::Int | Type::Float) => Type::Float,
                _ => {
                    diagnostics.push(Diagnostic {
                        code: "E0301".into(),
                        severity: Severity::Error,
                        message: format!("Operator {operator:?} cannot be applied to {lhs:?} and {rhs:?}"),
                        span: expression.span,
                        suggestion: Some("Use numeric operands for arithmetic operators".into()),
                    });
                    Type::Unknown
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::RodParser;

    fn check(source: &str) -> Vec<Diagnostic> {
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        analyze(&Program::lower(&tree, source).unwrap())
    }

    #[test]
    fn accepts_mixed_numeric_types() {
        assert!(check("#state { count = 2 }\n#derive total = $count * 1.5").is_empty());
    }

    #[test]
    fn rejects_invalid_arithmetic_through_forward_reference() {
        let errors = check("#derive total = $name * 2\n#state { name = \"Circus\" }");
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].code, "E0301");
    }

    #[test]
    fn avoids_cascading_errors_for_unknown_references() {
        assert!(check("#derive total = $missing + 2").is_empty());
    }
}
