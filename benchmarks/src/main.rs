//! Local AXIOM performance tools. See docs/engineering/BENCHMARKING.md.
#[cfg(feature = "buffer")]
mod buffer;
#[cfg(feature = "buffer")]
mod command;
#[cfg(feature = "buffer")]
mod cursor;
mod fixture;
#[cfg(feature = "buffer")]
mod history;
mod measure;
mod platform;
mod result;
#[cfg(feature = "buffer")]
mod runtime;
mod stats;
mod supervise;
#[cfg(feature = "buffer")]
mod workspace;
use result::Run;
use std::{
    env,
    fs::File,
    io::{self, Error, Seek, SeekFrom, Write},
    path::Path,
    process::ExitCode,
};
const HELP: &str = "axiom-bench run OUT.tsv N [controlled]\naxiom-bench validate RESULT.tsv\naxiom-bench report RESULT.tsv\naxiom-bench baseline IN.tsv NEW.tsv\naxiom-bench compare BASE.tsv CANDIDATE.tsv [markdown]\naxiom-bench fixture KIND BYTES_OR_FILE_COUNT SEED NEW_PATH [stress]\naxiom-bench classify lower|higher BASE CANDIDATE ABSOLUTE_FLOOR";
fn invalid() -> Error {
    Error::new(io::ErrorKind::InvalidInput, "invalid arguments; see --help")
}
fn run(args: &[String]) -> io::Result<()> {
    let s: Vec<_> = args.iter().map(String::as_str).collect();
    match s.as_slice() {
        ["--help"] | ["-h"] | [] => {
            println!("{HELP}");
            #[cfg(feature = "buffer")]
            println!(
                "axiom-bench buffer [stress|memory|smoke]\naxiom-bench cursor [smoke|stress]\naxiom-bench command [smoke|stress]\naxiom-bench history [smoke|stress|million]\naxiom-bench workspace [smoke|stress|trees]\naxiom-bench runtime [smoke|stress]"
            );
        }
        #[cfg(feature = "buffer")]
        ["buffer"] => buffer::run("standard")?,
        #[cfg(feature = "buffer")]
        ["buffer", mode @ ("stress" | "memory" | "smoke")] => buffer::run(mode)?,
        #[cfg(feature = "buffer")]
        ["cursor"] => cursor::run("standard")?,
        #[cfg(feature = "buffer")]
        ["cursor", mode @ ("stress" | "smoke")] => cursor::run(mode)?,
        #[cfg(feature = "buffer")]
        ["command"] => command::run("standard")?,
        #[cfg(feature = "buffer")]
        ["command", mode @ ("stress" | "smoke")] => command::run(mode)?,
        #[cfg(feature = "buffer")]
        ["history"] => history::run("standard")?,
        #[cfg(feature = "buffer")]
        ["workspace"] => workspace::run("standard")?,
        #[cfg(feature = "buffer")]
        ["runtime"] => runtime::run("standard")?,
        #[cfg(feature = "buffer")]
        ["runtime", mode @ ("smoke" | "stress")] => runtime::run(mode)?,
        #[cfg(feature = "buffer")]
        ["workspace", mode @ ("stress" | "smoke" | "trees")] => workspace::run(mode)?,
        #[cfg(feature = "buffer")]
        ["history", mode @ ("stress" | "smoke" | "million")] => history::run(mode)?,
        ["run", out, n] | ["run", out, n, "controlled"] => {
            let n: usize = n.parse().map_err(|_| invalid())?;
            if !(1..=1000).contains(&n) {
                return Err(invalid());
            }
            let exe = measure::sibling()?;
            let mut r = measure::initial(&exe, n, s.len() == 4)?;
            let mut f = File::create_new(out)?;
            r.status = "interrupted".into();
            f.write_all(r.encode()?.as_bytes())?;
            f.sync_all()?;
            let outcome = measure::record(&mut r, &exe, n);
            if outcome.is_err() {
                r.status = "failed".into();
            }
            let result = r.encode()?;
            f.seek(SeekFrom::Start(0))?;
            f.write_all(result.as_bytes())?;
            f.set_len(result.len() as u64)?;
            f.sync_all()?;
            outcome?;
            print!("{}", r.markdown()?);
        }
        ["validate", p] => {
            let r = Run::read(Path::new(p))?;
            println!("valid v1; execution: {}", r.status);
            if r.status != "passed" {
                return Err(Error::other("execution was not successful"));
            }
        }
        ["report", p] => print!("{}", Run::read(Path::new(p))?.markdown()?),
        ["baseline", p, out] => {
            let r = Run::read(Path::new(p))?;
            if r.status != "passed" {
                return Err(Error::other("cannot baseline unsuccessful run"));
            }
            let mut f = File::create_new(out)?;
            f.write_all(r.encode()?.as_bytes())?;
            f.sync_all()?;
        }
        ["compare", a, b] | ["compare", a, b, "markdown"] => print!(
            "{}",
            result::comparison(
                &Run::read(Path::new(a))?,
                &Run::read(Path::new(b))?,
                s.len() == 4
            )?
        ),
        ["fixture", kind, size, seed, p] | ["fixture", kind, size, seed, p, "stress"] => {
            fixture::generate(
                kind,
                size.parse().map_err(|_| invalid())?,
                seed.parse().map_err(|_| invalid())?,
                Path::new(p),
                s.len() == 6,
            )?
        }
        ["classify", d, b, c, abs] => println!("{}", result::classify(d, b, c, abs)?),
        _ => return Err(invalid()),
    }
    Ok(())
}
fn main() -> ExitCode {
    let args = env::args_os()
        .skip(1)
        .map(|s| s.into_string().map_err(|_| invalid()))
        .collect::<io::Result<Vec<_>>>();
    match args.and_then(|a| run(&a)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("axiom-bench: {e}");
            ExitCode::FAILURE
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bad_configuration() {
        for v in [
            ["run", "unused", "0"],
            ["run", "unused", "1001"],
            ["run", "unused", "NaN"],
            ["not", "a", "command"],
        ] {
            assert!(run(&v.map(str::to_owned)).is_err());
        }
    }
}
