//! Reproducible public lab draws (ADR-RNG-01). There is no secret stream.
use fpline_core::hash::derive_key;
use std::collections::BTreeSet;

pub const COUNT: u64 = 10_000;

fn philox(mut counter: [u32; 4], mut key: [u32; 2]) -> [u32; 4] {
    for _ in 0..10 {
        let a = u64::from(counter[0]) * 0xd251_1f53;
        let b = u64::from(counter[2]) * 0xcd9e_8d57;
        counter = [
            (b >> 32) as u32 ^ counter[1] ^ key[0],
            b as u32,
            (a >> 32) as u32 ^ counter[3] ^ key[1],
            a as u32,
        ];
        key[0] = key[0].wrapping_add(0x9e37_79b9);
        key[1] = key[1].wrapping_add(0xbb67_ae85);
    }
    counter
}

pub(super) struct Draw([u32; 2]);

impl Draw {
    pub(super) fn new(seed: u64) -> Self {
        let bytes = derive_key("franken_pipelines.gate-cap-02.lab.sequence.v1", &seed.to_le_bytes());
        Self([
            u32::from_le_bytes(bytes[0..4].try_into().unwrap()),
            u32::from_le_bytes(bytes[4..8].try_into().unwrap()),
        ])
    }

    /// The draw address is explicit. Adding an unrelated choice cannot
    /// change a release or the day selected by an earlier address.
    pub(super) fn below(&self, address: u32, bound: u32) -> u32 {
        assert!(bound > 0);
        let threshold = bound.wrapping_neg() % bound;
        for retry in 0..=u32::MAX {
            let x = philox([address, retry, 0, 0], self.0)[0];
            if x >= threshold {
                return x % bound;
            }
        }
        unreachable!("every counter rejected")
    }
}

/// Check the real, truncated keys before accepting a campaign.
pub fn check_streams() {
    // Random123 Philox4x32-10 known answers, also frozen in the R5 audit.
    assert_eq!(philox([0; 4], [0; 2]), [0x6627_e8d5, 0xe169_c58d, 0xbc57_ac4c, 0x9b00_dbd8]);
    assert_eq!(philox([u32::MAX; 4], [u32::MAX; 2]), [0x408f_276d, 0x41c8_3b0e, 0xa20b_c7c6, 0x6d54_51fd]);
    let mut keys = BTreeSet::new();
    for seed in 0..COUNT {
        let stream = Draw::new(seed);
        assert!(keys.insert(stream.0), "duplicate lab key {seed}");
    }
}
