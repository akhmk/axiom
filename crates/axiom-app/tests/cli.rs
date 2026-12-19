//! Black-box tests for the shipped process and its exit status.

use std::process::{Command, Output};

fn invoke(args: &[&str], log_level: Option<&str>) -> std::io::Result<Output> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_axiom"));
    command.args(args).env_remove("AXIOM_LOG");
    if let Some(value) = log_level {
        command.env("AXIOM_LOG", value);
    }
    command.output()
}

#[test]
fn no_arguments_exits_cleanly_and_prints_the_same_help_as_both_flags()
-> Result<(), Box<dyn std::error::Error>> {
    let default = invoke(&[], None)?;
    assert_eq!(default.status.code(), Some(0));
    assert!(default.stderr.is_empty());
    let help = std::str::from_utf8(&default.stdout)?;
    assert!(help.contains("AXIOM"));
    assert!(help.contains("Usage: axiom"));
    assert!(help.contains("--help"));
    assert!(help.contains("--version"));
    assert!(help.contains("no editor yet"));

    for flag in ["--help", "-h"] {
        let explicit = invoke(&[flag], None)?;
        assert_eq!(explicit.status.code(), Some(0));
        assert_eq!(explicit.stdout, default.stdout);
        assert!(explicit.stderr.is_empty());
    }
    Ok(())
}

#[test]
fn version_reports_package_metadata_and_exits_zero() -> std::io::Result<()> {
    assert_eq!(axiom_app::VERSION, env!("CARGO_PKG_VERSION"));
    let expected = format!("AXIOM {}\n", axiom_app::VERSION);
    for flag in ["--version", "-V"] {
        let result = invoke(&[flag], None)?;
        assert_eq!(result.status.code(), Some(0));
        assert_eq!(result.stdout, expected.as_bytes());
        assert!(result.stderr.is_empty());
    }
    Ok(())
}

#[test]
fn unknown_arguments_and_extra_arguments_are_rejected_without_echo() -> std::io::Result<()> {
    for args in [&["--private-looking-value"][..], &["--version", "-h"]] {
        let result = invoke(args, None)?;
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        assert_eq!(result.stderr, b"AXIOM: invalid arguments. Use --help.\n");
    }
    Ok(())
}

#[test]
fn invalid_initialization_setting_exits_one_without_echo() -> std::io::Result<()> {
    let result = invoke(&["--version"], Some("private-environment-value"))?;
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert_eq!(
        result.stderr,
        b"AXIOM: AXIOM_LOG must be off, error, or debug.\n"
    );
    Ok(())
}

#[test]
fn debug_diagnostics_are_opt_in_and_go_to_stderr() -> std::io::Result<()> {
    let debug = invoke(&["--version"], Some("debug"))?;
    assert_eq!(debug.status.code(), Some(0));
    assert_eq!(debug.stderr, b"AXIOM [debug] CLI initialized.\n");
    let off = invoke(&["--version"], Some("off"))?;
    assert_eq!(off.status.code(), Some(0));
    assert!(off.stderr.is_empty());
    assert_eq!(off.stdout, debug.stdout);
    Ok(())
}
