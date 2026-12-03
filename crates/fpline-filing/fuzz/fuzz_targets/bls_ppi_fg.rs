#![no_main]

mod bls_ppi_fg_driver;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    bls_ppi_fg_driver::fuzz_one_input(data);
});
