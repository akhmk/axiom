//! Local help, version and diagnostics for the AXIOM engineering preview.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::process::ExitCode;

/// The application version from the workspace's package metadata.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP: &str = "AXIOM — early engineering preview (no editor yet)
Usage: axiom [--help | --version]

  -h, --help     Print help
  -V, --version  Print version";

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Help,
    Version,
}

fn parse(mut args: impl Iterator<Item = OsString>) -> Option<Command> {
    let first = args.next();
    if args.next().is_some() {
        return None;
    }

    match first.as_deref() {
        None => Some(Command::Help),
        Some(arg) if arg == "--help" || arg == "-h" => Some(Command::Help),
        Some(arg) if arg == "--version" || arg == "-V" => Some(Command::Version),
        Some(_) => None,
    }
}

#[derive(Debug, PartialEq, Eq)]
enum LogLevel {
    Off,
    Error,
    Debug,
}

impl LogLevel {
    fn parse(value: Option<&OsStr>) -> Option<Self> {
        match value {
            None => Some(Self::Error),
            Some(level) if level == "off" => Some(Self::Off),
            Some(level) if level == "error" => Some(Self::Error),
            Some(level) if level == "debug" => Some(Self::Debug),
            Some(_) => None,
        }
    }
}

/// Run the process contract without the program name in `args`.
///
/// `log_level` is the optional value of `AXIOM_LOG`. Command output goes to
/// `out`; usage errors and local diagnostics go to `err`. Exit codes are 0
/// for success, 1 for initialization or I/O failure, and 2 for invalid usage.
/// Raw arguments, environment values and OS error messages are not echoed.
///
/// ```
/// use std::process::ExitCode;
///
/// let mut output = Vec::new();
/// let mut errors = Vec::new();
/// assert_eq!(
///     axiom_app::run(["--version".into()], None, &mut output, &mut errors),
///     ExitCode::SUCCESS,
/// );
/// assert!(output.starts_with(b"AXIOM "));
/// assert!(errors.is_empty());
/// ```
pub fn run(
    args: impl IntoIterator<Item = OsString>,
    log_level: Option<&OsStr>,
    out: &mut impl Write,
    err: &mut impl Write,
) -> ExitCode {
    let Some(command) = parse(args.into_iter()) else {
        return if writeln!(err, "AXIOM: invalid arguments. Use --help.").is_ok() {
            ExitCode::from(2)
        } else {
            ExitCode::FAILURE
        };
    };

    let Some(level) = LogLevel::parse(log_level) else {
        return report_failure(err, "AXIOM: AXIOM_LOG must be off, error, or debug.");
    };

    if level == LogLevel::Debug && writeln!(err, "AXIOM [debug] CLI initialized.").is_err() {
        return ExitCode::FAILURE;
    }

    let result = match command {
        Command::Help => writeln!(out, "{HELP}"),
        Command::Version => writeln!(out, "AXIOM {VERSION}"),
    }
    .and_then(|()| out.flush());

    if result.is_err() {
        return if level == LogLevel::Off {
            ExitCode::FAILURE
        } else {
            report_failure(err, "AXIOM: could not write command output.")
        };
    }

    ExitCode::SUCCESS
}

fn report_failure(err: &mut impl Write, message: &str) -> ExitCode {
    if writeln!(err, "{message}").is_err() {
        // No safe alternate diagnostic channel; the failure is still in the exit code.
        return ExitCode::FAILURE;
    }
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    #[test]
    fn argument_cardinality_and_aliases() {
        assert_eq!(parse(std::iter::empty()), Some(Command::Help));
        assert_eq!(parse(["-h".into()].into_iter()), Some(Command::Help));
        assert_eq!(parse(["-V".into()].into_iter()), Some(Command::Version));
        assert_eq!(parse(["--".into()].into_iter()), None);
        assert_eq!(
            parse(["--help".into(), "--version".into()].into_iter()),
            None,
        );
    }

    #[test]
    fn log_level_has_explicit_safe_defaults() {
        assert_eq!(LogLevel::parse(None), Some(LogLevel::Error));
        assert_eq!(
            LogLevel::parse(Some(OsStr::new("off"))),
            Some(LogLevel::Off)
        );
        assert_eq!(
            LogLevel::parse(Some(OsStr::new("debug"))),
            Some(LogLevel::Debug),
        );
        assert_eq!(LogLevel::parse(Some(OsStr::new(""))), None);
    }

    struct FailsFlush;

    impl Write for FailsFlush {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::other("private writer detail"))
        }
    }

    #[test]
    fn output_failure_is_fatal_and_does_not_leak_the_cause() {
        let mut err = Vec::new();
        assert_eq!(
            run(["--version".into()], None, &mut FailsFlush, &mut err),
            ExitCode::FAILURE,
        );
        assert_eq!(err, b"AXIOM: could not write command output.\n");
    }
}
