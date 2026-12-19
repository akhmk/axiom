use crate::{
    platform,
    result::{Run, START},
    supervise::Guard,
};
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Error, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
const SAMPLE: Duration = Duration::from_secs(15);
fn core_ppm(cpu: u64, wall: u64) -> io::Result<u64> {
    cpu.checked_mul(1_000_000)
        .and_then(|v| v.checked_div(wall))
        .ok_or_else(|| Error::other("invalid CPU interval"))
}
fn ns(d: Duration) -> io::Result<u64> {
    u64::try_from(d.as_nanos()).map_err(Error::other)
}
pub(crate) fn sibling() -> io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name(format!("axiom{}", std::env::consts::EXE_SUFFIX)))
}
fn binary_id(p: &Path) -> io::Result<String> {
    let mut f = File::open(p)?;
    let mut b = [0; 8192];
    let mut h = 0xcbf29ce484222325u64;
    loop {
        let n = f.read(&mut b)?;
        if n == 0 {
            break;
        }
        for x in &b[..n] {
            h = (h ^ u64::from(*x)).wrapping_mul(1099511628211);
        }
    }
    Ok(format!("fnv1a64-{h:016x}"))
}
pub(crate) fn initial(p: &Path, n: usize, controlled: bool) -> io::Result<Run> {
    if !(1..=1000).contains(&n) {
        return Err(Error::other("iterations must be 1..1000"));
    }
    let mut meta = platform::metadata();
    let iterations = n.to_string();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(Error::other)?
        .as_secs()
        .to_string();
    let id = binary_id(p)?;
    for (k, v) in [
        ("os", std::env::consts::OS),
        ("arch", std::env::consts::ARCH),
        ("target", env!("BUILD_TARGET")),
        ("profile", env!("PROFILE_NAME")),
        ("rustc", env!("BUILD_RUSTC")),
        ("cargo", env!("BUILD_CARGO")),
        ("revision", env!("BUILD_REV")),
        ("tree", env!("TREE")),
        ("features", "app:bench-probe"),
        ("dataset", "empty-v1"),
        ("benchmark", "cli-v1"),
        ("workload", "version+held-resource"),
        ("timestamp_unix_s", &ts),
        ("iterations", &iterations),
        ("warmups", "1"),
        ("timeout_ms", "15000"),
        ("cache", "warm-primed"),
        ("budget", "not-measured-editor-absent"),
        ("binary_id", &id),
        (
            "lane",
            if controlled {
                "controlled"
            } else {
                "uncontrolled"
            },
        ),
        (
            "limitations",
            "observer IPC and scheduling included; held CLI is not idle editor; one resource observation; no display, children, heap or GPU metrics",
        ),
    ] {
        meta.insert(k.into(), v.into());
    }
    if controlled {
        let mut head = Command::new("git");
        head.args(["rev-parse", "HEAD"]);
        let mut status = Command::new("git");
        status.args(["status", "--porcelain", "--untracked-files=normal"]);
        if meta["tree"] != "clean"
            || crate::supervise::capture(head, Instant::now() + SAMPLE)?.trim() != meta["revision"]
            || !crate::supervise::capture(status, Instant::now() + SAMPLE)?
                .trim()
                .is_empty()
        {
            return Err(Error::other(
                "controlled run requires matching clean build and working revision",
            ));
        }
        for (k, key, choices) in [
            (
                "storage",
                "AXIOM_BENCH_STORAGE",
                &["local-ssd", "local-hdd"][..],
            ),
            (
                "power",
                "AXIOM_BENCH_POWER",
                &["ac-balanced", "ac-performance", "battery-balanced"][..],
            ),
            ("background", "AXIOM_BENCH_BACKGROUND", &["quiet-60s"][..]),
            ("thermal", "AXIOM_BENCH_THERMAL", &["stable-observed"][..]),
            (
                "virtualization",
                "AXIOM_BENCH_MACHINE",
                &["physical", "fixed-vm"][..],
            ),
        ] {
            let v = std::env::var(key)
                .map_err(|_| Error::other("missing controlled-lane declaration"))?;
            if !choices.contains(&v.as_str()) {
                return Err(Error::other("invalid controlled-lane declaration"));
            }
            meta.insert(k.into(), v);
        }
    }
    Ok(Run {
        meta,
        status: "blocked".into(),
        ..Default::default()
    })
}
struct Process {
    guard: Guard,
    rx: mpsc::Receiver<io::Result<Instant>>,
    start: Instant,
    spawn_ns: u64,
}
fn start(p: &Path, held: bool) -> io::Result<Process> {
    let mut cmd = Command::new(p);
    cmd.arg("--version")
        .env("AXIOM_LOG", "off")
        .env_remove("AXIOM_BENCH_HOLD")
        .stderr(Stdio::null())
        .stdout(Stdio::piped());
    if held {
        cmd.env("AXIOM_BENCH_HOLD", "v1").stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    let start = Instant::now();
    let mut guard = Guard(cmd.spawn()?);
    let spawn_ns = ns(start.elapsed())?;
    let pipe = guard
        .0
        .stdout
        .take()
        .ok_or_else(|| Error::other("missing pipe"))?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut rd = BufReader::new(pipe.take(256));
        for expected in [
            Some(concat!("AXIOM ", env!("CARGO_PKG_VERSION"))),
            held.then_some("AXIOM-HOLD-v1"),
        ]
        .into_iter()
        .flatten()
        {
            let mut line = String::new();
            let result=rd.read_line(&mut line).and_then(|_|if line.trim_end_matches(['\r','\n'])==expected{Ok(Instant::now())}else{Err(Error::other("version or opt-in probe marker missing; rebuild with --features bench-probe"))});
            let failed = result.is_err();
            if tx.send(result).is_err() || failed {
                break;
            }
        }
    });
    Ok(Process {
        guard,
        rx,
        start,
        spawn_ns,
    })
}
fn signal(rx: &mpsc::Receiver<io::Result<Instant>>, end: Instant) -> io::Result<Instant> {
    rx.recv_timeout(end.saturating_duration_since(Instant::now()))
        .map_err(|_| Error::new(io::ErrorKind::TimedOut, "startup marker timeout"))?
}
fn startup(p: &Path, end: Instant) -> io::Result<[u64; 3]> {
    let mut s = start(p, false)?;
    let marker = signal(&s.rx, end)?;
    s.guard.finish(end)?;
    Ok([
        s.spawn_ns,
        ns(marker.duration_since(s.start))?,
        ns(s.start.elapsed())?,
    ])
}
pub(crate) fn record(r: &mut Run, p: &Path, n: usize) -> io::Result<()> {
    let total = Instant::now() + Duration::from_secs(90);
    let limit = || total.min(Instant::now() + SAMPLE);
    startup(p, limit())?;
    for _ in 0..n {
        if Instant::now() >= total {
            return Err(Error::other("run deadline"));
        }
        let x = startup(p, limit())?;
        for (k, v) in START.into_iter().zip(x) {
            r.samples.entry(k.into()).or_default().push(v);
        }
    }
    let end = limit();
    let mut s = start(p, true)?;
    signal(&s.rx, end)?;
    signal(&s.rx, end)?;
    let pid = s.guard.0.id();
    let t0 = Instant::now();
    let a = platform::snapshot(pid, end)?;
    let t1 = Instant::now();
    thread::sleep(Duration::from_millis(125));
    let mid0 = Instant::now();
    let m = platform::snapshot(pid, end)?;
    let mid1 = Instant::now();
    thread::sleep(Duration::from_millis(125));
    let t2 = Instant::now();
    let b = platform::snapshot(pid, end)?;
    let t3 = Instant::now();
    let interval = |a: &platform::Counters,
                    b: &platform::Counters,
                    approx: Duration|
     -> io::Result<(u64, u64, u64)> {
        let wall = match (a.get("observed_ns"), b.get("observed_ns")) {
            (Some(x), Some(y)) => y
                .checked_sub(*x)
                .ok_or_else(|| Error::other("observer clock reversed"))?,
            _ => ns(approx)?,
        };
        let cpu = a
            .get("cpu_ns")
            .zip(b.get("cpu_ns"))
            .and_then(|(x, y)| y.checked_sub(*x))
            .ok_or_else(|| Error::other("process CPU counter unavailable or reversed"))?;
        let ppm = core_ppm(cpu, wall)?;
        Ok((wall, cpu, ppm))
    };
    let first = t0 + (t1 - t0) / 2;
    let mid = mid0 + (mid1 - mid0) / 2;
    let last = t2 + (t3 - t2) / 2;
    let (wall, _, ppm) = interval(&a, &b, last - first)?;
    let peak = interval(&a, &m, mid - first)?
        .2
        .max(interval(&m, &b, last - mid)?.2);
    r.samples.insert("idle_peak_window_ppm".into(), vec![peak]);
    if let Some(n) = a.get("cpu_ns") {
        r.samples.insert("init_observed_cpu_ns".into(), vec![*n]);
    }
    for (k, v) in b {
        if k != "observed_ns" {
            r.samples.insert(k, vec![v]);
        }
    }
    r.samples.insert("idle_wall_ns".into(), vec![wall]);
    r.samples.insert("idle_one_core_ppm".into(), vec![ppm]);
    drop(s.guard.0.stdin.take());
    s.guard.finish(end)?;
    r.status = "passed".into();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn converts_cpu_units() -> io::Result<()> {
        assert_eq!(core_ppm(250_000, 1_000_000)?, 250_000);
        assert_eq!(core_ppm(2_000_000, 1_000_000)?, 2_000_000);
        assert_eq!(core_ppm(0, 100)?, 0);
        assert!(core_ppm(0, 0).is_err());
        assert_eq!(ns(Duration::from_micros(1))?, 1000);
        Ok(())
    }
}
