//! Isolated libFuzzer entry point. Copy the differential test beside this file.
#![no_main]
#[allow(dead_code, unused_imports)]
mod differential;

use axiom_core::TextBuffer;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if bytes.len() > 600 {
        return;
    }
    let valid = std::str::from_utf8(bytes).is_ok();
    assert_eq!(TextBuffer::from_bytes(bytes).is_ok(), valid);
    assert_eq!(TextBuffer::from_reader(bytes).is_ok(), valid);
    let ops: Vec<[u8; 6]> = bytes
        .chunks(6)
        .map(|chunk| {
            let mut op = [0; 6];
            op[..chunk.len()].copy_from_slice(chunk);
            op
        })
        .collect();
    if let Err(error) = differential::history(&ops) {
        panic!("{error}");
    }
});
