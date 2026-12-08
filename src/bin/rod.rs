//! CLI curta para pipelines RodLang.
#[path = "../lang_query.rs"]
mod query;
use clap::Parser;

#[derive(Parser)]
#[command(version, about = "RodLang structured data pipelines")]
struct Args {
    expression: String,
    file: Option<String>,
    #[arg(short = 'i', long, default_value = "json", value_parser = ["json", "yaml", "csv", "tsv", "ndjson", "text"])]
    input: String,
    #[arg(short = 'o', long, default_value = "json", value_parser = ["json", "yaml", "ndjson", "raw"])]
    output: String,
    #[arg(short, long)]
    compact: bool,
    #[arg(short, long)]
    stream: bool,
    /// Buffer output in 64 KiB batches instead of flushing each record.
    #[arg(long, requires = "stream")]
    buffered: bool,
}

fn main() -> std::process::ExitCode {
    // Clap valida os argumentos antes de abrir arquivos ou ler stdin.
    let args = Args::parse();
    let result = if args.buffered {
        query::query_with_buffer(
            &args.expression,
            args.file.as_deref(),
            &args.input,
            &args.output,
            args.compact,
            args.stream,
            true,
        )
    } else {
        query::query(
            &args.expression,
            args.file.as_deref(),
            &args.input,
            &args.output,
            args.compact,
            args.stream,
        )
    };
    match result {
        Ok(status) => std::process::ExitCode::from(status as u8),
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => {
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("rod: {error}");
            std::process::ExitCode::from(2)
        }
    }
}
