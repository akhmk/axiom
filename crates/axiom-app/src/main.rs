//! The command-line entry point for the AXIOM engineering preview.

use std::io;
use std::process::ExitCode;

fn main() -> ExitCode {
    let log_level = std::env::var_os("AXIOM_LOG");
    axiom_app::run(
        std::env::args_os().skip(1),
        log_level.as_deref(),
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    )
}
