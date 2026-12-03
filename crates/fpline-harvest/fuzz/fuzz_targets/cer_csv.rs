#![no_main]

mod cer_csv_driver;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    cer_csv_driver::fuzz_one_input(data);
});
