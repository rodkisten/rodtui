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

// Cada estágio possui seu próprio estado; o plano empresta a AST.
enum Stage<'a> {
    Filter(&'a rodlang::expression::Expression),
    Map(&'a rodlang::expression::Expression),
    Take(usize),
    Skip(usize),
}

fn plan<'a>(expr: &'a rodlang::expression::Expression, stages: &mut Vec<Stage<'a>>) -> io::Result<()> {
    use rodlang::{expression::ExpressionKind, eval::{evaluate, Value}};
    use std::collections::BTreeMap;
    match &expr.kind {
        ExpressionKind::Reference(name) if name == "input" => Ok(()),
        ExpressionKind::Call { name, arguments } => {
            let [input, arg] = arguments.as_slice() else {
                return Err(io::Error::other("Expected streaming stage with one argument"));
            };
            plan(input, stages)?;
            let stage = match name.as_str() {
                "filter" => Stage::Filter(arg),
                "map" => Stage::Map(arg),
                "take" | "skip" => {
                    // Avalia o limite uma vez, antes de consumir qualquer registro.
                    let Value::Int(n) = evaluate(arg, &BTreeMap::new()).map_err(|e| io::Error::other(format!("{e:?}")))? else {
                        return Err(io::Error::other("Expected integer limit"));
                    };
                    let n = usize::try_from(n).map_err(|_| io::Error::other("Expected nonnegative limit"))?;
                    if name == "take" { Stage::Take(n) } else { Stage::Skip(n) }
                }
                _ => return Err(io::Error::other(format!("Unsupported streaming stage {name}"))),
            };
            stages.push(stage);
            Ok(())
        }
        _ => Err(io::Error::other("Expected streaming pipeline")),
    }
}

fn stream_query(body: &rodlang::expression::Expression, file: Option<&str>, input: &str, output: &str) -> io::Result<i32> {
    use std::io::BufReader;
    if input != "ndjson" || !matches!(output, "json" | "ndjson" | "raw") {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Streaming requires NDJSON input, JSON/NDJSON/raw output"));
    }
    let mut stages = Vec::new();
    plan(body, &mut stages)?;
    let stdout = io::stdout();
    let mut out = stdout.lock();
    match file {
        None | Some("-") => process_records(io::stdin().lock(), &mut out, &mut stages, output)?,
        Some(path) => process_records(BufReader::new(std::fs::File::open(path)?), &mut out, &mut stages, output)?,
    }
    Ok(0)
}

fn process_records<R: io::BufRead, W: Write>(mut reader: R, mut writer: W, stages: &mut [Stage<'_>], output: &str) -> io::Result<()> {
    use rodlang::eval::{evaluate, Value};
    use std::collections::BTreeMap;
    // O limite inclui a quebra de linha e impede crescimento ilimitado do buffer.
    const MAX_RECORD: usize = 8 * 1024 * 1024;
    let mut line = Vec::new();
    let mut number = 0usize;
    loop {
        // Mesmo take(0) após outros estágios encerra antes da primeira leitura.
        if stages.iter().any(|stage| matches!(stage, Stage::Take(0))) { break; }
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
        let mut current = Some(value);
        for stage in stages.iter_mut() {
            let Some(item) = current.take() else { break; };
            current = match stage {
                Stage::Filter(expr) => {
                    let scope = BTreeMap::from([("@record".to_owned(), item)]);
                    match evaluate(expr, &scope).map_err(|e| io::Error::other(format!("Record {number}: {e:?}")))? {
                        Value::Bool(true) => scope.into_values().next(),
                        Value::Bool(false) => None,
                        _ => return Err(io::Error::other(format!("Record {number}: expected boolean predicate"))),
                    }
                }
                Stage::Map(expr) => {
                    let scope = BTreeMap::from([("@record".to_owned(), item)]);
                    Some(evaluate(expr, &scope).map_err(|e| io::Error::other(format!("Record {number}: {e:?}")))?)
                }
                Stage::Take(remaining) => {
                    *remaining -= 1;
                    Some(item)
                }
                Stage::Skip(remaining) if *remaining > 0 => {
                    *remaining -= 1;
                    None
                }
                Stage::Skip(_) => Some(item),
            };
        }
        if let Some(item) = current {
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
    fn take_stops_before_invalid_next_record() {
        let source = "#derive result = $input |> skip(1) |> take(1)";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = rodlang::ast::Program::lower(&tree, source).unwrap();
        let mut stages = Vec::new();
        plan(program.declarations[0].expression.as_ref().unwrap(), &mut stages).unwrap();
        let mut out = Vec::new();
        process_records(io::Cursor::new(b"1\n2\ninvalid\n"), &mut out, &mut stages, "json").unwrap();
        assert_eq!(out, b"2\n");
    }

    #[test]
    fn stream_filters_and_maps_records() {
        let source = "#derive result = $input |> filter(.active) |> map(.name)";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = rodlang::ast::Program::lower(&tree, source).unwrap();
        let body = program.declarations[0].expression.as_ref().unwrap();
        let mut stages = Vec::new();
        plan(body, &mut stages).unwrap();
        let mut out = Vec::new();
        process_records(io::Cursor::new(b"{\"active\":true,\"name\":\"A\"}\n{\"active\":false,\"name\":\"B\"}\n"), &mut out, &mut stages, "raw").unwrap();
        assert_eq!(out, b"A\n");
    }
}
