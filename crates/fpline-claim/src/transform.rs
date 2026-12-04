use crate::{
    Calibration, ClaimError, ClaimState, Coverage, Evidence, EvidenceClass, Purpose,
    QueryCut, RefusalCode, ScopeId, Support, TransformId, Ceiling, TemporalResolution, error::refuse,
};
use fpline_units::{BasisId, Digest, WorldId, hash};
use fpline_time::{AvailabilityTime, TimeInterval};
use fpline_money::Ccy;
use fpline_units::{HvBasis, KindId, Rational, WaterBasis};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Operator { Pointwise, AdditiveUnion, Integrate, SpatialAggregate, IdentityJoin, Pushforward }
impl Operator {
    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "pointwise" => Self::Pointwise, "additive_union" => Self::AdditiveUnion,
            "integrate" => Self::Integrate, "spatial_aggregate" => Self::SpatialAggregate,
            "identity_join" => Self::IdentityJoin, "pushforward" => Self::Pushforward,
            _ => return None,
        })
    }
    fn rules(self) -> [&'static str; 5] {
        match self {
            Self::Pointwise => ["intersection", "shared_support", "intersection", "volume_times_heating_value", "qualified_joint_law"],
            Self::AdditiveUnion => ["union", "overlap_once", "intersection", "same_additive_kind_and_basis", "dependence_retained"],
            Self::Integrate => ["interval", "measured_duration", "intersection", "rate_times_duration", "dependence_retained"],
            Self::SpatialAggregate => ["disjoint_union", "populations_preserve_gaps", "intersection", "additive_or_energy_weighted_heat", "qualified_joint_law"],
            Self::IdentityJoin => ["matching_identities", "unmatched_are_missing", "intersection", "preserve_operand_kinds", "dependence_retained"],
            Self::Pushforward => ["declared_map", "mapped_coverage", "qualified_map", "map_preserves_kind_and_basis", "qualified_map"],
        }
    }
    fn roles(self) -> &'static [InputRole] {
        match self {
            Self::Pointwise => &[InputRole::Flow, InputRole::HeatingValue],
            Self::IdentityJoin => &[InputRole::Left, InputRole::Right],
            Self::AdditiveUnion => &[InputRole::Series],
            Self::SpatialAggregate => &[InputRole::Population],
            Self::Integrate => &[InputRole::Rate],
            Self::Pushforward => &[InputRole::Input, InputRole::Map],
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum InputRole { Flow, HeatingValue, Left, Right, Series, Population, Rate, Input, Map }
impl InputRole {
    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "flow" => Self::Flow, "heating_value" => Self::HeatingValue, "left" => Self::Left, "right" => Self::Right,
            "series" => Self::Series, "population" => Self::Population, "rate" => Self::Rate, "input" => Self::Input,
            "map" => Self::Map, _ => return None,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransformContract {
    id: TransformId,
    operator: Operator,
    support_mapping: String,
    required_input_roles: Vec<InputRole>,
    coverage_rule: String,
    validity_rule: String,
    dimensional_contract: String,
    uncertainty_dependence: String,
    digest: Digest,
}
impl TransformContract {
    pub fn id(&self) -> &TransformId { &self.id }
    pub const fn operator(&self) -> Operator { self.operator }
    pub fn support_mapping(&self) -> &str { &self.support_mapping }
    pub fn required_input_roles(&self) -> &[InputRole] { &self.required_input_roles }
    pub fn coverage_rule(&self) -> &str { &self.coverage_rule }
    pub fn validity_rule(&self) -> &str { &self.validity_rule }
    pub fn dimensional_contract(&self) -> &str { &self.dimensional_contract }
    pub fn uncertainty_dependence(&self) -> &str { &self.uncertainty_dependence }
    pub const fn digest(&self) -> Digest { self.digest }
}

const MAX_TRANSFORM_BYTES: usize = 4 * 1024 * 1024;
type Row = BTreeMap<String, Atom>;
#[derive(Clone, Debug)]
enum Atom { Token(String), Integer(u64), Tokens(Vec<String>) }
fn fields(row: &str, table: &Row, allowed: &[&str]) -> Result<(), ClaimError> {
    for field in table.keys() {
        if !allowed.contains(&field.as_str()) { return Err(ClaimError::registry(row, field, "unknown field")); }
    }
    for field in allowed {
        if !table.contains_key(*field) { return Err(ClaimError::registry(row, field, "required field is missing")); }
    }
    Ok(())
}
fn text<'a>(row: &str, table: &'a Row, field: &str) -> Result<&'a str, ClaimError> {
    match table.get(field) {
        Some(Atom::Token(value)) => Ok(value),
        _ => Err(ClaimError::registry(row, field, "expected nonempty token string")),
    }
}
fn positive(row: &str, table: &Row, field: &str) -> Result<u64, ClaimError> {
    match table.get(field) {
        Some(Atom::Integer(value)) if *value > 0 => Ok(*value),
        _ => Err(ClaimError::registry(row, field, "expected positive integer")),
    }
}
fn quoted(value: &str) -> Option<String> {
    let text = value.strip_prefix('"')?.strip_suffix('"')?;
    if text.is_empty() || text.len() > 256 || !text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b,b'_' | b'.' | b':' | b'-')) { return None; }
    Some(text.into())
}
/// This K-layer reader admits only the manifest's bounded ASCII interchange
/// profile. It is intentionally narrower than the S0 registry's general TOML.
fn parse_manifest(source: &str) -> Result<(Row, Vec<Row>), ClaimError> {
    if source.len() > MAX_TRANSFORM_BYTES || !source.is_ascii() {
        return Err(ClaimError::registry("<document>", "<syntax>", "expected bounded ASCII transform manifest"));
    }
    let mut header = Row::new();
    let mut rows: Vec<Row> = Vec::new();
    for (index, raw) in source.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() { continue; }
        if line == "[[transforms]]" {
            if rows.len() >= 6 { return Err(ClaimError::registry("<document>", "transforms", "at most six operator rows")); }
            rows.push(Row::new()); continue;
        }
        let row_name = format!("line {}", index+1);
        let (key, rhs) = line.split_once('=').ok_or_else(|| ClaimError::registry(&row_name, "<syntax>", "expected assignment"))?;
        let key = key.trim();
        if key.is_empty() || !key.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
            return Err(ClaimError::registry(&row_name, "<syntax>", "unsupported key"));
        }
        let rhs = rhs.trim();
        let atom = if rhs.starts_with('[') {
            let body = rhs.strip_prefix('[').and_then(|s| s.strip_suffix(']')).ok_or_else(|| ClaimError::registry(&row_name,key,"expected single-line roles array"))?;
            if body.trim().is_empty() { Atom::Tokens(Vec::new()) }
            else {
                let mut tokens = body.split(',').map(|s| quoted(s.trim()).ok_or_else(|| ClaimError::registry(&row_name,key,"expected unescaped role token"))).collect::<Result<Vec<_>,_>>()?;
                tokens.sort();
                if tokens.windows(2).any(|p| p[0] == p[1]) { return Err(ClaimError::registry(&row_name,key,"duplicate role")); }
                Atom::Tokens(tokens)
            }
        } else if let Some(token) = quoted(rhs) { Atom::Token(token) }
        else {
            if rhs.is_empty() || !rhs.bytes().all(|b| b.is_ascii_digit()) || (rhs.len() > 1 && rhs.starts_with('0')) {
                return Err(ClaimError::registry(&row_name,key,"unsupported value; only canonical integers and unescaped tokens are admitted"));
            }
            let value = rhs.parse::<u64>().map_err(|_| ClaimError::registry(&row_name,key,"integer overflow"))?;
            if value > i64::MAX as u64 { return Err(ClaimError::registry(&row_name,key,"outside neutral registry integer domain")); }
            Atom::Integer(value)
        };
        let table = rows.last_mut().unwrap_or(&mut header);
        if table.insert(key.into(), atom).is_some() { return Err(ClaimError::registry(&row_name,key,"duplicate key")); }
    }
    Ok((header, rows))
}
fn render_row(row: &Row) -> String {
    let mut out = String::new();
    for (key,value) in row {
        out.push_str(key); out.push_str(" = ");
        match value {
            Atom::Token(value) => { out.push('"'); out.push_str(value); out.push('"'); },
            Atom::Integer(value) => out.push_str(&value.to_string()),
            Atom::Tokens(values) => {
                out.push('[');
                for (i,value) in values.iter().enumerate() {
                    if i > 0 { out.push_str(", "); }
                    out.push('"'); out.push_str(value); out.push('"');
                }
                out.push(']');
            }
        }
        out.push('\n');
    }
    out
}

/// Registry parsing is strict, canonical and bounded. Text describes a
/// contract; only a matching external qualification witness admits its use.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransformRegistry {
    contracts: BTreeMap<TransformId, TransformContract>,
    epoch: u64,
    canonical: String,
    digest: Digest,
}
impl TransformRegistry {
    pub fn load(source: &str) -> Result<Self, ClaimError> {
        let (header, rows) = parse_manifest(source)?;
        fields("<document>", &header, &["registry", "schema_version", "epoch"])?;
        if text("<document>", &header, "registry")? != "transforms" || positive("<document>", &header, "schema_version")? != 1 {
            return Err(ClaimError::registry("<document>", "schema_version", "expected transforms registry version 1"));
        }
        let epoch = positive("<document>", &header, "epoch")?;
        let mut contracts = BTreeMap::new();
        let mut operators = BTreeSet::new();
        let mut ordered = BTreeMap::new();
        for table in rows {
            let id_text = text("<row>", &table, "id")?;
            fields(id_text, &table, &["id", "operator", "support_mapping", "required_input_roles", "coverage_rule", "validity_rule", "dimensional_contract", "uncertainty_dependence", "spec_ref"])?;
            let id = TransformId::parse(id_text).map_err(|e| ClaimError::registry(id_text, "id", e.to_string()))?;
            let op_text = text(id_text, &table, "operator")?;
            let operator = Operator::parse(op_text).ok_or_else(|| ClaimError::registry(id_text, "operator", "unsupported operator"))?;
            if id_text != format!("transform.{op_text}") { return Err(ClaimError::registry(id_text,"id","identity must match registered operator")); }
            if !operators.insert(operator) { return Err(ClaimError::registry(id_text, "operator", "duplicate operator")); }
            if text(id_text, &table, "spec_ref")? != "spec:BD-032" { return Err(ClaimError::registry(id_text,"spec_ref","wrong specification reference")); }
            let rule_fields = ["support_mapping", "coverage_rule", "validity_rule", "dimensional_contract", "uncertainty_dependence"];
            for (field, expected) in rule_fields.into_iter().zip(operator.rules()) {
                if text(id_text, &table, field)? != expected { return Err(ClaimError::registry(id_text, field, format!("operator requires {expected}"))); }
            }
            let Some(Atom::Tokens(role_values)) = table.get("required_input_roles") else { return Err(ClaimError::registry(id_text, "required_input_roles", "expected roles array")); };
            let roles = role_values.iter().map(|role| InputRole::parse(role).ok_or_else(|| ClaimError::registry(id_text,"required_input_roles","unknown role"))).collect::<Result<Vec<_>,_>>()?;
            if roles != operator.roles() { return Err(ClaimError::registry(id_text,"required_input_roles","operator role set mismatch")); }
            let contract = TransformContract {
                id: id.clone(), operator, support_mapping: text(id_text, &table, "support_mapping")?.into(),
                required_input_roles: roles, coverage_rule: text(id_text, &table, "coverage_rule")?.into(),
                validity_rule: text(id_text, &table, "validity_rule")?.into(),
                dimensional_contract: text(id_text, &table, "dimensional_contract")?.into(),
                uncertainty_dependence: text(id_text, &table, "uncertainty_dependence")?.into(),
                digest: hash(render_row(&table).as_bytes()),
            };
            if contracts.insert(id.clone(), contract).is_some() { return Err(ClaimError::registry(id_text,"id","duplicate transform identity")); }
            ordered.insert(id, table);
        }
        if operators.len() != 6 { return Err(ClaimError::registry("<document>","transforms","all six initial operators are required")); }
        let mut canonical = render_row(&header);
        for row in ordered.into_values() { canonical.push_str("\n[[transforms]]\n"); canonical.push_str(&render_row(&row)); }
        if canonical.len() > MAX_TRANSFORM_BYTES { return Err(ClaimError::registry("<document>","<canonical>","canonical document exceeds replay bound")); }
        let digest = hash(canonical.as_bytes());
        Ok(Self { contracts, epoch, canonical, digest })
    }
    pub fn contracts(&self) -> &BTreeMap<TransformId, TransformContract> { &self.contracts }
    pub const fn epoch(&self) -> u64 { self.epoch }
    pub const fn digest(&self) -> Digest { self.digest }
    pub fn canonical_toml(&self) -> &str { &self.canonical }
    pub fn contract(&self, id: &TransformId) -> Result<&TransformContract, ClaimError> {
        self.contracts.get(id).ok_or_else(|| refuse(RefusalCode::Laundering, "NL-2", "unregistered transform"))
    }
    pub fn qualify(&self, id: &TransformId, witness: &TransformWitness, cut: &QueryCut) -> Result<QualifiedTransform, ClaimError> {
        let contract = self.contract(id)?;
        if witness.registry_digest != self.digest || witness.contract_digest != contract.digest
            || witness.status != QualificationStatus::Passed || witness.receipt.as_bytes().iter().all(|b| *b == 0) {
            return Err(refuse(RefusalCode::Laundering, "NL-2", "qualification does not bind this registry revision and exact contract"));
        }
        if witness.admitted_sequence > cut.sequence() || !witness.availability.available_by(cut.at()) {
            return Err(refuse(RefusalCode::AvailabilityLookahead, "NL-2", "transform qualification is outside the decision cut"));
        }
        if !witness.validity.contains(cut.at()) {
            return Err(refuse(RefusalCode::OutsideValidity, "NL-2", "transform qualification is outside its validity interval"));
        }
        Ok(QualifiedTransform {
            contract: contract.clone(), registry_digest: self.digest, witness: witness.receipt,
            validity: witness.validity, scope: witness.scope.clone(), purpose: witness.purpose, cut: cut.clone(),
        })
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QualificationStatus { Passed, Pending, Failed }
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransformWitness {
    pub registry_digest: Digest,
    pub contract_digest: Digest,
    pub receipt: Digest,
    pub status: QualificationStatus,
    pub validity: TimeInterval,
    pub scope: ScopeId,
    pub purpose: Purpose,
    pub admitted_sequence: u64,
    pub availability: AvailabilityTime,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QualifiedTransform {
    contract: TransformContract,
    registry_digest: Digest,
    witness: Digest,
    validity: TimeInterval,
    scope: ScopeId,
    purpose: Purpose,
    cut: QueryCut,
}
impl QualifiedTransform {
    pub fn contract(&self) -> &TransformContract { &self.contract }
    pub const fn registry_digest(&self) -> Digest { self.registry_digest }
    pub const fn witness(&self) -> Digest { self.witness }
    pub fn cut(&self) -> &QueryCut { &self.cut }
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum DimensionKind {
    Quantity { kind: KindId, basis: BasisId },
    Rate { total: KindId, basis: BasisId },
    HeatingValue { gas_basis: BasisId, energy_basis: BasisId },
    Money { currency: Ccy },
}
/// A declared dimension. Legacy constructors leave gas water and heating-value
/// bases unspecified; numerical gas/heat conversion must require the explicit
/// constructors below instead of treating absence as a dry or gross basis.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Dimension {
    kind: DimensionKind,
    gas_water: Option<WaterBasis>,
    heating_basis: Option<HvBasis>,
}
impl Dimension {
    /// Exact monetary totals in major currency units. Currency is part of the
    /// dimension; neither physical-unit conversion nor implicit FX applies.
    pub const fn money(currency: Ccy) -> Self {
        Self { kind: DimensionKind::Money { currency }, gas_water: None, heating_basis: None }
    }
    pub const fn money_currency(&self) -> Option<Ccy> {
        match &self.kind { DimensionKind::Money { currency } => Some(*currency), _ => None }
    }
    pub const fn quantity(kind: KindId, basis: BasisId) -> Self {
        Self { kind: DimensionKind::Quantity { kind, basis }, gas_water: None, heating_basis: None }
    }
    pub const fn rate(total: KindId, basis: BasisId) -> Self {
        Self { kind: DimensionKind::Rate { total, basis }, gas_water: None, heating_basis: None }
    }
    pub const fn heating_value(gas_basis: BasisId, energy_basis: BasisId) -> Self {
        Self { kind: DimensionKind::HeatingValue { gas_basis, energy_basis }, gas_water: None, heating_basis: None }
    }
    pub const fn gas_volume(basis: BasisId, water: WaterBasis) -> Self {
        Self { kind: DimensionKind::Quantity { kind: KindId::GasVolume, basis }, gas_water: Some(water), heating_basis: None }
    }
    pub const fn gas_volume_rate(basis: BasisId, water: WaterBasis) -> Self {
        Self { kind: DimensionKind::Rate { total: KindId::GasVolume, basis }, gas_water: Some(water), heating_basis: None }
    }
    pub const fn heating_value_with_basis(
        gas_basis: BasisId, energy_basis: BasisId, water: WaterBasis, heat: HvBasis,
    ) -> Self {
        Self { kind: DimensionKind::HeatingValue { gas_basis, energy_basis }, gas_water: Some(water), heating_basis: Some(heat) }
    }
    pub fn quantity_kind_and_basis(&self) -> Option<(KindId, &BasisId)> {
        match &self.kind { DimensionKind::Quantity { kind, basis } => Some((*kind, basis)), _ => None }
    }
    pub fn rate_kind_and_basis(&self) -> Option<(KindId, &BasisId)> {
        match &self.kind { DimensionKind::Rate { total, basis } => Some((*total, basis)), _ => None }
    }
    pub fn heating_bases(&self) -> Option<(&BasisId, &BasisId)> {
        match &self.kind { DimensionKind::HeatingValue { gas_basis, energy_basis } => Some((gas_basis, energy_basis)), _ => None }
    }
    pub const fn gas_water_basis(&self) -> Option<WaterBasis> { self.gas_water }
    pub const fn heating_value_basis(&self) -> Option<HvBasis> { self.heating_basis }
    pub fn additive(&self) -> bool {
        matches!(self.kind, DimensionKind::Money { .. }
            | DimensionKind::Quantity { kind: KindId::GasVolume | KindId::Energy | KindId::LiquidVolume | KindId::VolumeDistance | KindId::FractionDelta | KindId::TempDelta, .. })
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DataOrigin { Public, NonPublic, Simulation }
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClaimInputParts {
    pub evidence: Evidence,
    pub state: ClaimState,
    pub coverage: Coverage,
    pub validity: TimeInterval,
    pub dimension: Dimension,
    pub role: InputRole,
    pub world: WorldId,
    pub calibration: Calibration,
    pub origin: DataOrigin,
    pub resolution: TemporalResolution,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClaimInput { parts: ClaimInputParts }
impl ClaimInput {
    pub fn new(parts: ClaimInputParts) -> Result<Self, ClaimError> {
        if !parts.state.matches_evidence(&parts.evidence) || !parts.state.matches_validity(parts.validity) {
            return Err(refuse(RefusalCode::Laundering, "NL-5", "state was not computed from this evidence and validity snapshot"));
        }
        // Coverage is not an input to ClaimState::evaluate or guard_use. Enforce
        // its evidence cap here before the source can enter either numeric or
        // metadata composition, without silently rebinding its admitted state.
        if !parts.coverage.imputed().is_empty() && parts.evidence.ceiling() > Ceiling::Uncalibrated {
            return Err(refuse(RefusalCode::Laundering, "NL-2", "imputed coverage requires admitted evidence at or below the uncalibrated ceiling"));
        }
        if let Some(record) = parts.calibration.original()
            && (record.scope() != parts.evidence.scope() || record.support() != parts.coverage.domain()) {
            return Err(refuse(RefusalCode::Laundering, "NL-4", "calibration support and scope do not match the input"));
        }
        if let EvidenceClass::ModelledCalibrated { calibration } = parts.evidence.class()
            && parts.evidence.ceiling() >= Ceiling::ModelledCalibrated
            && !parts.calibration.original().is_some_and(|r| r.id() == calibration && matches!(parts.evidence.color(), crate::Color::Validated { datasets, .. } if datasets.contains(&r.record_digest()))) {
            return Err(refuse(RefusalCode::Laundering, "NL-4", "the modelled calibration record is absent or mismatched"));
        }
        Ok(Self { parts })
    }
    pub fn parts(&self) -> &ClaimInputParts { &self.parts }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WeightBasis { Energy, Volume, Moles, Mass }
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MixRule {
    pub id: ScopeId,
    pub witness: Digest,
    pub weight_basis: WeightBasis,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MappingRequest {
    Natural,
    Integrate { domain: Support },
    IdentityJoin { domain: Support },
    ShiftSeconds { seconds: i64, map_receipt: Digest },
    WeightedMix { rule: MixRule },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DerivedState {
    evidence: Evidence,
    state: ClaimState,
    coverage: Coverage,
    validity: TimeInterval,
    dimension: Dimension,
    world: WorldId,
    origin: DataOrigin,
    resolution: TemporalResolution,
    transform: TransformId,
    registry_digest: Digest,
    qualification: Digest,
}
impl DerivedState {
    pub fn evidence(&self) -> &Evidence { &self.evidence }
    pub fn state(&self) -> &ClaimState { &self.state }
    pub fn coverage(&self) -> &Coverage { &self.coverage }
    pub const fn validity(&self) -> TimeInterval { self.validity }
    pub fn dimension(&self) -> &Dimension { &self.dimension }
    pub fn transform(&self) -> &TransformId { &self.transform }
    pub const fn registry_digest(&self) -> Digest { self.registry_digest }
    pub const fn qualification(&self) -> Digest { self.qualification }
    pub const fn calibration(&self) -> Calibration { Calibration::Uncalibrated }
    pub fn into_input(self, role: InputRole) -> ClaimInput {
        ClaimInput { parts: ClaimInputParts {
            evidence: self.evidence, state: self.state, coverage: self.coverage, validity: self.validity,
            dimension: self.dimension, role, world: self.world, calibration: Calibration::Uncalibrated, origin: self.origin, resolution: self.resolution,
        }}
    }
}

fn common_dimension(inputs: &[&ClaimInput]) -> Result<Dimension, ClaimError> {
    let dimension = inputs[0].parts.dimension.clone();
    if inputs.iter().any(|input| input.parts.dimension.kind != dimension.kind) {
        if inputs.iter().all(|input| input.parts.dimension.money_currency().is_some()) {
            return Err(refuse(RefusalCode::CurrencyMismatch, "NL-2/38.6", "monetary input currencies differ; an explicit FX Claim is required"));
        }
        return Err(refuse(RefusalCode::BasisMismatch, "NL-19", "input dimensions or registered bases differ"));
    }
    if inputs.iter().any(|input| input.parts.dimension.gas_water != dimension.gas_water
        || input.parts.dimension.heating_basis != dimension.heating_basis) {
        return Err(refuse(RefusalCode::HeatingValueOrEosMismatch, "NL-19", "input water or heating-value bases differ or are incompletely specified"));
    }
    Ok(dimension)
}
fn pointwise_dimension(inputs: &[&ClaimInput]) -> Result<Dimension, ClaimError> {
    let flow = inputs.iter().find(|i| i.parts.role == InputRole::Flow).ok_or_else(|| ClaimError::invalid("roles", "flow input missing"))?;
    let heat = inputs.iter().find(|i| i.parts.role == InputRole::HeatingValue).ok_or_else(|| ClaimError::invalid("roles", "heating value input missing"))?;
    let DimensionKind::HeatingValue { gas_basis, energy_basis } = &heat.parts.dimension.kind else {
        return Err(refuse(RefusalCode::BasisMismatch, "NL-19", "the heating-value role requires a heating-value dimension"));
    };
    let (basis, is_rate) = match &flow.parts.dimension.kind {
        DimensionKind::Quantity { kind: KindId::GasVolume, basis } => (basis, false),
        DimensionKind::Rate { total: KindId::GasVolume, basis } => (basis, true),
        _ => return Err(refuse(RefusalCode::BasisMismatch, "NL-19", "the flow role requires gas volume or a gas-volume rate")),
    };
    if basis != gas_basis {
        return Err(refuse(RefusalCode::BasisMismatch, "NL-19", "pointwise gas and heating-value bases differ"));
    }
    if flow.parts.dimension.gas_water != heat.parts.dimension.gas_water {
        return Err(refuse(RefusalCode::HeatingValueOrEosMismatch, "NL-19", "pointwise gas and heating-value water bases differ or are incompletely specified"));
    }
    Ok(if is_rate { Dimension::rate(KindId::Energy, energy_basis.clone()) }
        else { Dimension::quantity(KindId::Energy, energy_basis.clone()) })
}

/// Compose metadata; numerical calculations stay in the existing typed units
/// owner or the exact-series helpers. There is no fabricated value or zero fill.
pub fn compose(
    inputs: &[&ClaimInput], transform: &QualifiedTransform, request: MappingRequest, output_resolution: TemporalResolution,
) -> Result<DerivedState, ClaimError> {
    if inputs.len() > crate::MAX_SUPPORT_CELLS {
        return Err(ClaimError::invalid("inputs", "too many material transform inputs"));
    }
    let first = inputs.first().ok_or_else(|| ClaimError::invalid("inputs", "empty transform input"))?;
    let op = transform.contract.operator;
    let mut roles: Vec<_> = inputs.iter().map(|i| i.parts.role).collect();
    roles.sort();
    let mut expected = op.roles().to_vec();
    expected.sort();
    let roles_ok = match op {
        Operator::AdditiveUnion => roles.iter().all(|r| *r == InputRole::Series),
        Operator::SpatialAggregate => roles.iter().all(|r| *r == InputRole::Population),
        Operator::Pushforward => roles == [InputRole::Input],
        _ => roles == expected,
    };
    if !roles_ok { return Err(refuse(RefusalCode::Laundering, "NL-2", "required input roles are missing, duplicated or unexpected")); }
    validate_material_inputs(inputs, transform)?;
    let coverage_inputs: Vec<_> = inputs.iter().map(|i| &i.parts.coverage).collect();
    let mut union = Support::empty();
    for input in &coverage_inputs { union = union.union(input.domain())?; }
    let mut validity = transform.validity;
    if op != Operator::Pushforward {
        for input in inputs {
            validity = validity.intersection(input.parts.validity)
                .ok_or_else(|| refuse(RefusalCode::OutsideValidity, "NL-2", "input validity intersection is empty"))?;
        }
    }
    let (coverage, dimension) = match (op, request) {
        (Operator::Pointwise, MappingRequest::Natural) => {
            let mut domain = first.parts.coverage.domain().clone();
            for input in &coverage_inputs { domain = domain.intersection(input.domain())?; }
            if domain.is_empty() { return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "pointwise inputs share no physical support")); }
            refuse_daily_label_on_slice(inputs, &domain, output_resolution)?;
            (Coverage::pointwise(&coverage_inputs, domain, transform.contract.id.clone(), transform.witness)?, pointwise_dimension(inputs)?)
        }
        (Operator::AdditiveUnion, MappingRequest::Natural) => {
            let dimension = common_dimension(inputs)?;
            if !dimension.additive() { return Err(refuse(RefusalCode::NonAdditiveAggregate, "NL-2", "a nonadditive quantity needs its registered mixing rule")); }
            (Coverage::union(&coverage_inputs, union)?, dimension)
        }
        (Operator::Integrate, MappingRequest::Integrate { domain }) => {
            let DimensionKind::Rate { total, basis } = &first.parts.dimension.kind else {
                return Err(refuse(RefusalCode::BasisMismatch, "NL-19", "integration requires a rate dimension"));
            };
            let mut dimension = Dimension::quantity(*total, basis.clone());
            if !dimension.additive() {
                return Err(refuse(RefusalCode::NonAdditiveAggregate, "NL-2", "integration requires a rate of an additive total kind"));
            }
            dimension.gas_water = first.parts.dimension.gas_water;
            refuse_daily_label_on_slice(inputs, &domain, output_resolution)?;
            (first.parts.coverage.restrict(domain)?, dimension)
        }
        (Operator::SpatialAggregate, mapping) => {
            // Disjoint dates for the same subject are temporal union, not a
            // disjoint population. Check subject ownership independently of time.
            let mut owners = BTreeMap::new();
            for (index, coverage) in coverage_inputs.iter().enumerate() {
                for cell in coverage.domain().cells() {
                    if let Some(previous) = owners.insert(cell.subject(), index)
                        && previous != index {
                        return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "spatial aggregation requires disjoint subject identities"));
                    }
                }
            }
            let dimension = common_dimension(inputs)?;
            match (&mapping, dimension.additive()) {
                (MappingRequest::Natural, true) => {},
                (MappingRequest::WeightedMix { rule }, false) if rule.witness.as_bytes().iter().any(|b| *b != 0) && rule.weight_basis == WeightBasis::Energy && matches!(dimension.kind, DimensionKind::HeatingValue { .. }) => {},
                (_, false) => return Err(refuse(RefusalCode::NonAdditiveAggregate, "NL-2", "nonadditive aggregation requires an admitted weighted-mix rule")),
                _ => return Err(ClaimError::invalid("mapping", "unexpected mapping for additive spatial aggregate")),
            }
            (Coverage::union(&coverage_inputs, union)?, dimension)
        }
        (Operator::IdentityJoin, MappingRequest::IdentityJoin { domain }) => {
            if !union.is_subset_of(&domain)? {
                return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "join domain must retain unmatched input members as coverage gaps"));
            }
            (Coverage::pointwise(&coverage_inputs, domain, transform.contract.id.clone(), transform.witness)?, common_dimension(inputs)?)
        }
        (Operator::Pushforward, MappingRequest::ShiftSeconds { seconds, map_receipt }) => {
            if map_receipt.as_bytes().iter().all(|b| *b == 0) { return Err(refuse(RefusalCode::Laundering, "NL-2", "pushforward requires the separately qualified map input")); }
            let source_validity = first.parts.validity;
            validity = TimeInterval::new(source_validity.start().checked_add_seconds(seconds)?, source_validity.end().checked_add_seconds(seconds)?)?
                .intersection(transform.validity).ok_or_else(|| refuse(RefusalCode::OutsideValidity, "NL-2", "mapped validity exceeds map qualification"))?;
            (first.parts.coverage.shifted(seconds)?, first.parts.dimension.clone())
        }
        _ => return Err(ClaimError::invalid("mapping", "mapping request does not match the registered operator")),
    };
    compose_material(inputs, transform, coverage, validity, dimension, output_resolution)
}

/// The output grain is bound to support, never to the caller's label (NL-20).
/// Pointwise and Integrate are the operators that can keep only part of an
/// input's support (union, join, weighted mix and pushforward retain every
/// input's mapped support by construction). Whether an Intraday input may feed
/// a daily label is decided for every operator in `refuse_daily_label_on_finer_input`.
///
/// The claim layer has no period calendar, and support merges adjacent cells,
/// so it cannot tell where a day boundary falls inside a contiguous run (gas
/// days are 23, 24 or 25 hours and a domain need not start on a boundary). A
/// daily label over daily-or-coarser inputs is therefore admitted only where
/// daily grain follows from the declared support alone:
/// - each contiguous component of every daily-or-coarser input's domain is kept
///   whole or dropped whole (fewer subjects, or separate runs), never cut;
/// - the output lies inside every such input's declared domain, so an Integrate
///   window cannot attach a daily label to time the input never declared.
/// Anything else is a sub-daily slice of daily data: Intraday output under the
/// public intraday cap, so a daily label is refused. Joining a contiguous daily
/// series with a shorter one therefore needs matching input spans or an
/// Intraday label; refusing an aligned cut is the price of never admitting a
/// misaligned one.
fn refuse_daily_label_on_slice(
    inputs: &[&ClaimInput], output: &Support, output_resolution: TemporalResolution,
) -> Result<(), ClaimError> {
    if output_resolution != TemporalResolution::DailyOrCoarser { return Ok(()); }
    for input in inputs.iter().filter(|input| input.parts.resolution == TemporalResolution::DailyOrCoarser) {
        let domain = input.parts.coverage.domain();
        if !output.is_subset_of(domain)? {
            return Err(refuse(RefusalCode::IntradayCap, "NL-20", "a daily label cannot cover time outside a daily input's declared domain"));
        }
        // One linear intersection. Its pieces and the domain's components are both
        // sorted by subject then time, so a forward pointer pairs each piece with
        // the component it must equal; any strict sub-interval is a cut.
        let components = domain.cells();
        let mut index = 0;
        for piece in domain.intersection(output)?.cells() {
            while components.get(index).is_some_and(|component| component < piece) { index += 1; }
            if components.get(index) != Some(piece) {
                return Err(refuse(RefusalCode::IntradayCap, "NL-20", "a cut inside a contiguous run of daily-or-coarser support is intraday output and cannot be labelled daily"));
            }
        }
    }
    Ok(())
}

/// Integrate is the only operator that aggregates time: an Intraday rate summed
/// over a window is a total over that window, so it may carry a daily label (any
/// daily input it touches is held to `refuse_daily_label_on_slice`). Every other
/// operator (pointwise, union, spatial aggregate, identity join, pushforward and
/// the weighted mix) keeps each output cell's duration, so an Intraday input keeps
/// the output Intraday. Without this, hourly values relabelled daily by a
/// pushforward could join a daily flow and render hourly cells above the cap.
fn refuse_daily_label_on_finer_input(
    inputs: &[&ClaimInput], operator: Operator, output_resolution: TemporalResolution,
) -> Result<(), ClaimError> {
    if output_resolution == TemporalResolution::DailyOrCoarser && operator != Operator::Integrate
        && inputs.iter().any(|input| input.parts.resolution == TemporalResolution::Intraday) {
        return Err(refuse(RefusalCode::IntradayCap, "NL-20", "only integration aggregates time; an intraday input keeps this output intraday, so it cannot be labelled daily"));
    }
    Ok(())
}

fn validate_material_inputs(inputs: &[&ClaimInput], transform: &QualifiedTransform) -> Result<(), ClaimError> {
    if inputs.len() > crate::MAX_SUPPORT_CELLS {
        return Err(ClaimError::invalid("inputs", "too many material transform inputs"));
    }
    let first = inputs.first().ok_or_else(|| ClaimError::invalid("inputs", "empty transform input"))?;
    for input in inputs {
        let p = &input.parts;
        if p.world != first.parts.world { return Err(refuse(RefusalCode::WorldMismatch, "NL-2", "cross-world input composition")); }
        if p.state.cut() != &transform.cut || p.evidence.scope() != &transform.scope || p.evidence.purpose() != transform.purpose {
            return Err(refuse(RefusalCode::Laundering, "NL-2", "input cut, purpose or scope differs from the transform qualification"));
        }
    }
    Ok(())
}

// One material-evidence path for ordinary transforms and auxiliary numerical
// operands such as energy weights. The caller supplies only registered support
// operations; it cannot choose an independent evidence cap or state.
fn compose_material(
    inputs: &[&ClaimInput], transform: &QualifiedTransform, coverage: Coverage,
    validity: TimeInterval, dimension: Dimension, output_resolution: TemporalResolution,
) -> Result<DerivedState, ClaimError> {
    validate_material_inputs(inputs, transform)?;
    refuse_daily_label_on_finer_input(inputs, transform.contract.operator, output_resolution)?;
    let first = inputs.first().ok_or_else(|| ClaimError::invalid("inputs", "empty material input"))?;
    let mut cap = Ceiling::Measured;
    if !coverage.imputed().is_empty() { cap = Ceiling::Uncalibrated; }
    let input_ceiling = inputs.iter().map(|i| i.parts.evidence.ceiling()).min().ok_or_else(|| ClaimError::invalid("inputs", "empty evidence"))?;
    if input_ceiling == Ceiling::ModelledCalibrated {
        // Multiple calibrated marginals and changed supports do not acquire a
        // transport receipt. Call transport on an eligible affine re-expression.
        cap = cap.min(Ceiling::Uncalibrated);
    }
    let origin = if inputs.iter().any(|i| i.parts.origin == DataOrigin::Public) { DataOrigin::Public }
        else if inputs.iter().any(|i| i.parts.origin == DataOrigin::NonPublic) { DataOrigin::NonPublic } else { DataOrigin::Simulation };
    if origin == DataOrigin::Public
        && inputs.iter().any(|i| i.parts.resolution == TemporalResolution::DailyOrCoarser)
        && output_resolution == TemporalResolution::Intraday {
        cap = cap.min(Ceiling::Uncalibrated);
    }
    let evidence = Evidence::compose(&inputs.iter().map(|i| &i.parts.evidence).collect::<Vec<_>>(), transform.contract.id.clone(), cap)?;
    let mut state = ClaimState::compose(&inputs.iter().map(|i| &i.parts.state).collect::<Vec<_>>())?;
    state.bind_derived(evidence.clone(), validity);
    Ok(DerivedState {
        evidence, state, coverage, validity, dimension, world: first.parts.world.clone(), origin, resolution: output_resolution,
        transform: transform.contract.id.clone(), registry_digest: transform.registry_digest, qualification: transform.witness,
    })
}

/// Compose an energy-weighted heating-value population with its actual weight
/// Claims. Each Population operand has one Input weight operand on the same
/// complete known support. Weights remain material even when their value is zero.
/// The mix rule's auxiliary weights participate in state, evidence, validity,
/// public temporal resolution and coverage; they are never recast as heat values.
pub fn compose_weighted_heat(
    populations: &[&ClaimInput], energy_weights: &[&ClaimInput], transform: &QualifiedTransform,
    rule: &MixRule, output_resolution: TemporalResolution,
) -> Result<DerivedState, ClaimError> {
    if populations.is_empty() || populations.len() != energy_weights.len() {
        return Err(ClaimError::invalid("weights", "one energy weight is required for each heating-value population"));
    }
    let count = populations.len().checked_add(energy_weights.len()).ok_or(ClaimError::Arithmetic)?;
    if count > crate::MAX_SUPPORT_CELLS {
        return Err(ClaimError::invalid("inputs", "too many material weighted-mix inputs"));
    }
    let population = compose(populations, transform, MappingRequest::WeightedMix { rule: rule.clone() }, output_resolution)?;
    if population.dimension.gas_water_basis().is_none() || population.dimension.heating_value_basis().is_none() {
        return Err(refuse(RefusalCode::HeatingValueOrEosMismatch, "NL-19", "weighted heat requires explicit water and heating-value conventions"));
    }
    let (_, energy_basis) = population.dimension.heating_bases()
        .ok_or_else(|| refuse(RefusalCode::NonAdditiveAggregate, "NL-2", "this mixing rule requires heating-value populations"))?;
    let weight_dimension = common_dimension(energy_weights)?;
    let weight_basis = match &weight_dimension.kind {
        DimensionKind::Quantity { kind: KindId::Energy, basis }
        | DimensionKind::Rate { total: KindId::Energy, basis } => basis,
        _ => return Err(refuse(RefusalCode::BasisMismatch, "NL-19", "heating-value weights must be energy totals or energy rates")),
    };
    if weight_basis != energy_basis {
        return Err(refuse(RefusalCode::BasisMismatch, "NL-19", "energy weights and heating values use different energy bases"));
    }
    let material: Vec<_> = populations.iter().chain(energy_weights).copied().collect();
    validate_material_inputs(&material, transform)?;
    let mut validity = population.validity;
    let mut coverage = Vec::with_capacity(populations.len());
    for (heat, weight) in populations.iter().zip(energy_weights) {
        if weight.parts.role != InputRole::Input {
            return Err(refuse(RefusalCode::Laundering, "NL-2", "the mixing rule requires an explicit Input weight operand"));
        }
        let h = &heat.parts.coverage;
        let w = &weight.parts.coverage;
        if h.domain() != w.domain() || !h.missing().is_empty() || !w.missing().is_empty() {
            return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "heat and energy weights need identical complete known support"));
        }
        validity = validity.intersection(weight.parts.validity)
            .ok_or_else(|| refuse(RefusalCode::OutsideValidity, "NL-2", "energy weights have no common validity with the heat population"))?;
        coverage.push(Coverage::pointwise(&[h, w], h.domain().clone(), transform.contract.id.clone(), transform.witness)?);
    }
    let coverage = Coverage::union(&coverage.iter().collect::<Vec<_>>(), population.coverage.domain().clone())?;
    compose_material(&material, transform, coverage, validity, population.dimension, output_resolution)
}

/// The actual weighted arithmetic for a declared nonadditive mix. Weights must
/// have been expressed in the one basis named by the admitted rule.
pub fn weighted_mix(values: &[(Rational, Rational)], rule: &MixRule) -> Result<Rational, ClaimError> {
    if values.is_empty() || rule.witness.as_bytes().iter().all(|b| *b == 0) {
        return Err(refuse(RefusalCode::NonAdditiveAggregate, "NL-2", "a weighted mix needs values and an admitted rule"));
    }
    let mut weighted = Rational::ZERO;
    let mut total_weight = Rational::ZERO;
    for (value, weight) in values {
        if weight.numerator() < 0 { return Err(ClaimError::invalid("weight", "negative mixing weight")); }
        weighted = weighted.checked_add(value.checked_mul(*weight)?)?;
        total_weight = total_weight.checked_add(*weight)?;
    }
    if !total_weight.is_positive() { return Err(ClaimError::invalid("weight", "zero total mixing weight")); }
    Ok(weighted.checked_div(total_weight)?)
}

