//! Isolated coverage-guided target. See docs/engineering/CURSOR_ENGINE.md.
#![no_main]
#[allow(dead_code, unused_imports)]
mod cursor_model;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if bytes.len() <= 192 {
        if let Err(error) = cursor_model::scenario(bytes) {
            panic!("{error}");
        }
    }
});
