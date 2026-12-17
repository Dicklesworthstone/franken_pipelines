//! Expense measurements for the synthetic gas operating schedule. Amounts
//! are in USD cents. No ledger balances or account mappings live here.
use super::{Error, Month, Rational, Result, UsdMoney, scale};

/// One approved time record for one worker. Round once per record, after
/// multiplying by the exact fraction of an hour.
pub fn wages(hourly: UsdMoney, minutes: u16) -> Result<UsdMoney> {
    if hourly.minor() <= 0 || !(1..=1440).contains(&minutes) {
        return Err(Error::Invalid("invalid pay rate or minutes"));
    }
    let hours = Rational::new(minutes.into(), 60).map_err(|_| Error::Arithmetic)?;
    scale(hourly.minor(), hours).map(UsdMoney::new)
}

/// Accrue an approved calendar year's net levy on a straight-line basis.
/// Differences of rounded cumulative amounts conserve every cent even when
/// the first available workpaper is in the middle of the year.
pub fn property_tax(annual_net: UsdMoney, period: Month) -> Result<UsdMoney> {
    if annual_net.minor() <= 0 {
        return Err(Error::Invalid("nonpositive annual net assessment"));
    }
    let through = |m: u8| {
        let fraction = Rational::new(m.into(), 12).map_err(|_| Error::Arithmetic)?;
        scale(annual_net.minor(), fraction)
    };
    let m = period.month();
    through(m)?
        .checked_sub(through(m - 1)?)
        .map(UsdMoney::new)
        .ok_or(Error::Arithmetic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pay_uses_exact_minutes_and_even_ties() {
        for (rate, minutes, expected) in [(3001, 30, 1500), (3003, 30, 1502), (2301, 485, 18600)] {
            assert_eq!(
                wages(UsdMoney::new(rate), minutes).unwrap().minor(),
                expected
            );
        }
        for (rate, minutes) in [(0, 60), (-1, 1), (10, 0), (10, 1441), (i128::MAX, 120)] {
            assert!(wages(UsdMoney::new(rate), minutes).is_err());
        }
    }

    #[test]
    fn annual_cost_is_conserved_for_every_remainder_and_half_cent() {
        for annual in 1..=1200 {
            let mut sum = 0;
            for m in 1..=12 {
                let charge = property_tax(UsdMoney::new(annual), Month::new(2028, m).unwrap())
                    .unwrap()
                    .minor();
                assert!(charge >= 0);
                sum += charge;
                let difference = (sum * 12 - annual * i128::from(m)).abs();
                assert!(difference < 6 || difference == 6 && sum % 2 == 0);
            }
            assert_eq!(sum, annual);
        }
        let march = Month::new(2027, 3).unwrap();
        assert!(property_tax(UsdMoney::new(-1), march).is_err());
        assert!(property_tax(UsdMoney::new(i128::MAX), Month::new(2027, 7).unwrap()).is_err());
    }
}
