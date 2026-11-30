// Seeded BD-007 violation fixture (crate: fpline-stamp, layer: K).
// Assignment setting canonical hard-false flag `filing_claim` to `true`.
pub fn bad_set_filing(env: &mut Envelope) {
    env.filing_claim = true;
}
