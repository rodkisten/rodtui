//! Semantic rendering for evaluated RodLang values.
//!
//! Unlike lexical JSON highlighting, this renderer already knows the runtime
//! value type. Integers and floats may therefore use different styles even
//! though both are syntactically JSON numbers.

use crate::eval::Value;
use anstyle::{RgbColor, Style};

const STRING: Style = RgbColor(134, 239, 172).on_default();
const INT: Style = RgbColor(251, 146, 60).on_default();
const FLOAT: Style = RgbColor(250, 204, 21).on_default();
const BOOL: Style = RgbColor(192, 132, 252).on_default();
const NULL: Style = RgbColor(156, 163, 175).on_default();
const KEY: Style = RgbColor(125, 211, 252).on_default();
const PUNCTUATION: Style = RgbColor(203, 213, 225).on_default();

fn styled(output: &mut String, style: Style, text: &str, color: bool) {
    if color {
        output.push_str(&format!("{style}{text}{style:#}"));
    } else {
        output.push_str(text);
    }
}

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
            styled(output, STRING, &encoded, color);
        }
        Value::Int(value) => styled(output, INT, &value.to_string(), color),
        Value::Float(value) => {
            let encoded = serde_json::to_string(value)?;
            styled(output, FLOAT, &encoded, color);
        }
        Value::Bool(value) => styled(output, BOOL, if *value { "true" } else { "false" }, color),
        Value::Null => styled(output, NULL, "null", color),
        Value::Array(items) => {
            styled(output, PUNCTUATION, "[", color);
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    styled(output, PUNCTUATION, ",", color);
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
            styled(output, PUNCTUATION, "]", color);
        }
        Value::Object(items) => {
            styled(output, PUNCTUATION, "{", color);
            for (index, (key, value)) in items.iter().enumerate() {
                if index > 0 {
                    styled(output, PUNCTUATION, ",", color);
                }
                if !compact {
                    output.push('\n');
                    output.push_str(&"  ".repeat(depth + 1));
                }
                let encoded = serde_json::to_string(key)?;
                styled(output, KEY, &encoded, color);
                styled(output, PUNCTUATION, ":", color);
                if !compact {
                    output.push(' ');
                }
                write_value(output, value, depth + 1, compact, color)?;
            }
            if !items.is_empty() && !compact {
                output.push('\n');
                output.push_str(&"  ".repeat(depth));
            }
            styled(output, PUNCTUATION, "}", color);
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
        return if compact { serde_json::to_string(value) } else { serde_json::to_string_pretty(value) };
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
        assert_eq!(json(&value, false, false).unwrap(), serde_json::to_string_pretty(&value).unwrap());
        assert_eq!(json(&value, true, false).unwrap(), serde_json::to_string(&value).unwrap());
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
