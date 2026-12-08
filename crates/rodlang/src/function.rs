//! Execução de funções puras com escopo local e contrato de tipos.
use crate::{
    ast::{DeclarationKind, Program},
    eval::{evaluate_in, EvalError, Value},
};
use std::collections::BTreeMap;

#[derive(Debug, PartialEq)]
pub enum CallError {
    UnknownFunction,
    NotExported,
    InvalidSignature,
    MissingArgument(String),
    UnexpectedArgument(String),
    ArgumentType(String),
    ReturnType,
    Evaluation(EvalError),
}

fn matches_type(value: &Value, name: &str) -> bool {
    matches!(
        (value, name),
        (Value::Int(_), "int")
            | (Value::Float(_), "float")
            | (Value::String(_), "string")
            | (Value::Bool(_), "bool")
            | (Value::Null, "null")
    )
}

/// Os argumentos são emprestados; a função cria seu próprio ambiente.
/// Nenhum estado global é avaliado implicitamente durante a chamada.
pub fn call_export(
    program: &Program,
    name: &str,
    args: &BTreeMap<String, Value>,
) -> Result<Value, CallError> {
    call_named(program, name, args, true, 0)
}

pub fn call_positional(
    program: &Program,
    name: &str,
    args: Vec<Value>,
    depth: usize,
) -> Result<Value, CallError> {
    let function = program
        .declarations
        .iter()
        .find(|d| d.kind == DeclarationKind::Function && d.name.as_deref() == Some(name))
        .and_then(|d| d.function.as_ref())
        .ok_or(CallError::UnknownFunction)?;
    if args.len() != function.parameters.len() {
        return Err(CallError::InvalidSignature);
    }
    let named = function
        .parameters
        .iter()
        .map(|p| p.name.clone())
        .zip(args)
        .collect();
    call_named(program, name, &named, false, depth)
}

fn call_named(
    program: &Program,
    name: &str,
    args: &BTreeMap<String, Value>,
    exported_only: bool,
    depth: usize,
) -> Result<Value, CallError> {
    let mut candidates = program
        .declarations
        .iter()
        .filter(|d| d.kind == DeclarationKind::Function && d.name.as_deref() == Some(name));
    let declaration = candidates.next().ok_or(CallError::UnknownFunction)?;
    if candidates.next().is_some() {
        return Err(CallError::InvalidSignature);
    }
    if exported_only && !declaration.exported {
        return Err(CallError::NotExported);
    }
    let function = declaration
        .function
        .as_ref()
        .ok_or(CallError::InvalidSignature)?;
    let mut locals = BTreeMap::new();
    for parameter in &function.parameters {
        let value = args
            .get(&parameter.name)
            .ok_or_else(|| CallError::MissingArgument(parameter.name.clone()))?;
        if !matches_type(value, &parameter.type_name) {
            return Err(CallError::ArgumentType(parameter.name.clone()));
        }
        if locals
            .insert(parameter.name.clone(), value.clone())
            .is_some()
        {
            return Err(CallError::InvalidSignature);
        }
    }
    for key in args.keys() {
        if !locals.contains_key(key) {
            return Err(CallError::UnexpectedArgument(key.clone()));
        }
    }
    let result = match &function.result {
        Some(expression) => {
            evaluate_in(expression, &locals, program, depth).map_err(CallError::Evaluation)?
        }
        None => Value::Null,
    };
    if let Some(expected) = &function.return_type {
        if !matches_type(&result, expected) {
            return Err(CallError::ReturnType);
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::RodParser;

    #[test]
    fn nested_calls_and_strings() {
        let source = "fn greet(name: string) -> string { return \"Hello, \" + name }\nexport fn main() -> string { return greet(\"Circus\") }";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = Program::lower(&tree, source).unwrap();
        assert_eq!(
            call_export(&program, "main", &BTreeMap::new()),
            Ok(Value::String("Hello, Circus".into()))
        );
    }

    #[test]
    fn calls_export_without_evaluating_unrelated_globals() {
        let source =
            "export fn sum(a: int, b: int) -> int { return a + b }\n#derive broken = 1 / 0";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = Program::lower(&tree, source).unwrap();
        let mut args = BTreeMap::from([("a".into(), Value::Int(2)), ("b".into(), Value::Int(3))]);
        assert_eq!(call_export(&program, "sum", &args), Ok(Value::Int(5)));
        args.insert("a".into(), Value::Bool(true));
        assert_eq!(
            call_export(&program, "sum", &args),
            Err(CallError::ArgumentType("a".into()))
        );
    }
}
