//! Prefix-checked identities. Parsing never rewrites or renumbers an identity.
//!
//! These constructors check the shared syntax, not whether an object exists.
//! The versioned registry and object stores are responsible for resolution.
use crate::determinism::{ClassifiedOutput, OutputClass, classify_output_fields};
use std::{collections::BTreeMap, fmt, marker::PhantomData, str::FromStr};

pub const MAX_ID_BYTES: usize = 256;

const PLAN_PREFIXES: &[&str] = &[
    "BUDGET-AMEND-",
    "FPLINE-REF-",
    "GATE-DATA-",
    "REFCLASS-",
    "NONGOAL-",
    "ANTIGOAL-",
    "CLOSEPOL-",
    "EFFECT-",
    "GOAL-",
    "GATE-",
    "COST-",
    "EQSET-",
    "RISK-",
    "OPEN-",
    "CELL-",
    "KILL-",
    "INV-",
    "BET-",
    "INT-",
    "ADR-",
    "FMT-",
    "DEC-",
    "SLO-",
    "KEY-",
    "LAW-",
    "SCN-",
    "TRK-",
    "SYS-",
    "NS-",
    "PO-",
    "NL-",
    "OB-",
    "FD-",
    "WP-",
    "BD-",
    "KA-",
    "WF-",
    "Q-",
    "G-",
];
const DOMAIN_PREFIXES: &[&str] = &[
    "SEG-", "NODE-", "STA-", "MTR-", "PT-", "VLV-", "CTR-", "NOM-", "ALC-", "TRF-", "RC-", "ILI-",
    "ANOM-", "DIG-", "ALM-",
];
const RUNTIME_PREFIXES: &[&str] = &[
    "clm_", "lf_", "fc_", "hyp_", "dec_", "anc_", "dsc_", "amb_", "sys_", "eff_", "tok_", "rcpt_",
    "org_", "dir_", "rpt_", "esc_", "pub_", "ep_", "cmp_", "sc_", "dfc_", "ivq_", "obo_", "wcx_",
    "avt_", "ff_", "pkt_", "drf_", "dsa_", "dve_", "mkc_", "lpr_", "sab_", "bil_", "tup_", "curt_",
    "wfr_", "rcl_", "erb_", "vpk_", "rdt_", "fid_", "red_", "gtr_", "trk_", "rfd_", "rhz_", "rbs_",
    "cat_", "cr_", "cbr_", "wch_", "pev_", "odr_", "sch_", "ms_", "alc_", "nom_",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum IdFamily {
    Plan,
    Domain,
    Runtime,
    Milestone,
    Evidence,
    AuditedClaim,
    Hypothesis,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IdError {
    Empty,
    TooLong,
    InvalidCharacter,
    UnknownPrefix,
    WrongPrefix,
    InvalidSuffix,
    InvalidUtf8,
    InvalidWorld,
    InvalidOpid,
    TombstoneAlreadyRegistered,
    TombstoneCycle,
}
impl fmt::Display for IdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "identity is empty",
            Self::TooLong => "identity exceeds its byte bound",
            Self::InvalidCharacter => "identity contains a noncanonical character",
            Self::UnknownPrefix => "identity prefix is not registered in the core prefix contract",
            Self::WrongPrefix => "identity has the wrong typed prefix",
            Self::InvalidSuffix => "identity has a malformed suffix",
            Self::InvalidUtf8 => "identity bytes are not UTF-8",
            Self::InvalidWorld => "world must use one of the four canonical dotted forms",
            Self::InvalidOpid => "OPID must be a nonzero canonical decimal u32",
            Self::TombstoneAlreadyRegistered => "a retired identity cannot be retargeted",
            Self::TombstoneCycle => "a tombstone may not create a resolution cycle",
        })
    }
}
impl std::error::Error for IdError {}

pub(crate) fn segment(value: &str) -> Result<(), IdError> {
    if value.is_empty() {
        return Err(IdError::Empty);
    }
    if value.len() > MAX_ID_BYTES {
        return Err(IdError::TooLong);
    }
    if !value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(IdError::InvalidCharacter);
    }
    if !value.as_bytes()[0].is_ascii_alphanumeric()
        || !value.as_bytes()[value.len() - 1].is_ascii_alphanumeric()
    {
        return Err(IdError::InvalidSuffix);
    }
    Ok(())
}

fn prefixed(value: &str, prefixes: &[&str]) -> Result<(), IdError> {
    if value.len() > MAX_ID_BYTES {
        return Err(IdError::TooLong);
    }
    let prefix = prefixes
        .iter()
        .find(|prefix| value.starts_with(**prefix))
        .ok_or(IdError::WrongPrefix)?;
    segment(&value[prefix.len()..])
}

fn classify(value: &str) -> Result<IdFamily, IdError> {
    if value.is_empty() {
        return Err(IdError::Empty);
    }
    if value.len() > MAX_ID_BYTES {
        return Err(IdError::TooLong);
    }
    for (prefixes, family) in [
        (PLAN_PREFIXES, IdFamily::Plan),
        (DOMAIN_PREFIXES, IdFamily::Domain),
        (RUNTIME_PREFIXES, IdFamily::Runtime),
    ] {
        if let Some(prefix) = prefixes.iter().find(|prefix| value.starts_with(**prefix)) {
            let suffix = &value[prefix.len()..];
            segment(suffix)?;
            if (*prefix == "BD-" && suffix.len() < 3)
                || (*prefix == "FPLINE-REF-" && suffix.len() != 3)
                || (matches!(*prefix, "BD-" | "FPLINE-REF-")
                    && !suffix.bytes().all(|b| b.is_ascii_digit()))
            {
                return Err(IdError::InvalidSuffix);
            }
            if let Some(gate) = value.strip_prefix("GATE-")
                && (!gate.contains('-') || gate.split('-').any(str::is_empty))
            {
                return Err(IdError::InvalidSuffix);
            }
            if *prefix == "INV-" {
                let (area, number) = suffix.rsplit_once('-').ok_or(IdError::InvalidSuffix)?;
                if area.is_empty()
                    || number.len() < 2
                    || !number.bytes().all(|b| b.is_ascii_digit())
                {
                    return Err(IdError::InvalidSuffix);
                }
            }
            return Ok(family);
        }
    }
    let bytes = value.as_bytes();
    if bytes.len() == 2 && bytes[0] == b'M' && (b'0'..=b'6').contains(&bytes[1]) {
        return Ok(IdFamily::Milestone);
    }
    if bytes.len() >= 4
        && matches!(bytes[0], b'E' | b'C')
        && bytes[1..].iter().all(u8::is_ascii_digit)
    {
        return Ok(if bytes[0] == b'E' {
            IdFamily::Evidence
        } else {
            IdFamily::AuditedClaim
        });
    }
    if value.starts_with("H-B") || value.starts_with("H-P") {
        let (section, number) = value[3..].split_once('-').ok_or(IdError::InvalidSuffix)?;
        if !section.is_empty()
            && !number.is_empty()
            && section
                .bytes()
                .chain(number.bytes())
                .all(|b| b.is_ascii_digit())
        {
            return Ok(IdFamily::Hypothesis);
        }
        return Err(IdError::InvalidSuffix);
    }
    Err(IdError::UnknownPrefix)
}

mod sealed {
    pub trait Sealed {}
}
pub trait IdKind: sealed::Sealed {
    fn validate(value: &str) -> Result<(), IdError>;
}

/// Identity with a compile-time object kind.
///
/// ```compile_fail
/// use fpline_core::{ClaimId, MeterId};
/// fn read_meter(_: MeterId) {}
/// read_meter(ClaimId::parse("clm_a1").unwrap());
/// ```
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Id<K: IdKind> {
    text: String,
    kind: PhantomData<K>,
}
impl<K: IdKind> Id<K> {
    pub fn new(value: impl Into<String>) -> Result<Self, IdError> {
        let text = value.into();
        K::validate(&text)?;
        Ok(Self {
            text,
            kind: PhantomData,
        })
    }
    pub fn parse(value: &str) -> Result<Self, IdError> {
        Self::new(value)
    }
    pub fn as_str(&self) -> &str {
        &self.text
    }
    pub fn into_string(self) -> String {
        self.text
    }
    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        self.text.as_bytes().to_vec()
    }
    pub fn from_canonical_bytes(bytes: &[u8]) -> Result<Self, IdError> {
        Self::parse(std::str::from_utf8(bytes).map_err(|_| IdError::InvalidUtf8)?)
    }
}
impl<K: IdKind> fmt::Display for Id<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}
impl<K: IdKind> FromStr for Id<K> {
    type Err = IdError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}
impl<K: IdKind> AsRef<str> for Id<K> {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}
impl<K: IdKind> ClassifiedOutput for Id<K> {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
    const FIELD_CLASSES: &'static [(&'static str, OutputClass)] = {
        let _: fn(&Self) = |value| {
            let Self { text: _, kind: _ } = value;
        };
        &[("text", OutputClass::Exact), ("kind", OutputClass::Exact)]
    };
}

macro_rules! id_kind {
    ($tag:ident, $alias:ident, $validator:expr) => {
        #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
        pub enum $tag {}
        impl sealed::Sealed for $tag {}
        impl IdKind for $tag {
            fn validate(value: &str) -> Result<(), IdError> {
                ($validator)(value)
            }
        }
        pub type $alias = Id<$tag>;
    };
}
id_kind!(Plan, PlanId, |value: &str| {
    match classify(value)? {
        IdFamily::Domain | IdFamily::Runtime => Err(IdError::WrongPrefix),
        _ => Ok(()),
    }
});
id_kind!(Domain, DomainId, |value: &str| {
    if classify(value)? == IdFamily::Domain {
        Ok(())
    } else {
        Err(IdError::WrongPrefix)
    }
});
id_kind!(Runtime, RuntimeId, |value: &str| {
    if classify(value)? == IdFamily::Runtime {
        Ok(())
    } else {
        Err(IdError::WrongPrefix)
    }
});
id_kind!(Basis, BasisId, |value: &str| {
    if value == "SI" {
        Ok(())
    } else {
        prefixed(value, &["BASE-", "BTU-"])
    }
});
id_kind!(Claim, ClaimId, |value: &str| prefixed(value, &["clm_"]));
id_kind!(Meter, MeterId, |value: &str| prefixed(value, &["MTR-"]));
id_kind!(Tariff, TariffId, |value: &str| prefixed(value, &["TRF-"]));
id_kind!(Calendar, CalendarId, |value: &str| prefixed(
    value,
    &["CAL-", "CALENDAR-", "GASCAL-"]
));
id_kind!(Clause, ClauseId, |value: &str| prefixed(
    value,
    &["CLAUSE-", "TRF-"]
));
id_kind!(Rule, RuleId, |value: &str| prefixed(
    value,
    &["RULE-", "ROUND-", "LAW-"]
));
id_kind!(Segment, SegmentId, |value: &str| prefixed(value, &["SEG-"]));
id_kind!(Node, NodeId, |value: &str| prefixed(value, &["NODE-"]));
id_kind!(Anchor, AnchorId, |value: &str| prefixed(value, &["anc_"]));
id_kind!(Receipt, ReceiptId, |value: &str| prefixed(
    value,
    &["rcpt_"]
));
id_kind!(Point, PointId, |value: &str| prefixed(value, &["PT-"]));
id_kind!(Contract, ContractId, |value: &str| prefixed(value, &["CTR-"]));
id_kind!(Nomination, NominationId, |value: &str| prefixed(value, &["nom_"]));
id_kind!(ScheduledQuantity, ScheduledQuantityId, |value: &str| prefixed(
    value,
    &["sch_"]
));
id_kind!(MeasurementVintage, MeasurementVintageId, |value: &str| prefixed(
    value,
    &["ms_"]
));
id_kind!(Allocation, AllocationId, |value: &str| prefixed(value, &["alc_"]));
id_kind!(CurtailmentEvent, CurtailmentEventId, |value: &str| prefixed(
    value,
    &["curt_"]
));

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ParsedId {
    text: String,
    family: IdFamily,
}
impl ParsedId {
    pub fn parse(value: &str) -> Result<Self, IdError> {
        Ok(Self {
            text: value.to_owned(),
            family: classify(value)?,
        })
    }
    pub fn as_str(&self) -> &str {
        &self.text
    }
    pub const fn family(&self) -> IdFamily {
        self.family
    }
    pub fn area(&self) -> Option<&str> {
        self.text
            .strip_prefix("INV-")
            .or_else(|| self.text.strip_prefix("GATE-"))
            .and_then(|suffix| suffix.rsplit_once('-').map(|(area, _)| area))
    }
}
impl fmt::Display for ParsedId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}
impl FromStr for ParsedId {
    type Err = IdError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}
classify_output_fields!(ParsedId, Exact, {
    text: Exact,
    family: Exact,
});

/// Tombstones loaded by the registry owner. An insert is append-only; it never
/// rewrites a parsed ID, and an existing retirement cannot be retargeted.
#[derive(Clone, Debug, Default)]
pub struct Tombstones(BTreeMap<ParsedId, ParsedId>);
impl Tombstones {
    pub fn insert(&mut self, retired: ParsedId, replacement: ParsedId) -> Result<(), IdError> {
        if self.0.contains_key(&retired) {
            return Err(IdError::TombstoneAlreadyRegistered);
        }
        if retired.family != replacement.family {
            return Err(IdError::WrongPrefix);
        }
        let mut next = &replacement;
        loop {
            if next == &retired {
                return Err(IdError::TombstoneCycle);
            }
            match self.0.get(next) {
                Some(successor) => next = successor,
                None => break,
            }
        }
        self.0.insert(retired, replacement);
        Ok(())
    }
    pub fn replacement(&self, retired: &ParsedId) -> Option<&ParsedId> {
        self.0.get(retired)
    }
    pub fn resolve<'a>(&'a self, original: &'a ParsedId) -> &'a ParsedId {
        let mut current = original;
        while let Some(next) = self.0.get(current) {
            current = next;
        }
        current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_prefix_parse() {
        assert!(PlanId::parse("BD-012").is_ok());
        assert_eq!(ParsedId::parse("INV-RB-03").unwrap().area(), Some("RB"));
        assert!(ClaimId::parse("clm_0a123").is_ok());
        assert!(MeterId::parse("MTR-receipt-1").is_ok());
        for bad in [
            "mtr-1",
            "UNKNOWN-123",
            "M7",
            "BD-12",
            "INV-RB",
            "GATE-A",
            "GATE-A--01",
            "FPLINE-REF-0001",
            "clm_",
            "clm_a:b",
            "MTR-a/b",
        ] {
            assert!(ParsedId::parse(bad).is_err(), "{bad}");
        }
        assert!(ClaimId::parse("MTR-a").is_err());
        assert!(BasisId::parse("BASE-US-1473-60F-DRY").is_ok());
        assert!(BasisId::parse("BTU-IT").is_ok());
        assert!(BasisId::parse("SI").is_ok());
        assert!(BasisId::parse("BTU-").is_err());
    }

    #[test]
    fn every_published_prefix_has_one_family() {
        for (prefixes, family) in [
            (PLAN_PREFIXES, IdFamily::Plan),
            (DOMAIN_PREFIXES, IdFamily::Domain),
            (RUNTIME_PREFIXES, IdFamily::Runtime),
        ] {
            for prefix in prefixes {
                let suffix = match *prefix {
                    "INV-" | "GATE-" => "CORE-01",
                    _ => "001",
                };
                assert_eq!(
                    ParsedId::parse(&format!("{prefix}{suffix}"))
                        .unwrap()
                        .family(),
                    family
                );
            }
        }
        for value in [
            "M0",
            "M6",
            "E001",
            "C123",
            "H-B7-12",
            "H-P3-1",
            "GATE-EOS-NIST",
            "GATE-OSN-REGIME",
            "GATE-DATA-01",
        ] {
            assert_eq!(value.parse::<PlanId>().unwrap().to_string(), value);
        }
    }

    #[test]
    fn retired_id_keeps_its_identity_and_resolves() {
        let retired = ParsedId::parse("FPLINE-REF-381").unwrap();
        let replacement = ParsedId::parse("FPLINE-REF-301").unwrap();
        let mut registry = Tombstones::default();
        registry
            .insert(retired.clone(), replacement.clone())
            .unwrap();
        assert_eq!(retired.as_str(), "FPLINE-REF-381");
        assert_eq!(registry.replacement(&retired), Some(&replacement));
        assert_eq!(registry.resolve(&retired), &replacement);
        assert_eq!(
            registry.insert(retired.clone(), replacement.clone()),
            Err(IdError::TombstoneAlreadyRegistered)
        );
        assert_eq!(
            registry.insert(replacement, retired),
            Err(IdError::TombstoneCycle)
        );
    }

    #[test]
    fn canonical_bytes_preserve_order_and_identity() {
        let id = MeterId::parse("MTR-alpha-012").unwrap();
        assert_eq!(
            MeterId::from_canonical_bytes(&id.to_canonical_bytes()).unwrap(),
            id
        );
        let mut a = BTreeMap::new();
        let mut b = BTreeMap::new();
        for value in ["MTR-c", "MTR-b", "MTR-a"] {
            a.insert(MeterId::parse(value).unwrap(), 1);
        }
        for value in ["MTR-a", "MTR-c", "MTR-b"] {
            b.insert(MeterId::parse(value).unwrap(), 1);
        }
        assert_eq!(
            a.keys().map(Id::to_canonical_bytes).collect::<Vec<_>>(),
            b.keys().map(Id::to_canonical_bytes).collect::<Vec<_>>()
        );
    }
}
