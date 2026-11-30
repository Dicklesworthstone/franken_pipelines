// Seeded BD-007 violation fixture (crate: fpline-integrity, layer: K).
// Retired alias `leak_absence_claim` (canonical: `no_leak_claim`).
pub fn bad_alias_leak(env: &mut Envelope) {
    env.leak_absence_claim = true;
}
