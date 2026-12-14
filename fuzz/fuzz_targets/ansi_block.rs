//! A message's `ansi` code block, into the client's reader of its escape sequences.
#![no_main]
#![forbid(unsafe_code)]

libfuzzer_sys::fuzz_target!(|data: &[u8]| chat::fuzz::ansi_block(data));
