//! Neutral, in-process RateBasis evidence supplied by the selecting owner.
//!
//! This boundary never infers a basis from a source label, selects legal versions,
//! authenticates receipts or advances legal status. The caller supplies the one
//! already-selected movement and exact knowledge cut, then binds these references
//! to its admitted source records. A successful reliance check is only a structural
//! prerequisite; it is not a legal finding, export grant or classified `rbs_` row.
use crate::{
    ClauseId, Digest, RuntimeId, WorldId,
    determinism::{ClassifiedOutput, OutputClass, classify_output_fields},
    hash::Hasher,
    ids::ReceiptId,
};
use std::{fmt, str::FromStr};

pub const MAX_RATE_BASIS_EVIDENCE: usize = 4096;
pub const MAX_RATE_BASIS_TEXT_BYTES: usize = 16 * 1024;

/// The five existing kinds. Unknown is an evidence disposition, never a kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum RateBasisKind {
    Index,
    CostBased,
    Negotiated,
    MarketBased,
    Settlement,
}
impl RateBasisKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Index => "index",
            Self::CostBased => "cost_based",
            Self::Negotiated => "negotiated",
            Self::MarketBased => "market_based",
            Self::Settlement => "settlement",
        }
    }

    /// Parses canonical vocabulary only. This does not classify source evidence.
    pub fn parse(value: &str) -> Result<Self, RateBasisError> {
        match value {
            "index" => Ok(Self::Index),
            "cost_based" => Ok(Self::CostBased),
            "negotiated" => Ok(Self::Negotiated),
            "market_based" => Ok(Self::MarketBased),
            "settlement" => Ok(Self::Settlement),
            _ => Err(RateBasisError::UnrecognizedKind),
        }
    }
}
impl fmt::Display for RateBasisKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
impl FromStr for RateBasisKind {
    type Err = RateBasisError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}

/// A nonempty half-open interval, expressed in UTC Unix seconds. Time owners
/// convert their typed intervals explicitly; core has no reverse time dependency.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct RateBasisInterval {
    start_unix_seconds: i64,
    end_unix_seconds: i64,
}
classify_output_fields!(RateBasisInterval, Exact, {
    start_unix_seconds: Exact,
    end_unix_seconds: Exact,
});
impl RateBasisInterval {
    pub fn new(start_unix_seconds: i64, end_unix_seconds: i64) -> Result<Self, RateBasisError> {
        if start_unix_seconds >= end_unix_seconds
            || end_unix_seconds.checked_sub(start_unix_seconds).is_none()
        {
            return Err(RateBasisError::Invalid("effective interval is empty, reversed or too long"));
        }
        Ok(Self { start_unix_seconds, end_unix_seconds })
    }
    pub const fn start_unix_seconds(self) -> i64 { self.start_unix_seconds }
    pub const fn end_unix_seconds(self) -> i64 { self.end_unix_seconds }
}

/// The same text used as a service and as a tariff item denotes different scope.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RateBasisService {
    Service(String),
    TariffItem(String),
}
classify_output_fields!(RateBasisService, Exact, [
    Service(label: Exact),
    TariffItem(label: Exact),
]);

/// `AllCustomers` needs the owner's explicit scope label. An absent customer
/// scope cannot silently become an all-customer negotiated or settlement basis.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RateBasisCustomerScope {
    Unspecified,
    AllCustomers(String),
    Specific(String),
}
classify_output_fields!(RateBasisCustomerScope, Exact, [
    Unspecified,
    AllCustomers(label: Exact),
    Specific(label: Exact),
]);

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct RateBasisMovement {
    /// Issuer CID: `C` followed by decimal digits, retaining significant zeros.
    pub carrier: String,
    pub origin: String,
    pub destination: String,
    pub service_or_tariff_item: RateBasisService,
    pub customer_scope: RateBasisCustomerScope,
    pub effective: RateBasisInterval,
}
classify_output_fields!(RateBasisMovement, Exact, {
    carrier: Exact,
    origin: Exact,
    destination: Exact,
    service_or_tariff_item: Exact,
    customer_scope: Exact,
    effective: Exact,
});
impl RateBasisMovement {
    fn validate(&self) -> Result<(), RateBasisError> {
        text(&self.carrier)?;
        let digits = self.carrier.strip_prefix('C')
            .ok_or(RateBasisError::Invalid("carrier must be an exact CID"))?;
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit())
            || self.carrier.len() > crate::ids::MAX_ID_BYTES
        {
            return Err(RateBasisError::Invalid("carrier must be an exact CID"));
        }
        text(&self.origin)?;
        text(&self.destination)?;
        match &self.service_or_tariff_item {
            RateBasisService::Service(value) | RateBasisService::TariffItem(value) => text(value)?,
        }
        match &self.customer_scope {
            RateBasisCustomerScope::Unspecified => {},
            RateBasisCustomerScope::AllCustomers(value)
            | RateBasisCustomerScope::Specific(value) => text(value)?,
        }
        Ok(())
    }
}

/// Exact owner-selected knowledge boundary. A timestamp alone is insufficient.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct RateBasisKnowledgeCut {
    pub anchor: RuntimeId,
    pub sequence: u64,
    pub at_unix_seconds: i64,
}
classify_output_fields!(RateBasisKnowledgeCut, Exact, {
    anchor: Exact,
    sequence: Exact,
    at_unix_seconds: Exact,
});

/// The status owner supplies this facet; core neither advances it nor verifies
/// the underlying order. Filed and proposed evidence can support a screen's basis
/// description, but cannot pass the additional operative reliance check.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RateBasisAuthorityStatus {
    Proposed,
    Filed,
    Operative,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct RateBasisAuthority {
    pub fact: RuntimeId,
    pub clause: ClauseId,
    pub status: RateBasisAuthorityStatus,
}
classify_output_fields!(RateBasisAuthority, Exact, {
    fact: Exact,
    clause: Exact,
    status: Exact,
});

/// Keep raw-source SHA-256 distinct from the core BLAKE3 content identity. These
/// bytes are supplied evidence; this type does not hash or authenticate the source.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RateBasisSourceDigest {
    Sha256([u8; 32]),
    Blake3(Digest),
}
classify_output_fields!(RateBasisSourceDigest, BitwisePortable, [
    Sha256(digest: BitwisePortable),
    Blake3(digest: BitwisePortable),
]);

/// One cited source, with its exact original tag and vintage. Missing and empty
/// tags remain distinct. Unresolved or conflicted evidence can lack a locator;
/// a supported basis always retains an exact clause and source locator.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct RateBasisEvidence {
    pub original_tag: Option<String>,
    pub source_vintage: String,
    pub receipt: ReceiptId,
    pub receipt_digest: Digest,
    pub source_digest: RateBasisSourceDigest,
    pub locator: Option<String>,
    pub authority: Option<RateBasisAuthority>,
}
classify_output_fields!(RateBasisEvidence, BitwisePortable, {
    original_tag: Exact,
    source_vintage: Exact,
    receipt: Exact,
    receipt_digest: BitwisePortable,
    source_digest: BitwisePortable,
    locator: Exact,
    authority: Exact,
});

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RateBasisUnresolvedReason {
    Missing,
    Unavailable,
    Unrecognized,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RateBasisDisposition {
    /// An explicit owner-supported binding, never the result of parsing a label.
    Supported(RateBasisKind),
    Unresolved { reason: RateBasisUnresolvedReason, detail: String },
    Conflicted { reason: String },
}
classify_output_fields!(RateBasisDisposition, Exact, [
    Supported(kind: Exact),
    Unresolved { reason: Exact, detail: Exact },
    Conflicted { reason: Exact },
]);

/// Immutable handoff for one selected movement/cut. Citations are sorted without
/// deduplication or normalization, so permutation preserves identity and distinct
/// original tags, receipts and authority rows all survive.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RateBasisHandoff {
    world: WorldId,
    movement: RateBasisMovement,
    cut: RateBasisKnowledgeCut,
    disposition: RateBasisDisposition,
    evidence: Vec<RateBasisEvidence>,
}
classify_output_fields!(RateBasisHandoff, BitwisePortable, {
    world: Exact,
    movement: Exact,
    cut: Exact,
    disposition: Exact,
    evidence: BitwisePortable,
});
impl RateBasisHandoff {
    pub fn new(
        world: WorldId,
        movement: RateBasisMovement,
        cut: RateBasisKnowledgeCut,
        disposition: RateBasisDisposition,
        mut evidence: Vec<RateBasisEvidence>,
    ) -> Result<Self, RateBasisError> {
        movement.validate()?;
        if !cut.anchor.as_str().starts_with("anc_") || cut.sequence == 0 {
            return Err(RateBasisError::Invalid("knowledge cut needs an anchor and positive sequence"));
        }
        if evidence.len() > MAX_RATE_BASIS_EVIDENCE {
            return Err(RateBasisError::Invalid("too many RateBasis citations"));
        }
        for row in &evidence {
            if let Some(tag) = &row.original_tag {
                // Raw tags are retained even when empty, whitespace or unrecognized.
                if tag.len() > MAX_RATE_BASIS_TEXT_BYTES {
                    return Err(RateBasisError::Invalid("source tag exceeds its byte bound"));
                }
            }
            text(&row.source_vintage)?;
            if let Some(locator) = &row.locator { text(locator)?; }
            nonzero(row.receipt_digest.as_bytes())?;
            nonzero(match &row.source_digest {
                RateBasisSourceDigest::Sha256(bytes) => bytes,
                RateBasisSourceDigest::Blake3(digest) => digest.as_bytes(),
            })?;
            if let Some(authority) = &row.authority
                && !authority.fact.as_str().starts_with("lf_")
            {
                return Err(RateBasisError::Invalid("basis authority must refer to a LegalFact"));
            }
        }
        match &disposition {
            RateBasisDisposition::Supported(kind) => {
                if evidence.is_empty() || evidence.iter().any(|row| row.authority.is_none() || row.locator.is_none()) {
                    return Err(RateBasisError::RateBasisJoinMissing);
                }
                if matches!(kind, RateBasisKind::Negotiated | RateBasisKind::Settlement)
                    && movement.customer_scope == RateBasisCustomerScope::Unspecified
                {
                    return Err(RateBasisError::RateBasisJoinMissing);
                }
            },
            RateBasisDisposition::Unresolved { detail, .. } => text(detail)?,
            RateBasisDisposition::Conflicted { reason } => text(reason)?,
        }
        evidence.sort();
        Ok(Self { world, movement, cut, disposition, evidence })
    }

    pub fn world(&self) -> &WorldId { &self.world }
    pub fn movement(&self) -> &RateBasisMovement { &self.movement }
    pub fn cut(&self) -> &RateBasisKnowledgeCut { &self.cut }
    pub fn disposition(&self) -> &RateBasisDisposition { &self.disposition }
    pub fn evidence(&self) -> &[RateBasisEvidence] { &self.evidence }

    /// Checks the supplied disposition only. The consuming adapter must still
    /// bind the movement, cut, sources and authority to its admitted selection.
    pub fn require_basis(&self) -> Result<RateBasisKind, RateBasisError> {
        match &self.disposition {
            RateBasisDisposition::Supported(kind) => Ok(*kind),
            RateBasisDisposition::Unresolved { .. } | RateBasisDisposition::Conflicted { .. } => {
                Err(RateBasisError::RateBasisJoinMissing)
            },
        }
    }

    /// An operative assertion additionally needs every cited authority's
    /// owner-supplied operative status. No filed or proposed row is promoted here.
    pub fn require_operative(&self) -> Result<RateBasisKind, RateBasisError> {
        let kind = self.require_basis()?;
        if self.evidence.iter().any(|row| !matches!(&row.authority,
            Some(authority) if authority.status == RateBasisAuthorityStatus::Operative))
        {
            return Err(RateBasisError::LegalStatusInsufficient);
        }
        Ok(kind)
    }

    /// Stable content fingerprint for this in-process handoff. It is not a new
    /// persisted family or wire format, nor a proof that source evidence is valid.
    pub fn fingerprint(&self) -> Digest {
        let mut out = Hasher::new();
        out.update(b"fpline.core.rate-basis-handoff/1\0");
        bytes(&mut out, &self.world.to_canonical_bytes());
        for value in [&self.movement.carrier, &self.movement.origin, &self.movement.destination] {
            bytes(&mut out, value.as_bytes());
        }
        match &self.movement.service_or_tariff_item {
            RateBasisService::Service(value) => { tag(&mut out, 0); bytes(&mut out, value.as_bytes()); },
            RateBasisService::TariffItem(value) => { tag(&mut out, 1); bytes(&mut out, value.as_bytes()); },
        }
        match &self.movement.customer_scope {
            RateBasisCustomerScope::Unspecified => tag(&mut out, 0),
            RateBasisCustomerScope::AllCustomers(value) => { tag(&mut out, 1); bytes(&mut out, value.as_bytes()); },
            RateBasisCustomerScope::Specific(value) => { tag(&mut out, 2); bytes(&mut out, value.as_bytes()); },
        }
        out.update(&self.movement.effective.start_unix_seconds.to_le_bytes());
        out.update(&self.movement.effective.end_unix_seconds.to_le_bytes());
        bytes(&mut out, self.cut.anchor.as_str().as_bytes());
        out.update(&self.cut.sequence.to_le_bytes());
        out.update(&self.cut.at_unix_seconds.to_le_bytes());
        match &self.disposition {
            RateBasisDisposition::Supported(kind) => { tag(&mut out, 0); bytes(&mut out, kind.as_str().as_bytes()); },
            RateBasisDisposition::Unresolved { reason, detail } => {
                tag(&mut out, 1);
                tag(&mut out, match reason {
                    RateBasisUnresolvedReason::Missing => 0,
                    RateBasisUnresolvedReason::Unavailable => 1,
                    RateBasisUnresolvedReason::Unrecognized => 2,
                });
                bytes(&mut out, detail.as_bytes());
            },
            RateBasisDisposition::Conflicted { reason } => { tag(&mut out, 2); bytes(&mut out, reason.as_bytes()); },
        }
        out.update(&(self.evidence.len() as u64).to_le_bytes());
        for row in &self.evidence {
            optional_text(&mut out, row.original_tag.as_deref());
            bytes(&mut out, row.source_vintage.as_bytes());
            bytes(&mut out, row.receipt.as_str().as_bytes());
            out.update(row.receipt_digest.as_bytes());
            match &row.source_digest {
                RateBasisSourceDigest::Sha256(value) => { tag(&mut out, 0); out.update(value); },
                RateBasisSourceDigest::Blake3(value) => { tag(&mut out, 1); out.update(value.as_bytes()); },
            }
            optional_text(&mut out, row.locator.as_deref());
            match &row.authority {
                None => tag(&mut out, 0),
                Some(authority) => {
                    tag(&mut out, 1);
                    bytes(&mut out, authority.fact.as_str().as_bytes());
                    bytes(&mut out, authority.clause.as_str().as_bytes());
                    tag(&mut out, match authority.status {
                        RateBasisAuthorityStatus::Proposed => 0,
                        RateBasisAuthorityStatus::Filed => 1,
                        RateBasisAuthorityStatus::Operative => 2,
                    });
                },
            }
        }
        out.finalize()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RateBasisError {
    Invalid(&'static str),
    UnrecognizedKind,
    RateBasisJoinMissing,
    LegalStatusInsufficient,
}
impl RateBasisError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::UnrecognizedKind | Self::RateBasisJoinMissing => Some(272),
            Self::LegalStatusInsufficient => Some(222),
            Self::Invalid(_) => None,
        }
    }
}
impl fmt::Display for RateBasisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => f.write_str(reason),
            Self::UnrecognizedKind => f.write_str("272 RateBasisJoinMissing: unrecognized canonical basis kind"),
            Self::RateBasisJoinMissing => f.write_str("272 RateBasisJoinMissing"),
            Self::LegalStatusInsufficient => f.write_str("222 LegalStatusInsufficient"),
        }
    }
}
impl std::error::Error for RateBasisError {}

fn text(value: &str) -> Result<(), RateBasisError> {
    if value.trim().is_empty() || value.len() > MAX_RATE_BASIS_TEXT_BYTES
        || value.chars().any(char::is_control)
    {
        return Err(RateBasisError::Invalid("empty, control-bearing or oversized RateBasis text"));
    }
    Ok(())
}
fn nonzero(value: &[u8; 32]) -> Result<(), RateBasisError> {
    if *value == [0; 32] { return Err(RateBasisError::Invalid("zero evidence digest")); }
    Ok(())
}
fn tag(out: &mut Hasher, value: u8) { out.update(&[value]); }
fn bytes(out: &mut Hasher, value: &[u8]) {
    out.update(&(value.len() as u64).to_le_bytes());
    out.update(value);
}
fn optional_text(out: &mut Hasher, value: Option<&str>) {
    match value {
        None => tag(out, 0),
        Some(value) => { tag(out, 1); bytes(out, value.as_bytes()); },
    }
}
