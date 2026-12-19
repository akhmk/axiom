use crate::{platform::Fields, stats::summarize};
use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    io::{self, Error, Read},
    path::Path,
};
#[derive(Clone, Default, Debug, PartialEq)]
pub(crate) struct Run {
    pub meta: Fields,
    pub samples: BTreeMap<String, Vec<u64>>,
    pub status: String,
}
pub(crate) const START: [&str; 3] = ["spawn_ns", "version_ready_ns", "exit_observed_ns"];
const REQUIRED: &[&str] = &[
    "os",
    "os_version",
    "arch",
    "cpu_model",
    "logical_cores",
    "physical_cores",
    "available_memory_bytes",
    "target",
    "profile",
    "rustc",
    "cargo",
    "revision",
    "tree",
    "features",
    "dataset",
    "benchmark",
    "workload",
    "timestamp_unix_s",
    "warmups",
    "iterations",
    "storage",
    "power",
    "thermal",
    "background",
    "virtualization",
    "gpu",
    "display_hz",
    "budget",
    "limitations",
    "cache",
    "timeout_ms",
    "binary_id",
    "lane",
];
pub(crate) fn unit(id: &str) -> Option<&'static str> {
    match id {
        "spawn_ns"
        | "version_ready_ns"
        | "exit_observed_ns"
        | "cpu_ns"
        | "idle_wall_ns"
        | "init_observed_cpu_ns" => Some("ns"),
        "idle_one_core_ppm" | "idle_peak_window_ppm" => Some("ppm-of-one-core"),
        "working_set_bytes"
        | "peak_working_set_bytes"
        | "rss_bytes"
        | "peak_rss_bytes"
        | "private_commit_bytes"
        | "virtual_bytes" => Some("bytes"),
        "threads" | "voluntary_switches" | "involuntary_switches" => Some("count"),
        _ => None,
    }
}
fn token(s: &str) -> bool {
    !s.is_empty() && s.len() <= 400 && s.chars().all(|c| !c.is_control())
}
fn bad() -> Error {
    Error::other("invalid or unsupported benchmark result")
}
impl Run {
    fn check(&self) -> io::Result<()> {
        if !matches!(
            self.status.as_str(),
            "passed" | "failed" | "blocked" | "interrupted"
        ) {
            return Err(bad());
        }
        if REQUIRED.iter().any(|s| !self.meta.contains_key(*s))
            || self.meta.iter().any(|(k, v)| !token(k) || !token(v))
        {
            return Err(bad());
        }
        let iterations = self.meta["iterations"]
            .parse::<usize>()
            .map_err(|_| bad())?;
        if !(1..=1000).contains(&iterations)
            || self.meta["benchmark"] != "cli-v1"
            || self.meta["workload"] != "version+held-resource"
            || self.meta["dataset"] != "empty-v1"
            || self.meta["cache"] != "warm-primed"
            || self.meta["warmups"] != "1"
            || self.meta["timeout_ms"] != "15000"
            || !matches!(self.meta["lane"].as_str(), "uncontrolled" | "controlled")
        {
            return Err(bad());
        }
        for (k, v) in &self.samples {
            if unit(k).is_none()
                || v.is_empty()
                || v.len() > iterations
                || (!START.contains(&k.as_str()) && v.len() != 1)
            {
                return Err(bad());
            }
        }
        if self.status == "passed" {
            if START
                .iter()
                .any(|k| self.samples.get(*k).is_none_or(|v| v.len() != iterations))
            {
                return Err(bad());
            }
            if !self.samples.contains_key("idle_wall_ns")
                || self.samples["idle_wall_ns"][0] == 0
                || !self.samples.contains_key("cpu_ns")
                || !self.samples.contains_key("idle_one_core_ppm")
                || !(self.samples.contains_key("rss_bytes")
                    || self.samples.contains_key("working_set_bytes"))
            {
                return Err(bad());
            }
            for i in 0..iterations {
                if self.samples["spawn_ns"][i] > self.samples["version_ready_ns"][i]
                    || self.samples["version_ready_ns"][i] > self.samples["exit_observed_ns"][i]
                {
                    return Err(bad());
                }
            }
        }
        Ok(())
    }
    pub fn encode(&self) -> io::Result<String> {
        self.check()?;
        let mut s = format!("AXIOM-PERF\t1\nstatus\t{}\n", self.status);
        for (k, v) in &self.meta {
            s.push_str(&format!("meta\t{k}\t{v}\n"));
        }
        for (k, vs) in &self.samples {
            let u = unit(k).ok_or_else(bad)?;
            for v in vs {
                s.push_str(&format!("sample\t{k}\t{u}\t{v}\n"));
            }
            let a = summarize(vs)?;
            let opt = |n: Option<u64>| n.map_or_else(|| "NA".into(), |v| v.to_string());
            s.push_str(&format!(
                "summary\t{k}\t{u}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                a.n,
                a.min,
                a.max,
                a.median,
                opt(a.p95),
                opt(a.p99)
            ));
        }
        Ok(s)
    }
    pub fn parse(s: &str) -> io::Result<Self> {
        if s.len() > 2_000_000 {
            return Err(bad());
        }
        let mut iter = s.lines();
        if iter.next() != Some("AXIOM-PERF\t1") {
            return Err(bad());
        }
        let mut r = Self::default();
        for row in iter {
            let f: Vec<_> = row.split('\t').collect();
            match f.as_slice() {
                ["status", v] if r.status.is_empty() => r.status = (*v).into(),
                ["meta", k, v] if !r.meta.contains_key(*k) => {
                    r.meta.insert((*k).into(), (*v).into());
                }
                ["sample", k, u, v] if unit(k) == Some(*u) => {
                    let a = r.samples.entry((*k).into()).or_default();
                    if a.len() >= 1000 {
                        return Err(bad());
                    }
                    a.push(v.parse().map_err(|_| bad())?);
                }
                ["summary", ..] => (),
                _ => return Err(bad()),
            }
        }
        // A canonical round trip also checks summaries, units, record order and duplicates.
        if r.encode()? != s {
            return Err(bad());
        }
        Ok(r)
    }
    pub fn read(path: &Path) -> io::Result<Self> {
        let mut s = String::new();
        fs::File::open(path)?
            .take(2_000_001)
            .read_to_string(&mut s)?;
        Self::parse(&s)
    }
    pub fn markdown(&self) -> io::Result<String> {
        let mut s = format!(
            "# AXIOM CLI benchmark\n\nExecution: **{}**. Editor budgets: **not measured**.\n\n| Metric | Unit | n | Min | Median | Max | p95 | p99 |\n|---|---|---:|---:|---:|---:|---:|---:|\n",
            self.status
        );
        for (k, vs) in &self.samples {
            let a = summarize(vs)?;
            let opt = |v: Option<u64>| v.map_or_else(|| "n/a".into(), |i| i.to_string());
            writeln!(
                s,
                "| {k} | {} | {} | {} | {} | {} | {} | {} |",
                unit(k).ok_or_else(bad)?,
                a.n,
                a.min,
                a.median,
                a.max,
                opt(a.p95),
                opt(a.p99)
            )
            .map_err(Error::other)?;
        }
        Ok(s)
    }
}
#[derive(Clone, Copy)]
enum Goal {
    Lower,
    Higher,
}
fn delta(base: f64, cand: f64, goal: Goal, abs: f64) -> (Option<f64>, &'static str) {
    let diff = cand - base;
    let rel = (base > 0.).then(|| diff / base * 100.);
    let bad = match goal {
        Goal::Lower => diff,
        Goal::Higher => -diff,
    };
    (
        rel,
        if rel.is_none() {
            "inconclusive"
        } else if bad > abs && bad > base * 0.05 {
            "regression-signal"
        } else if -bad > abs && -bad > base * 0.05 {
            "improvement-signal"
        } else {
            "within-threshold"
        },
    )
}
pub(crate) fn comparison(a: &Run, b: &Run, md: bool) -> io::Result<String> {
    // Never use commit or artifact equality to establish hardware comparability.
    let keys = [
        "benchmark",
        "workload",
        "dataset",
        "os",
        "os_version",
        "arch",
        "cpu_model",
        "logical_cores",
        "physical_cores",
        "target",
        "profile",
        "rustc",
        "cargo",
        "features",
        "cache",
        "warmups",
        "iterations",
        "timeout_ms",
        "storage",
        "power",
        "thermal",
        "background",
        "virtualization",
        "lane",
    ];
    let comparable = a.status == "passed"
        && b.status == "passed"
        && [a, b]
            .iter()
            .all(|r| r.meta["tree"] == "clean" && r.meta["lane"] == "controlled")
        && keys
            .iter()
            .all(|k| a.meta[*k] == b.meta[*k] && a.meta[*k] != "unknown");
    let mut s = if md {
        "| Metric | Unit | Baseline median | Candidate median | Delta | Change % | Classification |\n|---|---|---:|---:|---:|---:|---|\n".to_string()
    } else {
        "AXIOM-COMPARE\t1\nmetric\tunit\tbaseline_median\tcandidate_median\tdelta\tpercent\tclassification\n".into()
    };
    let keys = a
        .samples
        .keys()
        .chain(b.samples.keys())
        .collect::<std::collections::BTreeSet<_>>();
    for k in keys {
        let get = |r: &Run| r.samples.get(k).map(|v| summarize(v)).transpose();
        let (x, y) = (get(a)?, get(b)?);
        let fmt = |v: Option<f64>| v.map_or_else(|| "NA".into(), |n| format!("{n:.3}"));
        let (xv, yv) = (x.as_ref().map(|s| s.median), y.as_ref().map(|s| s.median));
        let d = xv.zip(yv).map(|(b, c)| c - b);
        let u = unit(k).ok_or_else(bad)?;
        let (p, state) = if let (Some(x), Some(y)) = (&x, &y) {
            // All current eligible signals are lower-is-better. Counts and observer intervals are descriptive.
            let (p, signal) = delta(
                x.median,
                y.median,
                Goal::Lower,
                if u == "ns" { 100_000. } else { 1_048_576. },
            );
            (
                p,
                if !comparable || x.n < 100 || y.n < 100 || !START.contains(&k.as_str()) {
                    "inconclusive"
                } else {
                    signal
                },
            )
        } else {
            (None, "not-measured")
        };
        let f = [k.as_str(), u, &fmt(xv), &fmt(yv), &fmt(d), &fmt(p), state];
        if md {
            s.push_str(&format!("| {} |\n", f.join(" | ")));
        } else {
            s.push_str(&f.join("\t"));
            s.push('\n');
        }
    }
    Ok(s)
}
// Direction is explicit even for a future throughput workload; it is never reported as measured.
pub(crate) fn classify(direction: &str, b: &str, c: &str, floor: &str) -> io::Result<&'static str> {
    let parse = |s: &str| {
        s.parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.)
            .ok_or_else(bad)
    };
    let goal = match direction {
        "lower" => Goal::Lower,
        "higher" => Goal::Higher,
        _ => return Err(bad()),
    };
    Ok(delta(parse(b)?, parse(c)?, goal, parse(floor)?).1)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> Run {
        let mut r = Run {
            status: "passed".into(),
            ..Default::default()
        };
        for k in REQUIRED {
            r.meta.insert((*k).into(), "fixed".into());
        }
        for (k, v) in [
            ("iterations", "100"),
            ("tree", "clean"),
            ("lane", "controlled"),
            ("benchmark", "cli-v1"),
            ("workload", "version+held-resource"),
            ("cache", "warm-primed"),
            ("dataset", "empty-v1"),
            ("warmups", "1"),
            ("timeout_ms", "15000"),
        ] {
            r.meta.insert(k.into(), v.into());
        }
        for k in START {
            r.samples.insert(k.into(), vec![1_000_000; 100]);
        }
        for k in ["cpu_ns", "rss_bytes", "idle_one_core_ppm", "idle_wall_ns"] {
            r.samples.insert(k.into(), vec![5]);
        }
        r
    }
    #[test]
    fn roundtrip_and_fail_closed() -> io::Result<()> {
        let mut r = example();
        let s = r.encode()?;
        assert_eq!(Run::parse(&s)?, r);
        assert!(Run::parse(&s.replace("\tns\t", "\tms\t")).is_err());
        assert!(Run::parse(&s.replace("summary", "fake")).is_err());
        r.samples.remove("cpu_ns");
        assert!(r.encode().is_err());
        r.status = "interrupted".into();
        assert!(r.encode().is_ok());
        Ok(())
    }
    #[test]
    fn comparisons() -> io::Result<()> {
        let a = example();
        let mut b = example();
        b.samples
            .insert("exit_observed_ns".into(), vec![2_000_000; 100]);
        assert!(comparison(&a, &b, false)?.contains("100.000\tregression-signal"));
        b.meta.insert("os_version".into(), "different".into());
        assert!(!comparison(&a, &b, true)?.contains("regression-signal"));
        assert_eq!(delta(0., 2., Goal::Lower, 1.).1, "inconclusive");
        assert_eq!(classify("higher", "100", "90", "1")?, "regression-signal");
        Ok(())
    }
}
