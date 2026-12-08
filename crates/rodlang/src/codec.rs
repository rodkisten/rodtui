//! Codecs puros: recebem valores emprestados e devolvem valores próprios.
use crate::eval::Value;
use std::collections::BTreeMap;

pub const NAMES: &[&str] = &[
    "json_parse",
    "json_stringify",
    "yaml_parse",
    "yaml_stringify",
    "csv_parse",
    "tsv_parse",
    "ndjson_parse",
    "ndjson_stringify",
];

pub fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    let [value] = args else {
        return Err(format!("{name} expects one argument"));
    };
    let input = || match value {
        Value::String(s) => Ok(s.as_str()),
        _ => Err(format!("{name} expects a string")),
    };
    if !value.is_finite() {
        return Err("Non-finite number".into());
    }
    match name {
        "json_parse" => {
            Value::from_json(serde_json::from_str(input()?).map_err(|e| e.to_string())?)
        }
        "json_stringify" => serde_json::to_string(value)
            .map(Value::String)
            .map_err(|e| e.to_string()),
        "yaml_parse" => {
            let yaml: serde_yaml_ng::Value =
                serde_yaml_ng::from_str(input()?).map_err(|e| e.to_string())?;
            from_yaml(yaml, 0)
        }
        "yaml_stringify" => serde_yaml_ng::to_string(value)
            .map(Value::String)
            .map_err(|e| e.to_string()),
        "csv_parse" => records(input()?, b','),
        "tsv_parse" => records(input()?, b'\t'),
        "ndjson_parse" => input()?
            .lines()
            .enumerate()
            .filter(|(_, line)| !line.trim().is_empty())
            .map(|(i, line)| {
                let json =
                    serde_json::from_str(line).map_err(|e| format!("Line {}: {e}", i + 1))?;
                Value::from_json(json).map_err(|e| format!("Line {}: {e}", i + 1))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        "ndjson_stringify" => {
            let Value::Array(items) = value else {
                return Err("Expected array".into());
            };
            let mut output = String::new();
            for item in items {
                output.push_str(&serde_json::to_string(item).map_err(|e| e.to_string())?);
                output.push('\n');
            }
            Ok(Value::String(output))
        }
        _ => Err(format!("Unknown codec {name}")),
    }
}

// Não convertemos chaves YAML arbitrárias em texto silenciosamente.
fn from_yaml(value: serde_yaml_ng::Value, depth: usize) -> Result<Value, String> {
    use serde_yaml_ng::Value as Y;
    if depth >= 128 {
        return Err("YAML nesting limit exceeded".into());
    }
    match value {
        Y::Null => Ok(Value::Null),
        Y::Bool(v) => Ok(Value::Bool(v)),
        Y::String(v) => Ok(Value::String(v)),
        Y::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(Value::Int(i))
            } else if n.as_u64().is_some() {
                Err("Integer outside i64 range".into())
            } else {
                n.as_f64()
                    .filter(|v| v.is_finite())
                    .map(Value::Float)
                    .ok_or("Invalid number".into())
            }
        }
        Y::Sequence(items) => items
            .into_iter()
            .map(|v| from_yaml(v, depth + 1))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        Y::Mapping(items) => {
            let mut result = BTreeMap::new();
            for (key, value) in items {
                let Y::String(key) = key else {
                    return Err("YAML keys must be strings".into());
                };
                result.insert(key, from_yaml(value, depth + 1)?);
            }
            Ok(Value::Object(result))
        }
        Y::Tagged(_) => Err("YAML tags are unsupported".into()),
    }
}

fn records(input: &str, delimiter: u8) -> Result<Value, String> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .from_reader(input.as_bytes());
    let headers = reader.headers().map_err(|e| e.to_string())?.clone();
    let unique: std::collections::BTreeSet<_> = headers.iter().collect();
    if unique.len() != headers.len() {
        return Err("Duplicate column names".into());
    }
    // CSV não possui tipos nativos: preservamos cada campo como string.
    reader
        .records()
        .map(|row| {
            let row = row.map_err(|e| e.to_string())?;
            Ok(Value::Object(
                headers
                    .iter()
                    .zip(row.iter())
                    .map(|(k, v)| (k.to_owned(), Value::String(v.to_owned())))
                    .collect(),
            ))
        })
        .collect::<Result<Vec<_>, String>>()
        .map(Value::Array)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codecs_preserve_structured_values() {
        let json = call("json_parse", &[Value::String("{\"a\":[1,true]}".into())]).unwrap();
        let yaml = call("yaml_stringify", std::slice::from_ref(&json)).unwrap();
        assert_eq!(call("yaml_parse", &[yaml]).unwrap(), json);
        assert!(call("yaml_parse", &[Value::String("1: value".into())]).is_err());
    }
    #[test]
    fn records_and_ndjson() {
        let rows = call("csv_parse", &[Value::String("name,count\nOrb,42\n".into())]).unwrap();
        let encoded = call("ndjson_stringify", std::slice::from_ref(&rows)).unwrap();
        assert_eq!(call("ndjson_parse", &[encoded]).unwrap(), rows);
        assert!(call("csv_parse", &[Value::String("a,a\n1,2".into())]).is_err());
    }
}
