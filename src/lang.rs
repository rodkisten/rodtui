//! Adaptador CLI: mantém Clap e I/O fora da biblioteca RodLang.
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
    // O match empresta os campos do enum, sem transferir ownership.
    let file = match &args.command {
        LangCommand::Check { file, .. } | LangCommand::Ast { file } | LangCommand::Highlight { file, .. } => file,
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
    if matches!(&args.command, LangCommand::Check { .. }) && !tree.root_node().has_error() {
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
        LangCommand::Highlight { .. } => unreachable!("handled above"),
        LangCommand::Ast { .. } => {
            writeln!(io::stdout().lock(), "{}", tree.root_node().to_sexp())?;
        }
    }
    Ok(status)
}
