//! rodtui: standalone CLI entrypoint backed by the public `rodtui` library crate.

fn main() {
    // Keep diagnostics on stderr and reserve stdout for selected data.
    let exit_code = match rodtui::run_cli() {
        Ok(exit_code) => exit_code,
        Err(error) => {
            eprintln!("{}", rodtui::diagnostic::report(&error));
            2
        }
    };
    if exit_code != 0 {
        std::process::exit(exit_code);
    }
}
