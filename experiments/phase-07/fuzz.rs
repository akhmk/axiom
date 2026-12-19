//! Isolated target. See the command engine reproduction notes.
#![no_main]
#[allow(dead_code, unused_imports)]
mod command_model;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if bytes.len() <= 192 {
        if let Err(error) = command_model::scenario(bytes) {
            panic!("{error}");
        }
    }
});
