//! Semantic rendering for evaluated RodLang values.
//!
//! Unlike lexical JSON highlighting, this renderer already knows the runtime
//! value type. Integers and floats may therefore use different styles even
//! though both are syntactically JSON numbers.

use crate::{eval::Value, palette};

fn write_value(
    output: &mut String,
    value: &Value,
    depth: usize,
    compact: bool,
    color: bool,
) -> Result<(), serde_json::Error> {
    match value {
        Value::String(value) => {
            let encoded = serde_json::to_string(value)?;
            palette::paint(output, palette::STRING, &encoded, color);
        }
        Value::Int(value) => palette::paint(output, palette::INT, &value.to_string(), color),
        Value::Float(value) => {
            let encoded = serde_json::to_string(value)?;
            palette::paint(output, palette::FLOAT, &encoded, color);
        }
        Value::Bool(value) => palette::paint(
            output,
            palette::BOOL,
            if *value { "true" } else { "false" },
            color,
        ),
        Value::Null => palette::paint(output, palette::NULL, "null", color),
        Value::Array(items) => {
            palette::paint(output, palette::PUNCTUATION, "[", color);
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    palette::paint(output, palette::PUNCTUATION, ",", color);
                }
                if !compact {
                    output.push('\n');
                    output.push_str(&"  ".repeat(depth + 1));
                }
                write_value(output, item, depth + 1, compact, color)?;
            }
            if !items.is_empty() && !compact {
                output.push('\n');
                output.push_str(&"  ".repeat(depth));
            }
            palette::paint(output, palette::PUNCTUATION, "]", color);
        }
        Value::Object(items) => {
            palette::paint(output, palette::PUNCTUATION, "{", color);
            for (index, (key, value)) in items.iter().enumerate() {
                if index > 0 {
                    palette::paint(output, palette::PUNCTUATION, ",", color);
                }
                if !compact {
                    output.push('\n');
                    output.push_str(&"  ".repeat(depth + 1));
                }
                let encoded = serde_json::to_string(key)?;
                palette::paint(output, palette::PROPERTY, &encoded, color);
                palette::paint(output, palette::PUNCTUATION, ":", color);
                if !compact {
                    output.push(' ');
                }
                write_value(output, value, depth + 1, compact, color)?;
            }
            if !items.is_empty() && !compact {
                output.push('\n');
                output.push_str(&"  ".repeat(depth));
            }
            palette::paint(output, palette::PUNCTUATION, "}", color);
        }
    }
    Ok(())
}

/// Render JSON while preserving machine-readable bytes when color is disabled.
///
/// ANSI is intended only for human-facing terminal output. Callers must disable
/// color for redirected or piped stdout so downstream JSON consumers see clean
/// JSON without escape sequences.
pub fn json(value: &Value, compact: bool, color: bool) -> Result<String, serde_json::Error> {
    if !color {
        return if compact {
            serde_json::to_string(value)
        } else {
            serde_json::to_string_pretty(value)
        };
    }

    let mut output = String::new();
    write_value(&mut output, value, 0, compact, true)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn plain_output_matches_serde_json() {
        let value = Value::Object(BTreeMap::from([
            ("bool".into(), Value::Bool(true)),
            ("float".into(), Value::Float(1.5)),
            ("int".into(), Value::Int(42)),
            ("null".into(), Value::Null),
            ("string".into(), Value::String("Rod".into())),
        ]));
        assert_eq!(
            json(&value, false, false).unwrap(),
            serde_json::to_string_pretty(&value).unwrap()
        );
        assert_eq!(
            json(&value, true, false).unwrap(),
            serde_json::to_string(&value).unwrap()
        );
    }

    #[test]
    fn colored_output_distinguishes_runtime_number_types() {
        let ints = json(&Value::Int(42), true, true).unwrap();
        let floats = json(&Value::Float(42.0), true, true).unwrap();
        assert!(ints.contains("\x1b["));
        assert!(floats.contains("\x1b["));
        assert_ne!(ints, floats);
    }
}
