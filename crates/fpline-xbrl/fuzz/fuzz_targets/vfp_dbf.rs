#![no_main]

mod vfp_dbf_driver;

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| { vfp_dbf_driver::fuzz_one_input(data); });
