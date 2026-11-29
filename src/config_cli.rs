//! Headless configuration commands share the runtime's typed decoders.
use clap::{Args, ValueEnum};
use serde_json::Value;
use std::{io::{self, Read}, path::{Path, PathBuf}};

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Kind { Menu, Document }

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Format { Json, Yaml }

#[derive(Debug, Args)]
pub struct ValidateArgs {
    #[arg(value_enum)]
    kind: Kind,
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
        return Err(io::Error::new(io::ErrorKind::InvalidData, "configuration exceeds 16 MiB"));
    }
    Ok(bytes)
}

/// Validate without allocating terminal state or executing any component.
pub fn validate(args: &ValidateArgs) -> io::Result<Vec<u8>> {
    let file = args.file.as_deref();
    let bytes = read(file)?;
    match args.kind {
        Kind::Menu => crate::menu::validate_document(&bytes, file)?,
        Kind::Document => { crate::config::decode::<Value>(&bytes, file)?; }
    }
    Ok(b"{\"valid\":true}\n".to_vec())
}

/// Conversion preserves JSON-compatible values, not comments or YAML formatting.
pub fn convert(args: &ConvertArgs) -> io::Result<Vec<u8>> {
    let file = args.file.as_deref();
    let value: Value = crate::config::decode(&read(file)?, file)?;
    match args.to {
        Format::Json => {
            let mut bytes = serde_json::to_vec_pretty(&value).map_err(io::Error::other)?;
            bytes.push(b'\n');
            Ok(bytes)
        }
        Format::Yaml => serde_yaml_ng::to_string(&value).map(String::into_bytes).map_err(io::Error::other),
    }
}

/// Embed documentation at compile time so explain also works offline.
pub fn explain(args: &ExplainArgs) -> io::Result<Vec<u8>> {
    let code = args.code.to_ascii_uppercase();
    let doc = match code.as_str() {
        "CFG001" => include_str!("../docs/errors/CFG001.md"),
        "CFG002" => include_str!("../docs/errors/CFG002.md"),
        "MNU001" => include_str!("../docs/errors/MNU001.md"),
        _ => return Err(io::Error::new(io::ErrorKind::InvalidInput, "Unknown error code. Available: CFG001, CFG002, MNU001")),
    };
    Ok(doc.as_bytes().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explains_codes_case_insensitively() {
        assert!(String::from_utf8(explain(&ExplainArgs { code: "mnu001".into() }).unwrap()).unwrap().contains("Empty menu label"));
        assert!(explain(&ExplainArgs { code: "unknown".into() }).is_err());
    }
}
