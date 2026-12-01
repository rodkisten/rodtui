//! Interface interativa; a store continua independente do terminal.
use reedline::{DefaultPrompt, Reedline, Signal};
use rodlang::{ast::Program, eval::Value, parser::RodParser, reactive::Store};
use std::collections::BTreeSet;
use std::io::{self, Write};

fn load(path: &str) -> Result<Store, String> {
    let source = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut parser = RodParser::new().map_err(|e| e.to_string())?;
    let tree = parser.parse(&source).ok_or("Parsing failed")?;
    let program = Program::lower(&tree, &source).ok_or("Invalid source; run rodtui lang check")?;
    Store::new(&program).map_err(|e| format!("{e:?}"))
}

// JSON fornece uma sintaxe de entrada inequívoca para valores escalares.
fn parse_value(source: &str) -> Result<Value, String> {
    match serde_json::from_str::<serde_json::Value>(source).map_err(|e| e.to_string())? {
        serde_json::Value::Null => Ok(Value::Null),
        serde_json::Value::Bool(b) => Ok(Value::Bool(b)),
        serde_json::Value::String(s) => Ok(Value::String(s)),
        serde_json::Value::Number(n) if n.is_i64() => Ok(Value::Int(n.as_i64().ok_or("Invalid integer")?)),
        serde_json::Value::Number(n) if n.is_f64() => Ok(Value::Float(n.as_f64().ok_or("Invalid float")?)),
        _ => Err("Expected a scalar JSON value representable by RodLang".into()),
    }
}

// Reutiliza a gramática canônica; não introduz um segundo parser.
fn eval_expression(source: &str, store: Option<&Store>) -> Result<String, String> {
    let wrapped = format!("#derive __repl = {source}");
    let mut parser = RodParser::new().map_err(|e| e.to_string())?;
    let tree = parser.parse(&wrapped).ok_or("Parsing failed")?;
    let program = Program::lower(&tree, &wrapped).ok_or("Invalid expression")?;
    if program.declarations.len() != 1 { return Err("Expected one expression".into()); }
    let expression = program.declarations[0].expression.as_ref().ok_or("Expected expression")?;
    let empty = std::collections::BTreeMap::new();
    let values = store.map(Store::values).unwrap_or(&empty);
    let result = rodlang::eval::evaluate(expression, values).map_err(|e| format!("{e:?}"))?;
    serde_json::to_string_pretty(&result).map_err(|e| e.to_string())
}

const HELP: &str = ":load FILE | :get NAME | :set NAME JSON | :state | :deps NAME | :watch NAME | :unwatch NAME | EXPRESSION | :help | :quit";

fn execute(line: &str, store: &mut Option<Store>, watches: &mut BTreeSet<String>) -> Result<String, String> {
    let (command, rest) = line.trim().split_once(char::is_whitespace).unwrap_or((line.trim(), ""));
    let rest = rest.trim();
    match command {
        "" => Ok(String::new()),
        ":help" => Ok(HELP.into()),
        ":load" => {
            // A atribuição só ocorre se o novo programa for válido.
            *store = Some(load(rest)?);
            watches.clear();
            Ok(format!("Loaded {rest}"))
        }
        ":state" | ":get" | ":set" | ":deps" | ":watch" | ":unwatch" => {
            let store = store.as_mut().ok_or("Load a program first with :load FILE")?;
            match command {
                ":state" => serde_json::to_string_pretty(store.values()).map_err(|e| e.to_string()),
                ":deps" => {
                    let deps = store.dependencies(rest).ok_or("Unknown symbol")?;
                    serde_json::to_string(&deps).map_err(|e| e.to_string())
                }
                ":watch" => {
                    let value = store.values().get(rest).ok_or("Unknown symbol")?;
                    watches.insert(rest.to_owned());
                    Ok(format!("Watching {rest}: {}", serde_json::to_string(value).map_err(|e| e.to_string())?))
                }
                ":unwatch" => {
                    watches.remove(rest);
                    Ok(format!("Stopped watching {rest}"))
                }
                ":get" => {
                    let value = store.values().get(rest).ok_or("Unknown symbol")?;
                    serde_json::to_string_pretty(value).map_err(|e| e.to_string())
                }
                _ => {
                    let (name, value) = rest.split_once(char::is_whitespace).ok_or("Usage: :set NAME JSON")?;
                    let changed = store.set(name, parse_value(value.trim())?).map_err(|e| format!("{e:?}"))?;
                    let mut output = serde_json::to_string(&changed).map_err(|e| e.to_string())?;
                    // Notificamos apenas após o commit bem-sucedido da transação.
                    for name in &changed {
                        if watches.contains(name) {
                            let value = serde_json::to_string(&store.values()[name]).map_err(|e| e.to_string())?;
                            output.push_str(&format!("\n[watch] {name} = {value}"));
                        }
                    }
                    Ok(output)
                }
            }
        }
        _ if command.starts_with(':') => Err("Unknown command; use :help".into()),
        _ => eval_expression(line.trim(), store.as_ref()),
    }
}

pub fn run(file: Option<&str>) -> io::Result<i32> {
    let mut store = file.map(load).transpose().map_err(io::Error::other)?;
    let mut watches = BTreeSet::new();
    let mut editor = Reedline::create();
    let prompt = DefaultPrompt::default();
    eprintln!("RodLang REPL | {HELP}");
    loop {
        match editor.read_line(&prompt).map_err(io::Error::other)? {
            Signal::Success(line) => {
                if matches!(line.trim(), ":quit" | ":exit") { break; }
                match execute(&line, &mut store, &mut watches) {
                    Ok(output) if !output.is_empty() => writeln!(io::stdout().lock(), "{output}")?,
                    Ok(_) => {}
                    Err(error) => eprintln!("Error: {error}"),
                }
            }
            Signal::CtrlC => continue,
            Signal::CtrlD => break,
        }
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scalar_values() {
        assert_eq!(parse_value("42").unwrap(), Value::Int(42));
        assert_eq!(parse_value("1.5").unwrap(), Value::Float(1.5));
        assert!(parse_value("[]").is_err());
    }

    #[test]
    fn evaluates_free_expression() {
        assert_eq!(eval_expression("2 + 3 * 4", None).unwrap(), "14");
        assert!(eval_expression("1 / 0", None).is_err());
        assert!(eval_expression("1\n#derive injected = 2", None).is_err());
    }

    #[test]
    fn requires_loaded_program() {
        assert!(execute(":get count", &mut None, &mut BTreeSet::new()).is_err());
    }
}
