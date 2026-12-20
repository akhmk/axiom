use super::*;
use axiom_core::{
    command::{Arg, Budget, Call, Source},
    history::Input,
};
use proptest::{
    prelude::*,
    test_runner::{Config, RngSeed, TestRunner},
};
const PRIV: Privacy = Privacy {
    enabled: true,
    private: true,
    history: true,
    bytes: 4 << 20,
};
const G: Grant = Grant {
    source: Source::Keyboard,
    access: Access {
        read: true,
        write: true,
        interact: true,
        disabled: false,
        read_only: false,
    },
    destructive: false,
    basic_metadata: true,
};
#[test]
fn partial_writes_and_late_faults() -> Result<()> {
    struct Sink {
        bytes: Vec<u8>,
        limit: usize,
        interrupted: bool,
        fail_flush: bool,
    }
    impl Write for Sink {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            if !std::mem::replace(&mut self.interrupted, true) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            if self.bytes.len() >= self.limit {
                return Err(io::ErrorKind::StorageFull.into());
            }
            let n = b.len().min(3).min(self.limit - self.bytes.len());
            self.bytes.extend_from_slice(&b[..n]);
            Ok(n)
        }
        fn flush(&mut self) -> io::Result<()> {
            if self.fail_flush {
                Err(io::ErrorKind::PermissionDenied.into())
            } else {
                Ok(())
            }
        }
    }
    for i in 0..=32 {
        let mut sink = Sink {
            bytes: vec![],
            limit: i,
            interrupted: false,
            fail_flush: i == 30,
        };
        let r = write_image(&mut sink, &[0; 24], b"abcdef", |f, n| {
            assert_eq!(n as usize, f.bytes.len());
            if i == 31 {
                Err(io::ErrorKind::StorageFull.into())
            } else {
                Ok(())
            }
        });
        assert_eq!(r.is_ok(), i == 32);
    }
    Ok(())
}
fn schedule(r: &Registry, ops: &[bool]) -> Result<Vec<u8>> {
    let mut w = Workspace::new(r, 9);
    let id = w.new_document(G, 0)?;
    let mut expected = 0;
    for (ms, undo) in ops.iter().enumerate() {
        let doc = w.get(id)?;
        let i = Input {
            base: doc.t.view(ViewId(1))?.stamp(),
            view: ViewId(1),
            source: G.source,
            millis: ms as u64,
        };
        let call = if *undo && expected > 0 {
            expected -= 1;
            Call::new("editor.history.undo")
        } else {
            expected += 1;
            Call {
                arg: Arg::Text("я!"),
                ..Call::new("editor.text.insert")
            }
        };
        w.execute(id, i, call, &Budget::default())?;
        assert_eq!(w.get(id)?.t.snapshot().len_bytes(), expected * 3);
    }
    let data = serialize(&Capture::new(&w, PRIV)?, 20, false)?;
    let (out, issues) = restore(&data, r, 9, PRIV, |_| false)?;
    assert!(issues.is_empty() && out.get(id)?.dirty() && out.active == Some(id));
    assert!(out.get(id)?.t.snapshot().same_text(w.get(id)?.t.snapshot()));
    assert_eq!(out.get(id)?.t.current(), w.get(id)?.t.current());
    assert!(restore(&data, r, 10, PRIV, |_| false).is_err());
    Ok(data)
}
proptest! {
    #![proptest_config(Config{cases:128,rng_seed:RngSeed::Fixed(9090),..Config::default()})]
    #[test]
    fn session_graph_round_trip(ops in prop::collection::vec(any::<bool>(),0..33)){
        let r=Registry::with_workspace().map_err(|_|TestCaseError::fail("registry"))?;
        let data=schedule(&r,&ops)?;
        prop_assert!(restore(&data[..data.len()-1],&r,9,PRIV,|_|false).is_err());
    }
}
#[test]
#[ignore = "bounded release parser campaign"]
fn fuzz_session() -> Result<()> {
    let registry = Registry::with_workspace().map_err(|_| Error::Config)?;
    let seed = schedule(&registry, &[false, false, true])?;
    let mut runner = TestRunner::new(Config {
        cases: 10000,
        rng_seed: RngSeed::Fixed(9011),
        failure_persistence: None,
        ..Config::default()
    });
    let result = runner.run(&prop::collection::vec(any::<u8>(), 1..256), |input| {
        let mut data = seed.clone();
        let i = (input[0] as usize * 7) % data.len();
        let n = input.len().min(data.len() - i);
        data[i..i + n].copy_from_slice(&input[..n]);
        let _ = restore(&data, &registry, 9, PRIV, |_| false);
        let _ = decode(&input, None);
        let s = String::from_utf8_lossy(&input);
        let _ = Manifest::parse(&format!("AXIOM1\n0\t{s}"));
        let _ = Rules::parse(&s);
        let mut watcher = Watcher::default();
        watcher.hint(Route(Root(1), PathBuf::from(s.as_ref())), 100);
        let _ = watcher.drain(150);
        Ok(())
    });
    if let Err(failure) = result {
        panic!("seed 9011: {failure}")
    }
    Ok(())
}
