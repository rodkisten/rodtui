//! Browser adapter for the canonical pure RodLang runtime.
use rodlang::{ast::Program, diagnostic::Severity, eval, parser::RodParser};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

fn execute(source: &str, mode: &str, input: &str) -> Result<Value, String> {
    if source.len() > 65536 || input.len() > 262144 {
        return Err("Input exceeds playground limit".into());
    }
    let pipeline = mode == "rod";
    if !pipeline && !matches!(mode, "rodlang" | "rodtui") {
        return Err("Unknown playground mode".into());
    }
    let wrapped = if pipeline {
        if source.trim() == "." { "#derive result = $input".into() }
        else { format!("#derive result = $input |> {}", source.trim()) }
    } else { source.to_owned() };
    let mut parser = RodParser::new().map_err(|e| e.to_string())?;
    let tree = parser.parse(&wrapped).ok_or("Parsing failed")?;
    let ast = tree.root_node().to_sexp();
    let mut diagnostics = rodlang::check::syntax_diagnostics(&tree, &wrapped);
    if tree.root_node().has_error() {
        return Ok(json!({"ok":false,"diagnostics":diagnostics,"ast":ast}));
    }
    let program = Program::lower(&tree, &wrapped).ok_or("Could not lower syntax tree")?;
    diagnostics.extend(rodlang::semantic::analyze(&program));
    diagnostics.extend(rodlang::types::analyze(&program));
    diagnostics.extend(rodlang::dependency::cycles(&program));
    if pipeline {
        diagnostics.retain(|d| !(d.code == "E0202" && d.message == "Unknown reactive reference $input"));
    }
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        return Ok(json!({"ok":false,"diagnostics":diagnostics,"ast":ast}));
    }
    let output = if pipeline {
        let [declaration] = program.declarations.as_slice() else { return Err("Expected one pipeline".into()); };
        let expression = declaration.expression.as_ref().ok_or("Expected expression")?;
        let input = eval::Value::parse_json(input.as_bytes()).map_err(|e| e.to_string())?;
        let value = eval::evaluate(expression, &std::collections::BTreeMap::from([("input".into(), input)])).map_err(|e| format!("{e:?}"))?;
        rodlang::inspect::json(&value, false, true).map_err(|e| e.to_string())?
    } else if mode == "rodtui" {
        "Syntax checked. Native terminal rendering is not available in the browser.".into()
    } else {
        let values = eval::evaluate_globals(&program).map_err(|e| format!("{e:?}"))?;
        serde_json::to_string_pretty(&values).map_err(|e| e.to_string())?
    };
    Ok(json!({"ok":true,"output":output,"diagnostics":diagnostics,"ast":ast}))
}

#[wasm_bindgen]
pub fn run(source: &str, mode: &str, input: &str) -> String {
    execute(source, mode, input).unwrap_or_else(|error| json!({"ok":false,"error":error})).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_pipeline() {
        let result = execute("pad_start(5, \"0\")", "rod", "\"7\"").unwrap();
        assert_eq!(result["ok"], true);
        assert!(result["output"].as_str().unwrap().contains("00007"));
    }
    #[test]
    fn actual_globals() {
        let result = execute("#derive count = 42", "rodlang", "null").unwrap();
        assert_eq!(result["ok"], true);
        assert!(result["output"].as_str().unwrap().contains("42"));
    }
    #[test]
    fn rejects_bad_syntax() {
        assert_eq!(execute("#derive =", "rodlang", "null").unwrap()["ok"], false);
    }
}
