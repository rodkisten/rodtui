//! NDJSON composition engine and document loader for declarative components.
//!
//! Components serialize themselves as single-line JSON (`--emit`) and stream
//! into container commands (`row`, `column`, `block`, `center`, `grid`, `stack`,
//! `split`) via standard input pipes without shell `eval` or arbitrary code
//! execution.

use std::{
    fs,
    io::{self, IsTerminal, Read},
    path::Path,
};

use serde_json::Value;

use crate::{
    config,
    ir::{AppDocument, ComponentSpec, IR_VERSION},
};

const MAX_STREAM_BYTES: u64 = 16 * 1024 * 1024;

/// Parse an NDJSON stream of [`ComponentSpec`] lines with line-numbered errors.
pub fn parse_ndjson(bytes: &[u8]) -> io::Result<Vec<ComponentSpec>> {
    // Enforce the same bound for SDK callers as for CLI readers.
    if bytes.len() as u64 > MAX_STREAM_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "component stream exceeds 16 MiB limit"));
    }
    let text = std::str::from_utf8(bytes).map_err(|err| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("component stream must be valid UTF-8: {err}"),
        )
    })?;
    let mut components = Vec::new();
    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let mut spec: ComponentSpec = serde_json::from_str(line).map_err(|err| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("NDJSON component error at line {line_no}: {err}"),
            )
        })?;
        spec.normalize();
        spec.validate().map_err(|err| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("invalid component at NDJSON line {line_no} ({err})"),
            )
        })?;
        components.push(spec);
    }
    Ok(components)
}

/// Read bounded bytes from a file path or stdin (`-`).
pub fn read_bounded(path: Option<&Path>) -> io::Result<Vec<u8>> {
    let reader: Box<dyn Read> = match path {
        Some(p) if p.as_os_str() != "-" => Box::new(fs::File::open(p).map_err(|err| {
            io::Error::new(
                err.kind(),
                format!("could not read component file {}: {err}", p.display()),
            )
        })?),
        _ => {
            if io::stdin().is_terminal() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "expected JSON or YAML document on stdin",
                ));
            }
            Box::new(io::stdin())
        }
    };
    let mut buf = Vec::new();
    reader.take(MAX_STREAM_BYTES + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > MAX_STREAM_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "input exceeds 16 MiB limit",
        ));
    }
    Ok(buf)
}

/// Read optional NDJSON child components from piped stdin unless `--no-stdin` is set.
pub fn read_stdin_children(no_stdin: bool) -> io::Result<Vec<ComponentSpec>> {
    if no_stdin || io::stdin().is_terminal() {
        return Ok(Vec::new());
    }
    let mut buf = Vec::new();
    io::stdin()
        .take(MAX_STREAM_BYTES + 1)
        .read_to_end(&mut buf)?;
    if buf.len() as u64 > MAX_STREAM_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "component stream exceeds 16 MiB limit",
        ));
    }
    if buf.iter().all(u8::is_ascii_whitespace) {
        return Ok(Vec::new());
    }
    parse_ndjson(&buf)
}

/// Decode a JSON or YAML file/stdin payload into an [`AppDocument`].
/// Accepts either a full [`AppDocument`] (`root`/`layout`) or a standalone [`ComponentSpec`].
pub fn decode_app_document(bytes: &[u8], path: Option<&Path>) -> io::Result<AppDocument> {
    let raw: Value = config::decode(bytes, path)?;
    let is_envelope = raw.as_object().is_some_and(|obj| {
        obj.contains_key("root")
            || (obj.contains_key("layout")
                && !obj.contains_key("type")
                && !obj.contains_key("component"))
    });
    let mut doc = if is_envelope {
        // Support legacy `layout.rs` documents transparently when they use `root.children[].size/node`.
        if is_legacy_layout_shape(&raw) {
            convert_legacy_layout(&raw)?
        } else {
            config::decode::<AppDocument>(bytes, path)?
        }
    } else {
        let mut spec: ComponentSpec = config::decode(bytes, path)?;
        spec.normalize();
        AppDocument::from_component(spec)
    };
    doc.normalize_and_validate()
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    Ok(doc)
}

fn is_legacy_layout_shape(raw: &Value) -> bool {
    let Some(root) = raw.get("root") else {
        return false;
    };
    let Some(kind) = root.get("type").and_then(Value::as_str) else {
        return false;
    };
    // Legacy layout documents put children as `{size: ..., node: ...}` or `panel { child: ... }`.
    if matches!(kind, "panel") && root.get("child").is_some() {
        return true;
    }
    root.get("children")
        .and_then(Value::as_array)
        .is_some_and(|arr| arr.iter().any(|item| item.get("node").is_some()))
}

/// Convert legacy `rodtui layout` JSON/YAML into the unified [`AppDocument`].
pub fn convert_legacy_layout(raw: &Value) -> io::Result<AppDocument> {
    // Legacy actions use a different schema. Reject unsupported migration rather
    // than silently dropping behavior from a working interactive document.
    for field in ["bindings", "actions"] {
        if raw.get(field).is_some_and(|value| match value {
            Value::Array(items) => !items.is_empty(),
            Value::Object(items) => !items.is_empty(),
            Value::Null => false,
            _ => true,
        }) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, format!("legacy {field} cannot yet be migrated; use rodtui layout for this document")));
        }
    }
    let version = raw
        .get("version")
        .and_then(Value::as_u64)
        .unwrap_or(u64::from(IR_VERSION)) as u32;
    if version != IR_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unsupported layout version {version}; expected {IR_VERSION}"),
        ));
    }
    let root_val = raw
        .get("root")
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing root node"))?;
    let root = convert_legacy_node(root_val)?;
    let mut doc = AppDocument::from_component(root);
    if let Some(state) = raw.get("state").and_then(Value::as_object) {
        doc.state = state.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    }
    Ok(doc)
}

fn convert_legacy_node(val: &Value) -> io::Result<ComponentSpec> {
    let obj = val.as_object().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "layout node must be an object")
    })?;
    if obj.get("on").is_some_and(|value| value.as_object().is_none_or(|map| !map.is_empty())) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "legacy local event handlers cannot yet be migrated; use rodtui layout"));
    }
    let kind = obj
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "node missing type"))?;
    let mut spec = ComponentSpec::new(kind);
    if let Some(id) = obj.get("id").and_then(Value::as_str) {
        spec.id = Some(id.to_owned());
    }
    if let Some(gap) = obj.get("gap").and_then(Value::as_u64) {
        spec.layout.gap = Some(gap as u16);
    }
    if let Some(style) = obj.get("style").and_then(Value::as_object) {
        if let Some(fg) = style.get("fg").and_then(Value::as_str) {
            spec.style.fg = Some(fg.to_owned());
        }
        if let Some(bg) = style.get("bg").and_then(Value::as_str) {
            spec.style.bg = Some(bg.to_owned());
        }
        if let Some(bold) = style.get("bold").and_then(Value::as_bool) {
            spec.style.bold = Some(bold);
        }
    }
    if kind == "panel" {
        spec.kind = "block".into();
        if let Some(title) = obj.get("title").and_then(Value::as_str) {
            spec.style.border_title = Some(title.to_owned());
        }
        if let Some(border) = obj.get("border").and_then(Value::as_str) {
            spec.style.border = border.parse().ok();
        } else {
            spec.style.border = Some(crate::style::BorderStyleKind::Plain);
        }
        if let Some(pad) = obj.get("padding").and_then(Value::as_u64) {
            spec.style.padding = Some(crate::style::SpacingSpec::Uniform(pad as u16));
        }
        if let Some(child) = obj.get("child") {
            spec.children.push(convert_legacy_node(child)?);
        }
    } else if let Some(children) = obj.get("children").and_then(Value::as_array) {
        let is_row = kind == "row";
        for entry in children {
            if let Some(node) = entry.get("node") {
                let mut child = convert_legacy_node(node)?;
                if let Some(size) = entry.get("size") {
                    let parsed: crate::ir::SizeConstraint = serde_json::from_value(size.clone())
                        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
                    if is_row {
                        child.layout.width = Some(parsed);
                    } else {
                        child.layout.height = Some(parsed);
                    }
                }
                if let Some(vis) = entry.get("visible") {
                    child.layout.visible = serde_json::from_value(vis.clone()).ok();
                }
                spec.children.push(child);
            } else {
                spec.children.push(convert_legacy_node(entry)?);
            }
        }
    } else {
        for (k, v) in obj {
            if !matches!(k.as_str(), "type" | "id" | "style" | "gap") {
                spec.props.insert(k.clone(), v.clone());
            }
        }
        if let Some(bind) = obj.get("bind").and_then(Value::as_str) {
            spec.state.bind = Some(bind.to_owned());
        }
    }
    spec.normalize();
    Ok(spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ndjson_and_reports_invalid_line_number() {
        let stream = br#"{"type":"text","props":{"content":"Alpha"}}
{"type":"gauge","props":{"value":75}}
"#;
        let nodes = parse_ndjson(stream).unwrap();
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].kind, "text");
        assert_eq!(nodes[1].kind, "gauge");

        let broken = b"{\"type\":\"text\"}\n{\"type\":\"unknown_widget\"}\n";
        let err = parse_ndjson(broken).unwrap_err().to_string();
        assert!(err.contains("line 2"));
        assert!(err.contains("unknown_widget"));
    }

    #[test]
    fn decodes_standalone_component_and_app_envelope() {
        let yaml = b"type: column\nlayout:\n  gap: 1\nchildren:\n  - type: text\n    props:\n      content: Hi\n";
        let doc = decode_app_document(yaml, None).unwrap();
        assert_eq!(doc.root.kind, "column");
        assert_eq!(doc.root.children.len(), 1);
    }

    #[test]
    fn rejects_lossy_legacy_event_migration() {
        let json = br#"{"version":1,"bindings":[{"on":"app.start","actions":[]}],"root":{"type":"row","children":[{"size":{"fixed":1},"node":{"type":"text","text":"Hi"}}]}}"#;
        assert!(decode_app_document(json, None).unwrap_err().to_string().contains("legacy bindings"));
    }

    #[test]
    fn normalized_document_round_trip_preserves_state() {
        let json = br#"{"version":1,"state":{"ready":true},"root":{"type":"text","props":{"content":"Hi"}}}"#;
        let doc = decode_app_document(json, None).unwrap();
        let encoded = serde_json::to_vec(&doc).unwrap();
        assert_eq!(decode_app_document(&encoded, None).unwrap(), doc);
    }

    #[test]
    fn converts_legacy_layout_document() {
        let json = br#"{"version":1,"state":{"ok":true},"root":{"type":"row","gap":1,"children":[{"size":{"percent":30},"node":{"type":"text","text":"Left"}}]}}"#;
        let doc = decode_app_document(json, None).unwrap();
        assert_eq!(doc.root.kind, "row");
        assert_eq!(
            doc.root.children[0].layout.width,
            Some(crate::ir::SizeConstraint::Percent(30))
        );
    }
}
