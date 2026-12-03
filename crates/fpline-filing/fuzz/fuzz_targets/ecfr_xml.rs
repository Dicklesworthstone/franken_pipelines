#![no_main]

mod ecfr_xml_driver;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    ecfr_xml_driver::fuzz_one_input(data);
});
