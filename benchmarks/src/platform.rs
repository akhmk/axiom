use crate::supervise::capture;
use std::{
    collections::BTreeMap,
    io,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};
pub(crate) type Fields = BTreeMap<String, String>;
pub(crate) type Counters = BTreeMap<String, u64>;
fn until() -> Instant {
    Instant::now() + Duration::from_secs(8)
}
#[cfg(windows)]
fn pairs(s: &str) -> Fields {
    s.lines()
        .filter_map(|r| r.trim().split_once('='))
        .filter(|(k, v)| {
            !k.is_empty()
                && !v.is_empty()
                && v.is_ascii()
                && v.len() < 200
                && !v.contains(['\t', '\n', '\r'])
        })
        .map(|(k, v)| (k.into(), v.trim().into()))
        .collect()
}
#[cfg(windows)]
fn powershell() -> Command {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let mut c =
        Command::new(Path::new(&root).join("System32/WindowsPowerShell/v1.0/powershell.exe"));
    c.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"]);
    c
}
pub(crate) fn metadata() -> Fields {
    let mut d = Fields::new();
    for k in [
        "os_version",
        "cpu_model",
        "physical_cores",
        "logical_cores",
        "available_memory_bytes",
        "storage",
        "power",
        "thermal",
        "background",
        "virtualization",
        "display_hz",
        "gpu",
    ] {
        d.insert(k.into(), "unknown".into());
    }
    d.insert("gpu".into(), "not-applicable-headless".into());
    d.insert("display_hz".into(), "not-applicable-headless".into());
    if let Ok(n) = std::thread::available_parallelism() {
        d.insert("logical_cores".into(), n.to_string());
    }
    #[cfg(windows)]
    {
        let mut c = powershell();
        c.arg(r#"$ErrorActionPreference='Stop';$o=Get-CimInstance Win32_OperatingSystem;$p=@(Get-CimInstance Win32_Processor);"os_version=$($o.Version)";"cpu_model=$($p[0].Name.Trim())";"logical_cores=$(($p|Measure-Object NumberOfLogicalProcessors -Sum).Sum)";"physical_cores=$(($p|Measure-Object NumberOfCores -Sum).Sum)";"available_memory_bytes=$([long]$o.FreePhysicalMemory * 1024)""#);
        if let Ok(out) = capture(c, until()) {
            d.extend(pairs(&out));
        }
    }
    #[cfg(target_os = "linux")]
    {
        use std::{collections::BTreeSet, fs};
        if let Ok(s) = fs::read_to_string("/proc/sys/kernel/osrelease") {
            d.insert("os_version".into(), s.trim().into());
        }
        if let Ok(s) = fs::read_to_string("/proc/cpuinfo") {
            let mut physical = BTreeSet::new();
            for block in s.split("\n\n") {
                let kv: Fields = block
                    .lines()
                    .filter_map(|r| r.split_once(':'))
                    .map(|(k, v)| (k.trim().into(), v.trim().into()))
                    .collect();
                if let Some(n) = kv.get("model name") {
                    d.insert("cpu_model".into(), n.clone());
                }
                if let (Some(a), Some(b)) = (kv.get("physical id"), kv.get("core id")) {
                    physical.insert((a.clone(), b.clone()));
                }
            }
            if !physical.is_empty() {
                d.insert("physical_cores".into(), physical.len().to_string());
            }
        }
        if let Ok(s) = fs::read_to_string("/proc/meminfo") {
            if let Some(n) = kib(&s, "MemAvailable:") {
                d.insert("available_memory_bytes".into(), n.to_string());
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        for (k, sys) in [
            ("os_version", "kern.osproductversion"),
            ("cpu_model", "machdep.cpu.brand_string"),
            ("physical_cores", "hw.physicalcpu"),
            ("logical_cores", "hw.logicalcpu"),
        ] {
            let mut c = Command::new("/usr/sbin/sysctl");
            c.args(["-n", sys]);
            if let Ok(s) = capture(c, until()) {
                d.insert(k.into(), s.trim().into());
            }
        }
        let mut c = Command::new("/usr/bin/vm_stat");
        c.env("LC_ALL", "C");
        if let Ok(s) = capture(c, until()) {
            let page = s
                .lines()
                .next()
                .and_then(|r| r.split("page size of ").nth(1))
                .and_then(|t| t.split_whitespace().next())
                .and_then(|t| t.parse::<u64>().ok());
            let n = s
                .lines()
                .find_map(|r| r.strip_prefix("Pages free:"))
                .and_then(|r| r.trim().trim_end_matches('.').parse::<u64>().ok());
            if let Some(bytes) = page.zip(n).and_then(|(p, n)| p.checked_mul(n)) {
                d.insert("available_memory_bytes".into(), bytes.to_string());
                d.insert("memory_definition".into(), "free-pages-only".into());
            }
        }
    }
    d
}
#[cfg(target_os = "linux")]
fn kib(s: &str, key: &str) -> Option<u64> {
    s.lines()
        .find_map(|r| r.strip_prefix(key))?
        .split_whitespace()
        .next()?
        .parse::<u64>()
        .ok()?
        .checked_mul(1024)
}
pub(crate) fn free_disk(dir: &Path) -> io::Result<u64> {
    #[cfg(windows)]
    {
        let mut c = powershell();
        let path = dir.canonicalize()?;
        let letter = match path.components().next() {
            Some(std::path::Component::Prefix(p)) => match p.kind() {
                std::path::Prefix::Disk(d) | std::path::Prefix::VerbatimDisk(d) => char::from(d),
                _ => return Err(io::Error::other("fixture requires local disk")),
            },
            _ => return Err(io::Error::other("disk root missing")),
        };
        c.env("AXIOM_VOLUME",format!("{letter}:")).arg(r#"$ErrorActionPreference='Stop';([IO.DriveInfo]::new($env:AXIOM_VOLUME)).AvailableFreeSpace"#);
        capture(c, until())?
            .trim()
            .parse()
            .map_err(io::Error::other)
    }
    #[cfg(not(windows))]
    {
        let mut c = Command::new("/bin/df");
        c.args(["-Pk"]).arg(dir.canonicalize()?).env("LC_ALL", "C");
        capture(c, until())?
            .lines()
            .last()
            .and_then(|s| s.split_whitespace().nth(3))
            .and_then(|v| v.parse::<u64>().ok())
            .and_then(|v| v.checked_mul(1024))
            .ok_or_else(|| io::Error::other("disk space unavailable"))
    }
}
pub(crate) fn snapshot(pid: u32, end: Instant) -> io::Result<Counters> {
    #[cfg(windows)]
    {
        let mut c = powershell();
        c.env("AXIOM_OBS_PID",pid.to_string()).arg(r#"$ErrorActionPreference='Stop';$p=Get-Process -Id ([int]$env:AXIOM_OBS_PID);$p.Refresh();"working_set_bytes=$($p.WorkingSet64)";"peak_working_set_bytes=$($p.PeakWorkingSet64)";"private_commit_bytes=$($p.PrivateMemorySize64)";"virtual_bytes=$($p.VirtualMemorySize64)";"cpu_ns=$($p.TotalProcessorTime.Ticks * 100)";"threads=$($p.Threads.Count)";"observed_ns=$([long]([Diagnostics.Stopwatch]::GetTimestamp() * (1000000000.0 / [Diagnostics.Stopwatch]::Frequency)))""#);
        pairs(&capture(c, end)?)
            .into_iter()
            .map(|(k, v)| Ok((k, v.parse().map_err(io::Error::other)?)))
            .collect()
    }
    #[cfg(target_os = "linux")]
    {
        use std::fs;
        let mut d = Counters::new();
        let st = fs::read_to_string(format!("/proc/{pid}/status"))?;
        for (k, p) in [
            ("rss_bytes", "VmRSS:"),
            ("peak_rss_bytes", "VmHWM:"),
            ("virtual_bytes", "VmSize:"),
        ] {
            if let Some(v) = kib(&st, p) {
                d.insert(k.into(), v);
            }
        }
        for (k, p) in [
            ("threads", "Threads:"),
            ("voluntary_switches", "voluntary_ctxt_switches:"),
            ("involuntary_switches", "nonvoluntary_ctxt_switches:"),
        ] {
            if let Some(v) = st
                .lines()
                .find_map(|s| s.strip_prefix(p))
                .and_then(|t| t.trim().parse().ok())
            {
                d.insert(k.into(), v);
            }
        }
        let mut cmd = Command::new("/usr/bin/getconf");
        cmd.arg("CLK_TCK");
        let hz = capture(cmd, end)?
            .trim()
            .parse::<u64>()
            .map_err(io::Error::other)?;
        let s = fs::read_to_string(format!("/proc/{pid}/stat"))?;
        let nums = s
            .rsplit_once(')')
            .ok_or_else(|| io::Error::other("bad proc stat"))?
            .1
            .split_whitespace()
            .collect::<Vec<_>>();
        let ticks = |i: usize| nums.get(i).and_then(|v| v.parse::<u64>().ok());
        if let Some(ns) = ticks(11)
            .zip(ticks(12))
            .and_then(|(a, b)| a.checked_add(b))
            .and_then(|t| t.checked_mul(1_000_000_000))
            .and_then(|n| n.checked_div(hz))
        {
            d.insert("cpu_ns".into(), ns);
        }
        Ok(d)
    }
    #[cfg(target_os = "macos")]
    {
        let mut c = Command::new("/bin/ps");
        c.args([
            "-o",
            "rss=",
            "-o",
            "vsz=",
            "-o",
            "time=",
            "-p",
            &pid.to_string(),
        ])
        .env("LC_ALL", "C");
        let out = capture(c, end)?;
        let mut f = out.split_whitespace();
        let mut d = Counters::new();
        for k in ["rss_bytes", "virtual_bytes"] {
            let n = f
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .and_then(|v| v.checked_mul(1024))
                .ok_or_else(|| io::Error::other("invalid ps RSS/VSZ"))?;
            d.insert(k.into(), n);
        }
        let t = f
            .next()
            .ok_or_else(|| io::Error::other("missing cpu time"))?;
        if let Some((m, s)) = t.split_once(':') {
            if let (Ok(m), Ok(s)) = (m.parse::<u64>(), s.parse::<f64>()) {
                if s.is_finite() && (0.0..60.).contains(&s) {
                    d.insert("cpu_ns".into(), (m as f64 * 60e9 + s * 1e9) as u64);
                }
            }
        }
        Ok(d)
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = (pid, end);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "no resource observer",
        ))
    }
}
