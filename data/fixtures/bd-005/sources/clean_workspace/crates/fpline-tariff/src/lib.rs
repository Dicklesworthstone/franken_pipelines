// K crate: explicit now, seed, Checkpoint — never asupersync::Cx, Scope, or Budget.
pub const NOTE: &str = "asupersync::Cx Scope Budget";

pub fn rate_step(now_ns: u64, seed: u64) -> u64 {
    now_ns ^ seed
}
