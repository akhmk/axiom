//! Black-box tests for the shipped process and its exit status.

use std::process::{Command, Output};

fn invoke(args: &[&str], log_level: Option<&str>) -> std::io::Result<Output> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_axiom"));
    command
        .args(args)
        .env_remove("AXIOM_LOG")
        .env_remove("AXIOM_BENCH_HOLD");
    if let Some(value) = log_level {
        command.env("AXIOM_LOG", value);
    }
    command.output()
}

#[cfg(feature = "bench-probe")]
#[test]
fn probe_exits_on_pipe_eof() -> std::io::Result<()> {
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_axiom"))
        .arg("--version")
        .env("AXIOM_BENCH_HOLD", "v1")
        .env_remove("AXIOM_LOG")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    drop(child.stdin.take());
    let end = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while child.try_wait()?.is_none() {
        if std::time::Instant::now() >= end {
            child.kill()?;
            child.wait()?;
            return Err(std::io::Error::other("held child did not cancel on EOF"));
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let out = child.wait_with_output()?;
    assert!(out.status.success());
    assert_eq!(
        out.stdout,
        format!("AXIOM {}\nAXIOM-HOLD-v1\n", axiom_app::VERSION).as_bytes()
    );
    Ok(())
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
