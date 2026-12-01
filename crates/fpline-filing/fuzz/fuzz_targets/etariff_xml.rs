#![no_main]

mod etariff_xml_driver;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    etariff_xml_driver::fuzz_one_input(data);
});
