//! Highlighting baseado nas queries oficiais da gramática.
use tree_sitter_highlight::{HighlightConfiguration, HighlightEvent, Highlighter};

const NAMES: &[&str] = &[
    "keyword.directive", "keyword", "function", "type", "variable.parameter",
    "property", "variable", "string", "number", "constant.builtin", "comment", "operator",
];
const COLORS: &[&str] = &[
    "\x1b[38;2;192;132;252m", "\x1b[38;2;251;113;133m",
    "\x1b[38;2;56;189;248m", "\x1b[38;2;45;212;191m",
    "\x1b[38;2;253;224;71m", "\x1b[38;2;186;230;253m",
    "\x1b[38;2;251;191;36m", "\x1b[38;2;134;239;172m",
    "\x1b[38;2;251;146;60m", "\x1b[38;2;244;114;182m",
    "\x1b[38;2;156;163;175m", "\x1b[38;2;203;213;225m",
];

/// Retorna uma String própria, preservando os bytes do texto original.
/// Result permite propagar erros da query ou do processamento sem panic.
pub fn highlight(source: &str, color: bool) -> std::io::Result<String> {
    if !color {
        return Ok(source.to_owned());
    }
    // include_str! incorpora a query no binário em tempo de compilação.
    let mut config = HighlightConfiguration::new(
        crate::parser::language(), "rodlang",
        include_str!("../grammar/queries/highlights.scm"), "", "",
    ).map_err(std::io::Error::other)?;
    config.configure(NAMES);
    let mut highlighter = Highlighter::new();
    let events = highlighter.highlight(&config, source.as_bytes(), None, |_| None)
        .map_err(std::io::Error::other)?;
    let mut output = String::new();
    let mut stack = Vec::new();
    // Eventos de início/fim podem ser aninhados. A pilha restaura a cor
    // anterior ao fechar um destaque interno, em vez de perder o estilo.
    for event in events {
        match event.map_err(std::io::Error::other)? {
            HighlightEvent::Source { start, end } => {
                let text = source.get(start..end).ok_or_else(|| {
                    std::io::Error::other("Invalid UTF-8 highlight range")
                })?;
                output.push_str(text);
            }
            HighlightEvent::HighlightStart(style) => {
                stack.push(style.0);
                output.push_str(COLORS[style.0]);
            }
            HighlightEvent::HighlightEnd => {
                stack.pop();
                output.push_str("\x1b[0m");
                if let Some(&style) = stack.last() {
                    output.push_str(COLORS[style]);
                }
            }
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_output_preserves_unicode() {
        let source = "#layout Demo { text \"🎪\" }";
        assert_eq!(highlight(source, false).unwrap(), source);
    }

    #[test]
    fn query_produces_color() {
        let output = highlight("#derive count = 42", true).unwrap();
        assert!(output.contains("\x1b["));
        assert!(output.contains("#derive"));
        assert!(output.contains("42"));
    }
}
