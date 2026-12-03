//! Numeric execution tied to the admitted metadata and qualified support path.
//!
//! Scalars use the units of their declared Dimension bases. Rates are explicitly
//! per second and intensive/rate cells explicitly state a constant value on each
//! interval. Admission and unit normalization remain responsibilities of the
//! source owner. These wrappers do not infer a profile inside an interval total.
use crate::{
    BlockingAxis, Ceiling, ClaimError, ClaimInput, ClaimInputParts, Color, Coverage,
    DataOrigin, DerivedState, Dimension, InputRole, Knowledge, MappingRequest, Meaning,
    MixRule, Operator, PropositionBasis, QualifiedTransform, QueryCut, RefusalCode, RenderMetadata, Rendered,
    ScopeId, Support, SupportCell, TemporalResolution, TransformId, UseAdmission, UseRequest,
    MAX_SUPPORT_CELLS, compose, compose_weighted_heat, error::refuse, guard_use, render, weighted_mix,
};
use fpline_time::TimeInterval;
use fpline_units::{ClaimId, ClassifiedOutput, Digest, OutputClass, Rational};
use std::collections::{BTreeMap, BTreeSet};

mod money;
mod source;
pub use source::{FilingSourceRef, NumericSourceId, NumericSourceMetadata};

/// A value's meaning within its indivisible source interval.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScalarSemantics {
    IntervalTotal,
    ConstantRatePerSecond,
    ConstantIntensive,
}

/// The proposition admitted by the source owner, independent of its evidence
/// ceiling and numerical dimension. A renderer cannot replace this binding.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NumericProposition {
    meaning: Meaning,
    basis: PropositionBasis,
}
impl NumericProposition {
    pub const fn new(meaning: Meaning, basis: PropositionBasis) -> Self { Self { meaning, basis } }
    pub const fn meaning(&self) -> Meaning { self.meaning }
    pub fn basis(&self) -> &PropositionBasis { &self.basis }
}

/// References retained for every numerical operation, including map parameters.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct NumericTransform {
    id: TransformId,
    registry: Digest,
    qualification: Digest,
    shift: Option<(i64, Digest)>,
    mix_rule: Option<(ScopeId, Digest)>,
}
impl NumericTransform {
    pub fn id(&self) -> &TransformId { &self.id }
    pub const fn registry(&self) -> Digest { self.registry }
    pub const fn qualification(&self) -> Digest { self.qualification }
    pub const fn shift(&self) -> Option<(i64, Digest)> { self.shift }
    pub fn mix_rule(&self) -> Option<(&ScopeId, Digest)> {
        self.mix_rule.as_ref().map(|(id, witness)| (id, *witness))
    }
}

/// Values and their metadata are private and move through composition together.
/// No equality or Debug implementation exposes the unrendered numerical payload.
#[derive(Clone)]
pub struct NumericClaim {
    input: ClaimInput,
    semantics: ScalarSemantics,
    proposition: NumericProposition,
    values: BTreeMap<SupportCell, Rational>,
    sources: BTreeMap<NumericSourceId, NumericSourceMetadata>,
    transforms: BTreeSet<NumericTransform>,
    producer: Option<NumericTransform>,
}
impl std::fmt::Debug for NumericClaim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NumericClaim").finish_non_exhaustive()
    }
}

fn invalid_series(reason: &str) -> ClaimError { ClaimError::invalid("numeric_series", reason) }
fn bounded(count: usize) -> Result<(), ClaimError> {
    if count > MAX_SUPPORT_CELLS { Err(invalid_series("at most 100000 material cells or inputs")) }
    else { Ok(()) }
}
fn insert(
    values: &mut BTreeMap<SupportCell, Rational>, cell: SupportCell, value: Rational,
) -> Result<(), ClaimError> {
    if let Some(previous) = values.get(&cell) {
        if *previous != value {
            return Err(refuse(RefusalCode::Conflicted, "NL-5", "overlapping numeric cells disagree"));
        }
        return Ok(());
    }
    bounded(values.len().checked_add(1).ok_or(ClaimError::Arithmetic)?)?;
    values.insert(cell, value);
    Ok(())
}
fn checked_values(
    coverage: &Coverage, values: Vec<(SupportCell, Rational)>,
) -> Result<BTreeMap<SupportCell, Rational>, ClaimError> {
    bounded(values.len())?;
    let mut result = BTreeMap::new();
    for (cell, value) in values { insert(&mut result, cell, value)?; }
    validate_values(coverage, &result)?;
    Ok(result)
}
fn validate_values(coverage: &Coverage, values: &BTreeMap<SupportCell, Rational>) -> Result<(), ClaimError> {
    let mut previous: Option<&SupportCell> = None;
    for cell in values.keys() {
        if let Some(last) = previous
            && last.subject() == cell.subject()
            && last.interval().intersection(cell.interval()).is_some() {
            return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "partial overlapping numeric cells require explicit refinement"));
        }
        previous = Some(cell);
    }
    let support = Support::new(values.keys().cloned().collect())?;
    if support != coverage.known_support()? {
        return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "numeric cells must exactly cover the admitted measured and imputed support"));
    }
    Ok(())
}
fn semantics_match(dimension: &Dimension, semantics: ScalarSemantics) -> bool {
    match semantics {
        ScalarSemantics::IntervalTotal => dimension.quantity_kind_and_basis().is_some()
            || dimension.money_currency().is_some(),
        ScalarSemantics::ConstantRatePerSecond => dimension.rate_kind_and_basis().is_some(),
        ScalarSemantics::ConstantIntensive => dimension.heating_bases().is_some(),
    }
}

/// Walk two ordered, nonoverlapping series without a Cartesian product.
fn overlaps<'a, 'b>(
    mut left: impl Iterator<Item = (&'a SupportCell, Rational)>,
    mut right: impl Iterator<Item = (&'b SupportCell, Rational)>,
    mut visit: impl FnMut(&SupportCell, Rational, &SupportCell, Rational, TimeInterval) -> Result<(), ClaimError>,
) -> Result<(), ClaimError> {
    let (mut a, mut b) = (left.next(), right.next());
    while let (Some((ac, av)), Some((bc, bv))) = (a, b) {
        match ac.subject().cmp(bc.subject()) {
            std::cmp::Ordering::Less => a = left.next(),
            std::cmp::Ordering::Greater => b = right.next(),
            std::cmp::Ordering::Equal => {
                if let Some(interval) = ac.interval().intersection(bc.interval()) {
                    visit(ac, av, bc, bv, interval)?;
                }
                if ac.interval().end() <= bc.interval().end() { a = left.next(); }
                else { b = right.next(); }
            }
        }
    }
    Ok(())
}

impl NumericClaim {
    /// Admit a leaf whose numbers, identity and metadata have already been
    /// resolved by their owners. Known coverage must exactly match the values.
    /// This compatibility constructor binds Other/NotApplicable; typed use needs
    /// the explicit proposition constructor, not a different display request.
    pub fn from_admitted(
        input: ClaimInput, semantics: ScalarSemantics,
        values: Vec<(SupportCell, Rational)>, source: ClaimId, metadata: RenderMetadata,
    ) -> Result<Self, ClaimError> {
        Self::from_admitted_proposition(input, semantics, values, source, metadata,
            NumericProposition::new(Meaning::Other, PropositionBasis::NotApplicable))
    }

    /// Admit a source-owner-resolved proposition with its value. The binding is
    /// retained through execution; this constructor does not independently
    /// verify the external filing, measurement or regulatory authority.
    pub fn from_admitted_proposition(
        input: ClaimInput, semantics: ScalarSemantics,
        values: Vec<(SupportCell, Rational)>, source: ClaimId, metadata: RenderMetadata,
        proposition: NumericProposition,
    ) -> Result<Self, ClaimError> {
        Self::from_source_proposition(input, semantics, values, NumericSourceId::Claim(source),
            NumericSourceMetadata::claim(metadata), proposition)
    }

    fn from_source_proposition(
        input: ClaimInput, semantics: ScalarSemantics,
        values: Vec<(SupportCell, Rational)>, source: NumericSourceId,
        metadata: NumericSourceMetadata, proposition: NumericProposition,
    ) -> Result<Self, ClaimError> {
        bounded(metadata.material_size()?)?;
        if !semantics_match(&input.parts().dimension, semantics) {
            return Err(invalid_series("scalar semantics disagree with the admitted dimension"));
        }
        let required_kind = match proposition.meaning {
            Meaning::GasVolume => Some(fpline_units::KindId::GasVolume),
            Meaning::Energy => Some(fpline_units::KindId::Energy),
            _ => None,
        };
        if let Some(required) = required_kind {
            let dimension = &input.parts().dimension;
            let actual = dimension.quantity_kind_and_basis().or_else(|| dimension.rate_kind_and_basis());
            if !actual.is_some_and(|(kind, _)| kind == required) {
                return Err(refuse(RefusalCode::BasisMismatch, "NL-19", "the admitted volume or energy proposition disagrees with its numeric dimension"));
            }
        }
        if !input.parts().coverage.imputed().is_empty()
            && input.parts().evidence.ceiling() > Ceiling::Uncalibrated {
            return Err(refuse(RefusalCode::Laundering, "NL-2", "imputed support cannot carry measured, reported or calibrated source evidence"));
        }
        let values = checked_values(&input.parts().coverage, values)?;
        if semantics == ScalarSemantics::ConstantIntensive
            && values.values().any(|value| !value.is_positive()) {
            return Err(refuse(RefusalCode::HeatingValueOrEosMismatch, "NL-19", "heating-value scalars must be positive"));
        }
        Ok(Self {
            input, semantics, proposition, values,
            sources: BTreeMap::from([(source, metadata)]), transforms: BTreeSet::new(), producer: None,
        })
    }

    /// Only the current guarded filing bridge supplies this immutable source.
    /// The real FilingFact identity, original query and concept admission remain
    /// material even after a later numerical transformation or Claim wrapper.
    pub(crate) fn from_selected_filing_proposition(
        input: ClaimInput, semantics: ScalarSemantics,
        values: Vec<(SupportCell, Rational)>, selection: &crate::FilingSelection,
        metadata: RenderMetadata, proposition: NumericProposition,
        total: &crate::FilingIntervalTotalAdmission,
    ) -> Result<Self, ClaimError> {
        if semantics != ScalarSemantics::IntervalTotal {
            return Err(invalid_series("the admitted filing concept supplies only interval-total semantics"));
        }
        let source = FilingSourceRef::from_selection(selection, total, &input)?;
        Self::from_source_proposition(input, semantics, values,
            NumericSourceId::Filing(source.id().clone()),
            NumericSourceMetadata::selected(metadata, source), proposition)
    }

    /// The producing step, distinct from the set of ancestral transforms.
    /// Only execution can create this binding; admitting a source cannot.
    pub(crate) fn fallback_binding(&self) -> Option<(&NumericTransform, &QueryCut)> {
        self.producer.as_ref().map(|producer| (producer, self.input.parts().state.cut()))
    }

    fn preflight(inputs: &[&Self]) -> Result<(), ClaimError> {
        if inputs.is_empty() { return Err(invalid_series("empty numerical input")); }
        bounded(inputs.len())?;
        // A generic disclosure refusal precedes dimension, scope, arithmetic
        // and overlap diagnostics, independent of the input order.
        if inputs.iter().any(|input| matches!(
            input.input.parts().state.blocking_axis(),
            Some(BlockingAxis::HiddenExistence | BlockingAxis::Visibility(_))
        )) {
            return Err(refuse(RefusalCode::Laundering, "G-EXEC", "a material input is unavailable for numerical composition"));
        }
        for (rank, code) in [
            (0, RefusalCode::NotObservable), (1, RefusalCode::Conflicted),
            (2, RefusalCode::Stale), (3, RefusalCode::NoClaimInDomain),
        ] {
            if inputs.iter().any(|input| match input.input.parts().state.blocking_axis() {
                Some(BlockingAxis::Observability(_) | BlockingAxis::NotApplicable) => rank == 0,
                Some(BlockingAxis::Conflict(_)) => rank == 1,
                Some(BlockingAxis::Freshness(_)) => rank == 2,
                Some(BlockingAxis::Knowledge(_)) => rank == 3,
                _ => false,
            }) {
                return Err(refuse(code, "G-EXEC", "a material input is blocked at the pinned query"));
            }
        }
        Ok(())
    }
    fn with_role(&self, role: InputRole) -> Result<ClaimInput, ClaimError> {
        let mut parts: ClaimInputParts = self.input.parts().clone();
        parts.role = role;
        ClaimInput::new(parts)
    }
    fn prepare(
        inputs: &[&Self], roles: &[InputRole], transform: &QualifiedTransform,
        operator: Operator, mapping: MappingRequest, resolution: TemporalResolution,
    ) -> Result<DerivedState, ClaimError> {
        Self::preflight(inputs)?;
        if transform.contract().operator() != operator || roles.len() != inputs.len() {
            return Err(refuse(RefusalCode::Laundering, "NL-2", "numeric operation requires its matching qualified contract"));
        }
        let count = inputs.iter().try_fold(0_usize, |sum, input|
            sum.checked_add(input.values.len()).ok_or(ClaimError::Arithmetic))?;
        bounded(count)?;
        let metadata = inputs.iter().zip(roles).map(|(input, role)| input.with_role(*role))
            .collect::<Result<Vec<_>, _>>()?;
        compose(&metadata.iter().collect::<Vec<_>>(), transform, mapping, resolution)
    }
    fn composed_proposition(inputs: &[&Self], operator: Operator) -> Result<NumericProposition, ClaimError> {
        let first = inputs.first().ok_or_else(|| invalid_series("empty proposition input"))?;
        if inputs.iter().any(|input| input.proposition.basis != first.proposition.basis) {
            return Err(refuse(RefusalCode::BasisSubstitution, "NL-21", "numeric inputs have incompatible admitted proposition bases"));
        }
        let meaning = if operator == Operator::Pointwise {
            if inputs.iter().skip(1).any(|input| input.proposition.meaning != Meaning::Other
                && input.proposition.meaning != first.proposition.meaning) {
                return Err(refuse(RefusalCode::Laundering, "NL-2", "heating-value input has an incompatible admitted proposition"));
            }
            match first.proposition.meaning {
                Meaning::GasVolume => Meaning::Energy,
                meaning @ (Meaning::Nominated | Meaning::Scheduled | Meaning::Confirmed
                    | Meaning::Allocated | Meaning::Measured | Meaning::FlowEstimate
                    | Meaning::FlowPosterior | Meaning::Other) => meaning,
                _ => return Err(refuse(RefusalCode::Laundering, "NL-2", "heat conversion cannot relabel this admitted proposition")),
            }
        } else {
            if inputs.iter().any(|input| input.proposition.meaning != first.proposition.meaning) {
                return Err(refuse(RefusalCode::Laundering, "NL-2", "numeric inputs have incompatible admitted meanings"));
            }
            first.proposition.meaning
        };
        Ok(NumericProposition::new(meaning, first.proposition.basis.clone()))
    }

    fn finish(
        derived: DerivedState, semantics: ScalarSemantics, values: BTreeMap<SupportCell, Rational>,
        inputs: &[&Self], transform: &QualifiedTransform, shift: Option<(i64, Digest)>,
    ) -> Result<Self, ClaimError> {
        let proposition = Self::composed_proposition(inputs, transform.contract().operator())?;
        let producer = NumericTransform {
            id: transform.contract().id().clone(),
            registry: transform.registry_digest(), qualification: transform.witness(), shift, mix_rule: None,
        };
        Self::finish_material(derived, semantics, values, inputs, proposition, producer)
    }

    fn finish_material(
        derived: DerivedState, semantics: ScalarSemantics, values: BTreeMap<SupportCell, Rational>,
        inputs: &[&Self], proposition: NumericProposition, producer: NumericTransform,
    ) -> Result<Self, ClaimError> {
        validate_values(derived.coverage(), &values)?;
        let mut sources = BTreeMap::new();
        let mut material_size = 0_usize;
        let mut transforms = BTreeSet::new();
        for input in inputs {
            for (id, metadata) in &input.sources {
                if let Some(previous) = sources.get(id) {
                    if previous != metadata {
                        return Err(refuse(RefusalCode::Conflicted, "NL-5",
                            "one source identity has conflicting display metadata or selected evidence"));
                    }
                } else {
                    material_size = material_size.checked_add(metadata.material_size()?)
                        .ok_or(ClaimError::Arithmetic)?;
                    bounded(material_size)?;
                    sources.insert(id.clone(), metadata.clone());
                }
            }
            transforms.extend(input.transforms.iter().cloned());
        }
        transforms.insert(producer.clone());
        Ok(Self { input: derived.into_input(InputRole::Series), semantics, proposition, values, sources, transforms, producer: Some(producer) })
    }

    pub fn additive_union(
        inputs: &[&Self], transform: &QualifiedTransform, resolution: TemporalResolution,
    ) -> Result<Self, ClaimError> {
        Self::aggregate(inputs, transform, resolution, Operator::AdditiveUnion, InputRole::Series)
    }
    pub fn spatial_aggregate(
        inputs: &[&Self], transform: &QualifiedTransform, resolution: TemporalResolution,
    ) -> Result<Self, ClaimError> {
        Self::aggregate(inputs, transform, resolution, Operator::SpatialAggregate, InputRole::Population)
    }

    /// Mix disjoint heating-value populations with their admitted energy weights.
    /// Each pair is (heating value, energy weight) on identical complete support.
    /// Rates are explicitly constant; interval totals cannot be split at any
    /// population or heating-value boundary. Zero weights remain material inputs.
    /// The result names its participating subjects per interval, rather than
    /// assigning the population mean back to each subject's original heat value.
    pub fn weighted_heat_mix(
        pairs: &[(&Self, &Self)], transform: &QualifiedTransform, rule: &MixRule,
        resolution: TemporalResolution,
    ) -> Result<NumericMix, ClaimError> {
        bounded(pairs.len().checked_mul(2).ok_or(ClaimError::Arithmetic)?)?;
        let material: Vec<_> = pairs.iter().flat_map(|(heat, weight)| [*heat, *weight]).collect();
        Self::preflight(&material)?;
        if transform.contract().operator() != Operator::SpatialAggregate {
            return Err(refuse(RefusalCode::Laundering, "NL-2", "weighted heat requires its qualified spatial-aggregate contract"));
        }
        bounded(material.iter().try_fold(0_usize, |sum, input|
            sum.checked_add(input.values.len()).ok_or(ClaimError::Arithmetic))?)?;
        let weights = pairs.first().ok_or_else(|| invalid_series("empty weighted population"))?.1.semantics;
        if !matches!(weights, ScalarSemantics::IntervalTotal | ScalarSemantics::ConstantRatePerSecond)
            || pairs.iter().any(|(heat, weight)| heat.semantics != ScalarSemantics::ConstantIntensive || weight.semantics != weights) {
            return Err(invalid_series("mixing requires constant heat and one common energy-weight semantics"));
        }
        let populations: Vec<_> = pairs.iter().map(|(heat, _)| *heat).collect();
        let proposition = Self::composed_proposition(&populations, Operator::SpatialAggregate)?;
        for (_, weight) in pairs {
            if weight.proposition.basis != proposition.basis {
                return Err(refuse(RefusalCode::BasisSubstitution, "NL-21", "energy weights use a different admitted proposition basis"));
            }
            if !matches!(weight.proposition.meaning, Meaning::Other | Meaning::Energy)
                && weight.proposition.meaning != proposition.meaning {
                return Err(refuse(RefusalCode::Laundering, "NL-2", "energy weights have an incompatible admitted proposition"));
            }
        }
        let heat_inputs = pairs.iter().map(|(heat, _)| heat.with_role(InputRole::Population))
            .collect::<Result<Vec<_>, _>>()?;
        let weight_inputs = pairs.iter().map(|(_, weight)| weight.with_role(InputRole::Input))
            .collect::<Result<Vec<_>, _>>()?;
        let derived = compose_weighted_heat(
            &heat_inputs.iter().collect::<Vec<_>>(), &weight_inputs.iter().collect::<Vec<_>>(),
            transform, rule, resolution,
        )?;
        let mut original_values = BTreeMap::new();
        let mut frames = Vec::new();
        let mut inputs = Vec::with_capacity(pairs.len());
        for (heat, weight) in pairs {
            if heat.input.parts().coverage.domain().is_empty() {
                return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "an empty population cannot supply a heating-value weight"));
            }
            for (cell, value) in &heat.values { insert(&mut original_values, cell.clone(), *value)?; }
            inputs.push(NumericMixInput {
                support: heat.input.parts().coverage.domain().clone(),
                heating_sources: heat.sources.keys().cloned().collect(),
                energy_sources: weight.sources.keys().cloned().collect(),
            });
            overlaps(
                heat.values.iter().map(|(cell, value)| (cell, *value)),
                weight.values.iter().map(|(cell, value)| (cell, *value)),
                |heat, value, weight, energy, interval| {
                    bounded(frames.len().checked_add(1).ok_or(ClaimError::Arithmetic)?)?;
                    frames.push(MixFrame {
                        cell: SupportCell::new(heat.subject().clone(), interval),
                        heat: value, energy, weight_interval: weight.interval(),
                    });
                    Ok(())
                },
            )?;
        }
        inputs.sort_by(|a, b| a.support.cells().cmp(b.support.cells()));
        let values = mix_frames(&frames, weights, rule)?;
        let producer = NumericTransform {
            id: transform.contract().id().clone(), registry: transform.registry_digest(),
            qualification: transform.witness(), shift: None, mix_rule: Some((rule.id.clone(), rule.witness)),
        };
        let population = Self::finish_material(derived, ScalarSemantics::ConstantIntensive,
            original_values, &material, proposition, producer)?;
        Ok(NumericMix { population, values, weights, rule: rule.clone(), inputs })
    }
    fn aggregate(
        inputs: &[&Self], transform: &QualifiedTransform, resolution: TemporalResolution,
        operator: Operator, role: InputRole,
    ) -> Result<Self, ClaimError> {
        bounded(inputs.len())?;
        let derived = Self::prepare(inputs, &vec![role; inputs.len()], transform, operator, MappingRequest::Natural, resolution)?;
        if inputs.iter().any(|input| input.semantics != ScalarSemantics::IntervalTotal) {
            return Err(refuse(RefusalCode::NonAdditiveAggregate, "NL-2", "rates and intensive attributes are not interval totals"));
        }
        let mut values = BTreeMap::new();
        for input in inputs {
            for (cell, value) in &input.values { insert(&mut values, cell.clone(), *value)?; }
        }
        Self::finish(derived, ScalarSemantics::IntervalTotal, values, inputs, transform, None)
    }

    pub fn integrate(
        &self, domain: Support, transform: &QualifiedTransform, resolution: TemporalResolution,
    ) -> Result<Self, ClaimError> {
        let derived = Self::prepare(&[self], &[InputRole::Rate], transform, Operator::Integrate,
            MappingRequest::Integrate { domain: domain.clone() }, resolution)?;
        if self.semantics != ScalarSemantics::ConstantRatePerSecond {
            return Err(invalid_series("integration requires an explicitly constant rate per second"));
        }
        let mut values = BTreeMap::new();
        overlaps(
            self.values.iter().map(|(cell, value)| (cell, *value)),
            domain.cells().iter().map(|cell| (cell, Rational::ONE)),
            |cell, rate, _, _, interval| {
                let duration = Rational::from_integer(i128::from(interval.seconds()));
                insert(&mut values, SupportCell::new(cell.subject().clone(), interval), rate.checked_mul(duration)?)
            },
        )?;
        Self::finish(derived, ScalarSemantics::IntervalTotal, values, &[self], transform, None)
    }

    pub fn pointwise_heat(
        &self, heat: &Self, transform: &QualifiedTransform, resolution: TemporalResolution,
    ) -> Result<Self, ClaimError> {
        let derived = Self::prepare(&[self, heat], &[InputRole::Flow, InputRole::HeatingValue],
            transform, Operator::Pointwise, MappingRequest::Natural, resolution)?;
        let gas_dimension = &self.input.parts().dimension;
        let heat_dimension = &heat.input.parts().dimension;
        if gas_dimension.gas_water_basis().is_none()
            || gas_dimension.gas_water_basis() != heat_dimension.gas_water_basis()
            || heat_dimension.heating_value_basis().is_none() {
            return Err(refuse(RefusalCode::HeatingValueOrEosMismatch, "NL-19", "numeric heat conversion requires explicit matching gas water and heating-value conventions"));
        }
        if heat.semantics != ScalarSemantics::ConstantIntensive
            || !matches!(self.semantics, ScalarSemantics::IntervalTotal | ScalarSemantics::ConstantRatePerSecond) {
            return Err(invalid_series("heat conversion requires gas total/rate and a constant heating value"));
        }
        let mut values = BTreeMap::new();
        overlaps(
            self.values.iter().map(|(cell, value)| (cell, *value)),
            heat.values.iter().map(|(cell, value)| (cell, *value)),
            |gas, volume, _, heating_value, interval| {
                if self.semantics == ScalarSemantics::IntervalTotal && interval != gas.interval() {
                    return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "an interval total cannot be split by a heating-value boundary"));
                }
                insert(&mut values, SupportCell::new(gas.subject().clone(), interval), volume.checked_mul(heating_value)?)
            },
        )?;
        Self::finish(derived, self.semantics, values, &[self, heat], transform, None)
    }

    /// Pair values on matching subject/time support. Unmatched input members
    /// stay in the requested domain as missing coverage. Interval totals are
    /// indivisible; only explicitly constant rates/intensities may be clipped.
    pub fn identity_join(
        &self, right: &Self, domain: Support,
        transform: &QualifiedTransform, resolution: TemporalResolution,
    ) -> Result<NumericJoin, ClaimError> {
        let derived = Self::prepare(&[self, right], &[InputRole::Left, InputRole::Right],
            transform, Operator::IdentityJoin, MappingRequest::IdentityJoin { domain }, resolution)?;
        if self.semantics != right.semantics {
            return Err(invalid_series("identity join requires matching scalar semantics"));
        }
        let mut left_values = BTreeMap::new();
        let mut right_values = BTreeMap::new();
        overlaps(
            self.values.iter().map(|(cell, value)| (cell, *value)),
            right.values.iter().map(|(cell, value)| (cell, *value)),
            |left, a, right, b, interval| {
                if self.semantics == ScalarSemantics::IntervalTotal
                    && (interval != left.interval() || interval != right.interval()) {
                    return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "an identity join cannot split either operand's interval total"));
                }
                let cell = SupportCell::new(left.subject().clone(), interval);
                insert(&mut left_values, cell.clone(), a)?;
                insert(&mut right_values, cell, b)
            },
        )?;
        validate_values(derived.coverage(), &right_values)?;
        let left = Self::finish(derived, self.semantics, left_values,
            &[self, right], transform, None)?;
        Ok(NumericJoin { left, right_values })
    }

    pub fn pushforward(
        &self, seconds: i64, map_receipt: Digest,
        transform: &QualifiedTransform, resolution: TemporalResolution,
    ) -> Result<Self, ClaimError> {
        let derived = Self::prepare(&[self], &[InputRole::Input], transform, Operator::Pushforward,
            MappingRequest::ShiftSeconds { seconds, map_receipt }, resolution)?;
        let mut values = BTreeMap::new();
        for (cell, value) in &self.values {
            let interval = TimeInterval::new(
                cell.interval().start().checked_add_seconds(seconds)?,
                cell.interval().end().checked_add_seconds(seconds)?,
            )?;
            insert(&mut values, SupportCell::new(cell.subject().clone(), interval), *value)?;
        }
        Self::finish(derived, self.semantics, values, &[self], transform, Some((seconds, map_receipt)))
    }
}

/// An unrendered paired result. Neither column is available independently of
/// its common evidence, state, coverage and qualified identity-join contract.
#[derive(Clone)]
pub struct NumericJoin {
    left: NumericClaim,
    right_values: BTreeMap<SupportCell, Rational>,
}
impl std::fmt::Debug for NumericJoin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NumericJoin").finish_non_exhaustive()
    }
}

struct MixFrame {
    cell: SupportCell,
    heat: Rational,
    energy: Rational,
    weight_interval: TimeInterval,
}

// Refine constant operands only at observed source/population boundaries.
// Bound the actual subject fragments, not just the number of mean values: a
// staggered population can otherwise expand quadratically while looking small.
fn mix_frames(
    frames: &[MixFrame], semantics: ScalarSemantics, rule: &MixRule,
) -> Result<BTreeMap<TimeInterval, NumericMixCell>, ClaimError> {
    let mut events: BTreeMap<_, (Vec<usize>, Vec<usize>)> = BTreeMap::new();
    for (index, frame) in frames.iter().enumerate() {
        events.entry(frame.cell.interval().start()).or_default().0.push(index);
        events.entry(frame.cell.interval().end()).or_default().1.push(index);
    }
    let mut previous = None;
    let mut active = BTreeMap::new();
    let mut values = BTreeMap::new();
    let mut fragments = 0_usize;
    for (at, (starts, ends)) in events {
        if let Some(start) = previous
            && !active.is_empty() {
            fragments = fragments.checked_add(active.len()).ok_or(ClaimError::Arithmetic)?;
            bounded(fragments)?;
            let interval = TimeInterval::new(start, at)?;
            let mut operands = Vec::with_capacity(active.len());
            let mut support = Vec::with_capacity(active.len());
            for index in active.values() {
                let frame: &MixFrame = &frames[*index];
                if semantics == ScalarSemantics::IntervalTotal && frame.weight_interval != interval {
                    return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "an energy interval total cannot be split at a heat or population boundary"));
                }
                operands.push((frame.heat, frame.energy));
                support.push(SupportCell::new(frame.cell.subject().clone(), interval));
            }
            values.insert(interval, NumericMixCell {
                value: weighted_mix(&operands, rule)?, support: Support::new(support)?,
            });
        }
        for index in ends { active.remove(frames[index].cell.subject()); }
        for index in starts {
            if active.insert(frames[index].cell.subject().clone(), index).is_some() {
                return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "one subject has overlapping weighted heat values"));
            }
        }
        previous = Some(at);
    }
    Ok(values)
}

/// An unrendered population mix. Its private carrier holds all material state
/// and lineage; it cannot be extracted as a per-subject heating-value Claim.
#[derive(Clone)]
pub struct NumericMix {
    population: NumericClaim,
    values: BTreeMap<TimeInterval, NumericMixCell>,
    weights: ScalarSemantics,
    rule: MixRule,
    inputs: Vec<NumericMixInput>,
}
impl std::fmt::Debug for NumericMix {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NumericMix").finish_non_exhaustive()
    }
}

/// The subjects contributing to one authorized population mean. Support is
/// explicit even when a subject's energy weight is zero or the cohort changes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NumericMixCell {
    value: Rational,
    support: Support,
}
impl NumericMixCell {
    pub const fn value(&self) -> Rational { self.value }
    pub fn support(&self) -> &Support { &self.support }
}

/// Role-specific source lineage for an admitted (heat, energy-weight) pair.
/// Source metadata and ancestor transform receipts remain in NumericMetadata.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NumericMixInput {
    support: Support,
    heating_sources: BTreeSet<NumericSourceId>,
    energy_sources: BTreeSet<NumericSourceId>,
}
impl NumericMixInput {
    pub fn support(&self) -> &Support { &self.support }
    pub fn heating_sources(&self) -> &BTreeSet<NumericSourceId> { &self.heating_sources }
    pub fn energy_sources(&self) -> &BTreeSet<NumericSourceId> { &self.energy_sources }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TotalScope {
    #[default]
    Complete,
    /// A deliberate subtotal, retaining the declared domain and all its gaps.
    Covered,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NumericMetadata {
    coverage: Coverage,
    dimension: Dimension,
    proposition: NumericProposition,
    validity: TimeInterval,
    sources: BTreeMap<NumericSourceId, NumericSourceMetadata>,
    transforms: BTreeSet<NumericTransform>,
    admission: UseAdmission,
    color: Color,
}
impl NumericMetadata {
    pub fn coverage(&self) -> &Coverage { &self.coverage }
    pub fn dimension(&self) -> &Dimension { &self.dimension }
    pub fn proposition(&self) -> &NumericProposition { &self.proposition }
    pub const fn validity(&self) -> TimeInterval { self.validity }
    pub fn sources(&self) -> &BTreeMap<NumericSourceId, NumericSourceMetadata> { &self.sources }
    pub fn transforms(&self) -> &BTreeSet<NumericTransform> { &self.transforms }
    pub fn admission(&self) -> &UseAdmission { &self.admission }
    pub fn color(&self) -> &Color { &self.color }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NumericTotal {
    value: Rational,
    scope: TotalScope,
    metadata: NumericMetadata,
}
impl NumericTotal {
    pub const fn value(&self) -> Rational { self.value }
    pub const fn scope(&self) -> TotalScope { self.scope }
    pub fn metadata(&self) -> &NumericMetadata { &self.metadata }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NumericSeriesView {
    values: BTreeMap<SupportCell, Rational>,
    semantics: ScalarSemantics,
    metadata: NumericMetadata,
}
impl NumericSeriesView {
    pub fn values(&self) -> &BTreeMap<SupportCell, Rational> { &self.values }
    pub const fn semantics(&self) -> ScalarSemantics { self.semantics }
    pub fn metadata(&self) -> &NumericMetadata { &self.metadata }
}

/// Authorized paired values in left/right operand order, with the entire
/// declared join domain and its unmatched coverage retained in metadata.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NumericJoinView {
    values: BTreeMap<SupportCell, (Rational, Rational)>,
    semantics: ScalarSemantics,
    metadata: NumericMetadata,
}
impl NumericJoinView {
    pub fn values(&self) -> &BTreeMap<SupportCell, (Rational, Rational)> { &self.values }
    pub const fn semantics(&self) -> ScalarSemantics { self.semantics }
    pub fn metadata(&self) -> &NumericMetadata { &self.metadata }
}

/// A gated intensive population series; it is not additive over subjects or
/// time. Its weight semantics and rule receipt are part of the exposed result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NumericMixView {
    values: BTreeMap<TimeInterval, NumericMixCell>,
    weight_semantics: ScalarSemantics,
    rule: MixRule,
    inputs: Vec<NumericMixInput>,
    metadata: NumericMetadata,
}
impl NumericMixView {
    pub fn values(&self) -> &BTreeMap<TimeInterval, NumericMixCell> { &self.values }
    pub const fn weight_semantics(&self) -> ScalarSemantics { self.weight_semantics }
    pub fn rule(&self) -> &MixRule { &self.rule }
    pub fn inputs(&self) -> &[NumericMixInput] { &self.inputs }
    pub fn metadata(&self) -> &NumericMetadata { &self.metadata }
}

fn render_metadata(claim: &NumericClaim) -> Result<RenderMetadata, ClaimError> {
    if claim.sources.len() == 1 {
        return claim.sources.values().next().map(|source| source.render().clone())
            .ok_or_else(|| invalid_series("missing source metadata"));
    }
    RenderMetadata::new(
        format!("derived from {} admitted source vintages retained in sources", claim.sources.len()),
        "source uncertainties retained; no independent joint law is inferred",
    )
}
fn gate(claim: &NumericClaim) -> Result<Rendered<()>, ClaimError> {
    render_metadata(claim).map(|metadata| render(Some(()), Some(&claim.input.parts().state), metadata))
}
fn numeric_metadata(claim: &NumericClaim, request: &UseRequest) -> Result<NumericMetadata, ClaimError> {
    let parts = claim.input.parts();
    let mut request = request.clone();
    // These properties come from admitted lineage, never caller overrides.
    request.from = claim.proposition.meaning;
    request.supplied_basis = claim.proposition.basis.clone();
    request.source_resolution = parts.resolution;
    request.public_data = parts.origin == DataOrigin::Public;
    let quantity_stage = |meaning| matches!(meaning, Meaning::Nominated | Meaning::Scheduled
        | Meaning::Confirmed | Meaning::Allocated | Meaning::Measured);
    let supported_use = request.from == request.to
        || (quantity_stage(request.from) && quantity_stage(request.to))
        || matches!((request.from, request.to),
            (Meaning::Scheduled | Meaning::Confirmed, Meaning::FlowEstimate)
            | (Meaning::CollectedSubjectToRefund, Meaning::EarnedRevenue));
    if !supported_use {
        return Err(refuse(RefusalCode::Laundering, "NL-2", "the requested use cannot relabel the admitted numeric proposition"));
    }
    let admission = guard_use(&parts.evidence, &request)?;
    let color = if admission.ceiling() <= Ceiling::Uncalibrated || parts.evidence.screen_only() {
        Color::Estimated { unbounded: admission.ceiling() <= Ceiling::Assumed }
    } else { parts.evidence.color().clone() };
    Ok(NumericMetadata {
        coverage: parts.coverage.clone(), dimension: parts.dimension.clone(), proposition: claim.proposition.clone(), validity: parts.validity,
        sources: claim.sources.clone(), transforms: claim.transforms.clone(), admission, color,
    })
}
fn render_value<T>(claim: &NumericClaim, value: T, ceiling: Ceiling) -> Result<Rendered<T>, ClaimError> {
    let mut output = render(Some(value), Some(&claim.input.parts().state), render_metadata(claim)?);
    if let Rendered::Value { ceiling: displayed, knowledge, .. } = &mut output {
        *displayed = (*displayed).min(ceiling);
        if *displayed < Ceiling::Reported { *knowledge = (*knowledge).max(Knowledge::Estimated); }
    }
    Ok(output)
}

/// G-EXEC precedes semantic guards, coverage checks and arithmetic. Suppressed
/// records cannot expose overflow, conflicting values or their numeric payload.
pub fn render_numeric_total(
    claim: Option<&NumericClaim>, request: &UseRequest, scope: TotalScope,
) -> Result<Rendered<NumericTotal>, ClaimError> {
    let Some(claim) = claim else { return Ok(Rendered::NotFound); };
    match gate(claim)? {
        Rendered::NotFound => return Ok(Rendered::NotFound),
        Rendered::State { blocking } => return Ok(Rendered::State { blocking }),
        Rendered::Value { .. } => {},
    }
    let metadata = numeric_metadata(claim, request)?;
    if claim.semantics != ScalarSemantics::IntervalTotal || !metadata.dimension.additive() {
        return Err(refuse(RefusalCode::NonAdditiveAggregate, "NL-2", "numeric total requires an additive interval-total dimension"));
    }
    if claim.values.is_empty() {
        return Err(refuse(RefusalCode::NotObservable, "G-EXEC", "no supported numeric cells are available"));
    }
    if scope == TotalScope::Complete && !metadata.coverage.missing().is_empty() {
        return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "complete total has coverage gaps; request a covered subtotal explicitly"));
    }
    let value = claim.values.values().try_fold(Rational::ZERO, |sum, value| sum.checked_add(*value))?;
    let ceiling = metadata.admission.ceiling();
    render_value(claim, NumericTotal { value, scope, metadata }, ceiling)
}

pub fn render_numeric_series(
    claim: Option<&NumericClaim>, request: &UseRequest,
) -> Result<Rendered<NumericSeriesView>, ClaimError> {
    let Some(claim) = claim else { return Ok(Rendered::NotFound); };
    match gate(claim)? {
        Rendered::NotFound => return Ok(Rendered::NotFound),
        Rendered::State { blocking } => return Ok(Rendered::State { blocking }),
        Rendered::Value { .. } => {},
    }
    let metadata = numeric_metadata(claim, request)?;
    let ceiling = metadata.admission.ceiling();
    render_value(claim, NumericSeriesView { values: claim.values.clone(), semantics: claim.semantics, metadata }, ceiling)
}

/// Gate disclosure and intended use before materializing either joined column.
/// An empty intersection is an empty paired view with missing coverage, never
/// a fabricated pair of zero values.
pub fn render_numeric_join(
    claim: Option<&NumericJoin>, request: &UseRequest,
) -> Result<Rendered<NumericJoinView>, ClaimError> {
    let Some(claim) = claim else { return Ok(Rendered::NotFound); };
    match gate(&claim.left)? {
        Rendered::NotFound => return Ok(Rendered::NotFound),
        Rendered::State { blocking } => return Ok(Rendered::State { blocking }),
        Rendered::Value { .. } => {},
    }
    let metadata = numeric_metadata(&claim.left, request)?;
    let ceiling = metadata.admission.ceiling();
    let values = claim.left.values.iter().map(|(cell, left)| {
        let right = claim.right_values.get(cell)
            .ok_or_else(|| invalid_series("identity join lost a paired value"))?;
        Ok((cell.clone(), (*left, *right)))
    }).collect::<Result<BTreeMap<_, _>, ClaimError>>()?;
    render_value(&claim.left, NumericJoinView { values, semantics: claim.left.semantics, metadata }, ceiling)
}

/// Gate the entire heat/weight lineage before exposing a population mean,
/// participating support, or the role-specific source identities.
pub fn render_numeric_mix(
    claim: Option<&NumericMix>, request: &UseRequest,
) -> Result<Rendered<NumericMixView>, ClaimError> {
    let Some(claim) = claim else { return Ok(Rendered::NotFound); };
    match gate(&claim.population)? {
        Rendered::NotFound => return Ok(Rendered::NotFound),
        Rendered::State { blocking } => return Ok(Rendered::State { blocking }),
        Rendered::Value { .. } => {},
    }
    let metadata = numeric_metadata(&claim.population, request)?;
    let ceiling = metadata.admission.ceiling();
    render_value(&claim.population, NumericMixView {
        values: claim.values.clone(), weight_semantics: claim.weights, rule: claim.rule.clone(),
        inputs: claim.inputs.clone(), metadata,
    }, ceiling)
}

macro_rules! exact_numeric {
    ($($name:ty),+ $(,)?) => {$(
        impl ClassifiedOutput for $name { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; }
    )+};
}
exact_numeric!(NumericClaim, ScalarSemantics, NumericProposition, NumericTransform, NumericMetadata, NumericTotal, NumericSeriesView, TotalScope);
exact_numeric!(NumericJoin, NumericJoinView);
exact_numeric!(NumericMix, NumericMixCell, NumericMixInput, NumericMixView);


// Private record codec access preserves the public numerical rendering boundary.
impl NumericClaim {
    pub(crate) fn record_input(&self) -> &ClaimInput { &self.input }
    pub(crate) fn record_source_ids(&self) -> impl Iterator<Item = &ClaimId> {
        self.sources.keys().filter_map(NumericSourceId::as_claim)
    }
    pub(crate) fn record_filing_sources(&self) -> impl Iterator<Item = &FilingSourceRef> {
        self.sources.values().filter_map(NumericSourceMetadata::filing)
    }
    pub(crate) fn record_has_filing_sources(&self) -> bool {
        self.sources.keys().any(|id| matches!(id, NumericSourceId::Filing(_)))
    }
    pub(crate) fn encode_record_payload(
        &self, out: &mut crate::record::Canonical,
    ) -> Result<(), crate::record::RecordError> {
        crate::record::encode_numeric(out, crate::record::RecordNumericSnapshot {
            input: &self.input, semantics: self.semantics, proposition: &self.proposition,
            values: &self.values, sources: &self.sources, transforms: &self.transforms,
            producer: self.producer.as_ref(),
        })
    }
}
