//! Funções escalares puras, compartilhadas por scripts e consultas.
use crate::eval::{EvalError, Value};

pub fn arity(name: &str) -> Option<usize> {
    match name {
        "int" | "float" | "trim" | "upper" | "lower" | "length" => Some(1),
        "split" | "join" | "contains" => Some(2),
        "replace" => Some(3),
        _ => None,
    }
}

pub fn call(name: &str, args: &[Value]) -> Result<Value, EvalError> {
    use Value::*;
    // Pattern matching valida simultaneamente aridade e tipos, sem clonar argumentos.
    let result = match (name, args) {
        ("int", [Int(n)]) => Int(*n),
        ("int", [String(s)]) => Int(s.trim().parse().map_err(|_| EvalError::InvalidOperands)?),
        ("float", [Int(n)]) => Float(*n as f64),
        ("float", [Float(n)]) => Float(*n),
        ("float", [String(s)]) => Float(s.trim().parse().map_err(|_| EvalError::InvalidOperands)?),
        ("trim", [String(s)]) => String(s.trim().to_owned()),
        ("upper", [String(s)]) => String(s.to_uppercase()),
        ("lower", [String(s)]) => String(s.to_lowercase()),
        ("length", [String(s)]) => Int(i64::try_from(s.chars().count()).map_err(|_| EvalError::Overflow)?),
        ("length", [Array(a)]) => Int(i64::try_from(a.len()).map_err(|_| EvalError::Overflow)?),
        ("length", [Object(o)]) => Int(i64::try_from(o.len()).map_err(|_| EvalError::Overflow)?),
        ("split", [String(s), String(sep)]) if !sep.is_empty() => Array(s.split(sep).map(|v| String(v.to_owned())).collect()),
        ("join", [Array(items), String(sep)]) => {
            // Emprestamos os textos do vetor; apenas o resultado é alocado.
            let parts = items.iter().map(|v| match v {
                String(s) => Ok(s.as_str()),
                _ => Err(EvalError::InvalidOperands),
            }).collect::<Result<Vec<_>, _>>()?;
            String(parts.join(sep))
        }
        ("contains", [String(s), String(needle)]) => Bool(s.contains(needle)),
        ("contains", [Array(items), needle]) => Bool(items.contains(needle)),
        ("replace", [String(s), String(from), String(to)]) => String(s.replace(from, to)),
        _ => return Err(EvalError::InvalidCall(format!("Invalid arguments for {name}"))),
    };
    if result.is_finite() { Ok(result) } else { Err(EvalError::Overflow) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conversions_and_unicode() {
        assert_eq!(call("int", &[Value::String(" 42 ".into())]), Ok(Value::Int(42)));
        assert!(call("float", &[Value::String("NaN".into())]).is_err());
        assert_eq!(call("length", &[Value::String("🦀é".into())]), Ok(Value::Int(2)));
        assert_eq!(call("join", &[Value::Array(vec![Value::String("a".into()), Value::String("b".into())]), Value::String(",".into())]), Ok(Value::String("a,b".into())));
    }
}
