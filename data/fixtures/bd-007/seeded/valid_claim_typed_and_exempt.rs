// Valid BD-007 positive fixture (crate: fpline-ratebase, layer: K).
// Typed quantities, private f64 helper, typed flag read, and documented dimensionless exemption.
pub fn split(q: ExactQty) -> Claim<ExactQty> {
    let _ = internal_scale(1.0);
    Claim::from_qty(q)
}

pub fn check_read(env: &Envelope) -> bool {
    let _ = env.flags().filing_claim();
    false
}

fn internal_scale(raw: f64) -> f64 {
    raw * 0.5
}

// fpline-claims-exempt(item = "load_factor", reason = "dimensionless ratio: average throughput divided by peak capacity")
pub fn load_factor(avg: ExactQty, peak: ExactQty) -> f64 {
    avg.ratio_against(&peak)
}
