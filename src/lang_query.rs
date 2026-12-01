//! Adaptador compartilhado entre rod e rodtui lang query.
use std::io::{self, Read, Write};
use rodlang::{parser::RodParser, check::syntax_diagnostics, diagnostic};

pub fn query(expression: &str, file: Option<&str>, input: &str, output: &str, compact: bool, stream: bool) -> io::Result<i32> {
    use rodlang::{ast::Program, eval::{evaluate, Value}};
    use std::collections::BTreeMap;
    // O ponto isolado é identidade; os demais estágios recebem a entrada implicitamente.
    let expression = expression.trim();
    let source = if expression == "." {
        "#derive result = $input".to_owned()
    } else {
        format!("#derive result = $input |> {expression}")
    };
    let mut parser = RodParser::new().map_err(io::Error::other)?;
    let tree = parser.parse(&source).ok_or_else(|| io::Error::other("Parsing failed"))?;
    if tree.root_node().has_error() {
        for item in syntax_diagnostics(&tree, &source) {
            diagnostic::render(&item, "<query>", &source, io::stderr().lock(), false)?;
        }
        return Ok(1);
    }
    let program = Program::lower(&tree, &source).ok_or_else(|| io::Error::other("Invalid expression"))?;
    let [declaration] = program.declarations.as_slice() else {
        return Err(io::Error::other("Expected one pipeline expression"));
    };
    let body = declaration.expression.as_ref().ok_or_else(|| io::Error::other("Expected expression"))?;
    if stream {
        return stream_query(body, file, input, output);
    }
    let raw = match file {
        None | Some("-") => {
            let mut raw = String::new();
            io::stdin().read_to_string(&mut raw)?;
            raw
        }
        Some(path) => std::fs::read_to_string(path)?,
    };
    let value = rodlang::codec::call(&format!("{input}_parse"), &[Value::String(raw)]).map_err(io::Error::other)?;
    let values = BTreeMap::from([("input".to_owned(), value)]);
    let result = evaluate(body, &values).map_err(|error| io::Error::other(format!("{error:?}")))?;
    // Serializa antes de escrever para evitar saída parcial em caso de erro.
    let rendered = match output {
        "json" if compact => serde_json::to_string(&result).map_err(io::Error::other)?,
        "json" => serde_json::to_string_pretty(&result).map_err(io::Error::other)?,
        "raw" => match result { Value::String(s) => s, _ => serde_json::to_string(&result).map_err(io::Error::other)? },
        "yaml" | "ndjson" => match rodlang::codec::call(&format!("{output}_stringify"), &[result]).map_err(io::Error::other)? {
            Value::String(s) => s,
            _ => return Err(io::Error::other("Expected encoded text")),
        },
        _ => return Err(io::Error::other("Unsupported output format")),
    };
    let mut out = io::stdout().lock();
    out.write_all(rendered.as_bytes())?;
    if !rendered.ends_with('\n') { writeln!(out)?; }
    Ok(0)
}

 // Valida a espinha do pipeline antes de abrir a entrada.
fn streamable(expr: &rodlang::expression::Expression) -> bool {
    use rodlang::expression::ExpressionKind;
    match &expr.kind {
        ExpressionKind::Reference(name) => name == "input",
        ExpressionKind::Call { name, arguments } if matches!(name.as_str(), "filter" | "map") => {
            matches!(arguments.as_slice(), [input, _] if streamable(input))
        }
        _ => false,
    }
}

fn stream_query(body: &rodlang::expression::Expression, file: Option<&str>, input: &str, output: &str) -> io::Result<i32> {
    use std::io::BufReader;
    if input != "ndjson" || !matches!(output, "json" | "ndjson" | "raw") || !streamable(body) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Streaming requires NDJSON input, JSON/NDJSON/raw output and filter/map stages"));
    }
    let stdout = io::stdout();
    let mut out = stdout.lock();
    match file {
        None | Some("-") => process_records(io::stdin().lock(), &mut out, body, output)?,
        Some(path) => process_records(BufReader::new(std::fs::File::open(path)?), &mut out, body, output)?,
    }
    Ok(0)
}

fn process_records<R: io::BufRead, W: Write>(mut reader: R, mut writer: W, body: &rodlang::expression::Expression, output: &str) -> io::Result<()> {
    use rodlang::eval::{evaluate, Value};
    use std::collections::BTreeMap;
    // O limite inclui a quebra de linha e impede crescimento ilimitado do buffer.
    const MAX_RECORD: usize = 8 * 1024 * 1024;
    let mut line = Vec::new();
    let mut number = 0usize;
    loop {
        line.clear();
        // take limita os bytes consumidos por read_until, inclusive em pipes infinitos.
        let read = io::BufRead::read_until(&mut reader.by_ref().take((MAX_RECORD + 1) as u64), b'\n', &mut line)?;
        if read == 0 { break; }
        number += 1;
        if line.len() > MAX_RECORD {
            return Err(io::Error::other(format!("Record {number}: exceeds 8 MiB limit")));
        }
        if line.iter().all(u8::is_ascii_whitespace) { continue; }
        let parsed = serde_json::from_slice(&line).map_err(|e| io::Error::other(format!("Record {number}: {e}")))?;
        let value = Value::from_json(parsed).map_err(|e| io::Error::other(format!("Record {number}: {e}")))?;
        // Um array unitário reutiliza a semântica existente de map/filter.
        let values = BTreeMap::from([("input".to_owned(), Value::Array(vec![value]))]);
        let result = evaluate(body, &values).map_err(|e| io::Error::other(format!("Record {number}: {e:?}")))?;
        let Value::Array(items) = result else { return Err(io::Error::other("Expected streaming array")); };
        for item in items {
            match (&item, output) {
                (Value::String(s), "raw") => writer.write_all(s.as_bytes())?,
                _ => serde_json::to_writer(&mut writer, &item).map_err(io::Error::other)?,
            }
            writeln!(writer)?;
        }
        // Entrega resultados imediatamente, inclusive quando stdout é outro pipe.
        writer.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stream_filters_and_maps_records() {
        let source = "#derive result = $input |> filter(.active) |> map(.name)";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = rodlang::ast::Program::lower(&tree, source).unwrap();
        let body = program.declarations[0].expression.as_ref().unwrap();
        assert!(streamable(body));
        let mut out = Vec::new();
        process_records(io::Cursor::new(b"{\"active\":true,\"name\":\"A\"}\n{\"active\":false,\"name\":\"B\"}\n"), &mut out, body, "raw").unwrap();
        assert_eq!(out, b"A\n");
    }
}
