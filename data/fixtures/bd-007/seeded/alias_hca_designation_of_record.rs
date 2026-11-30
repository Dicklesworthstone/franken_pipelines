// Seeded BD-007 violation fixture (crate: fpline-integrity, layer: K).
// Retired alias `hca_designation_of_record` (canonical: `hca_designation`).
pub fn bad_alias_hca(env: &mut Envelope) {
    env.hca_designation_of_record = true;
}
