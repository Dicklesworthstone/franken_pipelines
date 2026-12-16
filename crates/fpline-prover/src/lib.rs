//! Exact Page 520 arithmetic. Callers admit, scope and time-select all inputs.
//! These records carry no authority to write the books or adjust a meter.
#![forbid(unsafe_code)]

use fpline_claim::{FilingFactId, LegalFactId, ScopeId, SourceSha256};
use fpline_units::{BasisRow, Rational, Unit, UnitError};
use std::collections::{BTreeMap, BTreeSet};

pub mod allocation;
pub mod meters;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    MissingTerm,
    UnknownUnit,
    NeedsHeatingValue,
    BasisMismatch,
    InvalidAmount,
    Duplicate,
    IncompatibleClause,
    NonIdentifiable,
    Adjustment,
    Arithmetic,
}

impl Error {
    pub fn refusal(self) -> Option<u16> {
        match self {
            Self::MissingTerm => Some(250),
            Self::UnknownUnit => Some(184),
            Self::NeedsHeatingValue => Some(181),
            Self::BasisMismatch => Some(180),
            Self::NonIdentifiable => Some(104),
            Self::Adjustment => Some(146),
            _ => None,
        }
    }
}

impl From<UnitError> for Error {
    fn from(_: UnitError) -> Self {
        Self::Arithmetic
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Filed {
    /// The study comparison is still sealed at this decision cut.
    Withheld,
    Unmapped,
    Absent,
    Nil(FilingFactId),
    #[non_exhaustive]
    Reported {
        fact: FilingFactId,
        dth: Rational,
        basis: Box<BasisRow>,
    },
}

impl Filed {
    /// M1 accepts only integral filed Dth. No conversions or rounding.
    pub fn reported(
        fact: FilingFactId,
        quantity: Rational,
        unit: &str,
        basis: &BasisRow,
        expected: &BasisRow,
    ) -> Result<Self, Error> {
        match Unit::parse(unit).map_err(|_| Error::UnknownUnit)? {
            Unit::Mcf => return Err(Error::NeedsHeatingValue),
            Unit::Dth if basis.unit() == Unit::Dth && basis == expected => (),
            _ => return Err(Error::BasisMismatch),
        }
        if quantity.denominator() != 1 {
            return Err(Error::InvalidAmount);
        }
        Ok(Self::Reported {
            fact,
            dth: quantity,
            basis: Box::new(basis.clone()),
        })
    }

    pub fn amount(&self) -> Result<Rational, Error> {
        match self {
            Self::Reported { dth, .. } => Ok(*dth),
            _ => Err(Error::MissingTerm),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Annual {
    pub deliveries: Filed,
    pub fuel_used: Filed,
    pub lu: Filed,
    pub retained_fuel: Filed,
    pub retained_lauf: Filed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Screen {
    Missing,
    NonNegative,
    MeasurementDominated,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LaufUse {
    Screen,
    AttributeCause,
    AdjustToBalance,
}

impl Annual {
    pub fn actual(&self) -> Result<Option<Rational>, Error> {
        validate_terms([&self.fuel_used, &self.lu], None)?;
        sum(&self.fuel_used, &self.lu)
    }

    pub fn screen(&self, request: LaufUse) -> Result<Screen, Error> {
        match request {
            LaufUse::AttributeCause => Err(Error::NonIdentifiable),
            LaufUse::AdjustToBalance => Err(Error::Adjustment),
            LaufUse::Screen => match self.lu.amount() {
                Err(Error::MissingTerm) => Ok(Screen::Missing),
                Err(error) => Err(error),
                Ok(n) if n.numerator() < 0 => Ok(Screen::MeasurementDominated),
                Ok(_) => Ok(Screen::NonNegative),
            },
        }
    }
}

fn sum(a: &Filed, b: &Filed) -> Result<Option<Rational>, Error> {
    match (a.amount(), b.amount()) {
        (Ok(x), Ok(y)) => Ok(Some(x.checked_add(y)?)),
        (Err(Error::MissingTerm), _) | (_, Err(Error::MissingTerm)) => Ok(None),
        (Err(error), _) | (_, Err(error)) => Err(error),
    }
}

// Separately admitted rows can each be valid on different Btu definitions.
// Compare the complete registry rows again at every aggregation boundary.
fn validate_terms<'a>(
    terms: impl IntoIterator<Item = &'a Filed>,
    mut expected: Option<&'a BasisRow>,
) -> Result<Option<&'a BasisRow>, Error> {
    let mut seen = BTreeSet::new();
    for term in terms {
        let id = match term {
            Filed::Reported { fact, basis, .. } => {
                if expected.is_some_and(|row| row != basis.as_ref()) {
                    return Err(Error::BasisMismatch);
                }
                expected = Some(basis.as_ref());
                fact
            }
            Filed::Nil(fact) => fact,
            _ => continue,
        };
        if !seen.insert(id) {
            return Err(Error::Duplicate);
        }
    }
    Ok(expected)
}

/// BD-314 capture evidence without the operative LegalFact required to
/// attribute recovery. A reviewed cost clause is still useful to BD-124.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClauseReview {
    Captured,
    NonInKind,
    NoPublicTariff,
    AmbiguousService,
    CeiiWithheld,
    ParseFailed,
    DownloadDenied,
    Unsupported,
    Conflicting,
}

impl TryFrom<&str> for ClauseReview {
    type Error = Error;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "captured" => Ok(Self::Captured),
            "non_in_kind_clause" => Ok(Self::NonInKind),
            "no_public_tariff" => Ok(Self::NoPublicTariff),
            "ambiguous_service" => Ok(Self::AmbiguousService),
            "ceii_withheld" => Ok(Self::CeiiWithheld),
            "parse_failed" => Ok(Self::ParseFailed),
            "download_denied" => Ok(Self::DownloadDenied),
            "unsupported" => Ok(Self::Unsupported),
            "conflicting" => Ok(Self::Conflicting),
            _ => Err(Error::IncompatibleClause),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TariffBasis {
    MissingClause,
    Reviewed {
        review_sha256: SourceSha256,
        disposition: ClauseReview,
    },
    NonInKind(LegalFactId),
    FixedRetention(LegalFactId),
    Tracker(LegalFactId),
}

impl TariffBasis {
    pub fn unknown_reason(self) -> Option<&'static str> {
        match self {
            Self::FixedRetention(_) | Self::Tracker(_) => None,
            Self::MissingClause => Some("missing_clause"),
            Self::NonInKind(_) => Some("non_in_kind_clause"),
            Self::Reviewed { disposition, .. } => Some(match disposition {
                ClauseReview::Captured => "no_operative_legal_fact",
                ClauseReview::NonInKind => "non_in_kind_clause",
                ClauseReview::NoPublicTariff => "no_public_tariff",
                ClauseReview::AmbiguousService => "ambiguous_service",
                ClauseReview::CeiiWithheld => "ceii_withheld",
                ClauseReview::ParseFailed => "parse_failed",
                ClauseReview::DownloadDenied => "download_denied",
                ClauseReview::Unsupported => "unsupported",
                ClauseReview::Conflicting => "conflicting",
            }),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Zone {
    pub id: ScopeId,
    pub rate_ref: LegalFactId,
    pub fraction: Rational,
    pub determinant: Filed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Assessment {
    pub zones: BTreeMap<ScopeId, Zone>,
    pub determinant: Rational,
    pub retained: Rational,
}

/// A caller must supply the entire eligible set for a single matched period,
/// basis and service. An incomplete set cannot produce a partial assessment.
pub fn assess(zones: Vec<Zone>) -> Result<Option<Assessment>, Error> {
    assess_on(zones, None)
}

fn assess_on(zones: Vec<Zone>, expected: Option<&BasisRow>) -> Result<Option<Assessment>, Error> {
    validate_terms(zones.iter().map(|zone| &zone.determinant), expected)?;
    let mut ordered = BTreeMap::new();
    for zone in zones {
        if ordered.insert(zone.id.clone(), zone).is_some() {
            return Err(Error::Duplicate);
        }
    }
    let mut determinant = Rational::ZERO;
    let mut retained = Rational::ZERO;
    let mut complete = !ordered.is_empty();
    for zone in ordered.values() {
        let rate = checked_rate(zone.fraction)?;
        match zone.determinant.amount() {
            Err(Error::MissingTerm) => complete = false,
            Err(error) => return Err(error),
            Ok(amount) => {
                let charge = retention(rate, amount)?;
                determinant = determinant.checked_add(amount)?;
                retained = retained.checked_add(charge)?;
            }
        }
    }
    Ok(complete.then_some(Assessment {
        zones: ordered,
        determinant,
        retained,
    }))
}

fn checked_rate(rate: Rational) -> Result<Rational, Error> {
    if rate.numerator() < 0 || rate.numerator().unsigned_abs() > rate.denominator() {
        return Err(Error::InvalidAmount);
    }
    Ok(rate)
}

fn retention(rate: Rational, amount: Rational) -> Result<Rational, Error> {
    if amount.numerator() < 0 {
        return Err(Error::InvalidAmount);
    }
    Ok(rate.checked_mul(amount)?)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PostedTrueUp {
    pub reference: ScopeId,
    pub dth: Rational,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tracker {
    pub opening_credit: Rational,
    pub separately_settled: Rational,
    /// Already included in eligible recovery. Never add it again.
    pub true_up_posted: Option<PostedTrueUp>,
}

impl Tracker {
    pub fn next_rate(
        &self,
        forecast_cost: Rational,
        determinant: Rational,
    ) -> Result<Rational, Error> {
        if determinant.numerator() <= 0 || forecast_cost.numerator() < 0 {
            return Err(Error::InvalidAmount);
        }
        Ok(forecast_cost
            .checked_sub(self.opening_credit)?
            .checked_div(determinant)?)
    }

    pub fn close(&self, recovery: Rational, cost: Rational) -> Result<Rational, Error> {
        if self.separately_settled.numerator() < 0 {
            return Err(Error::InvalidAmount);
        }
        Ok(self
            .opening_credit
            .checked_add(recovery)?
            .checked_sub(cost)?
            .checked_sub(self.separately_settled)?)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Slice {
    Annual,
    Month,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Balance {
    Unknown,
    NotApplicable,
    MissingBasis,
    Credit(Rational),
}

/// The annual evidence survives narrower reads. Only matched quantities can
/// appear as assessments or tracker balances for the requested slice.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FuelRetentionLedger {
    pub annual: Annual,
    pub tariff_basis: TariffBasis,
    pub screen: Screen,
    pub annual_actual: Option<Rational>,
    pub filed_retained: Option<Rational>,
    pub filed_difference: Option<Rational>,
    pub actual: Option<Rational>,
    pub assessment: Option<Assessment>,
    pub tariff_difference: Option<Rational>,
    pub true_up_posted: Option<PostedTrueUp>,
    pub tracker_balance: Balance,
}

impl FuelRetentionLedger {
    pub fn new(
        annual: Annual,
        slice: Slice,
        tariff_basis: TariffBasis,
        zones: Vec<Zone>,
        tracker: Option<Tracker>,
    ) -> Result<Self, Error> {
        if (tracker.is_some() && !matches!(tariff_basis, TariffBasis::Tracker(_)))
            || (!zones.is_empty()
                && !matches!(
                    tariff_basis,
                    TariffBasis::FixedRetention(_) | TariffBasis::Tracker(_)
                ))
        {
            return Err(Error::IncompatibleClause);
        }
        if let Some(posted) = tracker.as_ref().and_then(|t| t.true_up_posted.as_ref())
            && !posted
                .reference
                .as_str()
                .strip_prefix("tup_")
                .is_some_and(|s| !s.is_empty())
        {
            return Err(Error::InvalidAmount);
        }
        let expected = validate_terms(
            [
                &annual.deliveries,
                &annual.fuel_used,
                &annual.lu,
                &annual.retained_fuel,
                &annual.retained_lauf,
            ],
            None,
        )?;
        let screen = annual.screen(LaufUse::Screen)?;
        let annual_actual = sum(&annual.fuel_used, &annual.lu)?;
        let filed_retained = sum(&annual.retained_fuel, &annual.retained_lauf)?;
        let filed_difference = filed_retained
            .zip(annual_actual)
            .map(|(r, a)| r.checked_sub(a))
            .transpose()?;
        let actual = if slice == Slice::Annual {
            annual_actual
        } else {
            None
        };
        let assessment = assess_on(zones, expected)?;
        let recovery = assessment.as_ref().map(|a| a.retained);
        let tariff_difference = recovery
            .zip(actual)
            .map(|(r, a)| r.checked_sub(a))
            .transpose()?;
        let tracker_balance = match tariff_basis {
            TariffBasis::MissingClause
            | TariffBasis::Reviewed { .. }
            | TariffBasis::NonInKind(_) => Balance::Unknown,
            TariffBasis::FixedRetention(_) => Balance::NotApplicable,
            TariffBasis::Tracker(_) => match (&tracker, recovery, actual) {
                (Some(t), Some(r), Some(a)) => Balance::Credit(t.close(r, a)?),
                _ => Balance::MissingBasis,
            },
        };
        Ok(Self {
            annual,
            tariff_basis,
            screen,
            annual_actual,
            filed_retained,
            filed_difference,
            actual,
            assessment,
            tariff_difference,
            true_up_posted: tracker.and_then(|t| t.true_up_posted),
            tracker_balance,
        })
    }

    pub fn missing_basis(&self) -> bool {
        self.actual.is_none()
            || self.assessment.is_none()
            || self.tracker_balance == Balance::MissingBasis
    }
}
