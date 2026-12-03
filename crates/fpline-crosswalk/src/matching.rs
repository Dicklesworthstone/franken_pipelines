//! Deterministic Fellegi–Sunter scoring and explicit EM fitting (BD-072).
//!
//! Parameters and comparison outcomes are supplied, pinned inputs. A posterior
//! is an arithmetic result, not evidence of calibration, issuer identity or
//! permission to join records. The identity owner retains those controls.
//! Missing comparisons contribute no term and are never negative evidence.
//!
//! No default priors, random initialization, probability clamps, source lookup
//! or qualification decisions occur here. EM retains its initialization, exact
//! cohort and stopping rule, and reports an iteration limit as nonconvergence.
use fpline_claim::ScopeId;
use fpline_core::{CanonicalF64, ClassifiedOutput, Digest, OutputClass, det, hash::hash};
use fpline_units::Rational;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

pub const MAX_EM_OBSERVATIONS: usize = 65_536;
pub const MAX_EM_ITERATIONS: u32 = 1_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Feature {
    Name,
    Commodity,
    States,
    Counties,
    Coordinates,
}
impl Feature {
    fn tag(self) -> u8 {
        match self {
            Self::Name => 0,
            Self::Commodity => 1,
            Self::States => 2,
            Self::Counties => 3,
            Self::Coordinates => 4,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Comparison {
    Agree,
    Disagree,
    /// The source owner supplies a bounded, typed reason identity, not source
    /// text. The original missing-data evidence belongs to the candidate input.
    Unavailable(ScopeId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MatchError {
    InvalidProbability,
    EmptyFeatures,
    DuplicateFeature,
    FeatureRosterMismatch,
    MissingEvidence,
    ModelPinMismatch,
    NumericRange,
    EmptyCohort,
    TooManyObservations,
    DuplicateCandidate,
    InvalidFitPolicy,
    UnidentifiedFeature(Feature),
    DegeneratePrior,
    DegenerateFeature(Feature),
}
impl fmt::Display for MatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidProbability => {
                "matching parameter must be finite and strictly between zero and one"
            }
            Self::EmptyFeatures => "matching model requires an explicit feature roster",
            Self::DuplicateFeature => "matching model repeats a feature",
            Self::FeatureRosterMismatch => {
                "candidate comparisons must exactly cover the model feature roster"
            }
            Self::MissingEvidence => {
                "matching input requires nonzero source and parameter identities"
            }
            Self::ModelPinMismatch => "matching parameters differ from their supplied pin",
            Self::NumericRange => "matching arithmetic exceeds its finite representation",
            Self::EmptyCohort => "EM requires a nonempty candidate cohort",
            Self::TooManyObservations => "EM candidate cohort exceeds its declared bound",
            Self::DuplicateCandidate => "EM repeats a candidate input identity",
            Self::InvalidFitPolicy => "invalid explicit EM iteration or convergence policy",
            Self::UnidentifiedFeature(_) => "EM has no available observations for a model feature",
            Self::DegeneratePrior => "EM reached a degenerate mixture probability",
            Self::DegenerateFeature(_) => "EM reached a degenerate feature probability",
        })
    }
}
impl std::error::Error for MatchError {}

fn finite(value: f64) -> Result<CanonicalF64, MatchError> {
    CanonicalF64::new(if value == 0.0 { 0.0 } else { value }).map_err(|_| MatchError::NumericRange)
}
fn probability(value: f64) -> Result<CanonicalF64, MatchError> {
    if !value.is_finite() || !(0.0 < value && value < 1.0) {
        return Err(MatchError::InvalidProbability);
    }
    finite(value)
}
fn logarithm(value: f64) -> Result<CanonicalF64, MatchError> {
    finite(det::ln(value).map_err(|_| MatchError::NumericRange)?)
}
fn nonzero(value: Digest) -> Result<(), MatchError> {
    if value.as_bytes() == &[0; 32] {
        Err(MatchError::MissingEvidence)
    } else {
        Ok(())
    }
}

/// The source probabilities are finite binary64 values, explicitly supplied by
/// their owner. Zero, one and nonfinite parameters are refused, not repaired.
/// Log differences avoid overflowing a likelihood ratio before taking its log.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FeatureParameters {
    feature: Feature,
    m: CanonicalF64,
    u: CanonicalF64,
    log_m: CanonicalF64,
    log_u: CanonicalF64,
    log_not_m: CanonicalF64,
    log_not_u: CanonicalF64,
    agree_weight: CanonicalF64,
    disagree_weight: CanonicalF64,
}
impl FeatureParameters {
    pub fn new(feature: Feature, m: f64, u: f64) -> Result<Self, MatchError> {
        let m = probability(m)?;
        let u = probability(u)?;
        let log_m = logarithm(m.get())?;
        let log_u = logarithm(u.get())?;
        let log_not_m = logarithm(1.0 - m.get())?;
        let log_not_u = logarithm(1.0 - u.get())?;
        Ok(Self {
            feature,
            m,
            u,
            log_m,
            log_u,
            log_not_m,
            log_not_u,
            agree_weight: finite(log_m.get() - log_u.get())?,
            disagree_weight: finite(log_not_m.get() - log_not_u.get())?,
        })
    }
    pub const fn feature(&self) -> Feature {
        self.feature
    }
    pub const fn m(&self) -> CanonicalF64 {
        self.m
    }
    pub const fn u(&self) -> CanonicalF64 {
        self.u
    }
}

/// These pins identify the supplied parameter source, its registry revision and
/// the exact parameter content. None authenticates an external owner or audit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModelBinding {
    pub source: Digest,
    pub registry: Digest,
    pub model: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FsModel {
    prior: CanonicalF64,
    parameters: BTreeMap<Feature, FeatureParameters>,
    binding: ModelBinding,
    digest: Digest,
    log_prior: CanonicalF64,
    log_not_prior: CanonicalF64,
    prior_log_odds: CanonicalF64,
}
impl FsModel {
    pub fn new(
        prior: f64,
        parameters: Vec<FeatureParameters>,
        binding: ModelBinding,
    ) -> Result<Self, MatchError> {
        for pin in [binding.source, binding.registry, binding.model] {
            nonzero(pin)?;
        }
        let actual = Self::parameter_digest(prior, &parameters)?;
        if actual != binding.model {
            return Err(MatchError::ModelPinMismatch);
        }
        let prior = probability(prior)?;
        let parameters = parameter_map(&parameters)?;
        let log_prior = logarithm(prior.get())?;
        let log_not_prior = logarithm(1.0 - prior.get())?;
        let mut out = Encoding::new(b"fpline.crosswalk.fs-model/1\0");
        out.digest(function_digest());
        out.digest(binding.source);
        out.digest(binding.registry);
        out.digest(binding.model);
        Ok(Self {
            prior,
            parameters,
            binding,
            digest: out.finish(),
            log_prior,
            log_not_prior,
            prior_log_odds: finite(log_prior.get() - log_not_prior.get())?,
        })
    }
    /// Canonical content for an independent parameter freezer. Input ordering
    /// does not affect this identity. Source and registry are bound by new().
    pub fn parameter_digest(
        prior: f64,
        parameters: &[FeatureParameters],
    ) -> Result<Digest, MatchError> {
        let prior = probability(prior)?;
        let parameters = parameter_map(parameters)?;
        let mut out = Encoding::new(b"fpline.crosswalk.fs-parameters/1\0");
        out.number(prior);
        out.count(parameters.len());
        for (feature, row) in parameters {
            out.byte(feature.tag());
            out.number(row.m);
            out.number(row.u);
        }
        Ok(out.finish())
    }
    pub const fn prior(&self) -> CanonicalF64 {
        self.prior
    }
    pub fn parameters(&self) -> &BTreeMap<Feature, FeatureParameters> {
        &self.parameters
    }
    pub fn binding(&self) -> &ModelBinding {
        &self.binding
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}

fn parameter_map(
    parameters: &[FeatureParameters],
) -> Result<BTreeMap<Feature, FeatureParameters>, MatchError> {
    if parameters.is_empty() {
        return Err(MatchError::EmptyFeatures);
    }
    let mut result = BTreeMap::new();
    for row in parameters {
        if result.insert(row.feature, *row).is_some() {
            return Err(MatchError::DuplicateFeature);
        }
    }
    Ok(result)
}
fn validate_comparisons(
    model: &FsModel,
    comparisons: &BTreeMap<Feature, Comparison>,
) -> Result<(), MatchError> {
    if !model.parameters.keys().eq(comparisons.keys()) {
        return Err(MatchError::FeatureRosterMismatch);
    }
    Ok(())
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeatureContribution {
    feature: Feature,
    comparison: Comparison,
    weight: Option<CanonicalF64>,
}
impl FeatureContribution {
    pub const fn feature(&self) -> Feature {
        self.feature
    }
    pub fn comparison(&self) -> &Comparison {
        &self.comparison
    }
    /// None distinguishes unavailable from a genuinely zero information term.
    pub const fn weight(&self) -> Option<CanonicalF64> {
        self.weight
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FsScore {
    candidate_input: Digest,
    model_digest: Digest,
    model_binding: ModelBinding,
    comparisons: BTreeMap<Feature, Comparison>,
    contributions: Vec<FeatureContribution>,
    weight: CanonicalF64,
    prior_log_odds: CanonicalF64,
    log_odds: CanonicalF64,
    posterior: CanonicalF64,
    nonmatch_posterior: CanonicalF64,
    digest: Digest,
}
impl FsScore {
    pub const fn candidate_input_digest(&self) -> Digest {
        self.candidate_input
    }
    pub const fn model_digest(&self) -> Digest {
        self.model_digest
    }
    pub fn model_binding(&self) -> &ModelBinding {
        &self.model_binding
    }
    pub fn comparisons(&self) -> &BTreeMap<Feature, Comparison> {
        &self.comparisons
    }
    /// Contributions are in canonical Feature order. The weight is their finite
    /// left-to-right sum, starting at +0; unavailable terms are skipped.
    pub fn contributions(&self) -> &[FeatureContribution] {
        &self.contributions
    }
    pub const fn weight(&self) -> CanonicalF64 {
        self.weight
    }
    pub const fn prior_log_odds(&self) -> CanonicalF64 {
        self.prior_log_odds
    }
    pub const fn log_odds(&self) -> CanonicalF64 {
        self.log_odds
    }
    pub const fn posterior(&self) -> CanonicalF64 {
        self.posterior
    }
    /// Computed from the opposite logistic tail, not by subtracting the rounded
    /// posterior from one. A small representable tail can coexist with P == 1.
    pub const fn nonmatch_posterior(&self) -> CanonicalF64 {
        self.nonmatch_posterior
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}

/// Compute arithmetic for a complete explicit comparison roster. The candidate
/// pin must identify the actual pair, source cut and feature derivation; this
/// function cannot verify the external evidence behind that owner-supplied pin.
pub fn score(
    model: &FsModel,
    candidate_input: Digest,
    comparisons: BTreeMap<Feature, Comparison>,
) -> Result<FsScore, MatchError> {
    nonzero(candidate_input)?;
    validate_comparisons(model, &comparisons)?;
    let values = evaluate(model, &comparisons)?;
    let contributions = model
        .parameters
        .iter()
        .map(|(feature, parameter)| {
            let comparison = comparisons[feature].clone();
            let weight = match &comparison {
                Comparison::Agree => Some(parameter.agree_weight),
                Comparison::Disagree => Some(parameter.disagree_weight),
                Comparison::Unavailable(_) => None,
            };
            FeatureContribution {
                feature: *feature,
                comparison,
                weight,
            }
        })
        .collect();
    let mut out = Encoding::new(b"fpline.crosswalk.fs-score/1\0");
    out.digest(function_digest());
    out.digest(candidate_input);
    out.digest(model.digest());
    out.comparisons(&comparisons);
    for number in [
        values.weight,
        model.prior_log_odds,
        values.log_odds,
        values.posterior,
        values.nonmatch_posterior,
    ] {
        out.number(number);
    }
    Ok(FsScore {
        candidate_input,
        model_digest: model.digest(),
        model_binding: model.binding,
        comparisons,
        contributions,
        weight: values.weight,
        prior_log_odds: model.prior_log_odds,
        log_odds: values.log_odds,
        posterior: values.posterior,
        nonmatch_posterior: values.nonmatch_posterior,
        digest: out.finish(),
    })
}

struct Evaluation {
    weight: CanonicalF64,
    log_odds: CanonicalF64,
    posterior: CanonicalF64,
    nonmatch_posterior: CanonicalF64,
    log_likelihood: CanonicalF64,
}
fn evaluate(
    model: &FsModel,
    comparisons: &BTreeMap<Feature, Comparison>,
) -> Result<Evaluation, MatchError> {
    let mut weight = 0.0;
    let mut match_log = model.log_prior.get();
    let mut nonmatch_log = model.log_not_prior.get();
    for (feature, parameter) in &model.parameters {
        match comparisons
            .get(feature)
            .ok_or(MatchError::FeatureRosterMismatch)?
        {
            Comparison::Agree => {
                weight += parameter.agree_weight.get();
                match_log += parameter.log_m.get();
                nonmatch_log += parameter.log_u.get();
            }
            Comparison::Disagree => {
                weight += parameter.disagree_weight.get();
                match_log += parameter.log_not_m.get();
                nonmatch_log += parameter.log_not_u.get();
            }
            Comparison::Unavailable(_) => {}
        }
    }
    let weight = finite(weight)?;
    let log_odds = finite(weight.get() + model.prior_log_odds.get())?;
    // Both exp calls have a nonpositive argument. Large positive or negative
    // logits therefore do not overflow; representable tails are retained.
    let (posterior, nonmatch_posterior) = if log_odds.get() >= 0.0 {
        let value = det::exp(-log_odds.get()).map_err(|_| MatchError::NumericRange)?;
        (1.0 / (1.0 + value), value / (1.0 + value))
    } else {
        let value = det::exp(log_odds.get()).map_err(|_| MatchError::NumericRange)?;
        (value / (1.0 + value), 1.0 / (1.0 + value))
    };
    let maximum = match_log.max(nonmatch_log);
    let mixture = det::exp(match_log - maximum).map_err(|_| MatchError::NumericRange)?
        + det::exp(nonmatch_log - maximum).map_err(|_| MatchError::NumericRange)?;
    let log_likelihood = maximum + det::ln(mixture).map_err(|_| MatchError::NumericRange)?;
    Ok(Evaluation {
        weight,
        log_odds,
        posterior: finite(posterior)?,
        nonmatch_posterior: finite(nonmatch_posterior)?,
        log_likelihood: finite(log_likelihood)?,
    })
}

/// Empty union has no defined comparison and returns None; it is not perfect
/// agreement. Callers retain absent/non-comparable sets separately from empty.
pub fn jaccard<T: Ord>(
    left: &BTreeSet<T>,
    right: &BTreeSet<T>,
) -> Result<Option<Rational>, MatchError> {
    let intersection = left.intersection(right).count();
    let union = left
        .len()
        .checked_add(right.len())
        .and_then(|total| total.checked_sub(intersection))
        .ok_or(MatchError::NumericRange)?;
    if union == 0 {
        return Ok(None);
    }
    Rational::new(intersection as i128, union as u128)
        .map(Some)
        .map_err(|_| MatchError::NumericRange)
}

/// One unique, source-bound candidate pair. Repeated pair identities cannot
/// silently change the effective EM sample size.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EmObservation {
    candidate_input: Digest,
    comparisons: BTreeMap<Feature, Comparison>,
}
impl EmObservation {
    pub fn new(
        candidate_input: Digest,
        comparisons: BTreeMap<Feature, Comparison>,
    ) -> Result<Self, MatchError> {
        nonzero(candidate_input)?;
        Ok(Self {
            candidate_input,
            comparisons,
        })
    }
    pub const fn candidate_input_digest(&self) -> Digest {
        self.candidate_input
    }
    pub fn comparisons(&self) -> &BTreeMap<Feature, Comparison> {
        &self.comparisons
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EmPolicy {
    max_iterations: u32,
    max_parameter_change: CanonicalF64,
}
impl EmPolicy {
    pub fn new(max_iterations: u32, max_parameter_change: f64) -> Result<Self, MatchError> {
        if max_iterations == 0
            || max_iterations > MAX_EM_ITERATIONS
            || !max_parameter_change.is_finite()
            || !(0.0 < max_parameter_change && max_parameter_change < 1.0)
        {
            return Err(MatchError::InvalidFitPolicy);
        }
        Ok(Self {
            max_iterations,
            max_parameter_change: finite(max_parameter_change)?,
        })
    }
    pub const fn max_iterations(&self) -> u32 {
        self.max_iterations
    }
    pub const fn max_parameter_change(&self) -> CanonicalF64 {
        self.max_parameter_change
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EmStatus {
    Converged,
    IterationLimit,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EmStep {
    iteration: u32,
    max_parameter_change: CanonicalF64,
    log_likelihood: CanonicalF64,
    parameters_digest: Digest,
}
impl EmStep {
    pub const fn iteration(&self) -> u32 {
        self.iteration
    }
    pub const fn max_parameter_change(&self) -> CanonicalF64 {
        self.max_parameter_change
    }
    pub const fn log_likelihood(&self) -> CanonicalF64 {
        self.log_likelihood
    }
    pub const fn parameters_digest(&self) -> Digest {
        self.parameters_digest
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EmFit {
    model: FsModel,
    initial_model: Digest,
    input_digest: Digest,
    policy: EmPolicy,
    steps: Vec<EmStep>,
    status: EmStatus,
    digest: Digest,
}
impl EmFit {
    /// A fitted parameter candidate, even at the iteration limit. Its source
    /// identity names this fit's complete pinned inputs, not an external audit.
    /// An evidence owner must admit that artifact and its transitive restrictions
    /// before it can be used by a guarded identity join.
    pub fn model(&self) -> &FsModel {
        &self.model
    }
    pub const fn initial_model_digest(&self) -> Digest {
        self.initial_model
    }
    pub const fn input_digest(&self) -> Digest {
        self.input_digest
    }
    pub const fn policy(&self) -> EmPolicy {
        self.policy
    }
    pub fn steps(&self) -> &[EmStep] {
        &self.steps
    }
    pub const fn status(&self) -> EmStatus {
        self.status
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}

/// Fit from an explicit initialization; no random seed is needed because this
/// routine performs no random draw. Canonical candidate-digest order fixes all
/// reductions. Missing observations are omitted from each feature's numerator
/// and both class denominators. A wholly unavailable field is unidentified.
///
/// Boundary probabilities are a typed degeneracy, not silently clipped.
/// Convergence is only the caller's declared parameter-change rule. It neither
/// establishes statistical identifiability nor passes the independent audit.
pub fn fit_em(
    initial: &FsModel,
    mut observations: Vec<EmObservation>,
    policy: EmPolicy,
) -> Result<EmFit, MatchError> {
    if observations.is_empty() {
        return Err(MatchError::EmptyCohort);
    }
    if observations.len() > MAX_EM_OBSERVATIONS {
        return Err(MatchError::TooManyObservations);
    }
    observations.sort_by_key(|row| row.candidate_input);
    if observations
        .windows(2)
        .any(|rows| rows[0].candidate_input == rows[1].candidate_input)
    {
        return Err(MatchError::DuplicateCandidate);
    }
    for row in &observations {
        validate_comparisons(initial, &row.comparisons)?;
    }
    for feature in initial.parameters.keys() {
        if observations
            .iter()
            .all(|row| matches!(row.comparisons[feature], Comparison::Unavailable(_)))
        {
            return Err(MatchError::UnidentifiedFeature(*feature));
        }
    }
    let mut input = Encoding::new(b"fpline.crosswalk.em-input/1\0");
    input.digest(function_digest());
    input.digest(initial.digest());
    input.u64(u64::from(policy.max_iterations));
    input.number(policy.max_parameter_change);
    input.count(observations.len());
    for row in &observations {
        input.digest(row.candidate_input);
        input.comparisons(&row.comparisons);
    }
    let input_digest = input.finish();
    let mut model = initial.clone();
    let mut steps = Vec::new();
    let mut status = EmStatus::IterationLimit;
    for iteration in 1..=policy.max_iterations {
        let responsibilities = observations
            .iter()
            .map(|row| {
                evaluate(&model, &row.comparisons)
                    .map(|value| (value.posterior.get(), value.nonmatch_posterior.get()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let prior =
            finite_sum(responsibilities.iter().map(|value| value.0))? / observations.len() as f64;
        probability(prior).map_err(|_| MatchError::DegeneratePrior)?;
        let mut parameters = Vec::with_capacity(model.parameters.len());
        for feature in model.parameters.keys() {
            let mut match_mass = 0.0;
            let mut nonmatch_mass = 0.0;
            let mut match_agreements = 0.0;
            let mut nonmatch_agreements = 0.0;
            for (row, (posterior, nonmatch)) in observations.iter().zip(&responsibilities) {
                match &row.comparisons[feature] {
                    Comparison::Unavailable(_) => {}
                    comparison => {
                        match_mass += *posterior;
                        nonmatch_mass += *nonmatch;
                        if matches!(comparison, Comparison::Agree) {
                            match_agreements += *posterior;
                            nonmatch_agreements += *nonmatch;
                        }
                    }
                }
            }
            if !(match_mass > 0.0 && nonmatch_mass > 0.0) {
                return Err(MatchError::DegenerateFeature(*feature));
            }
            parameters.push(
                FeatureParameters::new(
                    *feature,
                    match_agreements / match_mass,
                    nonmatch_agreements / nonmatch_mass,
                )
                .map_err(|_| MatchError::DegenerateFeature(*feature))?,
            );
        }
        let parameter_pin = FsModel::parameter_digest(prior, &parameters)?;
        let updated = FsModel::new(
            prior,
            parameters,
            ModelBinding {
                source: input_digest,
                registry: initial.binding.registry,
                model: parameter_pin,
            },
        )?;
        let mut change = (updated.prior.get() - model.prior.get()).abs();
        for (feature, row) in &updated.parameters {
            let previous = &model.parameters[feature];
            change = change
                .max((row.m.get() - previous.m.get()).abs())
                .max((row.u.get() - previous.u.get()).abs());
        }
        let likelihood = finite_sum(
            observations
                .iter()
                .map(|row| {
                    evaluate(&updated, &row.comparisons).map(|value| value.log_likelihood.get())
                })
                .collect::<Result<Vec<_>, _>>()?,
        )?;
        steps.push(EmStep {
            iteration,
            max_parameter_change: finite(change)?,
            log_likelihood: finite(likelihood)?,
            parameters_digest: parameter_pin,
        });
        model = updated;
        if change <= policy.max_parameter_change.get() {
            status = EmStatus::Converged;
            break;
        }
    }
    let mut out = Encoding::new(b"fpline.crosswalk.em-fit/1\0");
    out.digest(input_digest);
    out.digest(model.digest());
    out.byte(match status {
        EmStatus::Converged => 0,
        EmStatus::IterationLimit => 1,
    });
    out.count(steps.len());
    for step in &steps {
        out.u64(u64::from(step.iteration));
        out.number(step.max_parameter_change);
        out.number(step.log_likelihood);
        out.digest(step.parameters_digest);
    }
    Ok(EmFit {
        model,
        initial_model: initial.digest(),
        input_digest,
        policy,
        steps,
        status,
        digest: out.finish(),
    })
}

fn finite_sum(values: impl IntoIterator<Item = f64>) -> Result<f64, MatchError> {
    values
        .into_iter()
        .try_fold(0.0, |sum, value| finite(sum + value).map(CanonicalF64::get))
}

/// Source binding for this implementation, separate from a compiler/dependency
/// identity and from any independent qualification evidence.
pub fn function_digest() -> Digest {
    hash(include_bytes!("matching.rs"))
}

struct Encoding(Vec<u8>);
impl Encoding {
    fn new(domain: &[u8]) -> Self {
        Self(domain.to_vec())
    }
    fn byte(&mut self, value: u8) {
        self.0.push(value);
    }
    fn u64(&mut self, value: u64) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }
    fn count(&mut self, value: usize) {
        self.u64(value as u64);
    }
    fn digest(&mut self, value: Digest) {
        self.0.extend_from_slice(value.as_bytes());
    }
    fn number(&mut self, value: CanonicalF64) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }
    fn text(&mut self, value: &str) {
        self.count(value.len());
        self.0.extend_from_slice(value.as_bytes());
    }
    fn comparisons(&mut self, values: &BTreeMap<Feature, Comparison>) {
        self.count(values.len());
        for (feature, value) in values {
            self.byte(feature.tag());
            match value {
                Comparison::Agree => self.byte(0),
                Comparison::Disagree => self.byte(1),
                Comparison::Unavailable(reason) => {
                    self.byte(2);
                    self.text(reason.as_str());
                }
            }
        }
    }
    fn finish(self) -> Digest {
        hash(&self.0)
    }
}

impl ClassifiedOutput for FsScore {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}
impl ClassifiedOutput for EmFit {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}
