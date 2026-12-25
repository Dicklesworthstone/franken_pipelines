//! The registered refusals (§7.6): each code has one name and one exit, and `registries/refusals.toml` is where they live.
#[cfg(any(feature = "m0", feature = "m3"))]
use crate::daemon::{ServiceNode, ServiceReply};
use fpline_envelope::ExitCode;
use std::{collections::BTreeMap, sync::OnceLock};

const REGISTRY: &str = include_str!("../../../registries/refusals.toml");

/// The registered name and exit of a refusal code.
pub(crate) fn registered(code: u16) -> Option<(&'static str, ExitCode)> {
    static ROWS: OnceLock<BTreeMap<u16, (&'static str, ExitCode)>> = OnceLock::new();
    ROWS.get_or_init(rows).get(&code).copied()
}

/// The name and reason a refusal goes out with. The name is the registry's; a caller's own name for the case goes in front
/// of its reason, so the reply still says which case it was. If the caller's exit isn't the registered one, the pair is
/// already wrong and the registry's name would hide that, so the caller's name stays.
pub(crate) fn worded(code: u16, name: &str, why: &str, exit: ExitCode) -> (String, String) {
    match registered(code) {
        Some((own, at)) if at == exit && own != name => (own.to_owned(), format!("{name}: {why}")),
        _ => (name.to_owned(), why.to_owned()),
    }
}

#[cfg(any(feature = "m0", feature = "m3"))]
impl ServiceNode {
    /// Refuses under the code's registered name and exit. The caller gives only its reason.
    pub(crate) fn refuse(&self, verb: &str, code: u16, why: &str) -> ServiceReply {
        debug_assert!(registered(code).is_some(), "{code} isn't in the registry, or has no single exit");
        // A code nobody registered goes out whole as 201, never as its own number under another code's name.
        let (code, (name, exit)) = registered(code).map_or((201, ("NoClaimInDomain", ExitCode::DomainLaw)), |row| (code, row));
        self.reply_refusal(verb, code, name, why, exit, vec![])
    }
}

fn rows() -> BTreeMap<u16, (&'static str, ExitCode)> {
    let value = |row: &'static str, key: &str| {
        row.lines().find_map(|l| l.strip_prefix(key)?.trim_start().strip_prefix('=')).map(|v| v.trim().trim_matches('"'))
    };
    REGISTRY
        .split("[[refusal]]")
        .skip(1)
        .filter_map(|row| {
            // Code 507 exits 0 or 8 with the freshness policy, so it has no single exit and its callers choose.
            let exit = value(row, "exit")?.parse::<u8>().ok().and_then(|e| ExitCode::try_from(e).ok())?;
            Some((value(row, "code")?.parse().ok()?, (value(row, "name")?, exit)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_envelope::FreshnessPolicy;

    #[test]
    fn a_callers_own_name_moves_in_front_of_its_reason() {
        let said = |code, name, exit| worded(code, name, "Not at this cut.", exit);
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(said(201, "RecordNotFound", ExitCode::DomainLaw), pair("NoClaimInDomain", "RecordNotFound: Not at this cut."));
        assert_eq!(said(561, "StaleWitness", ExitCode::Conflict), pair("StaleAnchor", "StaleWitness: Not at this cut."));
        // A registered name is left alone, and so is any code sent with an exit that isn't its own.
        assert_eq!(said(201, "NoClaimInDomain", ExitCode::DomainLaw), pair("NoClaimInDomain", "Not at this cut."));
        assert_eq!(said(201, "InvalidArg", ExitCode::Usage), pair("InvalidArg", "Not at this cut."));
        assert_eq!(said(507, "FoundationStale", ExitCode::Verification), pair("FoundationStale", "Not at this cut."));
    }

    #[test]
    fn every_registered_code_is_read_and_exits_as_its_family_does() {
        let all = rows();
        assert_eq!(all.len() + 1, REGISTRY.matches("[[refusal]]").count(), "all but 507");
        assert_eq!(all[&131], ("InfeasibleBoundary", ExitCode::DomainLaw));
        assert!(!all.contains_key(&507) && registered(999).is_none());
        for (code, (name, exit)) in all {
            assert!(!name.is_empty());
            if let Ok(family) = ExitCode::for_refusal(code, FreshnessPolicy::Warning) {
                assert_eq!(exit, family, "{code}");
            }
        }
    }
}
