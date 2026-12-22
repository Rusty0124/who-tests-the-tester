#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    sbfuzz::fuzz_one(data, &[0]);
});
