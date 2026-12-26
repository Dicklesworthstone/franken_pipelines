//! For integer-cent deposits and integer annual basis points the daily
//! multiplier is bps / (365 * 10000). Each quarter can introduce at most
//! one further factor of that denominator, regardless of its length.
//! Store digits in that base so a daily charge needs one exact shift.
//! Six whole digits cover i128 cents. 42 fractional digits cover any
//! 3660-day window, even when both end quarters are partial.
use super::{BTreeMap, Balance, CivilDate, Money, Q, Refusal, Result, accrue_unpaid};
use fpline_money::Ccy;

const BASE: u128 = 365 * 10_000;
const FRACTION: usize = 42;
const DIGITS: usize = FRACTION + 6;

#[derive(Clone, Copy)]
struct Compound([u32; DIGITS]); // least significant digit first

impl Balance for Compound {
    const ZERO: Self = Self([0; DIGITS]);

    fn deposit(amount: Q) -> Result<Self> {
        if amount.denominator() != 1 || amount.numerator() < 0 {
            return Err(Refusal(103));
        }
        let mut cents = amount.numerator().unsigned_abs();
        let mut out = Self::ZERO;
        for digit in &mut out.0[FRACTION..] {
            *digit = (cents % BASE) as u32;
            cents /= BASE;
        }
        Ok(out)
    }

    fn plus(mut self, other: Self) -> Result<Self> {
        let mut carry = 0;
        for (digit, rhs) in self.0.iter_mut().zip(other.0) {
            let sum = *digit + rhs + carry;
            carry = sum / BASE as u32;
            *digit = sum % BASE as u32;
        }
        if carry != 0 {
            return Err(Refusal(103));
        }
        Ok(self)
    }

    fn interest(self, daily: Q) -> Result<Self> {
        // Refuse any rate or horizon that would discard even a single digit.
        if self.0[0] != 0 || !BASE.is_multiple_of(daily.denominator()) {
            return Err(Refusal(103));
        }
        let bps = daily
            .numerator()
            .checked_mul((BASE / daily.denominator()) as i128)
            .and_then(|v| u64::try_from(v).ok())
            .ok_or(Refusal(103))?;
        let mut out = Self::ZERO;
        let mut carry = 0;
        for (digit, source) in out.0.iter_mut().zip(&self.0[1..]) {
            // Each digit is below 2^22, and the rate fits 64 bits.
            let product = u128::from(*source) * u128::from(bps) + carry;
            carry = product / BASE;
            *digit = (product % BASE) as u32;
        }
        if carry >= BASE {
            return Err(Refusal(103));
        }
        out.0[DIGITS - 1] = carry as u32;
        Ok(out)
    }

    fn reported(self) -> Result<Money> {
        let whole = self.0[FRACTION..]
            .iter()
            .rev()
            .try_fold(0i128, |acc, &digit| {
                acc.checked_mul(BASE as i128)?
                    .checked_add(i128::from(digit))
            })
            .ok_or(Refusal(103))?;
        let first = u128::from(self.0[FRACTION - 1]);
        let up = first > BASE / 2
            || (first == BASE / 2
                && (whole % 2 != 0 || self.0[..FRACTION - 1].iter().any(|&d| d != 0)));
        let cents = whole.checked_add(i128::from(up)).ok_or(Refusal(103))?;
        Ok(Money::new(Ccy::Usd, cents))
    }
}

pub(crate) fn accrue_collections(
    collections: &BTreeMap<CivilDate, Q>,
    prime: &BTreeMap<(i32, u8), Q>,
    through: CivilDate,
    mut observe: impl FnMut(CivilDate, Money) -> Result<()>,
) -> Result<(Money, Money)> {
    accrue_unpaid::<Compound>(collections, prime, through, |date, balance, pending, _| {
        observe(date, balance.plus(pending)?.reported()?)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_every_rational_cut_of_the_illustration() {
        let first: CivilDate = "2027-08-01".parse().unwrap();
        let through = "2028-09-29".parse().unwrap();
        let days = (0..366)
            .map(|i| {
                (
                    first.checked_add_days(i).unwrap(),
                    Q::from_integer(1_500_000),
                )
            })
            .collect();
        let prime = (2027..=2028)
            .flat_map(|y| (1..=4).map(move |q| ((y, q), Q::new(7, 100).unwrap())))
            .collect();
        let mut exact = BTreeMap::new();
        let original = accrue_unpaid::<Q>(&days, &prime, through, |date, b, p, _| {
            exact.insert(date, b.plus(p)?.reported()?);
            Ok(())
        })
        .unwrap();
        let wide = accrue_collections(&days, &prime, through, |date, total| {
            assert_eq!(exact.remove(&date), Some(total));
            Ok(())
        })
        .unwrap();
        assert!(exact.is_empty());
        assert_eq!(original, wide);
    }

    #[test]
    fn full_cent_range_and_last_fractional_digit_are_checked() {
        let max = Compound::deposit(Q::from_integer(i128::MAX)).unwrap();
        assert_eq!(max.reported().unwrap().minor(), i128::MAX);
        let mut half = Compound::ZERO;
        half.0[FRACTION - 1] = (BASE / 2) as u32;
        assert_eq!(half.reported().unwrap().minor(), 0);
        assert_eq!(max.plus(half).unwrap().reported(), Err(Refusal(103)));
        half.0[0] = 1;
        assert_eq!(half.reported().unwrap().minor(), 1);
        assert!(half.interest(Q::new(1, BASE).unwrap()).is_err());
        assert!(Compound::deposit(Q::new(1, 2).unwrap()).is_err());
        assert!(max.interest(Q::new(1, 3).unwrap()).is_err());
    }
}
