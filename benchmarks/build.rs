//! Embed build provenance, not user paths or environment contents.
use std::{env, path::Path, process::Command};
fn line(tool: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(tool).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
fn main() {
    let profile = env::var("OUT_DIR").ok().and_then(|p| {
        Path::new(&p)
            .ancestors()
            .find(|a| a.file_name().is_some_and(|n| n == "build"))?
            .parent()?
            .file_name()?
            .to_str()
            .map(str::to_owned)
    });
    // Track both ordinary refs and packed refs, including linked worktrees.
    for name in ["HEAD", "packed-refs"]
        .into_iter()
        .map(str::to_owned)
        .chain(line("git", &["symbolic-ref", "-q", "HEAD"]))
    {
        if let Some(p) = line("git", &["rev-parse", "--git-path", &name]) {
            println!("cargo:rerun-if-changed={p}");
        }
    }
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../crates/axiom-app/src");
    println!("cargo:rerun-if-changed=../crates/axiom-core/src");
    for (k, v) in [
        ("PROFILE_NAME", profile),
        ("BUILD_TARGET", env::var("TARGET").ok()),
        (
            "BUILD_RUSTC",
            env::var("RUSTC")
                .ok()
                .and_then(|s| line(&s, &["--version"])),
        ),
        (
            "BUILD_CARGO",
            env::var("CARGO")
                .ok()
                .and_then(|s| line(&s, &["--version"])),
        ),
        ("BUILD_REV", line("git", &["rev-parse", "HEAD"])),
        (
            "TREE",
            line(
                "git",
                &["status", "--porcelain", "--untracked-files=normal"],
            )
            .map(|s| {
                if s.is_empty() {
                    "clean".into()
                } else {
                    "dirty".into()
                }
            }),
        ),
    ] {
        println!("cargo:rustc-env={k}={}", v.as_deref().unwrap_or("unknown"));
    }
}
