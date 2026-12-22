#![no_main]

mod trench_m1_codec_driver;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    trench_m1_codec_driver::fuzz_one_input(data);
});
