//! Deterministic, transport-independent event evaluation.
use clap::Args;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::{BTreeMap, VecDeque}, io, path::PathBuf};

#[derive(Debug, Args)]
pub struct EventArgs { file: PathBuf }

// Owned payloads allow queued events to outlive their producers.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    source: String,
    #[serde(default)]
    payload: Value,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action { Set(BTreeMap<String, Value>), Emit(Event) }
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding { on: String, source: Option<String>, actions: Vec<Action> }
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    version: u32,
    #[serde(default)]
    state: BTreeMap<String, Value>,
    bindings: Vec<Binding>,
    events: Vec<Event>,
}
#[derive(Debug, Serialize)]
struct Outcome { state: BTreeMap<String, Value>, events: Vec<Event> }

fn matches(pattern: &str, kind: &str) -> bool {
    pattern == "*" || pattern == kind || pattern.strip_suffix(".*").is_some_and(|prefix| {
        kind.strip_prefix(prefix).is_some_and(|rest| rest.starts_with('.'))
    })
}
fn resolve(value: &Value, event: &Event, state: &BTreeMap<String, Value>) -> io::Result<Value> {
    if let Some(reference) = value.as_str() {
        if reference == "$event.payload" { return Ok(event.payload.clone()); }
        if reference == "$event.source" { return Ok(Value::String(event.source.clone())); }
        if let Some(key) = reference.strip_prefix("$state.") {
            return state.get(key).cloned().ok_or_else(|| io::Error::other(format!("unknown state key {key}")));
        }
    }
    Ok(value.clone())
}
fn evaluate(scenario: Scenario) -> io::Result<Outcome> {
    if scenario.version != 1 { return Err(io::Error::other("expected event scenario version 1")); }
    let mut state = scenario.state;
    let mut queue = VecDeque::from(scenario.events);
    let mut events = Vec::new();
    while let Some(event) = queue.pop_front() {
        // Bound recursive emissions to prevent infinite event cycles.
        if events.len() >= 1024 { return Err(io::Error::other("event budget exceeded")); }
        if event.kind.trim().is_empty() || event.source.trim().is_empty() {
            return Err(io::Error::other("event type and source must not be empty"));
        }
        for binding in &scenario.bindings {
            if !matches(&binding.on, &event.kind) || binding.source.as_ref().is_some_and(|source| source != &event.source) { continue; }
            for action in &binding.actions {
                match action {
                    Action::Set(values) => {
                        // Resolve every value against the same pre-action state.
                        let patch = values.iter().map(|(key, value)| Ok((key.clone(), resolve(value, &event, &state)?))).collect::<io::Result<BTreeMap<_, _>>>()?;
                        state.extend(patch);
                    }
                    Action::Emit(next) => {
                        if queue.len() >= 1024 { return Err(io::Error::other("event queue budget exceeded")); }
                        let mut next = next.clone();
                        next.payload = resolve(&next.payload, &event, &state)?;
                        queue.push_back(next);
                    }
                }
            }
        }
        events.push(event);
    }
    Ok(Outcome { state, events })
}
pub fn run(args: &EventArgs) -> io::Result<i32> {
    let bytes = crate::catalog::read_source(&args.file)?;
    let scenario = crate::config::decode(&bytes, Some(&args.file))?;
    let outcome = evaluate(scenario)?;
    println!("{}", serde_json::to_string_pretty(&outcome).map_err(io::Error::other)?);
    Ok(0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn namespace_matching() {
        assert!(matches("build.*", "build.done"));
        assert!(!matches("build.*", "builder.done"));
    }
    #[test]
    fn state_and_emission() {
        let scenario = serde_json::from_value(serde_json::json!({
            "version":1,"bindings":[{"on":"build.done","actions":[{"set":{"result":"$event.payload"}},{"emit":{"type":"ui.ready","source":"runtime","payload":"$state.result"}}]}],
            "events":[{"type":"build.done","source":"orb","payload":42}]
        })).unwrap();
        let outcome = evaluate(scenario).unwrap();
        assert_eq!(outcome.state["result"], 42);
        assert_eq!(outcome.events[1].payload, 42);
    }
}
