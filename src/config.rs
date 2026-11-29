//! Shared typed configuration decoding for JSON and YAML.
use serde::de::DeserializeOwned;
use std::{io, path::Path};

/// Explicit extensions select a strict parser; stdin and unknown extensions
/// try JSON first, then YAML. Both deserialize into the same owned Rust type.
pub fn decode<T: DeserializeOwned>(bytes: &[u8], path: Option<&Path>) -> io::Result<T> {
    let extension = path.and_then(Path::extension).and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    let invalid = |message: String| io::Error::new(io::ErrorKind::InvalidData, message);
    match extension.as_deref() {
        Some("json") => serde_json::from_slice(bytes).map_err(|e| invalid(format!("invalid JSON: {e}"))),
        Some("yaml" | "yml") => serde_yaml_ng::from_slice(bytes).map_err(|e| invalid(format!("invalid YAML: {e}"))),
        _ => match serde_json::from_slice(bytes) {
            Ok(value) => Ok(value),
            Err(json) => serde_yaml_ng::from_slice(bytes).map_err(|yaml| invalid(format!("invalid configuration: JSON: {json}; YAML: {yaml}"))),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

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
