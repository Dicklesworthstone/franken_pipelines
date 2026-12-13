//! Authenticated movement ceilings from retained tariff, notice and BLS evidence.
use std::collections::BTreeMap;
use fpline_claim::{DisclosureForm, Existence, GuardedOutput, Projected, SourceRestrictions, ViewContext, guard};
use fpline_core::hash::hash;
use fpline_envelope::{Envelope, EnvelopeSpec, ExitCode, JsonValue, json};
use fpline_ledger::Anchor;
use fpline_tariff::MovementError;
use fpline_units::Registry;
use crate::ceiling_inputs::{CeilingInput, decode_ceiling_input, resolve_ceiling};
use crate::daemon::{ServiceNode, ServiceReply, json_u64};
use crate::filing_access::FilingReader;
use crate::session::{ServiceRoleCap, VerifiedSession};

pub(crate) const SOURCE_SCHEMA: &str = "fpline.ceiling-source/1";
const MAX_REPLY_BYTES: usize = 768 * 1024;

struct PreparedCeiling {
    data: BTreeMap<String, JsonValue>,
    restrictions: SourceRestrictions,
    rules: Result<(), MovementError>,
}

impl ServiceNode {
    pub(crate) fn run_ceiling_source_screen(
        &self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str,
    ) -> ServiceReply {
        if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(verb, &error);
        }
        let invalid = |message| self.reply_refusal_for(Some(session), Some("CELL-REG"), verb,
            201, "InvalidCeilingInputs", message, ExitCode::Usage, vec![]);
        if args.keys().any(|key| !matches!(key.as_str(), "recipe" | "company_id" | "year"
            | "movement" | "index_year" | "as_of" | "vintage" | "require_rules"
            | "allow_older_cut" | "draft_note" | "record_screen" | "expect_anchor"))
        { return invalid("Ceiling execution accepts movement, index-year and retained-cut selectors; rates, basis and the matched notice factor must come from captured sources."); }
        let Some(movement) = args.get("movement").and_then(JsonValue::as_str)
            .filter(|value| !value.trim().is_empty() && value.len() <= 4096)
            else { return invalid("movement must select an installed captured movement declaration."); };
        let year = match (args.get("index_year"), args.get("year")) {
            (Some(index), Some(year)) if json_u64(index) == json_u64(year) => json_u64(index),
            (Some(index), None) => json_u64(index),
            (None, Some(year)) if verb != "tariff.ceiling" => json_u64(year),
            _ => None,
        };
        let Some(year) = year.filter(|year| (3..=9998).contains(year)) else {
            return invalid("index_year must select the July-to-June index period; a supplied screen year must agree with it.");
        };
        let cid = match args.get("company_id") {
            None => None,
            Some(JsonValue::String(cid)) if cid.len() == 7 && cid.strip_prefix('C')
                .is_some_and(|digits| digits.bytes().all(|byte| byte.is_ascii_digit())) => Some(cid.as_str()),
            _ => return invalid("company_id must be an exact six-digit FERC CID."),
        };
        if !matches!(args.get("vintage"), None | Some(JsonValue::Null))
            && args.get("vintage").and_then(JsonValue::as_str) != Some("latest-at-cut")
        { return invalid("The retained legal history is selected at the served cut; vintage, if supplied, must be latest-at-cut."); }
        if !matches!(args.get("draft_note"), None | Some(JsonValue::Null | JsonValue::String(_))) {
            return invalid("draft_note must be text checked by the shared wording lint.");
        }
        let boolean = |key: &str, default| match args.get(key) {
            None | Some(JsonValue::Null) => Some(default), Some(JsonValue::Bool(value)) => Some(*value), _ => None,
        };
        let Some(allow_older) = boolean("allow_older_cut", false) else {
            return invalid("allow_older_cut must be a boolean.");
        };
        let Some(require_rules) = boolean("require_rules", verb == "tariff.ceiling") else {
            return invalid("require_rules must be a boolean.");
        };
        let cut = match self.filing_read_cut(session, verb, args, allow_older) {
            Ok(cut) => cut, Err(reply) => return *reply,
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else { return self.ceiling_unavailable(session, verb); };
        let prepared = self.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
            let input = self.configured_ceiling_input(reader, movement, year as i32)
                .filter(|input| cid.is_none_or(|cid| input.spec.basis.movement.carrier == cid))
                .ok_or_else(|| Box::new(self.ceiling_unavailable(session, verb)))?;
            let review = verb == "ratebase.screen"
                && args.get("recipe").and_then(JsonValue::as_str) == Some("basis_review");
            self.prepare_ceiling(session, verb, input, anchor, registry, reader, context, review)
                .map(|prepared| self.ceiling_reply(session, verb, prepared, require_rules))
        });
        let mut reply = match prepared { Ok(Ok(reply)) => reply, Ok(Err(reply)) | Err(reply) => *reply };
        reply.envelope = rebuild(&reply.envelope, Some(&cut.anchor_id), reply.envelope.data().clone());
        reply
    }

    pub(crate) fn configured_ceiling_input(
        &self, reader: &FilingReader, movement: &str, index_year: i32,
    ) -> Option<&CeilingInput> {
        self.filing_reads.as_ref()?.ceiling_inputs().iter().find(|input|
            input.spec.scope == reader.scope && input.spec.index_year == index_year
                && input.spec.id.as_str() == movement)
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_ceiling(
        &self, session: &VerifiedSession, verb: &str, input: &CeilingInput, anchor: &Anchor,
        registry: &Registry, reader: &FilingReader, context: &ViewContext<'_>, review: bool,
    ) -> Result<PreparedCeiling, Box<ServiceReply>> {
        let unavailable = || Box::new(self.ceiling_unavailable(session, verb));
        let resolved = match resolve_ceiling(&self.ledger, &self.cas, input, &reader.scope, anchor, registry, context) {
            Ok(Projected::Visible(resolved)) => resolved, Ok(_) => return Err(unavailable()),
            Err(error) => return Err(Box::new(self.reply_refusal_for(Some(session), Some("CELL-REG"), verb,
                error.refusal_code().unwrap_or(201), "CeilingComputationUnavailable", &error.to_string(),
                ExitCode::DomainLaw, vec![]))),
        };
        let rules = resolved.view.require_ceiling_rules();
        let data = crate::ceiling_wire::ceiling_screen_data(input, &resolved, context, review).ok_or_else(unavailable)?;
        if json::encode_object(&data).map_or(true, |bytes| bytes.len() > MAX_REPLY_BYTES) {
            return Err(Box::new(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb,
                201, "CeilingViewTooLarge", "The complete movement ceiling evidence exceeds the bounded response size.",
                ExitCode::DomainLaw, vec![])));
        }
        Ok(PreparedCeiling { data, restrictions: resolved.restrictions, rules })
    }

    fn ceiling_reply(&self, session: &VerifiedSession, verb: &str, prepared: PreparedCeiling, require_rules: bool) -> ServiceReply {
        if require_rules && let Err(error) = prepared.rules {
            let title = match error.refusal_code() {
                Some(706) => "OilCeilingBreach", Some(707) => "MissedIndexDecrease", _ => "CeilingRuleUndecidable",
            };
            let mut reply = self.reply_refusal_for(Some(session), Some("CELL-REG"), verb,
                error.refusal_code().unwrap_or(201), title, &error.to_string(), ExitCode::DomainLaw, vec![]);
            let anchor = prepared.data.get("input_anchor").and_then(JsonValue::as_str).map(str::to_owned);
            let mut data = reply.envelope.data().clone(); data.extend(prepared.data);
            reply.envelope = rebuild(&reply.envelope, anchor.as_deref(), data);
            reply
        } else {
            self.reply_ok(verb, prepared.data.get("input_anchor").and_then(JsonValue::as_str).map(str::to_owned),
                prepared.data, "Movement ceiling assessed from retained source evidence; internal, screen-only.".into())
        }
    }

    pub(crate) fn ceiling_unavailable(&self, session: &VerifiedSession, verb: &str) -> ServiceReply {
        self.reply_refusal_for(Some(session), Some("CELL-REG"), verb, 272, "RateBasisJoinMissing",
            "The declared movement, dated basis, rate and notice evidence are unavailable at this cut under current disclosure policy.",
            ExitCode::DomainLaw, vec![])
    }

    /// Original source declarations and independent native cuts survive restart.
    /// Current metadata and exact artifact grants are checked before archive CAS.
    pub(crate) fn reproject_ceiling_archive(
        &self, session: &VerifiedSession, data: &BTreeMap<String, JsonValue>, archive: &[u8],
        declaration: Option<&[u8]>,
    ) -> Option<BTreeMap<String, JsonValue>> {
        if data.get("source_evidence_schema")?.as_str()? != SOURCE_SCHEMA { return None; }
        let movement = data.get("movement_id")?.as_str()?;
        let year = i32::try_from(json_u64(data.get("index_year")?)?).ok()?;
        let anchor = self.anchor_at(data.get("input_anchor")?.as_str()?)?;
        self.with_filing_read_context(session, "ratebase.screen", |registry, reader, context, _, _| {
            let retained = declaration.map(decode_ceiling_input).transpose().ok()?;
            let input = retained.as_ref().or_else(|| self.configured_ceiling_input(reader, movement, year))?;
            if input.spec.scope != reader.scope || input.spec.index_year != year || input.spec.id.as_str() != movement
                || input.spec.basis.movement.carrier != data.get("company_id")?.as_str()?
                || input.fingerprint().ok()?.to_hex() != data.get("declaration_digest")?.as_str()? { return None; }
            let prepared = self.prepare_ceiling(session, "ratebase.screen", input, anchor, registry, reader, context, false).ok()?;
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
        next_actions: envelope.next_actions().to_vec() }).expect("preserve a valid source-backed ceiling envelope")
}
