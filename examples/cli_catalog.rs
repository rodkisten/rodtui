//! Export the public Clap command tree for generated documentation.
use clap::{Arg, Command, CommandFactory};
use serde_json::{json, Value};

/// Extract argument metadata without guessing Rust value types.
fn argument(arg: &Arg) -> Value {
    json!({
        "id": arg.get_id().as_str(),
        "long": arg.get_long(),
        "short": arg.get_short(),
        "index": arg.get_index(),
        "required": arg.is_required_set(),
        "action": format!("{:?}", arg.get_action()),
        "help": arg.get_help().map(ToString::to_string),
        "long_help": arg.get_long_help().map(ToString::to_string),
        "aliases": arg.get_visible_aliases(),
        "defaults": arg.get_default_values().iter().map(|v| v.to_string_lossy()).collect::<Vec<_>>(),
        "possible_values": arg.get_possible_values().iter().filter(|v| !v.is_hide_set()).map(|v| v.get_name()).collect::<Vec<_>>(),
        "arity": arg.get_num_args().map(|r| json!({"min": r.min_values(), "max": r.max_values()})),
    })
}

/// Walk public commands recursively, retaining their full invocation paths.
fn command(node: &Command, parent: &[String]) -> Value {
    let mut path = parent.to_vec();
    path.push(node.get_name().to_owned());
    json!({
        "path": path,
        "about": node.get_about().map(ToString::to_string),
        "long_about": node.get_long_about().map(ToString::to_string),
        "aliases": node.get_visible_aliases().collect::<Vec<_>>(),
        "arguments": node.get_arguments().filter(|a| !a.is_hide_set()).map(argument).collect::<Vec<_>>(),
        "commands": node.get_subcommands().filter(|c| !c.is_hide_set()).map(|c| command(c, &path)).collect::<Vec<_>>(),
    })
}

fn main() {
    let mut root = rodtui::Cli::command();
    root.build();
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "version": 1,
            "command": command(&root, &[]),
        }))
        .expect("serializable CLI catalog")
    );
}
