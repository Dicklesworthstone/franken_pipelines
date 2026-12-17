//! Exact movement comparison for the synthetic gas book. The bridge maps
//! accounts one to one and can explain a presentation change without posting
//! a second set of journal entries. All signs are debit positive.
use super::{Error, ScopeId, UsdMoney, entries, reconcile};
use std::collections::{BTreeMap, BTreeSet};

pub const REASONS: &str = include_str!("../../../registries/basis_reasons.toml");

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Movement {
    pub ferc: UsdMoney,
    pub reasons: BTreeMap<ScopeId, UsdMoney>,
    pub gaap: UsdMoney,
}

/// A failed comparison identifies the first inconsistency in deterministic
/// order without presenting any unreconciled amount as a valid movement.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Difference {
    pub error: Error,
    pub kind: &'static str,
    pub account: Option<String>,
}

fn difference(kind: &'static str, account: Option<&str>) -> Difference {
    Difference {
        error: Error::UnreasonedBridge,
        kind,
        account: account.map(str::to_owned),
    }
}

impl From<Error> for Difference {
    fn from(error: Error) -> Self {
        Self {
            error,
            kind: "invalid_calculation",
            account: None,
        }
    }
}

/// Compare every account, including zero-net turnovers. A missing account
/// is different from a reported zero. Only a named adjustment can introduce
/// a new destination. Never infer the amount from a residual.
pub fn gas_movements(
    ferc: &BTreeMap<String, UsdMoney>,
    reported: &BTreeMap<String, UsdMoney>,
    adjustments: &[(ScopeId, UsdMoney)],
) -> Result<BTreeMap<String, Movement>, Difference> {
    let invalid = Error::Invalid("basis reason registry");
    if ferc.is_empty() {
        return Err(difference("empty_register", None));
    }
    let mut accounts: BTreeSet<&str> = ferc.keys().map(String::as_str).collect();
    let mut changes = BTreeMap::<&str, BTreeMap<ScopeId, UsdMoney>>::new();
    let mut rules = BTreeMap::new();
    for row in entries(REASONS) {
        let (code, spec) = row?;
        if rules.insert(code, spec).is_some() {
            return Err(invalid.into());
        }
    }
    for (reason, amount) in adjustments {
        let spec = rules
            .get(reason.as_str())
            .ok_or_else(|| difference("unsupported_reason", None))?;
        let mut parts = spec.split('|');
        let (Some(debit), Some(credit), Some("bounded_by_source_credit"), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(invalid.into());
        };
        if debit == credit || debit.is_empty() || credit.is_empty() {
            return Err(invalid.into());
        }
        if amount.minor() <= 0 {
            return Err(difference("nonpositive_amount", Some(debit)));
        }
        let offset = UsdMoney::new(-amount.minor());
        if ferc
            .get(debit)
            .is_none_or(|source| source.minor() > offset.minor())
        {
            return Err(difference("source_credit_exceeded", Some(debit)));
        }
        for (account, delta) in [(debit, *amount), (credit, offset)] {
            accounts.insert(account);
            if changes
                .entry(account)
                .or_default()
                .insert(reason.clone(), delta)
                .is_some()
            {
                return Err(difference("duplicate_reason", Some(account)));
            }
        }
    }
    if let Some(name) = accounts.iter().find(|name| !reported.contains_key(**name)) {
        return Err(difference("missing_account", Some(name)));
    }
    if let Some(name) = reported
        .keys()
        .find(|name| !accounts.contains(name.as_str()))
    {
        return Err(difference("unexpected_account", Some(name)));
    }
    let mut result = BTreeMap::new();
    let mut total = 0_i128;
    for account in accounts {
        let ferc = ferc.get(account).copied().unwrap_or(UsdMoney::new(0));
        let gaap = *reported
            .get(account)
            .ok_or_else(|| difference("missing_account", Some(account)))?;
        let reasons = changes.remove(account).unwrap_or_default();
        let terms: Vec<_> = reasons
            .iter()
            .map(|(name, delta)| (name.clone(), *delta))
            .collect();
        match reconcile(ferc, gaap, &terms) {
            Ok(()) => {}
            Err(Error::UnreasonedBridge) => {
                return Err(difference("unexplained_movement", Some(account)));
            }
            Err(e) => return Err(e.into()),
        }
        total = total.checked_add(gaap.minor()).ok_or(Error::Arithmetic)?;
        result.insert(
            account.to_owned(),
            Movement {
                ferc,
                reasons,
                gaap,
            },
        );
    }
    if total != 0 {
        return Err(difference("unbalanced_schedule", None));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amounts(rows: &[(&str, i128)]) -> BTreeMap<String, UsdMoney> {
        rows.iter()
            .map(|(k, n)| (k.to_string(), UsdMoney::new(*n)))
            .collect()
    }

    #[test]
    fn every_removal_cent_has_two_explanations_and_a_source_limit() {
        let ferc = amounts(&[("108", -101), ("403", 101), ("131", 0)]);
        let reason = ScopeId::parse("CostOfRemovalReclass").unwrap();
        for n in 1..=102 {
            let target = amounts(&[("108", n - 101), ("254", -n), ("403", 101), ("131", 0)]);
            let change = (reason.clone(), UsdMoney::new(n));
            let actual = gas_movements(&ferc, &target, std::slice::from_ref(&change));
            if n > 101 {
                assert_eq!(
                    actual,
                    Err(difference("source_credit_exceeded", Some("108")))
                );
                continue;
            }
            let result = actual.unwrap();
            assert_eq!(result["108"].reasons[&reason].minor(), n);
            assert_eq!(result["254"].reasons[&reason].minor(), -n);
            assert_eq!(result["131"].gaap.minor(), 0);
            assert!(gas_movements(&ferc, &target, &[change.clone(), change]).is_err());
        }
    }

    #[test]
    fn a_balanced_substitution_or_plug_still_fails_514() {
        let ferc = amounts(&[("108", -100), ("403", 100), ("131", 0)]);
        assert!(gas_movements(&ferc, &ferc, &[]).is_ok());
        for gaap in [
            amounts(&[("108", -99), ("403", 99), ("131", 0)]),
            amounts(&[("108", -100), ("403", 100)]),
            amounts(&[("108", -100), ("403", 100), ("254", 0)]),
            amounts(&[("108", -100), ("403", 100), ("131", 0), ("254", 0)]),
        ] {
            assert_eq!(
                gas_movements(&ferc, &gaap, &[]).unwrap_err().error.code(),
                Some(514)
            );
        }
        let gaap = amounts(&[("108", -99), ("403", 100), ("131", 0), ("254", -1)]);
        for (reason, amount) in [
            ("TaxBasis", 1),
            ("plug", 1),
            ("CostOfRemovalReclass", 0),
            ("CostOfRemovalReclass", -1),
            ("CostOfRemovalReclass", 2),
        ] {
            let line = (ScopeId::parse(reason).unwrap(), UsdMoney::new(amount));
            assert_eq!(
                gas_movements(&ferc, &gaap, &[line])
                    .unwrap_err()
                    .error
                    .code(),
                Some(514)
            );
        }
    }
}
