// Seeded BD-007 violation fixture (crate: fpline-tariff, layer: K).
// Struct literal assembling canonical hard-false flag `tariff_effectiveness_claim` outside `fpline-envelope`.
pub fn bad_tariff_literal() -> Envelope {
    Envelope {
        tariff_effectiveness_claim: true,
        ..Envelope::default()
    }
}
