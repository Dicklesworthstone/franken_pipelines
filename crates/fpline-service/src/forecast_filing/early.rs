//! Owner-pinned first-quarter and calendar-year source selectors (BD-444).
//! The schedule digest binds the separately reviewed cohort, forecaster,
//! comparator and fallback manifest. No filing date is a receipt.
use super::*;
use fpline_claim::filing_quarters::{filing_quarter_period, filing_ytd_period};
use fpline_forecast::{ForecastScoreChannel, RegisteredLaw, Representation, ScoreRule};

/// Pin the CLI report family too. A mixture and a single Gaussian both
/// elicit a full distribution but have different canonical openings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilingForecastLaw {
    Gaussian,
    Mixture,
    Discrete,
    Interval,
}

impl FilingForecastLaw {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Gaussian => "gaussian", Self::Mixture => "mixture",
            Self::Discrete => "discrete", Self::Interval => "interval",
        }
    }

    pub(crate) const fn representation(self) -> Representation {
        match self {
            Self::Gaussian => Representation::Gaussian, Self::Mixture => Representation::GaussianMixture,
            Self::Discrete => Representation::FiniteDiscrete, Self::Interval => Representation::Interval,
        }
    }

    pub const fn score_rule(self) -> ScoreRule {
        match self {
            Self::Interval => ScoreRule::Winkler,
            Self::Gaussian | Self::Mixture | Self::Discrete => ScoreRule::Crps,
        }
    }
}

pub(crate) fn representation(law: &RegisteredLaw) -> Representation {
    match law {
        RegisteredLaw::Gaussian { .. } => Representation::Gaussian,
        RegisteredLaw::GaussianMixture(_) => Representation::GaussianMixture,
        RegisteredLaw::FiniteDiscrete(_) => Representation::FiniteDiscrete,
        RegisteredLaw::CentralInterval { .. } => Representation::Interval,
        RegisteredLaw::Quantiles(_) => Representation::Quantiles,
        RegisteredLaw::Bernoulli { .. } => Representation::Probability,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilingSupport {
    Annual,
    DirectQuarter,
    /// Owner's evidence that this concept/context is an additive Q1 total.
    Q1Ytd(SourceSha256),
}

impl FilingSupport {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Annual => "annual",
            Self::DirectQuarter => "direct_quarter",
            Self::Q1Ytd(_) => "q1_ytd",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingForecastTarget {
    pub concept: FilingQName,
    pub page: String,
    pub line: String,
    pub support: FilingSupport,
    pub schedule_digest: Digest,
    pub input_anchor: String,
    pub information_cutoff_unix_secs: i64,
    pub time_policy: Digest,
    pub law: FilingForecastLaw,
}

impl FilingForecastTarget {
    pub fn form(&self, measure: FilingForecastMeasure) -> FilingForm {
        match (measure.form(), self.support) {
            (FilingForm::Form2, FilingSupport::DirectQuarter | FilingSupport::Q1Ytd(_)) => FilingForm::Form3Q,
            (form, _) => form,
        }
    }

    pub(super) fn validate(&self, source: &FilingForecastSource) -> Result<(), &'static str> {
        use FilingForecastMeasure::*;
        let measure = source.observation.as_ref().ok_or("a forecast target requires a typed observation")?.measure;
        if !self.input_anchor.strip_prefix("anc_").is_some_and(|id|
            id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_digit()))
            || self.time_policy.as_bytes() == &[0; 32]
            || !(1..source.target_start_unix_secs).contains(&self.information_cutoff_unix_secs) {
            return Err("a calendar target requires a retained input anchor, pre-period cutoff and time policy");
        }
        if !valid_name(&self.concept) || self.schedule_digest.as_bytes() == &[0; 32] {
            return Err("a forecast target requires an expanded concept and a schedule");
        }
        let annual = self.support == FilingSupport::Annual;
        match measure {
            Page700Cos | Page700Revenue | Page700BarrelMiles if !annual =>
                return Err("Page 700 measures cannot substitute for a quarterly observation"),
            OperatingRevenue if annual => return Err("Form 6-Q revenue requires first quarter support"),
            _ => {}
        }
        // Form 6-Q operating revenue has its own owner-reviewed map. Do not
        // infer a quarterly line from the annual Page 700 revenue coordinate.
        if let Some((page, line)) = measure.fixed_line() {
            if self.page != page || self.line != line { return Err("wrong schedule or line for filed quantity"); }
        } else if self.page == "700" || [&self.page, &self.line].iter().any(|part|
            part.is_empty() || part.len() > 32 || part.starts_with('0') || !part.bytes().all(|b| b.is_ascii_digit())) {
            return Err("Form 6-Q operating revenue requires a distinct mapped page and line");
        }
        let start = Instant::from_unix_seconds(source.target_start_unix_secs);
        let year = start.to_utc().map_err(|_| "invalid reporting year")?.date().year();
        let q1 = filing_quarter_period(year, 1, 0).map_err(|_| "invalid first quarter")?;
        let period = match self.support {
            FilingSupport::Annual => filing_ytd_period(year, 4, 0).map_err(|_| "invalid calendar year")?,
            FilingSupport::DirectQuarter => q1,
            FilingSupport::Q1Ytd(proof) => {
                if proof.as_bytes() == &[0; 32] || filing_ytd_period(year, 1, 0).ok() != Some(q1) {
                    return Err("Q1 YTD requires equivalent support and an explicit evidence pin");
                }
                q1
            }
        };
        if start != period.start() || source.target_end_unix_secs != period.end().unix_seconds() {
            return Err("target must cover exactly calendar Q1 or the calendar year in UTC");
        }
        Ok(())
    }

    pub(super) fn encode(&self, out: &mut Vec<u8>) {
        put_name(out, &self.concept);
        put_text(out, &self.page);
        put_text(out, &self.line);
        put_text(out, self.support.name());
        if let FilingSupport::Q1Ytd(proof) = self.support { out.extend_from_slice(proof.as_bytes()); }
        out.extend_from_slice(self.schedule_digest.as_bytes());
        put_text(out, &self.input_anchor);
        out.extend_from_slice(&self.information_cutoff_unix_secs.to_le_bytes());
        out.extend_from_slice(self.time_policy.as_bytes());
        put_text(out, self.law.name());
        put_text(out, score_name(self.law.score_rule()));
    }
}

pub(crate) fn score_name(rule: ScoreRule) -> &'static str {
    match rule {
        ScoreRule::Crps => "crps",
        ScoreRule::Winkler => "winkler",
        ScoreRule::FiniteQuantile => "finite_quantile",
        ScoreRule::Brier => "brier",
        ScoreRule::Log => "log",
    }
}

impl FilingForecastSource {
    pub(crate) fn accepts_law(&self, law: &RegisteredLaw) -> bool {
        self.target.as_ref().is_none_or(|target| {
            representation(law) == target.law.representation()
                && law.score_contract(ForecastScoreChannel::Primary).is_ok_and(|c| c.rule() == target.law.score_rule())
                && law.quantity_space().is_some_and(|space|
                    space.quantity() == self.measure().quantity() && space.unit() == self.measure().unit())
        })
    }
}
