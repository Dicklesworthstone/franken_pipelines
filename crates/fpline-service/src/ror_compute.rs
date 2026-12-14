//! Source-derived total-capital return intervals over an owner-declared cohort.
//!
//! Construction cards and concept-check receipts remain explicit owner
//! admissions. This adapter selects actual retained Form 2 facts; it neither
//! manufactures official line maps nor qualifies a production or oracle gate.
use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::{
    Existence, FilingDecisionScope, FilingQuery, FilingQueryError, FilingReadMode, FilingRespondent,
    FilingVintagePolicy, GuardedOutput, Label, Projected, RecordError, Restriction,
    ScopeId, SourceRestrictions, ViewContext, guard, project_filing_calculation,
};
use fpline_core::{Digest, hash::hash};
use fpline_envelope::{Envelope, EnvelopeSpec, ExitCode, JsonValue, json};
use fpline_ledger::{Anchor, ContextId, ContextRef};
use fpline_regscreen::ror_interval::{
    self, stability, BaseTiming, CellPosition, Construction, ConstructionUnavailable,
    RankRefusal, ReturnEligibility, ReturnError, ReturnMemberInputs,
    ReturnPopulationMapping, ReturnPopulationView, ReturnTerm, TaxAllowanceRegime,
};
use fpline_units::{Rational, Registry};

use crate::daemon::{ServiceNode, ServiceReply, json_u64};
use crate::filing_access::FilingReader;
use crate::filing_store::{FilingConsumerState, filing_consumer_state};
use crate::ror_store::{ReturnPopulationLoaded, ReturnPopulationRequest};
use crate::session::VerifiedSession;

const MAX_POPULATIONS: usize = 64;
const MAX_CELLS: usize = 4096;
const MAX_REPLY_BYTES: usize = 768 * 1024;
const SOURCE_SCHEMA: &str = "fpline.ror-source/1";

/// A trusted owner's explicit population and construction interpretation at
/// one retained operational cut. Monetary values and fact identities are
/// selected from the filing authority, never supplied by this handoff or RPC.
/// Reinstall with current disclosure policy after reopening the service.
#[derive(Clone, Debug)]
pub struct ReturnPopulationInput {
    pub mapping: ReturnPopulationMapping,
    pub sender_taint: Label,
}

/// Select one complete, durably admitted annual population. The service checks
/// the real CELL-FIL admission and its captured source material at each served
/// cut. A selector supplies neither a cohort subset nor monetary operands.
#[derive(Clone, Debug)]
pub struct ReturnPopulationSelector {
    pub scope: FilingDecisionScope,
    pub calendar_year: i32,
    pub mapping: ContextRef,
    pub sender_taint: Label,
}

pub(crate) fn validate_return_mappings(
    mappings: &[ReturnPopulationSelector], inputs: &[ReturnPopulationInput],
    readers: &BTreeMap<ScopeId, FilingReader>,
) -> Result<(), &'static str> {
    if mappings.len() + inputs.len() > MAX_POPULATIONS {
        return Err("return population configuration exceeds its bound");
    }
    for (index, mapping) in mappings.iter().enumerate() {
        if !(1900..=9998).contains(&mapping.calendar_year)
            || mapping.mapping.context != ContextId::CellFil || mapping.mapping.seq == 0
            || mapping.mapping.digest == Digest::from_bytes([0; 32])
            || !readers.values().any(|reader| reader.scope == mapping.scope)
        {
            return Err("return population selector requires a configured scope, annual year and retained CELL-FIL reference");
        }
        if mappings[..index].iter().any(|previous| previous.scope == mapping.scope
            && previous.calendar_year == mapping.calendar_year)
            || inputs.iter().any(|input| input.mapping.spec().scope == mapping.scope
                && input.mapping.spec().calendar_year == mapping.calendar_year)
        {
            return Err("ambiguous return population for one reader scope and year");
        }
    }
    Ok(())
}

pub(crate) fn validate_return_populations(
    inputs: &[ReturnPopulationInput], readers: &BTreeMap<ScopeId, FilingReader>,
) -> Result<(), &'static str> {
    if inputs.len() > MAX_POPULATIONS { return Err("return population configuration exceeds its bound"); }
    let mut routes = BTreeSet::new();
    for input in inputs {
        let spec = input.mapping.spec();
        if !readers.values().any(|reader| reader.scope == spec.scope)
            || spec.vintage_policy != FilingVintagePolicy::LatestAsKnownAt(spec.cut.at())
            || spec.members.iter().try_fold(0usize, |count, member|
                count.checked_add(member.cells.len())).is_none_or(|count| count > MAX_CELLS)
        { return Err("return population requires a configured reader, operational vintage and bounded cells"); }
        for member in &spec.members {
            // Distinct original deciders and observation policies never share
            // an ambiguous routing entry for populations with different medians.
            let route = (spec.scope.world.to_canonical_bytes(), spec.scope.context.clone(),
                spec.scope.principal.clone(), spec.scope.observation_policy, spec.calendar_year,
                spec.cut.anchor().as_str().to_owned(), member.respondent.clone());
            if !routes.insert(route) { return Err("ambiguous return population for one reader, company, year and cut"); }
        }
    }
    Ok(())
}

struct PreparedReturn {
    data: BTreeMap<String, JsonValue>,
    restrictions: SourceRestrictions,
}

impl ServiceNode {
    pub(crate) fn run_ror_interval_screen(
        &self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str,
    ) -> ServiceReply {
        let usage = |message| self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
            201, "InvalidReturnInputs", message, ExitCode::Usage, vec![]);
        match args.get("metric") {
            None | Some(JsonValue::Null) => {},
            Some(JsonValue::String(metric)) if metric == "return_on_rate_base" => {},
            _ => return self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                103, "MetricBasisMismatch", "This screen computes total-capital return_on_rate_base only.",
                ExitCode::DomainLaw, vec![]),
        }
        if args.keys().any(|key| !matches!(key.as_str(), "recipe" | "company_id" | "year"
            | "as_of" | "vintage" | "allow_older_cut" | "rank" | "metric" | "draft_note"
            | "record_screen" | "expect_anchor"))
        { return usage("Return screening accepts source selectors, not monetary operands, medians, cards or source permissions."); }
        let Some(cid) = args.get("company_id").and_then(JsonValue::as_str).filter(|cid| {
            let bytes = cid.as_bytes();
            bytes.len() == 7 && bytes[0] == b'C' && bytes[1..].iter().all(u8::is_ascii_digit)
        }) else { return usage("company_id must be a canonical six-digit FERC CID."); };
        let Some(year) = args.get("year").and_then(json_u64).filter(|year| (1900..=9998).contains(year))
            else { return usage("year must be an annual reporting year from 1900 through 9998."); };
        match args.get("vintage") {
            None | Some(JsonValue::Null) => return self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                221, "VintageUnspecified", "Return screening requires the explicit latest-at-cut vintage policy.",
                ExitCode::DomainLaw, vec![]),
            Some(JsonValue::String(value)) if value == "latest-at-cut" => {},
            _ => return usage("vintage must be latest-at-cut for an operational return screen."),
        }
        let flag = |name| match args.get(name) {
            None | Some(JsonValue::Null) => Some(false), Some(JsonValue::Bool(value)) => Some(*value), _ => None,
        };
        let (Some(rank), Some(allow_older)) = (flag("rank"), flag("allow_older_cut"))
            else { return usage("rank and allow_older_cut must be booleans."); };
        let cut = match self.filing_read_cut(session, verb, args, allow_older) {
            Ok(cut) => cut, Err(reply) => return *reply,
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else { return self.return_unavailable(session, verb); };
        let stability = matches!(args.get("recipe").and_then(JsonValue::as_str),
            Some("ror_stability" | "ror-stability"));
        let result = self.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
            self.prepare_return(session, verb, cid, year as i32, anchor, registry, reader, context, None, stability)
                .map(|prepared| self.return_reply(session, verb, prepared.data, rank))
        });
        pin_reply(match result {
            Ok(Ok(reply)) => reply, Ok(Err(reply)) | Err(reply) => *reply,
        }, &cut.anchor_id)
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_return(
        &self, session: &VerifiedSession, verb: &str, cid: &str, year: i32,
        anchor: &Anchor, registry: &Registry, reader: &FilingReader, context: &ViewContext<'_>,
        retained_mapping: Option<&ReturnPopulationSelector>, stability: bool,
    ) -> Result<PreparedReturn, Box<ServiceReply>> {
        let unavailable = || Box::new(self.return_unavailable(session, verb));
        let config = self.filing_reads.as_ref().ok_or_else(unavailable)?;
        let selector = retained_mapping.or_else(|| config.return_mappings().iter().find(|mapping|
            mapping.scope == reader.scope && mapping.calendar_year == year));
        let retained = if let Some(selector) = selector {
            if selector.scope != reader.scope || selector.calendar_year != year { return Err(unavailable()); }
            if !matches!(project_filing_calculation(&reader.scope.world, &[], &[],
                &selector.sender_taint, context, || Ok::<(), RecordError>(())), Ok(Projected::Visible(Ok(()))))
            { return Err(unavailable()); }
            let request = ReturnPopulationRequest { mapping: selector.mapping,
                anchor: anchor.anchor_id.clone(), decided_at: anchor.record_time.observed_at() };
            let mut loaded = match self.load_return_population_for_session(session, &reader.scope,
                &request, registry, context) {
                Ok(Projected::Visible(loaded)) => loaded, _ => return Err(unavailable()),
            };
            loaded.input.sender_taint = loaded.input.sender_taint.join(&selector.sender_taint)
                .map_err(|_| unavailable())?;
            Some(loaded)
        } else { None };
        let input = retained.as_ref().map(|loaded| &loaded.input).or_else(|| config.return_populations().iter().find(|input| {
            let spec = input.mapping.spec();
            spec.scope == reader.scope && spec.calendar_year == year
                && spec.cut.anchor().as_str() == anchor.anchor_id
                && spec.members.iter().any(|member| matches!(&member.respondent,
                    FilingRespondent::Cid(value) if value.as_str() == cid))
        })).ok_or_else(unavailable)?;
        let spec = input.mapping.spec();
        // The entire owner-declared population, including absent cells and
        // independent concept checks, is protected before any CAS or domain
        // diagnostic. A missing member cannot remove its source permissions.
        let mut restrictions = mapping_restrictions(input).ok_or_else(unavailable)?;
        if let Some(loaded) = &retained {
            restrictions = join(&restrictions, &loaded.restrictions).ok_or_else(unavailable)?;
        }
        if !matches!(project_filing_calculation(&spec.scope.world, &[], &[&restrictions],
            &Label::public(), context, || Ok::<(), RecordError>(())), Ok(Projected::Visible(Ok(()))))
        { return Err(unavailable()); }
        let at = anchor.record_time.observed_at();
        if spec.scope != reader.scope || spec.calendar_year != year
            || !spec.members.iter().any(|member| matches!(&member.respondent,
                FilingRespondent::Cid(value) if value.as_str() == cid))
            || spec.cut.sequence() != anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq)
            || spec.cut.at() != at || spec.vintage_policy != FilingVintagePolicy::LatestAsKnownAt(at)
            || at > context.viewer.at()
        { return Err(unavailable()); }
        let state = match filing_consumer_state(&self.ledger, &self.cas, &reader.scope, registry, context, anchor, at) {
            Ok(Projected::Visible(state)) => state, _ => return Err(unavailable()),
        };
        restrictions = join(&restrictions, &state.restrictions).ok_or_else(unavailable)?;
        let mut inputs = Vec::with_capacity(spec.members.len());
        let mut query_error = None;
        for member in &spec.members {
            let mut selections = BTreeMap::new();
            for binding in &member.cells {
                let query = FilingQuery { cell: binding.cell.clone(), parser: binding.extraction.clone(),
                    policy: Some(spec.vintage_policy.clone()), cut: spec.cut.clone(),
                    mode: FilingReadMode::Operational, require_fact: None };
                match state.history.project(&query, context) {
                    Ok(Projected::Visible(Ok(selected))) => {
                        if !state.facts.contains_key(selected.fact().id()) { return Err(unavailable()); }
                        selections.insert(binding.id.clone(), selected);
                    },
                    Ok(Projected::Visible(Err(FilingQueryError::NoFactInDomain))) => {},
                    // Complete-scope authorization already succeeded. A
                    // genuinely unadmitted cell is missing evidence, not a
                    // reason to drop its filer from the declared population.
                    // An existing cell can still be hidden by selection or
                    // unavailable at this cutoff; never reinterpret that as
                    // absence, even when its parser differs from this binding.
                    Ok(Projected::NotFound) if !state.facts.values().any(|record|
                        record.fact.key().cell == binding.cell) => {},
                    Ok(Projected::Visible(Err(error))) => { query_error.get_or_insert(error); },
                    _ => return Err(unavailable()),
                }
            }
            inputs.push(ReturnMemberInputs { respondent: member.respondent.clone(), selections });
        }
        if let Some(error) = query_error { return Err(Box::new(self.return_failure(session, verb, ReturnError::Filing(error)))); }
        let calculation = match ror_interval::screen(&input.mapping, &inputs, &input.sender_taint, context) {
            Ok(Projected::Visible(Ok(value))) => value,
            Ok(Projected::Visible(Err(error))) => return Err(Box::new(self.return_failure(session, verb, error))),
            _ => return Err(unavailable()),
        };
        let view = match calculation.project(context) {
            Ok(Projected::Visible(Ok(value))) => value,
            Ok(Projected::Visible(Err(error))) => return Err(Box::new(self.return_failure(session, verb, error))),
            _ => return Err(unavailable()),
        };
        let mut data = return_data(&view, &inputs, &state, cid, context).ok_or_else(unavailable)?;
        data.insert("input_anchor_digest".into(), JsonValue::string(anchor.digest().to_hex()));
        if let Some(loaded) = &retained {
            retain_population_provenance(&mut data, loaded).ok_or_else(unavailable)?;
        }
        if stability {
            // Only derive population diagnostics after all declaration, source,
            // filing and disclosure checks for the ordinary return screen.
            add_stability(&mut data, &view, cid).ok_or_else(unavailable)?;
        }
        if json::encode_object(&data).map_or(true, |bytes| bytes.len() > MAX_REPLY_BYTES) {
            return Err(Box::new(self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                201, "ReturnViewTooLarge", "The complete population evidence exceeds the bounded response size.",
                ExitCode::DomainLaw, vec![])));
        }
        Ok(PreparedReturn { data, restrictions })
    }

    fn return_reply(&self, session: &VerifiedSession, verb: &str,
        data: BTreeMap<String, JsonValue>, require_rank: bool,
    ) -> ServiceReply {
        let eligibility = data.get("eligibility").and_then(JsonValue::as_str);
        let refusal = if require_rank && data.contains_key("stability") {
            Some((271, "RankRefused", "T-4 permits deciles only. Omit the rank request to read the annual diagnostic."))
        } else if require_rank && matches!(data.get("rank"), Some(JsonValue::Null)) {
            Some((271, "RankRefused", "The documented population does not support a rank for this interval."))
        } else if eligibility == Some("refused_incomplete") {
            Some((270, "FilingIncomplete", "Required qualified filing inputs do not support three return constructions."))
        } else { None };
        if let Some((code, title, message)) = refusal {
            let mut reply = self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                code, title, message, ExitCode::DomainLaw, vec![]);
            let mut merged = reply.envelope.data().clone(); merged.extend(data);
            reply.envelope = rebuild(&reply.envelope, reply.envelope.anchor(), merged);
            reply
        } else {
            self.reply_ok(verb, data.get("input_anchor").and_then(JsonValue::as_str).map(str::to_owned), data,
                "Total-capital return screen computed from the declared population and retained filing evidence; screen-only.".into())
        }
    }

    fn return_failure(&self, session: &VerifiedSession, verb: &str, error: ReturnError) -> ServiceReply {
        let code = error.refusal_code().unwrap_or(201);
        self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, code, "ReturnComputationUnavailable",
            &error.to_string(), ExitCode::DomainLaw, vec![])
    }
    pub(crate) fn return_unavailable(&self, session: &VerifiedSession, verb: &str) -> ServiceReply {
        self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 270, "FilingIncomplete",
            "The requested owner-admitted return population is unavailable at this cut under current disclosure policy.",
            ExitCode::DomainLaw, vec![])
    }

    /// Recompute at the frozen operational cut with current rights before a
    /// stored source-derived body is opened or replayed. Whole-body permission
    /// is independent of permission to view its individual typed numbers.
    pub(crate) fn reproject_return_archive(
        &self, session: &VerifiedSession, data: &BTreeMap<String, JsonValue>, archive: &[u8],
    ) -> Option<BTreeMap<String, JsonValue>> {
        if data.get("source_evidence_schema")?.as_str()? != SOURCE_SCHEMA { return None; }
        let cid = data.get("company_id")?.as_str()?;
        let year = i32::try_from(json_u64(data.get("year")?)?).ok()?;
        let anchor = self.anchor_at(data.get("input_anchor")?.as_str()?)?;
        self.with_filing_read_context(session, "ratebase.screen", |registry, reader, context, _, _| {
            let retained = archived_population_selector(data, reader)?;
            let prepared = self.prepare_return(session, "ratebase.screen", cid, year, anchor, registry, reader, context,
                retained.as_ref(), false).ok()?;
            if prepared.data.get("calculation_digest") != data.get("calculation_digest")
                || prepared.data.get("mapping_digest") != data.get("mapping_digest")
                || prepared.data.get("mapping_admission") != data.get("mapping_admission")
                || prepared.data.get("population_declaration_digest") != data.get("population_declaration_digest")
                || prepared.data.get("population_archive_digest") != data.get("population_archive_digest")
                || prepared.data.get("population_admission_input_digest") != data.get("population_admission_input_digest")
                || prepared.data.get("population_declaration_cut") != data.get("population_declaration_cut")
                || prepared.data.get("population_sender_taint") != data.get("population_sender_taint")
                || prepared.data.get("population_declaration_cards") != data.get("population_declaration_cards")
            { return None; }
            let digest = hash(archive);
            let mut usage = context.usage.clone();
            usage.form = fpline_claim::DisclosureForm::Artifact;
            for source in prepared.restrictions.rights.sources() {
                usage.sources.entry(*source).or_default().byte_objects.insert(digest);
            }
            let archive_context = ViewContext { viewer: context.viewer, policy: context.policy, usage: &usage };
            if !matches!(guard(Some(GuardedOutput { world: &reader.scope.world,
                label: &prepared.restrictions.label, rights: &prepared.restrictions.rights,
                existence: &Existence::ContentOnly, digest }), &archive_context, || ()), Ok(Projected::Visible(())))
            { return None; }
            Some(prepared.data)
        }).ok()?
    }
}

/// A stored screen selects its original committed population. This parser is
/// used only on authenticated ledger metadata, never on RPC arguments. The
/// complete original sender taint is reapplied before opening captured bytes.
fn archived_population_selector(
    data: &BTreeMap<String, JsonValue>, reader: &FilingReader,
) -> Option<Option<ReturnPopulationSelector>> {
    let Some(value) = data.get("mapping_admission") else {
        return (!data.keys().any(|key| matches!(key.as_str(), "population_declaration_digest"
            | "population_archive_digest" | "population_admission_input_digest"
            | "population_declaration_cut" | "population_sender_taint" | "population_declaration_cards")))
            .then_some(None);
    };
    let JsonValue::Object(fields) = value else { return None; };
    if fields.len() != 3 { return None; }
    let mapping = ContextRef {
        context: ContextId::parse(value.get("context")?.as_str()?)?,
        seq: json_u64(value.get("seq")?)?,
        digest: Digest::parse_hex(value.get("digest")?.as_str()?).ok()?,
    };
    if mapping.context != ContextId::CellFil || mapping.seq == 0
        || mapping.digest == Digest::from_bytes([0; 32]) { return None; }
    let JsonValue::Array(labels) = data.get("population_sender_taint")? else { return None; };
    if labels.len() > 1024 { return None; }
    let mut restrictions = BTreeSet::new();
    for value in labels {
        let JsonValue::Object(fields) = value else { return None; };
        if fields.len() != 2 { return None; }
        let scope = match value.get("scope")? {
            JsonValue::Null => None, value => Some(ScopeId::parse(value.as_str()?).ok()?),
        };
        let restriction = match (value.get("kind")?.as_str()?, scope) {
            ("internal", None) => Restriction::Internal,
            ("non_public_tf", None) => Restriction::NonPublicTf,
            ("ssi", None) => Restriction::Ssi,
            ("shipper", Some(scope)) => Restriction::ShipperConfidential(scope),
            ("operator", Some(scope)) => Restriction::OperatorConfidential(scope),
            ("ceii", Some(scope)) => Restriction::Ceii(scope),
            ("restricted", Some(scope)) => Restriction::Restricted(scope),
            _ => return None,
        };
        if !restrictions.insert(restriction) { return None; }
    }
    Some(Some(ReturnPopulationSelector {
        scope: reader.scope.clone(), calendar_year: i32::try_from(json_u64(data.get("year")?)?).ok()?,
        mapping, sender_taint: Label::new(restrictions).ok()?,
    }))
}

fn retain_population_provenance(
    data: &mut BTreeMap<String, JsonValue>, loaded: &ReturnPopulationLoaded,
) -> Option<()> {
    let refs: BTreeSet<_> = return_evidence_refs(data)?.into_iter()
        .chain(loaded.evidence_refs.iter().copied()).chain([loaded.receipt.committed]).collect();
    if refs.len() > 32_768 { return None; }
    let JsonValue::Array(digests) = data.get("evidence_digests")? else { return None; };
    let mut digests = digests.iter().map(|value| Digest::parse_hex(value.as_str()?).ok())
        .collect::<Option<BTreeSet<_>>>()?;
    digests.extend([loaded.receipt.input_digest, loaded.receipt.population_digest, loaded.archive_digest]);
    digests.extend(loaded.declaration_card_digests.values().copied());
    data.extend([
        ("mapping_admission".into(), reference(loaded.receipt.committed)),
        ("population_declaration_digest".into(), JsonValue::string(loaded.receipt.population_digest.to_hex())),
        ("population_archive_digest".into(), JsonValue::string(loaded.archive_digest.to_hex())),
        ("population_admission_input_digest".into(), JsonValue::string(loaded.receipt.input_digest.to_hex())),
        ("population_declaration_cut".into(), object([
            ("anchor", JsonValue::string(loaded.declaration_cut.anchor().as_str())),
            ("cell_fil_seq", JsonValue::unsigned(loaded.declaration_cut.sequence())),
            ("decision_unix_seconds", integer(loaded.declaration_cut.at().unix_seconds())),
        ])),
        ("population_declaration_cards".into(), JsonValue::Object(loaded.declaration_card_digests.iter()
            .map(|(kind, digest)| (construction(*kind).into(), JsonValue::string(digest.to_hex()))).collect())),
        ("population_sender_taint".into(), JsonValue::Array(loaded.input.sender_taint.restrictions().iter().map(|value| {
            let (kind, scope) = match value {
                Restriction::Internal => ("internal", None), Restriction::NonPublicTf => ("non_public_tf", None),
                Restriction::Ssi => ("ssi", None), Restriction::ShipperConfidential(scope) => ("shipper", Some(scope)),
                Restriction::OperatorConfidential(scope) => ("operator", Some(scope)), Restriction::Ceii(scope) => ("ceii", Some(scope)),
                Restriction::Restricted(scope) => ("restricted", Some(scope)),
            };
            object([("kind", JsonValue::string(kind)), ("scope", scope.map_or(JsonValue::Null, |scope| JsonValue::string(scope.as_str())))])
        }).collect())),
        ("evidence_refs".into(), JsonValue::Array(refs.into_iter().map(reference).collect())),
        ("evidence_digests".into(), JsonValue::Array(digests.into_iter().map(|digest| JsonValue::string(digest.to_hex())).collect())),
    ]);
    Some(())
}

/// Exact retained causal references carried by the verified population view.
pub(crate) fn return_evidence_refs(data: &BTreeMap<String, JsonValue>) -> Option<Vec<ContextRef>> {
    let JsonValue::Array(rows) = data.get("evidence_refs")? else { return None; };
    if rows.len() > 32_768 { return None; }
    rows.iter().map(|row| Some(ContextRef {
        context: ContextId::parse(row.get("context")?.as_str()?)?,
        seq: json_u64(row.get("seq")?)?,
        digest: Digest::parse_hex(row.get("digest")?.as_str()?).ok()?,
    })).collect()
}

fn mapping_restrictions(input: &ReturnPopulationInput) -> Option<SourceRestrictions> {
    let spec = input.mapping.spec();
    let declared: BTreeSet<_> = spec.admission.restrictions.rights.sources().iter()
        .map(|source| *source.source.as_bytes()).collect();
    if spec.members.iter().flat_map(|member| &member.cells).any(|binding|
        binding.source_sha256s.iter().any(|source| !declared.contains(source.as_bytes()))
            || binding.concept_receipt.as_ref().is_some_and(|receipt|
                !declared.contains(receipt.independent_check_sha256.as_bytes())))
    { return None; }
    let mut result = spec.admission.restrictions.clone();
    result.label = result.label.join(&input.sender_taint).ok()?.join(&Label::new([Restriction::Internal]).ok()?).ok()?;
    for card in &spec.cards {
        if !card.admission.restrictions.rights.sources().iter().any(|source|
            source.source.as_bytes() == card.source_sha256.as_bytes()) { return None; }
        result = join(&result, &card.admission.restrictions)?;
    }
    Some(result)
}
fn join(a: &SourceRestrictions, b: &SourceRestrictions) -> Option<SourceRestrictions> {
    Some(SourceRestrictions { label: a.label.join(&b.label).ok()?, rights: a.rights.join(&b.rights).ok()? })
}
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.to_owned(), value)).collect())
}
fn ratio(value: Rational) -> JsonValue { JsonValue::string(format!("{}/{}", value.numerator(), value.denominator())) }

fn membership_change(change: stability::MembershipChange) -> Option<JsonValue> {
    let changed = change.union.checked_sub(change.intersection)?;
    let fraction = Rational::new(changed as i128, change.union as u128).ok()?;
    Some(object([
        ("intersection_n", JsonValue::unsigned(change.intersection as u64)),
        ("union_n", JsonValue::unsigned(change.union as u64)),
        ("changed_n", JsonValue::unsigned(changed as u64)),
        ("churn_exact", ratio(fraction)),
        ("above_half", JsonValue::Bool(change.exceeds_half())),
    ]))
}

/// A read-only T-4 view. The calculation digest identifies the original interval
/// input. The separate stability digest binds the rule and filing snapshot.
fn add_stability(data: &mut BTreeMap<String, JsonValue>, view: &ReturnPopulationView, cid: &str)
    -> Option<()> {
    use stability::StabilityGap;
    let mut diagnostic = BTreeMap::<String, JsonValue>::from([
        ("stage".into(), JsonValue::string("GATE-RB-07/M1/t4")),
        ("rules_version".into(), JsonValue::string(stability::RULES_VERSION)),
        ("procedure_review".into(), JsonValue::string("OPEN-GYM-STAT-2")),
        ("qualified".into(), JsonValue::Bool(false)),
        ("reporting".into(), JsonValue::string("deciles_only")),
        ("scope".into(), JsonValue::string("annual_owner_declared_c1_above_floor")),
        ("year".into(), data.get("year")?.clone()),
        ("input_anchor_digest".into(), data.get("input_anchor_digest")?.clone()),
        ("mapping_digest".into(), data.get("mapping_digest")?.clone()),
        ("interval_digest".into(), data.get("calculation_digest")?.clone()),
        ("company_id".into(), JsonValue::string(cid)),
        ("denominator".into(), JsonValue::string("union_of_top_deciles")),
        ("cutoff".into(), JsonValue::string("inclusive_linear_p90_with_all_ties")),
        ("threshold_exact".into(), JsonValue::string("1/2")),
    ]);
    let mut cause = "T-4:unqualified";
    match view.stability() {
        Ok(report) => {
            let [c1, c2, c3] = report.top_counts.map(|n| JsonValue::unsigned(n as u64));
            let [ab, ac, bc] = report.pairs;
            let span = report.deciles.get(&ScopeId::parse(cid).ok()?).map_or(JsonValue::Null, |d| object([
                ("best", JsonValue::unsigned(u64::from(d.best))),
                ("worst", JsonValue::unsigned(u64::from(d.worst))),
            ]));
            if report.all.exceeds_half() { cause = "T-4:deciles_only"; }
            diagnostic.extend([
                ("status".into(), JsonValue::string("measured_unqualified")),
                ("common_population".into(), JsonValue::unsigned(report.population as u64)),
                ("top_decile_counts".into(), object([("C1", c1), ("C2", c2), ("C3", c3)])),
                ("three_way".into(), membership_change(report.all)?),
                ("pairwise".into(), object([("C1_C2", membership_change(ab)?),
                    ("C1_C3", membership_change(ac)?), ("C2_C3", membership_change(bc)?)])),
                ("decile_interval".into(), span),
            ]);
        }
        Err(reason) => {
            diagnostic.insert("status".into(), JsonValue::string("NOT-RUN"));
            diagnostic.insert("reason".into(), JsonValue::string(match reason {
                StabilityGap::NoEligibleMembers => "no_eligible_members",
                StabilityGap::IncompleteConstructions => "incomplete_c1_c2_c3",
                StabilityGap::DifferentNumerator => "different_operating_income",
                StabilityGap::CohortMismatch => "cohort_mismatch",
            }));
        }
    }
    data.remove("rank");
    data.insert("rank_refusal".into(), object([("code", JsonValue::unsigned(271)),
        ("detail", object([("reason", JsonValue::string(cause))]))]));
    data.insert("recipe".into(), JsonValue::string("ror_stability"));
    let digest = hash(&json::encode_object(&diagnostic).ok()?);
    data.insert("stability_digest".into(), JsonValue::string(digest.to_hex()));
    data.insert("stability".into(), JsonValue::Object(diagnostic));
    Some(())
}
fn integer(value: i64) -> JsonValue { JsonValue::Number(value.to_string()) }
fn construction(value: Construction) -> &'static str { match value {
    Construction::C1 => "C1", Construction::C2 => "C2", Construction::C3 => "C3", Construction::C4 => "C4", Construction::C5 => "C5",
} }
fn term(value: &ReturnTerm) -> JsonValue { JsonValue::string(match value {
    ReturnTerm::OperatingIncome => "operating_income", ReturnTerm::IncomeTaxAllowance => "income_tax_allowance",
    ReturnTerm::NetUtilityPlant => "net_utility_plant", ReturnTerm::AdIt => "adit", ReturnTerm::WorkingCapital => "working_capital",
    ReturnTerm::RegulatoryAssets => "regulatory_assets", ReturnTerm::RegulatoryLiabilities => "regulatory_liabilities",
    ReturnTerm::Cwip => "cwip", ReturnTerm::WorksheetAdjustment(id) => return object([
        ("kind", JsonValue::string("worksheet_adjustment")), ("id", JsonValue::string(id.as_str())),
    ]),
}) }
fn position(value: CellPosition) -> &'static str { match value { CellPosition::Annual => "annual", CellPosition::Opening => "opening", CellPosition::Closing => "closing" } }
fn reference(value: ContextRef) -> JsonValue { object([
    ("context", JsonValue::string(value.context.as_str())), ("seq", JsonValue::unsigned(value.seq)),
    ("digest", JsonValue::string(value.digest.to_hex())),
]) }
fn unavailable_data(value: &ConstructionUnavailable) -> JsonValue {
    let (reason, cell) = match value {
        ConstructionUnavailable::MissingTerm { term: name, position: at } => return object([
            ("reason", JsonValue::string("missing_term")), ("term", term(name)),
            ("position", JsonValue::string(position(*at))), ("refusal_code", JsonValue::unsigned(270)),
        ]),
        ConstructionUnavailable::MissingCell(id) => ("missing_cell", Some(id)),
        ConstructionUnavailable::ReportedNil(id) => ("reported_nil", Some(id)),
        ConstructionUnavailable::Withdrawn(id) => ("withdrawn", Some(id)),
        ConstructionUnavailable::UnknownAccuracy(id) => ("unknown_accuracy", Some(id)),
        ConstructionUnavailable::ConceptNotQualified(id) => ("concept_not_qualified", Some(id)),
        ConstructionUnavailable::ConceptBindingMismatch(id) => ("concept_binding_mismatch", Some(id)),
        ConstructionUnavailable::SourceBindingMismatch(id) => ("source_binding_mismatch", Some(id)),
        ConstructionUnavailable::UndeclaredUnit(id) => ("undeclared_unit", Some(id)),
        ConstructionUnavailable::CurrencyMismatch(id) => ("currency_mismatch", Some(id)),
        ConstructionUnavailable::IssuerVintageMismatch => ("issuer_vintage_mismatch", None),
        ConstructionUnavailable::NonpositiveRateBase { usd_minor } => return object([
            ("reason", JsonValue::string("nonpositive_rate_base")), ("rate_base_usd_minor_exact", ratio(*usd_minor)),
            ("refusal_code", JsonValue::Null),
        ]),
    };
    object([("reason", JsonValue::string(reason)), ("cell", cell.map_or(JsonValue::Null, |id| JsonValue::string(id.as_str()))),
        ("refusal_code", value.refusal_code().map_or(JsonValue::Null, |code| JsonValue::unsigned(u64::from(code))))])
}

pub(crate) const RETURN_PACKET_SCHEMA: &str = "fpline.packet.ror/1";

/// The packet keeps the independently usable total-capital calculation while
/// withholding comparisons which this source screen does not qualify. A
/// computed interval is not a finding about the carrier's rates. In particular,
/// an owner-admitted population is not a T-4 or staff-rebuild gate witness.
///
/// Only immutable fields from a reprojected source screen enter this payload.
/// Preparation and retained-packet reads use the same projection, so an archive
/// cannot introduce a point rank, a staff return or a changed calculation.
pub(crate) fn return_packet_fields(screen: &BTreeMap<String, JsonValue>)
    -> Option<BTreeMap<String, JsonValue>> {
    if screen.get("recipe")?.as_str()? != "ror_interval"
        || screen.get("source_evidence_schema")?.as_str()? != SOURCE_SCHEMA
        || screen.get("metric")?.as_str()? != "return_on_rate_base"
    { return None; }
    let JsonValue::Array(constructions) = screen.get("constructions")? else { return None; };
    let mut missing = Vec::new();
    for card in constructions {
        match card.get("state")?.as_str()? {
            "computed" => {},
            "unavailable" => missing.push(object([
                ("construction", card.get("id")?.clone()),
                ("cause", card.get("unavailable")?.clone()),
            ])),
            _ => return None,
        }
    }
    let eligibility = screen.get("eligibility")?.as_str()?;
    let (state, cause) = match eligibility {
        "refused_incomplete" => ("refused", object([
            ("reason", JsonValue::string("filing_incomplete")),
            ("refusal_code", JsonValue::unsigned(270)),
            ("missing_constructions", JsonValue::Array(missing)),
        ])),
        "excluded_c1_at_or_below_floor" | "undecidable_constructions_below_three" =>
            ("undecidable", object([("reason", JsonValue::string(eligibility))])),
        "eligible" => ("undecidable", object([
            ("reason", JsonValue::string("rank_and_staff_comparability_unqualified")),
            ("source_rank_refusal", screen.get("rank_refusal")?.clone()),
        ])),
        _ => return None,
    };
    let rank_refusal = match screen.get("rank_refusal")? {
        JsonValue::Null => object([
            ("code", JsonValue::unsigned(271)),
            ("detail", object([("reason", JsonValue::string("T-4:unqualified"))])),
        ]),
        value => value.clone(),
    };
    let deciles = match screen.get("rank")? {
        JsonValue::Null => JsonValue::Null,
        JsonValue::Object(ranks) => {
            let mut rows = BTreeMap::new();
            for (construction, rank) in ranks {
                // Preserve the source's tie range and denominator, never its
                // unqualified ordinal position or an invented point decile.
                rows.insert(construction.clone(), object([
                    ("best_decile", rank.get("best_decile")?.clone()),
                    ("worst_decile", rank.get("worst_decile")?.clone()),
                    ("population", rank.get("population")?.clone()),
                ]));
            }
            JsonValue::Object(rows)
        },
        _ => return None,
    };
    let mut fields = BTreeMap::from([
        ("result_schema".into(), JsonValue::string(RETURN_PACKET_SCHEMA)),
        ("recipe".into(), JsonValue::string("ror_interval")),
        ("state".into(), JsonValue::string(state)),
        ("cause".into(), cause),
        ("screen_only".into(), JsonValue::Bool(true)),
        ("assured".into(), JsonValue::Bool(false)),
        ("reporting".into(), JsonValue::string("deciles_only")),
        ("rank".into(), JsonValue::Null),
        ("rank_refusal".into(), rank_refusal),
        ("deciles_by_construction".into(), deciles),
        ("rank_qualification".into(), object([
            ("stage", JsonValue::string("GATE-RB-07/M1/t4")),
            ("status", JsonValue::string("not-evaluated")),
            ("qualified", JsonValue::Bool(false)),
            ("procedure_review", JsonValue::string("OPEN-GYM-STAT-2")),
        ])),
        ("staff_comparability".into(), object([
            ("metric", JsonValue::string("earned_equity_return")),
            ("state", JsonValue::string("undecidable")),
            ("gate", JsonValue::string("KA-RB-GAS")),
            ("stage", JsonValue::string("rebuild")),
            ("status", JsonValue::string("not-evaluated")),
            ("qualified", JsonValue::Bool(false)),
        ])),
    ]);
    for name in ["metric", "label", "engine", "population_id", "recipe_digest",
        "mapping_digest", "calculation_digest", "decision_unix_seconds", "vintage",
        "period", "eligibility", "c1_floor_usd_minor", "constructions", "interval",
        "median_by_construction", "population_n", "declared_population",
        "excluded_population", "unavailable_population", "evidence_refs", "evidence_digests",
        "mapping_authority", "concept_gate", "staff_comparability_gate"] {
        fields.insert(name.into(), screen.get(name)?.clone());
    }
    for name in ["min_return_exact", "max_return_exact", "c1_return_exact", "c2_return_exact",
        "c3_return_exact", "c4_return_exact", "c5_return_exact", "mapping_admission",
        "population_declaration_digest", "population_archive_digest", "population_admission_input_digest",
        "population_declaration_cut", "population_declaration_cards", "population_sender_taint"] {
        if let Some(value) = screen.get(name) { fields.insert(name.into(), value.clone()); }
    }
    Some(fields)
}

fn return_data(view: &ReturnPopulationView, inputs: &[ReturnMemberInputs], state: &FilingConsumerState,
    cid: &str, context: &ViewContext<'_>,
) -> Option<BTreeMap<String, JsonValue>> {
    let spec = view.mapping.spec();
    let row = view.rows.iter().find(|row| matches!(&row.respondent, FilingRespondent::Cid(id) if id.as_str() == cid))?;
    let mut evidence = BTreeSet::from([spec.recipe_digest, spec.admission.witness, view.mapping.fingerprint(), view.fingerprint]);
    let mut constructions = Vec::new();
    for card in &spec.cards {
        let result = row.constructions.get(&card.construction)?;
        evidence.insert(card.admission.witness);
        let mut data = BTreeMap::from([
            ("id".into(), JsonValue::string(construction(card.construction))),
            ("card_digest".into(), JsonValue::string(card.fingerprint().ok()?.to_hex())),
            ("method".into(), JsonValue::string(card.method.as_str())),
            ("base_timing".into(), JsonValue::string(match card.base_timing { BaseTiming::Ending => "ending", BaseTiming::MeanOpeningClosing => "mean_opening_closing" })),
            ("tax_regime".into(), JsonValue::string(match card.tax_regime { TaxAllowanceRegime::Corporate => "corporate", TaxAllowanceRegime::PassThroughNoAllowance => "pass_through_no_allowance", TaxAllowanceRegime::PassThroughWithAddendum => "pass_through_with_addendum" })),
            ("noi_definition".into(), JsonValue::string(card.noi_definition.as_str())),
            ("capital_structure_basis".into(), JsonValue::string(card.capital_structure_basis.as_str())),
            ("debt_cost_basis".into(), JsonValue::string(card.debt_cost_basis.as_str())),
            ("worksheet_501g".into(), card.worksheet_501g.as_ref().map_or(JsonValue::Null, |id| JsonValue::string(id.as_str()))),
            ("source_sha256".into(), JsonValue::string(card.source_sha256.to_hex())),
            ("rate_base_terms".into(), JsonValue::Array(card.rate_base.iter().map(|(name, weight)|
                object([("term", term(name)), ("coefficient_exact", ratio(*weight))])).collect())),
            ("operating_income_terms".into(), JsonValue::Array(card.operating_income.iter().map(|(name, weight)|
                object([("term", term(name)), ("coefficient_exact", ratio(*weight))])).collect())),
            ("effective".into(), object([("start_unix_seconds", integer(card.effective.start().unix_seconds())),
                ("end_unix_seconds", integer(card.effective.end().unix_seconds())), ("end_exclusive", JsonValue::Bool(true))])),
            ("admission_witness".into(), JsonValue::string(card.admission.witness.to_hex())),
        ]);
        match result {
            Ok(value) => {
                evidence.extend(value.source_selections.iter().copied());
                data.extend([
                    ("state".into(), JsonValue::string("computed")),
                    ("rate_base_usd_minor_exact".into(), ratio(value.rate_base_usd_minor)),
                    ("operating_income_usd_minor_exact".into(), ratio(value.operating_income_usd_minor)),
                    ("return_exact".into(), ratio(value.return_fraction)),
                    ("filing_facts".into(), JsonValue::Array(value.filing_facts.iter().map(|id| JsonValue::string(id.as_str())).collect())),
                ]);
            },
            Err(reason) => { data.insert("state".into(), JsonValue::string("unavailable")); data.insert("unavailable".into(), unavailable_data(reason)); },
        }
        constructions.push(JsonValue::Object(data));
    }
    let mut filing_inputs = Vec::new();
    for (member, selected) in spec.members.iter().zip(inputs) {
        for binding in &member.cells {
            if let Some(receipt) = &binding.concept_receipt { evidence.insert(receipt.concept_contract); evidence.insert(receipt.binding_digest); }
            let Some(selection) = selected.selections.get(&binding.id) else { continue; };
            let retained = state.facts.get(selection.fact().id())?;
            if &retained.fact != selection.fact() { return None; }
            evidence.insert(selection.selection_digest()); evidence.insert(selection.admission_witness());
            evidence.extend(selection.revision_witnesses().iter().copied());
            evidence.extend(selection.order_witness());
            filing_inputs.push(object([
                ("respondent", JsonValue::string(match &member.respondent { FilingRespondent::Cid(id) => id.as_str(), _ => return None })),
                ("binding_id", JsonValue::string(binding.id.as_str())), ("term", term(&binding.term)),
                ("position", JsonValue::string(position(binding.position))),
                ("part_201_account", JsonValue::string(binding.part_201_account.as_str())),
                ("binding_digest", JsonValue::string(binding.binding_digest().to_hex())),
                ("concept_receipt", binding.concept_receipt.as_ref().map_or(JsonValue::Null, |receipt| object([
                    ("concept_contract", JsonValue::string(receipt.concept_contract.to_hex())),
                    ("binding_digest", JsonValue::string(receipt.binding_digest.to_hex())),
                    ("independent_check_sha256", JsonValue::string(receipt.independent_check_sha256.to_hex())),
                ]))),
                ("fact_id", JsonValue::string(retained.fact.id().as_str())),
                ("filing_act", JsonValue::string(retained.fact.filing_act().to_string())),
                ("filing_id", JsonValue::string(retained.fact.filing_id().as_str())),
                ("source_sha256", JsonValue::string(retained.fact.source_sha256().to_hex())),
                ("material_sources", JsonValue::Array(selection.material_source_sha256s().iter().map(|source| JsonValue::string(source.to_hex())).collect())),
                ("selection_digest", JsonValue::string(selection.selection_digest().to_hex())),
                ("admission_witness", JsonValue::string(selection.admission_witness().to_hex())),
                ("committed", reference(retained.committed)),
                ("value", crate::filing_wire::filing_value(retained.fact.value())),
                ("provenance", retained.provenance.clone()),
            ]));
        }
    }
    let (rank, rank_refusal) = match &row.rank {
        Ok(ranks) => (JsonValue::Object(ranks.iter().map(|(kind, rank)| (construction(*kind).into(), object([
            ("best_position", JsonValue::unsigned(rank.best_position as u64)), ("worst_position", JsonValue::unsigned(rank.worst_position as u64)),
            ("population", JsonValue::unsigned(rank.population as u64)), ("best_decile", JsonValue::unsigned(u64::from(rank.best_decile))),
            ("worst_decile", JsonValue::unsigned(u64::from(rank.worst_decile))),
        ]))).collect()), JsonValue::Null),
        Err(reason) => {
            let detail = match reason {
                RankRefusal::IntervalUnavailable => object([("reason", JsonValue::string("interval_unavailable"))]),
                RankRefusal::IncompletePopulation => object([("reason", JsonValue::string("incomplete_population"))]),
                RankRefusal::SpansMedian { construction: kind, median } => object([
                    ("reason", JsonValue::string("spans_median")), ("construction", JsonValue::string(construction(*kind))), ("median_exact", ratio(*median)),
                ]),
            };
            (JsonValue::Null, object([("code", JsonValue::unsigned(271)), ("detail", detail)]))
        },
    };
    let eligibility = match row.eligibility {
        ReturnEligibility::Eligible => "eligible", ReturnEligibility::ExcludedC1AtOrBelowFloor => "excluded_c1_at_or_below_floor",
        ReturnEligibility::RefusedIncomplete => "refused_incomplete", ReturnEligibility::UndecidableConstructionsBelowThree => "undecidable_constructions_below_three",
    };
    let mut data = BTreeMap::from([
        ("recipe".into(), JsonValue::string("ror_interval")), ("source_evidence_schema".into(), JsonValue::string(SOURCE_SCHEMA)),
        ("engine".into(), JsonValue::string("fpline-regscreen::ror_interval")), ("metric".into(), JsonValue::string("return_on_rate_base")),
        ("label".into(), JsonValue::string(view.label())), ("status".into(), JsonValue::string(view.status())),
        ("assured".into(), JsonValue::Bool(false)), ("concept_gate".into(), JsonValue::string("not-evaluated")),
        ("mapping_authority".into(), JsonValue::string("owner-admitted")),
        ("staff_comparability_gate".into(), JsonValue::string("not-evaluated")),
        ("company_id".into(), JsonValue::string(cid)), ("year".into(), integer(i64::from(spec.calendar_year))),
        ("population_id".into(), JsonValue::string(spec.id.as_str())), ("recipe_digest".into(), JsonValue::string(spec.recipe_digest.to_hex())),
        ("mapping_digest".into(), JsonValue::string(view.mapping.fingerprint().to_hex())), ("calculation_digest".into(), JsonValue::string(view.fingerprint.to_hex())),
        ("input_anchor".into(), JsonValue::string(spec.cut.anchor().as_str())), ("cell_fil_seq".into(), JsonValue::unsigned(spec.cut.sequence())),
        ("decision_unix_seconds".into(), integer(spec.cut.at().unix_seconds())), ("vintage".into(), JsonValue::string("latest-at-cut")),
        ("period".into(), object([("start_unix_seconds", integer(view.mapping.period().start().unix_seconds())),
            ("end_unix_seconds", integer(view.mapping.period().end().unix_seconds())), ("end_exclusive", JsonValue::Bool(true))])),
        ("eligibility".into(), JsonValue::string(eligibility)), ("c1_floor_usd_minor".into(), JsonValue::string(ror_interval::MIN_C1_RATE_BASE_USD_MINOR.to_string())),
        ("constructions".into(), JsonValue::Array(constructions)),
        ("interval".into(), row.interval.map_or(JsonValue::Null, |interval| object([("lower_exact", ratio(interval.lower)), ("upper_exact", ratio(interval.upper))]))),
        ("median_by_construction".into(), JsonValue::Object(view.medians.iter().map(|(kind, median)| (construction(*kind).into(), object([
            ("value_exact", ratio(median.value)), ("population", JsonValue::unsigned(median.population as u64)),
        ]))).collect())),
        ("population_n".into(), JsonValue::unsigned(view.eligible_population as u64)),
        ("declared_population".into(), JsonValue::unsigned(view.declared_population as u64)),
        ("excluded_population".into(), JsonValue::unsigned(view.excluded_population as u64)),
        ("unavailable_population".into(), JsonValue::unsigned(view.unavailable_population as u64)),
        ("rank".into(), rank), ("rank_refusal".into(), rank_refusal),
        ("filing_inputs".into(), JsonValue::Array(filing_inputs)),
        ("evidence_refs".into(), JsonValue::Array(state.refs.iter().copied().map(reference).collect())),
        ("evidence_digests".into(), JsonValue::Array(evidence.into_iter().map(|digest| JsonValue::string(digest.to_hex())).collect())),
        ("disclosure_policy_epoch".into(), JsonValue::unsigned(context.policy.epoch())),
        ("disclosure_policy_digest".into(), JsonValue::string(context.policy.digest().to_hex())),
    ]);
    // Retain the established exact fields when an actual eligible interval
    // exists, for readers of the old wire shape. Never synthesize a point range.
    if let Some(interval) = row.interval {
        data.insert("min_return_exact".into(), ratio(interval.lower)); data.insert("max_return_exact".into(), ratio(interval.upper));
        for (kind, result) in &row.constructions {
            if let Ok(value) = result { data.insert(format!("{}_return_exact", construction(*kind).to_ascii_lowercase()), ratio(value.return_fraction)); }
        }
    }
    Some(data)
}
fn rebuild(envelope: &Envelope, anchor: Option<&str>, data: BTreeMap<String, JsonValue>) -> Envelope {
    Envelope::new(EnvelopeSpec { event: envelope.event(), verb: envelope.verb().to_owned(), anchor: anchor.map(str::to_owned),
        mode: envelope.mode(), data, certificate: None, warnings: vec![], refusal: envelope.refusal().cloned(),
        next_actions: envelope.next_actions().to_vec() }).expect("bounded return screen retains its envelope status")
}
fn pin_reply(mut reply: ServiceReply, anchor: &str) -> ServiceReply {
    reply.envelope = rebuild(&reply.envelope, Some(anchor), reply.envelope.data().clone()); reply
}
