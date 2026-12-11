//! Orb Plugin Protocol adapter for the existing RodTUI CLI.

use serde_json::json;
use std::io;

/// Handle protocol operations before native argument parsing.
pub fn handle() -> io::Result<bool> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();

    if args.len() == 2 && args[0] == "__orb" && args[1] == "manifest" {
        let mut manifest = orb_plugin_sdk::manifest::<rodtui::Cli>(
            "rodtui",
            env!("CARGO_PKG_VERSION"),
            "bin/rodtui",
        );

        manifest["capabilities"] = json!(["completion"]);

        println!("{manifest}");
        return Ok(true);
    }

    orb_plugin_sdk::completion::handle_completion(
        orb_plugin_sdk::clap_completion::complete::<rodtui::Cli>,
    )
}
