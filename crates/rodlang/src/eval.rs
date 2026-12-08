//! Avaliador puro de expressões Genesis.
use crate::{
    ast::Program,
    expression::{BinaryOperator, Expression, ExpressionKind},
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
    String(String),
    Null,
    Array(Vec<Value>),
    Object(BTreeMap<String, Value>),
}

impl Value {
    /// Consome a árvore JSON e transfere ownership dos textos e coleções.
    /// Inteiros fora de i64 são rejeitados para evitar perda silenciosa.
    pub fn from_json(value: serde_json::Value) -> Result<Self, String> {
        use serde_json::Value as Json;
        match value {
            Json::Null => Ok(Self::Null),
            Json::Bool(v) => Ok(Self::Bool(v)),
            Json::String(v) => Ok(Self::String(v)),
            Json::Number(v) if v.is_i64() => {
                v.as_i64().map(Self::Int).ok_or("Invalid integer".into())
            }
            Json::Number(v) if v.is_f64() => v
                .as_f64()
                .filter(|n| n.is_finite())
                .map(Self::Float)
                .ok_or("Invalid float".into()),
            Json::Number(_) => Err("Integer outside i64 range".into()),
            Json::Array(items) => items
                .into_iter()
                .map(Self::from_json)
                .collect::<Result<Vec<_>, _>>()
                .map(Self::Array),
            Json::Object(items) => items
                .into_iter()
                .map(|(key, value)| Ok((key, Self::from_json(value)?)))
                .collect::<Result<BTreeMap<_, _>, _>>()
                .map(Self::Object),
        }
    }

    /// Desserializa diretamente para Value, sem construir uma segunda árvore JSON.
    pub fn parse_json(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(bytes)
    }

    /// Verifica números também dentro de coleções, antes de atualizar a store.
    pub fn is_finite(&self) -> bool {
        match self {
            Self::Float(n) => n.is_finite(),
            Self::Array(items) => items.iter().all(Self::is_finite),
            Self::Object(items) => items.values().all(Self::is_finite),
            _ => true,
        }
    }
}

impl<'de> serde::Deserialize<'de> for Value {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::{Error, MapAccess, SeqAccess, Visitor};
        struct ValueVisitor;
        impl<'de> Visitor<'de> for ValueVisitor {
            type Value = Value;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a JSON value with finite numbers and i64 integers")
            }
            fn visit_unit<E: Error>(self) -> Result<Value, E> {
                Ok(Value::Null)
            }
            fn visit_bool<E: Error>(self, v: bool) -> Result<Value, E> {
                Ok(Value::Bool(v))
            }
            fn visit_i64<E: Error>(self, v: i64) -> Result<Value, E> {
                Ok(Value::Int(v))
            }
            fn visit_u64<E: Error>(self, v: u64) -> Result<Value, E> {
                i64::try_from(v)
                    .map(Value::Int)
                    .map_err(|_| E::custom("Integer outside i64 range"))
            }
            fn visit_f64<E: Error>(self, v: f64) -> Result<Value, E> {
                if v.is_finite() {
                    Ok(Value::Float(v))
                } else {
                    Err(E::custom("Invalid float"))
                }
            }
            fn visit_str<E: Error>(self, v: &str) -> Result<Value, E> {
                Ok(Value::String(v.to_owned()))
            }
            fn visit_string<E: Error>(self, v: String) -> Result<Value, E> {
                Ok(Value::String(v))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
                let mut values = Vec::new();
                while let Some(value) = seq.next_element()? {
                    values.push(value);
                }
                Ok(Value::Array(values))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
                let mut values = BTreeMap::new();
                while let Some((key, value)) = map.next_entry()? {
                    values.insert(key, value);
                }
                Ok(Value::Object(values))
            }
        }
        deserializer.deserialize_any(ValueVisitor)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvalError {
    UnknownReference(String),
    InvalidOperands,
    DivisionByZero,
    Overflow,
    InvalidString,
    UnresolvedDependencies,
    InvalidCall(String),
}

/// O mapa possui os valores, enquanto o avaliador apenas os empresta.
/// Nenhum comando externo é executado durante a avaliação.
pub fn evaluate(
    expression: &Expression,
    values: &BTreeMap<String, Value>,
) -> Result<Value, EvalError> {
    evaluate_in(
        expression,
        values,
        &Program {
            declarations: Vec::new(),
        },
        0,
    )
}

/// O programa é emprestado durante chamadas aninhadas; a profundidade limita recursão.
pub fn evaluate_in(
    expression: &Expression,
    values: &BTreeMap<String, Value>,
    program: &Program,
    depth: usize,
) -> Result<Value, EvalError> {
    evaluate_scope(expression, values, program, depth)
}

/// Consulta emprestada: o avaliador não precisa possuir nem copiar o ambiente.
pub(crate) trait ValueScope {
    fn get(&self, name: &str) -> Option<&Value>;
}

impl ValueScope for BTreeMap<String, Value> {
    fn get(&self, name: &str) -> Option<&Value> {
        BTreeMap::get(self, name)
    }
}

/// Um registro local sombreia o contexto externo sem clonar seus valores.
struct RecordScope<'a> {
    parent: &'a dyn ValueScope,
    record: &'a Value,
}

impl ValueScope for RecordScope<'_> {
    fn get(&self, name: &str) -> Option<&Value> {
        if name == "@record" {
            Some(self.record)
        } else {
            self.parent.get(name)
        }
    }
}

// Borrow accumulator and current item without cloning the parent environment.
struct AccumulatorScope<'a> {
    parent: &'a dyn ValueScope,
    accumulator: &'a Value,
    item: &'a Value,
}

impl ValueScope for AccumulatorScope<'_> {
    fn get(&self, name: &str) -> Option<&Value> {
        match name {
            "acc" => Some(self.accumulator),
            "@record" => Some(self.item),
            _ => self.parent.get(name),
        }
    }
}

/// Avalia um registro isolado sem alocar um mapa de contexto por estágio.
pub(crate) fn evaluate_record(expression: &Expression, record: &Value) -> Result<Value, EvalError> {
    let empty = BTreeMap::new();
    let scope = RecordScope {
        parent: &empty,
        record,
    };
    evaluate_scope(
        expression,
        &scope,
        &Program {
            declarations: Vec::new(),
        },
        0,
    )
}

pub(crate) fn evaluate_scope(
    expression: &Expression,
    values: &dyn ValueScope,
    program: &Program,
    depth: usize,
) -> Result<Value, EvalError> {
    if depth >= 128 {
        return Err(EvalError::InvalidCall("Call depth exceeded".into()));
    }
    match &expression.kind {
        ExpressionKind::Integer(n) => Ok(Value::Int(*n)),
        ExpressionKind::Float(n) => Ok(Value::Float(*n)),
        ExpressionKind::Boolean(b) => Ok(Value::Bool(*b)),
        ExpressionKind::Null => Ok(Value::Null),
        ExpressionKind::StringLiteral(s) => serde_json::from_str::<String>(s)
            .map(Value::String)
            .map_err(|_| EvalError::InvalidString),
        ExpressionKind::Identifier(name) | ExpressionKind::Reference(name) => values
            .get(name)
            .cloned()
            .ok_or_else(|| EvalError::UnknownReference(name.clone())),
        ExpressionKind::RecordField(field) => {
            // A chave interna não pode ser escrita como identificador RodLang.
            match values.get("@record").or_else(|| values.get("input")) {
                Some(value) if field.is_empty() => Ok(value.clone()),
                Some(Value::Object(record)) => {
                    record.get(field).cloned().ok_or(EvalError::InvalidOperands)
                }
                _ => Err(EvalError::InvalidCall(
                    "Field shorthand requires a record context".into(),
                )),
            }
        }
        ExpressionKind::Array(items) => items
            .iter()
            .map(|item| evaluate_scope(item, values, program, depth + 1))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        ExpressionKind::Object(pairs) => {
            let mut object = BTreeMap::new();
            for (key, expr) in pairs {
                if object.contains_key(key) {
                    return Err(EvalError::InvalidOperands);
                }
                object.insert(
                    key.clone(),
                    evaluate_scope(expr, values, program, depth + 1)?,
                );
            }
            Ok(Value::Object(object))
        }
        ExpressionKind::Index { target, index } => {
            match (
                evaluate_scope(target, values, program, depth + 1)?,
                evaluate_scope(index, values, program, depth + 1)?,
            ) {
                (Value::Array(items), Value::Int(index)) => usize::try_from(index)
                    .ok()
                    .and_then(|i| items.get(i).cloned())
                    .ok_or(EvalError::InvalidOperands),
                (Value::Object(mut items), Value::String(key)) => {
                    items.remove(&key).ok_or(EvalError::InvalidOperands)
                }
                _ => Err(EvalError::InvalidOperands),
            }
        }
        ExpressionKind::Member { target, member } => {
            match evaluate_scope(target, values, program, depth + 1)? {
                Value::Object(mut items) => items.remove(member).ok_or(EvalError::InvalidOperands),
                _ => Err(EvalError::InvalidOperands),
            }
        }
        ExpressionKind::Call { name, arguments } => {
            if matches!(name.as_str(), "reduce" | "scan") {
                let [input, body, initial] = arguments.as_slice() else {
                    return Err(EvalError::InvalidCall(format!(
                        "{name} expects input, expression and initial value"
                    )));
                };
                let Value::Array(items) = evaluate_scope(input, values, program, depth + 1)? else {
                    return Err(EvalError::InvalidOperands);
                };
                let mut accumulator = evaluate_scope(initial, values, program, depth + 1)?;
                let mut output = Vec::new();
                for item in items {
                    let bindings = AccumulatorScope {
                        parent: values,
                        accumulator: &accumulator,
                        item: &item,
                    };
                    accumulator = evaluate_scope(body, &bindings, program, depth + 1)?;
                    if name == "scan" {
                        output.push(accumulator.clone());
                    }
                }
                return Ok(if name == "scan" {
                    Value::Array(output)
                } else {
                    accumulator
                });
            }
            if crate::collection::keyed(name) {
                let [input, body] = arguments.as_slice() else {
                    return Err(EvalError::InvalidCall(format!(
                        "{name} expects input and key expression"
                    )));
                };
                let Value::Array(items) = evaluate_scope(input, values, program, depth + 1)? else {
                    return Err(EvalError::InvalidOperands);
                };
                let mut pairs = Vec::with_capacity(items.len());
                for item in items {
                    let scope = RecordScope {
                        parent: values,
                        record: &item,
                    };
                    let key = evaluate_scope(body, &scope, program, depth + 1)?;
                    pairs.push((key, item));
                }
                return crate::collection::organize(name, pairs);
            }
            if crate::builtin::signature(name)
                .is_some_and(|s| s.family == crate::builtin::Family::Pipeline)
            {
                let [input, body] = arguments.as_slice() else {
                    return Err(EvalError::InvalidCall(format!(
                        "{name} expects input and expression"
                    )));
                };
                let Value::Array(items) = evaluate_scope(input, values, program, depth + 1)? else {
                    return Err(EvalError::InvalidOperands);
                };
                // O registro empresta o ambiente externo, sem cópia profunda.
                let mut output = Vec::new();
                let mut rejected = Vec::new();
                for (index, item) in items.into_iter().enumerate() {
                    let scope = RecordScope {
                        parent: values,
                        record: &item,
                    };
                    let result = evaluate_scope(body, &scope, program, depth + 1)?;
                    if name == "flat_map" {
                        let Value::Array(items) = result else {
                            return Err(EvalError::InvalidOperands);
                        };
                        output.extend(items);
                    } else if name == "map" {
                        output.push(result);
                    } else {
                        match result {
                            Value::Bool(true) => match name.as_str() {
                                "find" => return Ok(item),
                                "find_index" => {
                                    return i64::try_from(index)
                                        .map(Value::Int)
                                        .map_err(|_| EvalError::Overflow)
                                }
                                "some" => return Ok(Value::Bool(true)),
                                "every" => {}
                                _ => output.push(item),
                            },
                            Value::Bool(false) => match name.as_str() {
                                "every" => return Ok(Value::Bool(false)),
                                "partition" => rejected.push(item),
                                _ => {}
                            },
                            _ => return Err(EvalError::InvalidOperands),
                        }
                    }
                }
                return Ok(match name.as_str() {
                    "find" => Value::Null,
                    "find_index" => Value::Int(-1),
                    "some" => Value::Bool(false),
                    "every" => Value::Bool(true),
                    "partition" => Value::Array(vec![Value::Array(output), Value::Array(rejected)]),
                    _ => Value::Array(output),
                });
            }
            let args = arguments
                .iter()
                .map(|arg| evaluate_scope(arg, values, program, depth + 1))
                .collect::<Result<Vec<_>, _>>()?;
            if crate::scalar::arity(name).is_some() {
                return crate::scalar::call(name, &args);
            }
            if crate::collection::arity(name).is_some() {
                return crate::collection::call(name, args);
            }
            if matches!(name.as_str(), "jq" | "jq_all") {
                return crate::query::call(name, &args).map_err(EvalError::InvalidCall);
            }
            if crate::codec::NAMES.contains(&name.as_str()) {
                return crate::codec::call(name, &args).map_err(EvalError::InvalidCall);
            }
            crate::function::call_positional(program, name, args, depth + 1).map_err(|e| match e {
                crate::function::CallError::Evaluation(inner) => inner,
                crate::function::CallError::UnknownFunction => {
                    let names: Vec<_> = program
                        .declarations
                        .iter()
                        .filter(|d| d.kind == crate::ast::DeclarationKind::Function)
                        .filter_map(|d| d.name.as_deref())
                        .collect();
                    let hint = crate::diagnostic::suggest_function(name, &names)
                        .map(|candidate| format!(". Use {candidate}"))
                        .unwrap_or_default();
                    EvalError::InvalidCall(format!("Unknown function {name}{hint}"))
                }
                other => EvalError::InvalidCall(format!("{other:?}")),
            })
        }
        ExpressionKind::Binary {
            operator,
            left,
            right,
        } => {
            use BinaryOperator::*;
            let lhs = evaluate_scope(left, values, program, depth + 1)?;
            // Curto-circuito: o lado direito só é executado quando necessário.
            if matches!(operator, And | Or) {
                let Value::Bool(flag) = lhs else {
                    return Err(EvalError::InvalidOperands);
                };
                if (*operator == And && !flag) || (*operator == Or && flag) {
                    return Ok(Value::Bool(flag));
                }
                return match evaluate_scope(right, values, program, depth + 1)? {
                    Value::Bool(value) => Ok(Value::Bool(value)),
                    _ => Err(EvalError::InvalidOperands),
                };
            }
            let rhs = evaluate_scope(right, values, program, depth + 1)?;
            if matches!(
                operator,
                Equal | NotEqual | Less | LessEqual | Greater | GreaterEqual
            ) {
                return compare(*operator, &lhs, &rhs);
            }
            arithmetic(*operator, lhs, rhs)
        }
    }
}

// Compara inteiros sem convertê-los para f64, preservando todos os bits.
// Tipos numéricos diferentes exigem conversão explícita nesta fase.
pub(crate) fn compare(op: BinaryOperator, left: &Value, right: &Value) -> Result<Value, EvalError> {
    use std::cmp::Ordering;
    use BinaryOperator::*;
    if matches!(op, Equal | NotEqual) {
        return Ok(Value::Bool((left == right) == (op == Equal)));
    }
    let order = match (left, right) {
        (Value::Int(a), Value::Int(b)) => Some(a.cmp(b)),
        (Value::Float(a), Value::Float(b)) => a.partial_cmp(b),
        (Value::String(a), Value::String(b)) => Some(a.cmp(b)),
        _ => None,
    }
    .ok_or(EvalError::InvalidOperands)?;
    Ok(Value::Bool(match op {
        Less => order == Ordering::Less,
        LessEqual => order != Ordering::Greater,
        Greater => order == Ordering::Greater,
        GreaterEqual => order != Ordering::Less,
        _ => return Err(EvalError::InvalidOperands),
    }))
}

pub(crate) fn arithmetic(
    op: BinaryOperator,
    left: Value,
    right: Value,
) -> Result<Value, EvalError> {
    use BinaryOperator::*;
    match (left, right) {
        (Value::String(mut a), Value::String(b)) if op == Add => {
            a.push_str(&b);
            Ok(Value::String(a))
        }
        (Value::Int(a), Value::Int(b)) => {
            // checked_* evita overflow tanto em debug quanto em release.
            if op == Divide && b == 0 {
                return Err(EvalError::DivisionByZero);
            }
            let result = match op {
                Add => a.checked_add(b),
                Subtract => a.checked_sub(b),
                Multiply => a.checked_mul(b),
                Divide => a.checked_div(b),
                _ => return Err(EvalError::InvalidOperands),
            };
            result.map(Value::Int).ok_or(EvalError::Overflow)
        }
        (a, b) => {
            // A promoção para f64 segue a regra do analisador estático.
            fn number(value: Value) -> Result<f64, EvalError> {
                match value {
                    Value::Int(n) => Ok(n as f64),
                    Value::Float(n) => Ok(n),
                    _ => Err(EvalError::InvalidOperands),
                }
            }
            let a = number(a)?;
            let b = number(b)?;
            if op == Divide && b == 0.0 {
                return Err(EvalError::DivisionByZero);
            }
            let result = match op {
                Add => a + b,
                Subtract => a - b,
                Multiply => a * b,
                Divide => a / b,
                _ => return Err(EvalError::InvalidOperands),
            };
            if result.is_finite() {
                Ok(Value::Float(result))
            } else {
                Err(EvalError::Overflow)
            }
        }
    }
}

/// Avalia os símbolos globais em passagens até resolver as dependências.
/// A ausência de progresso encerra a avaliação, inclusive em ciclos.
pub fn evaluate_globals(program: &Program) -> Result<BTreeMap<String, Value>, EvalError> {
    let mut pending = BTreeMap::new();
    let mut values = BTreeMap::new();
    for declaration in &program.declarations {
        // Configuração de recursos não é estado global.
        if declaration.kind == crate::ast::DeclarationKind::Resource {
            let config = crate::resource_config::ResourceConfig::lower(declaration)
                .map_err(|_| EvalError::InvalidOperands)?;
            values.insert(config.name, crate::resource::initial_value());
            continue;
        }
        if let (Some(name), Some(expression)) = (&declaration.name, &declaration.expression) {
            pending.insert(name.as_str(), expression);
        }
        for binding in &declaration.bindings {
            pending.insert(binding.name.as_str(), &binding.expression);
        }
    }
    while !pending.is_empty() {
        let mut resolved = Vec::new();
        for (&name, expression) in &pending {
            match evaluate_in(expression, &values, program, 0) {
                Ok(value) => {
                    values.insert(name.to_owned(), value);
                    resolved.push(name);
                }
                Err(EvalError::UnknownReference(_)) => {}
                Err(error) => return Err(error),
            }
        }
        if resolved.is_empty() {
            return Err(EvalError::UnresolvedDependencies);
        }
        for name in resolved {
            pending.remove(name);
        }
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::RodParser;

    #[test]
    fn evaluates_collection_access() {
        let source = "#state { projects = [{name: \"Orb\"}, {name: \"RodTUI\"}] }\n#derive name = $projects[1].name";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let values = evaluate_globals(&Program::lower(&tree, source).unwrap()).unwrap();
        assert_eq!(values["name"], Value::String("RodTUI".into()));
    }

    #[test]
    fn structured_json_roundtrip() {
        let json = serde_json::json!({"items": [1, true, null, {"name": "Circus"}]});
        let value = Value::from_json(json.clone()).unwrap();
        assert_eq!(serde_json::to_value(value).unwrap(), json);
        assert!(Value::from_json(serde_json::json!(u64::MAX)).is_err());
        assert!(!Value::Array(vec![Value::Float(f64::NAN)]).is_finite());
    }

    #[test]
    fn evaluates_forward_dependencies() {
        let source = "#derive total = $count * 2\n#state { count = 21 }";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let values = evaluate_globals(&Program::lower(&tree, source).unwrap()).unwrap();
        assert_eq!(values["total"], Value::Int(42));
    }

    #[test]
    fn native_collection_operators() {
        let source = "#state { minimum = 2 }\n#derive names = [{name: \"A\", count: 1}, {name: \"B\", count: 3}] |> filter(.count >= $minimum) |> map(.name)";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let values = evaluate_globals(&Program::lower(&tree, source).unwrap()).unwrap();
        assert_eq!(
            values["names"],
            Value::Array(vec![Value::String("B".into())])
        );
    }

    #[test]
    fn comparisons_and_short_circuit() {
        let source = "#derive ok = 2 + 3 >= 5 && true\n#derive safe = false && 1 / 0 == 0\n#derive other = true || 1 / 0 == 0";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let values = evaluate_globals(&Program::lower(&tree, source).unwrap()).unwrap();
        assert_eq!(values["ok"], Value::Bool(true));
        assert_eq!(values["safe"], Value::Bool(false));
        assert_eq!(values["other"], Value::Bool(true));
        assert_eq!(
            compare(
                BinaryOperator::Greater,
                &Value::Int(i64::MAX),
                &Value::Int(i64::MAX - 1)
            ),
            Ok(Value::Bool(true))
        );
    }

    #[test]
    fn rejects_zero_and_overflow() {
        assert_eq!(
            arithmetic(BinaryOperator::Divide, Value::Int(1), Value::Int(0)),
            Err(EvalError::DivisionByZero)
        );
        assert_eq!(
            arithmetic(BinaryOperator::Add, Value::Int(i64::MAX), Value::Int(1)),
            Err(EvalError::Overflow)
        );
    }
}

#[cfg(test)]
mod native_json_tests {
    use super::*;
    #[test]
    fn native_decoder_matches_json_tree() {
        for raw in [
            "null",
            "true",
            "-9223372036854775808",
            "9223372036854775807",
            "1.5",
            "1e2",
            r#"{"a":[null,true,1,"é"],"b":2,"b":3}"#,
        ] {
            let expected = Value::from_json(serde_json::from_str(raw).unwrap()).unwrap();
            assert_eq!(
                Value::parse_json(raw.as_bytes()).unwrap(),
                expected,
                "{raw}"
            );
        }
        for raw in ["9223372036854775808", "1e999", "[1,]", "true false"] {
            assert!(Value::parse_json(raw.as_bytes()).is_err(), "{raw}");
        }
    }
}
