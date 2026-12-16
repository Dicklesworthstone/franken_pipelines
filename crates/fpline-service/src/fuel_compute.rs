//! Authenticated cross-schedule fuel screens and guarded evidence archives.
use std::collections::BTreeMap;

use fpline_claim::{Existence, GuardedOutput, Projected, SourceRestrictions, ViewContext, guard};
use fpline_core::hash::hash;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ledger::Anchor;
use fpline_regscreen::cross_schedule_fuel::CerComparison;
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
    /// Resolve one reader's installed mapping. Never choose an arbitrary year
    /// or a same-named system belonging to a different filing respondent.
    pub(crate) fn handle_survey_coverage_show(
        &self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        const VERB: &str = "survey.coverage.show";
        let invalid = |why| self.reply_refusal_for(Some(session), Some("CELL-FIL"), VERB,
            201, "InvalidCoverageSelector", why, ExitCode::Usage, vec![]);
        if args.keys().any(|k| !matches!(k.as_str(), "system" | "company_id" | "year" | "as_of")) {
            return invalid("Select a system, optional FERC CID, case year and retained anchor. Values and grants come from the filing authority.");
        }
        let Some(system) = args.get("system").and_then(JsonValue::as_str)
            .filter(|s| fpline_claim::ScopeId::parse(s).is_ok()) else {
            return invalid("A canonical system identifier is required.");
        };
        let cid = match args.get("company_id") {
            None => None,
            Some(JsonValue::String(v)) if crate::domain_verbs::is_cid(v) => Some(v.as_str()),
            _ => return invalid("Use a six-digit FERC CID prefixed by C."),
        };
        let year = match args.get("year") {
            None => None,
            Some(value @ JsonValue::Number(_)) => match json_u64(value) {
                Some(n @ 1900..=9998) => Some(n as i32),
                _ => return invalid("The filing case year must be in 1900 through 9998."),
            },
            _ => return invalid("Use an integer filing case year."),
        };
        if let Err(error) = self.sessions.require_role(session, crate::session::ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(VERB, &error);
        }
        let cut = match self.filing_read_cut(session, VERB, args, false) {
            Ok(cut) => cut, Err(reply) => return *reply,
        };
        // The same refusal covers a missing mapping, an ambiguous selection
        // and a hidden panel. Never disclose matching IDs or their count.
        let unavailable = || self.reply_refusal_for(Some(session), Some("CELL-FIL"), VERB,
            270, "FilingIncomplete",
            "No unique readable coverage panel at this cut. Check the system, company ID, filing case year and current grants.",
            ExitCode::DomainLaw, vec![]);
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else { return unavailable() };
        let result = self.with_filing_read_context(session, VERB, |registry, reader, context, _, _| {
            let Some(config) = &self.filing_reads else { return unavailable() };
            let mut matches = config.cross_schedule_inputs().iter()
                .filter(|input| input.snapshot.decision == reader.scope)
                .flat_map(|input| input.cer_inputs().keys().map(move |key| (input, key)))
                .filter(|(_, key)| key.system.as_str() == system
                    && cid.is_none_or(|v| v == key.cid.as_str()) && year.is_none_or(|v| v == key.year));
            let Some((input, key)) = matches.next() else { return unavailable() };
            if matches.next().is_some() { return unavailable(); }
            let resolved = match resolve_cross_schedule(
                &self.ledger, &self.cas, input, &reader.scope, anchor, registry, context,
            ) {
                Ok(Projected::Visible(value)) => value,
                Ok(_) => return unavailable(),
                Err(error) => return self.reply_refusal_for(Some(session), Some("CELL-FIL"), VERB,
                    error.refusal_code().unwrap_or(270), "CoverageUnavailable",
                    "The retained inputs cannot support a coverage calculation at this cut.",
                    ExitCode::DomainLaw, vec![]),
            };
            let Some(case) = resolved.view.cases.get(key) else { return unavailable() };
            let view = match &case.cer_comparison {
                CerComparison::Compared(view) => view,
                CerComparison::NoMatchedSeries => return unavailable(),
                CerComparison::Refused(error) => return self.reply_refusal_for(Some(session),
                    Some("CELL-FIL"), VERB, error.refusal_code().unwrap_or(270), "CoverageUnavailable",
                    "The selected boundary series cannot be compared to the filing panel.", ExitCode::DomainLaw, vec![]),
            };
            let Some((data, summary)) = crate::fuel_cer_wire::coverage_data(
                input, key, &resolved, context,
            ) else { return unavailable() };
            if json::encode_object(&data).map_or(true, |bytes| bytes.len() > MAX_REPLY_BYTES) {
                return self.reply_refusal_for(Some(session), Some("CELL-FIL"), VERB,
                    201, "CoverageViewTooLarge", "The complete coverage panel exceeds the response bound.",
                    ExitCode::DomainLaw, vec![]);
            }
            if view.coverage.state() == fpline_claim::boundary_coverage::BoundaryState::Failed {
                return self.reply_refusal_for(Some(session), Some("CELL-FIL"), VERB,
                    254, "BoundaryCoverageBelowRule", &summary, ExitCode::DomainLaw, vec![])
                    .with_screen_inputs(data);
            }
            self.reply_ok(VERB, Some(cut.anchor_id.clone()), data, summary)
        });
        result.unwrap_or_else(|reply| *reply).at_screen_cut(&cut.anchor_id)
    }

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
        let Some(cid) = args.get("company_id").and_then(JsonValue::as_str).filter(|cid| crate::domain_verbs::is_cid(cid))
            else { return invalid("company_id must be a canonical six-digit FERC CID."); };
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
        match result {
            Ok(Ok(reply)) => reply, Ok(Err(reply)) | Err(reply) => *reply,
        }.at_screen_cut(&cut.anchor_id)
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
            let reply = self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, code,
                if code == 270 { "FilingIncomplete" } else { "FuelComparisonRefused" },
                "The declared source comparisons include missing or incompatible inputs; inspect the retained per-comparison dispositions.",
                ExitCode::DomainLaw, vec![]);
            reply.with_screen_inputs(prepared.data)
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


#[path = "screen_declaration.rs"]
pub(crate) mod declaration;
