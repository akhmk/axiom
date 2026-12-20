//! Bounded standalone target. See HISTORY.md.
#![no_main]
#[allow(dead_code, unused_imports)]
mod history_model;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.len() <= 48 {
        if let Err(error) = history_model::scenario(data).and_then(|_| history_model::hostile(data))
        {
            panic!("{error}");
        }
    }
});
