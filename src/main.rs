//! rodtui: standalone CLI entrypoint backed by the public `rodtui` library crate.

mod orb_plugin;

fn main() {
    match orb_plugin::handle() {
        Ok(true) => return,
        Ok(false) => {}
        Err(error) => {
            eprintln!("rodtui: {error}");
            std::process::exit(2);
        }
    }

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
