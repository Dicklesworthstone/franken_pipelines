//! Compile and execute the shipped fuzz driver in the ordinary product suite.
//! These deterministic regressions are not a governed fuzz qualification run;
//! registry execution counters and the unpopulated corpus remain unchanged.
#[path = "../fuzz/fuzz_targets/cer_csv_driver.rs"]
mod cer_csv_driver;

#[test]
fn production_cer_fuzz_driver_runs_synthetic_seeds_and_bounded_malformed_bytes() {
    let seeds: [&[u8]; 5] = [
        include_bytes!("../fuzz/corpus/cer_csv/synthetic_daily.csv"),
        include_bytes!("../fuzz/corpus/cer_csv/synthetic_quoted_duplicate.csv"),
        include_bytes!("../fuzz/corpus/cer_csv/synthetic_header_only.csv"),
        include_bytes!("../fuzz/corpus/cer_csv/synthetic_invalid_number.csv"),
        include_bytes!("../fuzz/corpus/cer_csv/synthetic_unterminated_quote.csv"),
    ];
    for seed in seeds {
        cer_csv_driver::fuzz_one_input(seed);
    }
    // A fixed, small byte sequence exercises empty, non-UTF-8, NUL and malformed
    // records without a random dependency or an unbounded smoke workload.
    let mut state = 0xBD05_8CE2_2021_0001_u64;
    for length in 0..128 {
        let mut bytes = Vec::with_capacity(length);
        for _ in 0..length {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            bytes.push((state & 0xff) as u8);
        }
        cer_csv_driver::fuzz_one_input(&bytes);
    }
}
