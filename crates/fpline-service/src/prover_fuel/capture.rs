//! BD-124: a source-selected read of reported annual fuel value. Readers
//! choose a subject, never a mechanism, amount, legal status or owner share.
use super::*;
use fpline_claim::{DisclosureForm, FilingDecisionScope, LegalFactId, LegalPayloadView,
    Projected, ScopeId, ViewContext};
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use fpline_ledger::{Anchor, ContextRef};
use fpline_ratebase::census::CensusKey;
use fpline_tariff::capture::{self, CaptureContext, CaptureRequest, CaptureTerms,
    CaptureUnit, ClauseEvidence};
use fpline_time::Instant;
use fpline_units::Registry;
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
/// contain only term, filing-source and legal-fact selectors. No declaration
/// is accepted as an amount, a source permission or an operative legal status.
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
    fact: LegalFactId,
    mechanism: Mechanism,
    rate: RateSelector,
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

fn declarations(bytes: &[u8]) -> Option<BTreeMap<ScopeId, Declaration>> {
    let value = json::parse(bytes).ok()?;
    let JsonValue::Object(fields) = &value else { return None; };
    if fields.len() != 2 || value.get("schema")?.as_str()? != "fpline.fuel-capture/1" { return None; }
    let JsonValue::Array(rows) = value.get("terms")? else { return None; };
    if rows.len() > 4096 { return None; }
    let mut result = BTreeMap::new();
    for row in rows {
        let JsonValue::Object(fields) = row else { return None; };
        if fields.len() != 7 { return None; }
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
        let declaration = Declaration {
            filing_source: SourceSha256::parse_hex(row.get("filing_source_sha256")?.as_str()?).ok()?,
            instrument: ScopeId::parse(row.get("instrument")?.as_str()?).ok()?,
            fact: LegalFactId::parse(row.get("legal_fact")?.as_str()?).ok()?,
            mechanism,
            rate: rate_selector(row.get("rate")?)?,
        };
        if result.insert(term, declaration).is_some() { return None; }
    }
    Some(result)
}

fn term(key: &CensusKey) -> Option<ScopeId> {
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

/// Bounded decimal tokens only: the source owner specifies whether the
/// printed number is a fraction or percentage. No float or inferred unit.
fn fraction(token: &[u8], percent: bool) -> Option<Rational> {
    let raw = std::str::from_utf8(token).ok()?;
    let (whole, fractional) = raw.split_once('.').unwrap_or((raw, ""));
    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit())
        || !fractional.bytes().all(|b| b.is_ascii_digit())
        || (raw.contains('.') && fractional.is_empty()) { return None; }
    let mantissa = whole.bytes().chain(fractional.bytes()).try_fold(0_i128,
        |n, b| n.checked_mul(10)?.checked_add(i128::from(b - b'0')))?;
    let scale = u8::try_from(fractional.len()).ok()?.checked_add(if percent { 2 } else { 0 })?;
    let value = Rational::from_decimal(mantissa, scale).ok()?;
    (value.numerator() >= 0 && value.checked_sub(Rational::ONE).ok()?.numerator() <= 0).then_some(value)
}

fn derived_retained(node: &ServiceNode, declaration: &Declaration, selected: &crate::legal_store::StoredLegalSelection,
    row: &RetentionRow) -> Option<Rational> {
    let spec = &declaration.rate;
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
    let determinant = if spec.receipts { row.filing.receipts_16.amount()? } else { row.filing.deliveries_30.amount()? };
    if determinant.numerator() < 0 { return None; }
    rate.checked_mul(determinant).ok()
}

#[allow(clippy::too_many_arguments)]
fn attribution(node: &ServiceNode, row: &RetentionRow, evidence: &Supplements,
    input: Option<&FuelCaptureInput>, declared: &BTreeMap<ScopeId, Declaration>,
    anchor: &Anchor, registry: &Registry, reader: &crate::FilingReader,
    context: &ViewContext<'_>) -> Result<Option<(capture::CaptureAttribution, Option<Rational>)>, u16> {
    let mut total = row.assessment.filed_difference_dth;
    let mut tariff_retained = None;
    let id = term(&row.filing.key).ok_or(201_u16)?;
    let decided_at = anchor.record_time.supported().earliest();
    let mut effective_at = decided_at;
    let terms = if let Some(declaration) = declared.get(&id) {
        if declaration.filing_source != row.filing.source { return Err(270); }
        let period = *evidence.periods.get(&row.filing.key).ok_or(270_u16)?;
        effective_at = period.start();
        let Projected::Visible(selected) = read_legal_selection(&node.ledger, &node.cas,
            &legal_scope(&reader.scope).ok_or(201_u16)?, &declaration.instrument, period,
            registry, context, anchor, decided_at).map_err(|_| 270_u16)? else { return Err(270); };
        let selected = selected.map_err(|_| 222_u16)?;
        let first = selected.selection.segments().first().ok_or(222_u16)?.view();
        if first.id() != declaration.fact || !matches!(first.payload(), LegalPayloadView::Clause { .. })
            || selected.selection.segments().iter().any(|segment| segment.view().id() != declaration.fact)
            || !first.time().effective().contains_interval(period) { return Err(222); }
        let clause = ClauseEvidence::from_selected(first, id.clone()).map_err(|e| e.refusal_code().unwrap_or(201))?;
        let retained = derived_retained(node, declaration, &selected, row).ok_or(270_u16)?;
        tariff_retained = Some(retained);
        let fuel = row.filed.fuel_used.amount().ok_or(270_u16)?;
        let lauf = row.filing.lauf_32.amount().ok_or(270_u16)?;
        total = Some(retained.checked_sub(fuel).and_then(|v| v.checked_sub(lauf)).map_err(|_| 201_u16)?);
        match declaration.mechanism {
            Mechanism::Fixed => CaptureTerms::FixedRetention {
                clause,
                retained_dth: retained, fuel_dth: fuel, lauf_dth: lauf,
            },
            Mechanism::Tracker(settlement_at) => CaptureTerms::Tracker {
                clause, timing_interest: Rational::ZERO, settlement_at,
            },
        }
    } else {
        CaptureTerms::Unattributed { reason: ScopeId::parse("missing-clause").map_err(|_| 201_u16)? }
    };
    let Some(total) = total else { return Ok(None); };
    // The identity binds all reported cells and their source locators, plus
    // the captured interpretation document. Numeric coincidences cannot make
    // an amended filing or a different system the same cat_ record.
    let binding = object([
        ("row", super::row(row, evidence, false)),
        ("interpretation", input.map_or(JsonValue::Null, |input| text(input.source.raw.content_digest))),
    ]);
    let input_digest = hash(&json::encode(&binding).map_err(|_| 201_u16)?);
    capture::attribute(CaptureRequest {
        term: id.clone(), total, unit: CaptureUnit::Dth, terms,
        context: CaptureContext { world: reader.scope.world.clone(), scope: id, at: effective_at,
            decision_at: decided_at, input_anchor: anchor.digest(), input_digest },
    }).map(|value| Some((value, tariff_retained))).map_err(|e| e.refusal_code().unwrap_or(201))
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
            let input = config.fuel_capture_inputs.iter().find(|input| input.scope == reader.scope);
            if let Some(input) = input { preflight(self, input, anchor, context).ok_or(270_u16)?; }
            let panel = config.census_panels.iter().find(|input| input.scope == reader.scope).ok_or(270_u16)?;
            if page.snapshot.is_some_and(|pin| pin != panel.sources[0].raw.source_sha256) { return Err(270); }
            let (census, _, evidence) = crate::census_resolve::resolve_panel(self, panel, anchor,
                registry, context, true).ok_or(270_u16)?;
            let ledger = evidence.error.map_or_else(|| retention::ledger(&census, &evidence.inputs), Err)
                .map_err(|error| error.refusal_code())?;
            let declared = match input { Some(input) => load(self, input, anchor, context).ok_or(270_u16)?,
                None => BTreeMap::new() };
            let mut filtered = ledger.clone();
            if let Some(wanted) = &selected_term {
                filtered.rows.retain(|key, _| term(key).as_ref() == Some(wanted));
            }
            let mut bounded = page.clone();
            loop {
                let mut data = bounded.data(&filtered, &evidence).ok_or(270_u16)?;
                let JsonValue::Array(rows) = data.get_mut("rows").ok_or(270_u16)? else { return Err(201); };
                let values = filtered.rows.values().filter(|row|
                    page.cid.is_none_or(|cid| row.filing.key.cid.as_str() == cid)
                        && page.year.is_none_or(|year| row.filing.key.year == year)).skip(page.offset);
                for (rendered, source) in rows.iter_mut().zip(values) {
                    let JsonValue::Object(fields) = rendered else { return Err(201); };
                    let term_id = term(&source.filing.key).ok_or(201_u16)?;
                    fields.insert("term".into(), text(&term_id));
                    let value = attribution(self, source, &evidence, input, &declared, anchor, registry, reader, context)?;
                    let complete = value.is_some();
                    let (capture, tariff_retained) = match value {
                        Some((value, retained)) => (json::parse(&fpline_formats::json::encode_sorted(&value.to_json())
                            .map_err(|_| 201_u16)?).map_err(|_| 201_u16)?, retained),
                        None => (JsonValue::Null, None),
                    };
                    let tariff_difference = tariff_retained.zip(source.assessment.actual_dth)
                        .map(|(retained, actual)| retained.checked_sub(actual).map_err(|_| 201_u16)).transpose()?;
                    let declaration = declared.get(&term_id);
                    if let Some(retained) = tariff_retained {
                        let Some(JsonValue::Object(derived)) = fields.get_mut("derived") else { return Err(201); };
                        derived.insert("tariff_retained_dth".into(), amount(Some(retained)));
                        derived.insert("tariff_difference_dth".into(), amount(tariff_difference));
                        fields.insert("tariff_basis".into(), text("source_selected_annual_rate"));
                        fields.insert("basis_status".into(), text("clause_selected"));
                        fields.insert("unknown_cause".into(), JsonValue::Null);
                    }
                    fields.insert("capture_basis".into(), object([
                        ("kind", text(if tariff_retained.is_some() { "source_selected_tariff" } else { "reported_retained" })),
                        ("reported_retained_dth", amount(source.assessment.filed_retained_dth)),
                        ("reported_surplus_dth", amount(source.assessment.filed_difference_dth)),
                        ("tariff_retained_dth", amount(tariff_retained)),
                        ("tariff_surplus_dth", amount(tariff_difference)),
                        ("annual_tracker_delta_dth", amount(tariff_difference.filter(|_| declaration
                            .is_some_and(|d| matches!(d.mechanism, Mechanism::Tracker(_)))))),
                        ("legal_fact", declaration.map_or(JsonValue::Null, |d| text(d.fact))),
                        ("rate_source_sha256", declaration.map_or(JsonValue::Null, |d| text(d.rate.source.to_hex()))),
                        ("determinant", declaration.map_or(JsonValue::Null, |d| text(if d.rate.receipts { "receipts_16" } else { "deliveries_30" }))),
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
                data.insert("annual_tally_basis".into(), text("reported_cells_without_capture_declarations"));
                data.insert("population_row_count".into(), count(ledger.rows.len()));
                data.insert("mechanism_qualified".into(), JsonValue::Bool(false));
                data.insert("tariff_recovery_verified".into(), JsonValue::Bool(false));
                data.insert("timing_interest_evaluated".into(), JsonValue::Bool(false));
                data.insert("capture_source_sha256".into(), input.map_or(JsonValue::Null,
                    |input| text(input.source.raw.source_sha256.to_hex())));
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
        for token in [b"1.25%".as_slice(), b"-1", b"NaN", b"1e-2", b".2", b"1.", b"1,000"] {
            assert_eq!(fraction(token, true), None);
        }
        assert_eq!(fraction(b"100.001", true), None);
        assert_eq!(fraction(b"1.0001", false), None);
    }
}
