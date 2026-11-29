//! Structured diagnostics shared by CLI adapters.
use serde::Serialize;
use std::{fmt, io::{self, IsTerminal}};

/// Owned diagnostic data can cross renderer boundaries without borrowing input.
#[derive(Debug, Serialize)]
pub struct Diagnostic {
    pub code: &'static str,
    pub title: String,
    pub file: String,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub excerpt: Option<String>,
    pub caret: Option<usize>,
    pub cause: String,
    pub help: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.pretty(false))
    }
}
impl std::error::Error for Diagnostic {}

impl Diagnostic {
    /// ANSI styling is optional and never embedded in serialized fields.
    fn pretty(&self, color: bool) -> String {
        let paint = |value: &str, ansi: &str| if color { format!("\x1b[{ansi}m{value}\x1b[0m") } else { value.to_owned() };
        let mut out = format!("\n  {}\n", paint(&format!("✖ [{}] {}", self.code, self.title), "1;31"));
        let location = match (self.line, self.column) {
            (Some(line), Some(column)) => format!("{}:{line}:{column}", self.file),
            _ => self.file.clone(),
        };
        out.push_str(&format!("  ┌─ {}\n  │\n", paint(&location, "36")));
        if let (Some(line), Some(excerpt), Some(caret)) = (self.line, &self.excerpt, self.caret) {
            out.push_str(&format!("  │ {line:>4} │ {excerpt}\n  │      │ {}{}\n  │\n", " ".repeat(caret), paint("^", "1;31")));
        }
        out.push_str(&format!("  ├─ {} {}\n  ╰─ {} {}\n", paint("Cause:", "1;36"), self.cause, paint("Help:", "1;33"), self.help));
        out
    }
}

/// Preserve typed errors through io::Error and choose presentation at the CLI edge.
pub fn report(error: &io::Error) -> String {
    let Some(diagnostic) = error.get_ref().and_then(|e| e.downcast_ref::<Diagnostic>()) else {
        return format!("rodtui: {error}");
    };
    match std::env::var("RODTUI_ERROR_FORMAT").as_deref() {
        Ok("json") => serde_json::to_string_pretty(diagnostic).unwrap_or_else(|_| diagnostic.to_string()),
        Ok("yaml") => serde_yaml_ng::to_string(diagnostic).unwrap_or_else(|_| diagnostic.to_string()),
        Ok("plain") => diagnostic.pretty(false),
        _ => diagnostic.pretty(io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none()),
    }
}
