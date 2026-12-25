//! Gaussian elimination with row exchanges, in one fixed order, so that the same inputs give the same bits.

/// Solves a·x = b in place; `a` is n×n by rows. Returns the row at which the matrix proved singular, if it did.
pub(crate) fn solve(a: &mut [f64], b: &mut [f64]) -> Result<(), usize> {
    let n = b.len();
    for k in 0..n {
        let best = (k + 1..n).fold(k, |best, i| if a[i * n + k].abs() > a[best * n + k].abs() { i } else { best });
        if best != k {
            for j in k..n {
                a.swap(k * n + j, best * n + j);
            }
            b.swap(k, best);
        }
        let (top, below) = a.split_at_mut((k + 1) * n);
        let pivot = &top[k * n..];
        if pivot[k] == 0.0 || !pivot[k].is_finite() {
            return Err(k);
        }
        for (row, i) in below.chunks_exact_mut(n).zip(k + 1..n) {
            let share = row[k] / pivot[k];
            if share != 0.0 {
                row[k + 1..].iter_mut().zip(&pivot[k + 1..]).for_each(|(v, p)| *v -= share * p);
                b[i] -= share * b[k];
            }
        }
    }
    for k in (0..n).rev() {
        let known: f64 = a[k * n + k + 1..(k + 1) * n].iter().zip(&b[k + 1..]).map(|(v, x)| v * x).sum();
        b[k] = (b[k] - known) / a[k * n + k];
    }
    Ok(())
}
