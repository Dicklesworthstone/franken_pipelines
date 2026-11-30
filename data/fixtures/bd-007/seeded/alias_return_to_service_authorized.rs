// Seeded BD-007 violation fixture (crate: fpline-integrity, layer: K).
// Retired alias `return_to_service_authorized` (canonical: `return_to_service`).
pub fn bad_alias_rts(env: &mut Envelope) {
    env.return_to_service_authorized = true;
}
