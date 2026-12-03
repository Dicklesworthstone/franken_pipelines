//! Source-bound candidate blocking and explicit comparison features (BD-072).
//!
//! This pure, bounded index neither authenticates sources nor admits an identity
//! join. An unavailable or incomparable field never becomes negative evidence.
//! Known disjoint commodity/state sets and disjoint validity intervals block a
//! pair; the receipt preserves every blocked identifier and all applicable causes.
//! Coordinate comparison uses explicit angular tolerances, never inferred metres.
use crate::{
    matching::{self, Comparison, Feature},
    normalization::{self, NamePolicy, NormalizationError, NormalizedName},
};
use fpline_claim::ScopeId;
use fpline_core::{ClassifiedOutput, Digest, OutputClass, WorldId, hash::hash};
use fpline_time::TimeInterval;
use fpline_units::Rational;
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
    fmt,
};

pub const MAX_PROFILES: usize = 4096;
pub const MAX_SET_MEMBERS: usize = 4096;
pub const MAX_UNIVERSE_MEMBERS: usize = 262_144;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Availability<T> {
    Available(T),
    Unavailable(ScopeId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CandidateError {
    MissingEvidence,
    TooManyProfiles,
    TooManyMembers,
    EmptySet,
    TooManyUniverseMembers,
    DuplicateProfile,
    ProfileIdentityConflict,
    WorldMismatch,
    InvalidCoordinate,
    InvalidTolerance,
    InvalidThreshold,
    InvalidName,
    Normalization(NormalizationError),
    NumericRange,
}
impl fmt::Display for CandidateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Normalization(error) => error.fmt(f),
            error => f.write_str(match error {
                Self::MissingEvidence => {
                    "candidate profile and policy require explicit source pins"
                }
                Self::TooManyProfiles => "candidate universe exceeds its profile bound",
                Self::TooManyMembers => "candidate feature set exceeds its member bound",
                Self::EmptySet => "unsupported empty feature set must be explicitly unavailable",
                Self::TooManyUniverseMembers => {
                    "candidate universe exceeds its aggregate member bound"
                }
                Self::DuplicateProfile => "candidate universe repeats a profile identifier",
                Self::ProfileIdentityConflict => {
                    "query rebinds a profile identifier already present in the universe"
                }
                Self::WorldMismatch => "candidate profiles require one explicit world",
                Self::InvalidCoordinate => "coordinate is outside geographic microdegree bounds",
                Self::InvalidTolerance => "angular coordinate tolerance exceeds its declared range",
                Self::InvalidThreshold => {
                    "Jaccard threshold must be an exact ratio between zero and one"
                }
                Self::InvalidName => "available name must be nonempty and within its byte bound",
                Self::NumericRange => "candidate arithmetic exceeds its exact representation",
                Self::Normalization(_) => unreachable!(),
            }),
        }
    }
}
impl std::error::Error for CandidateError {}
impl From<NormalizationError> for CandidateError {
    fn from(value: NormalizationError) -> Self {
        Self::Normalization(value)
    }
}

/// A set in one explicit identifier vocabulary. Equal-looking members in
/// different scheme revisions are incomparable, not disjoint or equal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComparableSet {
    scheme: ScopeId,
    members: BTreeSet<ScopeId>,
}
impl ComparableSet {
    pub fn new(
        scheme: ScopeId,
        members: impl IntoIterator<Item = ScopeId>,
    ) -> Result<Self, CandidateError> {
        let mut result = BTreeSet::new();
        for (index, member) in members.into_iter().enumerate() {
            if index >= MAX_SET_MEMBERS {
                return Err(CandidateError::TooManyMembers);
            }
            result.insert(member);
        }
        if result.is_empty() {
            return Err(CandidateError::EmptySet);
        }
        Ok(Self {
            scheme,
            members: result,
        })
    }
    pub fn scheme(&self) -> &ScopeId {
        &self.scheme
    }
    pub fn members(&self) -> &BTreeSet<ScopeId> {
        &self.members
    }
}

/// Geographic latitude/longitude, not projected x/y coordinates. Reference
/// identity includes the owner-declared datum/axis convention; no transform is
/// inferred from its spelling.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AngularCoordinates {
    reference: ScopeId,
    latitude_microdegrees: i32,
    longitude_microdegrees: i32,
}
impl AngularCoordinates {
    pub fn new(
        reference: ScopeId,
        latitude_microdegrees: i32,
        longitude_microdegrees: i32,
    ) -> Result<Self, CandidateError> {
        if !(-90_000_000..=90_000_000).contains(&latitude_microdegrees)
            || !(-180_000_000..=180_000_000).contains(&longitude_microdegrees)
        {
            return Err(CandidateError::InvalidCoordinate);
        }
        Ok(Self {
            reference,
            latitude_microdegrees,
            longitude_microdegrees,
        })
    }
    pub fn reference(&self) -> &ScopeId {
        &self.reference
    }
    pub const fn latitude_microdegrees(&self) -> i32 {
        self.latitude_microdegrees
    }
    pub const fn longitude_microdegrees(&self) -> i32 {
        self.longitude_microdegrees
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AngularTolerance {
    latitude_microdegrees: u32,
    longitude_microdegrees: u32,
}
impl AngularTolerance {
    pub fn new(
        latitude_microdegrees: u32,
        longitude_microdegrees: u32,
    ) -> Result<Self, CandidateError> {
        if latitude_microdegrees > 180_000_000 || longitude_microdegrees > 180_000_000 {
            return Err(CandidateError::InvalidTolerance);
        }
        Ok(Self {
            latitude_microdegrees,
            longitude_microdegrees,
        })
    }
    pub const fn latitude_microdegrees(&self) -> u32 {
        self.latitude_microdegrees
    }
    pub const fn longitude_microdegrees(&self) -> u32 {
        self.longitude_microdegrees
    }
}

#[derive(Clone)]
pub struct ProfileSpec {
    pub id: ScopeId,
    pub world: WorldId,
    pub valid: TimeInterval,
    /// Immutable source/extraction manifest supplied by its owner.
    pub source: Digest,
    pub name: Availability<String>,
    pub commodity: Availability<ComparableSet>,
    pub states: Availability<ComparableSet>,
    pub counties: Availability<ComparableSet>,
    pub coordinates: Availability<AngularCoordinates>,
}
impl fmt::Debug for ProfileSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProfileSpec").finish_non_exhaustive()
    }
}
#[derive(Clone, Eq, PartialEq)]
pub struct CandidateProfile {
    id: ScopeId,
    world: WorldId,
    valid: TimeInterval,
    source: Digest,
    name: Availability<String>,
    commodity: Availability<ComparableSet>,
    states: Availability<ComparableSet>,
    counties: Availability<ComparableSet>,
    coordinates: Availability<AngularCoordinates>,
    digest: Digest,
}
impl fmt::Debug for CandidateProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CandidateProfile").finish_non_exhaustive()
    }
}
impl CandidateProfile {
    pub fn new(spec: ProfileSpec) -> Result<Self, CandidateError> {
        nonzero(spec.source)?;
        if let Availability::Available(name) = &spec.name
            && (name.is_empty() || name.len() > normalization::MAX_NAME_BYTES)
        {
            return Err(CandidateError::InvalidName);
        }
        let mut out = Encoding::new(b"fpline.crosswalk.candidate-profile/1\0");
        out.text(spec.id.as_str());
        out.bytes(&spec.world.to_canonical_bytes());
        out.interval(spec.valid);
        out.digest(spec.source);
        out.available(&spec.name, |out, name| out.text(name));
        for values in [&spec.commodity, &spec.states, &spec.counties] {
            out.available(values, Encoding::set);
        }
        out.available(&spec.coordinates, |out, coordinates| {
            out.text(coordinates.reference.as_str());
            out.i64(i64::from(coordinates.latitude_microdegrees));
            out.i64(i64::from(coordinates.longitude_microdegrees));
        });
        Ok(Self {
            id: spec.id,
            world: spec.world,
            valid: spec.valid,
            source: spec.source,
            name: spec.name,
            commodity: spec.commodity,
            states: spec.states,
            counties: spec.counties,
            coordinates: spec.coordinates,
            digest: out.finish(),
        })
    }
    pub fn id(&self) -> &ScopeId {
        &self.id
    }
    pub fn world(&self) -> &WorldId {
        &self.world
    }
    pub const fn valid(&self) -> TimeInterval {
        self.valid
    }
    pub const fn source(&self) -> Digest {
        self.source
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
    pub fn name(&self) -> &Availability<String> {
        &self.name
    }
    pub fn commodity(&self) -> &Availability<ComparableSet> {
        &self.commodity
    }
    pub fn states(&self) -> &Availability<ComparableSet> {
        &self.states
    }
    pub fn counties(&self) -> &Availability<ComparableSet> {
        &self.counties
    }
    pub fn coordinates(&self) -> &Availability<AngularCoordinates> {
        &self.coordinates
    }
    fn member_count(&self) -> usize {
        [&self.commodity, &self.states, &self.counties]
            .into_iter()
            .map(|values| match values {
                Availability::Available(values) => values.members.len(),
                Availability::Unavailable(_) => 0,
            })
            .sum()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComparisonPolicy {
    id: ScopeId,
    source: Digest,
    names: NamePolicy,
    state_threshold: Rational,
    county_threshold: Rational,
    coordinate_reference: ScopeId,
    coordinate_tolerance: AngularTolerance,
    digest: Digest,
}
impl ComparisonPolicy {
    pub fn from_admitted(
        id: ScopeId,
        source: Digest,
        names: NamePolicy,
        state_threshold: Rational,
        county_threshold: Rational,
        coordinate_reference: ScopeId,
        coordinate_tolerance: AngularTolerance,
    ) -> Result<Self, CandidateError> {
        nonzero(source)?;
        for value in [state_threshold, county_threshold] {
            if value.numerator() < 0 || value.numerator().unsigned_abs() > value.denominator() {
                return Err(CandidateError::InvalidThreshold);
            }
        }
        let mut out = Encoding::new(b"fpline.crosswalk.comparison-policy/1\0");
        out.digest(function_digest());
        out.text(id.as_str());
        out.digest(source);
        out.digest(names.digest());
        out.rational(state_threshold);
        out.rational(county_threshold);
        out.text(coordinate_reference.as_str());
        out.u64(u64::from(coordinate_tolerance.latitude_microdegrees));
        out.u64(u64::from(coordinate_tolerance.longitude_microdegrees));
        Ok(Self {
            id,
            source,
            names,
            state_threshold,
            county_threshold,
            coordinate_reference,
            coordinate_tolerance,
            digest: out.finish(),
        })
    }
    pub fn id(&self) -> &ScopeId {
        &self.id
    }
    pub const fn source(&self) -> Digest {
        self.source
    }
    pub fn name_policy(&self) -> &NamePolicy {
        &self.names
    }
    pub const fn state_threshold(&self) -> Rational {
        self.state_threshold
    }
    pub const fn county_threshold(&self) -> Rational {
        self.county_threshold
    }
    pub fn coordinate_reference(&self) -> &ScopeId {
        &self.coordinate_reference
    }
    pub const fn coordinate_tolerance(&self) -> AngularTolerance {
        self.coordinate_tolerance
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}

/// Inverted postings are separated by vocabulary. Unknown or other-scheme
/// profiles stay outside the disjoint set and are conservatively retained.
#[derive(Clone, Debug, Default)]
struct SetIndex {
    known: BTreeMap<ScopeId, BTreeSet<ScopeId>>,
    postings: BTreeMap<(ScopeId, ScopeId), BTreeSet<ScopeId>>,
}
impl SetIndex {
    fn insert(&mut self, id: &ScopeId, values: &Availability<ComparableSet>) {
        if let Availability::Available(values) = values {
            self.known
                .entry(values.scheme.clone())
                .or_default()
                .insert(id.clone());
            for member in &values.members {
                self.postings
                    .entry((values.scheme.clone(), member.clone()))
                    .or_default()
                    .insert(id.clone());
            }
        }
    }
    fn disjoint(&self, query: &Availability<ComparableSet>) -> BTreeSet<ScopeId> {
        let Availability::Available(query) = query else {
            return BTreeSet::new();
        };
        let mut result = self.known.get(&query.scheme).cloned().unwrap_or_default();
        for member in &query.members {
            if let Some(shared) = self.postings.get(&(query.scheme.clone(), member.clone())) {
                for id in shared {
                    result.remove(id);
                }
            }
        }
        result
    }
}

#[derive(Clone)]
pub struct CandidateIndex {
    world: WorldId,
    profiles: BTreeMap<ScopeId, CandidateProfile>,
    commodity: SetIndex,
    states: SetIndex,
    digest: Digest,
}
impl fmt::Debug for CandidateIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CandidateIndex").finish_non_exhaustive()
    }
}
impl CandidateIndex {
    pub fn new(world: WorldId, profiles: Vec<CandidateProfile>) -> Result<Self, CandidateError> {
        if profiles.len() > MAX_PROFILES {
            return Err(CandidateError::TooManyProfiles);
        }
        let mut canonical = BTreeMap::new();
        let mut members = 0_usize;
        for profile in profiles {
            if profile.world != world {
                return Err(CandidateError::WorldMismatch);
            }
            members = members
                .checked_add(profile.member_count())
                .ok_or(CandidateError::NumericRange)?;
            if members > MAX_UNIVERSE_MEMBERS {
                return Err(CandidateError::TooManyUniverseMembers);
            }
            if canonical.insert(profile.id.clone(), profile).is_some() {
                return Err(CandidateError::DuplicateProfile);
            }
        }
        let mut commodity = SetIndex::default();
        let mut states = SetIndex::default();
        let mut out = Encoding::new(b"fpline.crosswalk.candidate-universe/1\0");
        out.bytes(&world.to_canonical_bytes());
        out.count(canonical.len());
        for (id, profile) in &canonical {
            out.digest(profile.digest);
            commodity.insert(id, &profile.commodity);
            states.insert(id, &profile.states);
        }
        Ok(Self {
            world,
            profiles: canonical,
            commodity,
            states,
            digest: out.finish(),
        })
    }
    pub fn world(&self) -> &WorldId {
        &self.world
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
    pub fn len(&self) -> usize {
        self.profiles.len()
    }
    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
    }

    /// Build one query's candidate set. Same-ID/same-content is an explicit self
    /// exclusion. Same-ID/different-content refuses a rebound input instead of
    /// silently treating a different vintage as the same profile.
    pub fn generate(
        &self,
        query: &CandidateProfile,
        policy: &ComparisonPolicy,
    ) -> Result<CandidateReceipt, CandidateError> {
        if query.world != self.world {
            return Err(CandidateError::WorldMismatch);
        }
        if self
            .profiles
            .get(&query.id)
            .is_some_and(|value| value.digest != query.digest)
        {
            return Err(CandidateError::ProfileIdentityConflict);
        }
        let query_name = normalize_name(&query.name, &policy.names)?;
        let disjoint_commodity = self.commodity.disjoint(&query.commodity);
        let disjoint_states = self.states.disjoint(&query.states);
        let mut pairs = Vec::new();
        let mut blocked = Vec::new();
        for (id, candidate) in &self.profiles {
            let mut causes = BTreeSet::new();
            if candidate.id == query.id {
                causes.insert(BlockReason::SameProfile);
            }
            if disjoint_commodity.contains(id) {
                causes.insert(BlockReason::CommodityDisjoint);
            }
            if disjoint_states.contains(id) {
                causes.insert(BlockReason::StatesDisjoint);
            }
            if query.valid.intersection(candidate.valid).is_none() {
                causes.insert(BlockReason::ValidityDisjoint);
            }
            if !causes.is_empty() {
                blocked.push(BlockedCandidate {
                    id: id.clone(),
                    causes,
                });
                continue;
            }
            pairs.push(compare_pair(
                query,
                &query_name,
                candidate,
                policy,
                self.digest,
            )?);
        }
        let mut out = Encoding::new(b"fpline.crosswalk.candidate-receipt/1\0");
        out.digest(function_digest());
        out.digest(self.digest);
        out.digest(query.digest);
        out.digest(policy.digest);
        out.count(self.profiles.len());
        out.count(pairs.len());
        for pair in &pairs {
            out.digest(pair.digest);
        }
        out.count(blocked.len());
        for row in &blocked {
            out.text(row.id.as_str());
            out.count(row.causes.len());
            for cause in &row.causes {
                out.byte(cause.tag());
            }
        }
        Ok(CandidateReceipt {
            universe_digest: self.digest,
            query_digest: query.digest,
            policy_digest: policy.digest,
            total_count: self.profiles.len(),
            pairs,
            blocked,
            digest: out.finish(),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum BlockReason {
    SameProfile,
    CommodityDisjoint,
    StatesDisjoint,
    ValidityDisjoint,
}
impl BlockReason {
    fn tag(self) -> u8 {
        match self {
            Self::SameProfile => 0,
            Self::CommodityDisjoint => 1,
            Self::StatesDisjoint => 2,
            Self::ValidityDisjoint => 3,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlockedCandidate {
    id: ScopeId,
    causes: BTreeSet<BlockReason>,
}
impl BlockedCandidate {
    pub fn id(&self) -> &ScopeId {
        &self.id
    }
    pub fn causes(&self) -> &BTreeSet<BlockReason> {
        &self.causes
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnavailableReason {
    QueryMissing,
    CandidateMissing,
    BothMissing,
    IncomparableScheme,
    IncomparableCoordinates,
    EmptyUnion,
}
impl UnavailableReason {
    fn identity(self) -> ScopeId {
        ScopeId::parse(match self {
            Self::QueryMissing => "xwalk-query-missing",
            Self::CandidateMissing => "xwalk-candidate-missing",
            Self::BothMissing => "xwalk-both-missing",
            Self::IncomparableScheme => "xwalk-incomparable-scheme",
            Self::IncomparableCoordinates => "xwalk-incomparable-coordinates",
            Self::EmptyUnion => "xwalk-empty-union",
        })
        .expect("fixed reason identity")
    }
    fn tag(self) -> u8 {
        match self {
            Self::QueryMissing => 0,
            Self::CandidateMissing => 1,
            Self::BothMissing => 2,
            Self::IncomparableScheme => 3,
            Self::IncomparableCoordinates => 4,
            Self::EmptyUnion => 5,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ComparisonDetail {
    Names {
        query: NormalizedName,
        candidate: NormalizedName,
    },
    SetOverlap {
        scheme: ScopeId,
        intersection: usize,
        union: usize,
        jaccard: Rational,
    },
    AngularCoordinates {
        reference: ScopeId,
        latitude_delta_microdegrees: u32,
        longitude_delta_microdegrees: u32,
    },
    Unavailable {
        reason: UnavailableReason,
        query_reason: Option<ScopeId>,
        candidate_reason: Option<ScopeId>,
        query_scheme: Option<ScopeId>,
        candidate_scheme: Option<ScopeId>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CandidatePair {
    candidate_id: ScopeId,
    query_profile_digest: Digest,
    candidate_profile_digest: Digest,
    comparisons: BTreeMap<Feature, Comparison>,
    details: BTreeMap<Feature, ComparisonDetail>,
    digest: Digest,
}
impl CandidatePair {
    pub fn candidate_id(&self) -> &ScopeId {
        &self.candidate_id
    }
    pub const fn query_profile_digest(&self) -> Digest {
        self.query_profile_digest
    }
    pub const fn candidate_profile_digest(&self) -> Digest {
        self.candidate_profile_digest
    }
    pub fn comparisons(&self) -> &BTreeMap<Feature, Comparison> {
        &self.comparisons
    }
    pub fn details(&self) -> &BTreeMap<Feature, ComparisonDetail> {
        &self.details
    }
    /// This comparison receipt is not history::candidate_input_digest. A source
    /// owner must admit it as evidence, bind the actual identifier/entity/validity
    /// and then score against that history input before requesting a guarded join.
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CandidateReceipt {
    universe_digest: Digest,
    query_digest: Digest,
    policy_digest: Digest,
    total_count: usize,
    pairs: Vec<CandidatePair>,
    blocked: Vec<BlockedCandidate>,
    digest: Digest,
}
impl CandidateReceipt {
    pub const fn universe_digest(&self) -> Digest {
        self.universe_digest
    }
    pub const fn query_digest(&self) -> Digest {
        self.query_digest
    }
    pub const fn policy_digest(&self) -> Digest {
        self.policy_digest
    }
    pub const fn total_count(&self) -> usize {
        self.total_count
    }
    pub fn pairs(&self) -> &[CandidatePair] {
        &self.pairs
    }
    pub fn blocked(&self) -> &[BlockedCandidate] {
        &self.blocked
    }
    pub fn blocked_for(&self, cause: BlockReason) -> usize {
        self.blocked
            .iter()
            .filter(|row| row.causes.contains(&cause))
            .count()
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}

fn normalize_name(
    value: &Availability<String>,
    policy: &NamePolicy,
) -> Result<Availability<NormalizedName>, CandidateError> {
    match value {
        Availability::Available(name) => Ok(Availability::Available(policy.normalize(name)?)),
        Availability::Unavailable(reason) => Ok(Availability::Unavailable(reason.clone())),
    }
}

fn absent<T>(
    query: &Availability<T>,
    candidate: &Availability<T>,
) -> Option<(Comparison, ComparisonDetail)> {
    let query_reason = match query {
        Availability::Unavailable(reason) => Some(reason.clone()),
        _ => None,
    };
    let candidate_reason = match candidate {
        Availability::Unavailable(reason) => Some(reason.clone()),
        _ => None,
    };
    let reason = match (&query_reason, &candidate_reason) {
        (Some(_), Some(_)) => UnavailableReason::BothMissing,
        (Some(_), None) => UnavailableReason::QueryMissing,
        (None, Some(_)) => UnavailableReason::CandidateMissing,
        (None, None) => return None,
    };
    Some((
        Comparison::Unavailable(reason.identity()),
        ComparisonDetail::Unavailable {
            reason,
            query_reason,
            candidate_reason,
            query_scheme: None,
            candidate_scheme: None,
        },
    ))
}

fn compare_sets(
    query: &Availability<ComparableSet>,
    candidate: &Availability<ComparableSet>,
    threshold: Option<Rational>,
) -> Result<(Comparison, ComparisonDetail), CandidateError> {
    if let Some(value) = absent(query, candidate) {
        return Ok(value);
    }
    let (Availability::Available(query), Availability::Available(candidate)) = (query, candidate)
    else {
        unreachable!("missing availability handled above");
    };
    if query.scheme != candidate.scheme {
        let reason = UnavailableReason::IncomparableScheme;
        return Ok((
            Comparison::Unavailable(reason.identity()),
            ComparisonDetail::Unavailable {
                reason,
                query_reason: None,
                candidate_reason: None,
                query_scheme: Some(query.scheme.clone()),
                candidate_scheme: Some(candidate.scheme.clone()),
            },
        ));
    }
    let ratio = matching::jaccard(&query.members, &candidate.members)
        .map_err(|_| CandidateError::NumericRange)?;
    let Some(ratio) = ratio else {
        let reason = UnavailableReason::EmptyUnion;
        return Ok((
            Comparison::Unavailable(reason.identity()),
            ComparisonDetail::Unavailable {
                reason,
                query_reason: None,
                candidate_reason: None,
                query_scheme: Some(query.scheme.clone()),
                candidate_scheme: Some(candidate.scheme.clone()),
            },
        ));
    };
    let intersection = query.members.intersection(&candidate.members).count();
    let union = query.members.len() + candidate.members.len() - intersection;
    let agrees = threshold.map_or(intersection > 0, |threshold| {
        compare_nonnegative(ratio, threshold) != Ordering::Less
    });
    Ok((
        if agrees {
            Comparison::Agree
        } else {
            Comparison::Disagree
        },
        ComparisonDetail::SetOverlap {
            scheme: query.scheme.clone(),
            intersection,
            union,
            jaccard: ratio,
        },
    ))
}

fn compare_coordinates(
    query: &Availability<AngularCoordinates>,
    candidate: &Availability<AngularCoordinates>,
    policy: &ComparisonPolicy,
) -> (Comparison, ComparisonDetail) {
    if let Some(value) = absent(query, candidate) {
        return value;
    }
    let (Availability::Available(query), Availability::Available(candidate)) = (query, candidate)
    else {
        unreachable!("missing availability handled above");
    };
    if query.reference != candidate.reference || query.reference != policy.coordinate_reference {
        let reason = UnavailableReason::IncomparableCoordinates;
        return (
            Comparison::Unavailable(reason.identity()),
            ComparisonDetail::Unavailable {
                reason,
                query_reason: None,
                candidate_reason: None,
                query_scheme: Some(query.reference.clone()),
                candidate_scheme: Some(candidate.reference.clone()),
            },
        );
    }
    let latitude = (i64::from(query.latitude_microdegrees)
        - i64::from(candidate.latitude_microdegrees))
    .unsigned_abs() as u32;
    let raw_longitude = (i64::from(query.longitude_microdegrees)
        - i64::from(candidate.longitude_microdegrees))
    .unsigned_abs() as u32;
    let longitude = raw_longitude.min(360_000_000 - raw_longitude);
    let agrees = latitude <= policy.coordinate_tolerance.latitude_microdegrees
        && longitude <= policy.coordinate_tolerance.longitude_microdegrees;
    (
        if agrees {
            Comparison::Agree
        } else {
            Comparison::Disagree
        },
        ComparisonDetail::AngularCoordinates {
            reference: query.reference.clone(),
            latitude_delta_microdegrees: latitude,
            longitude_delta_microdegrees: longitude,
        },
    )
}

fn compare_pair(
    query: &CandidateProfile,
    query_name: &Availability<NormalizedName>,
    candidate: &CandidateProfile,
    policy: &ComparisonPolicy,
    universe_digest: Digest,
) -> Result<CandidatePair, CandidateError> {
    let candidate_name = normalize_name(&candidate.name, &policy.names)?;
    let names = if let Some(value) = absent(query_name, &candidate_name) {
        value
    } else {
        let (Availability::Available(query), Availability::Available(candidate)) =
            (query_name, &candidate_name)
        else {
            unreachable!("missing availability handled above");
        };
        (
            if query == candidate {
                Comparison::Agree
            } else {
                Comparison::Disagree
            },
            ComparisonDetail::Names {
                query: query.clone(),
                candidate: candidate.clone(),
            },
        )
    };
    let mut comparisons = BTreeMap::new();
    let mut details = BTreeMap::new();
    for (feature, (comparison, detail)) in [
        (Feature::Name, names),
        (
            Feature::Commodity,
            compare_sets(&query.commodity, &candidate.commodity, None)?,
        ),
        (
            Feature::States,
            compare_sets(
                &query.states,
                &candidate.states,
                Some(policy.state_threshold),
            )?,
        ),
        (
            Feature::Counties,
            compare_sets(
                &query.counties,
                &candidate.counties,
                Some(policy.county_threshold),
            )?,
        ),
        (
            Feature::Coordinates,
            compare_coordinates(&query.coordinates, &candidate.coordinates, policy),
        ),
    ] {
        comparisons.insert(feature, comparison);
        details.insert(feature, detail);
    }
    let mut out = Encoding::new(b"fpline.crosswalk.candidate-pair/1\0");
    out.digest(function_digest());
    out.digest(universe_digest);
    out.digest(query.digest);
    out.digest(candidate.digest);
    out.digest(policy.digest);
    for (feature, comparison) in &comparisons {
        out.byte(feature_tag(*feature));
        match comparison {
            Comparison::Agree => out.byte(0),
            Comparison::Disagree => out.byte(1),
            Comparison::Unavailable(reason) => {
                out.byte(2);
                out.text(reason.as_str());
            }
        }
        out.detail(&details[feature]);
    }
    Ok(CandidatePair {
        candidate_id: candidate.id.clone(),
        query_profile_digest: query.digest,
        candidate_profile_digest: candidate.digest,
        comparisons,
        details,
        digest: out.finish(),
    })
}

// Continued fractions compare the full Rational domain without multiplying a
// source denominator by a set count. Every argument here is nonnegative.
fn compare_nonnegative(left: Rational, right: Rational) -> Ordering {
    let (mut a, mut b) = (left.numerator().unsigned_abs(), left.denominator());
    let (mut c, mut d) = (right.numerator().unsigned_abs(), right.denominator());
    let mut reverse = false;
    loop {
        let whole = (a / b).cmp(&(c / d));
        if whole != Ordering::Equal {
            return if reverse { whole.reverse() } else { whole };
        }
        let (remainder_a, remainder_c) = (a % b, c % d);
        if remainder_a == 0 || remainder_c == 0 {
            let result = remainder_a.cmp(&remainder_c);
            return if reverse { result.reverse() } else { result };
        }
        (a, b) = (b, remainder_a);
        (c, d) = (d, remainder_c);
        reverse = !reverse;
    }
}

fn nonzero(value: Digest) -> Result<(), CandidateError> {
    if value.as_bytes() == &[0; 32] {
        Err(CandidateError::MissingEvidence)
    } else {
        Ok(())
    }
}
fn feature_tag(value: Feature) -> u8 {
    match value {
        Feature::Name => 0,
        Feature::Commodity => 1,
        Feature::States => 2,
        Feature::Counties => 3,
        Feature::Coordinates => 4,
    }
}
pub fn function_digest() -> Digest {
    let mut out = Encoding::new(b"fpline.crosswalk.candidate-function/1\0");
    out.digest(hash(include_bytes!("candidates.rs")));
    out.digest(normalization::function_digest());
    out.digest(matching::function_digest());
    out.finish()
}

struct Encoding(Vec<u8>);
impl Encoding {
    fn new(domain: &[u8]) -> Self {
        Self(domain.to_vec())
    }
    fn byte(&mut self, value: u8) {
        self.0.push(value);
    }
    fn count(&mut self, value: usize) {
        self.u64(value as u64);
    }
    fn u64(&mut self, value: u64) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }
    fn i64(&mut self, value: i64) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }
    fn bytes(&mut self, value: &[u8]) {
        self.count(value.len());
        self.0.extend_from_slice(value);
    }
    fn text(&mut self, value: &str) {
        self.bytes(value.as_bytes());
    }
    fn digest(&mut self, value: Digest) {
        self.0.extend_from_slice(value.as_bytes());
    }
    fn rational(&mut self, value: Rational) {
        self.0.extend_from_slice(&value.numerator().to_le_bytes());
        self.0.extend_from_slice(&value.denominator().to_le_bytes());
    }
    fn interval(&mut self, value: TimeInterval) {
        self.i64(value.start().unix_seconds());
        self.i64(value.end().unix_seconds());
    }
    fn available<T>(&mut self, value: &Availability<T>, encode: impl FnOnce(&mut Self, &T)) {
        match value {
            Availability::Available(value) => {
                self.byte(0);
                encode(self, value);
            }
            Availability::Unavailable(reason) => {
                self.byte(1);
                self.text(reason.as_str());
            }
        }
    }
    fn set(&mut self, value: &ComparableSet) {
        self.text(value.scheme.as_str());
        self.count(value.members.len());
        for member in &value.members {
            self.text(member.as_str());
        }
    }
    fn optional_id(&mut self, value: &Option<ScopeId>) {
        match value {
            None => self.byte(0),
            Some(value) => {
                self.byte(1);
                self.text(value.as_str());
            }
        }
    }
    fn detail(&mut self, value: &ComparisonDetail) {
        match value {
            ComparisonDetail::Names { query, candidate } => {
                self.byte(0);
                self.text(query.as_str());
                self.text(candidate.as_str());
            }
            ComparisonDetail::SetOverlap {
                scheme,
                intersection,
                union,
                jaccard,
            } => {
                self.byte(1);
                self.text(scheme.as_str());
                self.count(*intersection);
                self.count(*union);
                self.rational(*jaccard);
            }
            ComparisonDetail::AngularCoordinates {
                reference,
                latitude_delta_microdegrees,
                longitude_delta_microdegrees,
            } => {
                self.byte(2);
                self.text(reference.as_str());
                self.u64(u64::from(*latitude_delta_microdegrees));
                self.u64(u64::from(*longitude_delta_microdegrees));
            }
            ComparisonDetail::Unavailable {
                reason,
                query_reason,
                candidate_reason,
                query_scheme,
                candidate_scheme,
            } => {
                self.byte(3);
                self.byte(reason.tag());
                for id in [
                    query_reason,
                    candidate_reason,
                    query_scheme,
                    candidate_scheme,
                ] {
                    self.optional_id(id);
                }
            }
        }
    }
    fn finish(self) -> Digest {
        hash(&self.0)
    }
}
impl ClassifiedOutput for CandidateReceipt {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
