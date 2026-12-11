//! Authenticated source-backed Keystone screens and retained evidence replay.
use std::collections::BTreeMap;

use fpline_claim::{DisclosureForm, Existence, GuardedOutput, Projected, SourceRestrictions, ViewContext, guard};
use fpline_core::hash::hash;
use fpline_envelope::{Envelope, EnvelopeSpec, ExitCode, JsonValue, json};
use fpline_ledger::Anchor;
use fpline_units::Registry;

use crate::daemon::{ServiceNode, ServiceReply, json_u64};
use crate::filing_access::FilingReader;
use crate::keystone_inputs::{KeystoneInput, decode_keystone_input, resolve_keystone};
use crate::session::VerifiedSession;

pub(crate) const SOURCE_SCHEMA: &str = "fpline.keystone-source/1";
const MAX_REPLY_BYTES: usize = 768 * 1024;

#[path = "keystone_known_answer.rs"]
mod known_answer;

struct PreparedKeystone {
    data: BTreeMap<String, JsonValue>,
    restrictions: SourceRestrictions,
    refusal: Option<u16>,
}

impl ServiceNode {
    pub(crate) fn run_keystone_screen(
        &self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str,
    ) -> ServiceReply {
        let invalid = |message| self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
            201, "InvalidKeystoneInputs", message, ExitCode::Usage, vec![]);
        if let Some(JsonValue::Array(flows)) = args.get("cer_flows")
            && flows.iter().any(|row| row.get("year").is_some_and(|y| json_u64(y).is_none_or(|v| u32::try_from(v).is_err())))
        {
            return invalid("Keystone reconciliation accepts source selectors only; supplied cer_flows also contains an invalid year.");
        }
        if args.keys().any(|key| !matches!(key.as_str(), "recipe" | "company_id" | "year"
            | "as_of" | "vintage" | "allow_older_cut" | "draft_note" | "record_screen"
            | "expect_anchor" | "purpose"))
        { return invalid("Keystone reconciliation accepts source selectors; volumes, rows, source pins and grants come from retained owner declarations."); }
        if args.get("company_id").and_then(JsonValue::as_str) != Some("C001060") {
            return invalid("Keystone reconciliation requires company_id C001060.");
        }
        let Some(year) = args.get("year").and_then(json_u64).filter(|year| (2020..=2025).contains(year))
            else { return invalid("year must select a reporting year in the required 2020–2025 panel."); };
        match args.get("purpose") {
            None | Some(JsonValue::Null) => {},
            Some(JsonValue::String(value)) if value == "reported-arithmetic" => {},
            Some(JsonValue::String(value)) if matches!(value.as_str(), "meter-bias" | "lauf-behavior" | "measurement-quality" | "physical-capacity" | "hydraulics") => {
                return self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                    104, "NonIdentifiable", "Reconciled issuer volumes do not identify meter independence, hydraulic conditions or capacity.",
                    ExitCode::DomainLaw, vec![]);
            },
            _ => return invalid("purpose must be reported-arithmetic."),
        }
        match args.get("vintage") {
            None | Some(JsonValue::Null) => return self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                221, "VintageUnspecified", "Keystone reconciliation requires the explicit latest-at-cut vintage policy.",
                ExitCode::DomainLaw, vec![]),
            Some(JsonValue::String(value)) if value == "latest-at-cut" => {},
            _ => return invalid("vintage must be latest-at-cut for operational reconciliation."),
        }
        let allow_older = match args.get("allow_older_cut") {
            None | Some(JsonValue::Null) => false, Some(JsonValue::Bool(value)) => *value,
            _ => return invalid("allow_older_cut must be a boolean."),
        };
        let cut = match self.filing_read_cut(session, verb, args, allow_older) {
            Ok(cut) => cut, Err(reply) => return *reply,
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else { return self.keystone_unavailable(session, verb); };
        let prepared = self.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
            let input = self.configured_keystone_input(reader)
                .ok_or_else(|| Box::new(self.keystone_unavailable(session, verb)))?;
            self.prepare_keystone(session, verb, input, year as i32, anchor, registry, reader, context)
                .map(|prepared| self.keystone_reply(session, verb, prepared))
        });
        let mut reply = match prepared {
            Ok(Ok(reply)) => reply, Ok(Err(reply)) | Err(reply) => *reply,
        };
        reply.envelope = rebuild(&reply.envelope, Some(&cut.anchor_id), reply.envelope.data().clone());
        reply
    }

    pub(crate) fn configured_keystone_input(&self, reader: &FilingReader) -> Option<&KeystoneInput> {
        self.filing_reads.as_ref()?.keystone_inputs().iter().find(|input| input.spec.scope == reader.scope)
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_keystone(
        &self, session: &VerifiedSession, verb: &str, input: &KeystoneInput, year: i32, anchor: &Anchor,
        registry: &Registry, reader: &FilingReader, context: &ViewContext<'_>,
    ) -> Result<PreparedKeystone, Box<ServiceReply>> {
        let unavailable = || Box::new(self.keystone_unavailable(session, verb));
        let resolved = match resolve_keystone(&self.ledger, &self.cas, input, &reader.scope, anchor, registry, context) {
            Ok(Projected::Visible(resolved)) => resolved,
            Ok(_) => return Err(unavailable()),
            Err(error) => return Err(Box::new(self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                error.refusal_code().unwrap_or(201), "KeystoneComputationUnavailable", &error.to_string(),
                ExitCode::DomainLaw, vec![]))),
        };
        let (data, refusal) = crate::keystone_wire::keystone_data(input, &resolved, year, context)
            .ok_or_else(unavailable)?;
        if json::encode_object(&data).map_or(true, |bytes| bytes.len() > MAX_REPLY_BYTES) {
            return Err(Box::new(self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                201, "KeystoneViewTooLarge", "The complete six-year source evidence exceeds the bounded response size.",
                ExitCode::DomainLaw, vec![])));
        }
        Ok(PreparedKeystone { data, restrictions: resolved.restrictions, refusal })
    }

    fn keystone_reply(&self, session: &VerifiedSession, verb: &str, prepared: PreparedKeystone) -> ServiceReply {
        if let Some(code) = prepared.refusal {
            let mut reply = self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, code,
                if code == 270 { "FilingIncomplete" } else { "KeystoneComparisonRefused" },
                "The six-year reconciliation includes missing or incompatible inputs; inspect each retained annual disposition.",
                ExitCode::DomainLaw, vec![]);
            let anchor = prepared.data.get("input_anchor").and_then(JsonValue::as_str).map(str::to_owned);
            let mut data = reply.envelope.data().clone(); data.extend(prepared.data);
            reply.envelope = rebuild(&reply.envelope, anchor.as_deref(), data);
            reply
        } else {
            self.reply_ok(verb, prepared.data.get("input_anchor").and_then(JsonValue::as_str).map(str::to_owned),
                prepared.data, "Keystone six-year issuer reconciliation computed from retained monthly CER and Form 6 evidence; screen-only.".into())
        }
    }

    pub(crate) fn keystone_unavailable(&self, session: &VerifiedSession, verb: &str) -> ServiceReply {
        self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 270, "FilingIncomplete",
            "The declared Keystone panel and source evidence are unavailable at this cut under current disclosure policy.",
            ExitCode::DomainLaw, vec![])
    }

    /// The archived original cut and declaration are immutable. Current source
    /// policy is evaluated again before reading an archived screen or packet.
    pub(crate) fn reproject_keystone_archive(
        &self, session: &VerifiedSession, data: &BTreeMap<String, JsonValue>, archive: &[u8],
        declaration: Option<&[u8]>,
    ) -> Option<BTreeMap<String, JsonValue>> {
        if data.get("source_evidence_schema")?.as_str()? != SOURCE_SCHEMA
            || data.get("company_id")?.as_str()? != "C001060" { return None; }
        let year = i32::try_from(json_u64(data.get("year")?)?).ok()?;
        let anchor = self.anchor_at(data.get("input_anchor")?.as_str()?)?;
        self.with_filing_read_context(session, "ratebase.screen", |registry, reader, context, _, _| {
            let retained = declaration.map(decode_keystone_input).transpose().ok()?;
            let input = retained.as_ref().or_else(|| self.configured_keystone_input(reader))?;
            if input.spec.scope != reader.scope || input.fingerprint().ok()?.to_hex() != data.get("declaration_digest")?.as_str()? {
                return None;
            }
            let prepared = self.prepare_keystone(session, "ratebase.screen", input, year, anchor, registry, reader, context).ok()?;
            if prepared.refusal.is_some()
                || prepared.data.get("declaration_digest") != data.get("declaration_digest")
                || prepared.data.get("calculation_digest") != data.get("calculation_digest") { return None; }
            let digest = hash(archive);
            let mut usage = context.usage.clone(); usage.form = DisclosureForm::Artifact;
            for source in prepared.restrictions.rights.sources() {
                usage.sources.entry(*source).or_default().byte_objects.insert(digest);
            }
            let archive_context = ViewContext { viewer: context.viewer, policy: context.policy, usage: &usage };
            if !matches!(guard(Some(GuardedOutput {
                world: &reader.scope.world, label: &prepared.restrictions.label, rights: &prepared.restrictions.rights,
                existence: &Existence::ContentOnly, digest,
            }), &archive_context, || ()), Ok(Projected::Visible(()))) { return None; }
            Some(prepared.data)
        }).ok()?
    }
}

fn rebuild(envelope: &Envelope, anchor: Option<&str>, data: BTreeMap<String, JsonValue>) -> Envelope {
    Envelope::new(EnvelopeSpec {
        event: envelope.event(), verb: envelope.verb().to_owned(), anchor: anchor.map(str::to_owned),
        mode: envelope.mode(), data, certificate: None, warnings: vec![], refusal: envelope.refusal().cloned(),
        next_actions: envelope.next_actions().to_vec(),
    }).expect("preserve a valid source-backed reconciliation envelope")
}
