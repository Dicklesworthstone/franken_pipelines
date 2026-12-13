//! BD-128. Classify a *single* movement, customer scope and effective interval
//! from admitted, source-verified eTariff excerpts. The selecting owner must
//! authorize the entire source set, attest the item/interval mapping and
//! select complete clauses before calling. Split a changed basis upstream.
//! No source text is retained here, rendered as instructions, or used to
//! establish legal status. Results are diagnostics, independent of the
//! owner's existing interpretation, revenue determinants and Page 700 values.

use crate::TariffFlags;
use fpline_claim::{
    LegalFactId, SourceSha256, UntrustedTextAdmission, UntrustedTextData, UntrustedTextSource,
};
use fpline_core::{
    ClauseId, Digest,
    hash::{Hasher, sha256_bytes},
    rate_basis::{
        MAX_RATE_BASIS_TEXT_BYTES, RateBasisCustomerScope, RateBasisDisposition, RateBasisError,
        RateBasisHandoff, RateBasisKind, RateBasisService, RateBasisSourceDigest,
        RateBasisUnresolvedReason,
    },
};
use std::collections::{BTreeMap, BTreeSet};

pub const RULES_VERSION: &str = "fpline.tariff.rate-basis/1";

/// A borrowed data slot. No text-bearing Debug, output field or action conversion.
pub struct BasisClause<'a> {
    id: &'a ClauseId,
    fact: Option<LegalFactId>,
    source: SourceSha256,
    text: &'a str,
    start: usize,
    end: usize,
    sha256: SourceSha256,
    admission: Option<&'a UntrustedTextAdmission>,
}

impl<'a> BasisClause<'a> {
    /// The decoded-field adapter. The caller verifies the raw XML and extracts
    /// exactly [start, end) from record_plain_text under current text rights.
    /// Its LegalFact supplies the independent decoded-text SHA-256.
    pub fn decoded(
        id: &'a ClauseId,
        source: SourceSha256,
        text: &'a str,
        start: usize,
        end: usize,
        sha256: SourceSha256,
    ) -> Self {
        Self {
            id,
            fact: None,
            source,
            text,
            start,
            end,
            sha256,
            admission: None,
        }
    }

    /// Pin the exact LegalFact as well as the clause and source. Required
    /// when different versions reuse a clause ID within one export.
    pub fn for_fact(mut self, fact: LegalFactId) -> Self {
        self.fact = Some(fact);
        self
    }

    /// Direct UTF-8 captures may also carry the authorized BD-115 data view.
    /// The opaque data object does not release text. Check the caller's bytes
    /// against its precise digest and offsets, and reject quarantined spans.
    pub fn projected(
        id: &'a ClauseId,
        text: &'a str,
        data: &'a UntrustedTextData,
    ) -> Result<Self, RateBasisError> {
        let UntrustedTextSource::Utf8 { admission, span } = data.source() else {
            return Err(RateBasisError::Invalid("expected UTF-8 tariff source span"));
        };
        if !data.quarantine().is_empty() {
            return Err(RateBasisError::Invalid("quarantined tariff source span"));
        }
        let mut clause = Self::decoded(
            id,
            admission.capture_sha256,
            text,
            span.start,
            span.end,
            data.text_sha256(),
        );
        clause.admission = Some(admission);
        Ok(clause)
    }
}

/// One finding per selected authority in the neutral handoff's canonical order.
/// Absence of a recourse statement is distinct from a stated unavailability.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClauseFinding {
    pub clause: ClauseId,
    pub kind: Option<RateBasisKind>,
    pub recourse_available: Option<bool>,
    pub text_start: usize,
    pub text_end: usize,
    pub text_sha256: SourceSha256,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Classification {
    pub handoff: RateBasisHandoff,
    pub findings: Vec<ClauseFinding>,
    pub flags: TariffFlags,
}

impl Classification {
    /// The handoff already commits to scope, cut, each authority, location,
    /// source and vintage. Bind each ordered finding to that same evidence.
    pub fn fingerprint(&self) -> Digest {
        let mut out = Hasher::new();
        out.update(RULES_VERSION.as_bytes()).update(&[0]);
        out.update(self.handoff.fingerprint().as_bytes());
        for item in &self.findings {
            out.update(item.clause.as_str().as_bytes()).update(&[0]);
            out.update(&(item.text_start as u64).to_le_bytes());
            out.update(&(item.text_end as u64).to_le_bytes());
            out.update(item.text_sha256.as_bytes());
            out.update(
                item.kind
                    .map_or("unknown", RateBasisKind::as_str)
                    .as_bytes(),
            )
            .update(&[0]);
            out.update(&[match item.recourse_available {
                None => 0,
                Some(false) => 1,
                Some(true) => 2,
            }]);
        }
        out.finalize()
    }
}

/// Match citations one-to-one, independent of input order. A missing,
/// duplicated, altered or unrelated excerpt is a broken join (272), unlike
/// a verified excerpt whose language the rules cannot resolve.
pub fn classify(
    selected: &RateBasisHandoff,
    clauses: &[BasisClause<'_>],
) -> Result<Classification, RateBasisError> {
    use RateBasisError::RateBasisJoinMissing;
    if clauses.len() != selected.evidence().len() {
        return Err(RateBasisJoinMissing);
    }
    let pin_facts = clauses.iter().any(|c| c.fact.is_some());
    let mut remaining = BTreeMap::new();
    for clause in clauses {
        let key = (clause.id, *clause.source.as_bytes(), clause.fact);
        // An admitted capture and a legal selection have independent cell
        // sequences, but must belong to the same world and whole-cut anchor.
        if let Some(admission) = clause.admission
            && (&admission.world != selected.world()
                || admission.cut.anchor() != &selected.cut().anchor
                || admission.cut.at().unix_seconds() != selected.cut().at_unix_seconds)
        {
            return Err(RateBasisJoinMissing);
        }
        if clause.text.is_empty()
            || clause.text.len() > MAX_RATE_BASIS_TEXT_BYTES
            || clause.end.checked_sub(clause.start) != Some(clause.text.len())
            || sha256_bytes(clause.text.as_bytes()) != *clause.sha256.as_bytes()
            || remaining.insert(key, clause).is_some()
        {
            return Err(RateBasisJoinMissing);
        }
    }
    let mut findings = Vec::with_capacity(clauses.len());
    for evidence in selected.evidence() {
        let authority = evidence.authority.as_ref().ok_or(RateBasisJoinMissing)?;
        let RateBasisSourceDigest::Sha256(source) = evidence.source_digest else {
            return Err(RateBasisJoinMissing);
        };
        let fact = if pin_facts {
            Some(LegalFactId::parse(authority.fact.as_str()).map_err(|_| RateBasisJoinMissing)?)
        } else {
            None
        };
        let excerpt = remaining
            .remove(&(&authority.clause, source, fact))
            .ok_or(RateBasisJoinMissing)?;
        let (kind, recourse_available) =
            recognize(excerpt.text, &selected.movement().service_or_tariff_item);
        findings.push(ClauseFinding {
            clause: authority.clause.clone(),
            kind,
            recourse_available,
            text_start: excerpt.start,
            text_end: excerpt.end,
            text_sha256: excerpt.sha256,
        });
    }
    let handoff = RateBasisHandoff::new(
        selected.world().clone(),
        selected.movement().clone(),
        selected.cut().clone(),
        disposition(selected, &findings),
        selected.evidence().to_vec(),
    )?;
    Ok(Classification {
        handoff,
        findings,
        flags: TariffFlags::new(),
    })
}

fn disposition(selected: &RateBasisHandoff, findings: &[ClauseFinding]) -> RateBasisDisposition {
    use RateBasisDisposition::{Conflicted, Supported, Unresolved};
    use RateBasisUnresolvedReason::{Missing, Unavailable, Unrecognized};
    if findings.is_empty() {
        return Unresolved {
            reason: Missing,
            detail: "no_record".into(),
        };
    }
    let kinds: BTreeSet<_> = findings.iter().filter_map(|item| item.kind).collect();
    let recourse: BTreeSet<_> = findings
        .iter()
        .filter_map(|item| item.recourse_available)
        .collect();
    if kinds.len() > 1 || recourse.len() > 1 {
        return Conflicted {
            reason: "conflicting_clauses".into(),
        };
    }
    // A recognized fragment must not override an uninterpreted sibling.
    if findings.iter().any(|item| item.kind.is_none()) {
        return Unresolved {
            reason: Unrecognized,
            detail: "no_basis_clause".into(),
        };
    }
    if selected.evidence().iter().any(|row| row.locator.is_none()) {
        return Unresolved {
            reason: Missing,
            detail: "missing_locator".into(),
        };
    }
    match kinds.first() {
        Some(RateBasisKind::Negotiated | RateBasisKind::Settlement)
            if selected.movement().customer_scope == RateBasisCustomerScope::Unspecified =>
        {
            Unresolved {
                reason: Unavailable,
                detail: "missing_customer_scope".into(),
            }
        }
        Some(kind) => Supported(*kind),
        None => Unresolved {
            reason: Unrecognized,
            detail: "no_basis_clause".into(),
        },
    }
}

/// Whole-clause grammar. Never scan for a keyword or an arbitrary legal
/// reference in prose. In particular a negation, condition, exception,
/// conflicting suffix or instruction prevents recognition.
fn recognize(text: &str, service: &RateBasisService) -> (Option<RateBasisKind>, Option<bool>) {
    use RateBasisKind::{CostBased, Index, MarketBased, Negotiated, Settlement};
    let normalized = text
        .split_ascii_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    let mut clause = normalized.strip_suffix('.').unwrap_or(&normalized);
    if let Some((item, rest)) = clause.split_once(": ") {
        let matches_scope = match service {
            RateBasisService::TariffItem(id) => {
                item.eq_ignore_ascii_case(id)
                    || item
                        .strip_prefix("item ")
                        .is_some_and(|number| number.eq_ignore_ascii_case(id))
            }
            RateBasisService::Service(id) => {
                item.eq_ignore_ascii_case(id)
                    || item
                        .strip_prefix("rate schedule ")
                        .is_some_and(|name| name.eq_ignore_ascii_case(id))
            }
        };
        if matches_scope {
            clause = rest;
        }
    }
    if let Some(value) = clause.strip_prefix("rate basis: ") {
        return (
            match value {
                "index" | "indexed" => Some(Index),
                "cost-based" | "cost of service" | "cost-of-service" => Some(CostBased),
                "negotiated" | "committed" | "contract" => Some(Negotiated),
                "market-based" => Some(MarketBased),
                "settlement" => Some(Settlement),
                _ => section(value),
            },
            None,
        );
    }
    match clause {
        "index rate" | "indexed rate" => (Some(Index), None),
        "cost-based rate" | "cost-of-service rate" | "maximum recourse rate" | "recourse rate" => {
            (Some(CostBased), None)
        }
        "committed rate"
        | "contract rate"
        | "committed shipper rate"
        | "negotiated rate"
        | "negotiated rate agreement"
        | "negotiated-rate agreement" => (Some(Negotiated), None),
        "negotiated rate agreement, recourse rate available"
        | "negotiated rate (recourse available)"
        | "negotiated rate agreement with recourse rate available" => {
            (Some(Negotiated), Some(true))
        }
        "negotiated rate agreement, recourse rate unavailable"
        | "negotiated rate (recourse unavailable)"
        | "negotiated rate agreement without recourse rate available" => {
            (Some(Negotiated), Some(false))
        }
        "market-based rate" => (Some(MarketBased), None),
        "settlement rate" => (Some(Settlement), None),
        _ => {
            let reference = [
                "the rate is set under ",
                "rate set under ",
                "rate established under ",
                "rate established pursuant to ",
                "this rate is established pursuant to ",
                "rates established pursuant to ",
            ]
            .iter()
            .find_map(|prefix| clause.strip_prefix(*prefix));
            (reference.and_then(section), None)
        }
    }
}

fn section(value: &str) -> Option<RateBasisKind> {
    let value = value
        .strip_prefix("18 cfr ")
        .or_else(|| value.strip_prefix("18 c.f.r. "))
        .unwrap_or(value);
    let number = value
        .strip_prefix('§')
        .unwrap_or(value)
        .trim_start_matches(' ');
    match number {
        "342.3" => Some(RateBasisKind::Index),
        "342.4(a)" => Some(RateBasisKind::CostBased),
        "342.4(b)" => Some(RateBasisKind::MarketBased),
        "342.4(c)" => Some(RateBasisKind::Settlement),
        _ => None,
    }
}
