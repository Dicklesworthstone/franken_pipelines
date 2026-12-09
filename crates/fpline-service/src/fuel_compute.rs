//! Authenticated cross-schedule fuel screens and guarded evidence archives.
use std::collections::BTreeMap;

use fpline_claim::{Existence, GuardedOutput, Projected, SourceRestrictions, ViewContext, guard};
use fpline_core::hash::hash;
use fpline_envelope::{Envelope, EnvelopeSpec, ExitCode, JsonValue, json};
use fpline_ledger::Anchor;
use fpline_units::Registry;

use crate::daemon::{ServiceNode, ServiceReply, json_u64};
use crate::filing_access::FilingReader;
use crate::fuel_inputs::{CrossScheduleInput, decode_cross_schedule_input, resolve_cross_schedule};
use crate::session::VerifiedSession;

pub(crate) const SOURCE_SCHEMA: &str = "fpline.cross-schedule-fuel-source/1";
const MAX_REPLY_BYTES: usize = 768 * 1024;

struct PreparedFuel {
    data: BTreeMap<String, JsonValue>,
    restrictions: SourceRestrictions,
    refusal: Option<u16>,
}

impl ServiceNode {
    pub(crate) fn run_cross_schedule_fuel_screen(
        &self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str,
    ) -> ServiceReply {
        let invalid = |message| self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
            201, "InvalidFuelInputs", message, ExitCode::Usage, vec![]);
        if args.keys().any(|key| !matches!(key.as_str(), "recipe" | "company_id" | "year"
            | "as_of" | "vintage" | "allow_older_cut" | "draft_note" | "record_screen"
            | "expect_anchor" | "purpose"))
        { return invalid("Cross-schedule screening accepts source selectors and reported-arithmetic purpose, not numeric operands or source grants."); }
        match args.get("purpose") {
            None | Some(JsonValue::Null) => {},
            Some(JsonValue::String(value)) if value == "reported-arithmetic" => {},
            Some(JsonValue::String(value)) if matches!(value.as_str(), "meter-bias" | "lauf-behavior" | "measurement-quality" | "physical-capacity" | "hydraulics") => {
                return self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                    104, "NonIdentifiable", "Reported cross-schedule numbers do not identify physical causes or pipeline capacity.",
                    ExitCode::DomainLaw, vec![]);
            },
            _ => return invalid("purpose must be reported-arithmetic."),
        }
        let Some(cid) = args.get("company_id").and_then(JsonValue::as_str).filter(|cid| {
            let bytes = cid.as_bytes();
            bytes.len() == 7 && bytes[0] == b'C' && bytes[1..].iter().all(u8::is_ascii_digit)
        }) else { return invalid("company_id must be a canonical six-digit FERC CID."); };
        let Some(year) = args.get("year").and_then(json_u64).filter(|year| (1900..=9998).contains(year))
            else { return invalid("year must be an annual reporting year from 1900 through 9998."); };
        match args.get("vintage") {
            None | Some(JsonValue::Null) => return self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                221, "VintageUnspecified", "Cross-schedule screening requires the explicit latest-at-cut vintage policy.",
                ExitCode::DomainLaw, vec![]),
            Some(JsonValue::String(value)) if value == "latest-at-cut" => {},
            _ => return invalid("vintage must be latest-at-cut for an operational fuel screen."),
        }
        let allow_older = match args.get("allow_older_cut") {
            None | Some(JsonValue::Null) => false, Some(JsonValue::Bool(value)) => *value,
            _ => return invalid("allow_older_cut must be a boolean."),
        };
        let cut = match self.filing_read_cut(session, verb, args, allow_older) {
            Ok(cut) => cut, Err(reply) => return *reply,
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else { return self.fuel_unavailable(session, verb); };
        let result = self.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
            let input = self.configured_fuel_input(reader, cid, year as i32)
                .ok_or_else(|| Box::new(self.fuel_unavailable(session, verb)))?;
            self.prepare_fuel(session, verb, input, anchor, registry, reader, context)
                .map(|prepared| self.fuel_reply(session, verb, prepared))
        });
        let mut reply = match result {
            Ok(Ok(reply)) => reply, Ok(Err(reply)) | Err(reply) => *reply,
        };
        reply.envelope = rebuild(&reply.envelope, Some(&cut.anchor_id), reply.envelope.data().clone());
        reply
    }

    pub(crate) fn configured_fuel_input(&self, reader: &FilingReader, cid: &str, year: i32) -> Option<&CrossScheduleInput> {
        self.filing_reads.as_ref()?.cross_schedule_inputs().iter().find(|input|
            input.snapshot.decision == reader.scope && input.snapshot.cases.first().is_some_and(|case|
                case.key.cid.as_str() == cid && case.key.year == year))
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_fuel(
        &self, session: &VerifiedSession, verb: &str, input: &CrossScheduleInput, anchor: &Anchor, registry: &Registry, reader: &FilingReader, context: &ViewContext<'_>,
    ) -> Result<PreparedFuel, Box<ServiceReply>> {
        let unavailable = || Box::new(self.fuel_unavailable(session, verb));
        let resolved = match resolve_cross_schedule(&self.ledger, &self.cas, input, &reader.scope, anchor, registry, context) {
            Ok(Projected::Visible(resolved)) => resolved,
            Ok(_) => return Err(unavailable()),
            Err(error) => return Err(Box::new(self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                error.refusal_code().unwrap_or(201), "FuelComputationUnavailable", &error.to_string(),
                ExitCode::DomainLaw, vec![]))),
        };
        let (data, refusal) = crate::fuel_wire::fuel_data(input, &resolved, context).ok_or_else(unavailable)?;
        if json::encode_object(&data).map_or(true, |bytes| bytes.len() > MAX_REPLY_BYTES) {
            return Err(Box::new(self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                201, "FuelViewTooLarge", "The complete cross-schedule evidence exceeds the bounded response size.",
                ExitCode::DomainLaw, vec![])));
        }
        Ok(PreparedFuel { data, restrictions: resolved.restrictions, refusal })
    }

    fn fuel_reply(&self, session: &VerifiedSession, verb: &str, prepared: PreparedFuel) -> ServiceReply {
        if let Some(code) = prepared.refusal {
            let mut reply = self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, code,
                if code == 270 { "FilingIncomplete" } else { "FuelComparisonRefused" },
                "The declared source comparisons include missing or incompatible inputs; inspect the retained per-comparison dispositions.",
                ExitCode::DomainLaw, vec![]);
            let anchor = prepared.data.get("input_anchor").and_then(JsonValue::as_str).map(str::to_owned);
            let mut data = reply.envelope.data().clone(); data.extend(prepared.data);
            reply.envelope = rebuild(&reply.envelope, anchor.as_deref(), data);
            reply
        } else {
            self.reply_ok(verb, prepared.data.get("input_anchor").and_then(JsonValue::as_str).map(str::to_owned),
                prepared.data, "Cross-schedule reported-arithmetic screen computed from retained filing evidence; screen-only.".into())
        }
    }

    pub(crate) fn fuel_unavailable(&self, session: &VerifiedSession, verb: &str) -> ServiceReply {
        self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 270, "FilingIncomplete",
            "The requested cross-schedule declaration and filing evidence are unavailable at this cut under current disclosure policy.",
            ExitCode::DomainLaw, vec![])
    }

    pub(crate) fn source_screen_unavailable(&self, session: &VerifiedSession, verb: &str, recipe: &str) -> ServiceReply {
        if recipe == "ror_interval" { self.return_unavailable(session, verb) }
        else if recipe == "keystone" { self.keystone_unavailable(session, verb) }
        else if recipe == "pct" { self.pct_unavailable(session, verb) }
        else if recipe == "rev_cos" { self.rev_cos_unavailable(session, verb) }
        else if recipe == "ceiling" { self.ceiling_unavailable(session, verb) }
        else { self.fuel_unavailable(session, verb) }
    }

    /// Recompute the original declared interpretation and cut under current
    /// source permissions, then authorize the complete screen/packet bytes.
    /// Newly registered screens retain the original owner declaration in CELL-SCR.
    pub(crate) fn reproject_cross_schedule_archive(
        &self, session: &VerifiedSession, data: &BTreeMap<String, JsonValue>, archive: &[u8],
        declaration: Option<&[u8]>,
    ) -> Option<BTreeMap<String, JsonValue>> {
        if data.get("source_evidence_schema")?.as_str()? != SOURCE_SCHEMA { return None; }
        let cid = data.get("company_id")?.as_str()?;
        let year = i32::try_from(json_u64(data.get("year")?)?).ok()?;
        let anchor = self.anchor_at(data.get("input_anchor")?.as_str()?)?;
        self.with_filing_read_context(session, "ratebase.screen", |registry, reader, context, _, _| {
            let retained = declaration.map(decode_cross_schedule_input).transpose().ok()?;
            let input = retained.as_ref().or_else(|| self.configured_fuel_input(reader, cid, year))?;
            if input.snapshot.decision != reader.scope || input.fingerprint().ok()?.to_hex() != data.get("declaration_digest")?.as_str()? {
                return None;
            }
            let prepared = self.prepare_fuel(session, "ratebase.screen", input, anchor, registry, reader, context).ok()?;
            if prepared.refusal.is_some()
                || prepared.data.get("declaration_digest") != data.get("declaration_digest")
                || prepared.data.get("calculation_digest") != data.get("calculation_digest")
            { return None; }
            let digest = hash(archive);
            let mut usage = context.usage.clone(); usage.form = fpline_claim::DisclosureForm::Artifact;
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

    pub(crate) fn reproject_source_screen_archive(
        &self, session: &VerifiedSession, data: &BTreeMap<String, JsonValue>, archive: &[u8],
        declaration: Option<&[u8]>,
    ) -> Option<BTreeMap<String, JsonValue>> {
        match data.get("recipe")?.as_str()? {
            "ror_interval" if declaration.is_none() => self.reproject_return_archive(session, data, archive),
            "cross_schedule_fuel" => self.reproject_cross_schedule_archive(session, data, archive, declaration),
            "keystone" => self.reproject_keystone_archive(session, data, archive, declaration),
            "pct" => self.reproject_pct_archive(session, data, archive, declaration),
            "rev_cos" => self.reproject_rev_cos_archive(session, data, archive, declaration),
            "ceiling" => self.reproject_ceiling_archive(session, data, archive, declaration),
            _ => None,
        }
    }
}

fn rebuild(envelope: &Envelope, anchor: Option<&str>, data: BTreeMap<String, JsonValue>) -> Envelope {
    Envelope::new(EnvelopeSpec { event: envelope.event(), verb: envelope.verb().to_owned(), anchor: anchor.map(str::to_owned),
        mode: envelope.mode(), data, certificate: None, warnings: vec![], refusal: envelope.refusal().cloned(),
        next_actions: envelope.next_actions().to_vec() }).expect("preserve a valid screen envelope")
}

#[path = "screen_declaration.rs"]
pub(crate) mod declaration;
