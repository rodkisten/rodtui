//! Funções escalares puras, compartilhadas por scripts e consultas.
use crate::eval::{EvalError, Value};

pub fn arity(name: &str) -> Option<usize> {
    match name {
        "int" | "float" | "trim" | "upper" | "lower" | "length" | "keys" | "values" | "type" | "abs" | "entries" | "from_entries" => Some(1),
        "split" | "join" | "contains" | "starts_with" | "ends_with" | "has" | "get" | "default" | "pick" | "omit" | "merge" | "del" => Some(2),
        "replace" | "set" => Some(3),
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
        ("keys", [Object(o)]) => Array(o.keys().cloned().map(String).collect()),
        ("values", [Object(o)]) => Array(o.values().cloned().collect()),
        ("type", [v]) => String(match v {
            Null => "null", Bool(_) => "bool", Int(_) => "int", Float(_) => "float",
            String(_) => "string", Array(_) => "array", Object(_) => "object",
        }.into()),
        ("abs", [Int(n)]) => Int(n.checked_abs().ok_or(EvalError::Overflow)?),
        ("abs", [Float(n)]) => Float(n.abs()),
        ("starts_with", [String(s), String(prefix)]) => Bool(s.starts_with(prefix)),
        ("ends_with", [String(s), String(suffix)]) => Bool(s.ends_with(suffix)),
        ("has", [Object(o), String(k)]) => Bool(o.contains_key(k)),
        ("has", [Array(a), Int(i)]) => Bool(usize::try_from(*i).is_ok_and(|i| i < a.len())),
        ("get", [Object(o), String(k)]) => o.get(k).cloned().unwrap_or(Null),
        ("get", [Array(a), Int(i)]) => usize::try_from(*i).ok().and_then(|i| a.get(i)).cloned().unwrap_or(Null),
        // Apenas null ativa o fallback; false, zero e texto vazio são valores válidos.
        ("default", [Null, fallback]) => fallback.clone(),
        ("default", [v, _]) => v.clone(),
        ("entries", [Object(o)]) => Array(o.iter().map(|(k, v)| Object(std::collections::BTreeMap::from([
            ("key".into(), String(k.clone())), ("value".into(), v.clone())
        ]))).collect()),
        ("from_entries", [Array(items)]) => {
            let mut out = std::collections::BTreeMap::new();
            for item in items {
                let Object(entry) = item else { return Err(EvalError::InvalidOperands); };
                let (Some(String(key)), Some(value)) = (entry.get("key"), entry.get("value")) else { return Err(EvalError::InvalidOperands); };
                out.insert(key.clone(), value.clone());
            }
            Object(out)
        }
        ("pick" | "omit", [Object(o), Array(keys)]) => {
            let keys = keys.iter().map(|key| match key {
                String(k) => Ok(k.as_str()), _ => Err(EvalError::InvalidOperands),
            }).collect::<Result<std::collections::BTreeSet<_>, _>>()?;
            Object(o.iter().filter(|(k, _)| keys.contains(k.as_str()) == (name == "pick"))
                .map(|(k, v)| (k.clone(), v.clone())).collect())
        }
        ("merge", [Object(a), Object(b)]) => {
            let mut out = a.clone();
            out.extend(b.clone());
            Object(out)
        }
        ("set", [Object(o), String(key), value]) => {
            let mut out = o.clone();
            out.insert(key.clone(), value.clone());
            Object(out)
        }
        ("del", [Object(o), String(key)]) => {
            let mut out = o.clone();
            out.remove(key);
            Object(out)
        }
        ("replace", [String(s), String(from), String(to)]) => String(s.replace(from, to)),
        _ => return Err(EvalError::InvalidCall(format!("Invalid arguments for {name}"))),
    };
    if result.is_finite() { Ok(result) } else { Err(EvalError::Overflow) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn object_transformations() {
        let a = Value::Object(std::collections::BTreeMap::from([("a".into(), Value::Null), ("b".into(), Value::Int(2))]));
        let entries = call("entries", &[a.clone()]).unwrap();
        assert_eq!(call("from_entries", &[entries]), Ok(a.clone()));
        let key = Value::String("a".into());
        let picked = call("pick", &[a.clone(), Value::Array(vec![key.clone()])]).unwrap();
        assert_eq!(call("has", &[picked, key.clone()]), Ok(Value::Bool(true)));
        let removed = call("del", &[a.clone(), key.clone()]).unwrap();
        assert_eq!(call("omit", &[a.clone(), Value::Array(vec![key.clone()])]), Ok(removed));
        let updated = call("set", &[a.clone(), key.clone(), Value::Int(3)]).unwrap();
        assert_eq!(call("merge", &[a, updated.clone()]), Ok(updated));
        assert!(call("from_entries", &[Value::Array(vec![Value::Null])]).is_err());
    }
    #[test]
    fn object_and_null_helpers() {
        let object = Value::Object(std::collections::BTreeMap::from([("a".into(), Value::Null)]));
        let key = Value::String("a".into());
        assert_eq!(call("has", &[object.clone(), key.clone()]), Ok(Value::Bool(true)));
        assert_eq!(call("get", &[object.clone(), key]), Ok(Value::Null));
        assert_eq!(call("keys", &[object]), Ok(Value::Array(vec![Value::String("a".into())])));
        assert_eq!(call("default", &[Value::Bool(false), Value::Int(1)]), Ok(Value::Bool(false)));
        assert_eq!(call("abs", &[Value::Int(i64::MIN)]), Err(EvalError::Overflow));
        assert_eq!(call("starts_with", &[Value::String("🦀abc".into()), Value::String("🦀".into())]), Ok(Value::Bool(true)));
    }
    #[test]
    fn conversions_and_unicode() {
        assert_eq!(call("int", &[Value::String(" 42 ".into())]), Ok(Value::Int(42)));
        assert!(call("float", &[Value::String("NaN".into())]).is_err());
        assert_eq!(call("length", &[Value::String("🦀é".into())]), Ok(Value::Int(2)));
        assert_eq!(call("join", &[Value::Array(vec![Value::String("a".into()), Value::String("b".into())]), Value::String(",".into())]), Ok(Value::String("a,b".into())));
    }
}
