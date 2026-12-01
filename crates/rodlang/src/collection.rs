//! Operações puras sobre coleções, sem processos externos.
use crate::{eval::{arithmetic, EvalError, Value}, expression::BinaryOperator};

/// Uma única tabela de aridade serve ao runtime e à análise estática.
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
    fn pagination_preserves_order() {
        assert_eq!(call("skip", vec![Value::Array(vec![Value::Int(1), Value::Int(2)]), Value::Int(1)]), Ok(Value::Array(vec![Value::Int(2)])));
        assert!(call("take", vec![Value::Array(vec![]), Value::Int(-1)]).is_err());
    }
}
