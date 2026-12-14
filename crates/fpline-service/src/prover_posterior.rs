//! Authenticated CLI composition for retained synthetic E0/E1 period measurements.
use std::collections::BTreeMap;

use fpline_claim::{ClaimError, DisclosureForm, DisclosurePolicy, DisclosureVenue, Projected,
    Recipient, ScopeId, ViewContext, ViewerContext};
use fpline_core::{Digest, WorldId};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_prover::reconciliation::{EvidenceLevel, FlowRole, ReconciliationPurpose, ResidualAssessment};
use fpline_registry::{DeterminismClass, Registry, RegistryKind, ToleranceKind};

use crate::{FilingReader, ServiceNode, ServiceReply, ServiceRoleCap, VerifiedSession};
use crate::prover_measurement::{PROVER_MEASUREMENT_FIELD, ProverMeasurementError,
    ProverMeasurementRead, ProverMeasurementView};

const VERB: &str = "prover.lauf-posterior.run";
const CELL: &str = "CELL-MEAS";

/// Current owner-installed authority and disclosure bindings. A CLI selector
/// cannot appoint an observation owner, grant source rights, or supply values.
pub struct ProverReadConfig {
    registry: Registry,
    policy: DisclosurePolicy,
    readers: BTreeMap<ScopeId, FilingReader>,
}
impl ProverReadConfig {
    pub fn new(registry: Registry, policy: DisclosurePolicy, readers: BTreeMap<ScopeId, FilingReader>)
        -> Result<Self, &'static str>
    {
        if readers.len() > 1024 || registry.kind() != RegistryKind::Tolerances {
            return Err("Prover requires a bounded reader roster and the tolerance registry");
        }
        let tolerance = registry.tolerance(fpline_prover::reconciliation::IDENTITY_TOLERANCE)
            .map_err(|_| "Prover exact balance tolerance is unavailable")?;
        if tolerance.kind != ToleranceKind::Absolute || tolerance.class != DeterminismClass::Exact
            || tolerance.value.numerator() != 0
        {
            return Err("Prover physical balance requires the registered exact zero tolerance");
        }
        let field = ScopeId::parse(PROVER_MEASUREMENT_FIELD).map_err(|_| "invalid Prover field")?;
        if readers.values().any(|reader| !matches!(&reader.scope.world, WorldId::Sim { .. })
            || reader.scope.context.as_str() != CELL
            || reader.scope.observation_policy == Digest::from_bytes([0; 32])
            || reader.usage.form != DisclosureForm::TypedValue
            || !matches!(&reader.usage.venue, DisclosureVenue::Internal(_))
            || !reader.usage.sources.values().any(|usage| usage.fields.contains(&field)))
        {
            return Err("Prover readers require explicit Sim CELL-MEAS scope and internal period-field disclosure use");
        }
        Ok(Self { registry, policy, readers })
    }

    pub const fn tolerance_registry_digest(&self) -> Digest { self.registry.digest() }
    pub fn policy_epoch(&self) -> u64 { self.policy.epoch() }
    pub fn policy_digest(&self) -> Digest { self.policy.digest() }
}

struct Selector {
    system: ScopeId,
    period: String,
    vintage: Option<u32>,
    level: EvidenceLevel,
    purpose: ReconciliationPurpose,
    allow_older: bool,
}
impl Selector {
    fn parse(args: &BTreeMap<String, JsonValue>) -> Result<Self, &'static str> {
        if args.keys().any(|key| !matches!(key.as_str(), "system" | "period" | "vintage"
            | "level" | "purpose" | "as_of" | "allow_older_cut"))
        {
            return Err("Only retained system, whole-month, vintage, evidence level and anchor selectors are accepted.");
        }
        let system = args.get("system").and_then(JsonValue::as_str)
            .and_then(|value| ScopeId::parse(value).ok()).ok_or("system must name the admitted system.")?;
        let period = args.get("period").and_then(JsonValue::as_str)
            .filter(|value| value.len() == 7 && value.as_bytes()[4] == b'-'
                && value[..4].bytes().all(|b| b.is_ascii_digit())
                && value[5..].bytes().all(|b| b.is_ascii_digit())
                && value[..4].parse::<u16>().is_ok_and(|year| year > 0)
                && value[5..].parse::<u8>().is_ok_and(|month| (1..=12).contains(&month)))
            .ok_or("period must be a complete UTC calendar month, YYYY-MM.")?.to_owned();
        let vintage = match args.get("vintage") {
            None => None,
            Some(JsonValue::String(value)) if value == "latest-at-cut" => None,
            Some(JsonValue::String(value)) if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) =>
                Some(value.parse::<u32>().ok().filter(|v| *v > 0).ok_or("vintage must be positive.")?),
            _ => return Err("vintage must be latest-at-cut or a positive period revision."),
        };
        let level = match args.get("level").and_then(JsonValue::as_str) {
            Some("E0") => EvidenceLevel::E0, Some("E1") => EvidenceLevel::E1,
            Some("E2") => EvidenceLevel::E2, Some("E3") => EvidenceLevel::E3,
            _ => return Err("level must explicitly select E0 or E1."),
        };
        let purpose = match args.get("purpose") {
            None => ReconciliationPurpose::BalanceEstimate,
            Some(JsonValue::String(value)) if value == "balance-estimate" => ReconciliationPurpose::BalanceEstimate,
            Some(JsonValue::String(value)) if value == "attribute-cause" => ReconciliationPurpose::AttributeCause,
            Some(JsonValue::String(value)) if value == "fix-lauf" => ReconciliationPurpose::FixLauf,
            _ => return Err("purpose must select balance-estimate, attribute-cause or fix-lauf."),
        };
        let allow_older = match args.get("allow_older_cut") {
            None => false, Some(JsonValue::Bool(value)) => *value,
            _ => return Err("allow_older_cut must be a boolean."),
        };
        Ok(Self { system, period, vintage, level, purpose, allow_older })
    }
}

impl ServiceNode {
    pub fn configure_prover_reads(&mut self, config: ProverReadConfig) -> Result<(), &'static str> {
        if !matches!(self.sessions.active_world(), WorldId::Sim { .. })
            || config.readers.values().any(|reader| &reader.scope.world != self.sessions.active_world())
        {
            return Err("Prover reader configuration belongs to another world or requires a Sim world");
        }
        if let Some(previous) = &self.prover_reads
            && (config.policy.epoch() < previous.policy.epoch()
                || (config.policy.epoch() == previous.policy.epoch()
                    && config.policy.digest() != previous.policy.digest()))
        {
            return Err("Prover disclosure policy cannot roll back or change within an epoch");
        }
        self.prover_reads = Some(config);
        Ok(())
    }

    pub(crate) fn handle_prover_posterior(
        &self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(VERB, &error);
        }
        if !matches!(&session.world, WorldId::Sim { .. }) {
            return self.prover_refusal(session, 350, "OperatorLaneRequired",
                "This M1 period reconciliation accepts admitted synthetic measurements in a Sim world.", ExitCode::DomainLaw);
        }
        let selector = match Selector::parse(args) {
            Ok(selector) => selector,
            Err(message) => return self.prover_refusal(session, 201, "InvalidProverSelector", message, ExitCode::Usage),
        };
        let Some(config) = &self.prover_reads else {
            return self.prover_refusal(session, 270, "MeasurementInputsUnavailable",
                "The service owner must install the current Prover reader and disclosure configuration.", ExitCode::DomainLaw);
        };
        let reader = ScopeId::parse(&session.principal_id).ok().and_then(|principal| config.readers.get(&principal));
        let Some(reader) = reader else {
            return self.prover_refusal(session, 306, "RoleNotHeld",
                "This authenticated principal has no configured period measurement disclosure use.", ExitCode::Authorization);
        };
        let cut = match self.filing_read_cut(session, VERB, args, selector.allow_older) {
            Ok(cut) => cut, Err(reply) => return *reply,
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else {
            return self.prover_refusal(session, 561, "AnchorMismatch",
                "The retained measurement anchor is unavailable.", ExitCode::DomainLaw);
        };
        let now = match self.observe_record_time() {
            Ok(now) => now.observed_at(),
            Err(_) => return self.prover_refusal(session, 542, "ClockUnavailable",
                "The current disclosure clock is unavailable.", ExitCode::Degraded),
        };
        let viewer = ViewerContext::from_resolved(session.world.clone(),
            Recipient::Principal(ScopeId::parse(&session.principal_id).expect("configured principal")), reader.purpose.clone(), now);
        let context = ViewContext { viewer: &viewer, policy: &config.policy, usage: &reader.usage };
        let read = ProverMeasurementRead {
            anchor: cut.anchor_id.clone(),
            decided_at: anchor.record_time.supported().earliest(),
            system: selector.system, period: selector.period, vintage: selector.vintage,
            level: selector.level, purpose: selector.purpose,
        };
        let reply = match self.read_prover_measurement_for_session(session, &reader.scope, &read, &context, &config.registry) {
            Ok(Projected::Visible(view)) => {
                let data = render(&view, config.policy.epoch(), config.policy.digest());
                if json::encode_object(&data).map_or(true, |bytes| bytes.len() > 128 * 1024) {
                    self.prover_refusal(session, 542, "MeasurementViewUnavailable",
                        "The complete source-bound measurement view cannot be encoded.", ExitCode::Degraded)
                } else {
                    self.reply_ok(VERB, Some(cut.anchor_id.clone()), data,
                        "Synthetic period balance and reconciliation estimates from retained source evidence.".into())
                }
            },
            Ok(Projected::Redacted { .. } | Projected::NotFound) =>
                self.prover_refusal(session, 270, "MeasurementInputsUnavailable",
                    "A complete authorized period measurement is unavailable at the requested cut and vintage.", ExitCode::DomainLaw),
            Err(error) => self.prover_measurement_refusal(session, &error),
        };
        self.filing_reply_at_cut(reply, &cut)
    }

    fn prover_refusal(&self, session: &VerifiedSession, code: u16, title: &str, message: &str, exit: ExitCode) -> ServiceReply {
        self.reply_refusal_for(Some(session), Some(CELL), VERB, code, title, message, exit, vec![])
    }

    fn prover_measurement_refusal(&self, session: &VerifiedSession, error: &ProverMeasurementError) -> ServiceReply {
        match error {
            ProverMeasurementError::Authorization(error) => self.reply_auth_err(VERB, error),
            ProverMeasurementError::Claim(ClaimError::Refused(refusal)) =>
                self.prover_refusal(session, refusal.code.number(), refusal.code.title(),
                    "Current measurement disclosure policy refuses this read.",
                    if refusal.code.exit_code() == 7 { ExitCode::Authorization } else { ExitCode::DomainLaw }),
            ProverMeasurementError::Reconciliation(error) =>
                self.prover_refusal(session, error.code(), "ReconciliationUnavailable", error.detail(), ExitCode::DomainLaw),
            ProverMeasurementError::Invalid(message) if message.starts_with("208 ") =>
                self.prover_refusal(session, 208, "AvailabilityLookahead",
                    "The selected decision time exceeds current observation time.", ExitCode::DomainLaw),
            _ => self.prover_refusal(session, 542, "MeasurementEvidenceUnavailable",
                "The original period source or its retained causal evidence could not be verified.", ExitCode::Degraded),
        }
    }
}

fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.to_owned(), value)).collect())
}
fn integer(value: i64) -> JsonValue { JsonValue::Number(value.to_string()) }
fn role(value: FlowRole) -> &'static str {
    match value {
        FlowRole::Receipts => "receipts", FlowRole::Deliveries => "deliveries",
        FlowRole::Fuel => "fuel", FlowRole::FlareVent => "flare_vent", FlowRole::Shrink => "shrink",
        FlowRole::LinepackChange => "linepack_change", FlowRole::StorageChange => "storage_change",
    }
}
fn render(view: &ProverMeasurementView, policy_epoch: u64, policy_digest: Digest) -> BTreeMap<String, JsonValue> {
    use crate::census_wire::ratio;
    let result = &view.reconciliation;
    let support = &result.input().support;
    let parity = result.parity();
    let observations = result.input().observations.iter().map(|observation| {
        let spec = observation.spec();
        object([
            ("role", text(role(spec.role))), ("claim_id", text(spec.claim)),
            ("source_digest", text(spec.source.to_hex())),
            ("quantity_dth", object([("mantissa", text(spec.quantity.mantissa())),
                ("scale", JsonValue::unsigned(u64::from(spec.quantity.scale())))])),
            ("basis", text(spec.quantity.basis_row().id())),
            ("sigma_dth", spec.uncertainty.as_ref().map_or(JsonValue::Null, |uncertainty| object([
                ("mantissa", text(uncertainty.sigma.mantissa())),
                ("scale", JsonValue::unsigned(u64::from(uncertainty.sigma.scale()))),
                ("source_digest", text(uncertainty.source.to_hex())),
            ]))),
        ])
    }).collect();
    let posterior = result.posterior().map_or(JsonValue::Null, |posterior| object([
        ("flows", JsonValue::Array(posterior.flows().iter().map(|flow| object([
            ("role", text(role(flow.role()))), ("observed_dth", ratio(flow.observed_dth())),
            ("adjustment_dth", ratio(flow.adjustment_dth())), ("estimate_dth", ratio(flow.estimate_dth())),
            ("binding", JsonValue::Bool(flow.binding())),
        ])).collect())),
        ("covariance_role_order", JsonValue::Array(FlowRole::ALL.into_iter().map(|value| text(role(value))).collect())),
        ("covariance_dth_squared", JsonValue::Array(posterior.covariance_dth_squared().iter()
            .map(|row| JsonValue::Array(row.iter().copied().map(ratio).collect())).collect())),
        ("chi_squared", ratio(posterior.chi_squared())),
    ]));
    let assessment = match parity.assessment() {
        ResidualAssessment::ExactParity => "exact_parity",
        ResidualAssessment::UncertaintyUnavailable => "uncertainty_unavailable",
        ResidualAssessment::MeasurementDominated => "measurement_dominated",
        ResidualAssessment::UnexplainedPositive => "unexplained_positive",
        ResidualAssessment::NegativeMeasurementDominated => "negative_measurement_dominated",
    };
    BTreeMap::from([
        ("schema".into(), text("fpline.prover-period-reconciliation/1")),
        ("world".into(), text(&support.world)), ("system".into(), text(support.system.as_str())),
        ("period".into(), text(&view.receipt.period)),
        ("period_start_unix_secs".into(), integer(support.period.start().unix_seconds())),
        ("period_end_unix_secs".into(), integer(support.period.end().unix_seconds())),
        ("vintage".into(), JsonValue::unsigned(u64::from(support.vintage))),
        ("level".into(), text(match result.level() { EvidenceLevel::E0 => "E0", EvidenceLevel::E1 => "E1",
            EvidenceLevel::E2 => "E2", EvidenceLevel::E3 => "E3" })),
        ("unit".into(), text("Dth")), ("origin".into(), text("synthetic_scenario")),
        ("screen_only".into(), JsonValue::Bool(result.screen_only())),
        ("source_sha256".into(), text(view.receipt.source_sha256.to_hex())),
        ("input_digest".into(), text(view.receipt.input_digest.to_hex())),
        ("result_digest".into(), text(result.canonical_digest().to_hex())),
        ("anchor_digest".into(), text(support.anchor_digest.to_hex())),
        ("measurement_sequence".into(), JsonValue::unsigned(view.receipt.committed.seq)),
        ("measurement_digest".into(), text(view.receipt.committed.digest.to_hex())),
        ("cut_sequence".into(), JsonValue::unsigned(support.cut.sequence())),
        ("cut_unix_secs".into(), integer(support.cut.at().unix_seconds())),
        ("disclosure_policy_epoch".into(), JsonValue::unsigned(policy_epoch)),
        ("disclosure_policy_digest".into(), text(policy_digest.to_hex())),
        ("tolerance".into(), text(&result.tolerance().id)),
        ("tolerance_registry_digest".into(), text(result.tolerance_registry_digest().to_hex())),
        ("observations".into(), JsonValue::Array(observations)),
        ("residual_dth".into(), ratio(parity.residual_dth())),
        ("variance_dth_squared".into(), parity.variance_dth_squared().map_or(JsonValue::Null, ratio)),
        ("standard_uncertainty_dth".into(), parity.standard_uncertainty_dth().map_or(JsonValue::Null, |sigma| object([
            ("value", JsonValue::Number(sigma.value().to_string())),
            ("output_class", text("deterministic_per_isa")),
        ]))),
        ("assessment".into(), text(assessment)),
        ("measurement_reconciliation_required".into(), JsonValue::Bool(parity.measurement_reconciliation_required())),
        ("posterior".into(), posterior),
        ("cause_attribution_refusal".into(), JsonValue::unsigned(104)),
        ("allocation_binding_refusal".into(), JsonValue::unsigned(144)),
        ("unsupported_directions".into(), JsonValue::Array(result.unsupported_directions().into_iter().map(text).collect())),
    ])
}
