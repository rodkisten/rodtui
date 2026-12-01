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
    if input == "text" { return Err(io::Error::other("Text input requires --stream")); }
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
    Reduce(Accumulator),
    Scan(Accumulator),
    Window { size: usize, items: std::collections::VecDeque<rodlang::eval::Value> },
}

// O acumulador possui somente um total e um contador, nunca os registros.
struct Accumulator {
    kind: &'static str,
    count: i64,
    total: rodlang::eval::Value,
}

impl Accumulator {
    fn new(kind: &'static str) -> Self {
        Self { kind, count: 0, total: rodlang::eval::Value::Int(0) }
    }

    fn push(&mut self, item: rodlang::eval::Value) -> io::Result<()> {
        use rodlang::eval::Value;
        self.count = self.count.checked_add(1).ok_or_else(|| io::Error::other("Count overflow"))?;
        if self.kind != "count" {
            if !matches!(item, Value::Int(_) | Value::Float(_)) {
                return Err(io::Error::other("Expected numeric record"));
            }
            // Reutiliza a aritmética validada da biblioteca, com overflow e promoção.
            self.total = rodlang::collection::call("sum", vec![Value::Array(vec![self.total.clone(), item])])
                .map_err(|e| io::Error::other(format!("{e:?}")))?;
        }
        Ok(())
    }

    fn result(&self) -> rodlang::eval::Value {
        use rodlang::eval::Value;
        match self.kind {
            "count" => Value::Int(self.count),
            "avg" if self.count == 0 => Value::Null,
            "avg" => {
                let total = match &self.total { Value::Int(n) => *n as f64, Value::Float(n) => *n, _ => unreachable!("numeric accumulator") };
                Value::Float(total / self.count as f64)
            }
            _ => self.total.clone(),
        }
    }
}

fn plan<'a>(expr: &'a rodlang::expression::Expression, stages: &mut Vec<Stage<'a>>) -> io::Result<()> {
    use rodlang::{expression::ExpressionKind, eval::{evaluate, Value}};
    use std::collections::BTreeMap;
    match &expr.kind {
        ExpressionKind::Reference(name) if name == "input" => Ok(()),
        ExpressionKind::Call { name, arguments } => {
            if let [input] = arguments.as_slice() {
                let (kind, scan) = match name.as_str() {
                    "count" => ("count", false),
                    "sum" => ("sum", false),
                    "avg" => ("avg", false),
                    "scan_count" => ("count", true),
                    "scan_sum" => ("sum", true),
                    "scan_avg" => ("avg", true),
                    _ => return Err(io::Error::other(format!("Unsupported streaming stage {name}"))),
                };
                plan(input, stages)?;
                stages.push(if scan { Stage::Scan(Accumulator::new(kind)) } else { Stage::Reduce(Accumulator::new(kind)) });
                return Ok(());
            }
            let [input, arg] = arguments.as_slice() else {
                return Err(io::Error::other("Expected streaming stage with one argument"));
            };
            plan(input, stages)?;
            let stage = match name.as_str() {
                "filter" => Stage::Filter(arg),
                "map" => Stage::Map(arg),
                "take" | "skip" | "window" => {
                    // Avalia o limite uma vez, antes de consumir qualquer registro.
                    let Value::Int(n) = evaluate(arg, &BTreeMap::new()).map_err(|e| io::Error::other(format!("{e:?}")))? else {
                        return Err(io::Error::other("Expected integer limit"));
                    };
                    let n = usize::try_from(n).map_err(|_| io::Error::other("Expected nonnegative limit"))?;
                    match name.as_str() {
                        "take" => Stage::Take(n),
                        "skip" => Stage::Skip(n),
                        // Limita a quantidade de registros retidos; não reserva tudo antecipadamente.
                        "window" if (1..=10_000).contains(&n) => Stage::Window { size: n, items: std::collections::VecDeque::new() },
                        _ => return Err(io::Error::other("Window size must be between 1 and 10000")),
                    }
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
    if !matches!(input, "ndjson" | "csv" | "tsv" | "text") || !matches!(output, "json" | "ndjson" | "raw") {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Streaming requires NDJSON/CSV/TSV/text input, JSON/NDJSON/raw output"));
    }
    let mut stages = Vec::new();
    plan(body, &mut stages)?;
    validate_plan(&stages)?;
    let stdout = io::stdout();
    let mut out = stdout.lock();
    match file {
        None | Some("-") => process_input(io::stdin().lock(), &mut out, &mut stages, input, output)?,
        Some(path) => process_input(BufReader::new(std::fs::File::open(path)?), &mut out, &mut stages, input, output)?,
    }
    Ok(0)
}

// Reduções finais são terminais nesta versão; scans podem ser encadeados.
fn validate_plan(stages: &[Stage<'_>]) -> io::Result<()> {
    if stages.iter().take(stages.len().saturating_sub(1)).any(|stage| matches!(stage, Stage::Reduce(_))) {
        return Err(io::Error::other("Final reduction must be the last streaming stage"));
    }
    Ok(())
}

// O decoder fornece um registro por chamada; o motor não conhece o formato.
fn process_input<R: io::BufRead, W: Write>(reader: R, mut writer: W, stages: &mut [Stage<'_>], input: &str, output: &str) -> io::Result<()> {
    process_events(reader, stages, input, |item| {
        match (&item, output) {
            (rodlang::eval::Value::String(s), "raw") => writer.write_all(s.as_bytes())?,
            _ => {
                // Serializa antes de escrever para preservar BrokenPipe como erro de I/O.
                let bytes = serde_json::to_vec(&item).map_err(io::Error::other)?;
                writer.write_all(&bytes)?;
            }
        }
        writeln!(writer)?;
        writer.flush()
    })
}

// O destino recebe ownership do valor, sem serialização intermediária.
fn process_events<R: io::BufRead, E: FnMut(rodlang::eval::Value) -> io::Result<()>>(reader: R, stages: &mut [Stage<'_>], input: &str, emit: E) -> io::Result<()> {
    use rodlang::eval::Value;
    use std::collections::{BTreeMap, BTreeSet};
    if matches!(input, "csv" | "tsv") {
        // csv mantém o estado de aspas e aceita campos com quebras de linha.
        let mut csv = csv::ReaderBuilder::new().delimiter(if input == "tsv" { b'\t' } else { b',' }).from_reader(reader);
        let mut headers = None;
        let mut record = csv::StringRecord::new();
        return drive(stages, emit, || {
            // Inicialização preguiçosa: take(0) não lê nem o cabeçalho.
            if headers.is_none() {
                let names = csv.headers().map_err(io::Error::other)?.clone();
                let unique: BTreeSet<_> = names.iter().collect();
                if unique.len() != names.len() { return Err(io::Error::other("Duplicate CSV header")); }
                headers = Some(names);
            }
            if !csv.read_record(&mut record).map_err(io::Error::other)? { return Ok(None); }
            let names = headers.as_ref().expect("initialized headers");
            let object = names.iter().zip(record.iter()).map(|(k,v)| (k.to_owned(), Value::String(v.to_owned()))).collect::<BTreeMap<_,_>>();
            Ok(Some(Value::Object(object)))
        });
    }
    let mut reader = reader;
    let mut line = Vec::new();
    let mut number = 0usize;
    drive(stages, emit, || loop {
        const MAX_RECORD: usize = 8 * 1024 * 1024;
        line.clear();
        let read = io::BufRead::read_until(&mut reader.by_ref().take((MAX_RECORD + 1) as u64), b'\n', &mut line)?;
        if read == 0 { return Ok(None); }
        number += 1;
        if line.len() > MAX_RECORD { return Err(io::Error::other(format!("Line {number}: exceeds 8 MiB limit"))); }
        if input == "text" {
            // Remove apenas o terminador, preservando espaços e linhas vazias.
            if line.last() == Some(&b'\n') {
                line.pop();
                if line.last() == Some(&b'\r') { line.pop(); }
            }
            let value = std::str::from_utf8(&line).map_err(io::Error::other)?;
            return Ok(Some(Value::Object(BTreeMap::from([("line".to_owned(), Value::String(value.to_owned()))]))));
        }
        if line.iter().all(u8::is_ascii_whitespace) { continue; }
        let parsed = serde_json::from_slice(&line).map_err(|e| io::Error::other(format!("Line {number}: {e}")))?;
        let value = Value::from_json(parsed).map_err(|e| io::Error::other(format!("Line {number}: {e:?}")))?;
        return Ok(Some(value));
    })
}

#[cfg(test)]
fn process_records<R: io::BufRead, W: Write>(reader: R, writer: W, stages: &mut [Stage<'_>], output: &str) -> io::Result<()> {
    process_input(reader, writer, stages, "ndjson", output)
}

// FnMut permite ao decoder manter seu estado entre chamadas sem exigir trait objects.
fn drive<E: FnMut(rodlang::eval::Value) -> io::Result<()>, F: FnMut() -> io::Result<Option<rodlang::eval::Value>>>(stages: &mut [Stage<'_>], mut emit: E, mut next: F) -> io::Result<()> {
    use rodlang::eval::{evaluate, Value};
    use std::collections::BTreeMap;
    let mut number = 0usize;
    loop {
        if stages.iter().any(|stage| matches!(stage, Stage::Take(0))) { break; }
        let Some(value) = next()? else { break; };
        number += 1;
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
                Stage::Reduce(acc) => {
                    acc.push(item).map_err(|e| io::Error::other(format!("Record {number}: {e}")))?;
                    None
                }
                Stage::Window { size, items } => {
                    // VecDeque permite remover da frente e inserir atrás em O(1) amortizado.
                    if items.len() == *size { items.pop_front(); }
                    items.push_back(item);
                    // O snapshot possui seus valores: não empresta o buffer mutável.
                    // A cópia custa O(k), mesmo que atualizar a janela custe O(1).
                    if items.len() == *size {
                        Some(Value::Object(BTreeMap::from([
                            ("items".to_owned(), Value::Array(items.iter().cloned().collect())),
                        ])))
                    } else {
                        None
                    }
                }
                Stage::Scan(acc) => {
                    acc.push(item).map_err(|e| io::Error::other(format!("Record {number}: {e}")))?;
                    Some(acc.result())
                }
            };
        }
        // O destino síncrono aplica backpressure: só lemos novamente após seu retorno.
        if let Some(item) = current { emit(item)?; }
    }
    if let Some(Stage::Reduce(acc)) = stages.last() {
        emit(acc.result())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stream_publishes_reactive_resource() {
        use rodlang::{ast::Program, eval::Value, reactive::Store, resource::{Resource, ResourceEvent}};
        use std::collections::BTreeMap;
        let source = "#state { samples = [] }\n#derive total = $samples |> sum()";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let mut store = Store::new(&Program::lower(&tree, source).unwrap()).unwrap();
        let resource = Resource::new("samples".to_owned(), 2).unwrap();
        let query = "#derive result = $input |> scan_sum()";
        let tree = RodParser::new().unwrap().parse(query).unwrap();
        let program = Program::lower(&tree, query).unwrap();
        let mut stages = Vec::new();
        plan(program.declarations[0].expression.as_ref().unwrap(), &mut stages).unwrap();
        let mut totals = Vec::new();
        process_events(io::Cursor::new(b"1\n2\n3\n"), &mut stages, "ndjson", |value| {
            resource.publish(&mut store, ResourceEvent { generation: resource.generation(), value }, BTreeMap::new())
                .map_err(|e| io::Error::other(format!("{e:?}")))?;
            totals.push(store.values()["total"].clone());
            Ok(())
        }).unwrap();
        assert_eq!(totals, vec![Value::Int(1), Value::Int(4), Value::Int(9)]);
    }

    #[test]
    fn streaming_codecs() {
        for (input, bytes, query, expected) in [
            ("csv", "name,amount\nA,10\nB,20\n", "map(int(.amount)) |> sum()", "30\n"),
            ("tsv", "name\tamount\nA\t10\n", "map(.name)", "A\n"),
            ("text", "INFO\r\nERROR\n", "filter(contains(.line, \"ERROR\")) |> map(.line)", "ERROR\n"),
        ] {
            let source = format!("#derive result = $input |> {query}");
            let tree = RodParser::new().unwrap().parse(&source).unwrap();
            let program = rodlang::ast::Program::lower(&tree, &source).unwrap();
            let mut stages = Vec::new();
            plan(program.declarations[0].expression.as_ref().unwrap(), &mut stages).unwrap();
            let mut out = Vec::new();
            process_input(io::Cursor::new(bytes.as_bytes()), &mut out, &mut stages, input, "raw").unwrap();
            assert_eq!(out, expected.as_bytes(), "{input}");
        }
    }

    #[test]
    fn sliding_window_emits_only_full_windows() {
        let source = "#derive result = $input |> window(2) |> map(avg(.items))";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = rodlang::ast::Program::lower(&tree, source).unwrap();
        let mut stages = Vec::new();
        plan(program.declarations[0].expression.as_ref().unwrap(), &mut stages).unwrap();
        let mut out = Vec::new();
        process_records(io::Cursor::new(b"1\n2\n3\n4\n"), &mut out, &mut stages, "json").unwrap();
        assert_eq!(out, b"1.5\n2.5\n3.5\n");
    }

    #[test]
    fn reductions_and_scans() {
        for (query, expected) in [("sum()", "6\n"), ("avg()", "2.0\n"), ("count()", "3\n"), ("scan_sum()", "1\n3\n6\n"), ("scan_count() |> take(2)", "1\n2\n"), ("take(0) |> avg()", "null\n")] {
            let source = format!("#derive result = $input |> {query}");
            let tree = RodParser::new().unwrap().parse(&source).unwrap();
            let program = rodlang::ast::Program::lower(&tree, &source).unwrap();
            let mut stages = Vec::new();
            plan(program.declarations[0].expression.as_ref().unwrap(), &mut stages).unwrap();
            validate_plan(&stages).unwrap();
            let mut out = Vec::new();
            process_records(io::Cursor::new(b"1\n2\n3\n"), &mut out, &mut stages, "json").unwrap();
            assert_eq!(out, expected.as_bytes(), "{query}");
        }
    }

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
