//! Operações puras sobre coleções, sem processos externos.
use crate::{eval::{arithmetic, EvalError, Value}, expression::BinaryOperator};

/// Uma única tabela de aridade serve ao runtime e à análise estática.
pub fn keyed(name: &str) -> bool {
    matches!(name, "sort_by" | "group_by" | "unique_by" | "count_by")
}

// Chaves escalares ordenáveis, sem converter inteiros para floats.
// A variante do enum também participa da ordenação, tornando tipos distintos.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key { Null, Bool(bool), Int(i64), String(String) }

fn key(value: Value) -> Result<Key, EvalError> {
    match value {
        Value::Null => Ok(Key::Null),
        Value::Bool(v) => Ok(Key::Bool(v)),
        Value::Int(v) => Ok(Key::Int(v)),
        Value::String(v) => Ok(Key::String(v)),
        _ => Err(EvalError::InvalidCall("Expected null, bool, int or string key".into())),
    }
}

fn value(key: Key) -> Value {
    match key {
        Key::Null => Value::Null, Key::Bool(v) => Value::Bool(v),
        Key::Int(v) => Value::Int(v), Key::String(v) => Value::String(v),
    }
}

/// Recebe chaves já avaliadas: a expressão é executada uma vez por registro.
pub fn organize(name: &str, items: Vec<(Value, Value)>) -> Result<Value, EvalError> {
    use std::collections::{BTreeMap, BTreeSet};
    let mut pairs = items.into_iter().map(|(k, v)| Ok((key(k)?, v)))
        .collect::<Result<Vec<_>, EvalError>>()?;
    match name {
        "sort_by" => {
            // sort_by é estável: empates preservam a ordem original.
            pairs.sort_by(|a, b| a.0.cmp(&b.0));
            Ok(Value::Array(pairs.into_iter().map(|(_, v)| v).collect()))
        }
        "unique_by" => {
            let mut seen = BTreeSet::new();
            Ok(Value::Array(pairs.into_iter().filter_map(|(k, v)| seen.insert(k).then_some(v)).collect()))
        }
        "group_by" | "count_by" => {
            let mut groups = BTreeMap::<Key, Vec<Value>>::new();
            for (k, v) in pairs { groups.entry(k).or_default().push(v); }
            groups.into_iter().map(|(k, items)| {
                let mut record = BTreeMap::new();
                record.insert("key".into(), value(k));
                if name == "count_by" {
                    record.insert("count".into(), Value::Int(i64::try_from(items.len()).map_err(|_| EvalError::Overflow)?));
                } else { record.insert("items".into(), Value::Array(items)); }
                Ok(Value::Object(record))
            }).collect::<Result<Vec<_>, EvalError>>().map(Value::Array)
        }
        _ => Err(EvalError::InvalidOperands),
    }
}

pub fn arity(name: &str) -> Option<usize> {
    match name {
        "sum" | "avg" | "count" | "reverse" => Some(1),
        "take" | "skip" => Some(2),
        _ => None,
    }
}

pub fn call(name: &str, args: Vec<Value>) -> Result<Value, EvalError> {
    if arity(name) != Some(args.len()) {
        return Err(EvalError::InvalidCall(format!("Invalid arguments for {name}")));
    }
    // into_iter transfere ownership; não clonamos o vetor de entrada.
    let mut args = args.into_iter();
    let Some(Value::Array(mut items)) = args.next() else { return Err(EvalError::InvalidOperands); };
    match name {
        "count" => i64::try_from(items.len()).map(Value::Int).map_err(|_| EvalError::Overflow),
        "reverse" => { items.reverse(); Ok(Value::Array(items)) }
        "take" | "skip" => {
            let Some(Value::Int(n)) = args.next() else { return Err(EvalError::InvalidOperands); };
            let n = usize::try_from(n).map_err(|_| EvalError::InvalidOperands)?;
            if name == "take" { items.truncate(n); Ok(Value::Array(items)) }
            else { Ok(Value::Array(items.into_iter().skip(n).collect())) }
        }
        "sum" | "avg" => {
            let count = items.len();
            if name == "avg" && count == 0 { return Ok(Value::Null); }
            // try_fold interrompe a redução no primeiro erro, inclusive overflow.
            let total = items.into_iter().try_fold(Value::Int(0), |acc, item| {
                if !matches!(item, Value::Int(_) | Value::Float(_)) || !item.is_finite() {
                    return Err(EvalError::InvalidOperands);
                }
                arithmetic(BinaryOperator::Add, acc, item)
            })?;
            if name == "sum" { return Ok(total); }
            arithmetic(BinaryOperator::Divide, total, Value::Float(count as f64))
        }
        _ => Err(EvalError::InvalidOperands),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aggregates_and_checks_overflow() {
        let data = || vec![Value::Array(vec![Value::Int(2), Value::Int(3)])];
        assert_eq!(call("sum", data()), Ok(Value::Int(5)));
        assert_eq!(call("avg", data()), Ok(Value::Float(2.5)));
        assert_eq!(call("count", data()), Ok(Value::Int(2)));
        assert_eq!(call("avg", vec![Value::Array(vec![])]), Ok(Value::Null));
        assert_eq!(call("sum", vec![Value::Array(vec![Value::Int(i64::MAX), Value::Int(1)])]), Err(EvalError::Overflow));
    }
    #[test]
    fn keyed_operators_preserve_order() {
        let pairs = || vec![(Value::Int(2), Value::String("a".into())), (Value::Int(1), Value::String("b".into())), (Value::Int(2), Value::String("c".into()))];
        assert_eq!(organize("sort_by", pairs()), Ok(Value::Array(vec![Value::String("b".into()), Value::String("a".into()), Value::String("c".into())])));
        assert_eq!(organize("unique_by", pairs()), Ok(Value::Array(vec![Value::String("a".into()), Value::String("b".into())])));
        assert!(organize("group_by", pairs()).is_ok());
        assert!(organize("sort_by", vec![(Value::Float(1.0), Value::Null)]).is_err());
    }

    #[test]
    fn pagination_preserves_order() {
        assert_eq!(call("skip", vec![Value::Array(vec![Value::Int(1), Value::Int(2)]), Value::Int(1)]), Ok(Value::Array(vec![Value::Int(2)])));
        assert!(call("take", vec![Value::Array(vec![]), Value::Int(-1)]).is_err());
    }
}
