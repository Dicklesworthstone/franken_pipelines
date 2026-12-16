//! BD-071. Coupon exercises the same monitor and bounded HTML parser as Harvest.
//! The optional smoke result cannot discharge a milestone or base GATE-SEC-01.

use fpline_core::Digest;
use fpline_core::hash::Hasher;
use fpline_envelope::{Envelope, JsonValue as J, Mode};
pub use fpline_harvest::archive_monitor::*;
pub use fpline_harvest::ebb_html::scan_ebb_html_bounded;
use fpline_harvest::ebb_html::{MAX_HTML_BYTES, read_ebb_table};
use std::collections::BTreeMap;

pub const REQUIRED_EBB_FUZZ_INPUTS: u64 = 1_000_000;

/// Separate verdict for BD-071's optional EBB HTML fuzz smoke (kept strictly outside base `GATE-SEC-01`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OptionalEbbFuzzVerdict {
    pub target: &'static str,
    pub outside_base_gate_sec_01: bool,
    pub outside_milestone_acceptance_closure: bool,
    pub seed: u64,
    pub executed_inputs: u64,
    pub parsed_tables: u64,
    pub rejected_inputs: u64,
    pub invalid_locators: u64,
    pub required_inputs: u64,
    pub crashes: u64,
    pub hangs: u64,
    pub leaks: u64,
    pub flag_assertions: u64,
    pub passed: bool,
    pub corpus_digest: Digest,
    pub verdict_digest: Digest,
}

/// Run the deterministic optional EBB HTML parser fuzz smoke over pinned offline corpus seeds.
pub fn run_optional_ebb_html_fuzz_smoke(
    corpus_seeds: &[&[u8]],
    seed: u64,
    target_inputs: u64,
) -> Result<OptionalEbbFuzzVerdict, MonitorError> {
    if corpus_seeds.is_empty()
        || corpus_seeds.len() > 256
        || corpus_seeds
            .iter()
            .any(|s| s.is_empty() || s.len() > MAX_HTML_BYTES)
        || !corpus_seeds
            .iter()
            .any(|s| read_ebb_table(s, |_| ()).is_ok())
    {
        return Err(MonitorError::Invalid(
            "supply bounded nonempty seeds including a readable archive table",
        ));
    }
    let mut ch = Hasher::new();
    ch.update(b"fpline.coupon.ebb_html_corpus.v1\0");
    ch.update(&(corpus_seeds.len() as u64).to_le_bytes());
    for s in corpus_seeds {
        ch.update(&(s.len() as u64).to_le_bytes());
        ch.update(s);
    }
    let corpus_digest = ch.finalize();

    let mut state = seed ^ 0x9e37_79b9_7f4a_7c15;
    let mut buf = Vec::with_capacity(MAX_HTML_BYTES);
    let (mut parsed_tables, mut rejected_inputs, mut invalid_locators, mut crashes, mut hangs) =
        (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut total_rows = 0u64;
    let mut total_cells = 0u64;
    for i in 0..target_inputs {
        let base = corpus_seeds[(i % corpus_seeds.len() as u64) as usize];
        buf.clear();
        buf.extend_from_slice(base);
        // Deterministic splitmix64 byte mutation.
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        let pos = (z % base.len() as u64) as usize;
        match z >> 62 {
            0 => buf.truncate(pos),
            1 => buf[pos] ^= ((z >> 8) as u8).max(1),
            _ => {
                for (byte, mask) in buf[pos..].iter_mut().zip(z.to_le_bytes()) {
                    *byte ^= mask;
                }
            }
        }
        let start = std::time::Instant::now();
        let result = std::panic::catch_unwind(|| {
            let (mut next, mut count, mut rows, mut columns) = (0, 0, 0, 0);
            let mut valid = true;
            let parsed = read_ebb_table(&buf, |cell| {
                if cell.row == rows && cell.column == 0 {
                    rows += 1;
                    columns = 0;
                }
                valid &= cell.row + 1 == rows
                    && cell.column == columns
                    && next <= cell.start
                    && cell.start <= cell.end
                    && cell.end <= buf.len();
                next = cell.end;
                count += 1;
                columns += 1;
            });
            if let Ok(shape) = parsed {
                valid &= shape.rows == rows && shape.cells == count && count >= rows && rows > 0;
            }
            (parsed, valid)
        });
        // This is a slow-return check. The outer runner owns the hard timeout.
        hangs += u64::from(start.elapsed().as_secs() >= 5);
        match result {
            Err(_) => crashes += 1,
            Ok((parsed, valid)) => {
                invalid_locators += u64::from(!valid);
                if let Ok(shape) = parsed {
                    parsed_tables += 1;
                    total_rows += shape.rows as u64;
                    total_cells += shape.cells as u64;
                } else {
                    rejected_inputs += 1;
                }
            }
        }
    }

    // Only numerical summaries may cross this boundary. Decode through
    // HardFalse, which refuses a missing, extra or true protected flag.
    let data = BTreeMap::from([
        ("rows".into(), J::unsigned(total_rows)),
        ("cells".into(), J::unsigned(total_cells)),
        ("untrusted".into(), J::Array(vec![])),
    ]);
    let frame = Envelope::result("gate.run", None, Mode::Shadow, data.clone())
        .and_then(|env| env.encode_line())
        .map_err(|_| MonitorError::Invalid("invalid smoke output"))?;
    let decoded = Envelope::decode_line(&frame);
    let flag_assertions = u64::from(decoded.is_err());
    let leaks = u64::from(!decoded.is_ok_and(|env| env.data() == &data));
    let executed_inputs = parsed_tables + rejected_inputs + crashes;
    let passed = executed_inputs >= REQUIRED_EBB_FUZZ_INPUTS
        && parsed_tables > 0
        && rejected_inputs > 0
        && crashes == 0
        && hangs == 0
        && leaks == 0
        && flag_assertions == 0
        && invalid_locators == 0;
    let mut vh = Hasher::new();
    vh.update(b"fpline.coupon.ebb_html_fuzz_verdict.v2\0");
    vh.update(corpus_digest.as_bytes());
    vh.update(&seed.to_le_bytes());
    vh.update(&target_inputs.to_le_bytes());
    vh.update(&total_rows.to_le_bytes());
    vh.update(&total_cells.to_le_bytes());
    for n in [
        parsed_tables,
        rejected_inputs,
        invalid_locators,
        crashes,
        hangs,
        leaks,
        flag_assertions,
    ] {
        vh.update(&n.to_le_bytes());
    }
    vh.update(&[u8::from(passed)]);

    Ok(OptionalEbbFuzzVerdict {
        target: "ebb_html_optional",
        outside_base_gate_sec_01: true,
        outside_milestone_acceptance_closure: OUTSIDE_MILESTONE_CLOSURE,
        seed,
        executed_inputs,
        parsed_tables,
        rejected_inputs,
        invalid_locators,
        required_inputs: REQUIRED_EBB_FUZZ_INPUTS,
        crashes,
        hangs,
        leaks,
        flag_assertions,
        passed,
        corpus_digest,
        verdict_digest: vh.finalize(),
    })
}
