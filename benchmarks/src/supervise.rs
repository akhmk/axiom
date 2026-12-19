//! Small bounded readers for trusted sibling binaries and fixed platform utilities.
use std::{
    io::{self, Read},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
pub(crate) struct Guard(pub Child);
impl Drop for Guard {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}
impl Guard {
    pub fn finish(&mut self, end: Instant) -> io::Result<()> {
        loop {
            if let Some(status) = self.0.try_wait()? {
                return if status.success() {
                    Ok(())
                } else {
                    Err(io::Error::other("child exited unsuccessfully"))
                };
            }
            if Instant::now() >= end {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "child timed out"));
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
}
pub(crate) fn capture(mut cmd: Command, end: Instant) -> io::Result<String> {
    if Instant::now() >= end {
        return Err(io::Error::other("deadline reached"));
    }
    let mut child = Guard(
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?,
    );
    let pipe = child
        .0
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("missing pipe"))?;
    let (rx_tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = Vec::new();
        let result = pipe.take(32769).read_to_end(&mut buf).and_then(|_| {
            if buf.len() > 32768 {
                Err(io::Error::other("observer output too large"))
            } else {
                String::from_utf8(buf).map_err(io::Error::other)
            }
        });
        let _ = rx_tx.send(result);
    });
    let s = rx
        .recv_timeout(end.saturating_duration_since(Instant::now()))
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "observer timed out"))??;
    child.finish(end)?;
    Ok(s)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sleeping_fixture() {
        if std::env::var_os("AXIOM_TEST_SLEEP").is_some() {
            thread::sleep(Duration::from_secs(5));
        }
    }
    #[test]
    fn timeout_reaps() -> io::Result<()> {
        let mut child = Guard(
            Command::new(std::env::current_exe()?)
                .args(["--exact", "supervise::tests::sleeping_fixture"])
                .env("AXIOM_TEST_SLEEP", "1")
                .stdout(Stdio::null())
                .spawn()?,
        );
        assert_eq!(
            child
                .finish(Instant::now() + Duration::from_millis(20))
                .err()
                .map(|e| e.kind()),
            Some(io::ErrorKind::TimedOut)
        );
        child.0.kill()?;
        child.0.wait()?;
        assert!(child.0.try_wait()?.is_some());
        Ok(())
    }
}
