//! Motor compartilhado de streaming, independente da CLI.
use std::io::{self, Read, Write};
/// Executa um pipeline tipado com destino síncrono e validação antes da leitura.
pub fn run<R: io::BufRead, E: FnMut(crate::eval::Value) -> io::Result<()>>(
    body: &crate::expression::Expression,
    reader: R,
    input: &str,
    emit: E,
) -> io::Result<()> {
    if !matches!(input, "ndjson" | "csv" | "tsv" | "text") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Unsupported streaming input",
        ));
    }
    let mut stages = Vec::new();
    plan(body, &mut stages)?;
    validate_plan(&stages)?;
    process_events(reader, &mut stages, input, emit)
}

/// Adaptador textual compartilhado pelos executáveis.
pub fn write<R: io::BufRead, W: Write>(
    body: &crate::expression::Expression,
    reader: R,
    writer: W,
    input: &str,
    output: &str,
) -> io::Result<()> {
    write_with_policy(body, reader, writer, input, output, true)
}

/// Saída em lote com buffer limitado; mantém o modo imediato como padrão.
pub fn write_buffered<R: io::BufRead, W: Write>(
    body: &crate::expression::Expression,
    reader: R,
    writer: W,
    input: &str,
    output: &str,
) -> io::Result<()> {
    write_with_policy(
        body,
        reader,
        io::BufWriter::with_capacity(64 * 1024, writer),
        input,
        output,
        false,
    )
}

fn write_with_policy<R: io::BufRead, W: Write>(
    body: &crate::expression::Expression,
    reader: R,
    writer: W,
    input: &str,
    output: &str,
    immediate: bool,
) -> io::Result<()> {
    if !matches!(input, "ndjson" | "csv" | "tsv" | "text")
        || !matches!(output, "json" | "ndjson" | "raw")
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Unsupported streaming format",
        ));
    }
    let mut stages = Vec::new();
    plan(body, &mut stages)?;
    validate_plan(&stages)?;
    // Especializa somente a forma exata cuja semântica é conhecida.
    if input == "text" && output == "raw" {
        if let Some(mut operations) = compile_text_plan(&stages) {
            return write_text_plan(reader, writer, &mut operations, immediate);
        }
    }
    process_input_policy(reader, writer, &mut stages, input, output, immediate)
}

// Plano compilado para operações que preservam a linha original.
enum TextOp {
    Contains(String),
    Skip(usize),
    Take(usize),
}

fn compile_text_plan(stages: &[Stage<'_>]) -> Option<Vec<TextOp>> {
    use crate::expression::ExpressionKind;
    let mut ops = Vec::new();
    let mut projected = false;
    for stage in stages {
        match stage {
            Stage::Filter(predicate) if !projected => {
                let ExpressionKind::Call { name, arguments } = &predicate.kind else {
                    return None;
                };
                let [field, literal] = arguments.as_slice() else {
                    return None;
                };
                if name != "contains"
                    || !matches!(&field.kind, ExpressionKind::RecordField(field) if field == "line")
                {
                    return None;
                }
                let ExpressionKind::StringLiteral(raw) = &literal.kind else {
                    return None;
                };
                ops.push(TextOp::Contains(serde_json::from_str(raw).ok()?));
            }
            Stage::ProjectField("line") if !projected => projected = true,
            Stage::Skip(n) => ops.push(TextOp::Skip(*n)),
            Stage::Take(n) => ops.push(TextOp::Take(*n)),
            _ => return None,
        }
    }
    // Sem projeção, raw serializa o objeto inteiro, não apenas a linha.
    projected.then_some(ops)
}

fn write_text_plan<R: io::BufRead, W: Write>(
    mut reader: R,
    mut writer: W,
    ops: &mut [TextOp],
    immediate: bool,
) -> io::Result<()> {
    let mut line = Vec::new();
    let mut number = 0usize;
    let result = (|| -> io::Result<()> {
        loop {
            // Replica a parada antecipada do motor genérico, inclusive take(0).
            if ops.iter().any(|op| matches!(op, TextOp::Take(0))) {
                break;
            }
            if !read_bounded_line(&mut reader, &mut line, &mut number)? {
                break;
            }
            strip_text_terminator(&mut line);
            let text = std::str::from_utf8(&line).map_err(io::Error::other)?;
            let mut keep = true;
            for op in ops.iter_mut() {
                match op {
                    TextOp::Contains(needle) if !text.contains(needle.as_str()) => {
                        keep = false;
                        break;
                    }
                    TextOp::Skip(n) if *n > 0 => {
                        *n -= 1;
                        keep = false;
                        break;
                    }
                    TextOp::Take(n) => *n -= 1,
                    _ => {}
                }
            }
            if keep {
                writer.write_all(&line)?;
                writer.write_all(b"\n")?;
                if immediate {
                    writer.flush()?;
                }
            }
        }
        Ok(())
    })();
    let flushed = writer.flush();
    result.and(flushed)
}

fn read_bounded_line<R: io::BufRead>(
    reader: &mut R,
    line: &mut Vec<u8>,
    number: &mut usize,
) -> io::Result<bool> {
    const MAX_RECORD: usize = 8 * 1024 * 1024;
    line.clear();
    let read = io::BufRead::read_until(
        &mut reader.by_ref().take((MAX_RECORD + 1) as u64),
        b'\n',
        line,
    )?;
    if read == 0 {
        return Ok(false);
    }
    *number += 1;
    if line.len() > MAX_RECORD {
        return Err(io::Error::other(format!(
            "Line {number}: exceeds 8 MiB limit"
        )));
    }
    Ok(true)
}

fn strip_text_terminator(line: &mut Vec<u8>) {
    if line.last() == Some(&b'\n') {
        line.pop();
        if line.last() == Some(&b'\r') {
            line.pop();
        }
    }
}

// Cada estágio possui seu próprio estado; o plano empresta a AST.
enum Stage<'a> {
    Filter(&'a crate::expression::Expression),
    CompareField {
        field: &'a str,
        operator: crate::expression::BinaryOperator,
        literal: crate::eval::Value,
    },
    Map(&'a crate::expression::Expression),
    ProjectField(&'a str),
    Take(usize),
    Skip(usize),
    Reduce(Accumulator),
    Scan(Accumulator),
    Window {
        size: usize,
        items: std::collections::VecDeque<crate::eval::Value>,
    },
}

// O acumulador possui somente um total e um contador, nunca os registros.
struct Accumulator {
    kind: &'static str,
    count: i64,
    total: crate::eval::Value,
}

impl Accumulator {
    fn new(kind: &'static str) -> Self {
        Self {
            kind,
            count: 0,
            total: crate::eval::Value::Int(0),
        }
    }

    fn push(&mut self, item: crate::eval::Value) -> io::Result<()> {
        use crate::eval::Value;
        self.count = self
            .count
            .checked_add(1)
            .ok_or_else(|| io::Error::other("Count overflow"))?;
        if self.kind != "count" {
            if !matches!(item, Value::Int(_) | Value::Float(_)) {
                return Err(io::Error::other("Expected numeric record"));
            }
            // Reutiliza a aritmética validada da biblioteca, com overflow e promoção.
            if !item.is_finite() {
                return Err(io::Error::other("InvalidOperands"));
            }
            // O total é escalar; transfere ownership sem vetores intermediários.
            let total = std::mem::replace(&mut self.total, Value::Int(0));
            self.total =
                crate::eval::arithmetic(crate::expression::BinaryOperator::Add, total, item)
                    .map_err(|e| io::Error::other(format!("{e:?}")))?;
        }
        Ok(())
    }

    fn result(&self) -> crate::eval::Value {
        use crate::eval::Value;
        match self.kind {
            "count" => Value::Int(self.count),
            "avg" if self.count == 0 => Value::Null,
            "avg" => {
                let total = match &self.total {
                    Value::Int(n) => *n as f64,
                    Value::Float(n) => *n,
                    _ => unreachable!("numeric accumulator"),
                };
                Value::Float(total / self.count as f64)
            }
            _ => self.total.clone(),
        }
    }
}

fn plan<'a>(
    expr: &'a crate::expression::Expression,
    stages: &mut Vec<Stage<'a>>,
) -> io::Result<()> {
    use crate::{
        eval::{evaluate, Value},
        expression::ExpressionKind,
    };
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
                    _ => {
                        return Err(io::Error::other(format!(
                            "Unsupported streaming stage {name}"
                        )))
                    }
                };
                plan(input, stages)?;
                stages.push(if scan {
                    Stage::Scan(Accumulator::new(kind))
                } else {
                    Stage::Reduce(Accumulator::new(kind))
                });
                return Ok(());
            }
            let [input, arg] = arguments.as_slice() else {
                return Err(io::Error::other(
                    "Expected streaming stage with one argument",
                ));
            };
            plan(input, stages)?;
            let stage = match name.as_str() {
                "filter" => compile_comparison(arg).unwrap_or(Stage::Filter(arg)),
                "map" => match &arg.kind {
                    ExpressionKind::RecordField(field) => Stage::ProjectField(field),
                    _ => Stage::Map(arg),
                },
                "take" | "skip" | "window" => {
                    // Avalia o limite uma vez, antes de consumir qualquer registro.
                    let Value::Int(n) = evaluate(arg, &BTreeMap::new())
                        .map_err(|e| io::Error::other(format!("{e:?}")))?
                    else {
                        return Err(io::Error::other("Expected integer limit"));
                    };
                    let n = usize::try_from(n)
                        .map_err(|_| io::Error::other("Expected nonnegative limit"))?;
                    match name.as_str() {
                        "take" => Stage::Take(n),
                        "skip" => Stage::Skip(n),
                        // Limita a quantidade de registros retidos; não reserva tudo antecipadamente.
                        "window" if (1..=10_000).contains(&n) => Stage::Window {
                            size: n,
                            items: std::collections::VecDeque::new(),
                        },
                        _ => {
                            return Err(io::Error::other("Window size must be between 1 and 10000"))
                        }
                    }
                }
                _ => {
                    return Err(io::Error::other(format!(
                        "Unsupported streaming stage {name}"
                    )))
                }
            };
            stages.push(stage);
            Ok(())
        }
        _ => Err(io::Error::other("Expected streaming pipeline")),
    }
}

// Compila apenas comparações campo/literal numérico; outras expressões mantêm a AST.
fn compile_comparison(expr: &crate::expression::Expression) -> Option<Stage<'_>> {
    use crate::{
        eval::Value,
        expression::{BinaryOperator::*, ExpressionKind},
    };
    let ExpressionKind::Binary {
        operator,
        left,
        right,
    } = &expr.kind
    else {
        return None;
    };
    if !matches!(
        operator,
        Equal | NotEqual | Less | LessEqual | Greater | GreaterEqual
    ) {
        return None;
    }
    let ExpressionKind::RecordField(field) = &left.kind else {
        return None;
    };
    let literal = match &right.kind {
        ExpressionKind::Integer(n) => Value::Int(*n),
        ExpressionKind::Float(n) => Value::Float(*n),
        _ => return None,
    };
    Some(Stage::CompareField {
        field,
        operator: *operator,
        literal,
    })
}

// Reduções finais são terminais nesta versão; scans podem ser encadeados.
fn validate_plan(stages: &[Stage<'_>]) -> io::Result<()> {
    if stages
        .iter()
        .take(stages.len().saturating_sub(1))
        .any(|stage| matches!(stage, Stage::Reduce(_)))
    {
        return Err(io::Error::other(
            "Final reduction must be the last streaming stage",
        ));
    }
    Ok(())
}

// O decoder fornece um registro por chamada; o motor não conhece o formato.
#[cfg(test)]
fn process_input<R: io::BufRead, W: Write>(
    reader: R,
    writer: W,
    stages: &mut [Stage<'_>],
    input: &str,
    output: &str,
) -> io::Result<()> {
    process_input_policy(reader, writer, stages, input, output, true)
}

fn process_input_policy<R: io::BufRead, W: Write>(
    reader: R,
    mut writer: W,
    stages: &mut [Stage<'_>],
    input: &str,
    output: &str,
    immediate: bool,
) -> io::Result<()> {
    let result = process_events(reader, stages, input, |item| {
        match (&item, output) {
            (crate::eval::Value::String(s), "raw") => writer.write_all(s.as_bytes())?,
            _ => {
                // Stream JSON directly into the destination. This preserves serde_json
                // formatting while avoiding one temporary Vec allocation per emission.
                serde_json::to_writer(&mut writer, &item).map_err(io::Error::other)?;
            }
        }
        writeln!(writer)?;
        if immediate {
            writer.flush()?;
        }
        Ok(())
    });
    // Entrega também o prefixo válido quando um registro posterior falha.
    let flushed = writer.flush();
    result.and(flushed)
}

// O destino recebe ownership do valor, sem serialização intermediária.
fn process_events<R: io::BufRead, E: FnMut(crate::eval::Value) -> io::Result<()>>(
    reader: R,
    stages: &mut [Stage<'_>],
    input: &str,
    emit: E,
) -> io::Result<()> {
    use crate::eval::Value;
    use std::collections::{BTreeMap, BTreeSet};
    if matches!(input, "csv" | "tsv") {
        // csv mantém o estado de aspas e aceita campos com quebras de linha.
        let mut csv = csv::ReaderBuilder::new()
            .delimiter(if input == "tsv" { b'\t' } else { b',' })
            .from_reader(reader);
        let mut headers = None;
        let mut record = csv::StringRecord::new();
        return drive(stages, emit, || {
            // Inicialização preguiçosa: take(0) não lê nem o cabeçalho.
            if headers.is_none() {
                let names = csv.headers().map_err(io::Error::other)?.clone();
                let unique: BTreeSet<_> = names.iter().collect();
                if unique.len() != names.len() {
                    return Err(io::Error::other("Duplicate CSV header"));
                }
                headers = Some(names);
            }
            if !csv.read_record(&mut record).map_err(io::Error::other)? {
                return Ok(None);
            }
            let names = headers.as_ref().expect("initialized headers");
            let object = names
                .iter()
                .zip(record.iter())
                .map(|(k, v)| (k.to_owned(), Value::String(v.to_owned())))
                .collect::<BTreeMap<_, _>>();
            Ok(Some(Value::Object(object)))
        });
    }
    let mut reader = reader;
    let mut line = Vec::new();
    let mut number = 0usize;
    drive(stages, emit, || loop {
        if !read_bounded_line(&mut reader, &mut line, &mut number)? {
            return Ok(None);
        }
        if input == "text" {
            strip_text_terminator(&mut line);
            let value = std::str::from_utf8(&line).map_err(io::Error::other)?;
            return Ok(Some(Value::Object(BTreeMap::from([(
                "line".to_owned(),
                Value::String(value.to_owned()),
            )]))));
        }
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        // O caminho antigo preserva diagnósticos e a semântica de chaves duplicadas
        // quando um valor inválido anterior é sobrescrito por outro válido.
        let value = match Value::parse_json(&line) {
            Ok(value) => value,
            Err(_) => {
                let parsed = serde_json::from_slice(&line)
                    .map_err(|e| io::Error::other(format!("Line {number}: {e}")))?;
                Value::from_json(parsed)
                    .map_err(|e| io::Error::other(format!("Line {number}: {e:?}")))?
            }
        };
        return Ok(Some(value));
    })
}

#[cfg(test)]
fn process_records<R: io::BufRead, W: Write>(
    reader: R,
    writer: W,
    stages: &mut [Stage<'_>],
    output: &str,
) -> io::Result<()> {
    process_input(reader, writer, stages, "ndjson", output)
}

// FnMut permite ao decoder manter seu estado entre chamadas sem exigir trait objects.
fn drive<
    E: FnMut(crate::eval::Value) -> io::Result<()>,
    F: FnMut() -> io::Result<Option<crate::eval::Value>>,
>(
    stages: &mut [Stage<'_>],
    mut emit: E,
    mut next: F,
) -> io::Result<()> {
    use crate::eval::{evaluate_record, Value};
    use std::collections::BTreeMap;
    let mut number = 0usize;
    loop {
        if stages.iter().any(|stage| matches!(stage, Stage::Take(0))) {
            break;
        }
        let Some(value) = next()? else {
            break;
        };
        number += 1;
        let mut current = Some(value);
        for stage in stages.iter_mut() {
            let Some(item) = current.take() else {
                break;
            };
            current = match stage {
                Stage::Filter(expr) => {
                    // Empresta o registro; não aloca um mapa de escopo por linha.
                    match evaluate_record(expr, &item)
                        .map_err(|e| io::Error::other(format!("Record {number}: {e:?}")))?
                    {
                        Value::Bool(true) => Some(item),
                        Value::Bool(false) => None,
                        _ => {
                            return Err(io::Error::other(format!(
                                "Record {number}: expected boolean predicate"
                            )))
                        }
                    }
                }
                Stage::CompareField {
                    field,
                    operator,
                    literal,
                } => {
                    // Consulta o campo por empréstimo e reutiliza a comparação oficial.
                    let result = match &item {
                        Value::Object(record) => record
                            .get(*field)
                            .ok_or(crate::eval::EvalError::InvalidOperands)
                            .and_then(|value| crate::eval::compare(*operator, value, literal)),
                        _ => Err(crate::eval::EvalError::InvalidCall(
                            "Field shorthand requires a record context".into(),
                        )),
                    }
                    .map_err(|e| io::Error::other(format!("Record {number}: {e:?}")))?;
                    if result == Value::Bool(true) {
                        Some(item)
                    } else {
                        None
                    }
                }
                Stage::ProjectField(field) => {
                    // O estágio consome o objeto: remove o campo sem clonar seu conteúdo.
                    let result = match item {
                        Value::Object(mut record) => record
                            .remove(*field)
                            .ok_or(crate::eval::EvalError::InvalidOperands),
                        _ => Err(crate::eval::EvalError::InvalidCall(
                            "Field shorthand requires a record context".into(),
                        )),
                    }
                    .map_err(|e| io::Error::other(format!("Record {number}: {e:?}")))?;
                    Some(result)
                }
                Stage::Map(expr) => Some(
                    evaluate_record(expr, &item)
                        .map_err(|e| io::Error::other(format!("Record {number}: {e:?}")))?,
                ),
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
                    acc.push(item)
                        .map_err(|e| io::Error::other(format!("Record {number}: {e}")))?;
                    None
                }
                Stage::Window { size, items } => {
                    // VecDeque permite remover da frente e inserir atrás em O(1) amortizado.
                    if items.len() == *size {
                        items.pop_front();
                    }
                    items.push_back(item);
                    // O snapshot possui seus valores: não empresta o buffer mutável.
                    // A cópia custa O(k), mesmo que atualizar a janela custe O(1).
                    if items.len() == *size {
                        Some(Value::Object(BTreeMap::from([(
                            "items".to_owned(),
                            Value::Array(items.iter().cloned().collect()),
                        )])))
                    } else {
                        None
                    }
                }
                Stage::Scan(acc) => {
                    acc.push(item)
                        .map_err(|e| io::Error::other(format!("Record {number}: {e}")))?;
                    Some(acc.result())
                }
            };
        }
        // O destino síncrono aplica backpressure: só lemos novamente após seu retorno.
        if let Some(item) = current {
            emit(item)?;
        }
    }
    if let Some(Stage::Reduce(acc)) = stages.last() {
        emit(acc.result())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::RodParser;
    #[test]
    fn stream_publishes_reactive_resource() {
        use crate::{
            ast::Program,
            eval::Value,
            reactive::Store,
            resource::{Resource, ResourceEvent},
        };
        use std::collections::BTreeMap;
        let source = "#state { samples = [] }\n#derive total = $samples |> sum()";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let mut store = Store::new(&Program::lower(&tree, source).unwrap()).unwrap();
        let resource = Resource::new("samples".to_owned(), 2).unwrap();
        let query = "#derive result = $input |> scan_sum()";
        let tree = RodParser::new().unwrap().parse(query).unwrap();
        let program = Program::lower(&tree, query).unwrap();
        let mut stages = Vec::new();
        plan(
            program.declarations[0].expression.as_ref().unwrap(),
            &mut stages,
        )
        .unwrap();
        let mut totals = Vec::new();
        process_events(
            io::Cursor::new(b"1\n2\n3\n"),
            &mut stages,
            "ndjson",
            |value| {
                resource
                    .publish(
                        &mut store,
                        ResourceEvent {
                            generation: resource.generation(),
                            value,
                        },
                        BTreeMap::new(),
                    )
                    .map_err(|e| io::Error::other(format!("{e:?}")))?;
                totals.push(store.values()["total"].clone());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(totals, vec![Value::Int(1), Value::Int(4), Value::Int(9)]);
    }

    #[test]
    fn buffered_output_preserves_bytes_and_valid_prefix() {
        let source = "#derive result = $input |> map(.name)";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = crate::ast::Program::lower(&tree, source).unwrap();
        let body = program.declarations[0].expression.as_ref().unwrap();
        let input = b"{\"name\":\"A\"}\n{\"name\":\"B\"}\n";
        let mut immediate = Vec::new();
        let mut buffered = Vec::new();
        write(
            body,
            io::Cursor::new(input),
            &mut immediate,
            "ndjson",
            "raw",
        )
        .unwrap();
        write_buffered(body, io::Cursor::new(input), &mut buffered, "ndjson", "raw").unwrap();
        assert_eq!(immediate, buffered);
        buffered.clear();
        assert!(write_buffered(
            body,
            io::Cursor::new(b"{\"name\":\"A\"}\ninvalid\n"),
            &mut buffered,
            "ndjson",
            "raw"
        )
        .is_err());
        assert_eq!(buffered, b"A\n");
    }

    #[test]
    fn raw_scalar_output_matches_serde_json_without_staging_buffer() {
        let source = "#derive result = $input |> map(.value)";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = crate::ast::Program::lower(&tree, source).unwrap();
        let body = program.declarations[0].expression.as_ref().unwrap();
        let input = b"{\"value\":42}\n{\"value\":true}\n{\"value\":null}\n{\"value\":1.25}\n";
        let mut output = Vec::new();

        write_buffered(body, io::Cursor::new(input), &mut output, "ndjson", "raw").unwrap();

        assert_eq!(output, b"42\ntrue\nnull\n1.25\n");
    }

    #[test]
    fn text_specialization_matches_generic_pipeline() {
        for literal in ["\"\"", "\"keep\"", "\"é\"", "\"\\t\""] {
            let source = format!(
                "#derive result = $input |> filter(contains(.line, {literal})) |> map(.line)"
            );
            let tree = RodParser::new().unwrap().parse(&source).unwrap();
            let program = crate::ast::Program::lower(&tree, &source).unwrap();
            let body = program.declarations[0].expression.as_ref().unwrap();
            let mut stages = Vec::new();
            plan(body, &mut stages).unwrap();
            assert!(compile_text_plan(&stages).is_some());
            let input = "keep\r\n\né\n\tkeep\nlast\r".as_bytes();
            let mut expected = Vec::new();
            process_input(
                io::Cursor::new(input),
                &mut expected,
                &mut stages,
                "text",
                "raw",
            )
            .unwrap();
            let mut actual = Vec::new();
            write_buffered(body, io::Cursor::new(input), &mut actual, "text", "raw").unwrap();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn fused_text_plan_preserves_stage_order() {
        for query in [
            "map(.line)",
            "filter(contains(.line, \"a\")) |> filter(contains(.line, \"b\")) |> map(.line)",
            "skip(1) |> filter(contains(.line, \"a\")) |> map(.line) |> take(2)",
            "take(2) |> filter(contains(.line, \"b\")) |> map(.line)",
            "map(.line) |> take(0)",
        ] {
            let source = format!("#derive result = $input |> {query}");
            let tree = RodParser::new().unwrap().parse(&source).unwrap();
            let program = crate::ast::Program::lower(&tree, &source).unwrap();
            let body = program.declarations[0].expression.as_ref().unwrap();
            let mut stages = Vec::new();
            plan(body, &mut stages).unwrap();
            assert!(compile_text_plan(&stages).is_some());
            let input = b"a\nb\nab\nabc\n";
            let mut expected = Vec::new();
            process_input(
                io::Cursor::new(input),
                &mut expected,
                &mut stages,
                "text",
                "raw",
            )
            .unwrap();
            let mut actual = Vec::new();
            write(body, io::Cursor::new(input), &mut actual, "text", "raw").unwrap();
            assert_eq!(actual, expected, "{query}");
        }
    }

    #[test]
    fn compiled_comparisons_match_generic_errors_and_values() {
        for predicate in [".n >= 50", ".n == 50", ".n != 50", ".n < 50.0"] {
            let source = format!("#derive result = $input |> filter({predicate})");
            let tree = RodParser::new().unwrap().parse(&source).unwrap();
            let program = crate::ast::Program::lower(&tree, &source).unwrap();
            let body = program.declarations[0].expression.as_ref().unwrap();
            let crate::expression::ExpressionKind::Call { arguments, .. } = &body.kind else {
                panic!("expected call");
            };
            for input in [
                b"{\"n\":50}\n".as_slice(),
                b"{\"n\":49}\n",
                b"{\"n\":50.0}\n",
                b"{}\n",
                b"null\n",
            ] {
                let mut generic = vec![Stage::Filter(&arguments[1])];
                let mut compiled = Vec::new();
                plan(body, &mut compiled).unwrap();
                assert!(matches!(compiled.as_slice(), [Stage::CompareField { .. }]));
                let mut expected = Vec::new();
                let mut actual = Vec::new();
                let a = process_records(io::Cursor::new(input), &mut expected, &mut generic, "raw");
                let b = process_records(io::Cursor::new(input), &mut actual, &mut compiled, "raw");
                assert_eq!(
                    a.err().map(|e| e.to_string()),
                    b.err().map(|e| e.to_string())
                );
                assert_eq!(expected, actual);
            }
        }
    }

    #[test]
    fn owned_projection_matches_interpreter() {
        let source = "#derive result = $input |> map(.payload)";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = crate::ast::Program::lower(&tree, source).unwrap();
        let body = program.declarations[0].expression.as_ref().unwrap();
        let crate::expression::ExpressionKind::Call { arguments, .. } = &body.kind else {
            panic!("expected call");
        };
        for input in [
            r#"{"payload":{"nested":[1,"é",null]}}"#,
            r#"{"payload":null}"#,
            "{}",
            "42",
        ] {
            let mut generic = vec![Stage::Map(&arguments[1])];
            let mut compiled = Vec::new();
            plan(body, &mut compiled).unwrap();
            assert!(matches!(
                compiled.as_slice(),
                [Stage::ProjectField("payload")]
            ));
            let mut expected = Vec::new();
            let mut actual = Vec::new();
            let a = process_records(
                io::Cursor::new(input.as_bytes()),
                &mut expected,
                &mut generic,
                "raw",
            );
            let b = process_records(
                io::Cursor::new(input.as_bytes()),
                &mut actual,
                &mut compiled,
                "raw",
            );
            assert_eq!(
                a.err().map(|e| e.to_string()),
                b.err().map(|e| e.to_string())
            );
            assert_eq!(expected, actual);
        }
    }

    #[test]
    fn accumulator_matches_materialized_reductions() {
        use crate::eval::Value;
        for kind in ["sum", "avg", "count"] {
            for items in [
                vec![],
                vec![Value::Int(2), Value::Int(3)],
                vec![Value::Int(2), Value::Float(0.5)],
            ] {
                let expected =
                    crate::collection::call(kind, vec![Value::Array(items.clone())]).unwrap();
                let mut acc = Accumulator::new(kind);
                for item in items {
                    acc.push(item).unwrap();
                }
                assert_eq!(acc.result(), expected);
            }
        }
        let mut acc = Accumulator::new("sum");
        acc.push(Value::Int(i64::MAX)).unwrap();
        assert!(acc.push(Value::Int(1)).is_err());
    }

    #[test]
    fn streaming_codecs() {
        for (input, bytes, query, expected) in [
            (
                "csv",
                "name,amount\nA,10\nB,20\n",
                "map(int(.amount)) |> sum()",
                "30\n",
            ),
            ("tsv", "name\tamount\nA\t10\n", "map(.name)", "A\n"),
            (
                "text",
                "INFO\r\nERROR\n",
                "filter(contains(.line, \"ERROR\")) |> map(.line)",
                "ERROR\n",
            ),
        ] {
            let source = format!("#derive result = $input |> {query}");
            let tree = RodParser::new().unwrap().parse(&source).unwrap();
            let program = crate::ast::Program::lower(&tree, &source).unwrap();
            let mut stages = Vec::new();
            plan(
                program.declarations[0].expression.as_ref().unwrap(),
                &mut stages,
            )
            .unwrap();
            let mut out = Vec::new();
            process_input(
                io::Cursor::new(bytes.as_bytes()),
                &mut out,
                &mut stages,
                input,
                "raw",
            )
            .unwrap();
            assert_eq!(out, expected.as_bytes(), "{input}");
        }
    }

    #[test]
    fn sliding_window_emits_only_full_windows() {
        let source = "#derive result = $input |> window(2) |> map(avg(.items))";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = crate::ast::Program::lower(&tree, source).unwrap();
        let mut stages = Vec::new();
        plan(
            program.declarations[0].expression.as_ref().unwrap(),
            &mut stages,
        )
        .unwrap();
        let mut out = Vec::new();
        process_records(
            io::Cursor::new(b"1\n2\n3\n4\n"),
            &mut out,
            &mut stages,
            "json",
        )
        .unwrap();
        assert_eq!(out, b"1.5\n2.5\n3.5\n");
    }

    #[test]
    fn reductions_and_scans() {
        for (query, expected) in [
            ("sum()", "6\n"),
            ("avg()", "2.0\n"),
            ("count()", "3\n"),
            ("scan_sum()", "1\n3\n6\n"),
            ("scan_count() |> take(2)", "1\n2\n"),
            ("take(0) |> avg()", "null\n"),
        ] {
            let source = format!("#derive result = $input |> {query}");
            let tree = RodParser::new().unwrap().parse(&source).unwrap();
            let program = crate::ast::Program::lower(&tree, &source).unwrap();
            let mut stages = Vec::new();
            plan(
                program.declarations[0].expression.as_ref().unwrap(),
                &mut stages,
            )
            .unwrap();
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
        let program = crate::ast::Program::lower(&tree, source).unwrap();
        let mut stages = Vec::new();
        plan(
            program.declarations[0].expression.as_ref().unwrap(),
            &mut stages,
        )
        .unwrap();
        let mut out = Vec::new();
        process_records(
            io::Cursor::new(b"1\n2\ninvalid\n"),
            &mut out,
            &mut stages,
            "json",
        )
        .unwrap();
        assert_eq!(out, b"2\n");
    }

    #[test]
    fn stream_filters_and_maps_records() {
        let source = "#derive result = $input |> filter(.active) |> map(.name)";
        let tree = RodParser::new().unwrap().parse(source).unwrap();
        let program = crate::ast::Program::lower(&tree, source).unwrap();
        let body = program.declarations[0].expression.as_ref().unwrap();
        let mut stages = Vec::new();
        plan(body, &mut stages).unwrap();
        let mut out = Vec::new();
        process_records(
            io::Cursor::new(
                b"{\"active\":true,\"name\":\"A\"}\n{\"active\":false,\"name\":\"B\"}\n",
            ),
            &mut out,
            &mut stages,
            "raw",
        )
        .unwrap();
        assert_eq!(out, b"A\n");
    }
}
