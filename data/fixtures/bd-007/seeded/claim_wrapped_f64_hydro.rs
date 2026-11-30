// Seeded BD-007 violation fixture (crate: fpline-hydro, layer: E).
// Wrapped bare `f64` in slice, Option, and public struct tuple field (P5 §38.11).
pub struct ProfileBand {
    pub bounds: (f64, f64),
}

pub fn profile(v: &[f64]) -> Option<f64> {
    v.first().copied()
}
