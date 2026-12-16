//! A capture is an owner interpretation of a selected legal version. The
//! caller supplies only the term and cut. Neither filing totals nor tariff
//! prose classify a mechanism, and the viewer cannot supply a price or share.
use crate::{
    ServiceNode, ServiceReply, VerifiedSession,
    filing_access::permitted,
    fuel_inputs::codec::atoms::*,
    harvest_store::{
        CaptureError, CapturedBytes, RetainedSourceInput, encode_source_input, guard_source_inputs,
        project_source_inputs, reference_at_cut, retain_source_input, source_at_cut,
    },
    legal_store::{LegalReader, guard_legal_consumer_scope, legal_consumer_restrictions},
    rev_cos_inputs::{RevCosClause, clauses::verify_basis_clauses, codec::read_clause},
};
use fpline_claim::{
    DisclosureForm, DisclosureVenue, Existence, FilingDecisionScope, GuardedOutput, LegalFactId,
    Projected, Recipient, ScopeId, ViewContext, guard,
};
use fpline_core::hash::hash;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ledger::Anchor;
use fpline_tariff::capture::{CaptureAttribution, CaptureSchedule, Error, Interpretation, Rule};
use fpline_time::{CivilDate, TimeInterval};
use fpline_units::Registry;
use std::collections::BTreeMap;

const VERB: &str = "tariff.capture.show";
type Data = BTreeMap<String, JsonValue>;
pub(crate) struct Input {
    pub(crate) expected: LegalFactId,
    pub(crate) mapping: RetainedSourceInput,
}

/// Encode an already governed interpretation document for the owner's
/// deployment. Reads re-check the capture receipt and current permission.
pub fn mapping_handle(capture: &CapturedBytes) -> Result<JsonValue, CaptureError> {
    encode_source_input(&retain_source_input(capture)?)
}

pub(crate) fn fuel_key(term: &str) -> Option<(&str, i32)> {
    let (cid, year) = term.strip_prefix("fuel.")?.split_once('.')?;
    let digits = cid.strip_prefix('C')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_digit()) || year.len() != 4 {
        return None;
    }
    let year = year.parse().ok()?;
    (2021..=2025).contains(&year).then_some((cid, year))
}

/// The manifest review has already checked the complete service year.
/// Rejoin on dates, never on document order or a matching rate alone.
fn matches_review(
    row: &JsonValue,
    item: &JsonValue,
    cid: &str,
    period: TimeInterval,
    rule: Rule,
    clause: &RevCosClause,
) -> Option<()> {
    let record = &clause.record;
    let compatible = matches!(
        (field(row, "disposition").ok()?, rule),
        ("captured", Rule::FixedRetention | Rule::Tracker)
            | ("non_in_kind_clause", Rule::CosEmbedded | Rule::Tracker)
    );
    (compatible
        && period.start().unix_seconds() == midnight(item, "from")?
        && period.end().unix_seconds() == midnight(item, "until")?
        && field(item, "source").ok()? == "ferc.etariff"
        && field(item, "field").ok()? == "plain"
        && source(item.get("raw_sha256")?).ok()? == clause.source_sha256
        && source(item.get("span_sha256")?).ok()? == clause.text_sha256
        && digest(item.get("root")?).ok()? == clause.cas_root
        && record.company_id == cid
        && field(item, "tariff_id").ok()? == format!("TRF-{}", record.tariff_id)
        && field(item, "record_id").ok()? == record.record_id.to_string()
        && field(item, "option_code").ok()? == record.option_code
        && field(item, "version").ok()? == record.version)
        .then_some(())
}

fn midnight(item: &JsonValue, name: &str) -> Option<i64> {
    field(item, name)
        .ok()?
        .parse::<CivilDate>()
        .ok()?
        .unix_days()
        .checked_mul(86400)
}

fn reviewed_clauses<'a>(
    review: &'a JsonValue,
    key: (&str, i32),
    period: TimeInterval,
    count: usize,
) -> Option<(&'a JsonValue, BTreeMap<i64, &'a JsonValue>)> {
    let (cid, year) = key;
    let row = review.get("filer_year")?;
    let start = |y| Some(CivilDate::new(y, 1, 1).ok()?.unix_days() * 86400);
    if field(row, "cid").ok()? != cid
        || i32_value(row.get("year")?).ok()? != year
        || period.start().unix_seconds() != start(year)?
        || period.end().unix_seconds() != start(year + 1)?
    {
        return None;
    }
    let mut by_date = BTreeMap::new();
    for item in array(row.get("clauses")?, 128).ok()? {
        if by_date.insert(midnight(item, "from")?, item).is_some() {
            return None;
        }
    }
    (by_date.len() == count).then_some((row, by_date))
}

/// Reuse the disclosure decision and legal history for one annual roster.
/// No histories or selected versions survive the request.
pub(crate) struct CaptureRead<'a> {
    node: &'a ServiceNode,
    anchor: &'a Anchor,
    registry: &'a Registry,
    scope: &'a FilingDecisionScope,
    context: &'a ViewContext<'a>,
    legal_scope: FilingDecisionScope,
    legal: fpline_claim::SourceRestrictions,
    history: std::cell::OnceCell<Option<LegalReader<'a>>>,
}

impl<'a> CaptureRead<'a> {
    pub(crate) fn new(
        node: &'a ServiceNode,
        anchor: &'a Anchor,
        registry: &'a Registry,
        scope: &'a FilingDecisionScope,
        context: &'a ViewContext<'a>,
    ) -> Option<Self> {
        let at = anchor.record_time.supported().earliest();
        if at > context.viewer.at()
            || context.usage.form != DisclosureForm::TypedValue
            || !matches!(context.usage.venue, DisclosureVenue::Internal(_))
            || matches!(context.viewer.recipient(), Recipient::Public)
        {
            return None;
        }
        let mut legal_scope = scope.clone();
        legal_scope.context = ScopeId::parse("CELL-REG").ok()?;
        let Projected::Visible(legal) =
            legal_consumer_restrictions(&node.ledger, &legal_scope, context, anchor, at).ok()?
        else {
            return None;
        };
        let mut usage = context.usage.clone();
        usage
            .sources
            .retain(|right, _| legal.rights.sources().contains(right));
        for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
            usage.form = form;
            let ctx = ViewContext {
                usage: &usage,
                ..*context
            };
            if !matches!(
                guard_legal_consumer_scope(&node.ledger, &legal_scope, &ctx, anchor, at),
                Ok(Projected::Visible(()))
            ) {
                return None;
            }
        }
        Some(Self {
            node,
            anchor,
            registry,
            scope,
            context,
            legal_scope,
            legal,
            history: Default::default(),
        })
    }

    pub(crate) fn resolve(
        &self,
        input: &Input,
        term: &ScopeId,
        review: Option<&JsonValue>,
    ) -> Option<Result<CaptureSchedule, Error>> {
        let (node, anchor, scope, context) = (self.node, self.anchor, self.scope, self.context);
        let at = anchor.record_time.supported().earliest();
        let mapping = &input.mapping;
        if mapping.world != scope.world {
            return None;
        }
        let all = mapping.restrictions.join(&self.legal).ok()?;
        let mut usage = context.usage.clone();
        usage
            .sources
            .retain(|right, _| all.rights.sources().contains(right));
        for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
            usage.form = form;
            let ctx = ViewContext {
                usage: &usage,
                ..*context
            };
            // This is the preflight for opening source bytes. The filing
            // calculation guard below requires TypedValue and cannot stand
            // in for the independent FreeText permission check here.
            let source = GuardedOutput {
                world: &scope.world,
                label: &all.label,
                rights: &all.rights,
                existence: &Existence::ContentOnly,
                digest: mapping.raw.content_digest,
            };
            if !matches!(guard(Some(source), &ctx, || ()), Ok(Projected::Visible(())))
                || !matches!(
                    guard_source_inputs(&node.ledger, &[mapping], &ctx),
                    Ok(Projected::Visible(()))
                )
            {
                return None;
            }
        }
        let mut ready = BTreeMap::new();
        if !source_at_cut(&node.ledger, mapping, anchor, at, &mut ready).ok()? {
            return None;
        }
        let ctx = ViewContext {
            usage: &usage,
            ..*context
        };
        let Projected::Visible(verified) =
            project_source_inputs(&node.ledger, &node.cas, &[mapping], &ctx).ok()?
        else {
            return None;
        };
        let [material] = verified.as_slice() else {
            return None;
        };
        if material.metadata.retrieved_at > at
            || material.metadata.size > 1024 * 1024
            || material
                .refs
                .iter()
                .any(|r| !reference_at_cut(&node.ledger, *r, anchor, at, &mut ready))
        {
            return None;
        }
        let (_, bytes) = node.cas.get_verified(mapping.raw.cas_root).ok()?;
        if hash(&bytes) != mapping.raw.content_digest {
            return None;
        }
        let doc = json::parse(&bytes).ok()?;
        let fuel = fuel_key(term.as_str());
        let declarations = match field(&doc, "schema").ok()? {
            "fpline.tariff-capture/1" => {
                fields(
                    &doc,
                    &[
                        "schema",
                        "term",
                        "rule",
                        "instrument",
                        "interval",
                        "selector",
                        "review_sha256",
                    ],
                )
                .ok()?;
                std::slice::from_ref(&doc)
            }
            "fpline.tariff-capture/2" if fuel.is_some() => {
                fields(
                    &doc,
                    &[
                        "schema",
                        "term",
                        "instrument",
                        "interval",
                        "segments",
                        "review_sha256",
                    ],
                )
                .ok()?;
                let parts = array(doc.get("segments")?, 128).ok()?;
                if parts.len() < 2 {
                    return None;
                }
                for part in parts {
                    fields(part, &["expected_fact", "rule", "selector"]).ok()?;
                }
                parts
            }
            _ => return None,
        };
        if id(doc.get("term")?).ok()? != *term {
            return None;
        }
        let instrument = id(doc.get("instrument")?).ok()?;
        let period = read_interval(doc.get("interval")?).ok()?;
        let reader = self
            .history
            .get_or_init(|| {
                match LegalReader::open(
                    &node.ledger,
                    &node.cas,
                    &self.legal_scope,
                    self.registry,
                    context,
                    anchor,
                    at,
                )
                .ok()?
                {
                    Projected::Visible(reader) => Some(reader),
                    _ => None,
                }
            })
            .as_ref()?;
        let stored = match reader.select(&instrument, period).ok()? {
            Projected::Visible(Ok(value)) => value,
            Projected::Visible(Err(fpline_claim::RecordError::LegalStatusInsufficient)) => {
                return Some(Err(Error::InsufficientStatus));
            }
            _ => return None,
        };
        if !permitted(
            scope,
            &stored.restrictions.join(&material.restrictions).ok()?,
            context,
        ) {
            return None;
        }
        let segments = stored.selection.segments();
        if segments.len() != declarations.len() || segments.first()?.view().id() != input.expected {
            return Some(Err(Error::InsufficientStatus));
        }
        let reviewed = match fuel {
            Some(key) => {
                let review = review?;
                if source(doc.get("review_sha256")?).ok()?
                    != source(review.get("review_sha256")?).ok()?
                {
                    return None;
                }
                Some(reviewed_clauses(review, key, period, segments.len())?)
            }
            None if doc.get("review_sha256")? != &JsonValue::Null => return None,
            None => None,
        };
        let mut selectors = BTreeMap::new();
        for (part, segment) in declarations.iter().zip(segments) {
            let expected = if declarations.len() == 1 {
                input.expected
            } else {
                LegalFactId::parse(field(part, "expected_fact").ok()?).ok()?
            };
            if segment.view().id() != expected {
                return Some(Err(Error::InsufficientStatus));
            }
            if selectors
                .insert(expected, read_clause(part.get("selector")?).ok()?)
                .is_some()
            {
                return None;
            }
        }
        // Verify all versions together. Shared XML is opened once and the
        // aggregate source and excerpt limits apply to the whole schedule.
        let bindings = BTreeMap::from([(instrument.clone(), selectors)]);
        let selected =
            BTreeMap::from([(term.clone(), BTreeMap::from([(instrument.clone(), stored)]))]);
        let clauses = verify_basis_clauses(&node.cas, &[(term, &bindings)], &selected).ok()?;
        let selection = &selected.get(term)?.get(&instrument)?.selection;
        let by_fact: BTreeMap<_, _> = clauses.iter().map(|c| (c.fact, c)).collect();
        let mut specs = Vec::with_capacity(declarations.len());
        for (part, segment) in declarations.iter().zip(selection.segments()) {
            let fact = segment.view().id();
            let clause = by_fact.get(&fact)?;
            let rule = match field(part, "rule").ok()? {
                "fixed_retention" => Rule::FixedRetention,
                "tracker_with_true_up" => Rule::Tracker,
                "cos_embedded" => Rule::CosEmbedded,
                "contract_fixed" => Rule::ContractFixed,
                "pass_through" => Rule::PassThrough,
                "negotiated_formula" | "fitted_share" => {
                    return Some(Err(Error::UnauthorizedFormula));
                }
                _ => return None,
            };
            if let (Some((cid, _)), Some((row, items))) = (fuel, &reviewed) {
                if !matches!(segment.view().issuer(), fpline_claim::Issuer::Transporter(issuer) if issuer.as_str() == cid)
                {
                    return None;
                }
                let interval = segment.interval();
                let item = items.get(&interval.start().unix_seconds())?;
                matches_review(row, item, cid, interval, rule, clause)?;
            }
            specs.push(Interpretation {
                term: term.clone(),
                rule,
                fact,
                instrument: instrument.clone(),
                source: clause.source_sha256,
                span: clause.text_sha256,
                mapping: mapping.raw.source_sha256,
            });
        }
        Some(CaptureSchedule::from_selection(specs, selection))
    }
}

fn describe(cat: &CaptureAttribution) -> Option<(JsonValue, String)> {
    let body = json::parse(cat.body()).ok()?;
    let human = format!(
        "{} · {}\nClause {} · owner principal share {} · {}",
        cat.id(),
        cat.rule().class(),
        field(&body, "clause").ok()?,
        integer(body.get("owner_principal_share")?).ok()?,
        cat.rule().holding()
    );
    Some((body, human))
}

pub(crate) fn render(
    term: &ScopeId,
    review: Option<&JsonValue>,
    schedule: Option<&CaptureSchedule>,
    synthetic: Option<bool>,
) -> Option<(Data, String)> {
    let flags = json::parse(
        &fpline_formats::json::encode_sorted(&fpline_tariff::TariffFlags::new().to_json()).ok()?,
    )
    .ok()?;
    let mut data = Data::from([
        ("term".into(), text(term.as_str())),
        ("flags".into(), flags),
        (
            "review_sha256".into(),
            review
                .and_then(|r| r.get("review_sha256"))
                .cloned()
                .unwrap_or(JsonValue::Null),
        ),
    ]);
    let mut human = if let Some([cat]) = schedule.map(CaptureSchedule::periods) {
        let (body, description) = describe(cat)?;
        data.insert("cat_id".into(), text(cat.id()));
        data.insert("capture".into(), body);
        data.insert("disposition".into(), text("attributed"));
        format!("{} · {description}", term.as_str())
    } else if let Some(schedule) = schedule {
        let mut parts = Vec::new();
        let mut human = format!("{} · dated benefits required", term.as_str());
        for cat in schedule.periods() {
            let (body, description) = describe(cat)?;
            human.push_str(&format!(
                "\n{} to {} (exclusive) · {description}",
                cat.interval().start().to_utc().ok()?.date(),
                cat.interval().end().to_utc().ok()?.date()
            ));
            parts.push(object([("cat_id", text(cat.id())), ("capture", body)]));
        }
        data.insert("cat_id".into(), JsonValue::Null);
        data.insert("capture".into(), JsonValue::Null);
        data.insert("disposition".into(), text("segmented"));
        data.insert("segments".into(), JsonValue::Array(parts));
        data.insert("annual_allocation".into(), text("period_benefits_required"));
        human
    } else {
        let cause = review
            .and_then(|r| r.get("unknown_reason"))
            .and_then(JsonValue::as_str)
            .unwrap_or("missing_clause");
        data.insert("cat_id".into(), JsonValue::Null);
        data.insert("capture".into(), JsonValue::Null);
        data.insert("disposition".into(), text("system_value"));
        data.insert("unknown_reason".into(), text(cause));
        format!("{} · system value only · {cause}", term.as_str())
    };
    if let Some(synthetic) = synthetic {
        let scope = if synthetic {
            human.push_str("\nSynthetic replay. No official qualification.");
            "synthetic_replay"
        } else {
            "filing_preflight"
        };
        data.insert("fuel_scope".into(), text(scope));
    }
    Some((data, human))
}

impl ServiceNode {
    pub(crate) fn run_tariff_capture(
        &self,
        session: &VerifiedSession,
        args: &Data,
    ) -> ServiceReply {
        let invalid = || {
            self.reply_refusal_for(
                Some(session),
                Some("CELL-FIL"),
                VERB,
                201,
                "InvalidCaptureSelection",
                "Select a term and an optional knowledge cut. Fuel terms use fuel.Cdddddd.YYYY.",
                ExitCode::Usage,
                vec![],
            )
        };
        let Some(term) = args.get("term").and_then(|v| id(v).ok()) else {
            return invalid();
        };
        let fuel = fuel_key(term.as_str());
        if (term.as_str().starts_with("fuel.") && fuel.is_none())
            || args
                .keys()
                .any(|k| !matches!(k.as_str(), "term" | "as_of" | "allow_older_cut"))
        {
            return invalid();
        }
        let older = match args.get("allow_older_cut") {
            None | Some(JsonValue::Null) => false,
            Some(JsonValue::Bool(b)) => *b,
            _ => return invalid(),
        };
        let cut = match self.filing_read_cut(session, VERB, args, older) {
            Ok(c) => c,
            Err(reply) => return *reply,
        };
        let refuse = |code, name, message| {
            self.filing_reply_at_cut(
                self.reply_refusal_for(
                    Some(session),
                    Some("CELL-FIL"),
                    VERB,
                    code,
                    name,
                    message,
                    ExitCode::DomainLaw,
                    vec![],
                ),
                &cut,
            )
        };
        let unavailable = || {
            refuse(
                270,
                "IndependentReceiptRequired",
                "The selected capture evidence is unavailable at this cut under current policy.",
            )
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else {
            return unavailable();
        };
        let run =
            self.with_filing_read_context(session, VERB, |registry, reader, context, _, _| {
                let config = self.filing_reads.as_ref()?;
                let principal = ScopeId::parse(&session.principal_id).ok()?;
                let annual = if let Some((cid, year)) = fuel {
                    let panel = config
                        .census_panels
                        .iter()
                        .find(|p| p.scope == reader.scope)?;
                    Some(crate::retention::annual_review(
                        self, panel, anchor, registry, context, cid, year,
                    )?)
                } else {
                    None
                };
                let review = annual.as_ref().and_then(|a| a.citation.as_ref());
                let cat = match config.tariff_captures.get(&(principal, term.clone())) {
                    Some(input) => {
                        match CaptureRead::new(self, anchor, registry, &reader.scope, context)?
                            .resolve(input, &term, review)?
                        {
                            Ok(cat) => Some(cat),
                            Err(error) => return Some(Err(error)),
                        }
                    }
                    None if fuel.is_some() => None,
                    None => return None,
                };
                let output = render(
                    &term,
                    review,
                    cat.as_ref(),
                    annual.as_ref().map(|a| a.synthetic),
                )?;
                if json::encode_object(&output.0).ok()?.len() > 768 * 1024 {
                    return None;
                }
                Some(Ok(output))
            });
        match run {
            Err(reply) => self.filing_reply_at_cut(*reply, &cut),
            Ok(Some(Ok((data, human)))) => self.reply_ok(VERB, Some(cut.anchor_id), data, human),
            Ok(Some(Err(Error::UnauthorizedFormula))) => refuse(
                704,
                "NegotiatedFormulaUnauthorized",
                "A negotiated formula needs separate admissible authority.",
            ),
            Ok(Some(Err(Error::InsufficientStatus))) => refuse(
                222,
                "LegalStatusInsufficient",
                "The cited version does not establish the required legal status for the full interval.",
            ),
            _ => unavailable(),
        }
    }
}
