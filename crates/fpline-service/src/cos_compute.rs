//! Source-derived Page 700 arithmetic over one retained operational filing cut.
//! Trusted owner mappings select actual fact identities; wire arguments never
//! supply amounts, source rights, publication evidence or an assurance status.
use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::{
    FilingDecisionScope, FilingFactId, FilingRespondent, FilingVintagePolicy, Label, Projected, Restriction,
    ScopeId, ViewContext, project_filing_calculation,
};
use fpline_core::Digest;
use fpline_cos::{CosError, CostOfServiceView, MissingReason, Page700Line, Page700Rules};
use fpline_envelope::{Envelope, EnvelopeSpec, ExitCode, JsonValue};
use fpline_ledger::{Anchor, ContextId, ContextRef};
use fpline_money::Money;
use fpline_units::Registry;

use crate::daemon::{ServiceNode, ServiceReply, json_u64};
use crate::cos_store::{CosStoreError, Page700CosRequest};
use crate::filing_access::FilingReader;
use crate::filing_store::{StoredFilingView, read_fact};
use crate::session::{ServiceRoleCap, VerifiedSession};

const VERB: &str = "tariff.cos";
const MAX_INPUT_SETS: usize = 1024;
const MAX_REPLY_BYTES: usize = 768 * 1024;

/// An admitted owner mapping and its exact source selectors for a single cut.
/// The rules always bind all seven slots. An omitted observed identity stays
/// missing; a supplied identity must resolve to its actual operational selection.
/// Installing this handoff neither authenticates official mapping evidence nor
/// grants disclosure rights. Reinstall it with current policy after reopening.
#[derive(Clone, Debug)]
pub struct Page700InputSet {
    pub rules: Page700Rules,
    pub fact_ids: Vec<FilingFactId>,
    pub sender_taint: Label,
}

/// An owner-selected mapping already admitted from captured ConceptMap bytes.
/// The company and year are routing coordinates, verified against the actual
/// mapping before any result is returned. This selector supplies no fact IDs,
/// monetary values, admission evidence or source rights. One installation can
/// serve successive retained cuts, including partial issuer amendments.
#[derive(Clone, Debug)]
pub struct Page700MappingSelector {
    pub scope: FilingDecisionScope,
    pub company_id: ScopeId,
    pub calendar_year: i32,
    pub mapping: ContextRef,
    pub sender_taint: Label,
}

pub(crate) fn validate_mapping_selectors(
    mappings: &[Page700MappingSelector], inputs: &[Page700InputSet],
    readers: &BTreeMap<ScopeId, FilingReader>,
) -> Result<(), &'static str> {
    if mappings.len() + inputs.len() > MAX_INPUT_SETS {
        return Err("Page 700 configuration exceeds its row bound");
    }
    for (index, mapping) in mappings.iter().enumerate() {
        let cid = mapping.company_id.as_str().as_bytes();
        if cid.len() != 7 || cid[0] != b'C' || !cid[1..].iter().all(u8::is_ascii_digit)
            || !(1..=9998).contains(&mapping.calendar_year)
            || mapping.mapping.context != ContextId::CellFil || mapping.mapping.seq == 0
            || mapping.mapping.digest == Digest::from_bytes([0; 32])
            || !readers.values().any(|reader| reader.scope == mapping.scope)
        {
            return Err("Page 700 mapping selector requires a configured scope, canonical CID, year and retained CELL-FIL reference");
        }
        if mappings[..index].iter().any(|previous| previous.scope == mapping.scope
            && previous.company_id == mapping.company_id && previous.calendar_year == mapping.calendar_year)
            || inputs.iter().any(|input| {
                let spec = input.rules.spec();
                spec.scope == mapping.scope && spec.calendar_year == mapping.calendar_year
                    && spec.respondent == FilingRespondent::Cid(mapping.company_id.clone())
            })
        {
            return Err("ambiguous Page 700 mapping for one scope, respondent and year");
        }
    }
    Ok(())
}

pub(crate) fn validate_input_sets(
    inputs: &[Page700InputSet], readers: &BTreeMap<ScopeId, FilingReader>,
) -> Result<(), &'static str> {
    if inputs.len() > MAX_INPUT_SETS {
        return Err("Page 700 configuration exceeds its row bound");
    }
    for (index, input) in inputs.iter().enumerate() {
        let spec = input.rules.spec();
        if input.fact_ids.len() > Page700Line::ALL.len()
            || input.fact_ids.iter().collect::<BTreeSet<_>>().len() != input.fact_ids.len()
        {
            return Err("Page 700 source selectors must contain at most seven distinct fact identities");
        }
        if !readers.values().any(|reader| reader.scope == spec.scope)
            || spec.scope.context.as_str() != ContextId::CellFil.as_str()
            || spec.vintage_policy != FilingVintagePolicy::LatestAsKnownAt(spec.cut.at())
        {
            return Err("Page 700 rules require a configured reader scope and latest-at-cut operational policy");
        }
        if inputs[..index].iter().any(|previous| {
            let old = previous.rules.spec();
            old.scope == spec.scope && old.respondent == spec.respondent
                && old.calendar_year == spec.calendar_year && old.rules_version == spec.rules_version
                && old.cut.anchor() == spec.cut.anchor()
        }) {
            return Err("duplicate Page 700 mapping for one scope, respondent, year, rules and anchor");
        }
    }
    Ok(())
}

impl ServiceNode {
    pub(crate) fn handle_tariff_cos(
        &self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(VERB, &error);
        }
        let usage = |message| self.reply_refusal_for(Some(session), Some("CELL-FIL"), VERB,
            201, "InvalidCosInputs", message, ExitCode::Usage, vec![]);
        if args.keys().any(|key| !matches!(key.as_str(),
            "company_id" | "year" | "rules" | "as_of" | "vintage" | "allow_older_cut"))
        {
            return usage("Page 700 computation accepts only company_id, year, rules, as_of, vintage and allow_older_cut.");
        }
        let Some(cid) = args.get("company_id").and_then(JsonValue::as_str).filter(|cid| {
            let bytes = cid.as_bytes();
            bytes.len() == 7 && bytes[0] == b'C' && bytes[1..].iter().all(u8::is_ascii_digit)
        }) else { return usage("company_id must be a canonical six-digit FERC CID."); };
        let Some(year) = args.get("year").and_then(json_u64).filter(|year| (1..=9998).contains(year))
            else { return usage("year must be a calendar year from 1 through 9998."); };
        let rules = match args.get("rules") {
            None | Some(JsonValue::Null) => "p700-v1",
            Some(JsonValue::String(rules)) if rules == "p700-v1" => rules.as_str(),
            _ => return usage("The supported Page 700 rules version is p700-v1."),
        };
        match args.get("vintage") {
            None | Some(JsonValue::Null) => return self.reply_refusal_for(
                Some(session), Some("CELL-FIL"), VERB, 221, "VintageUnspecified",
                "Page 700 computation requires the explicit latest-at-cut vintage policy.",
                ExitCode::DomainLaw, vec![],
            ),
            Some(JsonValue::String(value)) if value == "latest-at-cut" => {},
            _ => return usage("vintage must be latest-at-cut for an operational Page 700 calculation."),
        }
        let allow_older = match args.get("allow_older_cut") {
            None | Some(JsonValue::Null) => false,
            Some(JsonValue::Bool(value)) => *value,
            _ => return usage("allow_older_cut must be a boolean."),
        };
        let cut = match self.filing_read_cut(session, VERB, args, allow_older) {
            Ok(cut) => cut,
            Err(reply) => return *reply,
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else {
            return usage("The selected Page 700 filing anchor is not retained.");
        };
        let reply = self.with_filing_read_context(session, VERB, |registry, reader, context, inputs, mappings| {
            if let Some(mapping) = mappings.iter().find(|mapping| {
                mapping.scope == reader.scope && mapping.calendar_year == year as i32
                    && mapping.company_id.as_str() == cid
            }) {
                return self.compute_mapped_page700(session, anchor, registry, reader, context, mapping);
            }
            let input = inputs.iter().find(|input| {
                let spec = input.rules.spec();
                spec.scope == reader.scope && spec.calendar_year == year as i32
                    && spec.rules_version.as_str() == rules
                    && spec.cut.anchor().as_str() == anchor.anchor_id
                    && matches!(&spec.respondent, FilingRespondent::Cid(value) if value.as_str() == cid)
            });
            match input {
                Some(input) => self.compute_page700(session, anchor, registry, reader, context, input),
                None => self.cos_unavailable(session),
            }
        });
        pin_reply(match reply { Ok(reply) => reply, Err(reply) => *reply }, &cut.anchor_id)
    }

    fn compute_mapped_page700(
        &self, session: &VerifiedSession, anchor: &Anchor, registry: &Registry,
        reader: &FilingReader, context: &ViewContext<'_>, mapping: &Page700MappingSelector,
    ) -> ServiceReply {
        let decided_at = anchor.record_time.observed_at();
        let request = Page700CosRequest {
            mapping: mapping.mapping, anchor: anchor.anchor_id.clone(), decided_at,
            vintage_policy: Some(FilingVintagePolicy::LatestAsKnownAt(decided_at)),
            sender: mapping.sender_taint.clone(),
        };
        let computed = match self.compute_page700_cos_for_session(
            session, &reader.scope, &request, registry, context,
            Some((&mapping.company_id, mapping.calendar_year)),
        ) {
            Ok(Projected::Visible(computed)) => computed,
            Err(CosStoreError::Calculation(error)) => return self.cos_failure(session, error),
            Err(CosStoreError::Query(error)) => return self.cos_failure(session, CosError::Filing(error)),
            _ => return self.cos_unavailable(session),
        };
        let mut sources = BTreeMap::new();
        for component in computed.view.components().values() {
            let selected = component.selection();
            let source = match read_fact(&self.ledger, &self.cas, &reader.scope,
                selected.fact().id(), anchor, None, Some(decided_at), registry, context)
            {
                // read_fact also pins require_fact, so its query commitment
                // differs from the calculator's unforced selection. Require
                // the same actual fact, scope, policy and operational cut.
                Ok(Projected::Visible(source)) if source.selection.as_ref().is_some_and(|actual|
                    actual.fact() == selected.fact() && actual.scope() == selected.scope()
                        && actual.policy() == selected.policy() && actual.cut() == selected.cut()) => source,
                _ => return self.cos_unavailable(session),
            };
            sources.insert(selected.fact().id().clone(), source);
        }
        let Some(mut data) = calculation_data(&computed.view, &sources, context)
            else { return self.cos_unavailable(session); };
        data.insert("calculation_id".into(), JsonValue::string(computed.id));
        data.insert("calculation_archive_digest".into(), JsonValue::string(computed.archive_digest.to_hex()));
        data.insert("result_recorded".into(), JsonValue::Bool(false));
        data.insert("mapping_admission".into(), object([
            ("context", JsonValue::string(mapping.mapping.context.as_str())),
            ("seq", JsonValue::unsigned(mapping.mapping.seq)),
            ("digest", JsonValue::string(mapping.mapping.digest.to_hex())),
        ]));
        if let Some(JsonValue::Array(evidence)) = data.get_mut("evidence_digests") {
            evidence.push(JsonValue::string(mapping.mapping.digest.to_hex()));
            evidence.sort_by(|left, right| left.as_str().cmp(&right.as_str()));
            evidence.dedup();
        }
        if fpline_envelope::json::encode_object(&data).map_or(true, |bytes| bytes.len() > MAX_REPLY_BYTES) {
            return self.reply_refusal_for(Some(session), Some("CELL-FIL"), VERB,
                201, "CosViewTooLarge", "The complete Page 700 calculation exceeds the bounded response size.",
                ExitCode::DomainLaw, vec![]);
        }
        self.reply_ok(VERB, Some(anchor.anchor_id.clone()), data,
            "Page 700 signed component identity computed from the admitted source mapping and selected filing facts; screen-only.".into())
    }

    fn compute_page700(
        &self, session: &VerifiedSession, anchor: &Anchor, registry: &Registry,
        reader: &FilingReader, context: &ViewContext<'_>, input: &Page700InputSet,
    ) -> ServiceReply {
        let spec = input.rules.spec();
        let restrictions: Vec<_> = std::iter::once(&spec.admission.restrictions)
            .chain(spec.blank_zero_rules.iter().map(|rule| &rule.admission.restrictions)).collect();
        let internal = Label::new([Restriction::Internal]).expect("one internal restriction");
        let Ok(sender) = input.sender_taint.join(&internal) else { return self.cos_unavailable(session); };
        // Even an all-missing diagnostic depends on private interpretation
        // evidence. Check mapping, blank rules and mandatory Internal first.
        if !matches!(project_filing_calculation(
            &spec.scope.world, &[], &restrictions, &sender, context, || Ok::<(), CosError>(()),
        ), Ok(Projected::Visible(Ok(())))) {
            return self.cos_unavailable(session);
        }

        let decided_at = anchor.record_time.observed_at();
        let mut views = BTreeMap::new();
        let mut selections = Vec::new();
        let mut unavailable = false;
        // Visit every configured identity before choosing a response. A bad
        // earlier selection cannot disclose a later hidden input through a
        // different diagnostic, and a failed lookup never becomes a missing row.
        for id in &input.fact_ids {
            match read_fact(&self.ledger, &self.cas, &reader.scope, id, anchor,
                None, Some(decided_at), registry, context)
            {
                Ok(Projected::Visible(view)) => {
                    if let Some(selection) = &view.selection {
                        selections.push(selection.clone());
                        views.insert(id.clone(), view);
                    } else { unavailable = true; }
                },
                _ => unavailable = true,
            }
        }
        if unavailable { return self.cos_unavailable(session); }
        let cap = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
        if spec.cut.sequence() != cap || spec.cut.at() != decided_at
            || spec.vintage_policy != FilingVintagePolicy::LatestAsKnownAt(decided_at)
        {
            return self.cos_failure(session, CosError::Incompatible("owner mapping and retained operational cut"));
        }
        let calculation = match fpline_cos::cos(&input.rules, &selections, &input.sender_taint, context) {
            Ok(Projected::Visible(Ok(value))) => value,
            Ok(Projected::Visible(Err(error))) => return self.cos_failure(session, error),
            _ => return self.cos_unavailable(session),
        };
        let view = match calculation.project(context) {
            Ok(Projected::Visible(Ok(view))) => view,
            Ok(Projected::Visible(Err(error))) => return self.cos_failure(session, error),
            _ => return self.cos_unavailable(session),
        };
        let Some(data) = calculation_data(&view, &views, context) else { return self.cos_unavailable(session); };
        if fpline_envelope::json::encode_object(&data).map_or(true, |bytes| bytes.len() > MAX_REPLY_BYTES) {
            return self.reply_refusal_for(Some(session), Some("CELL-FIL"), VERB,
                201, "CosViewTooLarge", "The complete Page 700 calculation exceeds the bounded response size.",
                ExitCode::DomainLaw, vec![]);
        }
        self.reply_ok(VERB, Some(anchor.anchor_id.clone()), data,
            "Page 700 signed component identity computed from the selected filing facts; screen-only.".into())
    }

    fn cos_unavailable(&self, session: &VerifiedSession) -> ServiceReply {
        self.reply_refusal_for(Some(session), Some("CELL-FIL"), VERB, 201, "CosInputsUnavailable",
            "Requested Page 700 source inputs are unavailable under the current disclosure policy and selected cut.",
            ExitCode::DomainLaw, vec![])
    }

    fn cos_failure(&self, session: &VerifiedSession, error: CosError) -> ServiceReply {
        let code = error.refusal_code().unwrap_or(201);
        let title = match code {
            270 => "FilingIncomplete", 207 => "Conflicted", 242 => "SchemaDrift",
            182 => "CurrencyMismatch", 184 => "UndeclaredUnit", 208 => "AvailabilityLookahead",
            103 => "SupportMismatch", 380 => "LaneDowngrade", _ => "CosComputationUnavailable",
        };
        let mut reply = self.reply_refusal_for(Some(session), Some("CELL-FIL"), VERB, code, title,
            &error.to_string(), ExitCode::try_from(error.exit_code()).unwrap_or(ExitCode::DomainLaw), vec![]);
        if let CosError::Incomplete { missing } = error {
            let mut data = reply.envelope.data().clone();
            data.insert("status".into(), JsonValue::string("screen-only"));
            data.insert("complete".into(), JsonValue::Bool(false));
            data.insert("assured".into(), JsonValue::Bool(false));
            data.insert("missing_components".into(), JsonValue::Array(missing.iter().map(|missing| {
                let (reason, nil_reason) = match &missing.reason {
                    MissingReason::Absent => ("absent", JsonValue::Null),
                    MissingReason::ReportedNil { reason } => ("reported_nil", JsonValue::string(reason.as_str())),
                    MissingReason::Withdrawn { reason } => ("withdrawn", JsonValue::string(reason.as_str())),
                };
                object([("line", JsonValue::string(missing.line.printed_line())),
                    ("reason", JsonValue::string(reason)), ("nil_reason", nil_reason)])
            }).collect()));
            reply.envelope = rebuild(&reply.envelope, reply.envelope.anchor(), data);
        }
        reply
    }
}

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.to_owned(), value)).collect())
}
fn integer(value: i64) -> JsonValue { JsonValue::Number(value.to_string()) }
fn money(value: Money) -> JsonValue {
    object([("currency", JsonValue::string(value.ccy().code())),
        ("minor", JsonValue::string(value.minor().to_string()))])
}
fn calculation_data(
    view: &CostOfServiceView, sources: &BTreeMap<FilingFactId, StoredFilingView>, context: &ViewContext<'_>,
) -> Option<BTreeMap<String, JsonValue>> {
    let spec = view.rules().spec();
    let FilingRespondent::Cid(cid) = &spec.respondent else { return None; };
    let mut evidence = BTreeSet::from([view.rules().fingerprint(), spec.mapping_digest, spec.admission.witness]);
    evidence.extend(spec.blank_zero_rules.iter().map(|rule| rule.admission.witness));
    let mut components = Vec::new();
    for line in Page700Line::ALL {
        let component = view.components().get(&line)?;
        let selection = component.selection();
        let source = sources.get(selection.fact().id())?;
        evidence.insert(selection.selection_digest());
        evidence.extend(source.decision_sources.iter().copied());
        components.push(object([
            ("line", JsonValue::string(line.printed_line())), ("amount", money(component.amount())),
            ("fact_id", JsonValue::string(selection.fact().id().as_str())),
            ("selection_digest", JsonValue::string(selection.selection_digest().to_hex())),
            ("blank_rule", component.blank_rule().map_or(JsonValue::Null, |rule| object([
                ("rule_id", JsonValue::string(rule.rule.as_str())),
                ("nil_reason", JsonValue::string(rule.nil_reason.as_str())),
                ("witness", JsonValue::string(rule.admission.witness.to_hex())),
            ]))),
            ("source", JsonValue::Object(crate::filing_wire::filing_view(
                source, context.policy.epoch(), context.policy.digest(),
            ))),
        ]));
    }
    Some(BTreeMap::from([
        ("status".into(), JsonValue::string(view.status().as_str())),
        ("complete".into(), JsonValue::Bool(true)), ("assured".into(), JsonValue::Bool(false)),
        ("production_gate".into(), JsonValue::string("not-evaluated")),
        ("row_oracle".into(), JsonValue::string("not-evaluated")),
        ("calculation_digest".into(), JsonValue::string(view.fingerprint().to_hex())),
        ("rules_digest".into(), JsonValue::string(view.rules().fingerprint().to_hex())),
        ("mapping_digest".into(), JsonValue::string(spec.mapping_digest.to_hex())),
        ("rules_version".into(), JsonValue::string(spec.rules_version.as_str())),
        ("construction".into(), JsonValue::string(spec.construction.as_str())),
        ("company_id".into(), JsonValue::string(cid.as_str())),
        ("year".into(), integer(i64::from(spec.calendar_year))),
        ("input_anchor".into(), JsonValue::string(spec.cut.anchor().as_str())),
        ("cell_fil_seq".into(), JsonValue::unsigned(spec.cut.sequence())),
        ("decision_unix_seconds".into(), integer(spec.cut.at().unix_seconds())),
        ("vintage".into(), JsonValue::string("latest-at-cut")),
        ("period".into(), object([
            ("start_unix_seconds", integer(view.rules().period().start().unix_seconds())),
            ("end_unix_seconds", integer(view.rules().period().end().unix_seconds())),
            ("end_exclusive", JsonValue::Bool(true)),
        ])),
        ("computed_total".into(), money(view.computed_total())),
        ("filed_total".into(), money(view.filed_total())),
        ("residual".into(), money(view.residual())),
        ("components".into(), JsonValue::Array(components)),
        ("evidence_digests".into(), JsonValue::Array(evidence.into_iter()
            .map(|digest: Digest| JsonValue::string(digest.to_hex())).collect())),
        ("disclosure_policy_epoch".into(), JsonValue::unsigned(context.policy.epoch())),
        ("disclosure_policy_digest".into(), JsonValue::string(context.policy.digest().to_hex())),
    ]))
}

fn rebuild(envelope: &Envelope, anchor: Option<&str>, data: BTreeMap<String, JsonValue>) -> Envelope {
    Envelope::new(EnvelopeSpec {
        event: envelope.event(), verb: envelope.verb().to_owned(), anchor: anchor.map(str::to_owned),
        mode: envelope.mode(), data, certificate: None, warnings: vec![],
        refusal: envelope.refusal().cloned(), next_actions: envelope.next_actions().to_vec(),
    }).expect("bounded COS reply retains its existing envelope status")
}
fn pin_reply(mut reply: ServiceReply, anchor: &str) -> ServiceReply {
    reply.envelope = rebuild(&reply.envelope, Some(anchor), reply.envelope.data().clone());
    reply
}
