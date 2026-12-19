//! The command-line entry point for the AXIOM engineering preview.

use std::io;
use std::process::ExitCode;

fn main() -> ExitCode {
    let log_level = std::env::var_os("AXIOM_LOG");
    let status = axiom_app::run(
        std::env::args_os().skip(1),
        log_level.as_deref(),
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    );
    #[cfg(feature = "bench-probe")]
    if status == ExitCode::SUCCESS
        && std::env::args_os()
            .skip(1)
            .eq([std::ffi::OsString::from("--version")])
        && std::env::var_os("AXIOM_BENCH_HOLD").as_deref() == Some(std::ffi::OsStr::new("v1"))
    {
        use std::io::{Read, Write};
        // Read one byte or EOF. Parent cancellation closes the private pipe.
        // No GUI, synthetic editor work, polling or background thread.
        if writeln!(io::stdout(), "AXIOM-HOLD-v1")
            .and_then(|()| io::stdout().flush())
            .is_err()
            || io::stdin().lock().read(&mut [0; 1]).is_err()
        {
            return ExitCode::FAILURE;
        }
    }
    status
}
