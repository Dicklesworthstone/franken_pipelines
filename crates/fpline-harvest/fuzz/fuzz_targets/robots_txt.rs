#![no_main]

mod robots_txt_driver;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    robots_txt_driver::fuzz_one_input(data);
});
