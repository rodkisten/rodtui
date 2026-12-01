//! Adaptador CLI: mantém Clap e I/O fora da biblioteca RodLang.
#[path = "lang_repl.rs"]
mod repl;
#[path = "lang_call.rs"]
mod call;
use clap::{Args, Subcommand};
use rodlang::{check::syntax_diagnostics, diagnostic, parser::RodParser};
use std::io::{self, IsTerminal, Read, Write};

#[derive(Debug, Args)]
pub struct LangArgs {
    #[command(subcommand)]
    command: LangCommand,
}

#[derive(Debug, Subcommand)]
enum LangCommand {
    /// Process structured stdin or a file using a native pipeline.
    Query {
        expression: String,
        file: Option<String>,
        #[arg(short = 'i', long, default_value = "json", value_parser = ["json", "yaml", "csv", "tsv", "ndjson"])]
        input: String,
        #[arg(short = 'o', long, default_value = "json", value_parser = ["json", "yaml", "ndjson", "raw"])]
        output: String,
        #[arg(short, long)]
        compact: bool,
    },
    /// Invoke an exported function with signature-derived flags.
    #[command(disable_help_flag = true)]
    Call { target: String, #[arg(trailing_var_arg = true, allow_hyphen_values = true)] arguments: Vec<String> },
    /// Open an interactive reactive session.
    Repl { file: Option<String> },
    /// Check syntax and semantics without executing the program.
    Check {
        /// Source file, or - to read stdin.
        file: String,
        /// Emit structured diagnostics on stdout.
        #[arg(long)]
        json: bool,
        /// Disable ANSI colors.
        #[arg(long)]
        no_color: bool,
    },
    /// Evaluate global state and derived expressions as JSON.
    Eval {
        file: String,
        /// Return only the named global value.
        #[arg(long)]
        symbol: Option<String>,
        #[arg(long)]
        no_color: bool,
    },
    /// Inspect the concrete syntax tree (CST).
    Ast { file: String },
    /// Highlight RodLang source using the Circus palette.
    Highlight {
        file: String,
        #[arg(long, conflicts_with = "no_color")]
        color: bool,
        #[arg(long)]
        no_color: bool,
    },
}

fn read_source(file: &str) -> io::Result<String> {
    // String possui os bytes UTF-8; o parser recebe apenas uma referência.
    if file == "-" {
        let mut source = String::new();
        io::stdin().read_to_string(&mut source)?;
        Ok(source)
    } else {
        std::fs::read_to_string(file)
    }
}

pub fn run(args: &LangArgs) -> io::Result<i32> {
    if let LangCommand::Query { expression, file, input, output, compact } = &args.command {
        return query(expression, file.as_deref(), input, output, *compact);
    }
    if let LangCommand::Repl { file } = &args.command {
        return repl::run(file.as_deref());
    }
    if let LangCommand::Call { target, arguments } = &args.command { return call::run(target, arguments); }
    // O match empresta os campos do enum, sem transferir ownership.
    let file = match &args.command {
        LangCommand::Eval { file, .. } | LangCommand::Check { file, .. } | LangCommand::Ast { file } | LangCommand::Highlight { file, .. } => file,
        LangCommand::Query { .. } | LangCommand::Call { .. } | LangCommand::Repl { .. } => unreachable!("handled above"),
    };
    let source = read_source(file)?;
    // Highlighting tem seu próprio parser interno; não analisamos duas vezes.
    if let LangCommand::Highlight { color, no_color, .. } = &args.command {
        let stdout = io::stdout();
        let enabled = *color || (!no_color && stdout.is_terminal() && std::env::var_os("NO_COLOR").is_none());
        let rendered = rodlang::highlight::highlight(&source, enabled)?;
        stdout.lock().write_all(rendered.as_bytes())?;
        return Ok(0);
    }
    let mut parser = RodParser::new().map_err(io::Error::other)?;
    let tree = parser.parse(&source).ok_or_else(|| io::Error::other("Parsing failed"))?;
    let mut diagnostics = syntax_diagnostics(&tree, &source);
    // Só analisamos semântica quando a sintaxe está íntegra.
    if matches!(&args.command, LangCommand::Check { .. } | LangCommand::Eval { .. }) && !tree.root_node().has_error() {
        let program = rodlang::ast::Program::lower(&tree, &source)
            .ok_or_else(|| io::Error::other("Could not lower syntax tree"))?;
        diagnostics.extend(rodlang::semantic::analyze(&program));
        diagnostics.extend(rodlang::dependency::cycles(&program));
        diagnostics.extend(rodlang::types::analyze(&program));
        diagnostics.sort_by_key(|d| (d.span.start, d.span.end));
    }
    let status = i32::from(tree.root_node().has_error() || diagnostics.iter().any(|d| d.severity == diagnostic::Severity::Error));
    match &args.command {
        LangCommand::Check { json, no_color, .. } => {
            if *json {
                let mut out = io::stdout().lock();
                serde_json::to_writer_pretty(&mut out, &diagnostics).map_err(io::Error::other)?;
                writeln!(out)?;
            } else {
                let stderr = io::stderr();
                let color = !no_color && stderr.is_terminal() && std::env::var_os("NO_COLOR").is_none();
                let mut out = stderr.lock();
                for item in &diagnostics {
                    diagnostic::render(item, file, &source, &mut out, color)?;
                }
                if status == 0 {
                    writeln!(out, "RodLang: check OK")?;
                }
            }
        }
        LangCommand::Eval { symbol, no_color, .. } => {
            // Não avaliamos programas que falharam na análise estática.
            if status != 0 {
                let stderr = io::stderr();
                let color = !no_color && stderr.is_terminal() && std::env::var_os("NO_COLOR").is_none();
                let mut out = stderr.lock();
                for item in &diagnostics {
                    diagnostic::render(item, file, &source, &mut out, color)?;
                }
                return Ok(1);
            }
            let program = rodlang::ast::Program::lower(&tree, &source)
                .ok_or_else(|| io::Error::other("Could not lower syntax tree"))?;
            let values = match rodlang::eval::evaluate_globals(&program) {
                Ok(values) => values,
                Err(error) => {
                    use rodlang::eval::EvalError;
                    let (code, message) = match error {
                        EvalError::DivisionByZero => ("E0401", "Division by zero"),
                        EvalError::Overflow => ("E0402", "Numeric overflow"),
                        EvalError::InvalidOperands => ("E0403", "Invalid operands"),
                        EvalError::InvalidCall(_) => ("E0407", "Invalid function call"),
                        EvalError::InvalidString => ("E0404", "Invalid string escape"),
                        EvalError::UnknownReference(_) | EvalError::UnresolvedDependencies =>
                            ("E0405", "Unresolved dependencies"),
                    };
                    writeln!(io::stderr().lock(), "[{code}] Error: {message}")?;
                    return Ok(1);
                }
            };
            // Selecionamos o valor antes de escrever para não produzir JSON parcial
            // quando o símbolo solicitado não existe.
            let mut out = io::stdout().lock();
            if let Some(name) = symbol {
                let Some(value) = values.get(name) else {
                    writeln!(io::stderr().lock(), "[E0406] Error: Unknown symbol {name}")?;
                    return Ok(1);
                };
                serde_json::to_writer_pretty(&mut out, value).map_err(io::Error::other)?;
            } else {
                serde_json::to_writer_pretty(&mut out, &values).map_err(io::Error::other)?;
            }
            writeln!(out)?;
        }
        LangCommand::Query { .. } | LangCommand::Call { .. } | LangCommand::Repl { .. } => unreachable!("handled above"),
        LangCommand::Highlight { .. } => unreachable!("handled above"),
        LangCommand::Ast { .. } => {
            writeln!(io::stdout().lock(), "{}", tree.root_node().to_sexp())?;
        }
    }
    Ok(status)
}

 // Mantém a expressão separada dos dados: nunca interpolamos stdin no código.
fn query(expression: &str, file: Option<&str>, input: &str, output: &str, compact: bool) -> io::Result<i32> {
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
    let raw = read_source(file.unwrap_or("-"))?;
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
