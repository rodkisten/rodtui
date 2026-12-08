//! Adaptador de chamadas: Clap interpreta flags geradas pela assinatura.
use rodlang::{
    ast::{DeclarationKind, Program},
    eval::Value,
    function::call_export,
    parser::RodParser,
};
use std::{
    collections::BTreeMap,
    io::{self, Write},
};

pub fn run(target: &str, arguments: &[String]) -> io::Result<i32> {
    // rsplit_once preserva outros separadores que possam existir no caminho.
    let (file, name) = target
        .rsplit_once("::")
        .ok_or_else(|| io::Error::other("Expected FILE::FUNCTION"))?;
    let source = std::fs::read_to_string(file)?;
    let tree = RodParser::new()
        .map_err(io::Error::other)?
        .parse(&source)
        .ok_or_else(|| io::Error::other("Parsing failed"))?;
    let program =
        Program::lower(&tree, &source).ok_or_else(|| io::Error::other("Invalid source"))?;
    let mut declarations = program
        .declarations
        .iter()
        .filter(|d| d.kind == DeclarationKind::Function && d.name.as_deref() == Some(name));
    let declaration = declarations
        .next()
        .ok_or_else(|| io::Error::other("Unknown function"))?;
    if declarations.next().is_some() || !declaration.exported {
        return Err(io::Error::other("Expected a unique exported function"));
    }
    let function = declaration
        .function
        .as_ref()
        .ok_or_else(|| io::Error::other("Invalid signature"))?;
    // Clap exige identificadores próprios ou estáticos. A feature string permite
    // transferir ownership das strings geradas dinamicamente, sem vazar memória.
    let mut command = clap::Command::new(name.to_owned()).disable_version_flag(true);
    let mut seen = std::collections::BTreeSet::new();
    for parameter in &function.parameters {
        if parameter.name == "help" || !seen.insert(&parameter.name) {
            return Err(io::Error::other("Duplicate or reserved parameter"));
        }
        command = command.arg(
            clap::Arg::new(parameter.name.clone())
                .long(parameter.name.clone())
                .required(true)
                .num_args(1)
                .allow_hyphen_values(true)
                .value_name(parameter.type_name.clone()),
        );
    }
    let matches = match command
        .try_get_matches_from(std::iter::once(name.to_owned()).chain(arguments.iter().cloned()))
    {
        Ok(matches) => matches,
        Err(error) => {
            let status = error.exit_code();
            error.print()?;
            return Ok(status);
        }
    };
    let mut values = BTreeMap::new();
    for parameter in &function.parameters {
        let raw = matches
            .get_one::<String>(&parameter.name)
            .ok_or_else(|| io::Error::other("Missing argument"))?;
        let invalid = || {
            io::Error::other(format!(
                "Invalid {} argument --{}",
                parameter.type_name, parameter.name
            ))
        };
        let value = match parameter.type_name.as_str() {
            "int" => Value::Int(raw.parse().map_err(|_| invalid())?),
            "float" => {
                let n: f64 = raw.parse().map_err(|_| invalid())?;
                if !n.is_finite() {
                    return Err(invalid());
                }
                Value::Float(n)
            }
            "bool" => Value::Bool(raw.parse().map_err(|_| invalid())?),
            "string" => Value::String(raw.clone()),
            "null" if raw == "null" => Value::Null,
            _ => return Err(invalid()),
        };
        values.insert(parameter.name.clone(), value);
    }
    let value =
        call_export(&program, name, &values).map_err(|e| io::Error::other(format!("{e:?}")))?;
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &value).map_err(io::Error::other)?;
    writeln!(out)?;
    Ok(0)
}
