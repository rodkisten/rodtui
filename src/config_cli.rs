//! Headless configuration commands share the runtime's typed decoders.
use clap::{Args, ValueEnum};
use serde_json::Value;
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Kind {
    Menu,
    Document,
    Flow,
    Run,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Format {
    Json,
    Yaml,
}

#[derive(Debug, Args)]
pub struct ValidateArgs {
    #[arg(value_enum)]
    kind: Kind,
    /// Collect all independent menu semantic errors.
    #[arg(long)]
    all: bool,
    #[arg(long)]
    file: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct ConvertArgs {
    #[arg(long)]
    file: Option<PathBuf>,
    #[arg(long, value_enum)]
    to: Format,
}

#[derive(Debug, Args)]
pub struct FmtArgs {
    #[arg(long)]
    file: Option<PathBuf>,
    /// Explicit output format; otherwise infer from the file extension.
    #[arg(long, value_enum)]
    to: Option<Format>,
    /// Check canonical formatting without changing the file.
    #[arg(long)]
    check: bool,
}

#[derive(Debug, Args)]
pub struct ExplainArgs {
    code: String,
}

/// A bounded reader protects both stdin and files from unbounded allocation.
fn read(file: Option<&Path>) -> io::Result<Vec<u8>> {
    const LIMIT: u64 = 16 * 1024 * 1024;
    let reader: Box<dyn Read> = match file {
        Some(path) => Box::new(std::fs::File::open(path)?),
        None => Box::new(io::stdin()),
    };
    let mut bytes = Vec::new();
    reader.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "configuration exceeds 16 MiB",
        ));
    }
    Ok(bytes)
}

/// Validate without allocating terminal state or executing any component.
pub fn validate(args: &ValidateArgs) -> io::Result<Vec<u8>> {
    let file = args.file.as_deref();
    if args.all && !matches!(args.kind, Kind::Menu) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--all currently supports menu validation only",
        ));
    }
    let bytes = read(file)?;
    match args.kind {
        Kind::Flow => crate::flow::validate_document(&bytes, file).map_err(|error| {
            semantic_error(
                error,
                file,
                "FLW001",
                "Invalid flow graph",
                "Check step IDs, transitions, components and limits.",
            )
        })?,
        Kind::Run => {
            let document: crate::catalog::DeclarativeDocument =
                crate::config::decode(&bytes, file)?;
            crate::catalog::resolve_document(&document).map_err(|error| {
                semantic_error(
                    error,
                    file,
                    "RUN001",
                    "Invalid component invocation",
                    "Check the component registry and argument values.",
                )
            })?;
        }
        Kind::Menu if args.all => crate::menu::validate_all(&bytes, file)?,
        Kind::Menu => crate::menu::validate_document(&bytes, file)?,
        Kind::Document => {
            crate::config::decode::<Value>(&bytes, file)?;
        }
    }
    Ok(b"{\"valid\":true}\n".to_vec())
}

/// Preserve parser diagnostics and wrap semantic failures in the shared contract.
fn semantic_error(
    error: io::Error,
    file: Option<&Path>,
    code: &'static str,
    title: &str,
    help: &str,
) -> io::Error {
    if error
        .get_ref()
        .is_some_and(|e| e.is::<crate::diagnostic::Diagnostic>())
    {
        return error;
    }
    let safe = |value: &str| -> String {
        value
            .chars()
            .map(|ch| if ch.is_control() { ' ' } else { ch })
            .collect()
    };
    io::Error::new(
        io::ErrorKind::InvalidData,
        crate::diagnostic::Diagnostic {
            code,
            documentation: crate::diagnostic::documentation(code),
            title: title.into(),
            file: file.map_or_else(|| "<stdin>".into(), |p| safe(&p.display().to_string())),
            line: None,
            column: None,
            excerpt: None,
            caret: None,
            context: Vec::new(),
            cause: safe(&error.to_string()),
            help: help.into(),
            correction: None,
        },
    )
}

/// Conversion preserves JSON-compatible values, not comments or YAML formatting.
pub fn convert(args: &ConvertArgs) -> io::Result<Vec<u8>> {
    let file = args.file.as_deref();
    let value: Value = crate::config::decode(&read(file)?, file)?;
    render(&value, args.to)
}

/// Serialize the shared value using a deterministic output format.
fn render(value: &Value, format: Format) -> io::Result<Vec<u8>> {
    match format {
        Format::Json => {
            let mut bytes = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
            bytes.push(b'\n');
            Ok(bytes)
        }
        Format::Yaml => serde_yaml_ng::to_string(value)
            .map(String::into_bytes)
            .map_err(io::Error::other),
    }
}

/// Format JSON-compatible data without overwriting the original document.
pub fn format_document(args: &FmtArgs) -> io::Result<(Vec<u8>, i32)> {
    let format = args
        .to
        .or_else(|| {
            let extension = args
                .file
                .as_ref()?
                .extension()?
                .to_str()?
                .to_ascii_lowercase();
            match extension.as_str() {
                "json" => Some(Format::Json),
                "yaml" | "yml" => Some(Format::Yaml),
                _ => None,
            }
        })
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Specify --to json or --to yaml when the file format is unknown",
            )
        })?;
    // Read once so checking stdin and files uses the same immutable snapshot.
    let file = args.file.as_deref();
    let original = read(file)?;
    let value: Value = crate::config::decode(&original, file)?;
    let formatted = render(&value, format)?;
    if args.check {
        let equal = original == formatted;
        Ok((Vec::new(), if equal { 0 } else { 1 }))
    } else {
        Ok((formatted, 0))
    }
}

/// Embed documentation at compile time so explain also works offline.
pub fn explain(args: &ExplainArgs) -> io::Result<Vec<u8>> {
    let code = args.code.to_ascii_uppercase();
    let doc = match code.as_str() {
        "CFG001" => include_str!("../docs/errors/CFG001.md"),
        "CFG002" => include_str!("../docs/errors/CFG002.md"),
        "FLW001" => include_str!("../docs/errors/FLW001.md"),
        "RUN001" => include_str!("../docs/errors/RUN001.md"),
        "MNU001" => include_str!("../docs/errors/MNU001.md"),
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Unknown error code. Available: CFG001, CFG002, MNU001, FLW001, RUN001",
            ))
        }
    };
    Ok(doc.as_bytes().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explains_codes_case_insensitively() {
        assert!(String::from_utf8(
            explain(&ExplainArgs {
                code: "mnu001".into()
            })
            .unwrap()
        )
        .unwrap()
        .contains("Empty menu label"));
        assert!(explain(&ExplainArgs {
            code: "unknown".into()
        })
        .is_err());
    }
}
