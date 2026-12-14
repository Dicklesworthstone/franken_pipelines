//! Original, selected true-up filings that cover an annual retained-used case.
//!
//! Covered account dates and the service relationship are explicit source-owner
//! interpretations. The filing's legal effective interval is a separate selector;
//! neither a settlement date nor an opening/credit amount establishes coverage.
use super::{object, text};
use crate::ServiceNode;
use crate::legal_store::read_legal_selection;
use fpline_claim::{
    FilingDecisionScope, LegalFactId, LegalPayloadView, Projected, ScopeId, SourceSha256,
    ViewContext,
};
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use fpline_envelope::JsonValue;
use fpline_ledger::Anchor;
use fpline_ratebase::{census::CensusKey, retention::comparison::TrueUpCoverage};
use fpline_time::{Instant, TimeInterval};
use fpline_units::Registry;

#[derive(Clone, Debug)]
pub(super) struct CoverageInputs {
    fact: LegalFactId,
    instrument: ScopeId,
    service: ScopeId,
    period: ScopeId,
    covered: TimeInterval,
    effective: TimeInterval,
    source: SourceSha256,
    clause_start: usize,
    clause_end: usize,
}

fn integer(value: &JsonValue) -> Option<i64> {
    let JsonValue::Number(value) = value else { return None; };
    let parsed = value.parse::<i64>().ok()?;
    (value == &parsed.to_string()).then_some(parsed)
}

impl CoverageInputs {
    pub(super) fn decode(value: &JsonValue) -> Option<Self> {
        let JsonValue::Object(fields) = value else { return None; };
        if fields.len() != 11 { return None; }
        let instant = |name| Some(Instant::from_unix_seconds(integer(value.get(name)?)?));
        let covered = TimeInterval::new(
            instant("covered_start_unix_secs")?, instant("covered_end_unix_secs")?,
        ).ok()?;
        let effective = TimeInterval::new(
            instant("effective_start_unix_secs")?, instant("effective_end_unix_secs")?,
        ).ok()?;
        let clause_start = usize::try_from(integer(value.get("clause_start")?)?).ok()?;
        let clause_end = usize::try_from(integer(value.get("clause_end")?)?).ok()?;
        if clause_end.checked_sub(clause_start).is_none_or(|length| length == 0 || length > 64 * 1024) {
            return None;
        }
        Some(Self {
            fact: LegalFactId::parse(value.get("legal_fact")?.as_str()?).ok()?,
            instrument: ScopeId::parse(value.get("instrument")?.as_str()?).ok()?,
            service: ScopeId::parse(value.get("service")?.as_str()?).ok()?,
            period: ScopeId::parse(value.get("period")?.as_str()?).ok()?,
            covered,
            effective,
            source: SourceSha256::parse_hex(value.get("source_sha256")?.as_str()?).ok()?,
            clause_start,
            clause_end,
        })
    }
}

pub(super) struct ResolvedCoverage {
    pub coverage: TrueUpCoverage,
    pub evidence: JsonValue,
}

/// Resolve only after the caller's complete filing/legal/source preflight. The
/// native legal reader independently repeats current guards before opening CAS.
#[allow(clippy::too_many_arguments)]
pub(super) fn resolve(
    node: &ServiceNode,
    input: &CoverageInputs,
    key: &CensusKey,
    period: TimeInterval,
    current_instrument: &ScopeId,
    legal_scope: &FilingDecisionScope,
    registry: &Registry,
    context: &ViewContext<'_>,
    anchor: &Anchor,
    decided_at: Instant,
) -> Result<ResolvedCoverage, u16> {
    if input.service != *current_instrument || input.covered != period {
        return Err(270);
    }
    let Projected::Visible(selected) = read_legal_selection(
        &node.ledger, &node.cas, legal_scope, &input.instrument, input.effective,
        registry, context, anchor, decided_at,
    ).map_err(|_| 270_u16)? else { return Err(270); };
    let selected = selected.map_err(|error| error.refusal_code().unwrap_or(222))?;
    let view = selected.selection.segments().first().ok_or(222_u16)?.view();
    if view.id() != input.fact || view.instrument().identity != input.instrument
        || selected.selection.segments().iter().any(|segment| segment.view().id() != input.fact)
        || !view.time().effective().contains_interval(input.effective)
        || selected.selection.cut().at() != decided_at
    {
        return Err(222);
    }
    let LegalPayloadView::Clause { locator, text_sha256 } = view.payload() else { return Err(270); };
    let coverage = TrueUpCoverage::from_selected(
        key.clone(), current_instrument.clone(), period, &input.period, input.source, view,
    ).map_err(|error| error.refusal_code())?;
    // The exact selected legal record must bind the original governed bytes.
    // A source-owner declaration is not a substitute for those bytes or for
    // the clause's independently admitted content hash.
    let material = selected.material.get(&input.fact).ok_or(270_u16)?;
    let source = material.sources.iter()
        .find(|source| source.raw.source_sha256 == input.source).ok_or(270_u16)?;
    if node.cas.verify_object(source.raw.cas_root).map_err(|_| 270_u16)?.total_bytes > 16 * 1024 * 1024 {
        return Err(270);
    }
    let (_, bytes) = node.cas.get_verified(source.raw.cas_root).map_err(|_| 270_u16)?;
    if hash(&bytes) != source.raw.content_digest { return Err(270); }
    let clause = bytes.get(input.clause_start..input.clause_end).ok_or(270_u16)?;
    let observed = SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(clause)).to_hex())
        .map_err(|_| 270_u16)?;
    if observed != *text_sha256 { return Err(270); }
    let original = selected.selection.sources().iter()
        .find(|source| source.fact() == input.fact).ok_or(270_u16)?;
    let evidence = object([
        ("schema", text("fpline.retained-used-true-up-coverage/1")),
        ("key", super::key(key)),
        ("legal_fact", text(input.fact)),
        ("kind", text(match view.kind() {
            fpline_claim::LegalKind::FilingAct => "filing_act",
            fpline_claim::LegalKind::TariffRecord => "tariff_record",
            _ => return Err(270),
        })),
        ("instrument", text(&input.instrument)),
        ("instrument_version", text(&view.instrument().version)),
        ("instrument_locator", text(&view.instrument().locator)),
        ("service", text(current_instrument)),
        ("coverage_scope_owner", text("captured_source_interpretation")),
        ("period", text(&input.period)),
        ("covered_period", crate::pct_wire::interval(input.covered)),
        ("selection_effective", crate::pct_wire::interval(input.effective)),
        ("legal_effective", crate::pct_wire::interval(view.time().effective())),
        ("legal_selection", text(selected.selection.fingerprint())),
        ("status_witness", text(coverage.witness())),
        ("status_witness_cut", crate::fuel_inputs::codec::atoms::cut(coverage.cut())),
        ("status", crate::pct_wire::status(view.status())),
        ("retroactivity", crate::pct_wire::retroactivity(view.retroactivity())),
        ("conditions", JsonValue::Array(view.conditions().iter().map(text).collect())),
        ("refund_conditions", JsonValue::Array(view.refund_conditions().iter().map(text).collect())),
        ("act_time", crate::pct_wire::supported(view.act().time())),
        ("publication", crate::pct_wire::availability(view.time().publication_time())),
        ("available_to_decider", crate::pct_wire::availability(original.available_to_decider())),
        ("issuer_act", object([
            ("actor", text(&view.act().admitted().actor)),
            ("role", text(&view.act().admitted().role)),
            ("receipt", text(view.act().admitted().receipt)),
        ])),
        ("source_sha256", text(input.source.to_hex())),
        ("cas_root", text(source.raw.cas_root)),
        ("content_digest", text(source.raw.content_digest)),
        ("clause_locator", text(locator)),
        ("clause_sha256", text(text_sha256.to_hex())),
        ("clause_byte_range", JsonValue::Array(vec![
            JsonValue::Number(input.clause_start.to_string()),
            JsonValue::Number(input.clause_end.to_string()),
        ])),
        ("legal_committed", crate::pct_wire::reference(material.committed)),
        ("sources", JsonValue::Array(selected.sources.iter().map(crate::pct_wire::legal_source).collect())),
        ("evidence_refs", JsonValue::Array(selected.evidence_refs.iter().copied()
            .map(crate::pct_wire::reference).collect())),
        ("rate_effectiveness_claimed", JsonValue::Bool(false)),
        ("settlement_posted", JsonValue::Bool(false)),
        ("billing_authorized", JsonValue::Bool(false)),
    ]);
    Ok(ResolvedCoverage { coverage, evidence })
}

#[cfg(test)]
mod tests;
