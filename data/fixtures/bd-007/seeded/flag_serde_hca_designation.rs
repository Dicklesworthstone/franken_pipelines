// Seeded BD-007 violation fixture (crate: fpline-integrity, layer: K).
// Serde attribute targeting canonical hard-false flag `hca_designation` outside `fpline-envelope`.
pub struct ShadowDesignation {
    #[serde(rename = "hca_designation")]
    pub flag: bool,
}
