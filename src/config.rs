//! Shared typed configuration decoding for JSON and YAML.
use serde::de::DeserializeOwned;
use std::{io, path::Path};
use unicode_width::UnicodeWidthStr;

/// Render inert source text: configuration files may contain terminal escapes.
fn safe(text: &str) -> String {
    text.chars()
        .map(|ch| {
            if ch == '\t' {
                ' '
            } else if ch.is_control() {
                '�'
            } else {
                ch
            }
        })
        .collect()
}

/// Suggestions are deliberately heuristic, never automatic edits.
fn suggestion(message: &str) -> &'static str {
    if message.contains("expected struct Item") {
        "Each menu child must be an object with a label, for example: children: [{label: Build, value: build}]. Check closing brackets too."
    } else if message.contains("missing field") {
        "Add the required field named in the error."
    } else if message.contains("unknown field") {
        "Check the field spelling and supported configuration keys."
    } else if message.contains("invalid type") {
        "Use the expected value type; quote strings and leave booleans or numbers unquoted."
    } else if message.contains("trailing comma") {
        "Remove the comma before the closing bracket or brace."
    } else if message.contains("expected") && message.contains("comma") {
        "Check for a missing comma between adjacent JSON entries."
    } else if message.contains("EOF") || message.contains("end of") {
        "Check for an unclosed quote, bracket, brace or incomplete value."
    } else {
        "Check indentation, quotes, delimiters and the expected document structure."
    }
}

/// Compare field names by Unicode scalar edit distance.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ch) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, other) in b.iter().enumerate() {
            let old = row[j + 1];
            row[j + 1] = (old + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(ch != *other));
            diagonal = old;
        }
    }
    row[b.len()]
}

/// Serde supplies the valid field names in unknown-field diagnostics.
fn correction(message: &str) -> Option<crate::diagnostic::Correction> {
    if let Some(rest) = message.split("unknown field `").nth(1) {
        if let Some((field, expected)) = rest.split_once('`') {
            let mut candidates = expected
                .split('`')
                .skip(1)
                .step_by(2)
                .map(|name| (distance(field, name), name))
                .collect::<Vec<_>>();
            candidates.sort_unstable();
            if let Some(&(score, name)) = candidates.first() {
                if score <= 2 && candidates.get(1).is_none_or(|next| next.0 > score) {
                    return Some(crate::diagnostic::Correction {
                        before: safe(field),
                        after: safe(name),
                    });
                }
            }
        }
    }
    None
}

fn smart_help(message: &str) -> String {
    correction(message).map_or_else(
        || suggestion(message).to_owned(),
        |fix| {
            format!(
                "Did you mean `{}`? Replace `{}` with `{}`.",
                fix.after, fix.before, fix.after
            )
        },
    )
}

/// Capture a bounded excerpt around the parser's reported position.
fn diagnostic(
    format: &str,
    message: &str,
    bytes: &[u8],
    path: Option<&Path>,
    location: Option<(usize, usize)>,
) -> io::Error {
    let location = location.filter(|(line, _)| *line > 0);
    let mut excerpt = None;
    let mut caret = None;
    let mut context = Vec::new();
    if let Some((line, column)) = location {
        if let Some(source) = std::str::from_utf8(bytes)
            .ok()
            .and_then(|s| s.lines().nth(line - 1))
        {
            // JSON columns count bytes; YAML columns count characters.
            let index = if format == "JSON" {
                let mut offset = column.saturating_sub(1).min(source.len());
                while !source.is_char_boundary(offset) {
                    offset -= 1;
                }
                source[..offset].chars().count()
            } else {
                column.saturating_sub(1).min(source.chars().count())
            };
            let start = index.saturating_sub(60);
            let prefix = if start > 0 { "…" } else { "" };
            let window: String = source.chars().skip(start).take(120).collect();
            let before: String = source.chars().skip(start).take(index - start).collect();
            caret = Some(UnicodeWidthStr::width(
                format!("{prefix}{}", safe(&before)).as_str(),
            ));
            excerpt = Some(format!("{prefix}{}", safe(&window)));
        }
    }
    // Keep at most two neighboring lines on either side of the error.
    if let (Some((line, _)), Ok(source)) = (location, std::str::from_utf8(bytes)) {
        let first = line.saturating_sub(2).max(1);
        for (index, text) in source
            .lines()
            .enumerate()
            .skip(first - 1)
            .take(line.saturating_add(2) - first + 1)
        {
            let number = index + 1;
            if number != line {
                context.push(crate::diagnostic::SourceLine {
                    number,
                    text: safe(&text.chars().take(120).collect::<String>()),
                });
            }
        }
    }
    io::Error::new(
        io::ErrorKind::InvalidData,
        crate::diagnostic::Diagnostic {
            code: if format == "JSON" { "CFG001" } else { "CFG002" },
            documentation: crate::diagnostic::documentation(if format == "JSON" {
                "CFG001"
            } else {
                "CFG002"
            }),
            title: format!("Invalid {format} configuration"),
            file: path.map_or_else(|| "<stdin>".to_owned(), |p| safe(&p.display().to_string())),
            line: location.map(|(line, _)| line),
            column: location.map(|(_, column)| column),
            excerpt,
            caret,
            context,
            cause: safe(message),
            help: smart_help(message),
            correction: correction(message),
        },
    )
}

/// Explicit extensions select a strict parser; stdin and unknown extensions
/// try JSON first, then YAML. Both deserialize into the same owned Rust type.
pub fn decode<T: DeserializeOwned>(bytes: &[u8], path: Option<&Path>) -> io::Result<T> {
    let extension = path
        .and_then(Path::extension)
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    let json_error = |e: serde_json::Error| {
        diagnostic(
            "JSON",
            &e.to_string(),
            bytes,
            path,
            Some((e.line(), e.column())),
        )
    };
    let yaml_error = |e: serde_yaml_ng::Error| {
        diagnostic(
            "YAML",
            &e.to_string(),
            bytes,
            path,
            e.location().map(|l| (l.line(), l.column())),
        )
    };
    match extension.as_deref() {
        Some("json") => serde_json::from_slice(bytes).map_err(json_error),
        Some("yaml" | "yml") => serde_yaml_ng::from_slice(bytes).map_err(yaml_error),
        _ => match serde_json::from_slice(bytes) {
            Ok(value) => Ok(value),
            Err(json) => serde_yaml_ng::from_slice(bytes).map_err(|yaml| {
                if bytes
                    .iter()
                    .find(|b| !b.is_ascii_whitespace())
                    .is_some_and(|b| matches!(b, b'{' | b'['))
                {
                    json_error(json)
                } else {
                    yaml_error(yaml)
                }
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
        let error = decode::<Value>(b"{\"a\": 1,}", Some(Path::new("broken.json")))
            .unwrap_err()
            .to_string();
        assert!(error.contains("CFG001"));
        assert!(error.contains("broken.json:1:"));
        assert!(error.contains("Remove the comma"));
        assert!(error.contains('^'));
    }

    #[test]
    fn captures_neighboring_source_lines() {
        let error = decode::<Value>(
            b"{\n  \"a\": 1,\n  \"b\": ,\n  \"c\": 3\n}",
            Some(Path::new("context.json")),
        )
        .unwrap_err();
        let diagnostic = error
            .get_ref()
            .unwrap()
            .downcast_ref::<crate::diagnostic::Diagnostic>()
            .unwrap();
        assert_eq!(diagnostic.line, Some(3));
        assert_eq!(
            diagnostic
                .context
                .iter()
                .map(|row| row.number)
                .collect::<Vec<_>>(),
            vec![1, 2, 4, 5]
        );
    }

    #[test]
    fn suggests_unique_close_field() {
        assert_eq!(distance("fulscreen", "fullscreen"), 1);
        assert!(
            smart_help("unknown field `fulscreen`, expected one of `fullscreen`, `title`")
                .contains("Did you mean `fullscreen`")
        );
    }

    #[test]
    fn equivalent_documents() {
        let json_doc: Value = decode(
            br#"{"version":1,"items":[{"label":"GitHub","value":42}]}"#,
            Some(Path::new("menu.json")),
        )
        .unwrap();
        let yaml_doc: Value = decode(
            b"version: 1\nitems:\n  - label: GitHub\n    value: 42\n",
            Some(Path::new("menu.yml")),
        )
        .unwrap();
        assert_eq!(json_doc, yaml_doc);
    }

    #[test]
    fn strict_extension_and_stdin_detection() {
        assert!(decode::<Value>(b"label: GitHub", Some(Path::new("menu.json"))).is_err());
        assert_eq!(
            decode::<Value>(b"label: GitHub", None).unwrap(),
            json!({"label":"GitHub"})
        );
        assert!(decode::<Value>(b"[invalid", None).is_err());
    }
}
