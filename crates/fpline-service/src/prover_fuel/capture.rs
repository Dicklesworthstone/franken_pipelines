//! BD-124: a source-selected read of reported annual fuel value. Readers
//! choose a subject, never a mechanism, amount, legal status or owner share.
use super::*;
use fpline_claim::{DisclosureForm, FilingDecisionScope, LegalFactId, LegalPayloadView,
    Projected, QueryCut, ScopeId, ViewContext};
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use fpline_ledger::{Anchor, ContextId, ContextRef};
use fpline_ratebase::census::{CensusKey, CensusResult, FiledDth, Page520Filing};
use fpline_ratebase::retention::{ClauseTerms, RetentionInput, TariffBasis, Zone};
use fpline_ratebase::retention::comparison::ComparisonForm;
use fpline_tariff::capture::{self, CaptureContext, CaptureRequest, CaptureTerms,
    CaptureUnit, ClauseEvidence};
use fpline_time::Instant;
use fpline_units::{Registry, RuntimeId};
use crate::harvest_store::{CaptureError, CapturedBytes, RetainedSourceInput,
    decode_source_input, encode_source_input, guard_source_inputs,
    material_binding_reference, project_source_inputs, retain_source_input,
    source_input_checked_at};
use crate::legal_store::{guard_legal_consumer_scope, legal_consumer_restrictions, read_legal_selection};

const VERB: &str = "tariff.capture.show";

/// Disclosure field required on each source used to interpret or read the
/// retained fuel clause. A grant for another legal field does not permit it.
pub const FUEL_CAPTURE_CLAUSE_FIELD: &str = "fuel_capture.clause";

/// A retained source-owner classification document. Its bounded JSON rows
/// pin term, filing-source and legal-fact selectors and explicit interpretations.
/// No declaration is accepted as an amount, a source permission or an operative
/// legal status; a missing comparison form never implies a combined clause.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FuelCaptureInput {
    scope: FilingDecisionScope,
    source: RetainedSourceInput,
}

impl FuelCaptureInput {
    pub fn from_captured(scope: FilingDecisionScope, capture: &CapturedBytes) -> Result<Self, CaptureError> {
        if scope.world != capture.scope().world || scope.principal != capture.scope().principal
            || declarations(capture.bytes()).is_none() {
            return Err(CaptureError::Invalid("invalid source-owner fuel capture declaration"));
        }
        Self::new(scope, retain_source_input(capture)?)
    }

    fn new(scope: FilingDecisionScope, source: RetainedSourceInput) -> Result<Self, CaptureError> {
        if scope.context.as_str() != "CELL-FIL" || scope.world != source.world
            || scope.observation_policy == Digest::from_bytes([0; 32]) {
            return Err(CaptureError::Invalid("fuel capture declaration differs from its original decision world"));
        }
        Ok(Self { scope, source })
    }

    pub fn scope(&self) -> &FilingDecisionScope { &self.scope }
    pub fn capture_handle(&self) -> Result<JsonValue, CaptureError> { encode_source_input(&self.source) }
    pub(crate) fn from_handle(scope: FilingDecisionScope, value: &JsonValue) -> Result<Self, CaptureError> {
        Self::new(scope, decode_source_input(value)?)
    }
}

#[derive(Clone, Copy, Debug)]
enum Mechanism { Fixed, Tracker(Instant) }

#[derive(Clone, Debug)]
struct Declaration {
    filing_source: SourceSha256,
    instrument: ScopeId,
    mechanism: Mechanism,
    basis: DeclarationBasis,
    tracker: Option<tracker::TrackerInputs>,
    comparison_form: Option<ComparisonForm>,
    tracker_projection: Option<projection::ProjectionInputs>,
    true_up_coverage: Option<coverage::CoverageInputs>,
}

#[derive(Clone, Debug)]
enum DeclarationBasis {
    Annual { fact: LegalFactId, rate: RateSelector },
    Slices(slices::SliceSchedule),
}

#[derive(Clone, Debug)]
struct RateSelector {
    source: SourceSha256,
    clause_start: usize,
    clause_end: usize,
    start: usize,
    end: usize,
    percent: bool,
    receipts: bool,
}

/// Only metadata is admitted here. Declaration bytes are opened after the
/// complete filing and panel preflight, inside `resolve_ledger`.
pub(super) struct RetainedDeclarations {
    source: Option<SourceSha256>,
    interpretation: Option<Digest>,
    input: Option<FuelCaptureInput>,
}

enum ResolvedBasis {
    Annual { evidence: ClauseEvidence, rate_source: SourceSha256, receipts: bool },
    Slices { period: fpline_time::TimeInterval, clauses: Vec<capture::ClauseSlice> },
}

struct ResolvedClause {
    basis: ResolvedBasis,
    mechanism: Mechanism,
    effective_at: Instant,
}

pub(super) struct ResolvedRetention {
    pub ledger: FuelRetentionLedger,
    pub source: Option<SourceSha256>,
    interpretation: Option<Digest>,
    clauses: BTreeMap<CensusKey, ResolvedClause>,
}

fn rate_selector(value: &JsonValue) -> Option<RateSelector> {
    let JsonValue::Object(fields) = value else { return None; };
    if fields.len() != 7 { return None; }
    let number = |name: &str| {
        let JsonValue::Number(raw) = value.get(name)? else { return None; };
        let n = raw.parse::<usize>().ok()?;
        (n.to_string() == *raw).then_some(n)
    };
    let rate = RateSelector {
        source: SourceSha256::parse_hex(value.get("source_sha256")?.as_str()?).ok()?,
        clause_start: number("clause_start")?, clause_end: number("clause_end")?,
        start: number("start")?, end: number("end")?,
        percent: match value.get("unit")?.as_str()? { "fraction" => false, "percent" => true, _ => return None },
        receipts: match value.get("determinant")?.as_str()? {
            "receipts_16" => true, "deliveries_30" => false, _ => return None,
        },
    };
    if rate.clause_start > rate.start || rate.start >= rate.end || rate.end > rate.clause_end
        || rate.clause_end.checked_sub(rate.clause_start)? > 64 * 1024 || rate.end - rate.start > 64 {
        return None;
    }
    Some(rate)
}

fn declaration_basis(value: &JsonValue) -> Option<DeclarationBasis> {
    let JsonValue::Object(fields) = value else { return None; };
    match value.get("kind")?.as_str()? {
        "annual" if fields.len() == 3 => Some(DeclarationBasis::Annual {
            fact: LegalFactId::parse(value.get("legal_fact")?.as_str()?).ok()?,
            rate: rate_selector(value.get("rate")?)?,
        }),
        "slices" if fields.len() == 2 =>
            Some(DeclarationBasis::Slices(slices::SliceSchedule::decode(value.get("slices")?)?)),
        _ => None,
    }
}

fn declarations(bytes: &[u8]) -> Option<BTreeMap<ScopeId, Declaration>> {
    let value = json::parse(bytes).ok()?;
    let JsonValue::Object(fields) = &value else { return None; };
    if fields.len() != 2 { return None; }
    let version = match value.get("schema")?.as_str()? {
        "fpline.fuel-capture/1" => 1,
        "fpline.fuel-capture/2" => 2,
        "fpline.fuel-capture/3" => 3,
        "fpline.fuel-capture/4" => 4,
        "fpline.fuel-capture/5" => 5,
        _ => return None,
    };
    let JsonValue::Array(rows) = value.get("terms")? else { return None; };
    if rows.len() > 4096 { return None; }
    let mut result = BTreeMap::new();
    for row in rows {
        let JsonValue::Object(fields) = row else { return None; };
        let field_count = match version { 5 => 10, 2 | 4 => 8, _ => 7 };
        if fields.len() != field_count { return None; }
        let term = ScopeId::parse(row.get("term")?.as_str()?).ok()?;
        let suffix = term.as_str().strip_prefix("fuel-lauf-")?;
        if suffix.len() != 64 || !suffix.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
            return None;
        }
        let settlement = row.get("settlement_unix_secs")?;
        let mechanism = match (row.get("mechanism")?.as_str()?, settlement) {
            ("fixed_retention", JsonValue::Null) => Mechanism::Fixed,
            ("tracker_with_true_up", JsonValue::Number(raw)) => {
                let n = raw.parse::<i64>().ok()?;
                if n.to_string() != *raw { return None; }
                Mechanism::Tracker(Instant::from_unix_seconds(n))
            }
            _ => return None,
        };
        let tracker = if version >= 2 {
            match (mechanism, row.get("tracker")?) {
                (_, JsonValue::Null) => None,
                (Mechanism::Tracker(_), value) => Some(tracker::TrackerInputs::decode(value)?),
                _ => return None,
            }
        } else { None };
        let comparison_form = if version >= 4 {
            match row.get("comparison_form")? {
                JsonValue::Null => None,
                JsonValue::String(form) if form == "combined" => Some(ComparisonForm::Combined),
                _ => return None,
            }
        } else { None };
        let basis = if version >= 4 {
            declaration_basis(row.get("basis")?)?
        } else if version == 3 {
            DeclarationBasis::Slices(slices::SliceSchedule::decode(row.get("slices")?)?)
        } else {
            DeclarationBasis::Annual {
                fact: LegalFactId::parse(row.get("legal_fact")?.as_str()?).ok()?,
                rate: rate_selector(row.get("rate")?)?,
            }
        };
        let tracker_projection = if version == 5 {
            match (mechanism, row.get("tracker_projection")?) {
                (_, JsonValue::Null) => None,
                (Mechanism::Tracker(_), value) => Some(projection::ProjectionInputs::decode(value)?),
                _ => return None,
            }
        } else { None };
        let true_up_coverage = if version == 5 {
            match (mechanism, row.get("true_up_coverage")?) {
                (_, JsonValue::Null) => None,
                (Mechanism::Tracker(_), value) => Some(coverage::CoverageInputs::decode(value)?),
                _ => return None,
            }
        } else { None };
        let declaration = Declaration {
            filing_source: SourceSha256::parse_hex(row.get("filing_source_sha256")?.as_str()?).ok()?,
            instrument: ScopeId::parse(row.get("instrument")?.as_str()?).ok()?,
            mechanism, basis, tracker, comparison_form, tracker_projection, true_up_coverage,
        };
        if result.insert(term, declaration).is_some() { return None; }
    }
    Some(result)
}

pub(super) fn term(key: &CensusKey) -> Option<ScopeId> {
    let digest = hash(&json::encode(&super::key(key)).ok()?);
    ScopeId::parse(&format!("fuel-lauf-{digest}")).ok()
}

fn legal_scope(scope: &FilingDecisionScope) -> Option<FilingDecisionScope> {
    Some(FilingDecisionScope { context: ScopeId::parse("CELL-REG").ok()?, ..scope.clone() })
}

fn available(node: &ServiceNode, reference: ContextRef, anchor: &Anchor,
    ready: &mut BTreeMap<ContextRef, bool>) -> bool {
    reference.seq <= anchor.contexts.get(&reference.context).map_or(0, |head| head.seq)
        && crate::filing_store::operationally_available(&node.ledger, reference,
            anchor.record_time.supported().earliest(), ready)
}

/// Complete metadata guards before either the filing or legal body is opened.
fn preflight(node: &ServiceNode, input: &FuelCaptureInput, anchor: &Anchor,
    context: &ViewContext<'_>) -> Option<()> {
    let at = anchor.record_time.supported().earliest();
    if at > context.viewer.at() || input.scope.world != *context.viewer.world() { return None; }
    let mut usage = context.usage.clone();
    usage.sources.retain(|right, _| input.source.restrictions.rights.sources().contains(right));
    if input.source.restrictions.rights.sources().iter().any(|right|
        usage.sources.get(right).is_none_or(|used| !used.fields.iter().any(|field|
            field.as_str() == FUEL_CAPTURE_CLAUSE_FIELD))) { return None; }
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        usage.form = form;
        if !matches!(guard_source_inputs(&node.ledger, &[&input.source],
            &ViewContext { usage: &usage, ..*context }), Ok(Projected::Visible(()))) { return None; }
    }
    let legal_scope = legal_scope(&input.scope)?;
    let Projected::Visible(legal) = legal_consumer_restrictions(
        &node.ledger, &legal_scope, context, anchor, at).ok()? else { return None; };
    let mut legal_usage = context.usage.clone();
    // A legal-text read must describe all legal leaves without demanding a
    // free-text grant for unrelated filing or interpretation sources.
    legal_usage.sources.retain(|right, _| legal.rights.sources().contains(right));
    if legal.rights.sources().iter().any(|right|
        legal_usage.sources.get(right).is_none_or(|used| !used.fields.iter().any(|field|
            field.as_str() == FUEL_CAPTURE_CLAUSE_FIELD))) { return None; }
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        legal_usage.form = form;
        if !matches!(guard_legal_consumer_scope(&node.ledger, &legal_scope,
            &ViewContext { usage: &legal_usage, ..*context }, anchor, at),
            Ok(Projected::Visible(()))) { return None; }
    }
    let mut ready = BTreeMap::new();
    if !available(node, input.source.committed, anchor, &mut ready)
        || source_input_checked_at(&input.source).ok()?.is_some_and(|checked| checked > at) { return None; }
    if let Some(audit) = &input.source.material
        && !available(node, material_binding_reference(audit).ok()?, anchor, &mut ready) { return None; }
    Some(())
}

fn load(node: &ServiceNode, input: &FuelCaptureInput, anchor: &Anchor,
    context: &ViewContext<'_>) -> Option<BTreeMap<ScopeId, Declaration>> {
    let mut usage = context.usage.clone();
    usage.sources.retain(|right, _| input.source.restrictions.rights.sources().contains(right));
    usage.form = DisclosureForm::FreeText;
    let Projected::Visible(verified) = project_source_inputs(&node.ledger, &node.cas,
        &[&input.source], &ViewContext { usage: &usage, ..*context }).ok()? else { return None; };
    let [source] = verified.as_slice() else { return None; };
    let mut ready = BTreeMap::new();
    if source.metadata.size > json::MAX_BYTES as u64
        || source.metadata.retrieved_at > anchor.record_time.supported().earliest()
        || source.refs.iter().any(|r| !available(node, *r, anchor, &mut ready)) { return None; }
    let (_, bytes) = node.cas.get_verified(input.source.raw.cas_root).ok()?;
    if hash(&bytes) != input.source.raw.content_digest { return None; }
    declarations(&bytes)
}

pub(super) fn prepare_for_read(node: &ServiceNode, anchor: &Anchor,
    reader: &crate::FilingReader, context: &ViewContext<'_>) -> Result<RetainedDeclarations, u16> {
    let config = node.filing_reads.as_ref().ok_or(270_u16)?;
    let input = config.fuel_capture_inputs.iter().find(|input| input.scope == reader.scope);
    if let Some(input) = input { preflight(node, input, anchor, context).ok_or(270_u16)?; }
    Ok(RetainedDeclarations {
        source: input.map(|input| input.source.raw.source_sha256),
        interpretation: input.map(|input| input.source.raw.content_digest),
        input: input.cloned(),
    })
}

/// Bounded decimal tokens only: the source owner specifies whether the
/// printed number is a fraction or percentage. No float or inferred unit.
pub(super) fn exact_decimal(token: &[u8], percent: bool) -> Option<Rational> {
    let raw = std::str::from_utf8(token).ok()?;
    let negative = raw.starts_with('-');
    let raw = raw.strip_prefix('-').unwrap_or(raw);
    let (whole, fractional) = raw.split_once('.').unwrap_or((raw, ""));
    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit())
        || !fractional.bytes().all(|b| b.is_ascii_digit())
        || (raw.contains('.') && fractional.is_empty()) { return None; }
    let mantissa = whole.bytes().chain(fractional.bytes()).try_fold(0_i128,
        |n, b| n.checked_mul(10)?.checked_add(i128::from(b - b'0')))?;
    let scale = u8::try_from(fractional.len()).ok()?.checked_add(if percent { 2 } else { 0 })?;
    Rational::from_decimal(if negative { mantissa.checked_neg()? } else { mantissa }, scale).ok()
}

/// Annual retention percentages retain their physical fraction bound. Tracker
/// policy bounds use the same exact parser without inventing an implicit cap.
pub(super) fn fraction(token: &[u8], percent: bool) -> Option<Rational> {
    let value = exact_decimal(token, percent)?;
    (value.checked_sub(Rational::ONE).ok()?.numerator() <= 0
        && value.checked_add(Rational::ONE).ok()?.numerator() >= 0).then_some(value)
}

fn selected_zone(node: &ServiceNode, fact: LegalFactId, spec: &RateSelector,
    selected: &crate::legal_store::StoredLegalSelection, filing: &Page520Filing,
    allow_negative: bool) -> Option<Zone> {
    let view = selected.selection.segments().first()?.view();
    let LegalPayloadView::Clause { text_sha256, .. } = view.payload() else { return None; };
    let material = selected.material.get(&view.id())?;
    let source = material.sources.iter().find(|source| source.raw.source_sha256 == spec.source)?;
    if !view.provenance().sources.contains(&spec.source) { return None; }
    if node.cas.verify_object(source.raw.cas_root).ok()?.total_bytes > 16 * 1024 * 1024 { return None; }
    let (_, bytes) = node.cas.get_verified(source.raw.cas_root).ok()?;
    if hash(&bytes) != source.raw.content_digest { return None; }
    let clause = bytes.get(spec.clause_start..spec.clause_end)?;
    if SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(clause)).to_hex()).ok()? != *text_sha256 {
        return None;
    }
    let fragment = |b: &u8| b.is_ascii_digit() || matches!(*b, b'.' | b'+' | b'-' | b'e' | b'E');
    if spec.start > spec.clause_start && bytes.get(spec.start - 1).is_some_and(fragment)
        || spec.end < spec.clause_end && bytes.get(spec.end).is_some_and(fragment) { return None; }
    let rate = fraction(bytes.get(spec.start..spec.end)?, spec.percent)?;
    // A negative filed tracker percentage returns an in-kind credit. It is
    // not a fixed-retention percentage and is never inferred from a balance.
    if rate.numerator() < 0 && !allow_negative { return None; }
    let determinant = if spec.receipts { filing.receipts_16 } else { filing.deliveries_30 };
    if determinant.amount().is_some_and(|value| value.numerator() < 0) { return None; }
    Some(Zone { rate_ref: fact, rate, determinant })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_ledger(node: &ServiceNode, census: &CensusResult, evidence: &mut Supplements,
    declared: RetainedDeclarations,
    anchor: &Anchor, registry: &Registry, reader: &crate::FilingReader,
    context: &ViewContext<'_>) -> Result<ResolvedRetention, u16> {
    if let Some(error) = evidence.error { return Err(error.refusal_code()); }
    let decided_at = anchor.record_time.supported().earliest();
    let declarations = match &declared.input {
        Some(input) => load(node, input, anchor, context).ok_or(270_u16)?,
        None => BTreeMap::new(),
    };
    // Reconstruct the whole authorized filing scope once. Every tracker
    // operand is then selected through its actual history at the decision
    // cut, while the Page 520 population keeps its frozen earlier cut.
    let needs_tracker = declarations.values().any(|declaration| declaration.tracker.as_ref()
        .is_some_and(tracker::TrackerInputs::has_operands)
        || declaration.tracker_projection.as_ref().is_some_and(projection::ProjectionInputs::has_operands)
        || matches!(&declaration.basis, DeclarationBasis::Slices(schedule) if schedule.has_operands()));
    let tracker_state = if needs_tracker {
        let Projected::Visible(state) = crate::filing_store::filing_consumer_state(
            &node.ledger, &node.cas, &reader.scope, registry, context, anchor, decided_at)
            .map_err(|_| 270_u16)? else { return Err(270); };
        Some(state)
    } else { None };
    let tracker_cut = QueryCut::new(RuntimeId::parse(&anchor.anchor_id).map_err(|_| 201_u16)?,
        anchor.contexts.get(&ContextId::CellFil).ok_or(270_u16)?.seq, decided_at).map_err(|_| 201_u16)?;
    let mut inputs = evidence.inputs.clone();
    let mut clauses = BTreeMap::new();
    let mut projections = BTreeMap::new();
    for (key, row) in &census.rows {
        let id = term(key).ok_or(201_u16)?;
        let Some(declaration) = declarations.get(&id) else { continue; };
        if declaration.filing_source != row.filing.source { return Err(270); }
        let period = *evidence.periods.get(key).ok_or(270_u16)?;
        let Projected::Visible(selected) = read_legal_selection(&node.ledger, &node.cas,
            &legal_scope(&reader.scope).ok_or(201_u16)?, &declaration.instrument, period,
            registry, context, anchor, decided_at).map_err(|_| 270_u16)? else { return Err(270); };
        let selected = selected.map_err(|_| 222_u16)?;
        let (zones, resolved_basis, primary_fact, primary_source, basis_evidence) = match &declaration.basis {
            DeclarationBasis::Annual { fact, rate } => {
                let first = selected.selection.segments().first().ok_or(222_u16)?.view();
                if first.id() != *fact || !matches!(first.payload(), LegalPayloadView::Clause { .. })
                    || selected.selection.segments().iter().any(|segment| segment.view().id() != *fact)
                    || !first.time().effective().contains_interval(period) { return Err(222); }
                let clause = ClauseEvidence::from_selected(first, id.clone())
                    .map_err(|error| error.refusal_code().unwrap_or(201))?;
                let zone = selected_zone(node, *fact, rate, &selected, &row.filing,
                    matches!(declaration.mechanism, Mechanism::Tracker(_))).ok_or(270_u16)?;
                let zones = BTreeMap::from([(ScopeId::parse("annual").map_err(|_| 201_u16)?, zone)]);
                (zones, ResolvedBasis::Annual { evidence: clause, rate_source: rate.source,
                    receipts: rate.receipts }, *fact, rate.source, None)
            }
            DeclarationBasis::Slices(schedule) => {
                let result = slices::resolve(node, schedule, key, period, &selected,
                    tracker_state.as_ref(), evidence.energy_basis.as_ref(), &tracker_cut, context,
                    &id, matches!(declaration.mechanism, Mechanism::Tracker(_)))?;
                (result.zones, ResolvedBasis::Slices { period, clauses: result.clauses },
                    result.primary_fact, result.primary_source, Some(result.evidence))
            }
        };
        let account = if let Some(input) = declaration.tracker.as_ref().filter(|input| input.has_operands()) {
            Some(tracker::resolve(input, tracker_state.as_ref().ok_or(270_u16)?, key,
                period, evidence.energy_basis.as_ref().ok_or(270_u16)?, &tracker_cut, context)?)
        } else { None };
        let projection = declaration.tracker_projection.as_ref().map(|input|
            projection::resolve(node, input, key, period, tracker_state.as_ref(),
                evidence.energy_basis.as_ref(), &tracker_cut, context, anchor, registry, reader)
        ).transpose()?;
        let coverage = declaration.true_up_coverage.as_ref().map(|input|
            coverage::resolve(node, input, key, period, &declaration.instrument,
                &legal_scope(&reader.scope).ok_or(201_u16)?, registry, context, anchor, decided_at)
        ).transpose()?;
        let mut witness_body = match &resolved_basis {
            ResolvedBasis::Annual { evidence: clause, .. } => {
                let zone = zones.values().next().ok_or(270_u16)?;
                object([
                    ("schema", text("fpline.retention-tariff-basis/2")),
                    ("term", text(&id)),
                    ("filing_source_sha256", text(row.filing.source.to_hex())),
                    ("interpretation", declared.interpretation.map_or(JsonValue::Null, text)),
                    ("legal_fact", text(clause.fact)),
                    ("status_witness", text(clause.witness)),
                    ("decision_unix_secs", JsonValue::Number(decided_at.unix_seconds().to_string())),
                    ("period_start_unix_secs", JsonValue::Number(period.start().unix_seconds().to_string())),
                    ("period_end_unix_secs", JsonValue::Number(period.end().unix_seconds().to_string())),
                    ("rate", ratio(zone.rate)),
                    ("determinant", line(zone.determinant)),
                    ("tracker_sources", account.as_ref().map_or(JsonValue::Null, |value| value.evidence.clone())),
                ])
            }
            ResolvedBasis::Slices { .. } => object([
                ("schema", text("fpline.retention-tariff-basis/3")),
                ("term", text(&id)),
                ("filing_source_sha256", text(row.filing.source.to_hex())),
                ("interpretation", declared.interpretation.map_or(JsonValue::Null, text)),
                ("decision_unix_secs", JsonValue::Number(decided_at.unix_seconds().to_string())),
                ("legal_selection", text(selected.selection.fingerprint())),
                ("slices", basis_evidence.clone().ok_or(270_u16)?),
                ("tracker_sources", account.as_ref().map_or(JsonValue::Null, |value| value.evidence.clone())),
            ]),
        };
        if let Some(form) = declaration.comparison_form {
            let JsonValue::Object(fields) = &mut witness_body else { return Err(201); };
            fields.insert("schema".into(), text("fpline.retention-tariff-basis/4"));
            fields.insert("comparison_form".into(), text(form.as_str()));
        }
        if projection.is_some() || coverage.is_some() {
            let JsonValue::Object(fields) = &mut witness_body else { return Err(201); };
            fields.insert("schema".into(), text("fpline.retention-tariff-basis/5"));
            fields.insert("tracker_projection_sources".into(),
                projection.as_ref().map_or(JsonValue::Null, |value| value.evidence.clone()));
            fields.insert("true_up_coverage".into(),
                coverage.as_ref().map_or(JsonValue::Null, |value| value.evidence.clone()));
        }
        let witness = hash(&json::encode(&witness_body).map_err(|_| 201_u16)?);
        let terms = match declaration.mechanism {
            Mechanism::Fixed => ClauseTerms::FixedRetention(zones),
            Mechanism::Tracker(_) => ClauseTerms::Tracker {
                zones,
                opening: account.as_ref().map_or(FiledDth::Absent, |value| value.opening),
                true_up_posted: account.as_ref().map_or(FiledDth::Absent, |value| value.true_up_posted),
            },
        };
        if let Some(projection) = projection { projections.insert(key.clone(), projection); }
        if let Some(coverage) = coverage {
            evidence.true_up_coverage.insert(key.clone(), coverage.coverage);
            evidence.true_up_sources.insert(key.clone(), coverage.evidence);
        }
        if let Some(account) = account { evidence.tracker_sources.insert(key.clone(), account.evidence); }
        if let Some(slices) = basis_evidence { evidence.tariff_slices.insert(key.clone(), slices); }
        if let Some(form) = declaration.comparison_form { evidence.comparison_forms.insert(key.clone(), form); }
        // Older, valid census manifests have no supplemental concept map.
        // Preserve their clause and determinant while keeping every omitted
        // fuel/retention observation absent; never infer it from another line.
        let input = inputs.entry(key.clone()).or_insert_with(|| RetentionInput {
            filing_id: row.filing.filing_id.clone(), published: row.filing.published,
            source: row.filing.source, filed: Default::default(), tariff: None,
        });
        input.tariff = Some(TariffBasis {
            key: key.clone(), cut: decided_at,
            component: ScopeId::parse("fuel-lauf").map_err(|_| 201_u16)?,
            // One retained instrument supplies the selected schedule. Every
            // effective clause remains cited by its zone and slice; the
            // primary reference below is not a substitute for that coverage.
            service: declaration.instrument.clone(),
            clause: primary_fact, source: primary_source, witness, terms,
        });
        clauses.insert(key.clone(), ResolvedClause {
            basis: resolved_basis, mechanism: declaration.mechanism, effective_at: period.start(),
        });
    }
    if clauses.len() != declarations.len() { return Err(270); }
    let ledger = retention::ledger_at_cut(census, &inputs, decided_at)
        .map_err(|error| error.refusal_code())?;
    for (key, projection) in projections {
        let row = ledger.rows.get(&key).ok_or(270_u16)?;
        evidence.tracker_projections.insert(key, projection.render(row)?);
    }
    Ok(ResolvedRetention { ledger, source: declared.source, interpretation: declared.interpretation, clauses })
}

fn attribution(row: &RetentionRow, evidence: &Supplements, resolved: &ResolvedRetention,
    anchor: &Anchor, reader: &crate::FilingReader) -> Result<Option<capture::CaptureAttribution>, u16> {
    let id = term(&row.filing.key).ok_or(201_u16)?;
    let decided_at = anchor.record_time.supported().earliest();
    let mut effective_at = decided_at;
    let (total, terms) = if let Some(selected) = resolved.clauses.get(&row.filing.key) {
        effective_at = selected.effective_at;
        let Some(total) = row.assessment.difference_dth else { return Ok(None); };
        let terms = match selected.mechanism {
            Mechanism::Fixed => {
                let (Some(retained_dth), Some(fuel_dth), Some(lauf_dth)) = (
                    row.assessment.retained_dth, row.filed.fuel_used.amount(), row.filing.lauf_32.amount(),
                ) else { return Ok(None); };
                match &selected.basis {
                    ResolvedBasis::Annual { evidence: clause, .. } =>
                        CaptureTerms::FixedRetention { clause: clause.clone(), retained_dth, fuel_dth, lauf_dth },
                    ResolvedBasis::Slices { period, clauses } =>
                        CaptureTerms::FixedRetentionSlices { period: *period, slices: clauses.clone(),
                            retained_dth, fuel_dth, lauf_dth },
                }
            }
            Mechanism::Tracker(settlement_at) => match &selected.basis {
                ResolvedBasis::Annual { evidence: clause, .. } =>
                    CaptureTerms::Tracker { clause: clause.clone(), timing_interest: Rational::ZERO, settlement_at },
                ResolvedBasis::Slices { period, clauses } =>
                    CaptureTerms::TrackerSlices { period: *period, slices: clauses.clone(),
                        timing_interest: Rational::ZERO, settlement_at },
            },
        };
        (Some(total), terms)
    } else {
        (row.assessment.filed_difference_dth, CaptureTerms::Unattributed {
            reason: ScopeId::parse("missing-clause").map_err(|_| 201_u16)?,
        })
    };
    let Some(total) = total else { return Ok(None); };
    // The identity binds all reported cells and their source locators, plus
    // the captured interpretation document. Numeric coincidences cannot make
    // an amended filing or a different system the same cat_ record.
    let binding = object([
        ("row", super::row(row, evidence, false)),
        ("interpretation", resolved.interpretation.map_or(JsonValue::Null, text)),
    ]);
    let input_digest = hash(&json::encode(&binding).map_err(|_| 201_u16)?);
    capture::attribute(CaptureRequest {
        term: id.clone(), total, unit: CaptureUnit::Dth, terms,
        context: CaptureContext { world: reader.scope.world.clone(), scope: id, at: effective_at,
            decision_at: decided_at, input_anchor: anchor.digest(), input_digest },
    }).map(Some).map_err(|e| e.refusal_code().unwrap_or(201))
}

impl ServiceNode {
    pub(crate) fn handle_tariff_capture(&self, session: &VerifiedSession, args: &Fields) -> ServiceReply {
        if let Err(error) = self.sessions.require_role(session, crate::session::ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(VERB, &error);
        }
        let mut selectors = args.clone();
        let selected_term = match selectors.remove("term") {
            None => None,
            Some(JsonValue::String(value)) if value == "fuel-lauf" => None,
            Some(JsonValue::String(value)) => match ScopeId::parse(&value) {
                Ok(value) if value.as_str().strip_prefix("fuel-lauf-").is_some_and(|suffix|
                    suffix.len() == 64 && suffix.bytes().all(|b|
                        b.is_ascii_digit() || (b'a'..=b'f').contains(&b))) => Some(value),
                _ => return self.capture_usage(session),
            },
            _ => return self.capture_usage(session),
        };
        let Some(page) = Page::parse(&selectors) else { return self.capture_usage(session); };
        let cut = match self.filing_read_cut(session, VERB, &selectors, page.older) {
            Ok(value) => value, Err(reply) => return *reply,
        };
        let unavailable = |code| self.filing_reply_at_cut(self.reply_refusal_for(
            Some(session), Some("CELL-FIL"), VERB, code,
            if code == 222 { "LegalStatusInsufficient" } else { "FilingIncomplete" },
            "The complete filing and clause evidence must be available at this retained cut under current source rights.",
            ExitCode::DomainLaw, vec![]), &cut);
        if page.offset != 0 && args.get("as_of").and_then(JsonValue::as_str) != Some(cut.anchor_id.as_str()) {
            return unavailable(270);
        }
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else { return unavailable(270); };
        let data = self.with_filing_read_context(session, VERB, |registry, reader, context, _, _| {
            let config = self.filing_reads.as_ref().ok_or(270_u16)?;
            let declared = prepare_for_read(self, anchor, reader, context)?;
            let panel = config.census_panels.iter().find(|input| input.scope == reader.scope).ok_or(270_u16)?;
            if page.snapshot.is_some_and(|pin| pin != panel.sources[0].raw.source_sha256) { return Err(270); }
            let (census, _, mut evidence) = crate::census_resolve::resolve_panel(self, panel, anchor,
                registry, context, true).ok_or(270_u16)?;
            let resolved = resolve_ledger(self, &census, &mut evidence, declared, anchor, registry, reader, context)?;
            let mut filtered = resolved.ledger.clone();
            if let Some(wanted) = &selected_term {
                filtered.rows.retain(|key, _| term(key).as_ref() == Some(wanted));
            }
            let mut bounded = page.clone();
            loop {
                let mut data = bounded.data_from_population(&filtered, &resolved.ledger, &evidence).ok_or(270_u16)?;
                let JsonValue::Array(rows) = data.get_mut("rows").ok_or(270_u16)? else { return Err(201); };
                let values = filtered.rows.values().filter(|row|
                    page.cid.is_none_or(|cid| row.filing.key.cid.as_str() == cid)
                        && page.year.is_none_or(|year| row.filing.key.year == year)).skip(page.offset);
                for (rendered, source) in rows.iter_mut().zip(values) {
                    let JsonValue::Object(fields) = rendered else { return Err(201); };
                    let term_id = term(&source.filing.key).ok_or(201_u16)?;
                    fields.insert("term".into(), text(&term_id));
                    let value = attribution(source, &evidence, &resolved, anchor, reader)?;
                    let complete = value.is_some();
                    let capture = match value {
                        Some(value) => json::parse(&fpline_formats::json::encode_sorted(&value.to_json())
                            .map_err(|_| 201_u16)?).map_err(|_| 201_u16)?,
                        None => JsonValue::Null,
                    };
                    let tariff_retained = source.assessment.retained_dth;
                    let tariff_difference = source.assessment.difference_dth;
                    let selected = resolved.clauses.get(&source.filing.key);
                    let annual = selected.and_then(|selected| match &selected.basis {
                        ResolvedBasis::Annual { evidence, rate_source, receipts } => Some((evidence, rate_source, receipts)),
                        ResolvedBasis::Slices { .. } => None,
                    });
                    fields.insert("capture_basis".into(), object([
                        ("kind", text(if selected.is_some() { "source_selected_tariff" } else { "reported_retained" })),
                        ("reported_retained_dth", amount(source.assessment.filed_retained_dth)),
                        ("reported_surplus_dth", amount(source.assessment.filed_difference_dth)),
                        ("tariff_retained_dth", amount(tariff_retained)),
                        ("tariff_surplus_dth", amount(tariff_difference)),
                        ("annual_tracker_delta_dth", amount(tariff_difference.filter(|_| selected
                            .is_some_and(|d| matches!(d.mechanism, Mechanism::Tracker(_)))))),
                        ("legal_fact", annual.map_or(JsonValue::Null, |(evidence, _, _)| text(evidence.fact))),
                        ("rate_source_sha256", annual.map_or(JsonValue::Null, |(_, source, _)| text(source.to_hex()))),
                        ("determinant", annual.map_or_else(|| if selected.is_some() {
                            text("source_selected_slices")
                        } else { JsonValue::Null }, |(_, _, receipts)|
                            text(if *receipts { "receipts_16" } else { "deliveries_30" }))),
                    ]));
                    // This qualifier belongs to the reported measurement even
                    // for tracker and unknown classes with no physical kernel operands.
                    fields.insert("measurement_dominated".into(), source.assessment.measurement_dominated
                        .map_or(JsonValue::Null, JsonValue::Bool));
                    fields.insert("physical_savings_claimed".into(), JsonValue::Bool(false));
                    fields.insert("capture".into(), capture);
                    fields.insert("capture_complete".into(), JsonValue::Bool(complete));
                }
                data.insert("schema".into(), text("fpline.fuel-capture-screen/1"));
                data.insert("scope".into(), text("annual_retention_surplus"));
                data.insert("annual_tally_basis".into(), text("resolved_filing_and_tariff_evidence"));
                data.insert("population_row_count".into(), count(resolved.ledger.rows.len()));
                data.insert("mechanism_qualified".into(), JsonValue::Bool(false));
                data.insert("tariff_recovery_verified".into(), JsonValue::Bool(false));
                data.insert("timing_interest_evaluated".into(), JsonValue::Bool(false));
                data.insert("capture_source_sha256".into(), resolved.source.map_or(JsonValue::Null,
                    |source| text(source.to_hex())));
                if json::encode_object(&data).is_ok_and(|bytes| bytes.len() <= MAX_PAGE_BYTES) { break Ok(data); }
                if bounded.limit == 1 { break Err(270); }
                bounded.limit = (bounded.limit / 2).max(1);
            }
        });
        match data {
            Ok(Ok(data)) => self.reply_ok(VERB, Some(cut.anchor_id), data,
                "Reported fuel value follows retained clause evidence. Unattributed value remains in the system column; no physical savings or billing authorization is asserted.".into()),
            Ok(Err(code)) => unavailable(code),
            Err(reply) => self.filing_reply_at_cut(*reply, &cut),
        }
    }

    fn capture_usage(&self, session: &VerifiedSession) -> ServiceReply {
        self.reply_refusal_for(Some(session), Some("CELL-FIL"), VERB, 201, "InvalidCaptureSelection",
            "Select fuel-lauf or a returned fuel-lauf term, optional CID/year, and the retained anchor. Amounts and mechanisms are source-owned.",
            ExitCode::Usage, vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(value: &mut JsonValue) -> &mut Fields {
        let JsonValue::Object(fields) = value else { panic!("fixture object"); };
        fields
    }

    fn row_fields(value: &mut JsonValue) -> &mut Fields {
        let JsonValue::Array(rows) = fields(value).get_mut("terms").unwrap() else { panic!("fixture terms"); };
        fields(&mut rows[0])
    }

    fn annual_basis() -> JsonValue {
        object([
            ("kind", text("annual")),
            ("legal_fact", text(format!("lf_{}", "ef".repeat(32)))),
            ("rate", object([
                ("source_sha256", text("ab".repeat(32))),
                ("clause_start", count(0)), ("clause_end", count(12)),
                ("start", count(4)), ("end", count(8)),
                ("unit", text("percent")), ("determinant", text("receipts_16")),
            ])),
        ])
    }

    fn sliced_basis() -> JsonValue {
        object([
            ("kind", text("slices")),
            ("slices", JsonValue::Array(vec![object([
                ("id", text("annual-slice")), ("zone", JsonValue::Null),
                ("start_unix_secs", count(100)), ("end_unix_secs", count(200)),
                ("legal_fact", text(format!("lf_{}", "ef".repeat(32)))),
                ("rate", object([
                    ("source_sha256", text("ab".repeat(32))),
                    ("clause_start", count(0)), ("clause_end", count(12)),
                    ("start", count(4)), ("end", count(8)), ("unit", text("percent")),
                ])),
                ("determinant", JsonValue::Null),
            ])])),
        ])
    }

    fn version_four(basis: JsonValue, comparison_form: JsonValue) -> JsonValue {
        object([
            ("schema", text("fpline.fuel-capture/4")),
            ("terms", JsonValue::Array(vec![object([
                ("term", text(format!("fuel-lauf-{}", "ab".repeat(32)))),
                ("filing_source_sha256", text("cd".repeat(32))),
                ("instrument", text("tariff-fuel")), ("mechanism", text("fixed_retention")),
                ("settlement_unix_secs", JsonValue::Null), ("tracker", JsonValue::Null),
                ("comparison_form", comparison_form), ("basis", basis),
            ])])),
        ])
    }

    fn decode(value: &JsonValue) -> Option<Declaration> {
        declarations(&json::encode(value).unwrap())?.into_values().next()
    }

    #[test]
    fn comparison_form_is_explicit_for_both_annual_and_sliced_captured_bases() {
        for (basis, sliced) in [(annual_basis(), false), (sliced_basis(), true)] {
            for (form, expected) in [(text("combined"), Some(ComparisonForm::Combined)), (JsonValue::Null, None)] {
                let mut value = version_four(basis.clone(), form);
                let selected = decode(&value).unwrap();
                assert_eq!(selected.comparison_form, expected);
                assert_eq!(matches!(selected.basis, DeclarationBasis::Slices(_)), sliced);
                assert!(matches!(selected.mechanism, Mechanism::Fixed));
                let row = row_fields(&mut value);
                row.insert("mechanism".into(), text("tracker_with_true_up"));
                row.insert("settlement_unix_secs".into(), count(300));
                assert!(matches!(decode(&value).unwrap().mechanism, Mechanism::Tracker(_)));
            }
        }
    }

    #[test]
    fn unknown_or_omitted_comparison_forms_cannot_enable_a_filed_identity() {
        for form in [text("fuel"), text("lauf"), text("separate"), text("Combined"), text(""),
            count(0), JsonValue::Bool(true), JsonValue::Array(vec![])] {
            assert!(decode(&version_four(annual_basis(), form)).is_none());
        }
        let mut missing = version_four(annual_basis(), JsonValue::Null);
        row_fields(&mut missing).remove("comparison_form");
        assert!(decode(&missing).is_none());
        for field in ["owner", "total", "status", "rate", "legal_fact"] {
            let mut extra = version_four(annual_basis(), text("combined"));
            row_fields(&mut extra).insert(field.into(), text("not a source selector"));
            assert!(decode(&extra).is_none(), "unexpected field {field}");
        }
    }

    #[test]
    fn version_four_basis_discriminator_does_not_accept_unknown_or_mixed_shapes() {
        let valid = [annual_basis(), sliced_basis()];
        for basis in valid {
            for mutation in 0..4 {
                let mut changed = basis.clone();
                let map = fields(&mut changed);
                match mutation {
                    0 => { map.remove("kind"); },
                    1 => { map.insert("kind".into(), text("caller_total")); },
                    2 => { map.insert("amount".into(), count(100)); },
                    3 => {
                        let other = if map.get("kind") == Some(&text("annual")) { "slices" } else { "annual" };
                        map.insert("kind".into(), text(other));
                    },
                    _ => unreachable!(),
                }
                assert!(decode(&version_four(changed, text("combined"))).is_none());
            }
        }
        let mut missing_rate = annual_basis();
        fields(&mut missing_rate).remove("rate");
        assert!(decode(&version_four(missing_rate, text("combined"))).is_none());
        let mut unknown_rate = annual_basis();
        fields(fields(&mut unknown_rate).get_mut("rate").unwrap()).insert("amount".into(), count(100));
        assert!(decode(&version_four(unknown_rate, text("combined"))).is_none());
        let mut empty_slices = sliced_basis();
        fields(&mut empty_slices).insert("slices".into(), JsonValue::Array(vec![]));
        assert!(decode(&version_four(empty_slices, text("combined"))).is_none());
        let mut unknown_slice = sliced_basis();
        let JsonValue::Array(rows) = fields(&mut unknown_slice).get_mut("slices").unwrap() else { unreachable!() };
        fields(&mut rows[0]).insert("amount".into(), count(100));
        assert!(decode(&version_four(unknown_slice, text("combined"))).is_none());
    }

    #[test]
    fn legacy_capture_documents_never_imply_a_comparison_form() {
        for version in 1..=3 {
            let mut value = version_four(if version == 3 { sliced_basis() } else { annual_basis() }, JsonValue::Null);
            fields(&mut value).insert("schema".into(), text(format!("fpline.fuel-capture/{version}")));
            let row = row_fields(&mut value);
            row.remove("comparison_form");
            let JsonValue::Object(mut basis) = row.remove("basis").unwrap() else { unreachable!() };
            basis.remove("kind");
            row.extend(basis);
            if version == 1 { row.remove("tracker"); }
            let selected = decode(&value).unwrap();
            assert_eq!(selected.comparison_form, None);
            assert_eq!(matches!(selected.basis, DeclarationBasis::Slices(_)), version == 3);
            row_fields(&mut value).insert("comparison_form".into(), text("combined"));
            assert!(decode(&value).is_none(), "legacy version {version} cannot smuggle a form");
        }
    }

    #[test]
    fn captured_interpretation_accepts_only_bounded_source_selectors() {
        let term = format!("fuel-lauf-{}", "ab".repeat(32));
        let value = object([
            ("schema", text("fpline.fuel-capture/1")),
            ("terms", JsonValue::Array(vec![object([
                ("term", text(&term)), ("filing_source_sha256", text("cd".repeat(32))),
                ("instrument", text("tariff-fuel")), ("legal_fact", text(format!("lf_{}", "ef".repeat(32)))),
                ("mechanism", text("fixed_retention")), ("settlement_unix_secs", JsonValue::Null),
                ("rate", object([
                    ("source_sha256", text("ab".repeat(32))),
                    ("clause_start", count(0)), ("clause_end", count(12)),
                    ("start", count(4)), ("end", count(8)),
                    ("unit", text("percent")), ("determinant", text("receipts_16")),
                ])),
            ])])),
        ]);
        let decoded = declarations(&json::encode(&value).unwrap()).unwrap();
        assert_eq!(decoded.len(), 1);
        assert!(matches!(decoded.values().next().unwrap().mechanism, Mechanism::Fixed));
        for field in ["owner", "total", "status", "scope"] {
            let mut altered = value.clone();
            let JsonValue::Object(root) = &mut altered else { unreachable!() };
            let JsonValue::Array(rows) = root.get_mut("terms").unwrap() else { unreachable!() };
            let JsonValue::Object(row) = &mut rows[0] else { unreachable!() };
            row.insert(field.into(), text("injected"));
            assert!(declarations(&json::encode(&altered).unwrap()).is_none());
        }
        let mut duplicate = value;
        let JsonValue::Object(root) = &mut duplicate else { unreachable!() };
        let JsonValue::Array(rows) = root.get_mut("terms").unwrap() else { unreachable!() };
        rows.push(rows[0].clone());
        assert!(declarations(&json::encode(&duplicate).unwrap()).is_none());
    }

    #[test]
    fn rates_are_exact_declared_fractions_without_numeric_coercion() {
        assert_eq!(fraction(b"1.25", true), Some(Rational::new(1, 80).unwrap()));
        assert_eq!(fraction(b"0.0125", false), Some(Rational::new(1, 80).unwrap()));
        assert_eq!(fraction(b"-1.25", true), Some(Rational::new(-1, 80).unwrap()));
        assert_eq!(fraction(b"-100.001", true), None);
        for token in [b"1.25%".as_slice(), b"--1", b"+1", b"NaN", b"1e-2", b".2", b"1.", b"1,000"] {
            assert_eq!(fraction(token, true), None);
        }
        assert_eq!(fraction(b"100.001", true), None);
        assert_eq!(fraction(b"1.0001", false), None);
    }

    fn version_five(tracker: bool) -> JsonValue {
        let mut value = version_four(annual_basis(), text("combined"));
        fields(&mut value).insert("schema".into(), text("fpline.fuel-capture/5"));
        let row = row_fields(&mut value);
        if tracker {
            row.insert("mechanism".into(), text("tracker_with_true_up"));
            row.insert("settlement_unix_secs".into(), count(300));
        }
        row.insert("tracker_projection".into(), JsonValue::Null);
        row.insert("true_up_coverage".into(), JsonValue::Null);
        value
    }

    fn projection_selector() -> JsonValue {
        object([
            ("start_unix_secs", count(200)), ("end_unix_secs", count(300)),
            ("forecast_cost", JsonValue::Null), ("forecast_determinant", JsonValue::Null),
            ("policy", text("full_liquidation_without_interest")),
            ("clause", object([
                ("instrument", text("next-period-tracker")),
                ("legal_fact", text(format!("lf_{}", "ef".repeat(32)))),
                ("source_sha256", text("ab".repeat(32))),
                ("clause_start", count(0)), ("clause_end", count(12)),
            ])),
            ("floor", JsonValue::Null), ("cap", JsonValue::Null),
        ])
    }

    fn coverage_selector() -> JsonValue {
        object([
            ("legal_fact", text(format!("lf_{}", "ef".repeat(32)))),
            ("instrument", text("true-up-filing")), ("service", text("tariff-fuel")),
            ("period", text("tracker-2025")),
            ("covered_start_unix_secs", count(100)), ("covered_end_unix_secs", count(200)),
            ("effective_start_unix_secs", count(200)), ("effective_end_unix_secs", count(300)),
            ("source_sha256", text("ab".repeat(32))),
            ("clause_start", count(0)), ("clause_end", count(12)),
        ])
    }

    #[test]
    fn version_five_admits_independent_projection_and_filed_coverage_selectors() {
        for projection in [false, true] {
            for coverage in [false, true] {
                let mut value = version_five(true);
                let row = row_fields(&mut value);
                if projection { row.insert("tracker_projection".into(), projection_selector()); }
                if coverage { row.insert("true_up_coverage".into(), coverage_selector()); }
                let declaration = decode(&value).unwrap();
                assert_eq!(declaration.tracker_projection.is_some(), projection);
                assert_eq!(declaration.true_up_coverage.is_some(), coverage);
                assert_eq!(declaration.comparison_form, Some(ComparisonForm::Combined));
                assert!(declaration.tracker.is_none());
            }
        }
        assert!(decode(&version_five(false)).is_some());
    }

    #[test]
    fn version_five_rejects_missing_extra_and_nontracker_source_extensions() {
        for name in ["tracker_projection", "true_up_coverage"] {
            let mut missing = version_five(true);
            row_fields(&mut missing).remove(name);
            assert!(decode(&missing).is_none());
        }
        for (name, selector) in [
            ("tracker_projection", projection_selector()),
            ("true_up_coverage", coverage_selector()),
        ] {
            let mut fixed = version_five(false);
            row_fields(&mut fixed).insert(name.into(), selector.clone());
            assert!(decode(&fixed).is_none(), "fixed retention cannot acquire {name}");
            let mut legacy = version_four(annual_basis(), text("combined"));
            row_fields(&mut legacy).insert(name.into(), selector);
            assert!(decode(&legacy).is_none());
            let mut malformed = version_five(true);
            row_fields(&mut malformed).insert(name.into(), count(1));
            assert!(decode(&malformed).is_none());
        }
        for name in ["opening", "projected_rate", "settled", "classified"] {
            let mut injected = version_five(true);
            row_fields(&mut injected).insert(name.into(), count(1));
            assert!(decode(&injected).is_none());
        }
    }

    #[test]
    fn version_five_preserves_explicit_comparison_form_and_existing_basis_shapes() {
        for basis in [annual_basis(), sliced_basis()] {
            let mut value = version_five(true);
            let row = row_fields(&mut value);
            row.insert("basis".into(), basis);
            row.insert("comparison_form".into(), JsonValue::Null);
            row.insert("true_up_coverage".into(), coverage_selector());
            let declaration = decode(&value).unwrap();
            assert_eq!(declaration.comparison_form, None);
            assert!(declaration.true_up_coverage.is_some());
        }
        let mut unsupported = version_five(true);
        let mut projection = projection_selector();
        fields(&mut projection).insert("policy".into(), text("lagged_with_interest"));
        row_fields(&mut unsupported).insert("tracker_projection".into(), projection);
        assert!(decode(&unsupported).is_none());
        let mut injected = version_five(true);
        let mut coverage = coverage_selector();
        fields(&mut coverage).insert("settled_amount".into(), count(100));
        row_fields(&mut injected).insert("true_up_coverage".into(), coverage);
        assert!(decode(&injected).is_none());
    }
}
