//! Funções escalares puras, compartilhadas por scripts e consultas.
use crate::eval::{EvalError, Value};

pub fn arity(name: &str) -> Option<usize> {
    crate::builtin::arity(name, crate::builtin::Family::Scalar)
}

pub fn call(name: &str, args: &[Value]) -> Result<Value, EvalError> {
    crate::builtin::validate_values(name, args)?;
    use Value::*;
    if matches!(
        name,
        "test"
            | "match"
            | "match_all"
            | "capture"
            | "regex_replace"
            | "regex_split"
            | "snake_case"
            | "camel_case"
            | "pascal_case"
            | "kebab_case"
    ) {
        return crate::pattern::call(name, args);
    }

    if crate::math::scalar(name) {
        return crate::math::scalar_call(name, args);
    }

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
        ("length", [String(s)]) => {
            Int(i64::try_from(s.chars().count()).map_err(|_| EvalError::Overflow)?)
        }
        ("length", [Array(a)]) => Int(i64::try_from(a.len()).map_err(|_| EvalError::Overflow)?),
        ("length", [Object(o)]) => Int(i64::try_from(o.len()).map_err(|_| EvalError::Overflow)?),
        ("split", [String(s), String(sep)]) if !sep.is_empty() => {
            Array(s.split(sep).map(|v| String(v.to_owned())).collect())
        }
        ("join", [Array(items), String(sep)]) => {
            // Emprestamos os textos do vetor; apenas o resultado é alocado.
            let parts = items
                .iter()
                .map(|v| match v {
                    String(s) => Ok(s.as_str()),
                    _ => Err(EvalError::InvalidOperands),
                })
                .collect::<Result<Vec<_>, _>>()?;
            String(parts.join(sep))
        }
        ("contains", [String(s), String(needle)]) => Bool(s.contains(needle)),
        ("contains", [Array(items), needle]) => Bool(items.contains(needle)),
        ("keys", [Object(o)]) => Array(o.keys().cloned().map(String).collect()),
        ("values", [Object(o)]) => Array(o.values().cloned().collect()),
        ("type", [v]) => String(
            match v {
                Null => "null",
                Bool(_) => "bool",
                Int(_) => "int",
                Float(_) => "float",
                String(_) => "string",
                Array(_) => "array",
                Object(_) => "object",
            }
            .into(),
        ),
        ("abs", [Int(n)]) => Int(n.checked_abs().ok_or(EvalError::Overflow)?),
        ("abs", [Float(n)]) => Float(n.abs()),
        ("starts_with", [String(s), String(prefix)]) => Bool(s.starts_with(prefix)),
        ("ends_with", [String(s), String(suffix)]) => Bool(s.ends_with(suffix)),
        ("has", [Object(o), String(k)]) => Bool(o.contains_key(k)),
        ("has", [Array(a), Int(i)]) => Bool(usize::try_from(*i).is_ok_and(|i| i < a.len())),
        ("get", [Object(o), String(k)]) => o.get(k).cloned().unwrap_or(Null),
        ("get", [Array(a), Int(i)]) => usize::try_from(*i)
            .ok()
            .and_then(|i| a.get(i))
            .cloned()
            .unwrap_or(Null),
        // Apenas null ativa o fallback; false, zero e texto vazio são valores válidos.
        ("default", [Null, fallback]) => fallback.clone(),
        ("default", [v, _]) => v.clone(),
        ("entries", [Object(o)]) => Array(
            o.iter()
                .map(|(k, v)| {
                    Object(std::collections::BTreeMap::from([
                        ("key".into(), String(k.clone())),
                        ("value".into(), v.clone()),
                    ]))
                })
                .collect(),
        ),
        ("from_entries", [Array(items)]) => {
            let mut out = std::collections::BTreeMap::new();
            for item in items {
                let Object(entry) = item else {
                    return Err(EvalError::InvalidOperands);
                };
                let (Some(String(key)), Some(value)) = (entry.get("key"), entry.get("value"))
                else {
                    return Err(EvalError::InvalidOperands);
                };
                out.insert(key.clone(), value.clone());
            }
            Object(out)
        }
        ("pick" | "omit", [Object(o), Array(keys)]) => {
            let keys = keys
                .iter()
                .map(|key| match key {
                    String(k) => Ok(k.as_str()),
                    _ => Err(EvalError::InvalidOperands),
                })
                .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
            Object(
                o.iter()
                    .filter(|(k, _)| keys.contains(k.as_str()) == (name == "pick"))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            )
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
        ("trim_start", [String(s)]) => String(s.trim_start().to_owned()),
        ("trim_end", [String(s)]) => String(s.trim_end().to_owned()),
        ("chars", [String(s)]) => Array(s.chars().map(|c| String(c.to_string())).collect()),
        ("lines", [String(s)]) => Array(s.lines().map(|line| String(line.to_owned())).collect()),
        ("capitalize", [String(s)]) => {
            let mut chars = s.chars();
            String(match chars.next() {
                Some(c) => c.to_uppercase().chain(chars).collect(),
                None => std::string::String::new(),
            })
        }
        ("index_of" | "last_index_of", [String(s), String(needle)]) => {
            let offset = if name == "index_of" {
                s.find(needle)
            } else {
                s.rfind(needle)
            };
            Int(match offset {
                Some(byte) => {
                    i64::try_from(s[..byte].chars().count()).map_err(|_| EvalError::Overflow)?
                }
                None => -1,
            })
        }
        ("substring", [String(s), Int(start), Int(end)]) => {
            // Índices em escalares Unicode, não bytes nem unidades UTF-16.
            let len = s.chars().count();
            let clamp = |i: i64| usize::try_from(i.max(0)).unwrap_or(usize::MAX).min(len);
            let (a, b) = (clamp(*start), clamp(*end));
            String(s.chars().skip(a.min(b)).take(a.abs_diff(b)).collect())
        }
        ("repeat", [String(s), Int(n)]) => {
            let n = usize::try_from(*n).map_err(|_| EvalError::InvalidOperands)?;
            if s.len()
                .checked_mul(n)
                .is_none_or(|size| size > 8 * 1024 * 1024)
            {
                return Err(EvalError::Overflow);
            }
            String(s.repeat(n))
        }
        ("pad_start" | "pad_end", [String(s), Int(width), String(fill)]) => {
            let width = usize::try_from(*width).map_err(|_| EvalError::InvalidOperands)?;
            let missing = width.saturating_sub(s.chars().count());
            if missing == 0 || fill.is_empty() {
                String(s.clone())
            } else {
                if missing > (8 * 1024 * 1024usize).saturating_sub(s.len()) / 4 {
                    return Err(EvalError::Overflow);
                }
                let pad: std::string::String = fill.chars().cycle().take(missing).collect();
                String(if name == "pad_start" {
                    pad + s
                } else {
                    s.clone() + &pad
                })
            }
        }
        ("replace_first", [String(s), String(from), String(to)]) => String(s.replacen(from, to, 1)),
        ("replace", [String(s), String(from), String(to)]) => String(s.replace(from, to)),
        _ => {
            return Err(EvalError::InvalidCall(format!(
                "Invalid arguments for {name}"
            )))
        }
    };
    if result.is_finite() {
        Ok(result)
    } else {
        Err(EvalError::Overflow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn padding_reports_wrong_fill_type() {
        let error = call(
            "pad_start",
            &[Value::String("7".into()), Value::Int(5), Value::Int(0)],
        )
        .unwrap_err();
        assert!(
            matches!(error, EvalError::InvalidCall(message) if message.contains("fill expects string, received int"))
        );
    }
    #[test]
    fn unicode_string_helpers() {
        let s = Value::String("🦀éabc".into());
        assert_eq!(
            call("substring", &[s.clone(), Value::Int(0), Value::Int(2)]),
            Ok(Value::String("🦀é".into()))
        );
        assert_eq!(
            call("index_of", &[s, Value::String("a".into())]),
            Ok(Value::Int(2))
        );
        assert_eq!(
            call("repeat", &[Value::String("x".into()), Value::Int(i64::MAX)]),
            Err(EvalError::Overflow)
        );
        assert_eq!(
            call(
                "pad_start",
                &[
                    Value::String("7".into()),
                    Value::Int(3),
                    Value::String("0".into())
                ]
            ),
            Ok(Value::String("007".into()))
        );
    }
    #[test]
    fn object_transformations() {
        let a = Value::Object(std::collections::BTreeMap::from([
            ("a".into(), Value::Null),
            ("b".into(), Value::Int(2)),
        ]));
        let entries = call("entries", &[a.clone()]).unwrap();
        assert_eq!(call("from_entries", &[entries]), Ok(a.clone()));
        let key = Value::String("a".into());
        let picked = call("pick", &[a.clone(), Value::Array(vec![key.clone()])]).unwrap();
        assert_eq!(call("has", &[picked, key.clone()]), Ok(Value::Bool(true)));
        let removed = call("del", &[a.clone(), key.clone()]).unwrap();
        assert_eq!(
            call("omit", &[a.clone(), Value::Array(vec![key.clone()])]),
            Ok(removed)
        );
        let updated = call("set", &[a.clone(), key.clone(), Value::Int(3)]).unwrap();
        assert_eq!(call("merge", &[a, updated.clone()]), Ok(updated));
        assert!(call("from_entries", &[Value::Array(vec![Value::Null])]).is_err());
    }
    #[test]
    fn object_and_null_helpers() {
        let object = Value::Object(std::collections::BTreeMap::from([(
            "a".into(),
            Value::Null,
        )]));
        let key = Value::String("a".into());
        assert_eq!(
            call("has", &[object.clone(), key.clone()]),
            Ok(Value::Bool(true))
        );
        assert_eq!(call("get", &[object.clone(), key]), Ok(Value::Null));
        assert_eq!(
            call("keys", &[object]),
            Ok(Value::Array(vec![Value::String("a".into())]))
        );
        assert_eq!(
            call("default", &[Value::Bool(false), Value::Int(1)]),
            Ok(Value::Bool(false))
        );
        assert_eq!(
            call("abs", &[Value::Int(i64::MIN)]),
            Err(EvalError::Overflow)
        );
        assert_eq!(
            call(
                "starts_with",
                &[Value::String("🦀abc".into()), Value::String("🦀".into())]
            ),
            Ok(Value::Bool(true))
        );
    }
    #[test]
    fn conversions_and_unicode() {
        assert_eq!(
            call("int", &[Value::String(" 42 ".into())]),
            Ok(Value::Int(42))
        );
        assert!(call("float", &[Value::String("NaN".into())]).is_err());
        assert_eq!(
            call("length", &[Value::String("🦀é".into())]),
            Ok(Value::Int(2))
        );
        assert_eq!(
            call(
                "join",
                &[
                    Value::Array(vec![Value::String("a".into()), Value::String("b".into())]),
                    Value::String(",".into())
                ]
            ),
            Ok(Value::String("a,b".into()))
        );
    }
}
