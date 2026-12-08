//! Adaptador compartilhado entre rod e rodtui lang query.
use rodlang::{check::syntax_diagnostics, diagnostic, parser::RodParser};
use std::io::{self, IsTerminal, Read, Write};

fn render_query_diagnostics(
    diagnostics: impl IntoIterator<Item = diagnostic::Diagnostic>,
    expression: &str,
    prefix: usize,
) -> io::Result<()> {
    use std::io::IsTerminal;
    let color = io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    for mut item in diagnostics {
        item.span.start = item.span.start.saturating_sub(prefix).min(expression.len());
        item.span.end = item.span.end.saturating_sub(prefix).min(expression.len());
        diagnostic::render(&item, "<query>", expression, io::stderr().lock(), color)?;
    }
    Ok(())
}

pub fn query(
    expression: &str,
    file: Option<&str>,
    input: &str,
    output: &str,
    compact: bool,
    stream: bool,
) -> io::Result<i32> {
    query_with_buffer(expression, file, input, output, compact, stream, false)
}

pub fn query_with_buffer(
    expression: &str,
    file: Option<&str>,
    input: &str,
    output: &str,
    compact: bool,
    stream: bool,
    buffered: bool,
) -> io::Result<i32> {
    use rodlang::{
        ast::Program,
        eval::{evaluate, Value},
    };
    use std::collections::BTreeMap;
    // O ponto isolado é identidade; os demais estágios recebem a entrada implicitamente.
    let expression = expression.trim();
    let source = if expression == "." {
        "#derive result = $input".to_owned()
    } else {
        format!("#derive result = {expression}")
    };
    let mut parser = RodParser::new().map_err(io::Error::other)?;
    let tree = parser
        .parse(&source)
        .ok_or_else(|| io::Error::other("Parsing failed"))?;
    let prefix = source.len().saturating_sub(expression.len());
    if tree.root_node().has_error() {
        render_query_diagnostics(syntax_diagnostics(&tree, &source), expression, prefix)?;
        return Ok(1);
    }
    let mut program =
        Program::lower(&tree, &source).ok_or_else(|| io::Error::other("Invalid expression"))?;
    if let Some(body) = program
        .declarations
        .first_mut()
        .and_then(|d| d.expression.as_mut())
    {
        bind_query_input(body, false);
    }
    let mut preflight = rodlang::semantic::analyze(&program);
    preflight.extend(rodlang::types::analyze(&program));
    let semantic = preflight
        .into_iter()
        .filter_map(|mut item| {
            if item.code == "E0202" && item.message == "Unknown reactive reference $input" {
                return None;
            }
            // A CLI de consulta expõe códigos de runtime, mesmo quando o erro foi
            // detectado cedo pelo analisador semântico.
            item.code = match item.code.as_str() {
                "E0204" | "E0304" | "E0306" => "E0401".into(),
                "E0301" => "E0402".into(),
                _ => item.code,
            };
            Some(item)
        })
        .collect::<Vec<_>>();
    if !semantic.is_empty() {
        render_query_diagnostics(semantic, expression, prefix)?;
        return Ok(2);
    }
    let [declaration] = program.declarations.as_slice() else {
        return Err(io::Error::other("Expected one pipeline expression"));
    };
    let body = declaration
        .expression
        .as_ref()
        .ok_or_else(|| io::Error::other("Expected expression"))?;
    if stream {
        return stream_query(body, file, input, output, buffered);
    }
    if input == "text" {
        return Err(io::Error::other("Text input requires --stream"));
    }
    let raw = match file {
        None | Some("-") => {
            let mut raw = String::new();
            io::stdin().read_to_string(&mut raw)?;
            raw
        }
        Some(path) => std::fs::read_to_string(path)?,
    };
    let value = rodlang::codec::call(&format!("{input}_parse"), &[Value::String(raw)])
        .map_err(io::Error::other)?;
    let values = BTreeMap::from([("input".to_owned(), value)]);
    let result = match evaluate(body, &values) {
        Ok(value) => value,
        Err(error) => {
            use rodlang::eval::EvalError;
            let (code, message) = match error {
                EvalError::InvalidCall(message) => ("E0401", message),
                EvalError::InvalidOperands => {
                    ("E0402", "Incompatible operand or argument types".into())
                }
                EvalError::DivisionByZero => ("E0403", "Cannot divide by zero".into()),
                EvalError::Overflow => ("E0404", "Numeric or allocation limit exceeded".into()),
                EvalError::UnknownReference(name) => {
                    ("E0405", format!("Unknown reference: {name}"))
                }
                EvalError::InvalidString => ("E0406", "Invalid string literal".into()),
                EvalError::UnresolvedDependencies => ("E0407", "Unresolved dependencies".into()),
            };
            let (message, suggestion) = match message.split_once(". Use ") {
                Some((message, hint)) => (message.to_owned(), Some(format!("Use {hint}"))),
                None => (message, None),
            };
            let item = diagnostic::Diagnostic {
                code: code.into(),
                severity: diagnostic::Severity::Error,
                message,
                span: body.span,
                suggestion,
            };
            render_query_diagnostics([item], expression, prefix)?;
            return Ok(2);
        }
    };
    // Serializa antes de escrever para evitar saída parcial em caso de erro.
    let color = io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    let rendered = match output {
        "json" => rodlang::inspect::json(&result, compact, color).map_err(io::Error::other)?,
        "raw" => match result {
            Value::String(s) => s,
            _ => serde_json::to_string(&result).map_err(io::Error::other)?,
        },
        "yaml" | "ndjson" => match rodlang::codec::call(&format!("{output}_stringify"), &[result])
            .map_err(io::Error::other)?
        {
            Value::String(s) => s,
            _ => return Err(io::Error::other("Expected encoded text")),
        },
        _ => return Err(io::Error::other("Unsupported output format")),
    };
    let mut out = io::stdout().lock();
    out.write_all(rendered.as_bytes())?;
    if !rendered.ends_with('\n') {
        writeln!(out)?;
    }
    Ok(0)
}

fn stream_query(
    body: &rodlang::expression::Expression,
    file: Option<&str>,
    input: &str,
    output: &str,
    buffered: bool,
) -> io::Result<i32> {
    use std::io::BufReader;
    if !matches!(input, "ndjson" | "csv" | "tsv" | "text")
        || !matches!(output, "json" | "ndjson" | "raw")
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Streaming requires NDJSON/CSV/TSV/text input, JSON/NDJSON/raw output",
        ));
    }
    let stdout = io::stdout();
    let mut out = stdout.lock();
    if buffered {
        match file {
            None | Some("-") => {
                rodlang::stream::write_buffered(body, io::stdin().lock(), &mut out, input, output)?
            }
            Some(path) => rodlang::stream::write_buffered(
                body,
                BufReader::new(std::fs::File::open(path)?),
                &mut out,
                input,
                output,
            )?,
        }
        return Ok(0);
    }
    match file {
        None | Some("-") => {
            rodlang::stream::write(body, io::stdin().lock(), &mut out, input, output)?
        }
        Some(path) => rodlang::stream::write(
            body,
            BufReader::new(std::fs::File::open(path)?),
            &mut out,
            input,
            output,
        )?,
    }
    Ok(0)
}

// Resolve omitted input using the central signature registry.
fn bind_query_input(expr: &mut rodlang::expression::Expression, record: bool) {
    use rodlang::expression::{Expression, ExpressionKind::*};
    let span = expr.span;
    match &mut expr.kind {
        Call { name, arguments } => {
            let signature = rodlang::builtin::signature(name);
            let arity = signature.map(|s| s.params.len()).or_else(|| {
                if matches!(name.as_str(), "jq" | "jq_all") {
                    Some(2)
                } else if rodlang::codec::NAMES.contains(&name.as_str()) {
                    Some(1)
                } else {
                    None
                }
            });
            if arity == Some(arguments.len() + 1) {
                arguments.insert(
                    0,
                    Expression {
                        span,
                        kind: if record {
                            RecordField(String::new())
                        } else {
                            Reference("input".into())
                        },
                    },
                );
            }
            let scoped = signature.is_some_and(|s| {
                matches!(
                    s.family,
                    rodlang::builtin::Family::Keyed | rodlang::builtin::Family::Pipeline
                )
            });
            for (i, arg) in arguments.iter_mut().enumerate() {
                bind_query_input(arg, record || (scoped && i == 1));
            }
        }
        Array(items) => {
            for item in items {
                bind_query_input(item, record);
            }
        }
        Object(items) => {
            for (_, item) in items {
                bind_query_input(item, record);
            }
        }
        Binary { left, right, .. } => {
            bind_query_input(left, record);
            bind_query_input(right, record);
        }
        Index { target, index } => {
            bind_query_input(target, record);
            bind_query_input(index, record);
        }
        Member { target, .. } => bind_query_input(target, record),
        RecordField(field) if !record => {
            expr.kind = if field.is_empty() {
                Reference("input".into())
            } else {
                Member {
                    target: Box::new(Expression {
                        span,
                        kind: Reference("input".into()),
                    }),
                    member: field.clone(),
                }
            };
        }
        _ => {}
    }
}

#[cfg(test)]
mod composition_tests {
    use super::*;
    #[test]
    fn composed_queries() {
        use rodlang::{
            ast::Program,
            eval::{evaluate, Value},
        };
        for (query, input, expected) in [
            ("sqrt(variance())", "[1,2,3,4,5]", "1.4142135623730951"),
            ("median() |> sqrt() |> round()", "[10,20,30,40]", "5"),
            ("map(. * 2) |> sum()", "[1,2,3]", "12"),
            ("{total: length(), sum: sum(), doubled: map(. * 2)}", "[1,2,3]", "{\"total\":3,\"sum\":6,\"doubled\":[2,4,6]}"),
            ("filter(test(\"^rod-\")) |> map(regex_replace(\"^rod-\", \"\")) |> map(int()) |> sum()", "[\"rod-42\",\"abc\",\"rod-99\"]", "141"),
        ] {
            let source = format!("#derive result = {query}");
            let tree = RodParser::new().unwrap().parse(&source).unwrap();
            assert!(!tree.root_node().has_error(), "{query}");
            let mut program = Program::lower(&tree, &source).unwrap();
            let body = program.declarations[0].expression.as_mut().unwrap();
            bind_query_input(body, false);
            let values = std::collections::BTreeMap::from([("input".to_owned(), Value::parse_json(input.as_bytes()).unwrap())]);
            assert_eq!(evaluate(body, &values).unwrap(), Value::parse_json(expected.as_bytes()).unwrap(), "{query}");
        }
    }
}
