//! Ordinary bounded regression tests for the shipped fuzz driver. Executing
//! these tests does not populate fuzz qualification receipts or counters.
#[path = "../fuzz/fuzz_targets/ferc_rss_driver.rs"]
mod driver;

#[test]
fn production_rss_driver_replays_source_excerpt_and_adversarial_seeds() {
    for seed in [
        include_bytes!("fixtures/ecollection/rss-2026-12-02-first-item.xml").as_slice(),
        include_bytes!("../fuzz/corpus/ferc_rss/synthetic_valid.xml").as_slice(),
        include_bytes!("../fuzz/corpus/ferc_rss/synthetic_missing_cid.xml").as_slice(),
        include_bytes!("../fuzz/corpus/ferc_rss/synthetic_duplicate_id.xml").as_slice(),
        include_bytes!("../fuzz/corpus/ferc_rss/synthetic_doctype.xml").as_slice(),
        include_bytes!("../fuzz/corpus/ferc_rss/synthetic_unterminated.xml").as_slice(),
    ] {
        driver::fuzz_one_input(seed);
    }
}

#[test]
fn production_rss_driver_handles_bounded_deterministic_malformed_bytes() {
    let mut state = 0x7a91_6e45_c203_8d5bu64;
    for length in 0..128 {
        let mut bytes = Vec::with_capacity(length * 7);
        for _ in 0..length * 7 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            bytes.push(state as u8);
        }
        driver::fuzz_one_input(&bytes);
    }
}
