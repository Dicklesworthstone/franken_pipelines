//! Typed, immutable registry results. These data records are not source
//! permission, tariff qualification, clock resolution or authority receipts.
use fpline_core::Digest;

macro_rules! text_enum {
    ($name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
        pub enum $name { $($variant),+ }
        impl $name {
            pub const fn as_str(self) -> &'static str { match self { $(Self::$variant => $text),+ } }
            pub(crate) fn parse(value: &str) -> Option<Self> { match value { $($text => Some(Self::$variant)),+, _ => None } }
        }
    };
}
text_enum!(RegistryKind {
    Units => "units", Bases => "bases", GasDayCalendars => "gas_day_calendars",
    Tolerances => "tolerances", SourceSchema => "source_schema", Refusals => "refusals", Verbs => "verbs",
    Transforms => "transforms"
});
text_enum!(UnitKind {
    Energy => "energy", GasVolume => "std_gas_volume", LiquidVolume => "liq_volume",
    VolumeDistance => "volume_distance", Fraction => "fraction", FractionDelta => "fraction_delta",
    Pressure => "pressure", TemperatureAbsolute => "temperature_absolute", TemperatureDelta => "temperature_delta",
    Duration => "duration", Power => "power", Length => "length"
});
text_enum!(Representation { ScaledDecimal => "scaled_decimal" });
text_enum!(EvidenceOrigin { Synthetic => "synthetic", Specification => "specification", Captured => "captured" });
text_enum!(HashAlgorithm { Blake3 => "blake3", Sha256 => "sha256" });
text_enum!(WaterBasis { Dry => "dry", Saturated => "saturated", AsDelivered => "as_delivered" });
text_enum!(BtuDefinition { It => "IT", F59 => "59F", F60 => "60F", Thermochemical => "thermochemical" });
text_enum!(LiquidBasis { Gsv60F => "gsv_60f", Nsv60F => "nsv_60f", Gsv15C => "gsv_15c", Nsv15C => "nsv_15c", Observed => "observed" });
text_enum!(CalendarQualification { Synthetic => "synthetic", Unverified => "unverified", Reviewed => "reviewed" });
text_enum!(CycleId { Tim => "TIM", Eve => "EVE", Id1 => "ID1", Id2 => "ID2", Id3 => "ID3" });
text_enum!(Bumping { None => "none", Allowed => "allowed", WithEpsq => "with_epsq", Forbidden => "forbidden" });
text_enum!(RollConvention { Following => "following", Preceding => "preceding", Unadjusted => "unadjusted" });
text_enum!(Observance { ExplicitDates => "explicit_dates", None => "none" });
text_enum!(Weekday { Monday => "mon", Tuesday => "tue", Wednesday => "wed", Thursday => "thu", Friday => "fri", Saturday => "sat", Sunday => "sun" });
text_enum!(ToleranceKind { Absolute => "abs", Relative => "rel", Ulp => "ulp" });
text_enum!(DeterminismClass { Exact => "Exact", BitwisePortable => "BitwisePortable", WithinTol => "WithinTol", ThreadVariant => "ThreadVariant" });
text_enum!(SourceAccess { PublicKeyless => "public_keyless", Keyed => "keyed", Private => "private", Walled => "walled" });
text_enum!(LicenceClass { L0 => "L0", L1 => "L1", L2 => "L2", L3 => "L3", L4 => "L4" });
text_enum!(AutomatedAccess { Permitted => "permitted", Silent => "silent", Prohibited => "prohibited", Unknown => "unknown" });
text_enum!(KeyRequirement { None => "none", Optional => "optional", Required => "required" });
text_enum!(AccessMethod { HttpGet => "http_get", PublicDownload => "public_download", ManualImport => "manual_import", AuthenticatedApi => "authenticated_api" });
text_enum!(AccessOperation { Fetch => "fetch", Parse => "parse", Retain => "retain", Derive => "derive", Redistribute => "redistribute", Train => "train" });
text_enum!(VerbClass { Read => "read", Compute => "compute", Prepare => "prepare", Record => "record", Admin => "admin" });
text_enum!(VerbEffect { None => "none", Record => "record", Effect => "effect", Admin => "admin" });
text_enum!(Mode { Gym => "G", Shadow => "S", Live => "L" });
text_enum!(Idempotency { None => "none", Required => "required" });
text_enum!(TransformOperator {
    Pointwise => "pointwise", AdditiveUnion => "additive_union", Integrate => "integrate",
    SpatialAggregate => "spatial_aggregate", IdentityJoin => "identity_join", Pushforward => "pushforward"
});

/// Neutral BD-032 contract data. These fields register the algebra's rules;
/// they are not a gate PASS or a qualification of a particular input or map.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransformRow {
    pub id: String,
    pub operator: TransformOperator,
    pub support_mapping: String,
    pub required_input_roles: Vec<String>,
    pub coverage_rule: String,
    pub validity_rule: String,
    pub dimensional_contract: String,
    pub uncertainty_dependence: String,
    pub spec_ref: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContentDigest {
    pub algorithm: HashAlgorithm,
    pub hex: String,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Citation {
    pub reference: String,
    pub locator: String,
    pub digest: ContentDigest,
    pub origin: EvidenceOrigin,
}
/// A reduced rational. Numerator and denominator are parsed from canonical
/// integer strings without float conversion or loss of i128/u128 precision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExactRatio {
    pub(crate) numerator: i128,
    pub(crate) denominator: u128,
}
impl ExactRatio {
    pub const fn numerator(self) -> i128 {
        self.numerator
    }
    pub const fn denominator(self) -> u128 {
        self.denominator
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnitRow {
    pub id: String,
    pub kind: UnitKind,
    pub exact_si: ExactRatio,
    pub representation: Representation,
    pub target_scale: u8,
    pub rounding: String,
    pub source: Citation,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BasisDefinition {
    Gas {
        pressure_pa: ExactRatio,
        temperature_k: ExactRatio,
        water: WaterBasis,
    },
    Energy {
        definition: BtuDefinition,
        joules_per_btu: ExactRatio,
    },
    SiEnergy,
    Liquid {
        basis: LiquidBasis,
    },
    VolumeDistance {
        basis: LiquidBasis,
    },
    Dimensionless,
    AbsolutePressure,
    AbsoluteTemperature,
    TemperatureDelta,
    /// Physical elapsed duration. No gas-day or calendar convention is implied.
    Duration,
    /// Physical power; the unit distinguishes mechanical horsepower from watts.
    Power,
    Length,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BasisRow {
    pub id: String,
    pub definition: BasisDefinition,
    pub source: Citation,
}
/// A validated Gregorian date token. Date arithmetic belongs to fpline-time.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct DateKey(pub(crate) String);
impl DateKey {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
/// A canonical whole-second UTC token, retained without wall-clock access.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct UtcKey(pub(crate) String);
impl UtcKey {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectiveInterval {
    pub from: DateKey,
    pub to: DateKey,
}
impl EffectiveInterval {
    pub fn contains(&self, date: &DateKey) -> bool {
        self.from <= *date && *date < self.to
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LocalTime {
    pub hour: u8,
    pub minute: u8,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CycleTime {
    pub day_offset: i8,
    pub time: LocalTime,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CycleRow {
    pub id: CycleId,
    pub nominations: CycleTime,
    pub confirmations: CycleTime,
    pub scheduled: CycleTime,
    pub flow: CycleTime,
    pub bumping: Bumping,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GasDayCalendarRow {
    pub id: String,
    pub scope: String,
    pub jurisdiction: String,
    pub effective: EffectiveInterval,
    pub zone: String,
    pub start: LocalTime,
    pub naesb: bool,
    pub qualification: CalendarQualification,
    pub tz_release: String,
    /// BLAKE3 of the named zone's raw TZif, before snapshot assembly.
    pub tz_digest: Digest,
    pub cycles: Vec<CycleRow>,
    pub source: Citation,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HolidayRow {
    pub date: DateKey,
    pub observed: DateKey,
    pub source: Citation,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BusinessDayCalendarRow {
    pub id: String,
    pub scope: String,
    pub jurisdiction: String,
    pub governing_rule: String,
    pub effective: EffectiveInterval,
    pub zone: String,
    pub weekend: Vec<Weekday>,
    pub observance: Observance,
    pub holidays: Vec<HolidayRow>,
    pub roll: RollConvention,
    pub source: Citation,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToleranceRow {
    pub id: String,
    pub qoi: String,
    pub kind: ToleranceKind,
    pub value: ExactRatio,
    pub class: DeterminismClass,
    pub source: Citation,
    pub owner: String,
    pub(crate) content_digest: Digest,
}
impl ToleranceRow {
    /// BLAKE3 of the full canonical row, including its identity and source.
    pub const fn content_digest(&self) -> Digest {
        self.content_digest
    }
}
/// Shared by the EBB host governor and OPEN-010's capacity calculations.
/// These are ceilings across requests, never a grant or a per-dataset quota.
pub const EBB_INTERVAL_SECONDS: u64 = 10;
pub const EBB_BURST: u64 = 3;
pub const EBB_PIPELINE_GAS_DAY_CAP: u16 = 60;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Latency {
    pub expected_seconds: u64,
    pub tolerance_seconds: u64,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceCard {
    pub source_key: String,
    pub publisher: String,
    pub url_template: String,
    pub content: String,
    pub granularity: String,
    pub latency: Latency,
    pub format: String,
    pub access: SourceAccess,
    pub feeds: Vec<String>,
    pub tag: String,
    pub last_verified: DateKey,
    pub access_terms: String,
    pub parser_ids: Vec<String>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RobotsEvidence {
    pub fetched_at: UtcKey,
    pub sha256: String,
    pub agent: String,
    pub disallow: Vec<String>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperationGrant {
    pub operation: AccessOperation,
    pub scope: String,
    pub conditions: Vec<String>,
    pub expires_at: UtcKey,
    pub permission_ref: String,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccessTerms {
    pub id: String,
    pub licence_class: LicenceClass,
    pub artifact_scope: String,
    pub rights_holder: String,
    pub licence_sha256: String,
    pub attribution: String,
    pub robots: RobotsEvidence,
    pub terms_url: String,
    pub terms_sha256: String,
    pub access_method: AccessMethod,
    pub automated_access: AutomatedAccess,
    pub key_requirement: KeyRequirement,
    pub grants: Vec<OperationGrant>,
    pub permission_refs: Vec<String>,
    pub owner_ruling_refs: Vec<String>,
    pub valid: bool,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ActionValue {
    Literal(String),
    Binding { name: String, schema: String },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActionArgument {
    pub name: String,
    pub value: ActionValue,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixAction {
    pub verb: String,
    pub arguments: Vec<ActionArgument>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RefusalRow {
    pub code: u16,
    pub family: String,
    pub exit: u8,
    pub title: String,
    pub why: String,
    pub disposition: String,
    pub fix: Vec<FixAction>,
    pub retryable: bool,
    pub docs: String,
}
/// CLI spelling of the registered operation. The ID resolver takes its record
/// as a positional argument to `fpline explain` (§44.3).
pub fn cli_command_words(verb: &str) -> std::str::Split<'_, char> {
    (if verb == "explain.id" { "explain" } else { verb }).split('.')
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerbExample {
    pub description: String,
    pub argv: Vec<String>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerbRow {
    pub id: String,
    pub class: VerbClass,
    pub effect: VerbEffect,
    pub key_family: Option<String>,
    pub modes: Vec<Mode>,
    pub input_schema: String,
    pub output_schema: String,
    pub refusals: Vec<u16>,
    pub idempotency: Idempotency,
    pub examples: Vec<VerbExample>,
    pub mcp_cluster: String,
    pub tui_view: String,
    pub required_principal: Option<String>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Rows {
    Units(Vec<UnitRow>),
    Bases(Vec<BasisRow>),
    GasDayCalendars {
        calendars: Vec<GasDayCalendarRow>,
        business_days: Vec<BusinessDayCalendarRow>,
    },
    Tolerances(Vec<ToleranceRow>),
    SourceSchema {
        sources: Vec<SourceCard>,
        access_terms: Vec<AccessTerms>,
    },
    Refusals(Vec<RefusalRow>),
    Verbs(Vec<VerbRow>),
    Transforms(Vec<TransformRow>),
}
impl Rows {
    pub fn len(&self) -> usize {
        match self {
            Self::Units(rows) => rows.len(),
            Self::Bases(rows) => rows.len(),
            Self::GasDayCalendars {
                calendars,
                business_days,
            } => calendars.len() + business_days.len(),
            Self::Tolerances(rows) => rows.len(),
            Self::SourceSchema {
                sources,
                access_terms,
            } => sources.len() + access_terms.len(),
            Self::Refusals(rows) => rows.len(),
            Self::Verbs(rows) => rows.len(),
            Self::Transforms(rows) => rows.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
