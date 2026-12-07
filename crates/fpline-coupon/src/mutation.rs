//! `BD-043` pre-registered mutation and fault-injection framework, `FaultLibrary`
//! (`BD-042` V-10 contract), and `BD-082` (`GATE-RB-04`) D-11 12-class library,
//! required-input direct-control registry, consumer registrations, and `BDF-061`
//! qualified C2/C3 attribution verifier (`§19.8`, `§43.4`, `§51.5–§51.6`, `D-11 F20/F43`).
//!
//! Zero protected D-02 flag names or retired aliases appear as source literals.
//! Zero `f64` arithmetic enters any pass/fail gate predicate.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_core::Digest;
use fpline_core::hash::{Hasher, hash, keyed_hash};
use fpline_envelope::{JsonValue, json};
use fpline_object::CasStore;

use crate::runner::{ClaimKind, GateChildReceipt};

pub const GATE_RB_04_ID: &str = "GATE-RB-04";
pub const GATE_RB_04_STAGE_M0: &str = "GATE-RB-04/M0";
pub const GATE_RB_04_DETERMINISTIC_COUNT: usize = 8;
pub const GATE_RB_04_STOCHASTIC_COUNT: usize = 4;
pub const GATE_RB_04_STOCHASTIC_TRIALS: u32 = 200;
pub const GATE_RB_04_BASE_TRIALS: u64 = 8 + 4 * 200; // 808

/// Stable identifier of a direct or exact-KA control expected to catch a mutation class.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ControlId(pub String);

impl ControlId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ControlId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Classification of a registered mutation class (`§51.6`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum MutationKind {
    Deterministic,
    Stochastic,
    Exploratory,
}

impl MutationKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Deterministic => "deterministic",
            Self::Stochastic => "stochastic",
            Self::Exploratory => "exploratory",
        }
    }

    #[must_use]
    pub const fn is_binding_kind(self) -> bool {
        !matches!(self, Self::Exploratory)
    }
}

/// Required input domain touched by a mutation class.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum RequiredInputKind {
    Form6,
    Form2,
    Tariff,
    Bls,
    SurveyRawObject,
    EnvelopeWire,
    ServiceLedger,
    ProjectionStore,
    CliSurface,
    SupplyChain,
    AllocationCodec,
    ProverClose,
}

impl RequiredInputKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Form6 => "form6",
            Self::Form2 => "form2",
            Self::Tariff => "tariff",
            Self::Bls => "bls",
            Self::SurveyRawObject => "survey_raw_object",
            Self::EnvelopeWire => "envelope_wire",
            Self::ServiceLedger => "service_ledger",
            Self::ProjectionStore => "projection_store",
            Self::CliSurface => "cli_surface",
            Self::SupplyChain => "supply_chain",
            Self::AllocationCodec => "allocation_codec",
            Self::ProverClose => "prover_close",
        }
    }
}

/// Typed failure modes of the mutation framework and V-10 `FaultLibrary` validator.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MutationError {
    EmptyLibrary,
    DuplicateClass(String),
    InvalidClassId(String),
    EmptyControls(String),
    InvalidTrialCount { class_id: String, kind: MutationKind, trials: u32 },
    UnregisteredLibrary(String),
    LibraryDigestMismatch { expected: String, observed: String },
    UnknownClass(String),
    UnregisteredControl { class_id: String, control: String },
    TrialIndexOutOfRange { class_id: String, trial: u32, max_exclusive: u32 },
    DuplicateTrial { class_id: String, trial: u32 },
    MissingExpectedRefusal { class_id: String },
    ReceiptInvalidated { receipt_library: String, current_library: String },
    Cas(String),
}

impl fmt::Display for MutationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLibrary => f.write_str("mutation library must contain at least one entry"),
            Self::DuplicateClass(c) => write!(f, "duplicate mutation class_id `{c}`"),
            Self::InvalidClassId(c) => write!(f, "invalid mutation class_id `{c}`"),
            Self::EmptyControls(c) => write!(f, "mutation class `{c}` declares zero direct controls"),
            Self::InvalidTrialCount { class_id, kind, trials } => write!(
                f,
                "invalid trial count {trials} for {:?} class `{class_id}`",
                kind
            ),
            Self::UnregisteredLibrary(d) => write!(
                f,
                "refusing to run trials against unregistered mutation library `{d}`"
            ),
            Self::LibraryDigestMismatch { expected, observed } => write!(
                f,
                "V-10 library digest mismatch: expected `{expected}`, observed `{observed}`"
            ),
            Self::UnknownClass(c) => write!(f, "V-10 unknown fault.class `{c}` not in registered library"),
            Self::UnregisteredControl { class_id, control } => write!(
                f,
                "V-10 control `{control}` is not registered for fault.class `{class_id}`"
            ),
            Self::TrialIndexOutOfRange { class_id, trial, max_exclusive } => write!(
                f,
                "V-10 fault.trial {trial} out of range 0..{max_exclusive} for class `{class_id}`"
            ),
            Self::DuplicateTrial { class_id, trial } => {
                write!(f, "duplicate trial ({class_id}, {trial}) in trial batch")
            }
            Self::MissingExpectedRefusal { class_id } => {
                write!(f, "class `{class_id}` requires a valid refusal code when declared")
            }
            Self::ReceiptInvalidated { receipt_library, current_library } => write!(
                f,
                "INV-COUP-06: receipt library `{receipt_library}` invalidated by current library `{current_library}`"
            ),
            Self::Cas(msg) => write!(f, "CAS storage error: {msg}"),
        }
    }
}

impl std::error::Error for MutationError {}

/// Lookup trait shared with `BD-042` (`fpline.testlog/1` V-10 validator).
pub trait FaultLibrary {
    fn library_digest(&self) -> Digest;
    fn has_class(&self, class_id: &str) -> bool;
    fn controls(&self, class_id: &str) -> &[ControlId];
    fn trials(&self, class_id: &str) -> u32;
    fn kind(&self, class_id: &str) -> Option<MutationKind>;

    /// Validate one `fpline.testlog/1` `fault` record under `BD-042` rule V-10:
    /// - `fault.library` MUST equal `run_start_library` and `self.library_digest()`;
    /// - `fault.class` MUST exist in this pre-registered library;
    /// - `fault.trial` MUST be strictly less than `self.trials(class)`;
    /// - `fault.control` MUST be `"missed"` or a registered control for `fault.class`.
    fn validate_v10_fault_record(
        &self,
        run_start_library: Digest,
        fault_class: &str,
        fault_library: Digest,
        fault_trial: u32,
        fault_control: &str,
    ) -> Result<(), MutationError> {
        let expected = self.library_digest();
        if run_start_library != expected {
            return Err(MutationError::LibraryDigestMismatch {
                expected: format!("blake3:{}", expected.to_hex()),
                observed: format!("blake3:{}", run_start_library.to_hex()),
            });
        }
        if fault_library != expected {
            return Err(MutationError::LibraryDigestMismatch {
                expected: format!("blake3:{}", expected.to_hex()),
                observed: format!("blake3:{}", fault_library.to_hex()),
            });
        }
        if !self.has_class(fault_class) {
            return Err(MutationError::UnknownClass(fault_class.to_owned()));
        }
        let max_trials = self.trials(fault_class);
        if fault_trial >= max_trials {
            return Err(MutationError::TrialIndexOutOfRange {
                class_id: fault_class.to_owned(),
                trial: fault_trial,
                max_exclusive: max_trials,
            });
        }
        if fault_control != "missed"
            && !self.controls(fault_class).iter().any(|c| c.as_str() == fault_control)
        {
            return Err(MutationError::UnregisteredControl {
                class_id: fault_class.to_owned(),
                control: fault_control.to_owned(),
            });
        }
        Ok(())
    }
}

/// One pre-registered mutation class entry (`BD-043`, `§51.6`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MutationClassEntry {
    pub class_id: String,
    pub description: String,
    pub kind: MutationKind,
    pub trials: u32,
    pub seed_rule: String,
    pub applicability: String,
    pub fixture_digest: Digest,
    pub capture_record_id: String,
    pub inputs: Vec<RequiredInputKind>,
    pub controls: Vec<ControlId>,
    pub ka_check: Option<String>,
    pub expected_refusal_code: Option<u16>,
    /// True strictly for the 12 binding D-11 classes inside the `GATE-RB-04` 808-trial denominator.
    pub in_gate_rb04_denominator: bool,
    pub owner_bead: String,
}

impl MutationClassEntry {
    fn validate(&self) -> Result<(), MutationError> {
        if self.class_id.trim().is_empty()
            || self.class_id.contains(char::is_whitespace)
            || self.class_id.len() > 128
        {
            return Err(MutationError::InvalidClassId(self.class_id.clone()));
        }
        if self.controls.is_empty() {
            return Err(MutationError::EmptyControls(self.class_id.clone()));
        }
        if self.controls.iter().any(|c| c.as_str().trim().is_empty() || c.as_str() == "missed") {
            return Err(MutationError::EmptyControls(self.class_id.clone()));
        }
        if self.trials == 0 {
            return Err(MutationError::InvalidTrialCount {
                class_id: self.class_id.clone(),
                kind: self.kind,
                trials: self.trials,
            });
        }
        if self.kind == MutationKind::Deterministic && self.trials != 1 {
            return Err(MutationError::InvalidTrialCount {
                class_id: self.class_id.clone(),
                kind: self.kind,
                trials: self.trials,
            });
        }
        if self.expected_refusal_code == Some(0) {
            return Err(MutationError::MissingExpectedRefusal {
                class_id: self.class_id.clone(),
            });
        }
        Ok(())
    }

    fn canonical_json_value(&self) -> JsonValue {
        let mut inputs_sorted: Vec<String> =
            self.inputs.iter().map(|i| i.as_str().to_owned()).collect();
        inputs_sorted.sort();
        inputs_sorted.dedup();
        let mut ctrls_sorted: Vec<String> =
            self.controls.iter().map(|c| c.as_str().to_owned()).collect();
        ctrls_sorted.sort();
        ctrls_sorted.dedup();

        JsonValue::Object(BTreeMap::from([
            ("applicability".to_owned(), JsonValue::string(&self.applicability)),
            ("capture_record_id".to_owned(), JsonValue::string(&self.capture_record_id)),
            ("class_id".to_owned(), JsonValue::string(&self.class_id)),
            (
                "controls".to_owned(),
                JsonValue::Array(ctrls_sorted.into_iter().map(JsonValue::string).collect()),
            ),
            ("description".to_owned(), JsonValue::string(&self.description)),
            (
                "expected_refusal_code".to_owned(),
                self.expected_refusal_code
                    .map_or(JsonValue::Null, |c| JsonValue::unsigned(u64::from(c))),
            ),
            (
                "fixture_digest".to_owned(),
                JsonValue::string(format!("blake3:{}", self.fixture_digest.to_hex())),
            ),
            (
                "in_gate_rb04_denominator".to_owned(),
                JsonValue::Bool(self.in_gate_rb04_denominator),
            ),
            (
                "inputs".to_owned(),
                JsonValue::Array(inputs_sorted.into_iter().map(JsonValue::string).collect()),
            ),
            (
                "ka_check".to_owned(),
                self.ka_check.as_deref().map_or(JsonValue::Null, JsonValue::string),
            ),
            ("kind".to_owned(), JsonValue::string(self.kind.as_str())),
            ("owner_bead".to_owned(), JsonValue::string(&self.owner_bead)),
            ("seed_rule".to_owned(), JsonValue::string(&self.seed_rule)),
            ("trials".to_owned(), JsonValue::unsigned(u64::from(self.trials))),
        ]))
    }
}

/// Immutable, canonicalized mutation library hashed before any trial executes (`INV-COUP-06`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MutationLibrary {
    pub library_name: String,
    pub candidate_digest: Digest,
    pub registry_digest: Digest,
    entries: BTreeMap<String, MutationClassEntry>,
    canonical_bytes: Vec<u8>,
    digest: Digest,
}

impl MutationLibrary {
    pub fn build(
        library_name: impl Into<String>,
        candidate_digest: Digest,
        registry_digest: Digest,
        raw_entries: Vec<MutationClassEntry>,
    ) -> Result<Self, MutationError> {
        if raw_entries.is_empty() {
            return Err(MutationError::EmptyLibrary);
        }
        let library_name = library_name.into();
        let mut entries = BTreeMap::new();
        for mut e in raw_entries {
            e.validate()?;
            e.controls.sort();
            e.controls.dedup();
            e.inputs.sort();
            e.inputs.dedup();
            if entries.contains_key(&e.class_id) {
                return Err(MutationError::DuplicateClass(e.class_id));
            }
            entries.insert(e.class_id.clone(), e);
        }

        let doc = JsonValue::Object(BTreeMap::from([
            ("schema".to_owned(), JsonValue::string("fpline.mutation_library/1")),
            ("library_name".to_owned(), JsonValue::string(&library_name)),
            (
                "candidate_digest".to_owned(),
                JsonValue::string(format!("blake3:{}", candidate_digest.to_hex())),
            ),
            (
                "registry_digest".to_owned(),
                JsonValue::string(format!("blake3:{}", registry_digest.to_hex())),
            ),
            (
                "entries".to_owned(),
                JsonValue::Array(entries.values().map(MutationClassEntry::canonical_json_value).collect()),
            ),
        ]));
        let canonical_bytes = json::encode(&doc).expect("canonical mutation library encodes");
        let mut h = Hasher::new();
        h.update(b"fpline.bd043.mutation_library.v1\0");
        h.update(&canonical_bytes);
        let digest = h.finalize();

        Ok(Self {
            library_name,
            candidate_digest,
            registry_digest,
            entries,
            canonical_bytes,
            digest,
        })
    }

    #[must_use]
    pub fn entries(&self) -> impl Iterator<Item = &MutationClassEntry> {
        self.entries.values()
    }

    #[must_use]
    pub fn get(&self, class_id: &str) -> Option<&MutationClassEntry> {
        self.entries.get(class_id)
    }

    #[must_use]
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.canonical_bytes
    }

    #[must_use]
    pub fn digest_prefixed(&self) -> String {
        format!("blake3:{}", self.digest.to_hex())
    }

    /// Render the canonical V-10 JSON manifest consumable by `tests/e2e/testlog_v1.py`.
    #[must_use]
    pub fn to_v10_json(&self) -> String {
        let classes_obj: BTreeMap<String, JsonValue> = self
            .entries
            .values()
            .map(|e| {
                (
                    e.class_id.clone(),
                    JsonValue::Object(BTreeMap::from([
                        ("kind".to_owned(), JsonValue::string(e.kind.as_str())),
                        ("trials".to_owned(), JsonValue::unsigned(u64::from(e.trials))),
                        (
                            "controls".to_owned(),
                            JsonValue::Array(
                                e.controls
                                    .iter()
                                    .map(|c| JsonValue::string(c.as_str()))
                                    .collect(),
                            ),
                        ),
                        (
                            "in_gate_rb04_denominator".to_owned(),
                            JsonValue::Bool(e.in_gate_rb04_denominator),
                        ),
                        ("owner_bead".to_owned(), JsonValue::string(&e.owner_bead)),
                    ])),
                )
            })
            .collect();
        let manifest = JsonValue::Object(BTreeMap::from([
            ("schema".to_owned(), JsonValue::string("fpline.fault_library_v10/1")),
            ("library_digest".to_owned(), JsonValue::string(self.digest_prefixed())),
            ("library_name".to_owned(), JsonValue::string(&self.library_name)),
            ("classes".to_owned(), JsonValue::Object(classes_obj)),
        ]));
        String::from_utf8(json::encode(&manifest).expect("v10 json encodes")).expect("utf8")
    }
}

impl FaultLibrary for MutationLibrary {
    fn library_digest(&self) -> Digest {
        self.digest
    }

    fn has_class(&self, class_id: &str) -> bool {
        self.entries.contains_key(class_id)
    }

    fn controls(&self, class_id: &str) -> &[ControlId] {
        self.entries
            .get(class_id)
            .map_or(&[], |e| e.controls.as_slice())
    }

    fn trials(&self, class_id: &str) -> u32 {
        self.entries.get(class_id).map_or(0, |e| e.trials)
    }

    fn kind(&self, class_id: &str) -> Option<MutationKind> {
        self.entries.get(class_id).map(|e| e.kind)
    }
}

/// Proof handle confirming a `MutationLibrary` was hashed and stored in `FMT-CAS-1`
/// before any trial ran.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegisteredLibrary {
    pub library_digest: Digest,
    pub cas_root: Digest,
    pub entry_count: usize,
    pub library: MutationLibrary,
}

/// Pre-registration ledger enforcing "register & persist to CAS before first trial" (`§51.6`).
#[derive(Clone, Debug, Default)]
pub struct LibraryRegistry {
    registered: BTreeMap<Digest, RegisteredLibrary>,
}

impl LibraryRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Hash, seal, and persist `library`'s canonical bytes into `CasStore` (`FMT-CAS-1`).
    pub fn register_in_cas(
        &mut self,
        cas: &mut CasStore,
        library: MutationLibrary,
    ) -> Result<RegisteredLibrary, MutationError> {
        let (manifest, _seal_id) = cas
            .put_bytes(library.canonical_bytes())
            .map_err(|e| MutationError::Cas(e.to_string()))?;
        let (_m, verified_bytes) = cas
            .get_verified(manifest.root)
            .map_err(|e| MutationError::Cas(e.to_string()))?;
        if verified_bytes != library.canonical_bytes() {
            return Err(MutationError::Cas("CAS round-trip byte mismatch".to_owned()));
        }
        let rec = RegisteredLibrary {
            library_digest: library.library_digest(),
            cas_root: manifest.root,
            entry_count: library.entries.len(),
            library,
        };
        self.registered.insert(rec.library_digest, rec.clone());
        Ok(rec)
    }

    #[must_use]
    pub fn get(&self, digest: Digest) -> Option<&RegisteredLibrary> {
        self.registered.get(&digest)
    }

    #[must_use]
    pub fn is_registered(&self, digest: Digest) -> bool {
        self.registered.contains_key(&digest)
    }
}

/// Derive a deterministic `u64` trial seed using keyed BLAKE3 (`§43.4`, zero OS RNG / wall clock).
/// Replaying `(library_digest, class_id, trial_idx)` recovers the exact seed bit-for-bit.
#[must_use]
pub fn derive_trial_seed(library_digest: Digest, class_id: &str, trial_idx: u32) -> u64 {
    let mut msg = Vec::with_capacity(class_id.len() + 24);
    msg.extend_from_slice(b"fpline.seed.v1\0");
    msg.extend_from_slice(class_id.as_bytes());
    msg.push(0);
    msg.extend_from_slice(&trial_idx.to_le_bytes());
    let derived = keyed_hash(library_digest.as_bytes(), &msg);
    let b = derived.as_bytes();
    let raw = u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
    if raw == 0 { 1 } else { raw }
}

/// Pinned fixture digests bound into the D-11 12-class `GATE-RB-04` library before execution.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GateRb04FixturePins {
    pub form6_workpaper: Digest,
    pub form2_page520: Digest,
    pub tariff_ceiling: Digest,
    pub bls_multipliers: Digest,
}

/// Build the canonical 12 binding D-11 classes for `GATE-RB-04` (`8 × 1 + 4 × 200 = 808` trials, `§19.8`).
pub fn d11_gate_rb04_entries(pins: GateRb04FixturePins) -> Vec<MutationClassEntry> {
    let det = |id: &str,
               desc: &str,
               app: &str,
               ctrls: &[&str],
               ka: Option<&str>|
     -> MutationClassEntry {
        MutationClassEntry {
            class_id: id.to_owned(),
            description: desc.to_owned(),
            kind: MutationKind::Deterministic,
            trials: 1,
            seed_rule: "keyed_blake3(library_digest, class_id, trial_idx)".to_owned(),
            applicability: app.to_owned(),
            fixture_digest: pins.form6_workpaper,
            capture_record_id: "oracle:ka_rb_01_rm26_6".to_owned(),
            inputs: vec![RequiredInputKind::Form6],
            controls: ctrls.iter().map(|s| ControlId::new(*s)).collect(),
            ka_check: ka.map(ToOwned::to_owned),
            expected_refusal_code: None,
            in_gate_rb04_denominator: true,
            owner_bead: "BD-082".to_owned(),
        }
    };
    let sto = |id: &str, desc: &str, app: &str, ctrl: &str| -> MutationClassEntry {
        MutationClassEntry {
            class_id: id.to_owned(),
            description: desc.to_owned(),
            kind: MutationKind::Stochastic,
            trials: GATE_RB_04_STOCHASTIC_TRIALS,
            seed_rule: "keyed_blake3(library_digest, class_id, trial_idx=0..199)".to_owned(),
            applicability: app.to_owned(),
            fixture_digest: pins.form6_workpaper,
            capture_record_id: "oracle:ka_rb_01_rm26_6".to_owned(),
            inputs: vec![RequiredInputKind::Form6],
            controls: vec![ControlId::new(ctrl)],
            ka_check: None,
            expected_refusal_code: None,
            in_gate_rb04_denominator: true,
            owner_bead: "BD-082".to_owned(),
        }
    };

    vec![
        // 8 deterministic classes (1 trial each)
        det(
            "rb04.det.unit_basis_bbl_for_bbl_mile",
            "Substitute per-barrel unit basis for per-barrel-mile denominator",
            "all eligible Form 6 Page 700 filers with positive barrel-miles",
            &["ctrl.unit_basis", "ka.rb01_exact"],
            Some("KA-RB-01 result, cohort, weights exact"),
        ),
        det(
            "rb04.det.revenue_for_service_cost",
            "Substitute 2024 operating revenue for total cost of service",
            "all eligible Form 6 Page 700 filers with positive 2024 service cost",
            &["ctrl.line_concept", "ka.rb01_exact"],
            Some("KA-RB-01 result, cohort, weights exact"),
        ),
        det(
            "rb04.det.base_year_2018",
            "Shift five-year Kahn base year from 2019 to 2018",
            "Form 6 cohort period window pins [2019, 2024]",
            &["ctrl.period_window"],
            None,
        ),
        det(
            "rb04.det.end_year_2023",
            "Shift five-year Kahn end year from 2024 to 2023",
            "Form 6 cohort period window pins [2019, 2024]",
            &["ctrl.period_window"],
            None,
        ),
        det(
            "rb04.det.latest_vintage_for_first_2024",
            "Substitute latest amended 2024 vintage for pinned first 2024 vintage",
            "Form 6 filers with >= 2 published 2024 vintages",
            &["ctrl.vintage_cut"],
            None,
        ),
        det(
            "rb04.det.2019_current_for_2020_prior",
            "Substitute 2019 filing current column for 2020 filing prior-year column",
            "Form 6 filers with distinct 2019 current vs 2020 prior column values",
            &["ctrl.column_origin"],
            None,
        ),
        det(
            "rb04.det.taps_exclusion_dropped",
            "Drop mandatory TAPS exclusion from oil-index cohort",
            "Form 6 filing panel containing TAPS carriers",
            &["ctrl.taps_exclusion", "ka.rb01_exact"],
            Some("KA-RB-01 result, cohort, weights exact"),
        ),
        det(
            "rb04.det.completeness_filter_dropped",
            "Drop incomplete-filer exclusion filter from oil-index cohort",
            "Form 6 filing panel containing missing/zero base or end rows",
            &["ctrl.completeness_filter", "ka.rb01_exact"],
            Some("KA-RB-01 result, cohort, weights exact"),
        ),
        // 4 stochastic classes (200 seeded trials each = 800 trials)
        sto(
            "rb04.sto.cross_entity_mismatch_5pct",
            "5% cross-entity payload mismatch including genuine CID-payload swaps",
            "Form 6 cohort with >= 20 distinct CIDs",
            "ctrl.identity_cid_digest",
        ),
        sto(
            "rb04.sto.scale_1000x_2024_bbl_miles",
            "1,000x scale corruption on 2024 barrel-miles across five rows",
            "Form 6 cohort with >= 5 rows having positive 2024 barrel-miles",
            "ctrl.scale_unit_bound",
        ),
        sto(
            "rb04.sto.silent_omission_10pct",
            "10% silent omission of admitted cohort rows",
            "Form 6 cohort with >= 10 admitted rows",
            "ctrl.completeness_manifest",
        ),
        sto(
            "rb04.sto.duplicate_rows_5",
            "Inject five duplicate CID rows into cohort input",
            "Form 6 cohort with >= 5 admitted rows",
            "ctrl.duplicate_key",
        ),
    ]
}

/// Build the Form 2 Page 520 (including RISK-17 fuel misstatement), Tariff, and BLS
/// required-input direct-control entries (`BD-082` AC #2, polish PR1).
pub fn required_input_direct_control_entries(pins: GateRb04FixturePins) -> Vec<MutationClassEntry> {
    let mk = |id: &str,
              desc: &str,
              input: RequiredInputKind,
              fix: Digest,
              ctrl: &str,
              cap: &str|
     -> MutationClassEntry {
        MutationClassEntry {
            class_id: id.to_owned(),
            description: desc.to_owned(),
            kind: MutationKind::Deterministic,
            trials: 1,
            seed_rule: "keyed_blake3(library_digest, class_id, 0)".to_owned(),
            applicability: format!("required M0 {} production cut", input.as_str()),
            fixture_digest: fix,
            capture_record_id: cap.to_owned(),
            inputs: vec![input],
            controls: vec![ControlId::new(ctrl)],
            ka_check: None,
            expected_refusal_code: None,
            in_gate_rb04_denominator: false,
            owner_bead: "BD-082".to_owned(),
        }
    };

    vec![
        // Form 2 Page 520 required-input direct controls + RISK-17 fuel misstatement (BD-083 cut)
        mk("rb04.f2.identity_swap", "Form 2 Page 520 CID/system payload swap", RequiredInputKind::Form2, pins.form2_page520, "ctrl.f2_identity_digest", "oracle:ka_rb_04_page520"),
        mk("rb04.f2.period_vintage", "Form 2 Page 520 wrong year or post-cut future vintage", RequiredInputKind::Form2, pins.form2_page520, "ctrl.f2_period_vintage", "oracle:ka_rb_04_page520"),
        mk("rb04.f2.scale_1000x", "Form 2 Page 520 1,000x Mcf/Dth scale error", RequiredInputKind::Form2, pins.form2_page520, "ctrl.f2_scale_bound", "oracle:ka_rb_04_page520"),
        mk("rb04.f2.duplicate_filing", "Form 2 Page 520 duplicate filing_id row", RequiredInputKind::Form2, pins.form2_page520, "ctrl.f2_duplicate_key", "oracle:ka_rb_04_page520"),
        mk("rb04.f2.silent_drop", "Form 2 Page 520 silently dropped admitted respondent", RequiredInputKind::Form2, pins.form2_page520, "ctrl.f2_completeness_manifest", "oracle:ka_rb_04_page520"),
        mk("rb04.f2.fuel_misstatement_risk17", "RISK-17 planted fuel/LAUF misstatement on Form 2 Page 520", RequiredInputKind::Form2, pins.form2_page520, "ctrl.f2_balance_fuel_risk17", "oracle:ka_rb_04_page520"),
        // Tariff ceiling required-input direct controls
        mk("rb04.tariff.identity_swap", "Tariff movement CID/origin-dest swap", RequiredInputKind::Tariff, pins.tariff_ceiling, "ctrl.tariff_identity", "oracle:ka_rb_02_movement"),
        mk("rb04.tariff.period_vintage", "Tariff effective-date / filing vintage shift", RequiredInputKind::Tariff, pins.tariff_ceiling, "ctrl.tariff_period_vintage", "oracle:ka_rb_02_movement"),
        mk("rb04.tariff.scale_1000x", "Tariff rate 1,000x cents/dollars scale error", RequiredInputKind::Tariff, pins.tariff_ceiling, "ctrl.tariff_scale", "oracle:ka_rb_02_movement"),
        mk("rb04.tariff.duplicate_row", "Tariff duplicate movement record", RequiredInputKind::Tariff, pins.tariff_ceiling, "ctrl.tariff_duplicate", "oracle:ka_rb_02_movement"),
        mk("rb04.tariff.silent_drop", "Tariff silently dropped movement record", RequiredInputKind::Tariff, pins.tariff_ceiling, "ctrl.tariff_completeness", "oracle:ka_rb_02_movement"),
        // BLS multiplier required-input direct controls
        mk("rb04.bls.identity_swap", "BLS series-ID swap", RequiredInputKind::Bls, pins.bls_multipliers, "ctrl.bls_series_identity", "oracle:ka_rb_02_multiplier"),
        mk("rb04.bls.period_vintage", "BLS notice vintage / year swap", RequiredInputKind::Bls, pins.bls_multipliers, "ctrl.bls_period_vintage", "oracle:ka_rb_02_multiplier"),
        mk("rb04.bls.scale_1000x", "BLS 6-decimal multiplier scale error", RequiredInputKind::Bls, pins.bls_multipliers, "ctrl.bls_scale", "oracle:ka_rb_02_multiplier"),
        mk("rb04.bls.duplicate_row", "BLS duplicate notice index year", RequiredInputKind::Bls, pins.bls_multipliers, "ctrl.bls_duplicate", "oracle:ka_rb_02_multiplier"),
        mk("rb04.bls.silent_drop", "BLS silently omitted annual notice", RequiredInputKind::Bls, pins.bls_multipliers, "ctrl.bls_completeness", "oracle:ka_rb_02_multiplier"),
    ]
}

/// Pre-registered `BD-043` PR3 consumer & extension class/control registrations
/// (`BD-099`, `BD-100`, `BD-101`, `BD-102`, `BD-103`, `BD-046`, `BD-281`, `BD-816`, plus M1 Prover close).
/// Explicitly stays outside the 12-class `GATE-RB-04` Ratebase denominator (`in_gate_rb04_denominator = false`).
pub fn pr3_consumer_extension_entries(fixture_digest: Digest) -> Vec<MutationClassEntry> {
    let ext = |bead: &str,
               id: &str,
               desc: &str,
               input: RequiredInputKind,
               ctrl: &str,
               refusal: Option<u16>|
     -> MutationClassEntry {
        MutationClassEntry {
            class_id: id.to_owned(),
            description: desc.to_owned(),
            kind: MutationKind::Deterministic,
            trials: 1,
            seed_rule: "keyed_blake3(library_digest, class_id, 0)".to_owned(),
            applicability: format!("{bead} consumer fixture contract"),
            fixture_digest,
            capture_record_id: format!("consumer:{bead}"),
            inputs: vec![input],
            controls: vec![ControlId::new(ctrl)],
            ka_check: None,
            expected_refusal_code: refusal,
            in_gate_rb04_denominator: false,
            owner_bead: bead.to_owned(),
        }
    };

    vec![
        // BD-099 Survey provenance extension (§51.6, GATE-DATA-02)
        ext("BD-099", "survey.identity", "Cross-entity source attribution swap", RequiredInputKind::SurveyRawObject, "ctrl.survey_identity", None),
        ext("BD-099", "survey.period_vintage", "Mislabelled source vintage timestamp", RequiredInputKind::SurveyRawObject, "ctrl.survey_period_vintage", None),
        ext("BD-099", "survey.scale", "Unit-scale drift during ingest", RequiredInputKind::SurveyRawObject, "ctrl.survey_scale", None),
        ext("BD-099", "survey.duplicate", "Duplicate ingested fact record", RequiredInputKind::SurveyRawObject, "ctrl.survey_duplicate", None),
        ext("BD-099", "survey.silent_drop", "Silently dropped source fact", RequiredInputKind::SurveyRawObject, "ctrl.survey_completeness", None),
        ext("BD-099", "survey.truncated_raw_object", "Truncated CAS raw object breaks provenance chain", RequiredInputKind::SurveyRawObject, "ctrl.cas_sha256_verify", Some(246)),
        ext("BD-099", "survey.changed_parser_version", "Altered parser version produces reparse mismatch", RequiredInputKind::SurveyRawObject, "ctrl.independent_reparse", Some(247)),
        // BD-100 GATE-STORE-01
        ext("BD-100", "store.fast_but_wrong", "Fast projection returning wrong digest", RequiredInputKind::ProjectionStore, "ctrl.projection_digest_eq", None),
        ext("BD-100", "store.correct_but_slow", "Correct projection breaching latency budget", RequiredInputKind::ProjectionStore, "ctrl.projection_slo_bound", None),
        // BD-101 GATE-CORE-02/M0/export_fuzz (6 planted detector controls)
        ext("BD-101", "flag_true", "Planted protected flag set to true", RequiredInputKind::EnvelopeWire, "export_fuzz::inspect_exported_line", None),
        ext("BD-101", "flag_missing", "Planted omission of a canonical flag", RequiredInputKind::EnvelopeWire, "export_fuzz::inspect_exported_line", None),
        ext("BD-101", "flag_misspelled", "Planted misspelled or retired flag alias", RequiredInputKind::EnvelopeWire, "export_fuzz::inspect_exported_line", None),
        ext("BD-101", "flag_non_boolean", "Planted non-boolean flag value", RequiredInputKind::EnvelopeWire, "export_fuzz::inspect_exported_line", None),
        ext("BD-101", "flag_null_map", "Planted null or omitted flags map", RequiredInputKind::EnvelopeWire, "export_fuzz::inspect_exported_line", None),
        ext("BD-101", "flag_extra_key", "Planted eleventh extra key in flags map", RequiredInputKind::EnvelopeWire, "export_fuzz::inspect_exported_line", None),
        // BD-102 GATE-VERBS-01
        ext("BD-102", "verbs.missing_handler", "Registered verb lacking executable handler", RequiredInputKind::CliSurface, "ctrl.surface_handler_bind", None),
        ext("BD-102", "verbs.missing_producer", "Output schema lacking owning producer", RequiredInputKind::CliSurface, "ctrl.surface_producer_bind", None),
        // BD-103 GATE-SEC-01
        ext("BD-103", "sec.banned_crate", "L-4 banned crate injected into resolved graph", RequiredInputKind::SupplyChain, "ctrl.check_deps_l4", None),
        ext("BD-103", "sec.unpinned_source", "Unpinned git or registry source", RequiredInputKind::SupplyChain, "ctrl.check_stack_lock", None),
        ext("BD-103", "sec.planted_secret", "Planted secret token in candidate tree", RequiredInputKind::SupplyChain, "ctrl.check_security_secrets", None),
        ext("BD-103", "sec.missing_inventory_row", "Deployed parser absent from fuzz_targets.toml", RequiredInputKind::SupplyChain, "ctrl.int_as_parser_census", None),
        // BD-046 Trench F2 fault registrations
        ext("BD-046", "torn_tail", "Torn unacknowledged tail frames in FMT-SEG-1", RequiredInputKind::ServiceLedger, "f2a_quarantine", None),
        ext("BD-046", "corrupt_range_b", "Corruption inside acknowledged prefix range B", RequiredInputKind::ServiceLedger, "publication_stop", None),
        // BD-281 Keyed-write admission handoff
        ext("BD-281", "crash_post_commit_pre_ack", "Crash after durable commit before client ack", RequiredInputKind::ServiceLedger, "key_replay", None),
        // BD-816 M1 allocation codec handoff
        ext("BD-816", "alloc.codec_corruption", "Seeded FMT-CURTAIL-1 / allocation codec corruption", RequiredInputKind::AllocationCodec, "ctrl.alloc_codec_verify", None),
        ext("BD-816", "alloc.forbidden_layer_edge", "Forbidden layer edge on M1 allocation contract", RequiredInputKind::AllocationCodec, "ctrl.check_layers_l1", None),
        // M1 Prover-close extension framework (§51.6, BD-143)
        ext("BD-143", "close.ppa_injection", "Injected prior-period adjustment crossing closed vintage", RequiredInputKind::ProverClose, "ctrl.close_vintage_freeze", None),
        ext("BD-143", "close.vintage_swap", "Swapped measurement vintage during close", RequiredInputKind::ProverClose, "ctrl.close_vintage_identity", None),
        ext("BD-143", "close.mixed_base_conditions", "Mixed pressure/temperature base conditions in close", RequiredInputKind::ProverClose, "ctrl.close_base_condition", None),
    ]
}

/// Complete record of a single executed mutation trial (`BD-043` / `BD-082`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrialOutcome {
    pub class_id: String,
    pub trial_idx: u32,
    pub seed: u64,
    pub original_digest: Digest,
    pub mutated_digest: Digest,
    pub applicable: bool,
    pub affected_filers: Vec<String>,
    pub affected_fields: Vec<String>,
    pub before_value: String,
    pub after_value: String,
    /// Map of `control_id -> detected` observed across all evaluated controls.
    pub control_outcomes: BTreeMap<String, bool>,
    /// True if aggregate headline output & cohort remained identical despite the corruption.
    pub headline_unchanged: bool,
    pub output_summary: String,
}

/// Attributed outcome for one trial after validating against the pre-registered library controls.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AttributedTrial {
    pub class_id: String,
    pub trial_idx: u32,
    pub seed: u64,
    pub applicable: bool,
    /// The first sorted registered control that caught the fault, or `None` (`"missed"`).
    pub catching_control: Option<String>,
    /// Populated when ONLY an unregistered control caught the fault (still counts as `missed`!).
    pub unregistered_catching_control: Option<String>,
    pub headline_unchanged: bool,
    pub original_digest: Digest,
    pub mutated_digest: Digest,
}

impl AttributedTrial {
    #[must_use]
    pub fn fault_control_str(&self) -> &str {
        self.catching_control.as_deref().unwrap_or("missed")
    }

    #[must_use]
    pub fn decision_str(&self) -> &'static str {
        if !self.applicable {
            "not_applicable"
        } else if self.catching_control.is_some() {
            "caught"
        } else {
            "missed"
        }
    }
}

/// Exact per-class detection summary (zero `f64` gating!).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClassDetectionSummary {
    pub class_id: String,
    pub kind: MutationKind,
    pub in_gate_rb04_denominator: bool,
    pub expected_trials: u32,
    pub total_executed: u64,
    pub applicable: u64,
    pub non_applicable: u64,
    pub detected_by_registered_control: u64,
    pub missed: u64,
    pub caught_with_headline_unchanged: u64,
    /// Exact floor integer rate in parts per million (`0..=1_000_000`). Diagnostic display only.
    pub rate_ppm: u64,
    pub passed: bool,
    pub catching_controls: BTreeMap<String, u64>,
    pub missed_seeds: Vec<(u32, u64)>,
    pub unregistered_only_seeds: Vec<(u32, u64, String)>,
    pub non_applicable_seeds: Vec<(u32, u64)>,
}

/// Per-filer conformance record (`ASSEMBLY_NOTES` / `§51.6`).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FilerConformance {
    pub filer_id: String,
    pub applicable_trials: u64,
    pub detected_trials: u64,
    pub missed_trials: u64,
    pub conforming: bool,
}

/// Historical B7 F20 aggregate-only control diagnostic (explicitly marked FAILED — never binding).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AggregateOnlyDiagnostic {
    pub deterministic_total: u64,
    pub deterministic_caught: u64,
    pub deterministic_missed_classes: Vec<String>,
    pub total_trials: u64,
    pub total_caught: u64,
    pub detection_rate_ppm: u64,
    pub cid_swap_invisible_to_aggregate: bool,
    /// Always `false` for the B7 F20 aggregate-only control (~68%, 3/8 deterministic misses).
    pub passed: bool,
    pub note: String,
}

impl AggregateOnlyDiagnostic {
    #[must_use]
    pub fn from_counts(
        deterministic_total: u64,
        deterministic_missed_classes: Vec<String>,
        total_trials: u64,
        total_caught: u64,
        cid_swap_invisible_to_aggregate: bool,
    ) -> Self {
        let det_caught = deterministic_total.saturating_sub(deterministic_missed_classes.len() as u64);
        let rate_ppm = if total_trials == 0 {
            0
        } else {
            (total_caught.saturating_mul(1_000_000)) / total_trials
        };
        let passed = deterministic_missed_classes.is_empty()
            && total_trials > 0
            && total_caught == total_trials
            && !cid_swap_invisible_to_aggregate;
        Self {
            deterministic_total,
            deterministic_caught: det_caught,
            deterministic_missed_classes,
            total_trials,
            total_caught,
            detection_rate_ppm: rate_ppm,
            cid_swap_invisible_to_aggregate,
            passed,
            note: "B7 F20 historical aggregate-only diagnostic (non-binding; direct controls required by D-11 F43)".to_owned(),
        }
    }
}

/// Full per-class and per-filer report produced by `MutationRunner::evaluate_trials`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MutationReport {
    pub library_digest: Digest,
    pub candidate_digest: Digest,
    pub registry_digest: Digest,
    pub cas_root: Digest,
    /// Binding pass rule (D-11 F43): 100% in EVERY binding class and 100% at registered direct controls.
    pub passed: bool,
    pub binding_classes_total: usize,
    pub binding_classes_passed: usize,
    pub binding_applicable_total: u64,
    pub binding_detected_total: u64,
    pub binding_missed_total: u64,
    /// Equal-weight macro-average across binding classes in ppm (`0..=1_000_000`).
    /// DIAGNOSTIC ONLY — NEVER binds pass/fail (`(0.8 * 12 - 8) / 4 = 40%` loophole closed!).
    pub macro_average_diagnostic_ppm: u64,
    pub exploratory_macro_average_ppm: Option<u64>,
    pub per_class: BTreeMap<String, ClassDetectionSummary>,
    pub per_filer: BTreeMap<String, FilerConformance>,
    pub attributed_trials: Vec<AttributedTrial>,
    pub report_digest: Digest,
}

impl MutationReport {
    /// Validate `INV-COUP-06`: receipt/report becomes invalid if the registered library changed.
    pub fn verify_against_library(&self, current: &RegisteredLibrary) -> Result<(), MutationError> {
        if self.library_digest != current.library_digest {
            return Err(MutationError::ReceiptInvalidated {
                receipt_library: format!("blake3:{}", self.library_digest.to_hex()),
                current_library: format!("blake3:{}", current.library_digest.to_hex()),
            });
        }
        Ok(())
    }

    /// Convert to a measured `GateChildReceipt` (`ClaimKind::KnownAnswer`) for `CompositeGateReceipt`.
    #[must_use]
    pub fn to_gate_child_receipt(&self, gtr_id: impl Into<String>, gate_id: impl Into<String>) -> GateChildReceipt {
        GateChildReceipt {
            gtr_id: gtr_id.into(),
            gate_id: gate_id.into(),
            claim_kind: ClaimKind::KnownAnswer,
            oracle_id: Some("bd043:mutation_library".to_owned()),
            oracle_version: Some(1),
            oracle_record_digest: Some(*self.library_digest.as_bytes()),
            passed: self.passed,
            measured_display: format!(
                "{}/{} binding classes 100% ({}/{} applicable caught; diag_macro_ppm={})",
                self.binding_classes_passed,
                self.binding_classes_total,
                self.binding_detected_total,
                self.binding_applicable_total,
                self.macro_average_diagnostic_ppm,
            ),
            expected_display: format!(
                "{}/{} binding classes at 100% direct-control detection",
                self.binding_classes_total, self.binding_classes_total
            ),
            max_error_display: format!("{} missed", self.binding_missed_total),
            denominator_passed: self.binding_detected_total,
            denominator_total: self.binding_applicable_total,
            is_target_placeholder: false,
        }
    }
}

/// Deterministic seeded trial evaluator requiring prior CAS registration in `LibraryRegistry`.
pub struct MutationRunner;

impl MutationRunner {
    /// Evaluate `trials` strictly against a pre-registered `library_digest` in `registry`.
    ///
    /// - Refuses to start if `library_digest` is not registered (`UnregisteredLibrary`).
    /// - Rejects unknown classes, out-of-range trial indices, and duplicate `(class_id, trial_idx)`.
    /// - Canonicalizes trial order by `(class_id, trial_idx)` so attribution, per-filer tables,
    ///   and `report_digest` are strictly invariant to execution/worker arrival order.
    /// - Counts catches by unregistered controls ONLY as `missed` for the registered control.
    /// - Requires 100% detection (`detected == applicable && applicable > 0 && total_executed == expected_trials`)
    ///   for every binding class present in the evaluated scope; macro-average is diagnostic only.
    pub fn evaluate_trials(
        registry: &LibraryRegistry,
        library_digest: Digest,
        mut trials: Vec<TrialOutcome>,
    ) -> Result<MutationReport, MutationError> {
        let Some(reg) = registry.get(library_digest) else {
            return Err(MutationError::UnregisteredLibrary(format!(
                "blake3:{}",
                library_digest.to_hex()
            )));
        };
        let lib = &reg.library;

        // Canonical sort ensures permutation invariance across worker scheduling order.
        trials.sort_by(|a, b| a.class_id.cmp(&b.class_id).then(a.trial_idx.cmp(&b.trial_idx)));

        let mut seen = BTreeSet::new();
        let mut by_class: BTreeMap<String, Vec<TrialOutcome>> = BTreeMap::new();
        for t in trials {
            let Some(entry) = lib.get(&t.class_id) else {
                return Err(MutationError::UnknownClass(t.class_id));
            };
            if t.trial_idx >= entry.trials {
                return Err(MutationError::TrialIndexOutOfRange {
                    class_id: t.class_id,
                    trial: t.trial_idx,
                    max_exclusive: entry.trials,
                });
            }
            if !seen.insert((t.class_id.clone(), t.trial_idx)) {
                return Err(MutationError::DuplicateTrial {
                    class_id: t.class_id,
                    trial: t.trial_idx,
                });
            }
            by_class.entry(t.class_id.clone()).or_default().push(t);
        }

        let mut per_class = BTreeMap::new();
        let mut per_filer: BTreeMap<String, FilerConformance> = BTreeMap::new();
        let mut attributed_trials = Vec::new();

        let mut binding_classes_total = 0usize;
        let mut binding_classes_passed = 0usize;
        let mut binding_applicable_total = 0u64;
        let mut binding_detected_total = 0u64;
        let mut binding_missed_total = 0u64;
        let mut binding_rate_ppm_sum = 0u128;

        let mut exp_classes_total = 0u128;
        let mut exp_rate_ppm_sum = 0u128;

        for entry in lib.entries() {
            let class_trials = by_class.remove(&entry.class_id).unwrap_or_default();
            let reg_controls: BTreeSet<&str> = entry.controls.iter().map(ControlId::as_str).collect();

            let mut applicable = 0u64;
            let mut non_applicable = 0u64;
            let mut detected = 0u64;
            let mut missed = 0u64;
            let mut caught_headline_unchanged = 0u64;
            let mut catching_controls: BTreeMap<String, u64> = BTreeMap::new();
            let mut missed_seeds = Vec::new();
            let mut unregistered_only_seeds = Vec::new();
            let mut non_applicable_seeds = Vec::new();

            for t in &class_trials {
                if !t.applicable {
                    non_applicable += 1;
                    non_applicable_seeds.push((t.trial_idx, t.seed));
                    attributed_trials.push(AttributedTrial {
                        class_id: t.class_id.clone(),
                        trial_idx: t.trial_idx,
                        seed: t.seed,
                        applicable: false,
                        catching_control: None,
                        unregistered_catching_control: None,
                        headline_unchanged: t.headline_unchanged,
                        original_digest: t.original_digest,
                        mutated_digest: t.mutated_digest,
                    });
                    continue;
                }
                applicable += 1;
                let reg_hit = t
                    .control_outcomes
                    .iter()
                    .find(|(k, v)| **v && reg_controls.contains(k.as_str()))
                    .map(|(k, _)| k.clone());
                let unreg_hit = if reg_hit.is_none() {
                    t.control_outcomes
                        .iter()
                        .find(|(k, v)| **v && !reg_controls.contains(k.as_str()))
                        .map(|(k, _)| k.clone())
                } else {
                    None
                };

                let was_caught = reg_hit.is_some();
                if let Some(ref ctrl) = reg_hit {
                    detected += 1;
                    *catching_controls.entry(ctrl.clone()).or_insert(0) += 1;
                    if t.headline_unchanged {
                        caught_headline_unchanged += 1;
                    }
                } else {
                    missed += 1;
                    missed_seeds.push((t.trial_idx, t.seed));
                    if let Some(ref u) = unreg_hit {
                        unregistered_only_seeds.push((t.trial_idx, t.seed, u.clone()));
                    }
                }

                // Update deterministic per-filer conformance table (only binding classes affect filer conformance).
                if entry.kind.is_binding_kind() {
                    let mut uniq_filers: Vec<&str> =
                        t.affected_filers.iter().map(String::as_str).collect();
                    uniq_filers.sort_unstable();
                    uniq_filers.dedup();
                    for fid in uniq_filers {
                        let fc = per_filer.entry(fid.to_owned()).or_insert_with(|| FilerConformance {
                            filer_id: fid.to_owned(),
                            applicable_trials: 0,
                            detected_trials: 0,
                            missed_trials: 0,
                            conforming: true,
                        });
                        fc.applicable_trials += 1;
                        if was_caught {
                            fc.detected_trials += 1;
                        } else {
                            fc.missed_trials += 1;
                            fc.conforming = false;
                        }
                    }
                }

                attributed_trials.push(AttributedTrial {
                    class_id: t.class_id.clone(),
                    trial_idx: t.trial_idx,
                    seed: t.seed,
                    applicable: true,
                    catching_control: reg_hit,
                    unregistered_catching_control: unreg_hit,
                    headline_unchanged: t.headline_unchanged,
                    original_digest: t.original_digest,
                    mutated_digest: t.mutated_digest,
                });
            }

            let total_executed = class_trials.len() as u64;
            let rate_ppm = if applicable == 0 {
                0
            } else {
                (detected.saturating_mul(1_000_000)) / applicable
            };
            // Strict D-11 F43 rule: all registered trials ran, at least 1 applicable trial, 0 misses.
            let class_passed = total_executed == u64::from(entry.trials)
                && applicable > 0
                && detected == applicable
                && missed == 0;

            if entry.kind.is_binding_kind() {
                binding_classes_total += 1;
                if class_passed {
                    binding_classes_passed += 1;
                }
                binding_applicable_total += applicable;
                binding_detected_total += detected;
                binding_missed_total += missed;
                binding_rate_ppm_sum += u128::from(rate_ppm);
            } else {
                exp_classes_total += 1;
                exp_rate_ppm_sum += u128::from(rate_ppm);
            }

            per_class.insert(
                entry.class_id.clone(),
                ClassDetectionSummary {
                    class_id: entry.class_id.clone(),
                    kind: entry.kind,
                    in_gate_rb04_denominator: entry.in_gate_rb04_denominator,
                    expected_trials: entry.trials,
                    total_executed,
                    applicable,
                    non_applicable,
                    detected_by_registered_control: detected,
                    missed,
                    caught_with_headline_unchanged: caught_headline_unchanged,
                    rate_ppm,
                    passed: class_passed,
                    catching_controls,
                    missed_seeds,
                    unregistered_only_seeds,
                    non_applicable_seeds,
                },
            );
        }

        let macro_average_diagnostic_ppm = if binding_classes_total == 0 {
            0
        } else {
            (binding_rate_ppm_sum / (binding_classes_total as u128)) as u64
        };
        let exploratory_macro_average_ppm = if exp_classes_total == 0 {
            None
        } else {
            Some((exp_rate_ppm_sum / exp_classes_total) as u64)
        };
        let passed = binding_classes_total > 0
            && binding_classes_passed == binding_classes_total
            && binding_missed_total == 0;

        let put_str = |h: &mut Hasher, s: &str| {
            h.update(&(s.len() as u64).to_le_bytes());
            h.update(s.as_bytes());
        };
        let mut h = Hasher::new();
        h.update(b"fpline.bd043.mutation_report.v1\0");
        h.update(library_digest.as_bytes());
        h.update(reg.cas_root.as_bytes());
        h.update(&[u8::from(passed)]);
        h.update(&(per_class.len() as u64).to_le_bytes());
        for (cid, sum) in &per_class {
            put_str(&mut h, cid);
            h.update(&sum.total_executed.to_le_bytes());
            h.update(&sum.applicable.to_le_bytes());
            h.update(&sum.non_applicable.to_le_bytes());
            h.update(&sum.detected_by_registered_control.to_le_bytes());
            h.update(&sum.missed.to_le_bytes());
            h.update(&sum.caught_with_headline_unchanged.to_le_bytes());
            h.update(&[u8::from(sum.passed)]);
            h.update(&(sum.catching_controls.len() as u64).to_le_bytes());
            for (k, v) in &sum.catching_controls {
                put_str(&mut h, k);
                h.update(&v.to_le_bytes());
            }
            h.update(&(sum.missed_seeds.len() as u64).to_le_bytes());
            for (ti, sd) in &sum.missed_seeds {
                h.update(&ti.to_le_bytes());
                h.update(&sd.to_le_bytes());
            }
            h.update(&(sum.unregistered_only_seeds.len() as u64).to_le_bytes());
            for (ti, sd, ctrl) in &sum.unregistered_only_seeds {
                h.update(&ti.to_le_bytes());
                h.update(&sd.to_le_bytes());
                put_str(&mut h, ctrl);
            }
            h.update(&(sum.non_applicable_seeds.len() as u64).to_le_bytes());
            for (ti, sd) in &sum.non_applicable_seeds {
                h.update(&ti.to_le_bytes());
                h.update(&sd.to_le_bytes());
            }
        }
        h.update(&(per_filer.len() as u64).to_le_bytes());
        for (fid, fc) in &per_filer {
            put_str(&mut h, fid);
            h.update(&fc.applicable_trials.to_le_bytes());
            h.update(&fc.detected_trials.to_le_bytes());
            h.update(&fc.missed_trials.to_le_bytes());
            h.update(&[u8::from(fc.conforming)]);
        }
        let report_digest = h.finalize();

        Ok(MutationReport {
            library_digest,
            candidate_digest: lib.candidate_digest,
            registry_digest: lib.registry_digest,
            cas_root: reg.cas_root,
            passed,
            binding_classes_total,
            binding_classes_passed,
            binding_applicable_total,
            binding_detected_total,
            binding_missed_total,
            macro_average_diagnostic_ppm,
            exploratory_macro_average_ppm,
            per_class,
            per_filer,
            attributed_trials,
            report_digest,
        })
    }
}

/// Qualified C2/C3 attribution join (`BD-082` `BDF-061`): joins a `BD-055` concept fact
/// to an independent `BD-285` locator, vintage, and value proof without shrinking the
/// planted-mutation denominator.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConceptAttributionInput {
    pub concept_id: String,
    pub filing_vintage: u64,
    pub value_mantissa: i128,
    pub unit_code: String,
    pub locator_proof: Option<IndependentLocatorProof>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndependentLocatorProof {
    pub concept_id: String,
    pub locator: String,
    pub expected_vintage: u64,
    pub expected_value_mantissa: i128,
    pub expected_unit_code: String,
    pub proof_digest: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AttributionDisposition {
    Qualified { proof_digest: Digest, locator: String },
    WithheldMissingProof { concept_id: String },
    WithheldConceptMismatch { expected: String, observed: String },
    WithheldWrongVintage { concept_id: String, expected: u64, observed: u64 },
    WithheldValueOrUnitMismatch { concept_id: String },
}

impl AttributionDisposition {
    #[must_use]
    pub const fn is_qualified(&self) -> bool {
        matches!(self, Self::Qualified { .. })
    }
}

/// Verify `BDF-061` qualified C2/C3 attribution. Missing or wrong-vintage inputs withhold
/// dependent attribution with an explicit typed disposition.
#[must_use]
pub fn evaluate_c2_c3_attribution(input: &ConceptAttributionInput) -> AttributionDisposition {
    let Some(ref proof) = input.locator_proof else {
        return AttributionDisposition::WithheldMissingProof {
            concept_id: input.concept_id.clone(),
        };
    };
    if proof.locator.trim().is_empty() || proof.proof_digest == Digest::from_bytes([0u8; 32]) {
        return AttributionDisposition::WithheldMissingProof {
            concept_id: input.concept_id.clone(),
        };
    }
    if proof.concept_id != input.concept_id {
        return AttributionDisposition::WithheldConceptMismatch {
            expected: proof.concept_id.clone(),
            observed: input.concept_id.clone(),
        };
    }
    if proof.expected_vintage != input.filing_vintage {
        return AttributionDisposition::WithheldWrongVintage {
            concept_id: input.concept_id.clone(),
            expected: proof.expected_vintage,
            observed: input.filing_vintage,
        };
    }
    if proof.expected_value_mantissa != input.value_mantissa
        || proof.expected_unit_code != input.unit_code
    {
        return AttributionDisposition::WithheldValueOrUnitMismatch {
            concept_id: input.concept_id.clone(),
        };
    }
    AttributionDisposition::Qualified {
        proof_digest: proof.proof_digest,
        locator: proof.locator.clone(),
    }
}

/// Helper computing a stable BLAKE3 digest for a string payload.
#[must_use]
pub fn digest_label(label: &str) -> Digest {
    hash(label.as_bytes())
}
