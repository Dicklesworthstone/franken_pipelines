// Seeded BD-007 violation fixture (crate: fpline-ratebase, layer: K).
// Bare `f64` exposed through a type alias in a public K-crate signature (P5 §38.11).
pub type Psi = f64;

pub fn pressure_limit(p: Psi) -> Psi {
    p
}
