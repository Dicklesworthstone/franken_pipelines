// Valid BD-007 positive fixture (crate: fpline-envelope, layer: S0).
// Permitted HardFalse struct definition inside fpline-envelope and typed read.
pub struct HardFalse;

pub struct HardFalseFlags {
    pub execution_authorized: HardFalse,
    pub integrity_signoff: HardFalse,
    pub maop_of_record_claim: HardFalse,
    pub regulatory_compliance_claim: HardFalse,
    pub custody_transfer_certified: HardFalse,
    pub filing_claim: HardFalse,
    pub return_to_service: HardFalse,
    pub tariff_effectiveness_claim: HardFalse,
    pub hca_designation: HardFalse,
    pub no_leak_claim: HardFalse,
}

impl HardFalseFlags {
    pub const fn new() -> Self {
        Self {
            execution_authorized: HardFalse,
            integrity_signoff: HardFalse,
            maop_of_record_claim: HardFalse,
            regulatory_compliance_claim: HardFalse,
            custody_transfer_certified: HardFalse,
            filing_claim: HardFalse,
            return_to_service: HardFalse,
            tariff_effectiveness_claim: HardFalse,
            hca_designation: HardFalse,
            no_leak_claim: HardFalse,
        }
    }

    pub fn filing_claim(&self) -> &HardFalse {
        &self.filing_claim
    }
}
