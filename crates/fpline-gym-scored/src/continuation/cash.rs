//! A payment key occurs once across all three intervals. Receipt identity
//! follows the due date and both beneficiaries, independent of the cut used
//! for reporting. Nothing is discounted on insertion.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Window {
    pub(crate) t: u32,
    pub(crate) u: u32,
}

impl Window {
    pub fn new(t: u32, k: u32) -> Result<Self> {
        let u = t.checked_add(k).ok_or(Hold::Coverage)?;
        require(t > 0 && k > 0 && u <= 100, Hold::Coverage)?;
        Ok(Self { t, u })
    }
    pub fn through(self) -> u32 {
        self.t
    }
    pub fn cutoff(self) -> u32 {
        self.u
    }
    pub fn interval(self, year: u32) -> &'static str {
        if year <= self.t {
            "through_t"
        } else if year <= self.u {
            "continuation"
        } else {
            "residual"
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Partition {
    pub through_t: Q,
    pub continuation: Q,
    pub residual: Q,
}

impl Partition {
    pub const ZERO: Self = Self {
        through_t: Q::ZERO,
        continuation: Q::ZERO,
        residual: Q::ZERO,
    };
    pub fn total(self) -> Result<Q> {
        Ok(self
            .through_t
            .checked_add(self.continuation)?
            .checked_add(self.residual)?)
    }
    pub(super) fn accumulate(&mut self, p: Self, weight: Q) -> Result<()> {
        *self = Self {
            through_t: self
                .through_t
                .checked_add(p.through_t.checked_mul(weight)?)?,
            continuation: self
                .continuation
                .checked_add(p.continuation.checked_mul(weight)?)?,
            residual: self.residual.checked_add(p.residual.checked_mul(weight)?)?,
        };
        Ok(())
    }
    pub(super) fn difference(self, other: Self) -> Result<Self> {
        let mut p = self;
        p.accumulate(other, Q::from_integer(-1))?;
        Ok(p)
    }
    pub fn as_json(self) -> V {
        obj([
            ("through_t", value(self.through_t)),
            ("continuation", value(self.continuation)),
            ("residual", value(self.residual)),
        ])
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cash {
    pub key: String,
    pub year: u32,
    /// Positive amounts are received by the indicated beneficiary.
    pub owner: Q,
    pub shipper: Q,
    /// Source receipt of the originating obligation or entitled observation.
    pub source: Digest,
}

impl Cash {
    pub(super) fn owner(key: impl Into<String>, year: u32, owner: Q, source: Digest) -> Self {
        Self {
            key: key.into(),
            year,
            owner,
            shipper: Q::ZERO,
            source,
        }
    }
    pub(super) fn refund(
        key: impl Into<String>,
        year: u32,
        shipper: Q,
        source: Digest,
    ) -> Result<Self> {
        Ok(Self {
            key: key.into(),
            year,
            owner: shipper.checked_neg()?,
            shipper,
            source,
        })
    }
    fn body(&self) -> V {
        obj([
            ("key", V::string(&self.key)),
            ("year", V::unsigned(u64::from(self.year))),
            ("owner", value(self.owner)),
            ("shipper", value(self.shipper)),
            ("source", pin(self.source)),
        ])
    }
    pub fn receipt(&self) -> Result<Digest> {
        fingerprint(&self.body())
    }
    pub fn report(&self, window: Window) -> Result<V> {
        Ok(obj([
            ("payment", self.body()),
            ("receipt", pin(self.receipt()?)),
            ("partition", V::string(window.interval(self.year))),
        ]))
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CashBook(BTreeMap<String, Cash>);

impl CashBook {
    pub fn insert(&mut self, cash: Cash) -> Result<()> {
        require(
            !cash.key.is_empty()
                && cash.key.len() <= 128
                && cash.year > 0
                && cash.year <= 100
                && cash.source.as_bytes() != &[0u8; 32]
                && !self.0.contains_key(&cash.key),
            Hold::DuplicateCash,
        )?;
        self.0.insert(cash.key.clone(), cash);
        Ok(())
    }
    pub fn payments(&self) -> impl Iterator<Item = &Cash> {
        self.0.values()
    }
    pub fn receipt(&self, key: &str) -> Result<&Cash> {
        self.0.get(key).ok_or(Hold::Settlement)
    }
    /// A source counts once even when changing T or U. At-U receipts are
    /// booked before the residual begins.
    pub fn present(&self, window: Window, rate: Q) -> Result<(Partition, Partition)> {
        require(rate.numerator() >= 0, Hold::Registration)?;
        let mut owner = Partition::ZERO;
        let mut shipper = Partition::ZERO;
        for cash in self.payments() {
            let factor = discount(cash.year, rate)?;
            for (amount, totals) in [(cash.owner, &mut owner), (cash.shipper, &mut shipper)] {
                let target = if cash.year <= window.t {
                    &mut totals.through_t
                } else if cash.year <= window.u {
                    &mut totals.continuation
                } else {
                    &mut totals.residual
                };
                *target = target.checked_add(amount.checked_mul(factor)?)?;
            }
        }
        Ok((owner, shipper))
    }
    pub fn annual(&self, end: u32, shipper: bool) -> Result<Vec<Q>> {
        require((1..=100).contains(&end), Hold::Coverage)?;
        let mut years = vec![Q::ZERO; end as usize];
        for cash in self.payments() {
            let year = years
                .get_mut((cash.year - 1) as usize)
                .ok_or(Hold::Coverage)?;
            *year = year.checked_add(if shipper { cash.shipper } else { cash.owner })?;
        }
        Ok(years)
    }
    pub fn reported(&self, w: Window) -> Result<V> {
        Ok(V::Array(
            self.payments()
                .map(|c| c.report(w))
                .collect::<Result<_>>()?,
        ))
    }
}

fn discount(year: u32, rate: Q) -> Result<Q> {
    let d = Q::ONE.checked_add(rate)?;
    let mut v = Q::ONE;
    for _ in 0..year {
        v = v.checked_div(d)?;
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_boundary_and_duplicate_amounts_keep_their_own_sources() -> Result<()> {
        let source = hash(b"test-source");
        let mut ledger = CashBook::default();
        for y in 1..=4 {
            ledger.insert(Cash::refund(format!("p{y}"), y, Q::ONE, source)?)?;
        }
        let (a, b) = ledger.present(Window::new(1, 2)?, Q::ONE)?;
        assert_eq!(fmt(a.through_t), "-1/2");
        assert_eq!(fmt(a.continuation), "-3/8");
        assert_eq!(fmt(a.residual), "-1/16");
        assert_eq!(a.total()?.checked_add(b.total()?)?, Q::ZERO);
        let original = ledger.clone();
        assert_eq!(
            ledger.insert(Cash::refund("p2", 4, Q::ONE, source)?),
            Err(Hold::DuplicateCash)
        );
        assert_eq!(original, ledger);
        Ok(())
    }
}
