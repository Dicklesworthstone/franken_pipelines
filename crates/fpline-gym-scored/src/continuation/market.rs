//! The renewal clock has 100 anniversaries. Even the reduced rational
//! denominator is hundreds of digits. Use nonnegative scaled integers
//! throughout the finite recursion, reducing only for the receipt.
//! Only the small multipliers from the pinned registration are admitted.
use super::*;
use std::cmp::Ordering;

// Little-endian base 10^9. Each limb times u32 plus carry fits in u64.
const BASE: u64 = 1_000_000_000;
#[derive(Clone, Default, Debug, Eq, PartialEq)]
struct Amount(Vec<u32>);
impl Ord for Amount {
    fn cmp(&self, rhs: &Self) -> Ordering {
        self.0
            .len()
            .cmp(&rhs.0.len())
            .then_with(|| self.0.iter().rev().cmp(rhs.0.iter().rev()))
    }
}
impl PartialOrd for Amount {
    fn partial_cmp(&self, rhs: &Self) -> Option<Ordering> {
        Some(self.cmp(rhs))
    }
}
impl Amount {
    fn one() -> Self {
        Self(vec![1])
    }
    fn trim(mut self) -> Self {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
        self
    }
    fn is_zero(&self) -> bool {
        self.0.is_empty()
    }
    fn even(&self) -> bool {
        self.0.first().is_none_or(|n| n % 2 == 0)
    }
    fn combine(&self, factor: u32, add: &Self) -> Self {
        let mut out = Vec::with_capacity(self.0.len().max(add.0.len()) + 2);
        let mut carry = 0;
        for i in 0..self.0.len().max(add.0.len()) {
            let a = self.0.get(i).copied().unwrap_or_default();
            let b = add.0.get(i).copied().unwrap_or_default();
            carry += u64::from(a) * u64::from(factor) + u64::from(b);
            out.push((carry % BASE) as u32);
            carry /= BASE;
        }
        while carry != 0 {
            out.push((carry % BASE) as u32);
            carry /= BASE;
        }
        Self(out).trim()
    }
    fn times(&self, n: u32) -> Self {
        self.combine(n, &Self::default())
    }
    fn half(&self) -> Self {
        let mut out = self.clone();
        let mut carry = 0;
        for digit in out.0.iter_mut().rev() {
            let value = carry * BASE + u64::from(*digit);
            *digit = (value / 2) as u32;
            carry = value % 2;
        }
        out.trim()
    }
    fn subtract(&self, rhs: &Self) -> Result<Self> {
        require(self >= rhs, Hold::Arithmetic)?;
        let mut out = self.clone();
        let mut borrow = 0;
        for (i, digit) in out.0.iter_mut().enumerate() {
            let d = BASE + u64::from(*digit)
                - u64::from(rhs.0.get(i).copied().unwrap_or_default())
                - borrow;
            *digit = (d % BASE) as u32;
            borrow = u64::from(d < BASE);
        }
        require(borrow == 0, Hold::Arithmetic)?;
        Ok(out.trim())
    }
    fn div_rem(&self, den: &Self) -> Result<(Self, Self)> {
        require(!den.is_zero(), Hold::Arithmetic)?;
        let mut shift = den.clone();
        let mut left = self.clone();
        let mut whole = Self::default();
        while shift <= left {
            shift = shift.times(2);
        }
        while &shift > den {
            shift = shift.half();
            whole = whole.times(2);
            if shift <= left {
                left = left.subtract(&shift)?;
                whole = whole.combine(1, &Self::one());
            }
        }
        Ok((whole, left))
    }
    fn exact(&self, den: &Self) -> Result<Self> {
        let (out, rem) = self.div_rem(den)?;
        require(rem.is_zero(), Hold::Arithmetic)?;
        Ok(out)
    }
    fn decimal(&self) -> String {
        let mut digits = self.0.iter().rev();
        let Some(first) = digits.next() else {
            return "0".into();
        };
        let mut out = first.to_string();
        for limb in digits {
            out.push_str(&format!("{limb:09}"));
        }
        out
    }
    fn reduced(&self, den: &Self) -> Result<String> {
        require(!den.is_zero(), Hold::Arithmetic)?;
        if self.is_zero() {
            return Ok("0".into());
        }
        let (mut a, mut b) = (self.clone(), den.clone());
        let mut twos = 0;
        while a.even() && b.even() {
            a = a.half();
            b = b.half();
            twos += 1;
        }
        while a.even() {
            a = a.half();
        }
        while !b.is_zero() {
            while b.even() {
                b = b.half();
            }
            if a > b {
                std::mem::swap(&mut a, &mut b);
            }
            b = b.subtract(&a)?;
        }
        for _ in 0..twos {
            a = a.times(2);
        }
        let (num, den) = (self.exact(&a)?, den.exact(&a)?);
        Ok(if den == Self::one() {
            num.decimal()
        } else {
            format!("{}/{}", num.decimal(), den.decimal())
        })
    }
}

struct Difference {
    magnitude: Amount,
    negative: bool,
}
impl Difference {
    fn new(a: &Amount, b: &Amount) -> Result<Self> {
        Ok(if a < b {
            Self {
                magnitude: b.subtract(a)?,
                negative: true,
            }
        } else {
            Self {
                magnitude: a.subtract(b)?,
                negative: false,
            }
        })
    }
    fn fraction(&self, den: &Amount) -> Result<V> {
        let sign = if self.negative { "-" } else { "" };
        Ok(V::string(format!("{sign}{}", self.magnitude.reduced(den)?)))
    }
    fn display(&self, den: &Amount) -> Result<V> {
        // One hundredth of a million dollars. Ties go to the even digit.
        let unit = den.times(10_000);
        let (whole, rem) = self.magnitude.div_rem(&unit)?;
        let twice = rem.times(2);
        let rounded = if twice > unit || (twice == unit && !whole.even()) {
            whole.combine(1, &Amount::one())
        } else {
            whole
        };
        let sign = if self.negative && !rounded.is_zero() {
            "-"
        } else {
            ""
        };
        Ok(V::Number(format!("{sign}{}", rounded.decimal())))
    }
}

struct Market {
    horizon: u32,
    renewal_term: usize,
    renewal_annual: u32,
    sold: u32,
    mass: u32,
    factor_num: u32,
    factor_den: u32,
}
fn small(q: Q) -> Result<u32> {
    require(q.denominator() == 1, Hold::Registration)?;
    u32::try_from(q.numerator()).map_err(|_| Hold::Arithmetic)
}

struct Contract {
    term: u32,
    annual: u32,
}
struct Value {
    total: Amount,
    at_u: Amount,
    binding: Amount,
    scale: Amount,
}

impl Market {
    fn value(&self, deal: Contract, u: u32) -> Result<Value> {
        require(
            u <= deal.term
                && deal.term <= self.horizon
                && self.sold <= self.mass
                && self.mass > 0
                && self.renewal_term > 0
                && self.renewal_term <= self.horizon as usize
                && self.factor_num > 0
                && self.factor_den > 0,
            Hold::Registration,
        )?;
        let step = self
            .mass
            .checked_mul(self.factor_num)
            .ok_or(Hold::Arithmetic)?;
        let growth = self
            .mass
            .checked_mul(self.factor_den)
            .ok_or(Hold::Arithmetic)?;
        let mut scale = Amount::one();
        let mut total = Amount::default();
        let mut at_u = Amount::default();
        let mut binding = Amount::default();
        // Index zero is vacant, i>0 has i remaining mandatory payments.
        // Every entry at a given date has the same scale (mass * factor_den)^n.
        let mut next = vec![Amount::default(); self.renewal_term];
        for year in (1..=self.horizon).rev() {
            let leased = |rest: &Amount| scale.combine(self.renewal_annual, rest);
            let sold = leased(next.last().ok_or(Hold::Registration)?);
            let vacant = next
                .first()
                .ok_or(Hold::Registration)?
                .times(self.mass - self.sold);
            let free = sold.combine(self.sold, &vacant).times(self.factor_num);
            total = if year <= deal.term {
                binding = scale.combine(deal.annual, &binding).times(step);
                scale.combine(deal.annual, &total).times(step)
            } else {
                free.clone()
            };
            if year <= u {
                at_u = scale.combine(deal.annual, &at_u).times(step);
            }
            let mut current = Vec::with_capacity(next.len());
            current.push(free);
            current.extend(
                next.iter()
                    .take(self.renewal_term - 1)
                    .map(|rest| leased(rest).times(step)),
            );
            next = current;
            scale = scale.times(growth);
        }
        Ok(Value {
            total,
            at_u,
            binding,
            scale,
        })
    }
}

impl Frozen {
    pub fn renewal(&self, rate: Q) -> Result<V> {
        require(self.rates.contains(&rate), Hold::Registration)?;
        let card = self.card.field("delayed_contract")?;
        let next = card.field("renewal")?;
        let basis = card
            .money("days")?
            .checked_mul(card.money("capacity")?)?
            .checked_mul(next.money("collection")?)?;
        let annual = |row: &V| small(row.money("daily")?.checked_mul(basis)?);
        let p = next.money("probability")?;
        let discount = Q::ONE.checked_div(Q::ONE.checked_add(rate)?)?;
        let market = Market {
            horizon: card.integer("horizon")?,
            renewal_term: next.integer("term")? as usize,
            renewal_annual: annual(next)?,
            sold: u32::try_from(p.numerator()).map_err(|_| Hold::Arithmetic)?,
            mass: u32::try_from(p.denominator()).map_err(|_| Hold::Arithmetic)?,
            factor_num: u32::try_from(discount.numerator()).map_err(|_| Hold::Arithmetic)?,
            factor_den: u32::try_from(discount.denominator()).map_err(|_| Hold::Arithmetic)?,
        };
        let run = |key: &str| -> Result<Value> {
            let row = card.field(key)?;
            market.value(
                Contract {
                    term: row.integer("term")?,
                    annual: annual(row)?,
                },
                self.window.u,
            )
        };
        let x = run("X")?;
        let y = run("Y")?;
        require(x.scale == y.scale, Hold::Arithmetic)?;
        let d = &x.scale;
        let delta = Difference::new(&x.total, &y.total)?;
        let booked = Difference::new(&x.at_u, &y.at_u)?;
        let residual = Difference::new(&x.total.subtract(&x.at_u)?, &y.total.subtract(&y.at_u)?)?;
        let binding = Difference::new(&x.binding, &y.binding)?;
        let floor = d.times(small(self.comparison()?.money("denominator_floor")?)?);
        let denominator = std::cmp::max(&delta.magnitude, &floor);
        let share = residual.magnitude.reduced(denominator)?;
        let trigger = self.comparison()?.money("extend_above")?;
        let above = residual
            .magnitude
            .times(u32::try_from(trigger.denominator()).map_err(|_| Hold::Arithmetic)?)
            > denominator.times(u32::try_from(trigger.numerator()).map_err(|_| Hold::Arithmetic)?);
        let report = |a: &Value| -> Result<V> {
            Ok(obj([
                ("total", V::string(a.total.reduced(d)?)),
                ("booked", V::string(a.at_u.reduced(d)?)),
                (
                    "residual",
                    V::string(a.total.subtract(&a.at_u)?.reduced(d)?),
                ),
            ]))
        };
        Ok(obj([
            ("X", report(&x)?),
            ("Y", report(&y)?),
            ("delta", delta.fraction(d)?),
            ("booked", booked.fraction(d)?),
            ("residual", residual.fraction(d)?),
            ("share", V::string(share)),
            ("lengthen_next", V::Bool(above)),
            ("bound", value(self.comparison()?.money("tail_bound")?)),
            (
                "display",
                obj([
                    ("truncated", booked.display(d)?),
                    ("binding_only", binding.display(d)?),
                    ("symmetric", delta.display(d)?),
                ]),
            ),
        ]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_free_years_cannot_double_lease() -> Result<()> {
        let m = Market {
            horizon: 3,
            renewal_term: 2,
            renewal_annual: 20,
            sold: 1,
            mass: 2,
            factor_num: 1,
            factor_den: 1,
        };
        let v = m.value(
            Contract {
                term: 1,
                annual: 10,
            },
            1,
        )?;
        // 10 booked, plus half of a two-payment lease and a quarter
        // chance of a one-payment lease after a vacant second year.
        assert_eq!(v.total.reduced(&v.scale)?, "35");
        assert_eq!(v.at_u.reduced(&v.scale)?, "10");
        Ok(())
    }
    #[test]
    fn wide_decimal_crosses_limbs_and_ties_are_even() -> Result<()> {
        let m = Amount::one().times(1_000_000_001);
        assert_eq!(m.times(3_000_000_001).decimal(), "3000000004000000001");
        assert_eq!(m.times(21).reduced(&m.times(35))?, "3/5");
        for (dollars, units) in [(25_000, 2), (35_000, 4)] {
            assert_eq!(
                Difference::new(&m.times(dollars), &Amount::default())?.display(&m)?,
                V::unsigned(units)
            );
        }
        assert_eq!(m.exact(&Amount::default()), Err(Hold::Arithmetic));
        Ok(())
    }
}
