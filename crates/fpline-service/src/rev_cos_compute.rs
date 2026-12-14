//! Authenticated, source-backed carrier-year revenue/COS diagnostics and replay.
use std::collections::BTreeMap;
use fpline_claim::{DisclosureForm, Existence, FilingRespondent, GuardedOutput, Projected, SourceRestrictions, ViewContext, guard};
use fpline_core::hash::hash;
use fpline_envelope::{Envelope, EnvelopeSpec, ExitCode, JsonValue, json};
use fpline_ledger::Anchor;
use fpline_regscreen::rev_cos::RevenueRatio;
use fpline_units::Registry;
use crate::daemon::{ServiceNode, ServiceReply, json_u64};
use crate::filing_access::FilingReader;
use crate::rev_cos_inputs::{RevCosInput, decode_rev_cos_input, resolve_rev_cos};
use crate::session::{ServiceRoleCap, VerifiedSession};

pub(crate) const SOURCE_SCHEMA: &str = "fpline.rev-cos-source/1";
const MAX_REPLY_BYTES: usize = 768 * 1024;

struct PreparedRevCos {
    data: BTreeMap<String, JsonValue>,
    restrictions: SourceRestrictions,
    incomplete: bool,
}

impl ServiceNode {
    /// One owner-installed population per reader scope and annual period.
    /// Resolve the full set before opening any classifier results. A missing
    /// grant cannot silently remove a carrier from the denominator.
    pub(crate) fn run_basis_coverage(&self, session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        let invalid = || self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb,
            201, "InvalidCoverageSelection",
            "Select a year and latest-at-cut vintage. Page 700 coverage uses every declaration in the installed scope.",
            ExitCode::Usage, vec![]);
        if args.keys().any(|k| !matches!(k.as_str(), "recipe" | "year" | "vintage" | "as_of" | "allow_older_cut"))
        { return invalid(); }
        let Some(year) = args.get("year").and_then(json_u64).filter(|y| (1900..=9998).contains(y))
            else { return invalid(); };
        match args.get("vintage") {
            None | Some(JsonValue::Null) => return self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                221, "VintageUnspecified", "Select latest-at-cut to bind every revenue fact to one vintage policy.",
                ExitCode::DomainLaw, vec![]),
            Some(JsonValue::String(value)) if value == "latest-at-cut" => {},
            _ => return invalid(),
        }
        let older = match args.get("allow_older_cut") {
            None | Some(JsonValue::Null) => false, Some(JsonValue::Bool(v)) => *v, _ => return invalid(),
        };
        let cut = match self.filing_read_cut(session, verb, args, older) {
            Ok(value) => value, Err(reply) => return *reply,
        };
        let unavailable = || self.filing_reply_at_cut(self.rev_cos_unavailable(session, verb), &cut);
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else { return unavailable(); };
        let result = self.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
            let inputs = self.filing_reads.as_ref()?.rev_cos_inputs().iter().filter(|input|
                input.spec.scope == reader.scope && input.spec.calendar_year == year as i32);
            let mut rows = Vec::new();
            for input in inputs {
                let Projected::Visible(resolved) = resolve_rev_cos(&self.ledger, &self.cas, input,
                    &reader.scope, anchor, registry, context).ok()? else { return None; };
                rows.push((input, resolved));
            }
            if rows.is_empty() { return None; }
            crate::rev_cos_wire::basis_coverage_data(rows, context)
        });
        let data = match result {
            Ok(Some(value)) => value, Ok(None) => return unavailable(),
            Err(reply) => return self.filing_reply_at_cut(*reply, &cut),
        };
        if json::encode_object(&data).map_or(true, |bytes| bytes.len() > MAX_REPLY_BYTES) {
            return self.filing_reply_at_cut(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb,
                201, "CoverageViewTooLarge", "The complete coverage report exceeds the bounded response size.",
                ExitCode::DomainLaw, vec![]), &cut);
        }
        if data.get("missing_revenue_count") != Some(&JsonValue::unsigned(0)) {
            let mut reply = self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 270,
                "FilingIncomplete", "Some Page 700 revenue facts are unavailable. The full denominator is unknown.",
                ExitCode::DomainLaw, vec![]);
            let mut fields = reply.envelope.data().clone();
            fields.extend(data);
            reply.envelope = rebuild(&reply.envelope, Some(&cut.anchor_id), fields);
            return reply;
        }
        self.reply_ok(verb, Some(cut.anchor_id), data,
            "Revenue-weighted tariff coverage for the installed carrier-year cohort. Internal diagnostic only.".into())
    }

    pub(crate) fn run_rev_cos_source_screen(
        &self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str,
    ) -> ServiceReply {
        if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(verb, &error);
        }
        let invalid = |message| self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb,
            201, "InvalidRevenueCosInputs", message, ExitCode::Usage, vec![]);
        if args.keys().any(|key| !matches!(key.as_str(), "recipe" | "company_id" | "year"
            | "as_of" | "vintage" | "require_complete" | "allow_older_cut" | "draft_note"
            | "record_screen" | "expect_anchor"))
        { return invalid("Revenue/COS accepts carrier-year source selectors; amounts, basis rows, authority and coverage come from retained source records and their captured owner interpretation."); }
        let Some(cid) = args.get("company_id").and_then(JsonValue::as_str).filter(|cid|
            cid.len() == 7 && cid.strip_prefix('C').is_some_and(|digits| digits.bytes().all(|b| b.is_ascii_digit())))
            else { return invalid("company_id must be an exact six-digit FERC CID."); };
        let Some(year) = args.get("year").and_then(json_u64).filter(|year| (1..=9998).contains(year))
            else { return invalid("year must select the declared annual Form 6 reporting year."); };
        match args.get("vintage") {
            None | Some(JsonValue::Null) => return self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                221, "VintageUnspecified", "Revenue/COS requires the explicit latest-at-cut filing vintage policy.",
                ExitCode::DomainLaw, vec![]),
            Some(JsonValue::String(value)) if value == "latest-at-cut" => {},
            _ => return invalid("vintage must be latest-at-cut for operational revenue/COS screening."),
        }
        if !matches!(args.get("draft_note"), None | Some(JsonValue::Null | JsonValue::String(_))) {
            return invalid("draft_note must be text checked by the shared wording lint.");
        }
        let boolean = |key: &str| match args.get(key) {
            None | Some(JsonValue::Null) => Some(false), Some(JsonValue::Bool(value)) => Some(*value), _ => None,
        };
        let Some(allow_older) = boolean("allow_older_cut") else { return invalid("allow_older_cut must be a boolean."); };
        let Some(require_complete) = boolean("require_complete") else { return invalid("require_complete must be a boolean."); };
        let cut = match self.filing_read_cut(session, verb, args, allow_older) {
            Ok(cut) => cut, Err(reply) => return *reply,
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else { return self.rev_cos_unavailable(session, verb); };
        let prepared = self.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
            let input = self.configured_rev_cos_input(reader, cid, year as i32)
                .ok_or_else(|| Box::new(self.rev_cos_unavailable(session, verb)))?;
            let review = verb == "ratebase.screen"
                && args.get("recipe").and_then(JsonValue::as_str) == Some("basis_review");
            self.prepare_rev_cos(session, verb, input, anchor, registry, reader, context, review)
                .map(|prepared| self.rev_cos_reply(session, verb, prepared, require_complete))
        });
        let mut reply = match prepared { Ok(Ok(reply)) => reply, Ok(Err(reply)) | Err(reply) => *reply };
        reply.envelope = rebuild(&reply.envelope, Some(&cut.anchor_id), reply.envelope.data().clone());
        reply
    }

    pub(crate) fn configured_rev_cos_input(
        &self, reader: &FilingReader, cid: &str, year: i32,
    ) -> Option<&RevCosInput> {
        self.filing_reads.as_ref()?.rev_cos_inputs().iter().find(|input|
            input.spec.scope == reader.scope && input.spec.calendar_year == year
                && matches!(&input.spec.respondent, FilingRespondent::Cid(value) if value.as_str() == cid))
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_rev_cos(
        &self, session: &VerifiedSession, verb: &str, input: &RevCosInput, anchor: &Anchor,
        registry: &Registry, reader: &FilingReader, context: &ViewContext<'_>, review: bool,
    ) -> Result<PreparedRevCos, Box<ServiceReply>> {
        let unavailable = || Box::new(self.rev_cos_unavailable(session, verb));
        let resolved = match resolve_rev_cos(&self.ledger, &self.cas, input, &reader.scope, anchor, registry, context) {
            Ok(Projected::Visible(resolved)) => resolved, Ok(_) => return Err(unavailable()),
            Err(error) => return Err(Box::new(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb,
                error.refusal_code().unwrap_or(201), "RevenueCosComputationUnavailable", &error.to_string(),
                ExitCode::DomainLaw, vec![]))),
        };
        let incomplete = !matches!(resolved.view.ratio(), RevenueRatio::Exact(_))
            || match resolved.view.coverage() {
                Ok(coverage) => coverage.unknown.minor() != 0 || coverage.conflicted.minor() != 0,
                Err(_) => true,
            };
        let data = crate::rev_cos_wire::rev_cos_data(input, &resolved, context, review).ok_or_else(unavailable)?;
        if json::encode_object(&data).map_or(true, |bytes| bytes.len() > MAX_REPLY_BYTES) {
            return Err(Box::new(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb,
                201, "RevenueCosViewTooLarge", "The complete revenue/COS evidence exceeds the bounded response size.",
                ExitCode::DomainLaw, vec![])));
        }
        Ok(PreparedRevCos { data, restrictions: resolved.restrictions, incomplete })
    }

    fn rev_cos_reply(&self, session: &VerifiedSession, verb: &str, prepared: PreparedRevCos, require_complete: bool) -> ServiceReply {
        if require_complete && prepared.incomplete {
            let mut reply = self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 270, "FilingIncomplete",
                "Revenue/COS completeness requires a usable filed ratio and fully evidenced, unconflicted revenue coverage; unavailable and unknown portions remain explicit.",
                ExitCode::DomainLaw, vec![]);
            let anchor = prepared.data.get("input_anchor").and_then(JsonValue::as_str).map(str::to_owned);
            let mut data = reply.envelope.data().clone(); data.extend(prepared.data);
            reply.envelope = rebuild(&reply.envelope, anchor.as_deref(), data);
            reply
        } else {
            self.reply_ok(verb, prepared.data.get("input_anchor").and_then(JsonValue::as_str).map(str::to_owned),
                prepared.data, "Revenue/COS diagnostic computed from retained Page 700 filings and captured known-basis clause evidence; internal, screen-only.".into())
        }
    }

    pub(crate) fn rev_cos_unavailable(&self, session: &VerifiedSession, verb: &str) -> ServiceReply {
        self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 272, "RateBasisJoinMissing",
            "The declared carrier-year filing and known-basis evidence are unavailable at this cut under current disclosure policy.",
            ExitCode::DomainLaw, vec![])
    }

    /// Recover the original captured interpretation and recompute its original
    /// filing/legal cut under current rights before opening an archived result.
    pub(crate) fn reproject_rev_cos_archive(
        &self, session: &VerifiedSession, data: &BTreeMap<String, JsonValue>, archive: &[u8],
        declaration: Option<&[u8]>,
    ) -> Option<BTreeMap<String, JsonValue>> {
        if data.get("source_evidence_schema")?.as_str()? != SOURCE_SCHEMA { return None; }
        let cid = data.get("company_id")?.as_str()?;
        let year = i32::try_from(json_u64(data.get("year")?)?).ok()?;
        let id = data.get("declaration_id")?.as_str()?;
        let anchor = self.anchor_at(data.get("input_anchor")?.as_str()?)?;
        self.with_filing_read_context(session, "ratebase.screen", |registry, reader, context, _, _| {
            let retained = declaration.map(decode_rev_cos_input).transpose().ok()?;
            let input = retained.as_ref().or_else(|| self.configured_rev_cos_input(reader, cid, year))?;
            if input.spec.scope != reader.scope || input.spec.calendar_year != year || input.spec.id.as_str() != id
                || !matches!(&input.spec.respondent, FilingRespondent::Cid(value) if value.as_str() == cid)
                || input.fingerprint().ok()?.to_hex() != data.get("declaration_digest")?.as_str()? { return None; }
            let prepared = self.prepare_rev_cos(session, "ratebase.screen", input, anchor, registry, reader, context, false).ok()?;
            if prepared.data.get("declaration_digest") != data.get("declaration_digest")
                || prepared.data.get("calculation_digest") != data.get("calculation_digest") { return None; }
            let digest = hash(archive);
            let mut usage = context.usage.clone(); usage.form = DisclosureForm::Artifact;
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

fn rebuild(envelope: &Envelope, anchor: Option<&str>, data: BTreeMap<String, JsonValue>) -> Envelope {
    Envelope::new(EnvelopeSpec { event: envelope.event(), verb: envelope.verb().to_owned(), anchor: anchor.map(str::to_owned),
        mode: envelope.mode(), data, certificate: None, warnings: vec![], refusal: envelope.refusal().cloned(),
        next_actions: envelope.next_actions().to_vec() }).expect("preserve a valid source-backed revenue/COS envelope")
}
