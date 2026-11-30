//! Provenance: frankensim crates/synthetic-demo/src/math.rs @ 0123456789abcdef0123456789abcdef01234567; licence LicenseRef-Synthetic-Test-Only; Changes: synthetic fixture for BD-006; Left out: none

pub fn synthetic_add(a: i64, b: i64) -> i64 {
    a.wrapping_add(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_guard_identity() {
        assert_eq!(synthetic_add(2, 3), 5);
    }
}
