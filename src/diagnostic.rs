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
    pub correction: Option<Correction>,
}

/// A suggested replacement, not an automatically applied source edit.
#[derive(Debug, Serialize)]
pub struct Correction {
    pub before: String,
    pub after: String,
}

/// Align both strings using a bounded longest-common-subsequence table.
/// The masks identify inserted and deleted characters independently.
fn masks(before: &str, after: &str) -> (Vec<bool>, Vec<bool>) {
    let a: Vec<char> = before.chars().collect();
    let b: Vec<char> = after.chars().collect();
    if a.len() > 128 || b.len() > 128 { return (vec![true; a.len()], vec![true; b.len()]); }
    let mut dp = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            dp[i][j] = if a[i] == b[j] { 1 + dp[i+1][j+1] } else { dp[i+1][j].max(dp[i][j+1]) };
        }
    }
    let (mut x, mut y) = (vec![true; a.len()], vec![true; b.len()]);
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] { x[i] = false; y[j] = false; i += 1; j += 1; }
        else if dp[i+1][j] >= dp[i][j+1] { i += 1; }
        else { j += 1; }
    }
    (x, y)
}

/// Plain terminals receive a caret underline; ANSI terminals also underline
/// and color changed characters without changing the text's cell width.
fn diff_line(text: &str, mask: &[bool], color: bool, ansi: &str) -> (String, String) {
    use unicode_width::UnicodeWidthChar;
    let mut rendered = String::new();
    let mut marks = String::new();
    for (ch, changed) in text.chars().zip(mask) {
        if *changed && color { rendered.push_str(&format!("\x1b[4;{ansi}m{ch}\x1b[0m")); }
        else { rendered.push(ch); }
        marks.push_str(&if *changed { "^" } else { " " }.repeat(ch.width().unwrap_or(0)));
    }
    (rendered, marks.trim_end().to_owned())
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.pretty(false))
    }
}
impl std::error::Error for Diagnostic {}

/// Wrap text by terminal cell width, including long unbroken tokens.
fn wrap(text: &str, width: usize) -> Vec<String> {
    use unicode_width::UnicodeWidthChar;
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut cells = 0;
    for ch in text.chars() {
        let n = ch.width().unwrap_or(0);
        if cells + n > width && !line.is_empty() {
            lines.push(std::mem::take(&mut line));
            cells = 0;
        }
        line.push(ch);
        cells += n;
    }
    lines.push(line);
    lines
}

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
        let width = crossterm::terminal::size().map_or(80, |(w, _)| usize::from(w)).max(16);
        for (label, value, ansi) in [("Cause", &self.cause, "1;36"), ("Help", &self.help, "1;33")] {
            out.push_str(&format!("  ├─ {}\n", paint(label, ansi)));
            for line in wrap(value, width.saturating_sub(6)) {
                out.push_str(&format!("  │   {line}\n"));
            }
        }
        if let Some(fix) = &self.correction {
            use unicode_width::UnicodeWidthStr;
            let (before, after) = masks(&fix.before, &fix.after);
            out.push_str(&format!("  ├─ {}\n", paint("✦ Suggested correction", "1;32")));
            for (sign, value, mask, ansi) in [("−", &fix.before, &before, "31"), ("+", &fix.after, &after, "32")] {
                if UnicodeWidthStr::width(value.as_str()) <= width.saturating_sub(8) {
                    let (line, marks) = diff_line(value, mask, color, ansi);
                    out.push_str(&format!("  │   {} {line}\n", paint(sign, ansi)));
                    if !marks.is_empty() { out.push_str(&format!("  │     {}\n", paint(&marks, ansi))); }
                } else {
                    for line in wrap(value, width.saturating_sub(8)) { out.push_str(&format!("  │   {} {line}\n", paint(sign, ansi))); }
                }
            }
        }
        out.push_str("  ╰─\n");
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn marks_inserted_character() {
        let (a, b) = masks("descripton", "description");
        assert!(!a.iter().any(|v| *v));
        assert_eq!(b.iter().filter(|v| **v).count(), 1);
        assert_eq!(diff_line("description", &b, false, "32").1, "        ^");
    }
}
