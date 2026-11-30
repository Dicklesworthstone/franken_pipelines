//! Synthetic upstream fixture source for BD-006 check-lifts tests (no frankensim bytes).

pub fn synthetic_add(a: i64, b: i64) -> i64 {
    a.wrapping_add(b)
}
// drifted upstream line
