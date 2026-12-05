//! Deterministic, transport-independent event evaluation.
use clap::Args;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, VecDeque},
    io,
    path::PathBuf,
};

#[derive(Debug, Args)]
pub struct EventArgs {
    file: PathBuf,
}

// Owned payloads allow queued events to outlive their producers.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Event {
    #[serde(rename = "type")]
    kind: String,
    source: String,
    #[serde(default)]
    payload: Value,
}
// Untagged, single-key maps preserve identical JSON and YAML syntax.
// Reject extra keys rather than silently choosing the first matching action.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(crate) enum Action {
    Set { set: BTreeMap<String, Value> },
    Emit { emit: Event },
    When { when: Condition },
    Show { show: String },
    Hide { hide: String },
    Toggle { toggle: String },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Condition {
    left: Value,
    equals: Value,
    then: Vec<Action>,
    #[serde(default)]
    otherwise: Vec<Action>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Binding {
    pub(crate) on: String,
    pub(crate) source: Option<String>,
    pub(crate) actions: Vec<Action>,
}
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
struct Outcome {
    state: BTreeMap<String, Value>,
    events: Vec<Event>,
}

fn matches(pattern: &str, kind: &str) -> bool {
    pattern == "*"
        || pattern == kind
        || pattern.strip_suffix(".*").is_some_and(|prefix| {
            kind.strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with('.'))
        })
}
fn resolve(value: &Value, event: &Event, state: &BTreeMap<String, Value>) -> io::Result<Value> {
    if let Some(reference) = value.as_str() {
        if reference == "$event.payload" {
            return Ok(event.payload.clone());
        }
        if let Some(path) = reference.strip_prefix("$event.payload.") {
            return lookup(&event.payload, path);
        }
        if reference == "$event.source" {
            return Ok(Value::String(event.source.clone()));
        }
        if let Some(key) = reference.strip_prefix("$state.") {
            return lookup(&serde_json::to_value(state).map_err(io::Error::other)?, key);
        }
    }
    Ok(value.clone())
}
fn lookup(root: &Value, path: &str) -> io::Result<Value> {
    let mut current = root;
    for segment in path.split('.') {
        current = if current.is_array() {
            segment
                .parse::<usize>()
                .ok()
                .and_then(|index| current.get(index))
        } else {
            current.get(segment)
        }
        .ok_or_else(|| io::Error::other(format!("unknown reference {path}")))?;
    }
    Ok(current.clone())
}

/// Dispatch against a snapshot so failed actions never partially mutate the live store.
pub(crate) fn dispatch(
    state: &mut BTreeMap<String, Value>,
    bindings: &[Binding],
    kind: &str,
    source: &str,
    payload: Value,
) -> io::Result<()> {
    let outcome = evaluate(Scenario {
        version: 1,
        state: state.clone(),
        bindings: bindings.to_vec(),
        events: vec![Event {
            kind: kind.into(),
            source: source.into(),
            payload,
        }],
    })?;
    *state = outcome.state;
    Ok(())
}

fn evaluate(scenario: Scenario) -> io::Result<Outcome> {
    if scenario.version != 1 {
        return Err(io::Error::other("expected event scenario version 1"));
    }
    let mut state = scenario.state;
    let mut queue = VecDeque::from(scenario.events);
    let mut events = Vec::new();
    let mut budget = 16384usize;
    while let Some(event) = queue.pop_front() {
        // Bound recursive emissions to prevent infinite event cycles.
        if events.len() >= 1024 {
            return Err(io::Error::other("event budget exceeded"));
        }
        if event.kind.trim().is_empty() || event.source.trim().is_empty() {
            return Err(io::Error::other("event type and source must not be empty"));
        }
        for binding in &scenario.bindings {
            if !matches(&binding.on, &event.kind)
                || binding
                    .source
                    .as_ref()
                    .is_some_and(|source| source != &event.source)
            {
                continue;
            }
            // Borrow actions on a stack to avoid recursive execution.
            let mut pending: Vec<_> = binding.actions.iter().rev().collect();
            while let Some(action) = pending.pop() {
                budget = budget
                    .checked_sub(1)
                    .ok_or_else(|| io::Error::other("action budget exceeded"))?;
                match action {
                    Action::When {
                        when:
                            Condition {
                                left,
                                equals,
                                then,
                                otherwise,
                            },
                    } => {
                        let branch =
                            if resolve(left, &event, &state)? == resolve(equals, &event, &state)? {
                                then
                            } else {
                                otherwise
                            };
                        pending.extend(branch.iter().rev());
                    }
                    Action::Show { show: key }
                    | Action::Hide { hide: key }
                    | Action::Toggle { toggle: key } => {
                        // Visibility actions operate on a top-level boolean store key.
                        if key.trim().is_empty() || key.contains('.') {
                            return Err(io::Error::other(
                                "visibility action requires a top-level state key",
                            ));
                        }
                        let current = match state.get(key) {
                            None => false,
                            Some(value) => value.as_bool().ok_or_else(|| {
                                io::Error::other(format!("visibility key {key:?} must be boolean"))
                            })?,
                        };
                        let value = match action {
                            Action::Show { .. } => true,
                            Action::Hide { .. } => false,
                            _ => !current,
                        };
                        state.insert(key.clone(), Value::Bool(value));
                    }
                    Action::Set { set: values } => {
                        // Resolve every value against the same pre-action state.
                        let patch = values
                            .iter()
                            .map(|(key, value)| Ok((key.clone(), resolve(value, &event, &state)?)))
                            .collect::<io::Result<BTreeMap<_, _>>>()?;
                        state.extend(patch);
                    }
                    Action::Emit { emit: next } => {
                        if queue.len() >= 1024 {
                            return Err(io::Error::other("event queue budget exceeded"));
                        }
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
    println!(
        "{}",
        serde_json::to_string_pretty(&outcome).map_err(io::Error::other)?
    );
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
    #[test]
    fn json_yaml_layout_bindings_match() {
        #[derive(Deserialize)]
        struct Fixture {
            state: BTreeMap<String, Value>,
            bindings: Vec<Binding>,
        }
        let json: Fixture = serde_json::from_str(include_str!(
            "../examples/kitchen-sink/fixtures/event-layout.json"
        ))
        .unwrap();
        let yaml: Fixture = serde_yaml_ng::from_str(include_str!(
            "../examples/kitchen-sink/fixtures/event-layout.yaml"
        ))
        .unwrap();
        for fixture in [json, yaml] {
            let mut state = fixture.state;
            dispatch(
                &mut state,
                &fixture.bindings,
                "widget.change",
                "projects",
                Value::from(1),
            )
            .unwrap();
            assert_eq!(state["status"], "jardim");
            dispatch(
                &mut state,
                &fixture.bindings,
                "widget.change",
                "projects",
                Value::from(0),
            )
            .unwrap();
            assert_eq!(state["status"], "orb");
        }
    }

    #[test]
    fn ambiguous_action_is_rejected() {
        assert!(
            serde_json::from_str::<Action>(r#"{"set":{},"emit":{"type":"x","source":"x"}}"#)
                .is_err()
        );
        assert!(serde_yaml_ng::from_str::<Action>("set: {}\nunknown: true\n").is_err());
    }
}
