//! Read admitted crosswalks under the original decision cut and current grants.
//! Pair and filing decisions use the crosswalk engine's joint projection.
use super::{ent_pair, lstate_str, parse_xw_sch, wc, xwh, xwi, xwm};
use crate::fuel_inputs::codec::atoms::{availability, cut, interval, number, object, text};
use crate::{ServiceNode, ServiceReply, VerifiedSession, filing_wire};
use fpline_claim::{
    DisclosureForm, Existence, FilingForm, FilingSelection, GuardedOutput, Label, Projected,
    QueryCut, Restriction, RightsManifest, ViewContext, guard,
};
use fpline_core::{
    Digest,
    hash::{hash, sha256_bytes},
};
use fpline_envelope::{JsonValue, json};
use fpline_time::{AvailabilityTime, Instant};
use std::collections::{BTreeMap, BTreeSet};

type Fields = BTreeMap<String, JsonValue>;
const GET: &str = "alignment.xwalk.get";
const REVIEW: &str = "ratebase.known_answer";
const DEFAULT_FLOOR: f64 = 0.98;

pub(super) struct Lookup<'a, 'p> {
    pub history: &'a xwh::CrosswalkHistory,
    pub spec: &'a wc::ParsedCrosswalkHistorySpec,
    pub cut: &'a QueryCut,
    pub valid_at: Instant,
    pub context: &'a ViewContext<'p>,
}

pub(crate) fn check_filing_sources(
    selected: &FilingSelection,
    binding: &wc::ParsedFilingBinding,
) -> Result<(), xwi::CrosswalkError> {
    if !binding
        .source_sha256s
        .contains(&selected.fact().source_sha256())
        || !selected
            .material_source_sha256s()
            .is_subset(&binding.source_sha256s)
    {
        return Err(xwi::CrosswalkError::NoProvenance);
    }
    Ok(())
}

/// Reconstruct a filing receipt at the intersection of its consumers' original
/// cuts. Using today's sequence here would give an old link a new evidence ID
/// (and violate check_derived_at) after an unrelated write.
pub(super) fn filing_origins(
    spec: &wc::ParsedCrosswalkHistorySpec,
) -> BTreeMap<&str, (u64, Option<Instant>)> {
    let mut origins = BTreeMap::new();
    let consumers = spec
        .companies
        .iter()
        .map(|r| (&r.evidence_refs, &r.admission))
        .chain(spec.points.iter().map(|r| (&r.evidence_refs, &r.admission)))
        .chain(
            spec.respondents
                .iter()
                .map(|r| (&r.evidence_refs, &r.admission)),
        )
        .chain(spec.links.iter().map(|r| (&r.evidence_refs, &r.admission)))
        .chain(spec.events.iter().map(|r| (&r.evidence_refs, &r.admission)));
    for (refs, admission) in consumers {
        let at = match admission.available_to_decider {
            AvailabilityTime::Supported(time) => Some(time.earliest()),
            _ => None,
        };
        for id in refs {
            let origin = origins
                .entry(id.as_str())
                .or_insert((admission.sequence, at));
            origin.0 = origin.0.min(admission.sequence);
            origin.1 = origin.1.min(at);
        }
    }
    origins
}

pub(super) fn floor(args: &Fields) -> Result<Option<f64>, &'static str> {
    let invalid = "join_floor must be finite in [0, 1].";
    match args.get("join_floor") {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::String(value) | JsonValue::Number(value)) => {
            let v: f64 = value.trim().parse().map_err(|_| invalid)?;
            if !(0.0..=1.0).contains(&v) {
                return Err(invalid);
            }
            Ok(Some(v))
        }
        _ => Err(invalid),
    }
}

fn ids(values: &BTreeSet<Digest>) -> JsonValue {
    JsonValue::Array(values.iter().map(text).collect())
}

pub(super) fn join_json(join: &xwh::DecisionJoin) -> JsonValue {
    let (kind, id) = ent_pair(join.entity());
    object([
        ("entity_kind", text(kind)),
        ("entity_id", text(id)),
        (
            "confidence",
            text(format!("{:.6}", join.confidence().get())),
        ),
        ("link_ids", ids(join.links())),
        ("fingerprint", text(join.fingerprint())),
    ])
}

fn method(value: &xwh::MatchMethod) -> JsonValue {
    use xwm::{Comparison, Feature};
    match value {
        xwh::MatchMethod::IssuerExact { evidence } => object([
            ("type", text("issuer_exact")),
            ("evidence_id", text(evidence)),
        ]),
        xwh::MatchMethod::Statistical { technique, score } => {
            let contributions = score
                .contributions()
                .iter()
                .map(|part| {
                    let (outcome, reason) = match part.comparison() {
                        Comparison::Agree => ("agree", JsonValue::Null),
                        Comparison::Disagree => ("disagree", JsonValue::Null),
                        Comparison::Unavailable(reason) => ("unavailable", text(reason.as_str())),
                    };
                    let name = match part.feature() {
                        Feature::Name => "name",
                        Feature::Commodity => "commodity",
                        Feature::States => "states",
                        Feature::Counties => "counties",
                        Feature::Coordinates => "coordinates",
                    };
                    object([
                        ("feature", text(name)),
                        ("comparison", text(outcome)),
                        ("reason", reason),
                        (
                            "weight",
                            part.weight().map_or(JsonValue::Null, |w| number(w.get())),
                        ),
                    ])
                })
                .collect();
            let technique = match technique {
                xwh::MatchTechnique::NormalizedName => "normalized_name",
                xwh::MatchTechnique::NameCommodityState => "name_commodity_state",
                xwh::MatchTechnique::CountyFootprint => "county_footprint",
                xwh::MatchTechnique::Spatial => "spatial",
                xwh::MatchTechnique::Manual => "manual",
            };
            let binding = score.model_binding();
            object([
                ("type", text("statistical")),
                ("technique", text(technique)),
                (
                    "candidate_input_digest",
                    text(score.candidate_input_digest()),
                ),
                ("model_digest", text(score.model_digest())),
                ("model_source", text(binding.source)),
                ("model_registry", text(binding.registry)),
                ("score_digest", text(score.digest())),
                ("contributions", JsonValue::Array(contributions)),
                ("weight", number(score.weight().get())),
                ("prior_log_odds", number(score.prior_log_odds().get())),
                ("log_odds", number(score.log_odds().get())),
                ("posterior", number(score.posterior().get())),
                (
                    "nonmatch_posterior",
                    number(score.nonmatch_posterior().get()),
                ),
            ])
        }
    }
}

pub(super) fn candidate_json(c: &xwh::LinkView, detail: bool) -> JsonValue {
    let (kind, id) = ent_pair(c.entity());
    let mut fields = Fields::from([
        ("link_id".into(), text(c.id())),
        ("entity_kind".into(), text(kind)),
        ("entity_id".into(), text(id)),
        ("state".into(), text(lstate_str(c.state()))),
        (
            "proposed_state".into(),
            text(lstate_str(c.proposed_state())),
        ),
        (
            "confidence".into(),
            text(format!("{:.6}", c.confidence().get())),
        ),
        ("confidence_exact".into(), number(c.confidence().get())),
        ("valid".into(), interval(c.valid())),
        ("recorded_sequence".into(), number(c.recorded().sequence)),
        (
            "available_to_decider".into(),
            availability(c.recorded().available_to_decider),
        ),
        ("evidence_count".into(), number(c.evidence().len())),
    ]);
    if detail {
        fields.insert("evidence_ids".into(), ids(c.evidence()));
        fields.insert("method".into(), method(c.method()));
        fields.insert("admission_witness".into(), text(c.recorded().witness));
    }
    JsonValue::Object(fields)
}

// Typed access already covered the complete material, including losing links.
// Source-authored text additionally requires FreeText for that same use.
fn may_quote(query: &Lookup<'_, '_>) -> bool {
    let mut usage = query.context.usage.clone();
    usage.form = DisclosureForm::FreeText;
    let Ok(rights) = RightsManifest::new(usage.sources.keys().copied()) else {
        return false;
    };
    let Ok(label) = Label::new([Restriction::Internal]).and_then(|l| l.join(&query.spec.sender))
    else {
        return false;
    };
    let context = ViewContext {
        usage: &usage,
        ..*query.context
    };
    matches!(
        guard(
            Some(GuardedOutput {
                world: &query.spec.scope.world,
                label: &label,
                rights: &rights,
                existence: &Existence::ContentOnly,
                digest: query.spec.scope.observation_policy,
            }),
            &context,
            || ()
        ),
        Ok(Projected::Visible(()))
    )
}

fn snapshot(row: &xwi::SnapshotView) -> JsonValue {
    use xwi::SourceGrain;
    let grain = match row.grain {
        SourceGrain::FercDbfRespondent => "ferc_dbf_respondent",
        SourceGrain::PhmsaOpid => "phmsa_opid",
        SourceGrain::NpmsCountyMileage => "npms_county_mileage",
        SourceGrain::Eia176Company => "eia176_company",
        SourceGrain::CerCompany => "cer_company",
        SourceGrain::CerKeyPoint => "cer_key_point",
        SourceGrain::MatchModel => "match_model",
        SourceGrain::MethodRegistry => "method_registry",
    };
    let manifest = row.manifest.as_ref().map_or(JsonValue::Null, |m| {
        object([
            ("digest", text(m.digest)),
            ("source", text(m.source)),
            ("review_source", text(m.review_source)),
            ("vintage", text(m.vintage.as_str())),
            ("opid_sha256", text(m.opid_sha256.to_hex())),
            (
                "county_mileage_sha256",
                text(m.county_mileage_sha256.to_hex()),
            ),
            (
                "eia176_company_sha256",
                text(m.eia176_company_sha256.to_hex()),
            ),
        ])
    });
    object([
        ("grain", text(grain)),
        ("source_key", text(row.source_key.as_str())),
        ("content_digest", text(row.content_digest)),
        ("schema_sha256", text(row.schema_sha256.to_hex())),
        ("valid", interval(row.valid)),
        ("manifest", manifest),
    ])
}

pub(super) fn explain(data: &mut Fields, view: &xwh::CrosswalkView, query: &Lookup<'_, '_>) {
    let allowed = may_quote(query);
    let mut quotes = BTreeMap::new();
    let mut quote = |id: Digest, role: &str, value: &str| {
        if !allowed {
            return JsonValue::Null;
        }
        let sha = Digest::from_bytes(sha256_bytes(value.as_bytes()));
        let key = format!("{id}:{role}:{sha}");
        quotes.entry(key.clone()).or_insert_with(|| {
            object([
                ("source_ref", text(&key)),
                ("lane", text(format!("label.{id}"))),
                ("sha256", text(sha)),
                ("text", text(value)),
            ])
        });
        text(key)
    };
    let evidence = view
        .evidence()
        .iter()
        .map(|ev| {
            let locator = match &ev.locator {
                xwi::EvidenceLocator::Filing(id) => {
                    object([("kind", text("filing")), ("fact_id", text(id.as_str()))])
                }
                xwi::EvidenceLocator::Table(row) => object([
                    ("kind", text("table")),
                    ("table_ref", quote(ev.id, "table", &row.table)),
                    ("row_ref", quote(ev.id, "row", &row.row)),
                    ("column_ref", quote(ev.id, "column", &row.column)),
                ]),
            };
            object([
                ("evidence_id", text(ev.id)),
                ("source_sha256", text(ev.raw_sha256.to_hex())),
                ("parser", text(ev.parser.parser.as_str())),
                ("parser_version", text(ev.parser.parser_version.as_str())),
                ("retrieved_at", number(ev.retrieved_at.unix_seconds())),
                ("url_ref", quote(ev.id, "url", &ev.source_url)),
                ("locator", locator),
                (
                    "snapshot",
                    ev.snapshot.as_deref().map_or(JsonValue::Null, snapshot),
                ),
            ])
        })
        .collect();
    let respondents = view
        .respondents()
        .iter()
        .map(|r| {
            object([
                ("cid", text(r.cid.value())),
                ("company_id", text(r.company.as_str())),
                (
                    "forms",
                    JsonValue::Array(r.forms.iter().map(filing_wire::form).collect()),
                ),
                ("valid", interval(r.valid)),
                ("recorded_sequence", number(r.admission.sequence)),
                ("evidence_ids", ids(&r.evidence)),
            ])
        })
        .collect();
    let events = view
        .lifecycle_events()
        .iter()
        .map(|event| {
            let (kind, old, new) = match &event.kind {
                xwh::LinkEventKind::Retire { link } => ("retire", link, JsonValue::Null),
                xwh::LinkEventKind::Supersede {
                    predecessor,
                    successor,
                } => ("supersede", predecessor, text(successor)),
            };
            object([
                ("kind", text(kind)),
                ("predecessor", text(old)),
                ("successor", new),
                ("recorded_sequence", number(event.admission.sequence)),
                ("valid", interval(event.valid)),
                ("evidence_ids", ids(&event.evidence)),
            ])
        })
        .collect();
    data.extend([
        ("cut".into(), cut(view.cut())),
        ("evidence".into(), JsonValue::Array(evidence)),
        ("respondents".into(), JsonValue::Array(respondents)),
        ("lifecycle_events".into(), JsonValue::Array(events)),
        (
            "untrusted".into(),
            JsonValue::Array(quotes.into_values().collect()),
        ),
    ]);
}

fn company_identifier(scheme: &str, value: &str) -> Result<xwi::Identifier, xwi::CrosswalkError> {
    let scheme = parse_xw_sch(scheme)?;
    if scheme == xwi::IdentifierScheme::CerKeyPoint {
        return Err(xwi::CrosswalkError::Invalid(
            "A key point is not a company identifier.",
        ));
    }
    xwi::Identifier::new(scheme, value)
}

fn company_join(
    read: &xwh::AuthorizedCrosswalk<'_>,
    floor: f64,
) -> Result<xwh::DecisionJoin, xwi::CrosswalkError> {
    let join = read.join(floor)?;
    if !matches!(join.entity(), xwi::EntityRef::Company(_)) {
        return Err(xwi::CrosswalkError::NoIdentity);
    }
    Ok(join)
}

fn side(join: &xwh::DecisionJoin, view: &xwh::CrosswalkView) -> JsonValue {
    object([
        ("scheme", text(join.identifier().scheme().as_str())),
        ("identifier", text(join.identifier().value())),
        ("view_fingerprint", text(view.fingerprint())),
        ("decision_join", join_json(join)),
        (
            "candidates",
            JsonValue::Array(
                view.candidates()
                    .iter()
                    .map(|c| candidate_json(c, false))
                    .collect(),
            ),
        ),
    ])
}

impl ServiceNode {
    pub(super) fn bound_identity_reply(
        &self,
        s: &VerifiedSession,
        verb: &str,
        data: &Fields,
    ) -> Result<(), ServiceReply> {
        if !json::encode_object(data).is_ok_and(|bytes| bytes.len() <= 768 * 1024) {
            return Err(self.w_code(
                s,
                "CELL-FIL",
                verb,
                Some(270),
                "CrosswalkViewTooLarge",
                "Crosswalk evidence exceeds the response limit.",
            ));
        }
        Ok(())
    }

    // Check disclosure of every requested record before releasing a diagnostic
    // about any one record. Absence and an undisclosed candidate look alike.
    fn crosswalk_reads(
        &self,
        s: &VerifiedSession,
        verb: &str,
        query: &Lookup<'_, '_>,
        keys: &[(xwi::Identifier, Instant)],
    ) -> Result<Vec<xwh::CrosswalkRead>, ServiceReply> {
        let mut reads = Vec::with_capacity(keys.len());
        let mut failure = None;
        for (id, valid_at) in keys {
            let request = xwh::CrosswalkQuery {
                identifier: id.clone(),
                valid_at: *valid_at,
                cut: query.cut.clone(),
                require_link: None,
            };
            match query
                .history
                .get(&request, &query.spec.sender, query.context)
            {
                Ok(Projected::Visible(Ok(read))) => reads.push(read),
                Ok(Projected::Visible(Err(error))) => {
                    failure.get_or_insert(error);
                }
                Ok(Projected::NotFound | Projected::Redacted { .. }) => {
                    return Err(self.w_code(
                        s,
                        "CELL-FIL",
                        verb,
                        Some(201),
                        "CrosswalkUnavailable",
                        "The complete identity evidence is unavailable at this cut.",
                    ));
                }
                Err(error) => return Err(self.w_err(s, "CELL-FIL", verb, error.into(), false)),
            }
        }
        if let Some(error) = failure {
            return Err(self.w_code(
                s,
                "CELL-FIL",
                verb,
                error.refusal_code(),
                "CrosswalkRefused",
                error,
            ));
        }
        Ok(reads)
    }

    pub(super) fn compare_companies(
        &self,
        s: &VerifiedSession,
        args: &Fields,
        hid: &str,
        query: &Lookup<'_, '_>,
    ) -> Result<ServiceReply, ServiceReply> {
        let bad = |msg| self.w_usage(s, "CELL-FIL", GET, "InvalidComparison", msg);
        let arg = |key| {
            args.get(key)
                .and_then(JsonValue::as_str)
                .ok_or_else(|| bad("Supply scheme, identifier and compare_to."))
        };
        let (scheme, value) = arg("compare_to")?
            .split_once(':')
            .ok_or_else(|| bad("Expected scheme:value."))?;
        let identifier = |scheme: &str, value: &str| {
            company_identifier(scheme, value)
                .map_err(|e| self.w_usage(s, "CELL-FIL", GET, "InvalidComparison", e))
        };
        let left = identifier(arg("scheme")?, arg("identifier")?)?;
        let right = identifier(scheme, value)?;
        if left == right {
            return Err(bad("Choose two distinct identifiers."));
        }
        let threshold = floor(args).map_err(bad)?.unwrap_or(DEFAULT_FLOOR);
        let keys = [(left, query.valid_at), (right, query.valid_at)];
        let reads = self.crosswalk_reads(s, GET, query, &keys)?;
        let refs: Vec<_> = reads.iter().collect();
        let result = xwh::project_crosswalk_calculation(
            &query.spec.scope.world,
            &refs,
            &[],
            &[],
            &query.spec.sender,
            query.context,
            |authorized| {
                let [a, b] = authorized else {
                    return Err(xwi::CrosswalkError::NoIdentity);
                };
                for (item, (key, at)) in authorized.iter().zip(&keys) {
                    let view = item.view();
                    if view.scope() != &query.spec.scope
                        || view.identifier() != key
                        || view.cut() != query.cut
                        || view.valid_at() != *at
                    {
                        return Err(xwi::CrosswalkError::NoIdentity);
                    }
                }
                let pair = (company_join(a, threshold), company_join(b, threshold));
                if matches!(
                    &pair,
                    (Err(xwi::CrosswalkError::ConflictedLinkJoin), _)
                        | (_, Err(xwi::CrosswalkError::ConflictedLinkJoin))
                ) {
                    return Err(xwi::CrosswalkError::ConflictedLinkJoin);
                }
                let (first, second) = (pair.0?, pair.1?);
                let same = first.entity() == second.entity();
                let mut bytes = b"fpline.crosswalk.company-pair/1\0".to_vec();
                bytes.extend_from_slice(first.fingerprint().as_bytes());
                bytes.extend_from_slice(second.fingerprint().as_bytes());
                let data = Fields::from([
                    ("history_id".into(), text(hid)),
                    ("cut".into(), cut(query.cut)),
                    (
                        "valid_at_unix_secs".into(),
                        number(query.valid_at.unix_seconds()),
                    ),
                    ("join_floor".into(), number(threshold)),
                    ("same_company".into(), JsonValue::Bool(same)),
                    ("left".into(), side(&first, a.view())),
                    ("right".into(), side(&second, b.view())),
                    ("comparison_digest".into(), text(hash(&bytes))),
                ]);
                Ok((same, data))
            },
        )
        .map_err(|e| self.w_err(s, "CELL-FIL", GET, e.into(), false))?;
        let (same, data) = self.unwrap_proj(
            s,
            "CELL-FIL",
            GET,
            result,
            xwi::CrosswalkError::refusal_code,
        )?;
        self.bound_identity_reply(s, GET, &data)?;
        let answer = if same {
            "the same company"
        } else {
            "different companies"
        };
        Ok(self.reply_ok(
            GET,
            Some(query.cut.anchor().as_str().to_owned()),
            data,
            format!("The two admitted identifiers resolve to {answer}."),
        ))
    }
}

// A CID can be held by different companies at the two ends of the review.
// No name match, later company or unqualified score can fill an endpoint.
fn respondent_join(
    read: &xwh::AuthorizedCrosswalk<'_>,
) -> Result<xwh::DecisionJoin, xwi::CrosswalkError> {
    let decision = company_join(read, DEFAULT_FLOOR)?;
    let xwi::EntityRef::Company(company) = decision.entity() else {
        return Err(xwi::CrosswalkError::NoIdentity);
    };
    let mut supported = false;
    for r in read.view().respondents().iter().filter(|r| {
        &r.cid == decision.identifier()
            && r.valid.contains(decision.valid_at())
            && r.forms.contains(&FilingForm::Form6)
    }) {
        if &r.company != company {
            return Err(xwi::CrosswalkError::ConflictedLinkJoin);
        }
        supported = true;
    }
    if !supported {
        return Err(xwi::CrosswalkError::NoProvenance);
    }
    Ok(decision)
}

fn endpoint(
    read: &xwh::AuthorizedCrosswalk<'_>,
    join: &Result<xwh::DecisionJoin, xwi::CrosswalkError>,
) -> JsonValue {
    let view = read.view();
    object([
        ("valid_at_unix_secs", number(view.valid_at().unix_seconds())),
        ("view_fingerprint", text(view.fingerprint())),
        (
            "link_ids",
            JsonValue::Array(view.candidates().iter().map(|c| text(c.id())).collect()),
        ),
        (
            "decision_join",
            join.as_ref().map_or(JsonValue::Null, join_json),
        ),
        (
            "refusal_code",
            join.as_ref()
                .err()
                .and_then(xwi::CrosswalkError::refusal_code)
                .map_or(JsonValue::Null, number),
        ),
    ])
}

fn roster(
    plan: &wc::ParsedLineagePlanSpec,
) -> Result<Vec<(xwi::Identifier, Instant)>, xwi::CrosswalkError> {
    let mut filers = BTreeSet::new();
    for row in &plan.rows {
        let wc::ParsedLineageDisposition::Eligible { operands, .. } = &row.disposition else {
            continue;
        };
        filers.insert(row.cid.as_str());
        for op in operands.values() {
            for step in &op.transforms {
                if let wc::ParsedLineageTransform::Consolidate { fact, .. } = step
                    && let fpline_claim::FilingRespondent::Cid(id) = &fact.key.cell.respondent
                {
                    filers.insert(id.as_str());
                }
            }
        }
    }
    let mut keys = Vec::new();
    for cid in filers {
        let id = xwi::Identifier::new(xwi::IdentifierScheme::FercCid, cid)?;
        for period in [plan.base_period, plan.end_period] {
            // Filing periods are half-open. The exclusive end belongs to the following year.
            let last = period
                .end()
                .unix_seconds()
                .checked_sub(1)
                .ok_or(xwi::CrosswalkError::NoIdentity)?;
            keys.push((id.clone(), Instant::from_unix_seconds(last)));
        }
    }
    Ok(keys)
}

impl ServiceNode {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lineage_identities(
        &self,
        s: &VerifiedSession,
        store: &wc::AdmittedWitnessStore,
        history_id: &str,
        plan: &wc::ParsedLineagePlanSpec,
        book: &wc::ParsedRatebaseWorkpaperSpec,
        decision: &QueryCut,
        context: &ViewContext<'_>,
        selections: &[&FilingSelection],
        selected: Option<&str>,
    ) -> Result<JsonValue, ServiceReply> {
        let failure = |e: xwi::CrosswalkError| {
            self.w_code(
                s,
                "CELL-SCR",
                REVIEW,
                e.refusal_code(),
                "CrosswalkRefused",
                e,
            )
        };
        let spec = store
            .crosswalk_history(history_id)
            .map_err(|e| self.w_err(s, "CELL-SCR", REVIEW, e, false))?;
        let (history, _) = self.admitted_crosswalk(s, REVIEW, store, spec, decision, context)?;
        let keys = roster(plan).map_err(failure)?;
        let query = Lookup {
            history: &history,
            spec,
            cut: decision,
            valid_at: decision.at(),
            context,
        };
        let reads = self.crosswalk_reads(s, REVIEW, &query, &keys)?;
        let refs: Vec<_> = reads.iter().collect();
        let sources: Vec<_> = plan
            .sources
            .values()
            .map(|source| &source.admission.restrictions)
            .chain(std::iter::once(&book.admission.restrictions))
            .chain(book.sources.iter().map(|(_, source)| &source.restrictions))
            .collect();
        let sender = plan
            .sender
            .join(&book.sender)
            .and_then(|label| label.join(&spec.sender))
            .map_err(|e| self.w_err(s, "CELL-SCR", REVIEW, e.into(), false))?;
        let projection = xwh::project_crosswalk_calculation(
            &plan.scope.world,
            &refs,
            selections,
            &sources,
            &sender,
            context,
            |authorized| {
                if spec.scope != plan.scope
                    || spec.scope_tag != plan.scope_tag
                    || book.world != plan.scope.world
                    || authorized.len() != keys.len()
                    || authorized.iter().zip(&keys).any(|(read, (id, at))| {
                        let view = read.view();
                        view.cut() != decision
                            || view.scope() != &plan.scope
                            || view.valid_at() != *at
                            || view.identifier() != id
                            || *at > decision.at()
                    })
                {
                    return Err(xwi::CrosswalkError::NoIdentity);
                }
                let mut rows = Vec::new();
                let mut matched = 0usize;
                let mut changed = 0usize;
                let mut bytes = b"fpline.crosswalk.lineage-respondents/1\0".to_vec();
                bytes.extend_from_slice(xwh::function_digest().as_bytes());
                bytes.extend_from_slice(&DEFAULT_FLOOR.to_le_bytes());
                for pair in authorized.chunks_exact(2) {
                    let cid = pair[0].view().identifier().value();
                    let base = respondent_join(&pair[0]);
                    let end = respondent_join(&pair[1]);
                    let status = match (&base, &end) {
                        (Ok(a), Ok(b)) if a.entity() == b.entity() => {
                            matched += 1;
                            "same_company"
                        }
                        (Ok(_), Ok(_)) => {
                            changed += 1;
                            "company_changed"
                        }
                        _ => "incomplete",
                    };
                    let row = object([
                        ("cid", text(cid)),
                        ("status", text(status)),
                        ("base", endpoint(&pair[0], &base)),
                        ("end", endpoint(&pair[1], &end)),
                    ]);
                    let encoded = json::encode(&row).map_err(|_| {
                        xwi::CrosswalkError::Invalid("Invalid respondent evidence.")
                    })?;
                    bytes.extend_from_slice(hash(&encoded).as_bytes());
                    if selected.is_none_or(|id| id == cid) {
                        rows.push(row);
                    }
                }
                let total = keys.len() / 2;
                Ok(object([
                    ("history_id", text(history_id)),
                    ("identity_digest", text(hash(&bytes))),
                    ("join_floor", number(DEFAULT_FLOOR)),
                    ("cid_count", number(total)),
                    ("same_company_count", number(matched)),
                    ("changed_company_count", number(changed)),
                    ("incomplete_count", number(total - matched - changed)),
                    ("rows", JsonValue::Array(rows)),
                ]))
            },
        )
        .map_err(|e| self.w_err(s, "CELL-SCR", REVIEW, e.into(), false))?;
        self.unwrap_proj(
            s,
            "CELL-SCR",
            REVIEW,
            projection,
            xwi::CrosswalkError::refusal_code,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issuer_scheme_and_decision_floor_are_checked_before_join() {
        assert!(company_identifier("phmsa_opid", "47").is_ok());
        assert!(company_identifier("ferc_cid", "47").is_err());
        assert!(company_identifier("cer_key_point", "Border").is_err());
        assert_eq!(
            floor(&Fields::from([("join_floor".into(), number(0.99))])),
            Ok(Some(0.99))
        );
        for value in [
            text("NaN"),
            text("inf"),
            text("0.99x"),
            number(-0.01),
            number(1.01),
            JsonValue::Bool(true),
        ] {
            assert!(floor(&Fields::from([("join_floor".into(), value)])).is_err());
        }
    }
}
