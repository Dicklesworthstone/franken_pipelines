//! Shared real admission path for robots.txt bytes. `RobotsRules::parse` is crate-private,
//! so the fuzz input reaches it through the public `PolicyDocuments::from_received_bytes`,
//! which is how received robots bytes are admitted. Capture metadata, licence and terms are
//! fixed and valid, so every difference in outcome comes from the robots bytes. Seeds are
//! synthetic; nothing here is production evidence.
use fpline_core::hash::{hash, sha256_bytes};
use fpline_harvest::{MAX_ROBOTS_BYTES, PolicyCapture, PolicyDocuments};
use fpline_time::{CivilDate, Instant};

const LICENCE: &[u8] = b"synthetic fuzz licence";
const TERMS: &[u8] = b"synthetic fuzz terms";
const CLIENT: &str = "fpline-source";
const ROBOTS_URL: &str = "https://example.invalid/robots.txt";

fn capture() -> PolicyCapture {
    PolicyCapture {
        receipt: hash(b"fuzz/robots_txt/capture"),
        fetched_at: Instant::from_utc(CivilDate::new(2026, 11, 30).expect("valid fixed date"), 0, 0, 0)
            .expect("valid fixed instant"),
        terms_url: "https://example.invalid/terms".into(),
        robots_url: ROBOTS_URL.into(),
        client: CLIENT.into(),
    }
}

pub(crate) fn fuzz_one_input(data: &[u8]) {
    // One byte past the parser's own bound still exercises its size refusal.
    if data.len() > MAX_ROBOTS_BYTES + 1 { return; }
    let first = PolicyDocuments::from_received_bytes(capture(), LICENCE, TERMS, data);
    let second = PolicyDocuments::from_received_bytes(capture(), LICENCE, TERMS, data);
    assert!(first == second, "robots admission must be deterministic");
    if let Ok(documents) = first {
        assert_eq!(documents.robots_sha256(), sha256_bytes(data), "the digest must be of the admitted bytes");
        assert_eq!(documents.capture().robots_url, ROBOTS_URL);
        assert_eq!(documents.capture().client, CLIENT);
    }
}
