//! Adaptador compartilhado do jaq, independente da CLI.
use serde_json::Value;
use std::io;

/// Cada emissão do filtro permanece um elemento distinto do vetor.
/// O limite controla a quantidade de emissões, não o custo computacional do filtro.
pub fn query(input: &Value, query: &str) -> io::Result<Vec<Value>> {
    use jaq_core::{
        data,
        load::{Arena, File, Loader},
        unwrap_valr, Compiler, Ctx, Vars,
    };
    use jaq_json::{read, Val};
    // A arena mantém os módulos emprestados vivos durante a compilação.
    let arena = Arena::default();
    let loader = Loader::new(
        jaq_core::defs()
            .chain(jaq_std::defs())
            .chain(jaq_json::defs()),
    );
    let modules = loader
        .load(
            &arena,
            File {
                code: query,
                path: (),
            },
        )
        .map_err(|_| io::Error::other("invalid jaq query syntax"))?;
    let filter = Compiler::default()
        .with_funs(
            jaq_core::funs()
                .chain(jaq_std::funs())
                .chain(jaq_json::funs()),
        )
        .compile(modules)
        .map_err(|_| io::Error::other("jaq query compilation failed"))?;
    let encoded = serde_json::to_vec(input).map_err(io::Error::other)?;
    let input = read::parse_single(encoded.as_slice())
        .map_err(|_| io::Error::other("jaq input parsing failed"))?;
    let ctx = Ctx::<data::JustLut<Val>>::new(&filter.lut, Vars::new([]));
    let mut result = Vec::new();
    for output in filter.id.run((ctx, input)).map(unwrap_valr) {
        if result.len() >= 100_000 {
            return Err(io::Error::other("jaq output exceeds 100000 emissions"));
        }
        let output = output.map_err(|_| io::Error::other("jaq query execution failed"))?;
        result.push(serde_json::from_str(&output.to_string()).map_err(io::Error::other)?);
    }
    Ok(result)
}

pub fn call(name: &str, args: &[crate::eval::Value]) -> Result<crate::eval::Value, String> {
    use crate::eval::Value;
    let [input, Value::String(filter)] = args else {
        return Err("Expected input and filter string".into());
    };
    if !input.is_finite() {
        return Err("Non-finite input".into());
    }
    let json = serde_json::to_value(input).map_err(|e| e.to_string())?;
    let outputs = query(&json, filter).map_err(|e| e.to_string())?;
    let mut values = outputs
        .into_iter()
        .map(Value::from_json)
        .collect::<Result<Vec<_>, _>>()?;
    match name {
        "jq_all" => Ok(Value::Array(values)),
        "jq" if values.len() == 1 => values.pop().ok_or_else(|| "Missing result".into()),
        "jq" => Err(format!(
            "Expected exactly one result, got {}; use jq_all",
            values.len()
        )),
        _ => Err("Unknown query builtin".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_emission_boundaries() {
        let input = serde_json::json!([1, 2]);
        assert_eq!(query(&input, ".").unwrap(), vec![input.clone()]);
        assert_eq!(
            query(&input, ".[]").unwrap(),
            vec![serde_json::json!(1), serde_json::json!(2)]
        );
        assert!(query(&input, "empty").unwrap().is_empty());
        assert!(query(&input, ".[").is_err());
    }
    #[test]
    fn strict_single_result() {
        use crate::eval::Value;
        let args = [
            Value::Array(vec![Value::Int(1), Value::Int(2)]),
            Value::String(".[]".into()),
        ];
        assert!(call("jq", &args).is_err());
        assert_eq!(call("jq_all", &args).unwrap(), args[0]);
    }
}
