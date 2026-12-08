//! Regex and case-conversion helpers for RodLang.
//!
//! Regexes use Rust's regex crate: Unicode-aware by default, no look-around or
//! backreferences, and bounded search complexity. Patterns are compiled per
//! call for now; caching is intentionally deferred until repeated-regex
//! workloads justify it.

use crate::eval::{EvalError, Value};
use heck::{ToKebabCase, ToLowerCamelCase, ToPascalCase, ToSnakeCase};
use regex::Regex;
use std::collections::BTreeMap;

const MAX_PATTERN_BYTES: usize = 64 * 1024;

fn compile(name: &str, pattern: &str) -> Result<Regex, EvalError> {
    if pattern.len() > MAX_PATTERN_BYTES {
        return Err(EvalError::InvalidCall(format!(
            "{name}: regex pattern exceeds 64 KiB limit"
        )));
    }
    Regex::new(pattern).map_err(|error| {
        let message = error
            .to_string()
            .lines()
            .last()
            .unwrap_or("invalid regular expression")
            .trim()
            .trim_start_matches("error: ")
            .to_owned();
        EvalError::InvalidCall(format!("{name}: invalid regex: {message}"))
    })
}

pub fn call(name: &str, args: &[Value]) -> Result<Value, EvalError> {
    use Value::*;

    match (name, args) {
        ("test", [String(input), String(pattern)]) => {
            Ok(Bool(compile(name, pattern)?.is_match(input)))
        }
        ("match", [String(input), String(pattern)]) => Ok(compile(name, pattern)?
            .find(input)
            .map(|matched| String(matched.as_str().to_owned()))
            .unwrap_or(Null)),
        ("match_all", [String(input), String(pattern)]) => Ok(Array(
            compile(name, pattern)?
                .find_iter(input)
                .map(|matched| String(matched.as_str().to_owned()))
                .collect(),
        )),
        ("capture", [String(input), String(pattern)]) => {
            let regex = compile(name, pattern)?;
            let Some(captures) = regex.captures(input) else {
                return Ok(Null);
            };

            let mut object = BTreeMap::new();
            for capture_name in regex.capture_names().flatten() {
                let value = captures
                    .name(capture_name)
                    .map(|matched| String(matched.as_str().to_owned()))
                    .unwrap_or(Null);
                object.insert(capture_name.to_owned(), value);
            }
            Ok(Object(object))
        }
        ("regex_replace", [String(input), String(pattern), String(replacement)]) => {
            let regex = compile(name, pattern)?;
            Ok(String(
                regex.replace_all(input, replacement.as_str()).into_owned(),
            ))
        }
        ("regex_split", [String(input), String(pattern)]) => Ok(Array(
            compile(name, pattern)?
                .split(input)
                .map(|part| String(part.to_owned()))
                .collect(),
        )),
        ("snake_case", [String(input)]) => Ok(String(input.to_snake_case())),
        ("camel_case", [String(input)]) => Ok(String(input.to_lower_camel_case())),
        ("pascal_case", [String(input)]) => Ok(String(input.to_pascal_case())),
        ("kebab_case", [String(input)]) => Ok(String(input.to_kebab_case())),
        _ => Err(EvalError::InvalidCall(format!(
            "Invalid arguments for {name}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(value: &str) -> Value {
        Value::String(value.to_owned())
    }

    #[test]
    fn regex_search_and_match_collection() {
        assert_eq!(
            call("test", &[text("rod-42"), text(r"\d+")]),
            Ok(Value::Bool(true))
        );
        assert_eq!(
            call("match", &[text("rod-42"), text(r"\d+")]),
            Ok(text("42"))
        );
        assert_eq!(
            call("match_all", &[text("a1 b22 c333"), text(r"\d+")]),
            Ok(Value::Array(vec![text("1"), text("22"), text("333")]))
        );
        assert_eq!(call("match", &[text("rod"), text(r"\d+")]), Ok(Value::Null));
    }

    #[test]
    fn named_captures_preserve_optional_nulls() {
        let result = call(
            "capture",
            &[
                text("2026-12"),
                text(r"(?<year>\d{4})(?:-(?<month>\d{2}))?"),
            ],
        )
        .unwrap();

        assert_eq!(
            result,
            Value::Object(BTreeMap::from([
                ("month".into(), text("12")),
                ("year".into(), text("2026")),
            ]))
        );

        assert_eq!(
            call(
                "capture",
                &[text("2026"), text(r"(?<year>\d{4})(?:-(?<month>\d{2}))?")]
            ),
            Ok(Value::Object(BTreeMap::from([
                ("month".into(), Value::Null),
                ("year".into(), text("2026")),
            ])))
        );
    }

    #[test]
    fn replacement_split_and_invalid_pattern() {
        assert_eq!(
            call("regex_replace", &[text("a1 b22"), text(r"\d+"), text("#")]),
            Ok(text("a# b#"))
        );
        assert_eq!(
            call("regex_split", &[text("a, b,c"), text(r",\s*")]),
            Ok(Value::Array(vec![text("a"), text("b"), text("c")]))
        );
        assert!(matches!(
            call("test", &[text("x"), text("(")]),
            Err(EvalError::InvalidCall(message)) if message.contains("invalid regex")
        ));
    }

    #[test]
    fn case_conversions_share_word_boundaries() {
        let value = text("XMLHttp request_id");
        assert_eq!(
            call("snake_case", std::slice::from_ref(&value)),
            Ok(text("xml_http_request_id"))
        );
        assert_eq!(
            call("camel_case", std::slice::from_ref(&value)),
            Ok(text("xmlHttpRequestId"))
        );
        assert_eq!(
            call("pascal_case", std::slice::from_ref(&value)),
            Ok(text("XmlHttpRequestId"))
        );
        assert_eq!(
            call("kebab_case", std::slice::from_ref(&value)),
            Ok(text("xml-http-request-id"))
        );
    }
}
