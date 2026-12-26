//! BD-816 (`§17.2`, `§17.3.2`, `§39`, `§42.3` Gasday-and-Prover boundary contract):
//! Neutral S0 wire contract for M1 allocation records shared across Gasday (`BD-160`),
//! Prover (`BD-338`, `BD-162`), and billing/credits (`BD-126`) with ZERO kernel-to-kernel
//! crate edge.
//!
//! Records owned here (all framed on `FPLN` magic, little-endian, CRC32C, `FMT-QTY-1`):
//! - `ScheduledQuantity` (`sch_`, kind `0xA101`, live versions N=`v2` and N-1=`v1` legacy)
//! - `MeasurementVintage` (`ms_`, kind `0xA102`, initial `v1`)
//! - `Allocation` (`alc_`, kind `0xA103`, initial `v1`)
//! - `CurtailmentEvent` (`curt_`, `FMT-CURTAIL-1`, kind `0xA104`, initial `v1`)
//! - `ServiceCreditCitation` (`bil_`, kind `0xA105`, initial `v1` neutral curtailment credit link)
//!
//! No allocation algorithm, closure rule, or crediting semantics live here; those remain
//! exclusively with their kernel owners (`BD-160`, `BD-338`, `BD-126`, `BD-162`).
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::hash;
use fpline_core::{
    AllocationId, AnchorId, ContractId, CurtailmentEventId, Digest, MeasurementVintageId,
    NominationId, PointId, ReceiptId, RuntimeId, ScheduledQuantityId,
};

use crate::frame::{self, VersionPolicy};
use crate::hex::encode as hex_bytes;
use crate::json::{Value as JsonValue, encode_sorted};
use crate::{CodecError, QtyParts, canonical_set, qty};

pub const KIND_SCHEDULED_QUANTITY: u16 = 0xA101;
pub const KIND_MEASUREMENT_VINTAGE: u16 = 0xA102;
pub const KIND_ALLOCATION: u16 = 0xA103;
pub const KIND_CURTAILMENT_EVENT: u16 = 0xA104;
pub const KIND_SERVICE_CREDIT_CITATION: u16 = 0xA105;

pub const SCH_LEGACY_VERSION: u16 = 1;
pub const SCH_CURRENT_VERSION: u16 = 2;
pub const MS_CURRENT_VERSION: u16 = 1;
pub const ALC_CURRENT_VERSION: u16 = 1;
pub const CURT_CURRENT_VERSION: u16 = 1;
pub const CREDIT_CURRENT_VERSION: u16 = 1;

pub const MAX_ALLOCATION_BODY_BYTES: usize = 256 * 1024;
pub const MAX_TEXT_LEN: usize = 256;
pub const MAX_SET_ITEMS: usize = 4096;

pub const SCH_VERSION_POLICY: VersionPolicy = match VersionPolicy::new(1, SCH_CURRENT_VERSION) {
    Ok(p) => p,
    Err(_) => unreachable!(),
};
pub const MS_VERSION_POLICY: VersionPolicy = VersionPolicy::initial();
pub const ALC_VERSION_POLICY: VersionPolicy = VersionPolicy::initial();
pub const CURT_VERSION_POLICY: VersionPolicy = VersionPolicy::initial();
pub const CREDIT_VERSION_POLICY: VersionPolicy = VersionPolicy::initial();

/// Declared neutral S0 energy/volume unit tokens accepted in `FMT-QTY-1` fields here.
/// Undeclared unit strings refuse with `FPLINE-REF-184 UndeclaredUnit`.
pub const DECLARED_ALLOCATION_UNITS: &[&str] = &[
    "Dth",
    "Dth_per_d",
    "MMBtu",
    "MMBtu_per_d",
    "GJ",
    "GJ_per_d",
    "Mcf",
    "Mcf_per_d",
    "1000m3",
    "1000m3_per_d",
    "bbl",
    "bbl_per_d",
    "m3",
    "m3_per_d",
    "bbl-mi",
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AllocationError {
    Codec(CodecError),
    /// `FPLINE-REF-184 UndeclaredUnit`: quantity unit is not in the declared unit set.
    UndeclaredUnit { unit: String },
    InvalidId { field: &'static str, detail: String },
    InvalidField(&'static str),
}

impl AllocationError {
    #[must_use]
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::UndeclaredUnit { .. } => Some(184),
            _ => None,
        }
    }
}

impl fmt::Display for AllocationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Codec(e) => write!(f, "allocation codec: {e}"),
            Self::UndeclaredUnit { unit } => {
                write!(f, "FPLINE-REF-184 UndeclaredUnit: `{unit}` is not a declared allocation unit")
            }
            Self::InvalidId { field, detail } => write!(f, "invalid `{field}` id: {detail}"),
            Self::InvalidField(field) => write!(f, "invalid allocation field `{field}`"),
        }
    }
}

impl std::error::Error for AllocationError {}

impl From<CodecError> for AllocationError {
    fn from(v: CodecError) -> Self { Self::Codec(v) }
}

/// Neutral S0 civil GasDay key (`YYYY-MM-DD`, BD-016 convention; calendar resolution stays
/// in `fpline-time` / service coordinator to keep `fpline-formats` depending only on `fpline-core`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct GasDayKey {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl GasDayKey {
    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, AllocationError> {
        if !(1900..=2999).contains(&year) || !(1..=12).contains(&month) {
            return Err(AllocationError::InvalidField("gas_day"));
        }
        let max_day = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                let leap = (year.is_multiple_of(4) && !year.is_multiple_of(100))
                    || year.is_multiple_of(400);
                if leap { 29 } else { 28 }
            }
            _ => return Err(AllocationError::InvalidField("gas_day")),
        };
        if day == 0 || day > max_day {
            return Err(AllocationError::InvalidField("gas_day"));
        }
        Ok(Self { year, month, day })
    }

    pub fn parse(s: &str) -> Result<Self, AllocationError> {
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return Err(AllocationError::InvalidField("gas_day"));
        }
        let year: u16 = s[0..4].parse().map_err(|_| AllocationError::InvalidField("gas_day"))?;
        let month: u8 = s[5..7].parse().map_err(|_| AllocationError::InvalidField("gas_day"))?;
        let day: u8 = s[8..10].parse().map_err(|_| AllocationError::InvalidField("gas_day"))?;
        Self::new(year, month, day)
    }

    #[must_use]
    pub fn to_iso(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl fmt::Display for GasDayKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl ClassifiedOutput for GasDayKey {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Neutral S0 NAESB scheduling cycle codes (BD-016 convention).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u8)]
pub enum NaesbCycle {
    Timely = 1,
    Evening = 2,
    Intraday1 = 3,
    Intraday2 = 4,
    Intraday3 = 5,
}

impl NaesbCycle {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Timely => "TIMELY",
            Self::Evening => "EVENING",
            Self::Intraday1 => "ID1",
            Self::Intraday2 => "ID2",
            Self::Intraday3 => "ID3",
        }
    }

    pub fn from_tag(tag: u8) -> Result<Self, AllocationError> {
        match tag {
            1 => Ok(Self::Timely),
            2 => Ok(Self::Evening),
            3 => Ok(Self::Intraday1),
            4 => Ok(Self::Intraday2),
            5 => Ok(Self::Intraday3),
            _ => Err(AllocationError::Codec(CodecError::InvalidField("naesb_cycle"))),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u8)]
pub enum PriorityClass {
    FirmPrimary = 1,
    FirmSecondary = 2,
    Interruptible = 3,
    MakeUp = 4,
}

impl PriorityClass {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FirmPrimary => "firm_primary",
            Self::FirmSecondary => "firm_secondary",
            Self::Interruptible => "interruptible",
            Self::MakeUp => "make_up",
        }
    }

    pub fn from_tag(tag: u8) -> Result<Self, AllocationError> {
        match tag {
            1 => Ok(Self::FirmPrimary),
            2 => Ok(Self::FirmSecondary),
            3 => Ok(Self::Interruptible),
            4 => Ok(Self::MakeUp),
            _ => Err(AllocationError::Codec(CodecError::InvalidField("priority_class"))),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u8)]
pub enum AllocationMethod {
    Pda = 1,
    ProRata = 2,
    RankOrder = 3,
    Oba = 4,
    Swing = 5,
}

impl AllocationMethod {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pda => "pda",
            Self::ProRata => "pro_rata",
            Self::RankOrder => "rank_order",
            Self::Oba => "oba",
            Self::Swing => "swing",
        }
    }

    pub fn from_tag(tag: u8) -> Result<Self, AllocationError> {
        match tag {
            1 => Ok(Self::Pda),
            2 => Ok(Self::ProRata),
            3 => Ok(Self::RankOrder),
            4 => Ok(Self::Oba),
            5 => Ok(Self::Swing),
            _ => Err(AllocationError::Codec(CodecError::InvalidField("allocation_method"))),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u8)]
pub enum AllocationState {
    Provisional = 1,
    Binding = 2,
    PriorPeriodAdjusted = 3,
}

impl AllocationState {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Provisional => "provisional",
            Self::Binding => "binding",
            Self::PriorPeriodAdjusted => "prior_period_adjusted",
        }
    }

    pub fn from_tag(tag: u8) -> Result<Self, AllocationError> {
        match tag {
            1 => Ok(Self::Provisional),
            2 => Ok(Self::Binding),
            3 => Ok(Self::PriorPeriodAdjusted),
            _ => Err(AllocationError::Codec(CodecError::InvalidField("allocation_state"))),
        }
    }
}

/// Typed party on an `Allocation` (`alc_`): either a shipper+contract pair OR an OBA
/// operator account (which encodes cleanly with NO shipper contract).
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum AllocationParty {
    ShipperContract {
        shipper_id: String,
        contract_id: ContractId,
    },
    ObaOperatorAccount {
        operator_account_id: String,
    },
}

/// Stable typed reference to an originating or posted receipt (`rcpt_` + BLAKE3 digest).
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ReceiptRef {
    pub receipt_id: ReceiptId,
    pub digest: [u8; 32],
}

impl ReceiptRef {
    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("digest".into(), JsonValue::string(hex_bytes(&self.digest))),
            ("receipt_id".into(), JsonValue::string(self.receipt_id.as_str())),
        ])
    }
}

/// Stable curtailment citation carried identically across every citing `sch_`, `alc_`,
/// and billing/service-credit record (`§17.2`).
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct CurtailmentCitation {
    pub curtailment_id: CurtailmentEventId,
    pub event_digest: [u8; 32],
    pub originating_receipt: ReceiptRef,
    pub source_access_scope: String,
}

impl CurtailmentCitation {
    pub fn validate(&self) -> Result<(), AllocationError> {
        validate_token(&self.source_access_scope, "source_access_scope")
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("curtailment_id".into(), JsonValue::string(self.curtailment_id.as_str())),
            ("event_digest".into(), JsonValue::string(hex_bytes(&self.event_digest))),
            ("originating_receipt".into(), self.originating_receipt.to_json()),
            ("source_access_scope".into(), JsonValue::string(&self.source_access_scope)),
        ])
    }
}

/// 1. `ScheduledQuantity` (`sch_`, §17.2).
///    Wire `v2` (N) carries `curtailment_ref`; wire `v1` (N-1 legacy) carries no `curt_`
///    citation and decodes with `curtailment_ref = None` while preserving `receipt_scope`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScheduledQuantity {
    pub id: ScheduledQuantityId,
    pub nom: NominationId,
    pub point: PointId,
    pub gas_day: GasDayKey,
    pub cycle: NaesbCycle,
    pub qty: QtyParts,
    pub priority_class: PriorityClass,
    pub binding_constraint: Option<String>,
    pub bumped_qty: QtyParts,
    pub epsq: QtyParts,
    pub posted_receipt: Option<ReceiptRef>,
    pub receipt_scope: String,
    pub curtailment_ref: Option<CurtailmentCitation>,
}

impl ClassifiedOutput for ScheduledQuantity {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl ScheduledQuantity {
    pub fn validate(&self) -> Result<(), AllocationError> {
        validate_qty_declared(&self.qty)?;
        validate_qty_declared(&self.bumped_qty)?;
        validate_qty_declared(&self.epsq)?;
        if let Some(c) = &self.binding_constraint {
            validate_token(c, "binding_constraint")?;
        }
        validate_token(&self.receipt_scope, "receipt_scope")?;
        if let Some(curt) = &self.curtailment_ref {
            curt.validate()?;
        }
        Ok(())
    }

    /// Encode canonical current version `v2` (`FPLN` frame kind `0xA101`, version 2).
    pub fn encode_v2(&self) -> Result<Vec<u8>, AllocationError> {
        self.validate()?;
        let mut w = Writer::new();
        encode_sch_v1_core(&mut w, self)?;
        match &self.curtailment_ref {
            None => w.u8(0),
            Some(c) => {
                w.u8(1);
                write_curtailment_citation(&mut w, c);
            }
        }
        Ok(frame::encode(
            KIND_SCHEDULED_QUANTITY,
            SCH_CURRENT_VERSION,
            &w.buf,
            MAX_ALLOCATION_BODY_BYTES,
        )?)
    }

    /// Encode legacy version `v1` (`N-1`, predating `FMT-CURTAIL-1`). Refuses if a
    /// `curtailment_ref` is attached so v1 fixtures remain strictly honest predecessors.
    pub fn encode_legacy_v1(&self) -> Result<Vec<u8>, AllocationError> {
        self.validate()?;
        if self.curtailment_ref.is_some() {
            return Err(AllocationError::InvalidField("legacy_v1_forbids_curtailment_ref"));
        }
        let mut w = Writer::new();
        encode_sch_v1_core(&mut w, self)?;
        Ok(frame::encode(
            KIND_SCHEDULED_QUANTITY,
            SCH_LEGACY_VERSION,
            &w.buf,
            MAX_ALLOCATION_BODY_BYTES,
        )?)
    }

    pub fn canonical_digest(&self) -> Result<Digest, AllocationError> {
        Ok(hash(&self.encode_v2()?))
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        self.to_json_for_version(SCH_CURRENT_VERSION)
    }

    #[must_use]
    pub fn to_json_for_version(&self, wire_version: u16) -> JsonValue {
        JsonValue::Object(vec![
            (
                "binding_constraint".into(),
                self.binding_constraint
                    .as_deref()
                    .map_or(JsonValue::Null, JsonValue::string),
            ),
            ("bumped_qty".into(), qty_to_json(&self.bumped_qty)),
            (
                "curtailment_ref".into(),
                self.curtailment_ref
                    .as_ref()
                    .map_or(JsonValue::Null, CurtailmentCitation::to_json),
            ),
            ("cycle".into(), JsonValue::string(self.cycle.as_str())),
            ("epsq".into(), qty_to_json(&self.epsq)),
            ("gas_day".into(), JsonValue::string(self.gas_day.to_iso())),
            ("id".into(), JsonValue::string(self.id.as_str())),
            ("nom".into(), JsonValue::string(self.nom.as_str())),
            ("point".into(), JsonValue::string(self.point.as_str())),
            (
                "posted_receipt".into(),
                self.posted_receipt
                    .as_ref()
                    .map_or(JsonValue::Null, ReceiptRef::to_json),
            ),
            ("priority_class".into(), JsonValue::string(self.priority_class.as_str())),
            ("qty".into(), qty_to_json(&self.qty)),
            ("receipt_scope".into(), JsonValue::string(&self.receipt_scope)),
            ("schema".into(), JsonValue::string("fpline.allocation.scheduled_quantity")),
            ("version".into(), JsonValue::unsigned(u64::from(wire_version))),
        ])
    }
}

/// Live N / N-1 decode result for `ScheduledQuantity` preserving predecessor bytes digest
/// and verifying that legacy v1 decodes preserve prior `receipt_scope` with zero fabricated
/// `curt_` citation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecodedScheduledQuantity {
    pub wire_version: u16,
    pub original_bytes_digest: Digest,
    pub record: ScheduledQuantity,
}

/// Live version dispatcher for `ScheduledQuantity` (`v2` = N, `v1` = N-1 legacy).
pub fn decode_scheduled_quantity(bytes: &[u8]) -> Result<DecodedScheduledQuantity, AllocationError> {
    let original_bytes_digest = hash(bytes);
    let fr = frame::decode(
        bytes,
        KIND_SCHEDULED_QUANTITY,
        SCH_VERSION_POLICY,
        MAX_ALLOCATION_BODY_BYTES,
    )?;
    let mut r = Reader::new(fr.body);
    let mut rec = decode_sch_v1_core(&mut r)?;
    match fr.version {
        SCH_LEGACY_VERSION => {
            // N-1 legacy reader: preserve prior receipt_scope verbatim; NEVER synthesize a curt_ ref.
            rec.curtailment_ref = None;
        }
        SCH_CURRENT_VERSION => {
            rec.curtailment_ref = match r.u8()? {
                0 => None,
                1 => Some(read_curtailment_citation(&mut r)?),
                _ => return Err(AllocationError::Codec(CodecError::InvalidField("curtailment_ref_tag"))),
            };
        }
        other => {
            return Err(AllocationError::Codec(CodecError::UnsupportedVersion {
                observed: other,
                current: SCH_CURRENT_VERSION,
            }));
        }
    }
    r.finish()?;
    rec.validate()?;
    Ok(DecodedScheduledQuantity {
        wire_version: fr.version,
        original_bytes_digest,
        record: rec,
    })
}

/// 2. `MeasurementVintage` (`ms_`, §17.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MeasurementVintage {
    pub id: MeasurementVintageId,
    pub point: PointId,
    pub gas_day: GasDayKey,
    pub vintage: u32,
    pub measured_qty: QtyParts,
    pub basis_ref: String,
    pub source_receipt: ReceiptRef,
}

impl ClassifiedOutput for MeasurementVintage {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl MeasurementVintage {
    pub fn validate(&self) -> Result<(), AllocationError> {
        if self.vintage == 0 {
            return Err(AllocationError::InvalidField("vintage"));
        }
        validate_qty_declared(&self.measured_qty)?;
        validate_token(&self.basis_ref, "basis_ref")?;
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, AllocationError> {
        self.validate()?;
        let mut w = Writer::new();
        w.text(self.id.as_str());
        w.text(self.point.as_str());
        write_gas_day(&mut w, self.gas_day);
        w.u32(self.vintage);
        write_qty(&mut w, &self.measured_qty)?;
        w.text(&self.basis_ref);
        write_receipt_ref(&mut w, &self.source_receipt);
        Ok(frame::encode(
            KIND_MEASUREMENT_VINTAGE,
            MS_CURRENT_VERSION,
            &w.buf,
            MAX_ALLOCATION_BODY_BYTES,
        )?)
    }

    pub fn canonical_digest(&self) -> Result<Digest, AllocationError> {
        Ok(hash(&self.encode()?))
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("basis_ref".into(), JsonValue::string(&self.basis_ref)),
            ("gas_day".into(), JsonValue::string(self.gas_day.to_iso())),
            ("id".into(), JsonValue::string(self.id.as_str())),
            ("measured_qty".into(), qty_to_json(&self.measured_qty)),
            ("point".into(), JsonValue::string(self.point.as_str())),
            ("schema".into(), JsonValue::string("fpline.allocation.measurement_vintage")),
            ("source_receipt".into(), self.source_receipt.to_json()),
            ("version".into(), JsonValue::unsigned(u64::from(MS_CURRENT_VERSION))),
            ("vintage".into(), JsonValue::unsigned(u64::from(self.vintage))),
        ])
    }
}

pub fn decode_measurement_vintage(bytes: &[u8]) -> Result<MeasurementVintage, AllocationError> {
    let fr = frame::decode(
        bytes,
        KIND_MEASUREMENT_VINTAGE,
        MS_VERSION_POLICY,
        MAX_ALLOCATION_BODY_BYTES,
    )?;
    let mut r = Reader::new(fr.body);
    let id = MeasurementVintageId::parse(&r.text()?)
        .map_err(|e| AllocationError::InvalidId { field: "ms", detail: e.to_string() })?;
    let point = PointId::parse(&r.text()?)
        .map_err(|e| AllocationError::InvalidId { field: "point", detail: e.to_string() })?;
    let gas_day = read_gas_day(&mut r)?;
    let vintage = r.u32()?;
    let measured_qty = read_qty(&mut r)?;
    let basis_ref = r.text()?;
    let source_receipt = read_receipt_ref(&mut r)?;
    r.finish()?;
    let rec = MeasurementVintage {
        id,
        point,
        gas_day,
        vintage,
        measured_qty,
        basis_ref,
        source_receipt,
    };
    rec.validate()?;
    Ok(rec)
}

/// 3. `Allocation` (`alc_`, §17.2). Always cites a typed `MeasurementVintageId` (`ms_`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Allocation {
    pub id: AllocationId,
    pub point: PointId,
    pub gas_day: GasDayKey,
    pub party: AllocationParty,
    pub qty: QtyParts,
    pub method: AllocationMethod,
    pub ms: MeasurementVintageId,
    pub state: AllocationState,
    pub supersedes: Option<AllocationId>,
    pub curtailment_ref: Option<CurtailmentCitation>,
}

impl ClassifiedOutput for Allocation {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl Allocation {
    /// Checked constructor enforcing that `ms` is a valid `ms_` identity (cannot construct
    /// an `alc_` without a measurement vintage) and `qty` carries a declared unit.
    #[allow(clippy::too_many_arguments)]
    pub fn try_new(
        id: &str,
        point: &str,
        gas_day: GasDayKey,
        party: AllocationParty,
        qty: QtyParts,
        method: AllocationMethod,
        ms: Option<&str>,
        state: AllocationState,
        supersedes: Option<&str>,
        curtailment_ref: Option<CurtailmentCitation>,
    ) -> Result<Self, AllocationError> {
        let Some(ms_raw) = ms.map(str::trim).filter(|s| !s.is_empty()) else {
            return Err(AllocationError::Codec(CodecError::MissingField("ms")));
        };
        let id = AllocationId::parse(id)
            .map_err(|e| AllocationError::InvalidId { field: "alc", detail: e.to_string() })?;
        let point = PointId::parse(point)
            .map_err(|e| AllocationError::InvalidId { field: "point", detail: e.to_string() })?;
        let ms = MeasurementVintageId::parse(ms_raw)
            .map_err(|e| AllocationError::InvalidId { field: "ms", detail: e.to_string() })?;
        let supersedes = match supersedes {
            None => None,
            Some(s) => Some(AllocationId::parse(s).map_err(|e| AllocationError::InvalidId {
                field: "supersedes",
                detail: e.to_string(),
            })?),
        };
        let rec = Self {
            id,
            point,
            gas_day,
            party,
            qty,
            method,
            ms,
            state,
            supersedes,
            curtailment_ref,
        };
        rec.validate()?;
        Ok(rec)
    }

    pub fn validate(&self) -> Result<(), AllocationError> {
        match &self.party {
            AllocationParty::ShipperContract { shipper_id, .. } => {
                validate_token(shipper_id, "shipper_id")?;
            }
            AllocationParty::ObaOperatorAccount { operator_account_id } => {
                validate_token(operator_account_id, "operator_account_id")?;
            }
        }
        validate_qty_declared(&self.qty)?;
        if self.state == AllocationState::PriorPeriodAdjusted && self.supersedes.is_none() {
            return Err(AllocationError::Codec(CodecError::MissingField("supersedes")));
        }
        if let Some(sup) = &self.supersedes
            && sup == &self.id
        {
            return Err(AllocationError::InvalidField("supersedes_self"));
        }
        if let Some(c) = &self.curtailment_ref {
            c.validate()?;
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, AllocationError> {
        self.validate()?;
        let mut w = Writer::new();
        w.text(self.id.as_str());
        w.text(self.point.as_str());
        write_gas_day(&mut w, self.gas_day);
        match &self.party {
            AllocationParty::ShipperContract { shipper_id, contract_id } => {
                w.u8(1);
                w.text(shipper_id);
                w.text(contract_id.as_str());
            }
            AllocationParty::ObaOperatorAccount { operator_account_id } => {
                w.u8(2);
                w.text(operator_account_id);
            }
        }
        write_qty(&mut w, &self.qty)?;
        w.u8(self.method as u8);
        w.text(self.ms.as_str());
        w.u8(self.state as u8);
        write_opt_text(&mut w, self.supersedes.as_ref().map(AllocationId::as_str));
        match &self.curtailment_ref {
            None => w.u8(0),
            Some(c) => {
                w.u8(1);
                write_curtailment_citation(&mut w, c);
            }
        }
        Ok(frame::encode(
            KIND_ALLOCATION,
            ALC_CURRENT_VERSION,
            &w.buf,
            MAX_ALLOCATION_BODY_BYTES,
        )?)
    }

    pub fn canonical_digest(&self) -> Result<Digest, AllocationError> {
        Ok(hash(&self.encode()?))
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        let party_json = match &self.party {
            AllocationParty::ShipperContract { shipper_id, contract_id } => JsonValue::Object(vec![
                ("contract_id".into(), JsonValue::string(contract_id.as_str())),
                ("kind".into(), JsonValue::string("shipper_contract")),
                ("shipper_id".into(), JsonValue::string(shipper_id)),
            ]),
            AllocationParty::ObaOperatorAccount { operator_account_id } => JsonValue::Object(vec![
                ("kind".into(), JsonValue::string("oba_operator_account")),
                ("operator_account_id".into(), JsonValue::string(operator_account_id)),
            ]),
        };
        JsonValue::Object(vec![
            (
                "curtailment_ref".into(),
                self.curtailment_ref
                    .as_ref()
                    .map_or(JsonValue::Null, CurtailmentCitation::to_json),
            ),
            ("gas_day".into(), JsonValue::string(self.gas_day.to_iso())),
            ("id".into(), JsonValue::string(self.id.as_str())),
            ("method".into(), JsonValue::string(self.method.as_str())),
            ("ms".into(), JsonValue::string(self.ms.as_str())),
            ("party".into(), party_json),
            ("point".into(), JsonValue::string(self.point.as_str())),
            ("qty".into(), qty_to_json(&self.qty)),
            ("schema".into(), JsonValue::string("fpline.allocation.allocation")),
            ("state".into(), JsonValue::string(self.state.as_str())),
            (
                "supersedes".into(),
                self.supersedes
                    .as_ref()
                    .map_or(JsonValue::Null, |s| JsonValue::string(s.as_str())),
            ),
            ("version".into(), JsonValue::unsigned(u64::from(ALC_CURRENT_VERSION))),
        ])
    }
}

pub fn decode_allocation(bytes: &[u8]) -> Result<Allocation, AllocationError> {
    let fr = frame::decode(
        bytes,
        KIND_ALLOCATION,
        ALC_VERSION_POLICY,
        MAX_ALLOCATION_BODY_BYTES,
    )?;
    let mut r = Reader::new(fr.body);
    let id = AllocationId::parse(&r.text()?)
        .map_err(|e| AllocationError::InvalidId { field: "alc", detail: e.to_string() })?;
    let point = PointId::parse(&r.text()?)
        .map_err(|e| AllocationError::InvalidId { field: "point", detail: e.to_string() })?;
    let gas_day = read_gas_day(&mut r)?;
    let party = match r.u8()? {
        1 => {
            let shipper_id = r.text()?;
            let contract_id = ContractId::parse(&r.text()?)
                .map_err(|e| AllocationError::InvalidId { field: "contract_id", detail: e.to_string() })?;
            AllocationParty::ShipperContract { shipper_id, contract_id }
        }
        2 => AllocationParty::ObaOperatorAccount {
            operator_account_id: r.text()?,
        },
        _ => return Err(AllocationError::Codec(CodecError::InvalidField("allocation_party"))),
    };
    let qty = read_qty(&mut r)?;
    let method = AllocationMethod::from_tag(r.u8()?)?;
    let ms = MeasurementVintageId::parse(&r.text()?)
        .map_err(|e| AllocationError::InvalidId { field: "ms", detail: e.to_string() })?;
    let state = AllocationState::from_tag(r.u8()?)?;
    let supersedes = match read_opt_text(&mut r)? {
        None => None,
        Some(s) => Some(AllocationId::parse(&s).map_err(|e| AllocationError::InvalidId {
            field: "supersedes",
            detail: e.to_string(),
        })?),
    };
    let curtailment_ref = match r.u8()? {
        0 => None,
        1 => Some(read_curtailment_citation(&mut r)?),
        _ => return Err(AllocationError::Codec(CodecError::InvalidField("curtailment_ref_tag"))),
    };
    r.finish()?;
    let rec = Allocation {
        id,
        point,
        gas_day,
        party,
        qty,
        method,
        ms,
        state,
        supersedes,
        curtailment_ref,
    };
    rec.validate()?;
    Ok(rec)
}

/// 4. `CurtailmentEvent` (`curt_`, `FMT-CURTAIL-1`, §17.2, §17.3.2, §39).
///    Canonicalized set fields make arrival/insertion order irrelevant (`canonical_set`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CurtailmentEvent {
    pub id: CurtailmentEventId,
    pub event_vintage: u32,
    pub supersedes: Option<CurtailmentEventId>,
    pub system_id: String,
    pub gas_day: GasDayKey,
    pub cycle: NaesbCycle,
    pub event_instant_unix_secs: i64,
    pub affected_scope: Vec<String>,
    pub schedule_vintage: u32,
    pub shortfall: QtyParts,
    pub remaining_flow_limit: QtyParts,
    pub elapsed_qty: QtyParts,
    pub applied_rule: String,
    pub cause: String,
    pub predecessor_schedules: Vec<ScheduledQuantityId>,
    pub affected_rights: Vec<ContractId>,
    pub notice_receipts: Vec<ReceiptRef>,
    pub credit_inputs: BTreeMap<String, QtyParts>,
    pub initiating_schedule_receipt: ReceiptRef,
    pub anchor_id: AnchorId,
    pub originating_receipt: ReceiptRef,
    pub source_access_scope: String,
}

impl ClassifiedOutput for CurtailmentEvent {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl CurtailmentEvent {
    pub fn canonicalized(&self) -> Result<Self, AllocationError> {
        if self.event_vintage == 0 {
            return Err(AllocationError::InvalidField("event_vintage"));
        }
        if self.schedule_vintage == 0 {
            return Err(AllocationError::InvalidField("schedule_vintage"));
        }
        if self.event_vintage > 1 && self.supersedes.is_none() {
            return Err(AllocationError::Codec(CodecError::MissingField("supersedes")));
        }
        if let Some(sup) = &self.supersedes
            && sup == &self.id
        {
            return Err(AllocationError::InvalidField("supersedes_self"));
        }
        validate_token(&self.system_id, "system_id")?;
        validate_qty_declared(&self.shortfall)?;
        validate_qty_declared(&self.remaining_flow_limit)?;
        validate_qty_declared(&self.elapsed_qty)?;
        validate_token(&self.applied_rule, "applied_rule")?;
        validate_token(&self.cause, "cause")?;
        validate_token(&self.source_access_scope, "source_access_scope")?;
        if self.affected_scope.is_empty() || self.affected_scope.len() > MAX_SET_ITEMS {
            return Err(AllocationError::InvalidField("affected_scope"));
        }
        for s in &self.affected_scope {
            validate_token(s, "affected_scope")?;
        }
        if self.predecessor_schedules.len() > MAX_SET_ITEMS
            || self.affected_rights.len() > MAX_SET_ITEMS
            || self.notice_receipts.len() > MAX_SET_ITEMS
            || self.credit_inputs.len() > MAX_SET_ITEMS
        {
            return Err(AllocationError::InvalidField("set_length_limit"));
        }
        for (k, v) in &self.credit_inputs {
            validate_token(k, "credit_input_key")?;
            validate_qty_declared(v)?;
        }

        let affected_scope = canonical_set(self.affected_scope.clone(), |s| s.as_bytes().to_vec())?;
        let predecessor_schedules = canonical_set(self.predecessor_schedules.clone(), |id| {
            id.as_str().as_bytes().to_vec()
        })?;
        let affected_rights = canonical_set(self.affected_rights.clone(), |id| {
            id.as_str().as_bytes().to_vec()
        })?;
        let notice_receipts = canonical_set(self.notice_receipts.clone(), |r| {
            let mut key = r.receipt_id.as_str().as_bytes().to_vec();
            key.push(0);
            key.extend_from_slice(&r.digest);
            key
        })?;

        Ok(Self {
            id: self.id.clone(),
            event_vintage: self.event_vintage,
            supersedes: self.supersedes.clone(),
            system_id: self.system_id.clone(),
            gas_day: self.gas_day,
            cycle: self.cycle,
            event_instant_unix_secs: self.event_instant_unix_secs,
            affected_scope,
            schedule_vintage: self.schedule_vintage,
            shortfall: self.shortfall.clone(),
            remaining_flow_limit: self.remaining_flow_limit.clone(),
            elapsed_qty: self.elapsed_qty.clone(),
            applied_rule: self.applied_rule.clone(),
            cause: self.cause.clone(),
            predecessor_schedules,
            affected_rights,
            notice_receipts,
            credit_inputs: self.credit_inputs.clone(),
            initiating_schedule_receipt: self.initiating_schedule_receipt.clone(),
            anchor_id: self.anchor_id.clone(),
            originating_receipt: self.originating_receipt.clone(),
            source_access_scope: self.source_access_scope.clone(),
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, AllocationError> {
        let canon = self.canonicalized()?;
        let mut w = Writer::new();
        w.text(canon.id.as_str());
        w.u32(canon.event_vintage);
        write_opt_text(&mut w, canon.supersedes.as_ref().map(CurtailmentEventId::as_str));
        w.text(&canon.system_id);
        write_gas_day(&mut w, canon.gas_day);
        w.u8(canon.cycle as u8);
        w.i64(canon.event_instant_unix_secs);
        w.u32(canon.affected_scope.len() as u32);
        for s in &canon.affected_scope {
            w.text(s);
        }
        w.u32(canon.schedule_vintage);
        write_qty(&mut w, &canon.shortfall)?;
        write_qty(&mut w, &canon.remaining_flow_limit)?;
        write_qty(&mut w, &canon.elapsed_qty)?;
        w.text(&canon.applied_rule);
        w.text(&canon.cause);
        w.u32(canon.predecessor_schedules.len() as u32);
        for id in &canon.predecessor_schedules {
            w.text(id.as_str());
        }
        w.u32(canon.affected_rights.len() as u32);
        for id in &canon.affected_rights {
            w.text(id.as_str());
        }
        w.u32(canon.notice_receipts.len() as u32);
        for nr in &canon.notice_receipts {
            write_receipt_ref(&mut w, nr);
        }
        w.u32(canon.credit_inputs.len() as u32);
        for (k, v) in &canon.credit_inputs {
            w.text(k);
            write_qty(&mut w, v)?;
        }
        write_receipt_ref(&mut w, &canon.initiating_schedule_receipt);
        w.text(canon.anchor_id.as_str());
        write_receipt_ref(&mut w, &canon.originating_receipt);
        w.text(&canon.source_access_scope);
        Ok(frame::encode(
            KIND_CURTAILMENT_EVENT,
            CURT_CURRENT_VERSION,
            &w.buf,
            MAX_ALLOCATION_BODY_BYTES,
        )?)
    }

    pub fn canonical_digest(&self) -> Result<Digest, AllocationError> {
        Ok(hash(&self.encode()?))
    }

    /// Derive the immutable `CurtailmentCitation` embedded by every affected `sch_`,
    /// `alc_`, and billing/credit record (`§17.2` stability invariant).
    pub fn citation(&self) -> Result<CurtailmentCitation, AllocationError> {
        let dig = self.canonical_digest()?;
        Ok(CurtailmentCitation {
            curtailment_id: self.id.clone(),
            event_digest: *dig.as_bytes(),
            originating_receipt: self.originating_receipt.clone(),
            source_access_scope: self.source_access_scope.clone(),
        })
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        let canon = self.canonicalized();
        let view = canon.as_ref().unwrap_or(self);
        let credit_obj = view
            .credit_inputs
            .iter()
            .map(|(k, v)| (k.clone(), qty_to_json(v)))
            .collect();
        JsonValue::Object(vec![
            (
                "affected_rights".into(),
                JsonValue::Array(
                    view.affected_rights
                        .iter()
                        .map(|c| JsonValue::string(c.as_str()))
                        .collect(),
                ),
            ),
            (
                "affected_scope".into(),
                JsonValue::Array(
                    view.affected_scope.iter().map(JsonValue::string).collect(),
                ),
            ),
            ("anchor_id".into(), JsonValue::string(view.anchor_id.as_str())),
            ("applied_rule".into(), JsonValue::string(&view.applied_rule)),
            ("cause".into(), JsonValue::string(&view.cause)),
            ("credit_inputs".into(), JsonValue::Object(credit_obj)),
            ("cycle".into(), JsonValue::string(view.cycle.as_str())),
            ("elapsed_qty".into(), qty_to_json(&view.elapsed_qty)),
            (
                "event_instant_unix_secs".into(),
                JsonValue::Number(view.event_instant_unix_secs.to_string()),
            ),
            ("event_vintage".into(), JsonValue::unsigned(u64::from(view.event_vintage))),
            ("gas_day".into(), JsonValue::string(view.gas_day.to_iso())),
            ("id".into(), JsonValue::string(view.id.as_str())),
            (
                "initiating_schedule_receipt".into(),
                view.initiating_schedule_receipt.to_json(),
            ),
            (
                "notice_receipts".into(),
                JsonValue::Array(view.notice_receipts.iter().map(ReceiptRef::to_json).collect()),
            ),
            ("originating_receipt".into(), view.originating_receipt.to_json()),
            (
                "predecessor_schedules".into(),
                JsonValue::Array(
                    view.predecessor_schedules
                        .iter()
                        .map(|s| JsonValue::string(s.as_str()))
                        .collect(),
                ),
            ),
            ("remaining_flow_limit".into(), qty_to_json(&view.remaining_flow_limit)),
            ("schedule_vintage".into(), JsonValue::unsigned(u64::from(view.schedule_vintage))),
            ("schema".into(), JsonValue::string("fpline.allocation.curtailment_event")),
            ("shortfall".into(), qty_to_json(&view.shortfall)),
            ("source_access_scope".into(), JsonValue::string(&view.source_access_scope)),
            (
                "supersedes".into(),
                view.supersedes
                    .as_ref()
                    .map_or(JsonValue::Null, |s| JsonValue::string(s.as_str())),
            ),
            ("system_id".into(), JsonValue::string(&view.system_id)),
            ("version".into(), JsonValue::unsigned(u64::from(CURT_CURRENT_VERSION))),
        ])
    }
}

pub fn decode_curtailment_event(bytes: &[u8]) -> Result<CurtailmentEvent, AllocationError> {
    let fr = frame::decode(
        bytes,
        KIND_CURTAILMENT_EVENT,
        CURT_VERSION_POLICY,
        MAX_ALLOCATION_BODY_BYTES,
    )?;
    let mut r = Reader::new(fr.body);
    let id = CurtailmentEventId::parse(&r.text()?)
        .map_err(|e| AllocationError::InvalidId { field: "curt", detail: e.to_string() })?;
    let event_vintage = r.u32()?;
    let supersedes = match read_opt_text(&mut r)? {
        None => None,
        Some(s) => Some(CurtailmentEventId::parse(&s).map_err(|e| AllocationError::InvalidId {
            field: "supersedes",
            detail: e.to_string(),
        })?),
    };
    let system_id = r.text()?;
    let gas_day = read_gas_day(&mut r)?;
    let cycle = NaesbCycle::from_tag(r.u8()?)?;
    let event_instant_unix_secs = r.i64()?;

    let scope_len = r.count()?;
    let mut affected_scope = Vec::with_capacity(scope_len);
    for _ in 0..scope_len {
        affected_scope.push(r.text()?);
    }
    require_strictly_sorted_bytes(&affected_scope, |s| s.as_bytes(), "affected_scope")?;

    let schedule_vintage = r.u32()?;
    let shortfall = read_qty(&mut r)?;
    let remaining_flow_limit = read_qty(&mut r)?;
    let elapsed_qty = read_qty(&mut r)?;
    let applied_rule = r.text()?;
    let cause = r.text()?;

    let pred_len = r.count()?;
    let mut predecessor_schedules = Vec::with_capacity(pred_len);
    for _ in 0..pred_len {
        predecessor_schedules.push(ScheduledQuantityId::parse(&r.text()?).map_err(|e| {
            AllocationError::InvalidId { field: "predecessor_schedules", detail: e.to_string() }
        })?);
    }
    require_strictly_sorted_bytes(
        &predecessor_schedules,
        |id| id.as_str().as_bytes(),
        "predecessor_schedules",
    )?;

    let rights_len = r.count()?;
    let mut affected_rights = Vec::with_capacity(rights_len);
    for _ in 0..rights_len {
        affected_rights.push(ContractId::parse(&r.text()?).map_err(|e| {
            AllocationError::InvalidId { field: "affected_rights", detail: e.to_string() }
        })?);
    }
    require_strictly_sorted_bytes(
        &affected_rights,
        |id| id.as_str().as_bytes(),
        "affected_rights",
    )?;

    let notice_len = r.count()?;
    let mut notice_receipts = Vec::with_capacity(notice_len);
    for _ in 0..notice_len {
        notice_receipts.push(read_receipt_ref(&mut r)?);
    }
    require_strictly_sorted_receipts(&notice_receipts)?;

    let credit_len = r.count()?;
    let mut credit_inputs = BTreeMap::new();
    let mut prev_key: Option<String> = None;
    for _ in 0..credit_len {
        let k = r.text()?;
        if let Some(prev) = &prev_key
            && prev.as_bytes() >= k.as_bytes()
        {
            return Err(AllocationError::Codec(CodecError::NonCanonical("credit_inputs")));
        }
        prev_key = Some(k.clone());
        let v = read_qty(&mut r)?;
        credit_inputs.insert(k, v);
    }

    let initiating_schedule_receipt = read_receipt_ref(&mut r)?;
    let anchor_id = AnchorId::parse(&r.text()?)
        .map_err(|e| AllocationError::InvalidId { field: "anchor_id", detail: e.to_string() })?;
    let originating_receipt = read_receipt_ref(&mut r)?;
    let source_access_scope = r.text()?;
    r.finish()?;

    let rec = CurtailmentEvent {
        id,
        event_vintage,
        supersedes,
        system_id,
        gas_day,
        cycle,
        event_instant_unix_secs,
        affected_scope,
        schedule_vintage,
        shortfall,
        remaining_flow_limit,
        elapsed_qty,
        applied_rule,
        cause,
        predecessor_schedules,
        affected_rights,
        notice_receipts,
        credit_inputs,
        initiating_schedule_receipt,
        anchor_id,
        originating_receipt,
        source_access_scope,
    };
    rec.canonicalized()
}

/// 5. Neutral curtailment service-credit citation (`bil_`) used to verify cross-record
///    `curt_` stability across schedules, covered allocation, and billing/credit (`BD-816` AC #3).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServiceCreditCitation {
    pub billing_id: RuntimeId,
    pub contract_id: ContractId,
    pub allocation_id: AllocationId,
    pub gas_day: GasDayKey,
    pub credited_qty: QtyParts,
    pub curtailment_ref: CurtailmentCitation,
}

impl ClassifiedOutput for ServiceCreditCitation {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl ServiceCreditCitation {
    pub fn validate(&self) -> Result<(), AllocationError> {
        if !self.billing_id.as_str().starts_with("bil_") {
            return Err(AllocationError::InvalidId {
                field: "billing_id",
                detail: "billing_id must carry `bil_` prefix".into(),
            });
        }
        validate_qty_declared(&self.credited_qty)?;
        self.curtailment_ref.validate()
    }

    pub fn encode(&self) -> Result<Vec<u8>, AllocationError> {
        self.validate()?;
        let mut w = Writer::new();
        w.text(self.billing_id.as_str());
        w.text(self.contract_id.as_str());
        w.text(self.allocation_id.as_str());
        write_gas_day(&mut w, self.gas_day);
        write_qty(&mut w, &self.credited_qty)?;
        write_curtailment_citation(&mut w, &self.curtailment_ref);
        Ok(frame::encode(
            KIND_SERVICE_CREDIT_CITATION,
            CREDIT_CURRENT_VERSION,
            &w.buf,
            MAX_ALLOCATION_BODY_BYTES,
        )?)
    }

    pub fn canonical_digest(&self) -> Result<Digest, AllocationError> {
        Ok(hash(&self.encode()?))
    }

    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(vec![
            ("allocation_id".into(), JsonValue::string(self.allocation_id.as_str())),
            ("billing_id".into(), JsonValue::string(self.billing_id.as_str())),
            ("contract_id".into(), JsonValue::string(self.contract_id.as_str())),
            ("credited_qty".into(), qty_to_json(&self.credited_qty)),
            ("curtailment_ref".into(), self.curtailment_ref.to_json()),
            ("gas_day".into(), JsonValue::string(self.gas_day.to_iso())),
            ("schema".into(), JsonValue::string("fpline.allocation.service_credit_citation")),
            ("version".into(), JsonValue::unsigned(u64::from(CREDIT_CURRENT_VERSION))),
        ])
    }
}

pub fn decode_service_credit_citation(bytes: &[u8]) -> Result<ServiceCreditCitation, AllocationError> {
    let fr = frame::decode(
        bytes,
        KIND_SERVICE_CREDIT_CITATION,
        CREDIT_VERSION_POLICY,
        MAX_ALLOCATION_BODY_BYTES,
    )?;
    let mut r = Reader::new(fr.body);
    let billing_id = RuntimeId::parse(&r.text()?)
        .map_err(|e| AllocationError::InvalidId { field: "billing_id", detail: e.to_string() })?;
    let contract_id = ContractId::parse(&r.text()?)
        .map_err(|e| AllocationError::InvalidId { field: "contract_id", detail: e.to_string() })?;
    let allocation_id = AllocationId::parse(&r.text()?)
        .map_err(|e| AllocationError::InvalidId { field: "allocation_id", detail: e.to_string() })?;
    let gas_day = read_gas_day(&mut r)?;
    let credited_qty = read_qty(&mut r)?;
    let curtailment_ref = read_curtailment_citation(&mut r)?;
    r.finish()?;
    let rec = ServiceCreditCitation {
        billing_id,
        contract_id,
        allocation_id,
        gas_day,
        credited_qty,
        curtailment_ref,
    };
    rec.validate()?;
    Ok(rec)
}

/// Any decoded neutral S0 allocation record dispatched by its FPLN frame kind.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AnyAllocationRecord {
    ScheduledQuantity(DecodedScheduledQuantity),
    MeasurementVintage(MeasurementVintage),
    Allocation(Allocation),
    CurtailmentEvent(CurtailmentEvent),
    ServiceCreditCitation(ServiceCreditCitation),
}

impl AnyAllocationRecord {
    pub fn to_canonical_json_bytes(&self) -> Result<Vec<u8>, AllocationError> {
        let v = match self {
            Self::ScheduledQuantity(d) => d.record.to_json_for_version(d.wire_version),
            Self::MeasurementVintage(m) => m.to_json(),
            Self::Allocation(a) => a.to_json(),
            Self::CurtailmentEvent(c) => c.to_json(),
            Self::ServiceCreditCitation(s) => s.to_json(),
        };
        encode_sorted(&v).map_err(|_| AllocationError::InvalidField("json_encode"))
    }
}

/// Live schema/version dispatcher for all `BD-816` FPLN allocation records.
/// Refuses unknown schema kind IDs, versions outside N/N-1, truncated frames, and CRC32C flips.
#[doc = "fpline-fuzz-entry: allocation_codec"]
pub fn decode_any(bytes: &[u8]) -> Result<AnyAllocationRecord, AllocationError> {
    if bytes.len() < frame::HEADER_LEN {
        return Err(AllocationError::Codec(CodecError::Truncated {
            needed: frame::HEADER_LEN,
            available: bytes.len(),
        }));
    }
    if bytes[..4] != frame::MAGIC {
        return Err(AllocationError::Codec(CodecError::BadMagic));
    }
    let kind = u16::from_le_bytes([bytes[4], bytes[5]]);
    match kind {
        KIND_SCHEDULED_QUANTITY => Ok(AnyAllocationRecord::ScheduledQuantity(
            decode_scheduled_quantity(bytes)?,
        )),
        KIND_MEASUREMENT_VINTAGE => Ok(AnyAllocationRecord::MeasurementVintage(
            decode_measurement_vintage(bytes)?,
        )),
        KIND_ALLOCATION => Ok(AnyAllocationRecord::Allocation(decode_allocation(bytes)?)),
        KIND_CURTAILMENT_EVENT => Ok(AnyAllocationRecord::CurtailmentEvent(
            decode_curtailment_event(bytes)?,
        )),
        KIND_SERVICE_CREDIT_CITATION => Ok(AnyAllocationRecord::ServiceCreditCitation(
            decode_service_credit_citation(bytes)?,
        )),
        other => Err(AllocationError::Codec(CodecError::WrongKind {
            expected: KIND_SCHEDULED_QUANTITY,
            observed: other,
        })),
    }
}

// ============================================================================
// Wire helpers (bounded, canonical, zero unsafe)
// ============================================================================

pub fn validate_qty_declared(parts: &QtyParts) -> Result<(), AllocationError> {
    if !DECLARED_ALLOCATION_UNITS.contains(&parts.kind.as_str()) {
        return Err(AllocationError::UndeclaredUnit { unit: parts.kind.clone() });
    }
    parts.validate()?;
    Ok(())
}

fn validate_token(s: &str, field: &'static str) -> Result<(), AllocationError> {
    if s.is_empty()
        || s.len() > MAX_TEXT_LEN
        || s.chars().any(char::is_control)
        || s.trim() != s
    {
        return Err(AllocationError::InvalidField(field));
    }
    Ok(())
}

fn encode_sch_v1_core(w: &mut Writer, rec: &ScheduledQuantity) -> Result<(), AllocationError> {
    w.text(rec.id.as_str());
    w.text(rec.nom.as_str());
    w.text(rec.point.as_str());
    write_gas_day(w, rec.gas_day);
    w.u8(rec.cycle as u8);
    write_qty(w, &rec.qty)?;
    w.u8(rec.priority_class as u8);
    write_opt_text(w, rec.binding_constraint.as_deref());
    write_qty(w, &rec.bumped_qty)?;
    write_qty(w, &rec.epsq)?;
    match &rec.posted_receipt {
        None => w.u8(0),
        Some(pr) => {
            w.u8(1);
            write_receipt_ref(w, pr);
        }
    }
    w.text(&rec.receipt_scope);
    Ok(())
}

fn decode_sch_v1_core(r: &mut Reader<'_>) -> Result<ScheduledQuantity, AllocationError> {
    let id = ScheduledQuantityId::parse(&r.text()?)
        .map_err(|e| AllocationError::InvalidId { field: "sch", detail: e.to_string() })?;
    let nom = NominationId::parse(&r.text()?)
        .map_err(|e| AllocationError::InvalidId { field: "nom", detail: e.to_string() })?;
    let point = PointId::parse(&r.text()?)
        .map_err(|e| AllocationError::InvalidId { field: "point", detail: e.to_string() })?;
    let gas_day = read_gas_day(r)?;
    let cycle = NaesbCycle::from_tag(r.u8()?)?;
    let qty = read_qty(r)?;
    let priority_class = PriorityClass::from_tag(r.u8()?)?;
    let binding_constraint = read_opt_text(r)?;
    let bumped_qty = read_qty(r)?;
    let epsq = read_qty(r)?;
    let posted_receipt = match r.u8()? {
        0 => None,
        1 => Some(read_receipt_ref(r)?),
        _ => return Err(AllocationError::Codec(CodecError::InvalidField("posted_receipt_tag"))),
    };
    let receipt_scope = r.text()?;
    Ok(ScheduledQuantity {
        id,
        nom,
        point,
        gas_day,
        cycle,
        qty,
        priority_class,
        binding_constraint,
        bumped_qty,
        epsq,
        posted_receipt,
        receipt_scope,
        curtailment_ref: None,
    })
}

fn write_gas_day(w: &mut Writer, gd: GasDayKey) {
    w.u16(gd.year);
    w.u8(gd.month);
    w.u8(gd.day);
}

fn read_gas_day(r: &mut Reader<'_>) -> Result<GasDayKey, AllocationError> {
    let year = r.u16()?;
    let month = r.u8()?;
    let day = r.u8()?;
    GasDayKey::new(year, month, day)
}

fn write_qty(w: &mut Writer, parts: &QtyParts) -> Result<(), AllocationError> {
    validate_qty_declared(parts)?;
    let encoded = qty::encode(parts)?;
    w.u32(encoded.len() as u32);
    w.buf.extend_from_slice(&encoded);
    Ok(())
}

fn read_qty(r: &mut Reader<'_>) -> Result<QtyParts, AllocationError> {
    let len = r.u32()? as usize;
    if len > qty::MAX_BODY_LEN + frame::HEADER_LEN + frame::CHECKSUM_LEN {
        return Err(AllocationError::Codec(CodecError::LengthLimit {
            declared: len,
            maximum: qty::MAX_BODY_LEN + frame::HEADER_LEN + frame::CHECKSUM_LEN,
        }));
    }
    let slice = r.take(len)?;
    let parts = qty::decode(slice)?;
    validate_qty_declared(&parts)?;
    Ok(parts)
}

fn write_receipt_ref(w: &mut Writer, rr: &ReceiptRef) {
    w.text(rr.receipt_id.as_str());
    w.buf.extend_from_slice(&rr.digest);
}

fn read_receipt_ref(r: &mut Reader<'_>) -> Result<ReceiptRef, AllocationError> {
    let receipt_id = ReceiptId::parse(&r.text()?)
        .map_err(|e| AllocationError::InvalidId { field: "receipt_id", detail: e.to_string() })?;
    let dig_slice = r.take(32)?;
    let mut digest = [0u8; 32];
    digest.copy_from_slice(dig_slice);
    Ok(ReceiptRef { receipt_id, digest })
}

fn write_curtailment_citation(w: &mut Writer, c: &CurtailmentCitation) {
    w.text(c.curtailment_id.as_str());
    w.buf.extend_from_slice(&c.event_digest);
    write_receipt_ref(w, &c.originating_receipt);
    w.text(&c.source_access_scope);
}

fn read_curtailment_citation(r: &mut Reader<'_>) -> Result<CurtailmentCitation, AllocationError> {
    let curtailment_id = CurtailmentEventId::parse(&r.text()?).map_err(|e| {
        AllocationError::InvalidId { field: "curtailment_id", detail: e.to_string() }
    })?;
    let mut event_digest = [0u8; 32];
    event_digest.copy_from_slice(r.take(32)?);
    let originating_receipt = read_receipt_ref(r)?;
    let source_access_scope = r.text()?;
    let c = CurtailmentCitation {
        curtailment_id,
        event_digest,
        originating_receipt,
        source_access_scope,
    };
    c.validate()?;
    Ok(c)
}

fn write_opt_text(w: &mut Writer, value: Option<&str>) {
    match value {
        None => w.u8(0),
        Some(s) => {
            w.u8(1);
            w.text(s);
        }
    }
}

fn read_opt_text(r: &mut Reader<'_>) -> Result<Option<String>, AllocationError> {
    match r.u8()? {
        0 => Ok(None),
        1 => Ok(Some(r.text()?)),
        _ => Err(AllocationError::Codec(CodecError::InvalidField("option_tag"))),
    }
}

fn require_strictly_sorted_bytes<T, F: Fn(&T) -> &[u8]>(
    items: &[T],
    key: F,
    field: &'static str,
) -> Result<(), AllocationError> {
    for pair in items.windows(2) {
        if key(&pair[0]) >= key(&pair[1]) {
            return Err(AllocationError::Codec(CodecError::NonCanonical(field)));
        }
    }
    Ok(())
}

fn require_strictly_sorted_receipts(items: &[ReceiptRef]) -> Result<(), AllocationError> {
    for pair in items.windows(2) {
        let a = (pair[0].receipt_id.as_str().as_bytes(), pair[0].digest);
        let b = (pair[1].receipt_id.as_str().as_bytes(), pair[1].digest);
        if a >= b {
            return Err(AllocationError::Codec(CodecError::NonCanonical("notice_receipts")));
        }
    }
    Ok(())
}

fn qty_to_json(q: &QtyParts) -> JsonValue {
    JsonValue::Object(vec![
        ("basis".into(), JsonValue::string(&q.basis)),
        (
            "currency".into(),
            q.currency.as_deref().map_or(JsonValue::Null, JsonValue::string),
        ),
        ("kind".into(), JsonValue::string(&q.kind)),
        ("mantissa".into(), JsonValue::Number(q.mantissa.to_string())),
        ("reporting_scale".into(), JsonValue::unsigned(u64::from(q.reporting_scale))),
        ("scale".into(), JsonValue::unsigned(u64::from(q.scale))),
        ("source_scale".into(), JsonValue::unsigned(u64::from(q.source_scale))),
    ])
}

struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    fn new() -> Self { Self { buf: Vec::with_capacity(256) } }
    fn u8(&mut self, v: u8) { self.buf.push(v); }
    fn u16(&mut self, v: u16) { self.buf.extend_from_slice(&v.to_le_bytes()); }
    fn u32(&mut self, v: u32) { self.buf.extend_from_slice(&v.to_le_bytes()); }
    fn i64(&mut self, v: i64) { self.buf.extend_from_slice(&v.to_le_bytes()); }
    fn text(&mut self, s: &str) {
        let len = u16::try_from(s.len()).expect("validated token len <= MAX_TEXT_LEN");
        self.u16(len);
        self.buf.extend_from_slice(s.as_bytes());
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self { Self { bytes, pos: 0 } }
    fn take(&mut self, n: usize) -> Result<&'a [u8], AllocationError> {
        let rem = self.bytes.len() - self.pos;
        if n > rem {
            return Err(AllocationError::Codec(CodecError::Truncated {
                needed: n,
                available: rem,
            }));
        }
        let start = self.pos;
        self.pos += n;
        Ok(&self.bytes[start..self.pos])
    }
    fn u8(&mut self) -> Result<u8, AllocationError> { Ok(self.take(1)?[0]) }
    fn u16(&mut self) -> Result<u16, AllocationError> {
        let s = self.take(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }
    fn u32(&mut self) -> Result<u32, AllocationError> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn i64(&mut self) -> Result<i64, AllocationError> {
        let s = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(s);
        Ok(i64::from_le_bytes(a))
    }
    fn count(&mut self) -> Result<usize, AllocationError> {
        let n = self.u32()? as usize;
        if n > MAX_SET_ITEMS {
            return Err(AllocationError::Codec(CodecError::LengthLimit {
                declared: n,
                maximum: MAX_SET_ITEMS,
            }));
        }
        Ok(n)
    }
    fn text(&mut self) -> Result<String, AllocationError> {
        let len = self.u16()? as usize;
        if len > MAX_TEXT_LEN {
            return Err(AllocationError::Codec(CodecError::LengthLimit {
                declared: len,
                maximum: MAX_TEXT_LEN,
            }));
        }
        let s = std::str::from_utf8(self.take(len)?)
            .map_err(|_| AllocationError::Codec(CodecError::InvalidUtf8))?;
        Ok(s.to_owned())
    }
    fn finish(&self) -> Result<(), AllocationError> {
        if self.pos != self.bytes.len() {
            return Err(AllocationError::Codec(CodecError::TrailingBytes));
        }
        Ok(())
    }
}
