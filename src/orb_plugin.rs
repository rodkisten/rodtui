//! Orb Plugin Protocol adapter for the existing RodTUI CLI.

use std::io;

/// Handle reserved protocol operations before normal CLI parsing.
pub fn handle() -> io::Result<bool> {
    Ok(orb_plugin_sdk::handle_manifest::<rodtui::Cli>(
        "rodtui",
        env!("CARGO_PKG_VERSION"),
        "bin/rodtui",
    ))
}
