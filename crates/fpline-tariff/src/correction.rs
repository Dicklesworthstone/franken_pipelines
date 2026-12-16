//! BD-112. Tariff-version correction windows and independent close axes.
//! Each end is exclusive, at the first local instant of the following month
//! under the cited boundary. Add months before converting local time to UTC.
use fpline_claim::{
    CorrectionWindow as ClaimWindow, Finality, Freshness, Issuer, LegalFactId, LegalKind,
    LegalPayloadView, LegalView, Retroactivity, ScopeId, StaleReason,
};
use fpline_core::{Digest, hash::sha256_bytes};
use fpline_time::{
    Instant, LocalDateTime, LocalTime, Month, ProductionMonth, ZoneDatabase,
    chicago::{CHICAGO_TZIF_BLAKE3, pinned_chicago_zones},
};
use std::collections::BTreeSet;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Error {
    Calendar,
    InvalidVersion,
    Authority,
    Malformed,
    Overflow,
}
type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Boundary {
    Midnight,
    GasDay,
    Unresolved,
}
impl Boundary {
    pub fn label(self) -> &'static str {
        match self {
            Self::Midnight => "midnight-cct",
            Self::GasDay => "gas-day-cct",
            Self::Unresolved => "unresolved",
        }
    }
}

pub fn production_month(s: &str) -> Result<ProductionMonth> {
    let (y, m) = s
        .strip_prefix("PM")
        .and_then(|s| s.split_once('-'))
        .ok_or(Error::Malformed)?;
    let month = Month::new(
        y.parse().map_err(|_| Error::Malformed)?,
        m.parse().map_err(|_| Error::Malformed)?,
    )
    .map_err(|_| Error::Calendar)?;
    if format!("PM{month}") != s {
        return Err(Error::Malformed);
    }
    Ok(ProductionMonth::new(month))
}

pub fn start(month: Month, boundary: Boundary) -> Result<Instant> {
    static TZ: OnceLock<Option<ZoneDatabase>> = OnceLock::new();
    let zones = TZ
        .get_or_init(|| pinned_chicago_zones().ok())
        .as_ref()
        .ok_or(Error::Calendar)?;
    let hour = match boundary {
        Boundary::Midnight => 0,
        Boundary::GasDay => 9,
        Boundary::Unresolved => return Err(Error::Calendar),
    };
    let local = LocalDateTime::new(
        month.start(),
        LocalTime::new(hour, 0, 0).map_err(|_| Error::Calendar)?,
    );
    zones
        .resolve("America/Chicago", local)
        .map_err(|_| Error::Calendar)
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Terms {
    pub submit_months: u16,
    pub rebuttal_months: u16,
    pub boundary: Boundary,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Deadlines {
    pub submit_before: Instant,
    pub rebuttal_before: Instant,
}

impl Terms {
    /// Canonical machine-readable clause for a simulated instrument. A
    /// real text span must come from ingestion with its reviewed terms.
    pub fn declaration(self) -> String {
        format!(
            "CorrectionWindow/1 submit={} rebuttal={} from=production-month-end boundary={} zone=America/Chicago tzif={CHICAGO_TZIF_BLAKE3}",
            self.submit_months,
            self.rebuttal_months,
            self.boundary.label()
        )
    }
    fn deadlines(self, pm: ProductionMonth, b: Boundary) -> Result<Deadlines> {
        let next = pm
            .month()
            .checked_add_months(i64::from(self.submit_months) + 1)
            .map_err(|_| Error::Calendar)?;
        let last = next
            .checked_add_months(i64::from(self.rebuttal_months))
            .map_err(|_| Error::Calendar)?;
        Ok(Deadlines {
            submit_before: start(next, b)?,
            rebuttal_before: start(last, b)?,
        })
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CorrectionWindow {
    production: ProductionMonth,
    terms: Terms,
    authority: Option<LegalFactId>,
    midnight: Deadlines,
    gas_day: Deadlines,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Decision {
    Open,
    Late,
    Held,
}

/// A resolved final settlement event must belong to this rule, month
/// and effective balance. Disputes are evaluated at the same knowledge cut.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct SettlementEvent {
    pub rule: LegalFactId,
    pub period: ProductionMonth,
    pub balance: Digest,
    pub event: Digest,
    pub at: Instant,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Close {
    pub freshness: Freshness,
    pub finality: Option<Finality>,
    pub provisional_close: bool,
    pub adjustment_close: bool,
    pub final_settlement: bool,
}

impl CorrectionWindow {
    fn resolve(
        production: ProductionMonth,
        terms: Terms,
        authority: Option<LegalFactId>,
    ) -> Result<Self> {
        let midnight = terms.deadlines(production, Boundary::Midnight)?;
        let gas_day = terms.deadlines(production, Boundary::GasDay)?;
        Ok(Self {
            production,
            terms,
            authority,
            midnight,
            gas_day,
        })
    }

    /// OPEN-CORE-8. This sensitivity cannot admit a correction or settle a close.
    pub fn missing_text(pm: ProductionMonth) -> Result<Self> {
        Self::resolve(
            pm,
            Terms {
                submit_months: 6,
                rebuttal_months: 3,
                boundary: Boundary::Unresolved,
            },
            None,
        )
    }

    /// The owning Claim history selects the operative version. Reject a
    /// raw fact, a different clause and any version not covering this PM.
    pub fn admitted(
        pm: ProductionMonth,
        view: &LegalView,
        terms: Terms,
        clause: &[u8],
    ) -> Result<Self> {
        let LegalPayloadView::Clause {
            locator,
            text_sha256,
        } = view.payload()
        else {
            return Err(Error::Authority);
        };
        let Retroactivity::PpaToProductionMonth { clause: reference } = view.retroactivity() else {
            return Err(Error::Authority);
        };
        if view.kind() != LegalKind::TariffRecord
            || !matches!(view.issuer(), Issuer::Transporter(_))
            || !view.status().operative()
            || view.status_witness().is_err()
            || !view.refund_conditions().is_empty()
            || locator != reference.as_str()
            || *text_sha256.as_bytes() != sha256_bytes(clause)
            || clause != terms.declaration().as_bytes()
        {
            return Err(Error::Authority);
        }
        let begin = start(pm.month(), Boundary::GasDay)?;
        let end = start(
            pm.month()
                .checked_add_months(1)
                .map_err(|_| Error::Calendar)?,
            Boundary::GasDay,
        )?;
        let interval = view.time().effective();
        if interval.start() > begin
            || interval.end() < end
            || view.effective_at().is_none_or(|at| at < begin || at >= end)
        {
            return Err(Error::InvalidVersion);
        }
        Self::resolve(pm, terms, Some(view.id()))
    }

    pub fn governing_rule(&self) -> Option<LegalFactId> {
        self.authority
    }
    pub fn terms(&self) -> Terms {
        self.terms
    }
    pub fn period(&self) -> ProductionMonth {
        self.production
    }
    /// The period-close codec carries the last eligible calendar or gas
    /// day label. Timeliness must still use the exact exclusive instant.
    pub fn last_submission_day(&self) -> Option<fpline_time::CivilDate> {
        self.deadlines()?;
        self.production
            .month()
            .checked_add_months(i64::from(self.terms.submit_months) + 1)
            .ok()?
            .start()
            .checked_add_days(-1)
            .ok()
    }
    pub fn sensitivities(&self) -> [Deadlines; 2] {
        [self.midnight, self.gas_day]
    }
    pub fn deadlines(&self) -> Option<Deadlines> {
        self.authority?;
        match self.terms.boundary {
            Boundary::Midnight => Some(self.midnight),
            Boundary::GasDay => Some(self.gas_day),
            Boundary::Unresolved => None,
        }
    }
    pub fn decision(&self, at: Instant) -> Decision {
        match self.deadlines() {
            None => Decision::Held,
            Some(d) if at < d.submit_before => Decision::Open,
            _ => Decision::Late,
        }
    }

    pub fn close(&self, state: Balance<'_>) -> Result<Close> {
        let mut reasons = BTreeSet::new();
        if state.now >= state.verified_until {
            reasons.insert(StaleReason::Expired);
        }
        if let Some(by) = state.superseded_by {
            reasons.insert(StaleReason::Superseded { by: by.clone() });
        }
        let current = reasons.is_empty();
        let freshness = if current {
            Freshness::Current
        } else {
            Freshness::Stale { reasons }
        };
        let mut result = Close {
            freshness,
            finality: None,
            provisional_close: false,
            adjustment_close: false,
            final_settlement: false,
        };
        let (Some(rule), Some(d)) = (self.authority, self.deadlines()) else {
            return Ok(result);
        };
        let governing_rule = ScopeId::parse(&rule.to_string()).map_err(|_| Error::Authority)?;
        result.finality = Some(Finality::Provisional {
            windows: BTreeSet::from([ClaimWindow {
                governing_rule,
                correction_deadline: d.submit_before,
            }]),
        });
        result.provisional_close = current && state.title_balanced;
        result.adjustment_close = result.provisional_close && state.adjustment_posted;
        if let Some(event) = state.settlement {
            if event.rule != rule
                || event.period != self.production
                || event.balance != state.digest
                || event.at < d.rebuttal_before
                || event.event.as_bytes() == &[0; 32]
            {
                return Err(Error::Authority);
            }
            if result.provisional_close
                && !state.pending
                && !state.disputed
                && event.at <= state.now
            {
                result.finality = Some(Finality::Final {
                    events: BTreeSet::from([event.event]),
                });
                result.final_settlement = true;
            }
        }
        Ok(result)
    }
}

pub struct Balance<'a> {
    pub digest: Digest,
    pub now: Instant,
    pub verified_until: Instant,
    pub superseded_by: Option<&'a fpline_core::ClaimId>,
    pub title_balanced: bool,
    pub adjustment_posted: bool,
    pub pending: bool,
    pub disputed: bool,
    pub settlement: Option<SettlementEvent>,
}

/// Amounts after contractual rounding. Differences are taken between
/// effective totals so a later PPA cannot repay an earlier rounding unit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Quantities {
    pub measured: i128,
    pub usage_cents: i128,
    pub retained: i128,
    pub reservation_cents: i128,
}
/// A fixture instrument has its own issuer, version and inclusive/exclusive
/// production-month range. Simulation is the only mode that can author it.
#[derive(Clone, Debug)]
pub struct SimulationTariff {
    pub transporter: ScopeId,
    pub tariff: ScopeId,
    pub version: ScopeId,
    pub clause: ScopeId,
    pub from: ProductionMonth,
    pub until: ProductionMonth,
    pub terms: Terms,
}
impl SimulationTariff {
    pub fn resolve(
        &self,
        world: &fpline_core::WorldId,
        pm: ProductionMonth,
        known: Instant,
    ) -> Result<CorrectionWindow> {
        use fpline_claim::{
            AdmittedLegalVersion, DisclosureForm, DisclosurePolicy, DisclosureUse, DisclosureVenue,
            Existence, IssuerAct, IssuerActOrigin, Jurisdiction, Label, LegalFact, LegalFactSpec,
            LegalHistory, LegalInstrument, LegalPayload, LegalStatus, LegalWitness, Projected,
            QueryCut, Recipient, RecordProvenance, RecordedIssuerAct, RightsManifest, SourceSha256,
            ViewContext, ViewerContext,
        };
        use fpline_core::{RuntimeId, WorldId, hash::hash};
        use fpline_time::{
            AvailabilityTime, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource,
        };
        if !matches!(world, WorldId::Sim { .. }) {
            return Err(Error::Authority);
        }
        let begin = start(self.from.month(), Boundary::GasDay)?;
        let end = start(self.until.month(), Boundary::GasDay)?;
        let effective = start(pm.month(), Boundary::GasDay)?;
        if begin >= end || effective < begin || effective >= end || known < begin {
            return Err(Error::InvalidVersion);
        }
        let text = self.terms.declaration();
        let sha =
            SourceSha256::parse_hex(&fpline_formats::hex::encode(&sha256_bytes(text.as_bytes())))
                .map_err(|_| Error::Authority)?;
        let receipt = hash(text.as_bytes());
        let act = RecordedIssuerAct::from_admitted(
            IssuerAct {
                actor: self.transporter.clone(),
                role: ScopeId::parse("tariff-officer").map_err(|_| Error::Authority)?,
                world: world.clone(),
                at: begin,
                receipt,
                origin: IssuerActOrigin::Simulated,
            },
            SupportedTime::at(begin),
        )
        .map_err(|_| Error::Authority)?;
        let spec = LegalFactSpec {
            kind: LegalKind::TariffRecord,
            issuer: Issuer::Transporter(self.transporter.clone()),
            instrument: LegalInstrument {
                identity: self.tariff.clone(),
                version: self.version.clone(),
                locator: self.clause.as_str().into(),
            },
            act,
            payload: LegalPayload::clause(self.clause.as_str().into(), sha)
                .map_err(|_| Error::Authority)?,
            time: LegalTime::new(
                SupportedTime::at(begin),
                TimeInterval::new(begin, end).map_err(|_| Error::Calendar)?,
                AvailabilityTime::at(begin),
                TimeEvidence::new(TimeSource::Filing, begin, Some(0))
                    .map_err(|_| Error::Calendar)?,
            ),
            status: LegalStatus::Final {
                judicial_review_pending: false,
            },
            retroactivity: Retroactivity::PpaToProductionMonth {
                clause: self.clause.clone(),
            },
            jurisdiction: Jurisdiction::Nga4,
            record_support: None,
            conditions: BTreeSet::new(),
            refund_conditions: BTreeSet::new(),
            provenance: RecordProvenance::default(),
            input_restrictions: Default::default(),
            confidentiality: Label::public(),
            rights: RightsManifest::new([]).map_err(|_| Error::Authority)?,
            existence: Existence::ContentOnly,
        };
        let fact =
            LegalFact::from_admitted_act(spec, &Label::public()).map_err(|_| Error::Authority)?;
        let witness = LegalWitness {
            digest: fact.id().digest(),
            invalidated_at_sequence: None,
        };
        let history = LegalHistory::from_admitted(vec![AdmittedLegalVersion {
            fact,
            admitted_sequence: 1,
            ordinal: 0,
            available_to_decider: AvailabilityTime::at(begin),
            witness,
        }])
        .map_err(|_| Error::Authority)?;
        let anchor =
            RuntimeId::parse(&format!("anc_{}", receipt.to_hex())).map_err(|_| Error::Authority)?;
        let cut = QueryCut::new(anchor, 1, known).map_err(|_| Error::Authority)?;
        let policy =
            DisclosurePolicy::new(1, vec![(world.clone(), Label::public())], vec![], vec![])
                .map_err(|_| Error::Authority)?;
        let viewer = ViewerContext::from_resolved(
            world.clone(),
            Recipient::Principal(self.transporter.clone()),
            self.clause.clone(),
            known,
        );
        let usage = DisclosureUse {
            venue: DisclosureVenue::Internal(self.transporter.clone()),
            form: DisclosureForm::TypedValue,
            sources: Default::default(),
        };
        let ctx = ViewContext {
            viewer: &viewer,
            policy: &policy,
            usage: &usage,
        };
        let Projected::Visible(Ok(view)) = history
            .project_at(world, effective, &cut, &ctx)
            .map_err(|_| Error::Authority)?
        else {
            return Err(Error::Authority);
        };
        CorrectionWindow::admitted(pm, &view, self.terms, text.as_bytes())
    }
}
impl Quantities {
    pub fn delta_from(self, prior: Self) -> Result<Self> {
        if self.reservation_cents != prior.reservation_cents {
            return Err(Error::Malformed);
        }
        Ok(Self {
            measured: self
                .measured
                .checked_sub(prior.measured)
                .ok_or(Error::Overflow)?,
            usage_cents: self
                .usage_cents
                .checked_sub(prior.usage_cents)
                .ok_or(Error::Overflow)?,
            retained: self
                .retained
                .checked_sub(prior.retained)
                .ok_or(Error::Overflow)?,
            reservation_cents: 0,
        })
    }
}
