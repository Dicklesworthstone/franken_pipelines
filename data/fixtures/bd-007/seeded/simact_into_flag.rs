// Seeded BD-007 violation fixture (crate: fpline-gym-world, layer: E).
// Forbidden `From<SimAct>` path targeting a canonical D-02 flag (MOR C049).
impl From<SimAct> for ReleaseFlags {
    fn from(_act: SimAct) -> Self {
        Self {
            execution_authorized: false,
        }
    }
}
