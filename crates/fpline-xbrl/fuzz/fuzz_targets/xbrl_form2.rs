#![no_main]

mod xbrl_form2_driver;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    xbrl_form2_driver::fuzz_one_input(data);
});
