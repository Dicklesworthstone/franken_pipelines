#![no_main]

mod ferc_rss_driver;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    ferc_rss_driver::fuzz_one_input(data);
});
