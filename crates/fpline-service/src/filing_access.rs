//! Session-bound access to immutable, source-extracted FilingFacts.
//!
//! The service owner installs the unit registry and current disclosure policy.
//! RPC arguments never appoint an issuer, grant a source right, select a
//! principal, or move the disclosure clock back to a historical filing cut.

use std::collections::BTreeMap;

use fpline_claim::{
    ClaimError, DisclosureForm, DisclosurePolicy, DisclosureUse, DisclosureVenue, FilingDecisionScope, FilingFactId,
    Label, Projected, Recipient, RecordError, ScopeId, SourceRestrictions, ViewContext, ViewerContext,
    project_filing_calculation,
};
use fpline_envelope::{ExitCode, JsonValue};
use fpline_ledger::ContextId;
use fpline_time::Instant;
use fpline_units::Registry;

use crate::daemon::{ServiceNode, ServiceReply};
use crate::cos_compute::{Page700InputSet, Page700MappingSelector};
use crate::ror_compute::{ReturnPopulationInput, ReturnPopulationSelector};
use crate::fuel_inputs::CrossScheduleInput;
use crate::keystone_inputs::KeystoneInput;
use crate::pct_inputs::PctInput;
use crate::rev_cos_inputs::RevCosInput;
use crate::ceiling_inputs::CeilingInput;
use crate::filing_store::{FilingStoreError, StoredFilingView, read_fact};
use crate::session::{ServiceRoleCap, VerifiedSession};

/// Metadata preflight only. Every consumer must still project the actual inputs
/// under the current read context before opening their material.
pub(crate) fn permitted(scope: &FilingDecisionScope, restrictions: &SourceRestrictions, context: &ViewContext<'_>) -> bool {
    matches!(project_filing_calculation(&scope.world, &[], &[restrictions], &Label::public(), context,
        || Ok::<(), RecordError>(())), Ok(Projected::Visible(Ok(()))))
}

pub(crate) fn withheld<T, E>(value: &Result<Projected<T>, E>) -> bool {
    matches!(value, Ok(Projected::NotFound | Projected::Redacted { .. }))
}

/// One owner-resolved use for an authenticated service principal. This is
/// configuration, never a user-supplied claim that a source permits disclosure.
#[derive(Clone, Debug)]
pub struct FilingReader {
    /// Original decider and frozen observation policy, resolved by the owner.
    pub scope: FilingDecisionScope,
    pub purpose: ScopeId,
    pub usage: DisclosureUse,
}

/// Current runtime policy. Reinstall it after reopening the node; archived
/// policy snapshots cannot silently reauthorize a read after revocation.
pub struct FilingReadConfig {
    registry: Registry,
    policy: DisclosurePolicy,
    readers: BTreeMap<ScopeId, FilingReader>,
    page700_inputs: Vec<Page700InputSet>,
    page700_mappings: Vec<Page700MappingSelector>,
    return_populations: Vec<ReturnPopulationInput>,
    return_mappings: Vec<ReturnPopulationSelector>,
    cross_schedule_inputs: Vec<CrossScheduleInput>,
    keystone_inputs: Vec<KeystoneInput>,
    pct_inputs: Vec<PctInput>,
    rev_cos_inputs: Vec<RevCosInput>,
    ceiling_inputs: Vec<CeilingInput>,
    pub(crate) census_panels: Vec<crate::census_capture::Page520KnownAnswer>,
    #[cfg(feature = "m1")]
    pub(crate) tariff_captures: BTreeMap<(ScopeId, ScopeId), crate::tariff_capture::Input>,
    workpaper_inputs: Vec<crate::workpaper_capture::WorkpaperKnownAnswer>,
    notice_inputs: Vec<crate::notice_inputs::NoticeInput>,
    index_known_answers: Vec<crate::index_capture::IndexKnownAnswer>,
    notice_history_known_answers: Vec<crate::notice_history_capture::NoticeHistoryKnownAnswer>,
    forecast_filing_sources: Vec<crate::forecast_filing::FilingForecastSource>,
    forecast_wngsr_sources: Vec<crate::forecast_wngsr::WngsrForecastSource>,
}

impl FilingReadConfig {
    pub(crate) fn registry(&self) -> &Registry { &self.registry }

    pub fn new(
        registry: Registry,
        policy: DisclosurePolicy,
        readers: BTreeMap<ScopeId, FilingReader>,
    ) -> Result<Self, &'static str> {
        if readers.len() > 1024 {
            return Err("filing reader configuration exceeds its principal bound");
        }
        if readers.values().any(|reader| {
            reader.scope.context.as_str() != ContextId::CellFil.as_str()
                || reader.scope.observation_policy == fpline_core::Digest::from_bytes([0; 32])
                || reader.usage.form != DisclosureForm::TypedValue
                || !matches!(reader.usage.venue, DisclosureVenue::Internal(_))
        }) {
            return Err("filing get requires a frozen CELL-FIL scope and internal typed-value disclosure use");
        }
        Ok(Self { registry, policy, readers, page700_inputs: Vec::new(), page700_mappings: Vec::new(),
            return_populations: Vec::new(), return_mappings: Vec::new(), cross_schedule_inputs: Vec::new(),
            keystone_inputs: Vec::new(), pct_inputs: Vec::new(), rev_cos_inputs: Vec::new(),
            ceiling_inputs: Vec::new(),
            census_panels: Vec::new(), workpaper_inputs: Vec::new(), notice_inputs: Vec::new(),
            #[cfg(feature = "m1")]
            tariff_captures: BTreeMap::new(),
            index_known_answers: Vec::new(), notice_history_known_answers: Vec::new(),
            forecast_filing_sources: Vec::new(), forecast_wngsr_sources: Vec::new() })
    }

    /// Install trusted, cut-specific Page 700 mappings and source selectors.
    /// This owner API grants no source rights and accepts no calculated amount.
    pub fn with_page700_inputs(mut self, inputs: Vec<Page700InputSet>) -> Result<Self, &'static str> {
        crate::cos_compute::validate_input_sets(&inputs, &self.readers)?;
        crate::cos_compute::validate_mapping_selectors(&self.page700_mappings, &inputs, &self.readers)?;
        self.page700_inputs = inputs;
        Ok(self)
    }

    /// Select previously admitted, source-bound Page 700 mappings. Each call
    /// resolves their actual cells at the requested retained anchor; installing
    /// a selector supplies neither monetary values nor disclosure permission.
    pub fn with_page700_mappings(mut self, mappings: Vec<Page700MappingSelector>) -> Result<Self, &'static str> {
        crate::cos_compute::validate_mapping_selectors(&mappings, &self.page700_inputs, &self.readers)?;
        self.page700_mappings = mappings;
        Ok(self)
    }

    /// Install explicit owner-admitted gas-return construction cards and the
    /// complete cohort at each operational cut. Actual operands are selected
    /// from retained filing authority; this grants no source or archive right.
    pub fn with_return_populations(mut self, populations: Vec<ReturnPopulationInput>) -> Result<Self, &'static str> {
        crate::ror_compute::validate_return_populations(&populations, &self.readers)?;
        crate::ror_compute::validate_return_mappings(&self.return_mappings, &populations, &self.readers)?;
        self.return_populations = populations;
        Ok(self)
    }

    pub(crate) fn return_populations(&self) -> &[ReturnPopulationInput] { &self.return_populations }

    /// Select previously admitted complete annual return populations. Their
    /// captured declarations and actual source authority are recovered for
    /// each retained cut, including after reopening the service.
    pub fn with_return_mappings(mut self, mappings: Vec<ReturnPopulationSelector>) -> Result<Self, &'static str> {
        crate::ror_compute::validate_return_mappings(&mappings, &self.return_populations, &self.readers)?;
        self.return_mappings = mappings;
        Ok(self)
    }

    pub(crate) fn return_mappings(&self) -> &[ReturnPopulationSelector] { &self.return_mappings }

    /// Install bounded source-owner interpretations for gas cross-schedule
    /// comparisons. Every mapping, tolerance and operand remains bound to
    /// verified captures; this configuration supplies no numeric values.
    pub fn with_cross_schedule_inputs(mut self, inputs: Vec<CrossScheduleInput>) -> Result<Self, &'static str> {
        crate::fuel_inputs::validate_cross_schedule_inputs(&inputs, &self.readers)?;
        self.cross_schedule_inputs = inputs;
        Ok(self)
    }

    pub(crate) fn cross_schedule_inputs(&self) -> &[CrossScheduleInput] { &self.cross_schedule_inputs }

    /// Install source-only declarations for the fixed 2020–2025 Keystone panel.
    /// The original owner scope has one unambiguous declaration. Values and
    /// filing selections are recovered at the requested cut under current rights.
    pub fn with_keystone_inputs(mut self, inputs: Vec<KeystoneInput>) -> Result<Self, &'static str> {
        crate::keystone_inputs::validate_keystone_inputs(&inputs, &self.readers)?;
        self.keystone_inputs = inputs;
        Ok(self)
    }

    pub(crate) fn keystone_inputs(&self) -> &[KeystoneInput] { &self.keystone_inputs }

    /// Install exact movement declarations with retained eTariff token and
    /// Page 700 selectors. Rates and totals are recovered at the served anchor.
    pub fn with_pct_inputs(mut self, inputs: Vec<PctInput>) -> Result<Self, &'static str> {
        crate::pct_inputs::validate_pct_inputs(&inputs, &self.readers)?;
        self.pct_inputs = inputs;
        Ok(self)
    }

    /// Select complete captured Page 520 panels. The source files, filing facts
    /// and all permissions are rechecked independently at each requested cut.
    pub fn with_page520_panels(mut self, panels: Vec<crate::census_capture::Page520KnownAnswer>) -> Result<Self, &'static str> {
        if panels.len() > 64 || panels.iter().enumerate().any(|(index, panel)|
            !self.readers.values().any(|reader| reader.scope == panel.scope)
            || panels[..index].iter().any(|prior| prior.scope == panel.scope)) {
            return Err("Page 520 requires a single configured panel per authorized decision scope");
        }
        self.census_panels = panels;
        Ok(self)
    }

    pub(crate) fn pct_inputs(&self) -> &[PctInput] { &self.pct_inputs }

    /// Install source-only carrier-year revenue/COS declarations and their
    /// captured known-basis interpretations. Values, clauses and authority
    /// selections are recovered at the served anchor under current permissions.
    pub fn with_rev_cos_inputs(mut self, inputs: Vec<RevCosInput>) -> Result<Self, &'static str> {
        crate::rev_cos_inputs::validate_rev_cos_inputs(&inputs, &self.readers)?;
        self.rev_cos_inputs = inputs;
        Ok(self)
    }

    pub(crate) fn rev_cos_inputs(&self) -> &[RevCosInput] { &self.rev_cos_inputs }

    /// Install exact movement interpretations and retained notice/BLS source
    /// selectors. Rates, basis clauses and the matched notice multiplier are
    /// recovered at the requested anchor under current disclosure permissions.
    pub fn with_ceiling_inputs(mut self, inputs: Vec<CeilingInput>) -> Result<Self, &'static str> {
        crate::ceiling_inputs::validate_ceiling_inputs(&inputs, &self.readers)?;
        self.ceiling_inputs = inputs;
        Ok(self)
    }

    pub(crate) fn ceiling_inputs(&self) -> &[CeilingInput] { &self.ceiling_inputs }

    /// Install captured RM26-6 workpapers and independent comparison inputs.
    /// Each original decision scope has at most one fixed input per review.
    /// Installing these handles grants no source rights and does not qualify
    /// an extracted report as a verified physical workbook reproduction.
    pub fn with_workpaper_inputs(
        mut self,
        inputs: Vec<crate::workpaper_capture::WorkpaperKnownAnswer>,
    ) -> Result<Self, &'static str> {
        if inputs.len() > 128 || inputs.iter().enumerate().any(|(index, input)| {
            !self.readers.values().any(|reader| reader.scope == input.scope)
                || inputs[..index].iter().any(|prior| {
                    prior.scope == input.scope && prior.review == input.review
                })
        }) {
            return Err("RM26-6 requires a single captured input per review and authorized decision scope");
        }
        self.workpaper_inputs = inputs;
        Ok(self)
    }

    pub(crate) fn workpaper_inputs(&self) -> &[crate::workpaper_capture::WorkpaperKnownAnswer] {
        &self.workpaper_inputs
    }

    /// Install captured annual notice and BLS interpretations for independent
    /// multiplier replay. Every request resolves their retained legal authority
    /// and current source permissions; installation supplies no numeric answer.
    pub fn with_notice_inputs(
        mut self,
        inputs: Vec<crate::notice_inputs::NoticeInput>,
    ) -> Result<Self, &'static str> {
        crate::notice_known_answer::validate_notice_known_answers(&inputs, &self.readers)?;
        self.notice_inputs = inputs;
        Ok(self)
    }

    pub(crate) fn notice_inputs(&self) -> &[crate::notice_inputs::NoticeInput] {
        &self.notice_inputs
    }

    /// Select one independently captured annual comparison per reader and
    /// index year. The expected cohort must name the installed ceiling and PCT
    /// declarations exactly; comparison does not qualify the historical suite.
    pub fn with_index_known_answers(
        mut self,
        inputs: Vec<crate::index_capture::IndexKnownAnswer>,
    ) -> Result<Self, &'static str> {
        if inputs.len() > 128 || inputs.iter().enumerate().any(|(index, input)| {
            !self.readers.values().any(|reader| reader.scope == input.scope)
                || inputs[..index].iter().any(|prior| {
                    prior.scope == input.scope && prior.index_year == input.index_year
                })
        }) {
            return Err("annual index comparison requires one captured oracle per index year and authorized decision scope");
        }
        self.index_known_answers = inputs;
        Ok(self)
    }

    pub(crate) fn index_known_answers(&self) -> &[crate::index_capture::IndexKnownAnswer] {
        &self.index_known_answers
    }

    /// Install the independently captured fourteen-version notice roster.
    /// Every comparison recovers its exact legal and monthly source selections
    /// at retained cuts under current rights. Configuration grants no source
    /// permission and supplies no calculated multiplier or gate qualification.
    pub fn with_notice_history_known_answers(
        mut self,
        inputs: Vec<crate::notice_history_capture::NoticeHistoryKnownAnswer>,
    ) -> Result<Self, &'static str> {
        if inputs.len() > 128 || inputs.iter().enumerate().any(|(index, input)| {
            !self.readers.values().any(|reader| reader.scope == input.scope)
                || inputs[..index].iter().any(|prior| prior.scope == input.scope)
        }) {
            return Err("historical notice comparison requires one captured roster per authorized decision scope");
        }
        self.notice_history_known_answers = inputs;
        Ok(self)
    }

    pub(crate) fn notice_history_known_answers(&self) -> &[crate::notice_history_capture::NoticeHistoryKnownAnswer] {
        &self.notice_history_known_answers
    }

    /// Freeze source selectors for filed forecast outcomes before publication.
    /// Verification resolves the actual original filing at the requested cut
    /// under current disclosure rights and the independently enrolled time log.
    pub fn with_forecast_filing_sources(
        mut self,
        sources: Vec<crate::forecast_filing::FilingForecastSource>,
    ) -> Result<Self, &'static str> {
        crate::forecast_filing::validate_sources(&sources, &self.readers)?;
        self.forecast_filing_sources = sources;
        Ok(self)
    }

    pub(crate) fn forecast_filing_sources(&self) -> &[crate::forecast_filing::FilingForecastSource] {
        &self.forecast_filing_sources
    }

    /// Freeze WNGSR weekly net-change selectors. Original-release evidence is
    /// obtained from admitted source captures at resolution, never from these
    /// selectors or an outcome supplied by a forecast caller.
    pub fn with_forecast_wngsr_sources(
        mut self,
        sources: Vec<crate::forecast_wngsr::WngsrForecastSource>,
    ) -> Result<Self, &'static str> {
        crate::forecast_wngsr::validate_sources(&sources, &self.readers)?;
        self.forecast_wngsr_sources = sources;
        Ok(self)
    }

    pub(crate) fn forecast_wngsr_sources(&self) -> &[crate::forecast_wngsr::WngsrForecastSource] {
        &self.forecast_wngsr_sources
    }

    /// Only bind a registration to the current principal's own declarations.
    /// The registration path must not disclose another reader's schedule.
    pub(crate) fn forecast_sources_for(&self, principal: &str, question: &str, respondent: &str)
        -> Vec<&crate::forecast_filing::FilingForecastSource> {
        let Some(reader) = ScopeId::parse(principal).ok().and_then(|id| self.readers.get(&id))
            else { return Vec::new(); };
        self.forecast_filing_sources.iter().filter(|source| source.scope == reader.scope
            && source.question_id == question && source.respondent_id.as_str() == respondent).collect()
    }
}

/// Content-addressed source records have the canonical 256-bit `ff_` identity.
/// The older scalar projection route has independent, caller-assigned keys.
pub(crate) fn is_extracted_fact_id(id: &str) -> bool {
    id.strip_prefix("ff_").is_some_and(|digest| {
        digest.len() == 64
            && digest.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}

impl ServiceNode {
    /// Install an owner-resolved current policy, without changing the historic
    /// records. Every later read rechecks this policy at the current owner clock.
    pub fn configure_filing_reads(&mut self, config: FilingReadConfig) -> Result<(), &'static str> {
        if config.readers.values().any(|reader| &reader.scope.world != self.sessions.active_world()) {
            return Err("filing reader scope belongs to another world");
        }
        if let Some(previous) = &self.filing_reads {
            if config.policy.epoch() < previous.policy.epoch()
                || (config.policy.epoch() == previous.policy.epoch()
                    && config.policy.digest() != previous.policy.digest())
            {
                return Err("filing disclosure policy cannot roll back or change within an epoch");
            }
        }
        self.filing_reads = Some(config);
        Ok(())
    }

    pub(crate) fn handle_extracted_filing_get(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        id: &str,
    ) -> ServiceReply {
        let verb = "filing.get";
        // Authorization precedes lookup, including missing and hidden records.
        if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(verb, &error);
        }
        let allow_older = match args.get("allow_older_cut") {
            None | Some(JsonValue::Null) => false,
            Some(JsonValue::Bool(value)) => *value,
            _ => return self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                201, "InvalidFlag", "allow_older_cut must be a boolean.", ExitCode::Usage, vec![]),
        };
        let cut = match self.filing_read_cut(session, verb, args, allow_older) {
            Ok(cut) => cut,
            Err(reply) => return *reply,
        };
        let at_cut = |reply| self.filing_reply_at_cut(reply, &cut);
        let cap = cut.context_heads.get(ContextId::CellFil.as_str()).copied().unwrap_or(0);
        let vintage = match args.get("vintage") {
            None | Some(JsonValue::Null) => None,
            Some(JsonValue::String(value)) if value == "latest-at-cut" => None,
            Some(value) => match crate::daemon::json_u64(value) {
                Some(seq) if seq > 0 => Some(seq),
                _ => return at_cut(self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                    201, "InvalidVintage", "vintage must be a positive CELL-FIL sequence or latest-at-cut.",
                    ExitCode::Usage, vec![])),
            },
        };
        if vintage.is_some_and(|seq| seq > cap) {
            return at_cut(self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                208, "AvailabilityLookahead", "The requested CELL-FIL sequence is later than the served cut.",
                ExitCode::DomainLaw, vec![]));
        }
        match self.read_extracted_filing_at(session, id, &cut.anchor_id, vintage, None, verb) {
            Ok(Projected::Visible(view)) => {
                let config = self.filing_reads.as_ref().expect("verified current filing configuration");
                let data = crate::filing_wire::filing_view(&view, config.policy.epoch(), config.policy.digest());
                if fpline_envelope::json::encode_object(&data).map_or(true, |encoded| encoded.len() > 768 * 1024) {
                    return at_cut(self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                        201, "FilingViewTooLarge", "The complete filing view exceeds the bounded response size.",
                        ExitCode::DomainLaw, vec![]));
                }
                at_cut(self.reply_ok(verb, Some(cut.anchor_id.clone()), data,
                    format!("source-extracted filing fact {} at CELL-FIL sequence {}", view.fact.id().as_str(), view.committed.seq)))
            }
            Ok(Projected::Redacted { digest, lane }) => {
                let data = BTreeMap::from([
                    ("visibility".into(), JsonValue::string("redacted")),
                    ("digest".into(), JsonValue::string(digest.to_hex())),
                    ("lane".into(), JsonValue::string(lane.to_hex())),
                ]);
                at_cut(self.reply_ok(verb, Some(cut.anchor_id.clone()), data, "filing content is restricted".into()))
            }
            Ok(Projected::NotFound) => {
                at_cut(self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
                    201, "FactNotFound", "Requested filing fact was not found or is not visible at the served cut and vintage.",
                    ExitCode::DomainLaw, vec![]))
            }
            Err(reply) => at_cut(*reply),
        }
    }

    /// Internal source consumer entry point. The selected knowledge cut does
    /// not select a historical rights policy or a caller-supplied clock.
    pub(crate) fn read_extracted_filing_at(
        &self,
        session: &VerifiedSession,
        id: &str,
        anchor_id: &str,
        vintage: Option<u64>,
        decided_at: Option<Instant>,
        verb: &str,
    ) -> Result<Projected<StoredFilingView>, Box<ServiceReply>> {
        self.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
            let refuse = |code, title, message, exit| Box::new(self.reply_refusal_for(
                Some(session), Some("CELL-FIL"), verb, code, title, message, exit, vec![],
            ));
            let parsed = FilingFactId::parse(id).map_err(|_| refuse(
                201, "InvalidFactId", "A canonical content-addressed filing identifier is required.", ExitCode::Usage,
            ))?;
            let anchor = self.anchor_at(anchor_id).ok_or_else(|| refuse(
                201, "UnknownAnchor", "The requested filing authority cut is unavailable.", ExitCode::DomainLaw,
            ))?;
            read_fact(&self.ledger, &self.cas, &reader.scope, &parsed, anchor, vintage, decided_at, registry, context)
                .map_err(|error| match error {
                    FilingStoreError::Claim(ClaimError::Refused(refusal)) => {
                        let exit = if refusal.code.exit_code() == 7 { ExitCode::Authorization } else { ExitCode::DomainLaw };
                        refuse(refusal.code.number(), refusal.code.title(), "Current filing disclosure policy refuses this read.", exit)
                    }
                    FilingStoreError::Query(error) => refuse(error.refusal_code().unwrap_or(201),
                        "FilingSelectionUnavailable", "The requested fact is not an eligible operational selection at this decision cut.",
                        ExitCode::DomainLaw),
                    _ => refuse(542, "FilingEvidenceUnavailable",
                        "The retained filing evidence could not be verified under the current registry and disclosure policy.", ExitCode::Degraded),
                })
        })?
    }

    /// Resolve one current owner clock and disclosure snapshot for an entire
    /// calculation. A historical knowledge cut never changes this viewer time.
    pub(crate) fn with_filing_read_context<T>(
        &self,
        session: &VerifiedSession,
        verb: &str,
        use_context: impl FnOnce(&Registry, &FilingReader, &ViewContext<'_>, &[Page700InputSet], &[Page700MappingSelector]) -> T,
    ) -> Result<T, Box<ServiceReply>> {
        if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return Err(Box::new(self.reply_auth_err(verb, &error)));
        }
        let refuse = |code, title, message, exit| Box::new(self.reply_refusal_for(
            Some(session), Some("CELL-FIL"), verb, code, title, message, exit, vec![],
        ));
        let Some(config) = &self.filing_reads else {
            return Err(refuse(270, "FilingIncomplete",
                "The service owner has not installed the current filing registry and disclosure policy.", ExitCode::DomainLaw));
        };
        let unavailable = || refuse(306, "RoleNotHeld",
            "This authenticated principal has no owner-configured filing disclosure use.", ExitCode::Authorization);
        let principal = ScopeId::parse(&session.principal_id).map_err(|_| unavailable())?;
        let reader = config.readers.get(&principal).ok_or_else(unavailable)?;
        let time = self.observe_record_time().map_err(|_| refuse(
            542, "ClockUnavailable", "Current disclosure time is unavailable.", ExitCode::Degraded,
        ))?.observed_at();
        let viewer = ViewerContext::from_resolved(
            session.world.clone(), Recipient::Principal(principal), reader.purpose.clone(), time,
        );
        let context = ViewContext { viewer: &viewer, policy: &config.policy, usage: &reader.usage };
        Ok(use_context(&config.registry, reader, &context, &config.page700_inputs, &config.page700_mappings))
    }
}
