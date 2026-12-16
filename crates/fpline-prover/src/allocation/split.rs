//! One row per ascending PDA rank. All fractional remainders share a divisor.
use super::{Error, Q, Result};
use Error::{AllocationIncomplete, Arithmetic, MethodNotInPda};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Part {
    pub count: i128,
    pub residue: i128,
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

pub(super) fn integers(weights: &[Q]) -> Result<Vec<u128>> {
    let mut common = 1_u128;
    for w in weights {
        let d = w.denominator();
        common = (common / gcd(common, d)).checked_mul(d).ok_or(Arithmetic)?;
    }
    weights
        .iter()
        .map(|w| {
            let n = u128::try_from(w.numerator()).map_err(|_| MethodNotInPda)?;
            n.checked_mul(common / w.denominator()).ok_or(Arithmetic)
        })
        .collect()
}

// Given a,b < d, return (carry, (a+b) mod d) even when a+b overflows.
fn add_mod(a: u128, b: u128, d: u128) -> (u128, u128) {
    if a >= d - b {
        (1, a - (d - b))
    } else {
        (0, a + b)
    }
}

// floor(m*w/d) and exact remainder, with w <= d. The quotient of each
// prefix is bounded by that prefix, even for a 256-bit intermediate.
fn product(m: u128, w: u128, d: u128) -> (u128, u128) {
    if let Some(n) = m.checked_mul(w) {
        return (n / d, n % d);
    }
    if w == d {
        return (m, 0);
    }
    let (mut q, mut r) = (0, 0);
    for bit in (0..128).rev() {
        let (carry, rem) = add_mod(r, r, d);
        let (extra, next) = add_mod(rem, if m >> bit & 1 == 1 { w } else { 0 }, d);
        q = q * 2 + carry + extra;
        r = next;
    }
    (q, r)
}

pub(super) fn split(
    measured: i128,
    weights: &[u128],
    owner: Option<usize>,
    zero: Option<usize>,
) -> Result<Vec<Part>> {
    if weights.is_empty()
        || [owner, zero]
            .into_iter()
            .flatten()
            .any(|i| i >= weights.len())
    {
        return Err(MethodNotInPda);
    }
    let total = weights
        .iter()
        .try_fold(0_u128, |n, w| n.checked_add(*w).ok_or(Arithmetic))?;
    let mut result = vec![
        Part {
            count: 0,
            residue: 0
        };
        weights.len()
    ];
    if measured == 0 {
        return Ok(result);
    }
    if total == 0 {
        let i = zero.ok_or(AllocationIncomplete)?;
        result[i] = Part {
            count: measured,
            residue: measured,
        };
        return Ok(result);
    }
    let mut fractions = Vec::with_capacity(weights.len());
    let mut left = measured;
    for (i, &weight) in weights.iter().enumerate() {
        let (n, r) = product(measured.unsigned_abs(), weight, total);
        let count = if measured < 0 && n == i128::MIN.unsigned_abs() {
            i128::MIN
        } else {
            i128::try_from(n).map_err(|_| Arithmetic)? * measured.signum()
        };
        result[i].count = count;
        left = left.checked_sub(count).ok_or(Arithmetic)?;
        if r != 0 {
            fractions.push((std::cmp::Reverse(r), i));
        }
    }
    if let Some(i) = owner {
        result[i].residue = left;
    } else {
        fractions.sort_unstable();
        let n = usize::try_from(left.unsigned_abs()).map_err(|_| Arithmetic)?;
        for &(_, i) in fractions.get(..n).ok_or(AllocationIncomplete)? {
            result[i].residue = measured.signum();
        }
    }
    for row in &mut result {
        row.count = row.count.checked_add(row.residue).ok_or(Arithmetic)?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_products_and_signed_extremes() {
        for m in [i128::MIN, i128::MAX, -19, 0, 19] {
            let rows = split(m, &[u128::MAX / 2, u128::MAX / 2], None, None).unwrap();
            assert_eq!([rows[0].count, rows[1].count], [m - m / 2, m / 2]);
        }
        assert_eq!(split(5, &[u128::MAX, 1], None, None), Err(Arithmetic));
    }

    #[test]
    fn ka_sub_13_million_splits_against_pairwise_rank_oracle() {
        let mut seed = 0x3380_ba11_u64;
        let mut draw = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 32) as i128
        };
        for case in 0..1_000_000 {
            let m = draw() % 20001 - 10000;
            let w = [draw() % 101, draw() % 101, draw() % 101, 1 + draw() % 101];
            let d = w.iter().sum::<i128>();
            let numerators = w.map(|x| x * m.abs());
            let floors = numerators.map(|x| x / d);
            let extra = m.abs() - floors.iter().sum::<i128>();
            let preferred = if case % 3 == 0 {
                Some((draw() % 4) as usize)
            } else {
                None
            };
            let got = split(m, &w.map(|x| x as u128), preferred, None).unwrap();
            assert_eq!(
                got.iter().try_fold(0_i128, |n, p| n.checked_add(p.count)),
                Some(m)
            );
            for (i, row) in got.iter().enumerate() {
                let ahead = (0..4)
                    .filter(|&j| {
                        numerators[j] % d > numerators[i] % d
                            || (numerators[j] % d == numerators[i] % d && j < i)
                    })
                    .count() as i128;
                let award = match preferred {
                    Some(j) if j == i => extra,
                    Some(_) => 0,
                    None => i128::from(ahead < extra),
                };
                assert_eq!(
                    (row.count, row.residue),
                    ((floors[i] + award) * m.signum(), award * m.signum()),
                    "case {case} rank {i}"
                );
            }
        }
    }
}
