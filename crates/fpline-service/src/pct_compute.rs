//! Authenticated source-backed PCT reads and immutable screen replay.
use std::collections::BTreeMap;
use fpline_claim::{DisclosureForm, Existence, GuardedOutput, Projected, SourceRestrictions, ViewContext, guard};
use fpline_core::hash::hash;
use fpline_envelope::{Envelope, EnvelopeSpec, ExitCode, JsonValue, json};
use fpline_ledger::Anchor;
use fpline_regscreen::pct::PctDisposition;
use fpline_units::Registry;
use crate::daemon::{ServiceNode, ServiceReply, json_u64};
use crate::filing_access::FilingReader;
use crate::pct_inputs::{PctInput, decode_pct_input, resolve_pct};
use crate::session::{ServiceRoleCap, VerifiedSession};

pub(crate) const SOURCE_SCHEMA: &str = "fpline.pct-source/1";
const MAX_REPLY_BYTES: usize = 768 * 1024;

struct PreparedPct {
    data: BTreeMap<String, JsonValue>,
    restrictions: SourceRestrictions,
    undecidable: bool,
}

impl ServiceNode {
    pub(crate) fn run_pct_screen(
        &self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>,
        verb: &str, require_complete: bool,
    ) -> ServiceReply {
        if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(verb, &error);
        }
        let invalid = |message| self.reply_refusal_for(Some(session), Some("CELL-REG"), verb,
            201, "InvalidPctInputs", message, ExitCode::Usage, vec![]);
        if args.keys().any(|key| !matches!(key.as_str(), "recipe" | "company_id" | "year" | "movement"
            | "as_of" | "vintage" | "require_complete" | "allow_older_cut" | "draft_note"
            | "record_screen" | "expect_anchor"))
        { return invalid("PCT accepts movement and source selectors; rates, cost totals, legal status and source authority come from retained records."); }
        let Some(cid) = args.get("company_id").and_then(JsonValue::as_str).filter(|cid|
            cid.strip_prefix('C').is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())))
            else { return invalid("company_id must be an exact FERC CID."); };
        let Some(year) = args.get("year").and_then(json_u64).filter(|year| (3..=9998).contains(year))
            else { return invalid("year must select the declared PCT index year."); };
        let Some(movement) = args.get("movement").and_then(JsonValue::as_str)
            .filter(|value| !value.is_empty() && value.len() <= 4096)
            else { return invalid("movement must name an exact owner-declared PCT interpretation."); };
        match args.get("vintage") {
            None | Some(JsonValue::Null) => return self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                221, "VintageUnspecified", "PCT requires the explicit latest-at-cut filing vintage policy.",
                ExitCode::DomainLaw, vec![]),
            Some(JsonValue::String(value)) if value == "latest-at-cut" => {},
            _ => return invalid("vintage must be latest-at-cut for operational PCT screening."),
        }
        let allow_older = match args.get("allow_older_cut") {
            None | Some(JsonValue::Null) => false, Some(JsonValue::Bool(value)) => *value,
            _ => return invalid("allow_older_cut must be a boolean."),
        };
        let cut = match self.filing_read_cut(session, verb, args, allow_older) {
            Ok(cut) => cut, Err(reply) => return *reply,
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else { return self.pct_unavailable(session, verb); };
        let prepared = self.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
            let input = self.configured_pct_input(reader, cid, year as i32, movement)
                .ok_or_else(|| Box::new(self.pct_unavailable(session, verb)))?;
            self.prepare_pct(session, verb, input, anchor, registry, reader, context)
                .map(|prepared| self.pct_reply(session, verb, prepared, require_complete))
        });
        let mut reply = match prepared { Ok(Ok(reply)) => reply, Ok(Err(reply)) | Err(reply) => *reply };
        reply.envelope = rebuild(&reply.envelope, Some(&cut.anchor_id), reply.envelope.data().clone());
        reply
    }

    pub(crate) fn configured_pct_input(
        &self, reader: &FilingReader, cid: &str, year: i32, movement: &str,
    ) -> Option<&PctInput> {
        self.filing_reads.as_ref()?.pct_inputs().iter().find(|input|
            input.spec.scope == reader.scope && input.spec.id.as_str() == movement
                && input.spec.movement.carrier == cid && input.spec.index_year == year)
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_pct(
        &self, session: &VerifiedSession, verb: &str, input: &PctInput, anchor: &Anchor,
        registry: &Registry, reader: &FilingReader, context: &ViewContext<'_>,
    ) -> Result<PreparedPct, Box<ServiceReply>> {
        let unavailable = || Box::new(self.pct_unavailable(session, verb));
        let resolved = match resolve_pct(&self.ledger, &self.cas, input, &reader.scope, anchor, registry, context) {
            Ok(Projected::Visible(resolved)) => resolved, Ok(_) => return Err(unavailable()),
            Err(error) => return Err(Box::new(self.reply_refusal_for(Some(session), Some("CELL-REG"), verb,
                error.refusal_code().unwrap_or(201), "PctComputationUnavailable", &error.to_string(),
                ExitCode::DomainLaw, vec![]))),
        };
        let undecidable = resolved.view.arithmetic().disposition() == PctDisposition::Undecidable;
        let data = crate::pct_wire::pct_data(input, &resolved, context).ok_or_else(unavailable)?;
        if json::encode_object(&data).map_or(true, |bytes| bytes.len() > MAX_REPLY_BYTES) {
            return Err(Box::new(self.reply_refusal_for(Some(session), Some("CELL-REG"), verb,
                201, "PctViewTooLarge", "The complete PCT legal and filing evidence exceeds the bounded response size.",
                ExitCode::DomainLaw, vec![])));
        }
        Ok(PreparedPct { data, restrictions: resolved.restrictions, undecidable })
    }

    fn pct_reply(&self, session: &VerifiedSession, verb: &str, prepared: PreparedPct, require_complete: bool) -> ServiceReply {
        if require_complete && prepared.undecidable {
            let mut reply = self.reply_refusal_for(Some(session), Some("CELL-REG"), verb, 270, "FilingIncomplete",
                "PCT is undecidable at this cut; missing inputs, zero denominators and exact threshold ties remain explicit.",
                ExitCode::DomainLaw, vec![]);
            let anchor = prepared.data.get("input_anchor").and_then(JsonValue::as_str).map(str::to_owned);
            let mut data = reply.envelope.data().clone(); data.extend(prepared.data);
            reply.envelope = rebuild(&reply.envelope, anchor.as_deref(), data);
            reply
        } else {
            self.reply_ok(verb, prepared.data.get("input_anchor").and_then(JsonValue::as_str).map(str::to_owned),
                prepared.data, "PCT diagnostic computed from retained eTariff rates and filed Page 700 line 9 totals; screen-only.".into())
        }
    }

    pub(crate) fn pct_unavailable(&self, session: &VerifiedSession, verb: &str) -> ServiceReply {
        self.reply_refusal_for(Some(session), Some("CELL-REG"), verb, 270, "FilingIncomplete",
            "The declared PCT movement and its legal, filing or source evidence are unavailable at this cut under current disclosure policy.",
            ExitCode::DomainLaw, vec![])
    }

    /// Recompute the original declaration and both native cuts under current
    /// rights before authorizing any archived screen or evidence bytes.
    pub(crate) fn reproject_pct_archive(
        &self, session: &VerifiedSession, data: &BTreeMap<String, JsonValue>, archive: &[u8],
        declaration: Option<&[u8]>,
    ) -> Option<BTreeMap<String, JsonValue>> {
        if data.get("source_evidence_schema")?.as_str()? != SOURCE_SCHEMA { return None; }
        let cid = data.get("company_id")?.as_str()?;
        let year = i32::try_from(json_u64(data.get("year")?)?).ok()?;
        let movement = data.get("movement_id")?.as_str()?;
        let anchor = self.anchor_at(data.get("input_anchor")?.as_str()?)?;
        self.with_filing_read_context(session, "ratebase.screen", |registry, reader, context, _, _| {
            let retained = declaration.map(decode_pct_input).transpose().ok()?;
            let input = retained.as_ref().or_else(|| self.configured_pct_input(reader, cid, year, movement))?;
            if input.spec.scope != reader.scope || input.spec.movement.carrier != cid
                || input.spec.index_year != year || input.spec.id.as_str() != movement
                || input.fingerprint().ok()?.to_hex() != data.get("declaration_digest")?.as_str()? { return None; }
            let prepared = self.prepare_pct(session, "ratebase.screen", input, anchor, registry, reader, context).ok()?;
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
        next_actions: envelope.next_actions().to_vec() }).expect("preserve a valid source-backed PCT envelope")
}
