//! Shared typed configuration decoding for JSON and YAML.
use serde::de::DeserializeOwned;
use std::{io, path::Path};
use unicode_width::UnicodeWidthStr;

/// Render inert source text: configuration files may contain terminal escapes.
fn safe(text: &str) -> String {
    text.chars().map(|ch| if ch == '\t' { ' ' } else if ch.is_control() { '�' } else { ch }).collect()
}

/// Suggestions are deliberately heuristic, never automatic edits.
fn suggestion(message: &str) -> &'static str {
    if message.contains("missing field") { "Add the required field named in the error." }
    else if message.contains("unknown field") { "Check the field spelling and supported configuration keys." }
    else if message.contains("invalid type") { "Use the expected value type; quote strings and leave booleans or numbers unquoted." }
    else if message.contains("trailing comma") { "Remove the comma before the closing bracket or brace." }
    else if message.contains("expected") && message.contains("comma") { "Check for a missing comma between adjacent JSON entries." }
    else if message.contains("EOF") || message.contains("end of") { "Check for an unclosed quote, bracket, brace or incomplete value." }
    else { "Check indentation, quotes, delimiters and the expected document structure." }
}

/// Capture a bounded excerpt around the parser's reported position.
fn diagnostic(format: &str, message: &str, bytes: &[u8], path: Option<&Path>, location: Option<(usize, usize)>) -> io::Error {
    let location = location.filter(|(line, _)| *line > 0);
    let mut excerpt = None;
    let mut caret = None;
    if let Some((line, column)) = location {
        if let Some(source) = std::str::from_utf8(bytes).ok().and_then(|s| s.lines().nth(line - 1)) {
            // JSON columns count bytes; YAML columns count characters.
            let index = if format == "JSON" {
                let mut offset = column.saturating_sub(1).min(source.len());
                while !source.is_char_boundary(offset) { offset -= 1; }
                source[..offset].chars().count()
            } else { column.saturating_sub(1).min(source.chars().count()) };
            let start = index.saturating_sub(60);
            let prefix = if start > 0 { "…" } else { "" };
            let window: String = source.chars().skip(start).take(120).collect();
            let before: String = source.chars().skip(start).take(index - start).collect();
            caret = Some(UnicodeWidthStr::width(format!("{prefix}{}", safe(&before)).as_str()));
            excerpt = Some(format!("{prefix}{}", safe(&window)));
        }
    }
    io::Error::new(io::ErrorKind::InvalidData, crate::diagnostic::Diagnostic {
        code: if format == "JSON" { "CFG001" } else { "CFG002" },
        title: format!("Invalid {format} configuration"),
        file: path.map_or_else(|| "<stdin>".to_owned(), |p| safe(&p.display().to_string())),
        line: location.map(|(line, _)| line),
        column: location.map(|(_, column)| column),
        excerpt, caret, cause: safe(message), help: suggestion(message).to_owned(),
    })
}

/// Explicit extensions select a strict parser; stdin and unknown extensions
/// try JSON first, then YAML. Both deserialize into the same owned Rust type.
pub fn decode<T: DeserializeOwned>(bytes: &[u8], path: Option<&Path>) -> io::Result<T> {
    let extension = path.and_then(Path::extension).and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase);
    let json_error = |e: serde_json::Error| diagnostic("JSON", &e.to_string(), bytes, path, Some((e.line(), e.column())));
    let yaml_error = |e: serde_yaml_ng::Error| diagnostic("YAML", &e.to_string(), bytes, path, e.location().map(|l| (l.line(), l.column())));
    match extension.as_deref() {
        Some("json") => serde_json::from_slice(bytes).map_err(json_error),
        Some("yaml" | "yml") => serde_yaml_ng::from_slice(bytes).map_err(yaml_error),
        _ => match serde_json::from_slice(bytes) {
            Ok(value) => Ok(value),
            Err(json) => serde_yaml_ng::from_slice(bytes).map_err(|yaml| {
                if bytes.iter().find(|b| !b.is_ascii_whitespace()).is_some_and(|b| matches!(b, b'{' | b'[')) {
                    json_error(json)
                } else { yaml_error(yaml) }
            }),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    #[test]
    fn diagnostic_contains_location_and_help() {
        let error = decode::<Value>(b"{\"a\": 1,}", Some(Path::new("broken.json"))).unwrap_err().to_string();
        assert!(error.contains("CFG001"));
        assert!(error.contains("broken.json:1:"));
        assert!(error.contains("Remove the comma"));
        assert!(error.contains('^'));
    }

    #[test]
    fn equivalent_documents() {
        let json_doc: Value = decode(br#"{"version":1,"items":[{"label":"GitHub","value":42}]}"#, Some(Path::new("menu.json"))).unwrap();
        let yaml_doc: Value = decode(b"version: 1\nitems:\n  - label: GitHub\n    value: 42\n", Some(Path::new("menu.yml"))).unwrap();
        assert_eq!(json_doc, yaml_doc);
    }

    #[test]
    fn strict_extension_and_stdin_detection() {
        assert!(decode::<Value>(b"label: GitHub", Some(Path::new("menu.json"))).is_err());
        assert_eq!(decode::<Value>(b"label: GitHub", None).unwrap(), json!({"label":"GitHub"}));
        assert!(decode::<Value>(b"[invalid", None).is_err());
    }
}
