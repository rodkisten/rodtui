//! Inferência estática para expressões globais da fase Genesis.
use crate::{
    ast::{FunctionBody, Program},
    diagnostic::{Diagnostic, Severity},
    expression::{Expression, ExpressionKind},
};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    Int,
    Float,
    String,
    Bool,
    Null,
    Array,
    Object,
    Unknown,
}

/// A inferência usa um mapa de tipos conhecidos. Unknown representa
/// uma dependência ainda não resolvida, evitando erros em cascata.
pub fn analyze(program: &Program) -> Vec<Diagnostic> {
    let functions: BTreeMap<_, _> = program
        .declarations
        .iter()
        .filter_map(|d| Some((d.name.as_deref()?, d.function.as_ref()?)))
        .collect();
    let mut expressions = BTreeMap::new();
    for declaration in &program.declarations {
        // Configuração de recursos não é estado global.
        if declaration.kind == crate::ast::DeclarationKind::Resource {
            continue;
        }
        if let (Some(name), Some(expression)) = (&declaration.name, &declaration.expression) {
            expressions.entry(name.as_str()).or_insert(expression);
        }
        for binding in &declaration.bindings {
            expressions
                .entry(binding.name.as_str())
                .or_insert(&binding.expression);
        }
    }
    let mut types = BTreeMap::new();
    // Cada passagem pode resolver mais uma camada de dependências.
    // O limite pelo número de símbolos impede loops em grafos circulares.
    for _ in 0..expressions.len() {
        let mut changed = false;
        for (&name, expression) in &expressions {
            let inferred = infer(expression, &types, &functions, &mut Vec::new());
            if inferred != Type::Unknown && types.insert(name, inferred) != Some(inferred) {
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut diagnostics = Vec::new();
    for expression in expressions.values() {
        infer(expression, &types, &functions, &mut diagnostics);
    }
    // Cada função possui um mapa local independente dos símbolos globais.
    for declaration in &program.declarations {
        // Configuração de recursos não é estado global.
        if declaration.kind == crate::ast::DeclarationKind::Resource {
            continue;
        }
        let Some(function) = &declaration.function else {
            continue;
        };
        let mut locals = BTreeMap::new();
        for parameter in &function.parameters {
            let ty = named_type(&parameter.type_name);
            if ty == Type::Unknown {
                report(
                    &mut diagnostics,
                    "E0302",
                    format!("Unknown type {}", parameter.type_name),
                    parameter.span,
                );
            }
            if locals.insert(parameter.name.as_str(), ty).is_some() {
                report(
                    &mut diagnostics,
                    "E0303",
                    format!("Duplicate parameter {}", parameter.name),
                    parameter.span,
                );
            }
        }
        let actual = function
            .result
            .as_ref()
            .map(|expr| infer(expr, &locals, &functions, &mut diagnostics))
            .unwrap_or(Type::Null);
        if let Some(name) = &function.return_type {
            let expected = named_type(name);
            if expected == Type::Unknown {
                report(
                    &mut diagnostics,
                    "E0302",
                    format!("Unknown return type {name}"),
                    declaration.span,
                );
            } else if actual != Type::Unknown && actual != expected {
                report(
                    &mut diagnostics,
                    "E0305",
                    format!("Expected return {expected:?}, found {actual:?}"),
                    function
                        .result
                        .as_ref()
                        .map_or(declaration.span, |e| e.span),
                );
            }
        }
    }
    diagnostics.sort_by_key(|d| (d.span.start, d.span.end));
    diagnostics
}

fn named_type(name: &str) -> Type {
    match name {
        "int" => Type::Int,
        "float" => Type::Float,
        "string" => Type::String,
        "bool" => Type::Bool,
        "null" => Type::Null,
        _ => Type::Unknown,
    }
}

fn builtin_type(kind: crate::builtin::Kind) -> Type {
    use crate::builtin::Kind;
    match kind {
        Kind::Int => Type::Int,
        Kind::Float => Type::Float,
        Kind::String => Type::String,
        Kind::Bool => Type::Bool,
        Kind::Array => Type::Array,
        Kind::Object => Type::Object,
        Kind::Any | Kind::Number => Type::Unknown,
    }
}

fn accepts_builtin(kind: crate::builtin::Kind, actual: Type) -> bool {
    use crate::builtin::Kind;
    actual == Type::Unknown
        || match kind {
            Kind::Any => true,
            Kind::Int => actual == Type::Int,
            Kind::Float => actual == Type::Float,
            Kind::Number => matches!(actual, Type::Int | Type::Float),
            Kind::String => actual == Type::String,
            Kind::Bool => actual == Type::Bool,
            Kind::Array => actual == Type::Array,
            Kind::Object => actual == Type::Object,
        }
}

fn report(
    diagnostics: &mut Vec<Diagnostic>,
    code: &str,
    message: String,
    span: crate::syntax::Span,
) {
    diagnostics.push(Diagnostic {
        code: code.into(),
        severity: Severity::Error,
        message,
        span,
        suggestion: None,
    });
}

fn infer(
    expression: &Expression,
    types: &BTreeMap<&str, Type>,
    functions: &BTreeMap<&str, &FunctionBody>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Type {
    match &expression.kind {
        ExpressionKind::Integer(_) => Type::Int,
        ExpressionKind::Float(_) => Type::Float,
        ExpressionKind::StringLiteral(_) => Type::String,
        ExpressionKind::Boolean(_) => Type::Bool,
        ExpressionKind::Null => Type::Null,
        ExpressionKind::Identifier(name) => {
            types.get(name.as_str()).copied().unwrap_or(Type::Unknown)
        }
        ExpressionKind::Reference(name) => {
            types.get(name.as_str()).copied().unwrap_or(Type::Unknown)
        }
        ExpressionKind::RecordField(_) => Type::Unknown,
        ExpressionKind::Array(items) => {
            for item in items {
                infer(item, types, functions, diagnostics);
            }
            Type::Array
        }
        ExpressionKind::Object(pairs) => {
            for (_, item) in pairs {
                infer(item, types, functions, diagnostics);
            }
            Type::Object
        }
        ExpressionKind::Index { target, index } => {
            infer(target, types, functions, diagnostics);
            infer(index, types, functions, diagnostics);
            Type::Unknown
        }
        ExpressionKind::Member { target, .. } => {
            infer(target, types, functions, diagnostics);
            Type::Unknown
        }
        ExpressionKind::Call { name, arguments } => {
            let actual: Vec<_> = arguments
                .iter()
                .map(|arg| infer(arg, types, functions, diagnostics))
                .collect();
            if let Some(signature) = crate::builtin::signature(name).filter(|signature| {
                matches!(
                    signature.family,
                    crate::builtin::Family::Scalar | crate::builtin::Family::Collection
                )
            }) {
                if actual.len() != signature.params.len() {
                    diagnostics.push(Diagnostic {
                        code: "E0304".into(),
                        severity: Severity::Error,
                        message: format!(
                            "{name} expects {} arguments, found {}",
                            signature.params.len(),
                            actual.len()
                        ),
                        span: expression.span,
                        suggestion: crate::builtin::display(name)
                            .map(|signature| format!("Signature: {signature}")),
                    });
                }
                for ((argument, actual), parameter) in arguments
                    .iter()
                    .zip(actual.iter().copied())
                    .zip(signature.params.iter())
                {
                    if !accepts_builtin(parameter.kind, actual) {
                        diagnostics.push(Diagnostic {
                            code: "E0306".into(),
                            severity: Severity::Error,
                            message: format!(
                                "{name}: {} expects {}, received {:?}",
                                parameter.name,
                                parameter.kind.label(),
                                actual
                            )
                            .to_lowercase(),
                            span: argument.span,
                            suggestion: crate::builtin::display(name)
                                .map(|signature| format!("Signature: {signature}")),
                        });
                    }
                }
                return builtin_type(signature.returns);
            }
            if crate::builtin::signature(name).is_some_and(|s| {
                matches!(
                    s.family,
                    crate::builtin::Family::Keyed | crate::builtin::Family::Pipeline
                )
            }) {
                if actual.len() != crate::builtin::signature(name).unwrap().params.len() {
                    report(
                        diagnostics,
                        "E0304",
                        format!("Invalid argument count for {name}"),
                        expression.span,
                    );
                }
                if let Some(&ty) = actual.first() {
                    if !matches!(ty, Type::Array | Type::Unknown) {
                        report(
                            diagnostics,
                            "E0306",
                            format!("{name} expects an array"),
                            arguments[0].span,
                        );
                    }
                }
                if matches!(
                    name.as_str(),
                    "filter" | "find" | "find_index" | "some" | "every" | "partition"
                ) {
                    if let Some(&ty) = actual.get(1) {
                        if !matches!(ty, Type::Bool | Type::Unknown) {
                            report(
                                diagnostics,
                                "E0306",
                                format!("{name} expects a boolean predicate"),
                                arguments[1].span,
                            );
                        }
                    }
                }
                return crate::builtin::signature(name)
                    .map(|s| builtin_type(s.returns))
                    .unwrap_or(Type::Unknown);
            }
            if matches!(name.as_str(), "jq" | "jq_all") {
                if actual.len() != 2 {
                    report(
                        diagnostics,
                        "E0304",
                        format!("{name} expects two arguments"),
                        expression.span,
                    );
                }
                if let Some(&ty) = actual.get(1) {
                    if ty != Type::String && ty != Type::Unknown {
                        report(
                            diagnostics,
                            "E0306",
                            format!("{name} expects a string filter"),
                            arguments[1].span,
                        );
                    }
                }
                return if name == "jq_all" {
                    Type::Array
                } else {
                    Type::Unknown
                };
            }
            if crate::codec::NAMES.contains(&name.as_str()) {
                if actual.len() != 1 {
                    report(
                        diagnostics,
                        "E0304",
                        format!("{name} expects one argument"),
                        expression.span,
                    );
                }
                let expected = if name.ends_with("_parse") {
                    Type::String
                } else if name == "ndjson_stringify" {
                    Type::Array
                } else {
                    Type::Unknown
                };
                if let Some(&ty) = actual.first() {
                    if expected != Type::Unknown && ty != Type::Unknown && ty != expected {
                        report(
                            diagnostics,
                            "E0306",
                            format!("{name} expects {expected:?}, found {ty:?}"),
                            arguments[0].span,
                        );
                    }
                }
                return if name.ends_with("_stringify") {
                    Type::String
                } else if matches!(name.as_str(), "csv_parse" | "tsv_parse" | "ndjson_parse") {
                    Type::Array
                } else {
                    Type::Unknown
                };
            }
            let Some(signature) = functions.get(name.as_str()) else {
                return Type::Unknown;
            };
            if arguments.len() != signature.parameters.len() {
                report(
                    diagnostics,
                    "E0304",
                    format!(
                        "{name} expects {} arguments, found {}",
                        signature.parameters.len(),
                        arguments.len()
                    ),
                    expression.span,
                );
            }
            for ((arg, actual), parameter) in
                arguments.iter().zip(actual).zip(&signature.parameters)
            {
                let expected = named_type(&parameter.type_name);
                if actual != Type::Unknown && expected != Type::Unknown && actual != expected {
                    report(
                        diagnostics,
                        "E0306",
                        format!(
                            "Argument {} expects {expected:?}, found {actual:?}",
                            parameter.name
                        ),
                        arg.span,
                    );
                }
            }
            signature
                .return_type
                .as_deref()
                .map(named_type)
                .unwrap_or(Type::Unknown)
        }
        ExpressionKind::Binary {
            operator,
            left,
            right,
        } => {
            // O empréstimo dos filhos evita clonar a AST durante a análise.
            let lhs = infer(left, types, functions, diagnostics);
            let rhs = infer(right, types, functions, diagnostics);
            use crate::expression::BinaryOperator::*;
            if matches!(operator, Equal | NotEqual) {
                return Type::Bool;
            }
            if matches!(
                operator,
                And | Or | Less | LessEqual | Greater | GreaterEqual
            ) {
                let valid = if matches!(operator, And | Or) {
                    matches!(lhs, Type::Bool | Type::Unknown)
                        && matches!(rhs, Type::Bool | Type::Unknown)
                } else {
                    lhs == Type::Unknown
                        || rhs == Type::Unknown
                        || (lhs == rhs && matches!(lhs, Type::Int | Type::Float | Type::String))
                };
                if !valid {
                    report(
                        diagnostics,
                        "E0301",
                        format!("Operator {operator:?} cannot be applied to {lhs:?} and {rhs:?}"),
                        expression.span,
                    );
                }
                return Type::Bool;
            }
            match (lhs, rhs) {
                (Type::Unknown, _) | (_, Type::Unknown) => Type::Unknown,
                (Type::String, Type::String)
                    if *operator == crate::expression::BinaryOperator::Add =>
                {
                    Type::String
                }
                (Type::Int, Type::Int) => Type::Int,
                (Type::Int | Type::Float, Type::Int | Type::Float) => Type::Float,
                _ => {
                    diagnostics.push(Diagnostic {
                        code: "E0301".into(),
                        severity: Severity::Error,
                        message: format!(
                            "Operator {operator:?} cannot be applied to {lhs:?} and {rhs:?}"
                        ),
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
    fn builtin_signature_reports_exact_argument_and_help() {
        let source = "#derive result = $input |> pad_start(5, 0)";
        let diagnostics = check(source);
        let diagnostic = diagnostics
            .iter()
            .find(|item| item.code == "E0306")
            .unwrap();
        assert_eq!(
            diagnostic.message,
            "pad_start: fill expects string, received int"
        );
        assert_eq!(diagnostic.span.slice(source), Some("0"));
        assert_eq!(
            diagnostic.suggestion.as_deref(),
            Some("Signature: pad_start(width: int, fill: string) -> string")
        );
    }

    #[test]
    fn checks_function_contracts() {
        let errors =
            check("fn f(a: int) -> bool { return a }\n#derive x = f(\"bad\")\n#derive y = f()");
        for code in ["E0304", "E0305", "E0306"] {
            assert!(errors.iter().any(|d| d.code == code), "missing {code}");
        }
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
