#![no_main]

mod allocation_codec_driver;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    allocation_codec_driver::fuzz_one_input(data);
});
