//! Signed conserving LargestRemainder allocation.
//!
//! Credits are split by magnitude and their sign restored. Thus negating a total
//! negates every share. Equal remainders resolve by canonical recipient bytes,
//! independently of arrival order; zero-weight shares never receive a remainder.
use crate::{Money, MoneyError};
use fpline_units::{ClassifiedOutput, OutputClass, RuleId, Source};

pub const MAX_RECIPIENTS: usize = 100_000;
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LargestRemainderRule {
    id: RuleId,
    source: Source,
}
impl LargestRemainderRule {
    pub fn new(id: RuleId, source: Source) -> Result<Self, MoneyError> {
        if !id.as_str().starts_with("ROUND-") {
            return Err(MoneyError::Invalid("allocation rule id"));
        }
        Ok(Self { id, source })
    }
    pub fn id(&self) -> &RuleId {
        &self.id
    }
    pub fn source(&self) -> &Source {
        &self.source
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Share {
    pub recipient: String,
    pub weight: u128,
}
impl Share {
    pub fn new(recipient: impl Into<String>, weight: u128) -> Result<Self, MoneyError> {
        let recipient = recipient.into();
        validate_recipient(&recipient)?;
        Ok(Self { recipient, weight })
    }
}
fn validate_recipient(value: &str) -> Result<(), MoneyError> {
    if value.is_empty()
        || value.len() > 256
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        || !value.as_bytes()[0].is_ascii_alphanumeric()
        || !value.as_bytes()[value.len() - 1].is_ascii_alphanumeric()
    {
        return Err(MoneyError::Invalid("canonical allocation recipient"));
    }
    Ok(())
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Allocation {
    pub recipient: String,
    pub amount: Money,
    pub weight: u128,
    /// Magnitude of the discarded fractional minor unit over weight_sum.
    pub remainder: u128,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllocationReceipt {
    pub total: Money,
    pub rule: LargestRemainderRule,
    pub weight_sum: u128,
    pub allocations: Vec<Allocation>,
}
impl ClassifiedOutput for AllocationReceipt {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

pub fn split(
    total: Money,
    shares: &[Share],
    rule: &LargestRemainderRule,
) -> Result<AllocationReceipt, MoneyError> {
    if shares.is_empty() {
        return Err(MoneyError::EmptyAllocation);
    }
    if shares.len() > MAX_RECIPIENTS {
        return Err(MoneyError::Invalid("allocation recipient count"));
    }
    let mut ordered = shares.to_vec();
    for share in &ordered {
        validate_recipient(&share.recipient)?;
    }
    ordered.sort_by(|a, b| a.recipient.cmp(&b.recipient));
    if ordered
        .windows(2)
        .any(|pair| pair[0].recipient == pair[1].recipient)
    {
        return Err(MoneyError::DuplicateRecipient);
    }
    let weight_sum = ordered.iter().try_fold(0_u128, |sum, share| {
        sum.checked_add(share.weight).ok_or(MoneyError::Overflow)
    })?;
    if weight_sum == 0 {
        return Err(MoneyError::ZeroTotalWeight);
    }
    let magnitude = total.minor().unsigned_abs();
    let mut pieces = Vec::with_capacity(ordered.len());
    let mut allocated = 0_u128;
    for share in ordered {
        let (whole, remainder) = mul_div_rem(magnitude, share.weight, weight_sum)?;
        allocated = allocated.checked_add(whole).ok_or(MoneyError::Overflow)?;
        pieces.push((share, whole, remainder));
    }
    let unallocated = magnitude
        .checked_sub(allocated)
        .ok_or(MoneyError::Overflow)?;
    let extra = usize::try_from(unallocated).map_err(|_| MoneyError::Overflow)?;
    let mut ranking: Vec<usize> = (0..pieces.len()).collect();
    ranking.sort_by(|&left, &right| {
        pieces[right]
            .2
            .cmp(&pieces[left].2)
            .then_with(|| pieces[left].0.recipient.cmp(&pieces[right].0.recipient))
    });
    if extra > ranking.len() {
        return Err(MoneyError::Invalid("allocation remainder bound"));
    }
    for &index in ranking.iter().take(extra) {
        if pieces[index].2 == 0 {
            return Err(MoneyError::Invalid("zero allocation remainder"));
        }
        pieces[index].1 = pieces[index].1.checked_add(1).ok_or(MoneyError::Overflow)?;
    }
    let mut allocations = Vec::with_capacity(pieces.len());
    for (share, whole, remainder) in pieces {
        let minor = signed_magnitude(whole, total.minor() < 0)?;
        allocations.push(Allocation {
            recipient: share.recipient,
            weight: share.weight,
            remainder,
            amount: Money::new(total.ccy(), minor),
        });
    }
    Ok(AllocationReceipt {
        total,
        rule: rule.clone(),
        weight_sum,
        allocations,
    })
}
fn signed_magnitude(value: u128, negative: bool) -> Result<i128, MoneyError> {
    if negative && value == 1_u128 << 127 {
        return Ok(i128::MIN);
    }
    let value = i128::try_from(value).map_err(|_| MoneyError::Overflow)?;
    Ok(if negative { -value } else { value })
}

/// Exact floor(a*b/d) and remainder without forming the potentially 256-bit
/// product. The allocation invariant b<=d bounds every quotient by a.
fn mul_div_rem(a: u128, b: u128, d: u128) -> Result<(u128, u128), MoneyError> {
    if d == 0 || b > d {
        return Err(MoneyError::Invalid("allocation ratio"));
    }
    let mut quotient = 0_u128;
    let mut remainder = 0_u128;
    for bit in (0..128).rev() {
        let mut carry = 0_u128;
        if remainder >= d - remainder {
            remainder -= d - remainder;
            carry = 1;
        } else {
            remainder += remainder;
        }
        if (a >> bit) & 1 != 0 {
            if remainder >= d - b {
                remainder -= d - b;
                carry += 1;
            } else {
                remainder += b;
            }
        }
        quotient = quotient
            .checked_mul(2)
            .and_then(|q| q.checked_add(carry))
            .ok_or(MoneyError::Overflow)?;
    }
    Ok((quotient, remainder))
}

#[cfg(test)]
mod tests {
    use super::mul_div_rem;
    #[test]
    fn bounded_product_division_matches_small_independent_integer_arithmetic() {
        for a in 0..32_u128 {
            for d in 1..24_u128 {
                for b in 0..=d {
                    assert_eq!(mul_div_rem(a, b, d).unwrap(), (a * b / d, a * b % d));
                }
            }
        }
        assert_eq!(
            mul_div_rem(u128::MAX, u128::MAX, u128::MAX).unwrap(),
            (u128::MAX, 0)
        );
        assert_eq!(
            mul_div_rem(1_u128 << 127, 1, u128::MAX).unwrap(),
            (0, 1_u128 << 127)
        );
    }
}
