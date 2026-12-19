use std::io::{Error, Result};
#[derive(Debug, PartialEq)]
pub(crate) struct Stats {
    pub n: usize,
    pub min: u64,
    pub max: u64,
    pub median: f64,
    pub p95: Option<u64>,
    pub p99: Option<u64>,
}
pub(crate) fn summarize(data: &[u64]) -> Result<Stats> {
    if data.is_empty() {
        return Err(Error::other("empty sample"));
    }
    let mut a = data.to_vec();
    a.sort_unstable();
    let n = a.len();
    let rank = |p: usize| a[n.saturating_mul(p).div_ceil(100) - 1];
    Ok(Stats {
        n,
        min: a[0],
        max: a[n - 1],
        median: a[(n - 1) / 2] as f64 / 2. + a[n / 2] as f64 / 2.,
        p95: (n >= 100).then(|| rank(95)),
        p99: (n >= 1000).then(|| rank(99)),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known() -> Result<()> {
        assert!(summarize(&[]).is_err());
        assert_eq!(summarize(&[9])?.median, 9.);
        let v = (1..=1000).collect::<Vec<_>>();
        let s = summarize(&v)?;
        assert_eq!((s.median, s.p95, s.p99), (500.5, Some(950), Some(990)));
        assert_eq!(summarize(&v[..99])?.p95, None);
        assert_eq!(summarize(&v[..999])?.p99, None);
        Ok(())
    }
}
