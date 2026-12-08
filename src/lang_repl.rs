//! Interface interativa; a store continua independente do terminal.
use reedline::{
    default_emacs_keybindings, ColumnarMenu, Completer, DefaultPrompt, DefaultPromptSegment, Emacs,
    FileBackedHistory, KeyCode, KeyModifiers, MenuBuilder, Reedline, ReedlineEvent, ReedlineMenu,
    Signal, Span, Suggestion,
};
use rodlang::{ast::Program, eval::Value, parser::RodParser, reactive::Store};
use std::collections::BTreeSet;
use std::io::{self, Write};

fn load(path: &str) -> Result<Store, String> {
    let source = std::fs::read_to_string(path).map_err(|e| format!("Cannot load {path:?}: {e}"))?;
    let mut parser = RodParser::new().map_err(|e| e.to_string())?;
    let tree = parser.parse(&source).ok_or("Parsing failed")?;
    let program = Program::lower(&tree, &source).ok_or("Invalid source; run rodtui lang check")?;
    Store::new(&program).map_err(|e| format!("{e:?}"))
}

// O codec compartilhado aceita escalares e coleções JSON.
fn parse_value(source: &str) -> Result<Value, String> {
    Value::from_json(serde_json::from_str(source).map_err(|e| e.to_string())?)
}

// Reutiliza a gramática canônica; não introduz um segundo parser.
fn eval_expression(source: &str, store: Option<&Store>) -> Result<String, String> {
    let wrapped = format!("#derive __repl = {source}");
    let mut parser = RodParser::new().map_err(|e| e.to_string())?;
    let tree = parser.parse(&wrapped).ok_or("Parsing failed")?;
    let program = Program::lower(&tree, &wrapped).ok_or("Invalid expression")?;
    if program.declarations.len() != 1 {
        return Err("Expected one expression".into());
    }
    let expression = program.declarations[0]
        .expression
        .as_ref()
        .ok_or("Expected expression")?;
    let empty = std::collections::BTreeMap::new();
    let values = store.map(Store::values).unwrap_or(&empty);
    let result = match store {
        Some(store) => rodlang::eval::evaluate_in(expression, values, store.program(), 0),
        None => rodlang::eval::evaluate(expression, values),
    }
    .map_err(|e| format!("{e:?}"))?;
    serde_json::to_string_pretty(&result).map_err(|e| e.to_string())
}

const HELP: &str = ":load FILE | :get NAME | :set NAME JSON | :state | :deps NAME | :watch NAME | :unwatch NAME | EXPRESSION | :help | :quit";

// Distância Damerau-Levenshtein também reconhece letras trocadas.
fn suggestion(input: &str, candidates: impl IntoIterator<Item = String>) -> Option<String> {
    candidates
        .into_iter()
        .map(|candidate| (strsim::damerau_levenshtein(input, &candidate), candidate))
        .filter(|(distance, _)| *distance <= 2)
        .min()
        .map(|(_, candidate)| candidate)
}

fn symbol_error(store: &Store, name: &str) -> String {
    if name == "state" {
        return "Use :state to list values".into();
    }
    match suggestion(name, store.values().keys().cloned()) {
        Some(candidate) => format!("Unknown symbol {name:?}. Did you mean {candidate:?}?"),
        None => format!("Unknown symbol {name:?}; use :state to list values"),
    }
}

fn execute(
    line: &str,
    store: &mut Option<Store>,
    watches: &mut BTreeSet<String>,
) -> Result<String, String> {
    let (command, rest) = line
        .trim()
        .split_once(char::is_whitespace)
        .unwrap_or((line.trim(), ""));
    let rest = rest.trim();
    match command {
        "" => Ok(String::new()),
        ":help" => Ok(HELP.into()),
        ":load" => {
            if rest.is_empty() {
                return Err("Usage: :load FILE (example: :load /tmp/circus.rod)".into());
            }
            // A atribuição só ocorre se o novo programa for válido.
            *store = Some(load(rest)?);
            watches.clear();
            Ok(format!("Loaded {rest}"))
        }
        ":state" | ":get" | ":set" | ":deps" | ":watch" | ":unwatch" => {
            if command != ":state" && rest.is_empty() {
                return Err(format!(
                    "Usage: {command} NAME{}",
                    if command == ":set" { " JSON" } else { "" }
                ));
            }
            if command == ":state" && !rest.is_empty() {
                return Err("Usage: :state".into());
            }
            let store = store
                .as_mut()
                .ok_or("Load a program first with :load FILE")?;
            match command {
                ":state" => serde_json::to_string_pretty(store.values()).map_err(|e| e.to_string()),
                ":deps" => {
                    let deps = store
                        .dependencies(rest)
                        .ok_or_else(|| symbol_error(store, rest))?;
                    serde_json::to_string(&deps).map_err(|e| e.to_string())
                }
                ":watch" => {
                    let value = store
                        .values()
                        .get(rest)
                        .ok_or_else(|| symbol_error(store, rest))?;
                    watches.insert(rest.to_owned());
                    Ok(format!(
                        "Watching {rest}: {}",
                        serde_json::to_string(value).map_err(|e| e.to_string())?
                    ))
                }
                ":unwatch" => {
                    watches.remove(rest);
                    Ok(format!("Stopped watching {rest}"))
                }
                ":get" => {
                    let value = store
                        .values()
                        .get(rest)
                        .ok_or_else(|| symbol_error(store, rest))?;
                    serde_json::to_string_pretty(value).map_err(|e| e.to_string())
                }
                _ => {
                    let (name, value) = rest
                        .split_once(char::is_whitespace)
                        .ok_or("Usage: :set NAME JSON")?;
                    let changed = store
                        .set(name, parse_value(value.trim())?)
                        .map_err(|e| format!("{e:?}"))?;
                    let mut output = serde_json::to_string(&changed).map_err(|e| e.to_string())?;
                    // Notificamos apenas após o commit bem-sucedido da transação.
                    for name in &changed {
                        if watches.contains(name) {
                            let value = serde_json::to_string(&store.values()[name])
                                .map_err(|e| e.to_string())?;
                            output.push_str(&format!("\n[watch] {name} = {value}"));
                        }
                    }
                    Ok(output)
                }
            }
        }
        _ if command.starts_with(':') => {
            let commands = completions(None);
            Err(match suggestion(command, commands) {
                Some(candidate) => format!("Unknown command {command}. Did you mean {candidate}?"),
                None => format!("Unknown command {command}; use :help"),
            })
        }
        _ => eval_expression(line.trim(), store.as_ref()),
    }
}

// O histórico persistente é opt-in: comandos podem conter dados sensíveis.
fn history_path() -> Option<std::path::PathBuf> {
    std::env::var_os("RODLANG_HISTORY")
        .filter(|value| !value.is_empty())
        .map(Into::into)
}

// Cada carregamento reconstrói as sugestões a partir dos símbolos atuais.
fn completions(store: Option<&Store>) -> Vec<String> {
    let mut words: Vec<String> = [
        ":load", ":get", ":set", ":state", ":deps", ":watch", ":unwatch", ":help", ":quit", ":exit",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    if let Some(store) = store {
        for name in store.values().keys() {
            words.push(format!("${name}"));
            for command in [":get", ":set", ":deps", ":watch", ":unwatch"] {
                words.push(format!("{command} {name}"));
            }
        }
    }
    words
}

// O Reedline recebe sugestões com intervalos de bytes explícitos.
// Substituímos apenas o argumento atual, preservando o comando.
struct ContextCompleter {
    words: Vec<String>,
}

impl Completer for ContextCompleter {
    fn complete(&mut self, line: &str, pos: usize) -> Vec<Suggestion> {
        let Some(before) = line.get(..pos) else {
            return Vec::new();
        };
        self.words
            .iter()
            .filter(|word| word.starts_with(before))
            .map(|word| Suggestion {
                value: word.clone(),
                span: Span::new(0, pos),
                append_whitespace: true,
                ..Suggestion::default()
            })
            .collect()
    }
}

pub fn run(file: Option<&str>) -> io::Result<i32> {
    let mut store = file.map(load).transpose().map_err(io::Error::other)?;
    let mut watches = BTreeSet::new();
    // Tab abre o menu; chamadas seguintes percorrem as sugestões.
    let mut keys = default_emacs_keybindings();
    keys.add_binding(
        KeyModifiers::NONE,
        KeyCode::Tab,
        ReedlineEvent::UntilFound(vec![
            ReedlineEvent::Menu("completion_menu".into()),
            ReedlineEvent::MenuNext,
        ]),
    );
    let mut editor = Reedline::create()
        .with_menu(ReedlineMenu::EngineCompleter(Box::new(
            ColumnarMenu::default().with_name("completion_menu"),
        )))
        .with_edit_mode(Box::new(Emacs::new(keys)));
    if let Some(path) = history_path() {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        editor = editor.with_history(Box::new(
            FileBackedHistory::with_file(1000, path).map_err(io::Error::other)?,
        ));
    }
    let prompt = DefaultPrompt::new(
        DefaultPromptSegment::Basic("rodlang 🎪".into()),
        DefaultPromptSegment::Empty,
    );
    eprintln!("🎪 RodLang REPL\n   :help  Commands\n   :state Values\n   :quit  Exit");
    loop {
        // O completer possui suas próprias strings; não mantém empréstimos da store.
        editor = editor.with_completer(Box::new(ContextCompleter {
            words: completions(store.as_ref()),
        }));
        match editor.read_line(&prompt).map_err(io::Error::other)? {
            Signal::Success(line) => {
                if matches!(line.trim(), ":quit" | ":exit") {
                    break;
                }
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
    fn suggests_misspelled_commands() {
        assert_eq!(
            suggestion(":tate", completions(None)).as_deref(),
            Some(":state")
        );
    }

    #[test]
    fn completes_after_command_space() {
        let mut completer = ContextCompleter {
            words: vec![":get price".into(), ":get total".into(), ":state".into()],
        };
        let results = completer.complete(":get ", 5);
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].value, ":get price");
    }

    #[test]
    fn includes_command_completions() {
        assert!(completions(None).contains(&":watch".to_owned()));
    }

    #[test]
    fn parses_scalar_values() {
        assert_eq!(parse_value("42").unwrap(), Value::Int(42));
        assert_eq!(parse_value("1.5").unwrap(), Value::Float(1.5));
        assert_eq!(parse_value("[]").unwrap(), Value::Array(vec![]));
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
