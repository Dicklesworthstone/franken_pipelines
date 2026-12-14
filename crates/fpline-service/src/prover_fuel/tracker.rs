//! Original FilingFact operands for an annual tracker account. The captured
//! source-owner declaration selects records; it never supplies their amounts.
//! Opening stocks and period settlement flows have different time supports.
use super::{object, text};
use crate::filing_store::FilingConsumerState;
use fpline_claim::{
    FilingFactId, FilingFactView, FilingLocator, FilingPeriod, FilingQName,
    FilingQuery, FilingReadMode, FilingRespondent, FilingVintagePolicy,
    Projected, QueryCut, SourceSha256, ViewContext,
};
use fpline_envelope::JsonValue;
use fpline_ratebase::census::{CensusKey, FiledDth};
use fpline_ratebase::retention::reported_dth;
use fpline_time::TimeInterval;
use fpline_units::BasisRow;

#[derive(Clone, Debug)]
struct Selector {
    fact: FilingFactId,
    source: SourceSha256,
    system_axis: FilingQName,
}

/// A missing role remains absent, including a missing settlement. A filed
/// zero is a separate, selected fact. One aggregate credit avoids counting
/// both a settlement subtotal and its individual transactions.
#[derive(Clone, Debug)]
pub(super) struct TrackerInputs {
    opening: Option<Selector>,
    settled_credits: Option<Selector>,
}

fn selector(value: &JsonValue) -> Option<Selector> {
    let JsonValue::Object(fields) = value else { return None; };
    if fields.len() != 3 { return None; }
    let fact = FilingFactId::parse(value.get("fact_id")?.as_str()?).ok()?;
    let source = SourceSha256::parse_hex(value.get("source_sha256")?.as_str()?).ok()?;
    let JsonValue::Array(axis) = value.get("system_axis")? else { return None; };
    let [namespace, local_name] = axis.as_slice() else { return None; };
    let (namespace, local_name) = (namespace.as_str()?, local_name.as_str()?);
    if namespace.is_empty() || namespace.len() > 4096 || local_name.is_empty()
        || local_name.len() > 512
        || namespace.chars().chain(local_name.chars()).any(|c| c.is_whitespace() || c.is_control())
        || local_name.contains(':')
    { return None; }
    Some(Selector { fact, source, system_axis: FilingQName {
        namespace: namespace.to_owned(), local_name: local_name.to_owned(),
    } })
}

impl TrackerInputs {
    pub(super) fn decode(value: &JsonValue) -> Option<Self> {
        let JsonValue::Object(fields) = value else { return None; };
        if fields.len() != 2 { return None; }
        let read = |name| match value.get(name)? {
            JsonValue::Null => Some(None), other => selector(other).map(Some),
        };
        let input = Self { opening: read("opening")?, settled_credits: read("settled_credits")? };
        if let (Some(opening), Some(credits)) = (&input.opening, &input.settled_credits)
            && opening.fact == credits.fact { return None; }
        Some(input)
    }

    pub(super) fn has_operands(&self) -> bool {
        self.opening.is_some() || self.settled_credits.is_some()
    }
}

pub(super) struct ResolvedTracker {
    pub opening: FiledDth,
    pub true_up_posted: FiledDth,
    pub evidence: JsonValue,
}

#[derive(Clone, Copy)]
enum Role { Opening, Credits }

fn supported(fact: &FilingFactView, selector: &Selector, key: &CensusKey,
    period: TimeInterval, role: Role) -> bool {
    let cell = &fact.key().cell;
    if fact.source_sha256() != selector.source
        || cell.respondent != FilingRespondent::Cid(key.cid.clone()) { return false; }
    let FilingLocator::Xbrl { dimensions, .. } = &cell.locator else { return false; };
    // An annual whole-system account cannot silently become a station,
    // service or zone account. Explicit cross-taxonomy aliases are not
    // guessed from a member label.
    if dimensions.len() != 1 || dimensions.get(&selector.system_axis) != Some(&key.system) {
        return false;
    }
    match (role, cell.period) {
        (Role::Opening, FilingPeriod::Instant(at)) => at == period.start(),
        (Role::Credits, FilingPeriod::Duration(at)) => at == period,
        _ => false,
    }
}

#[allow(clippy::too_many_arguments)]
fn operand(selector: Option<&Selector>, role: Role, state: &FilingConsumerState,
    key: &CensusKey, period: TimeInterval, basis: &BasisRow, cut: &QueryCut,
    context: &ViewContext<'_>) -> Result<(FiledDth, JsonValue), u16> {
    let Some(selector) = selector else { return Ok((FiledDth::Absent, JsonValue::Null)); };
    let record = state.facts.get(&selector.fact).ok_or(270_u16)?;
    let fact = &record.fact;
    if !supported(fact, selector, key, period, role) { return Err(270); }
    let query = FilingQuery {
        cell: fact.key().cell.clone(), parser: fact.extraction().clone(),
        policy: Some(FilingVintagePolicy::LatestAsKnownAt(cut.at())),
        mode: FilingReadMode::HistoricalPublic, cut: cut.clone(),
        require_fact: Some(selector.fact.clone()),
    };
    let Projected::Visible(Ok(selected)) = state.history.project(&query, context).map_err(|_| 270_u16)?
        else { return Err(270); };
    // Public availability is not evidence that the original decider could
    // use this account. Require the same winning original fact in both views.
    let operational_query = FilingQuery { mode: FilingReadMode::Operational, ..query.clone() };
    let Projected::Visible(Ok(operational)) = state.history.project(&operational_query, context)
        .map_err(|_| 270_u16)? else { return Err(270); };
    if operational.fact().id() != selected.fact().id() { return Err(270); }
    let fact = selected.fact();
    if fact.id() != &selector.fact || !supported(fact, selector, key, period, role) { return Err(270); }
    let amount = reported_dth(fact, basis).map_err(|error| error.refusal_code())?;
    // Preserve signed refunds/reversals. They affect the roll-forward once;
    // neither a negative credit nor a negative opening is coerced to zero.
    let time = match fact.key().cell.period {
        FilingPeriod::Instant(at) => object([
            ("kind", text("instant")), ("at_unix_secs", JsonValue::Number(at.unix_seconds().to_string())),
        ]),
        FilingPeriod::Duration(at) => object([
            ("kind", text("duration")),
            ("start_unix_secs", JsonValue::Number(at.start().unix_seconds().to_string())),
            ("end_unix_secs", JsonValue::Number(at.end().unix_seconds().to_string())),
        ]),
    };
    let evidence = object([
        ("fact_id", text(fact.id().as_str())),
        ("filing_id", text(fact.filing_id().as_str())),
        ("source_sha256", text(fact.source_sha256().to_hex())),
        ("public_selection_digest", text(selected.selection_digest())),
        ("operational_selection_digest", text(operational.selection_digest())),
        ("admission_witness", text(operational.admission_witness())),
        ("issuer_vintage", crate::filing_wire::vintage(fact.key().vintage)),
        ("period", time),
        ("basis_id", text(basis.id().as_str())),
        ("locator", crate::filing_wire::locator(&fact.key().cell.locator)),
        ("coordinate", record.provenance.get("coordinate").cloned().ok_or(270_u16)?),
        ("parser", text(fact.extraction().parser.as_str())),
        ("parser_version", text(fact.extraction().parser_version.as_str())),
        ("reported", super::line(amount)),
    ]);
    Ok((amount, evidence))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve(input: &TrackerInputs, state: &FilingConsumerState,
    key: &CensusKey, period: TimeInterval, basis: &BasisRow, cut: &QueryCut,
    context: &ViewContext<'_>) -> Result<ResolvedTracker, u16> {
    let (opening, opening_source) = operand(input.opening.as_ref(), Role::Opening,
        state, key, period, basis, cut, context)?;
    let (true_up_posted, credit_source) = operand(input.settled_credits.as_ref(), Role::Credits,
        state, key, period, basis, cut, context)?;
    Ok(ResolvedTracker { opening, true_up_posted, evidence: object([
        ("opening", opening_source), ("settled_credits", credit_source),
    ]) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_core::hash::hash;

    fn reference(name: &[u8]) -> JsonValue {
        object([
            ("fact_id", text(format!("ff_{}", hash(name)))),
            ("source_sha256", text("ab".repeat(32))),
            ("system_axis", JsonValue::Array(vec![text("urn:tracker"), text("SystemAxis")])),
        ])
    }

    #[test]
    fn declarations_select_facts_and_cannot_carry_amounts_or_duplicate_a_credit() {
        let mut input = object([
            ("opening", reference(b"opening")),
            ("settled_credits", reference(b"credits")),
        ]);
        assert!(TrackerInputs::decode(&input).unwrap().has_operands());
        let JsonValue::Object(fields) = &mut input else { unreachable!() };
        fields.insert("settled_credits".into(), reference(b"opening"));
        assert!(TrackerInputs::decode(&input).is_none());
        let JsonValue::Object(fields) = &mut input else { unreachable!() };
        fields.insert("settled_credits".into(), JsonValue::Null);
        assert!(TrackerInputs::decode(&input).unwrap().has_operands());
        let JsonValue::Object(fields) = &mut input else { unreachable!() };
        fields.insert("opening".into(), JsonValue::Null);
        assert!(!TrackerInputs::decode(&input).unwrap().has_operands());
        let JsonValue::Object(fields) = &mut input else { unreachable!() };
        fields.insert("amount".into(), text("0"));
        assert!(TrackerInputs::decode(&input).is_none());
    }
}
