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
    legal_store::{guard_legal_consumer_scope, legal_consumer_restrictions, read_legal_selection},
    rev_cos_inputs::{RevCosClause, clauses::verify_basis_clauses, codec::read_clause},
};
use fpline_claim::{
    DisclosureForm, DisclosureVenue, Existence, FilingDecisionScope, GuardedOutput, LegalFactId,
    Projected, Recipient, ScopeId, ViewContext, guard,
};
use fpline_core::hash::hash;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ledger::Anchor;
use fpline_tariff::capture::{CaptureAttribution, Error, Interpretation, Rule};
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

fn fuel_key(term: &str) -> Option<(&str, i32)> {
    let (cid, year) = term.strip_prefix("fuel.")?.split_once('.')?;
    let digits = cid.strip_prefix('C')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_digit()) || year.len() != 4 {
        return None;
    }
    let year = year.parse().ok()?;
    (2021..=2025).contains(&year).then_some((cid, year))
}

/// The reviewed ledger binds a complete service year. A single-version
/// interpretation must not silently cover a second segment or another CID.
fn matches_review(
    review: &JsonValue,
    key: (&str, i32),
    period: TimeInterval,
    rule: Rule,
    clause: &RevCosClause,
) -> Option<()> {
    let (cid, year) = key;
    let row = review.get("filer_year")?;
    let [item] = array(row.get("clauses")?, 128).ok()? else {
        return None;
    };
    let start = |y| Some(CivilDate::new(y, 1, 1).ok()?.unix_days() * 86400);
    let record = &clause.record;
    let compatible = matches!(
        (field(row, "disposition").ok()?, rule),
        ("captured", Rule::FixedRetention | Rule::Tracker)
            | ("non_in_kind_clause", Rule::CosEmbedded | Rule::Tracker)
    );
    (compatible
        && field(row, "cid").ok()? == cid
        && i32_value(row.get("year")?).ok()? == year
        && period.start().unix_seconds() == start(year)?
        && period.end().unix_seconds() == start(year + 1)?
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

impl Input {
    fn resolve(
        &self,
        node: &ServiceNode,
        term: &ScopeId,
        anchor: &Anchor,
        registry: &Registry,
        scope: &FilingDecisionScope,
        context: &ViewContext<'_>,
        review: Option<&JsonValue>,
    ) -> Option<Result<CaptureAttribution, Error>> {
        let at = anchor.record_time.supported().earliest();
        if at > context.viewer.at()
            || self.mapping.world != scope.world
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
        let all = self.mapping.restrictions.join(&legal).ok()?;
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
                digest: self.mapping.raw.content_digest,
            };
            if !matches!(guard(Some(source), &ctx, || ()), Ok(Projected::Visible(())))
                || !matches!(
                    guard_source_inputs(&node.ledger, &[&self.mapping], &ctx),
                    Ok(Projected::Visible(()))
                )
                || !matches!(
                    guard_legal_consumer_scope(&node.ledger, &legal_scope, &ctx, anchor, at),
                    Ok(Projected::Visible(()))
                )
            {
                return None;
            }
        }
        let mut ready = BTreeMap::new();
        if !source_at_cut(&node.ledger, &self.mapping, anchor, at, &mut ready).ok()? {
            return None;
        }
        let ctx = ViewContext {
            usage: &usage,
            ..*context
        };
        let Projected::Visible(verified) =
            project_source_inputs(&node.ledger, &node.cas, &[&self.mapping], &ctx).ok()?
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
        let (_, bytes) = node.cas.get_verified(self.mapping.raw.cas_root).ok()?;
        if hash(&bytes) != self.mapping.raw.content_digest {
            return None;
        }
        let doc = json::parse(&bytes).ok()?;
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
        if field(&doc, "schema").ok()? != "fpline.tariff-capture/1"
            || id(doc.get("term")?).ok()? != *term
        {
            return None;
        }
        let instrument = id(doc.get("instrument")?).ok()?;
        let period = read_interval(doc.get("interval")?).ok()?;
        let selector = read_clause(doc.get("selector")?).ok()?;
        let stored = match read_legal_selection(
            &node.ledger,
            &node.cas,
            &legal_scope,
            &instrument,
            period,
            registry,
            context,
            anchor,
            at,
        )
        .ok()?
        {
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
        if !matches!(stored.selection.segments(),[part] if part.view().id()==self.expected) {
            return Some(Err(Error::InsufficientStatus));
        }
        let bindings = BTreeMap::from([(
            instrument.clone(),
            BTreeMap::from([(self.expected, selector)]),
        )]);
        let selected =
            BTreeMap::from([(term.clone(), BTreeMap::from([(instrument.clone(), stored)]))]);
        let clauses = verify_basis_clauses(&node.cas, &[(term, &bindings)], &selected).ok()?;
        let [clause] = clauses.as_slice() else {
            return None;
        };
        let rule = match field(&doc, "rule").ok()? {
            "fixed_retention" => Rule::FixedRetention,
            "tracker_with_true_up" => Rule::Tracker,
            "cos_embedded" => Rule::CosEmbedded,
            "contract_fixed" => Rule::ContractFixed,
            "pass_through" => Rule::PassThrough,
            "negotiated_formula" | "fitted_share" => return Some(Err(Error::UnauthorizedFormula)),
            _ => return None,
        };
        match fuel_key(term.as_str()) {
            Some(key) => {
                let review = review?;
                if source(doc.get("review_sha256")?).ok()?
                    != source(review.get("review_sha256")?).ok()?
                {
                    return None;
                }
                matches_review(review, key, period, rule, clause)?;
            }
            None if doc.get("review_sha256")? != &JsonValue::Null => return None,
            None => (),
        }
        let selection = &selected.get(term)?.get(&instrument)?.selection;
        if let Some((cid, _)) = fuel_key(term.as_str()) {
            let [part] = selection.segments() else {
                return None;
            };
            if !matches!(part.view().issuer(), fpline_claim::Issuer::Transporter(issuer) if issuer.as_str() == cid)
            {
                return None;
            }
        }
        Some(CaptureAttribution::from_selection(
            Interpretation {
                term: term.clone(),
                rule,
                fact: self.expected,
                instrument,
                source: clause.source_sha256,
                span: clause.text_sha256,
                mapping: self.mapping.raw.source_sha256,
            },
            selection,
            None,
        ))
    }
}

fn render(
    term: &ScopeId,
    review: Option<&JsonValue>,
    cat: Option<CaptureAttribution>,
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
    let human = if let Some(cat) = cat {
        let body = json::parse(cat.body()).ok()?;
        let human = format!(
            "{} · {} · {}\nClause {} · owner principal share {} · {}",
            term.as_str(),
            cat.id(),
            cat.rule().class(),
            field(&body, "clause").ok()?,
            integer(body.get("owner_principal_share")?).ok()?,
            cat.rule().holding()
        );
        data.insert("cat_id".into(), text(cat.id()));
        data.insert("capture".into(), body);
        data.insert("disposition".into(), text("attributed"));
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
                    Some(input) => match input.resolve(
                        self,
                        &term,
                        anchor,
                        registry,
                        &reader.scope,
                        context,
                        review,
                    )? {
                        Ok(cat) => Some(cat),
                        Err(error) => return Some(Err(error)),
                    },
                    None if fuel.is_some() => None,
                    None => return None,
                };
                let (mut data, mut human) = render(&term, review, cat)?;
                if let Some(annual) = annual {
                    let scope = if annual.synthetic {
                        human.push_str("\nSynthetic replay. No official qualification.");
                        "synthetic_replay"
                    } else {
                        "filing_preflight"
                    };
                    data.insert("fuel_scope".into(), text(scope));
                }
                Some(Ok((data, human)))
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
