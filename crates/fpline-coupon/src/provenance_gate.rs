//! BD-099: `GATE-DATA-02` provenance completeness, bidirectional re-parse verification,
//! separate transcribed-oracle accounting, D-11 direct-control fault stage, and `BDF-055`
//! `spine.provenance` cut handoff (strictly separate from BD-082 `GATE-RB-04`).
//! Pure deterministic Rust (`#![forbid(unsafe_code)]`, exact integer denominators, zero `f64`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_core::Digest;
use fpline_core::hash::Hasher;

pub const GATE_DATA_02_ID: &str = "GATE-DATA-02";

fn put_str(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}
fn nonzero(d: Digest) -> bool { d.as_bytes().iter().any(|&b| b != 0) }

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProvenanceGateError {
    CrossGateEvidenceRejected(&'static str),
    CutSubstitutionMismatch(&'static str),
    Invalid(&'static str),
}
impl fmt::Display for ProvenanceGateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CrossGateEvidenceRejected(m) => write!(f, "cross-gate evidence rejected: {m}"),
            Self::CutSubstitutionMismatch(m) => write!(f, "BDF-055 cut mismatch: {m}"),
            Self::Invalid(m) => write!(f, "GATE-DATA-02 invalid input: {m}"),
        }
    }
}
impl std::error::Error for ProvenanceGateError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ProvenanceFamily { Form6, Form2, Tariff, BlsPpiFg, CerEia, Crosswalk, OracleAppendix }
impl ProvenanceFamily {
    pub const REQUIRED_DIRECT_CONTROL_FAMILIES: [Self; 4] = [Self::Form6, Self::Form2, Self::Tariff, Self::BlsPpiFg];
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum DirectFaultClass { Identity, PeriodVintage, Scale, Duplicate, SilentDrop, TruncatedObject, ChangedParser }
impl DirectFaultClass {
    pub const REQUIRED_MATRIX_CLASSES: [Self; 5] = [Self::Identity, Self::PeriodVintage, Self::Scale, Self::Duplicate, Self::SilentDrop];
    pub const PROVENANCE_ONLY_CLASSES: [Self; 2] = [Self::TruncatedObject, Self::ChangedParser];
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawObjectManifestEntry {
    pub raw_sha256: Digest,
    pub cas_blake3: Digest,
    pub byte_len: u64,
    pub harvest_receipt_digest: Digest,
    pub parser_id: String,
    pub parser_version: String,
    pub schema_quarantined: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FactOrigin {
    ParsedFromRaw,
    TranscribedOracle { capture_record_digest: Digest },
    DerivedFromCut { evidence_refs: Vec<String>, rederived_digest: Digest },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CutFactEntry {
    pub fact_id: String,
    pub family: ProvenanceFamily,
    pub subject_id: String,
    pub vintage_id: String,
    pub raw_sha256: Digest,
    pub cas_blake3: Digest,
    pub parser_id: String,
    pub parser_version: String,
    pub locator: String,
    pub locator_end_offset: u64,
    pub canonical_fact_digest: Digest,
    pub origin: FactOrigin,
    pub transitive_grants_valid: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ReparsedFactKey {
    pub fact_id: String,
    pub raw_sha256: Digest,
    pub parser_id: String,
    pub parser_version: String,
    pub locator: String,
    pub canonical_fact_digest: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectControlTrial {
    pub gate_id: String,
    pub class: DirectFaultClass,
    pub family: ProvenanceFamily,
    pub library_digest: Digest,
    pub trial_id: String,
    pub expected_direct_control: String,
    pub caught_by_control: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ProvenanceMismatch {
    pub fact_id: String,
    pub refusal_code: u16,
    pub reason: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClassCoverageRow { pub total: u64, pub caught_at_direct_control: u64, pub missed: u64 }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProvenanceGateInput {
    pub anchor_id: String,
    pub candidate_digest: Digest,
    pub filing_cut_digest: Digest,
    pub ingest_manifest_digest: Digest,
    pub parser_registry_digest: Digest,
    pub fault_library_digest: Digest,
    pub testlog_cas_digest: Digest,
    pub registered_parsers: BTreeSet<(String, String)>,
    pub raw_objects: Vec<RawObjectManifestEntry>,
    pub cut_facts: Vec<CutFactEntry>,
    pub reparsed_facts: Vec<ReparsedFactKey>,
    pub direct_control_trials: Vec<DirectControlTrial>,
}

/// BDF-055 `spine.provenance` handoff consumed by `BD-236` (`GATE-RB-01`) and `BD-240` (`GATE-RB-05`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SpineProvenanceHandoff {
    pub gate_id: &'static str,
    pub anchor_id: String,
    pub candidate_digest: Digest,
    pub filing_cut_digest: Digest,
    pub ingest_manifest_digest: Digest,
    pub ordered_subject_set_digest: Digest,
    pub parser_registry_digest: Digest,
    pub fault_library_digest: Digest,
    pub testlog_cas_digest: Digest,
    pub handoff_digest: Digest,
}

impl SpineProvenanceHandoff {
    /// Reject sibling-cut or candidate-profile substitution when `GATE-RB-01` binds the handoff.
    pub fn verify_for_cut(&self, expected_anchor_id: &str, expected_candidate: Digest, expected_filing_cut: Digest) -> Result<(), ProvenanceGateError> {
        if self.anchor_id != expected_anchor_id || self.candidate_digest != expected_candidate || self.filing_cut_digest != expected_filing_cut {
            return Err(ProvenanceGateError::CutSubstitutionMismatch("sibling-cut or candidate-profile substitution refused"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProvenanceGateReport {
    pub gate_id: &'static str,
    pub passed: bool,
    pub total_facts: u64,
    pub raw_object_count: u64,
    pub reparsed_denominator: u64,
    pub reparsed_matched: u64,
    pub derived_denominator: u64,
    pub derived_matched: u64,
    pub transcribed_denominator: u64,
    pub transcribed_verified: u64,
    pub mismatches: Vec<ProvenanceMismatch>,
    pub matrix_rows: BTreeMap<(DirectFaultClass, ProvenanceFamily), ClassCoverageRow>,
    pub provenance_only_rows: BTreeMap<DirectFaultClass, ClassCoverageRow>,
    pub handoff: SpineProvenanceHandoff,
    pub report_digest: Digest,
}

pub fn evaluate_gate_data_02(input: &ProvenanceGateInput) -> Result<ProvenanceGateReport, ProvenanceGateError> {
    if !input.anchor_id.starts_with("anc_") || !nonzero(input.candidate_digest) || !nonzero(input.filing_cut_digest)
        || !nonzero(input.ingest_manifest_digest) || !nonzero(input.parser_registry_digest)
        || !nonzero(input.fault_library_digest) || !nonzero(input.testlog_cas_digest)
    {
        return Err(ProvenanceGateError::Invalid("missing anchor or required BDF-055 binding digest"));
    }

    let mut raw_by_sha: BTreeMap<Digest, &RawObjectManifestEntry> = BTreeMap::new();
    for r in &input.raw_objects {
        if !nonzero(r.raw_sha256) || !nonzero(r.cas_blake3) || !nonzero(r.harvest_receipt_digest) {
            return Err(ProvenanceGateError::Invalid("raw manifest entry requires non-zero sha256/cas/receipt"));
        }
        if let Some(prev) = raw_by_sha.insert(r.raw_sha256, r) {
            if prev.cas_blake3 != r.cas_blake3 || prev.byte_len != r.byte_len {
                return Err(ProvenanceGateError::Invalid("conflicting raw manifest entries for identical raw_sha256"));
            }
        }
    }

    let mut cut_fact_ids: BTreeSet<&str> = BTreeSet::new();
    let mut mismatches: BTreeSet<ProvenanceMismatch> = BTreeSet::new();
    for fact in &input.cut_facts {
        if !cut_fact_ids.insert(fact.fact_id.as_str()) {
            mismatches.insert(ProvenanceMismatch { fact_id: fact.fact_id.clone(), refusal_code: 247, reason: "duplicate_cut_fact_id" });
        }
    }

    let mut expected_reparsed: BTreeSet<ReparsedFactKey> = BTreeSet::new();
    let mut subjects: BTreeSet<(&str, &str)> = BTreeSet::new();
    let (mut rep_den, mut der_den, mut der_ok, mut tr_den, mut tr_ok) = (0u64, 0u64, 0u64, 0u64, 0u64);

    for fact in &input.cut_facts {
        subjects.insert((fact.subject_id.as_str(), fact.vintage_id.as_str()));
        if !fact.transitive_grants_valid {
            mismatches.insert(ProvenanceMismatch { fact_id: fact.fact_id.clone(), refusal_code: 344, reason: "transitive_grant_exceeded" });
            continue;
        }
        match &fact.origin {
            FactOrigin::DerivedFromCut { evidence_refs, rederived_digest } => {
                der_den += 1;
                let refs_ok = !evidence_refs.is_empty() && evidence_refs.iter().all(|r| r != &fact.fact_id && cut_fact_ids.contains(r.as_str()));
                if !refs_ok {
                    mismatches.insert(ProvenanceMismatch { fact_id: fact.fact_id.clone(), refusal_code: 246, reason: "derived_missing_or_self_evidence_ref" });
                } else if *rederived_digest != fact.canonical_fact_digest {
                    mismatches.insert(ProvenanceMismatch { fact_id: fact.fact_id.clone(), refusal_code: 247, reason: "derived_rederive_mismatch" });
                } else {
                    der_ok += 1;
                }
            }
            FactOrigin::TranscribedOracle { capture_record_digest } => {
                tr_den += 1;
                let raw_ok = raw_by_sha.get(&fact.raw_sha256).is_some_and(|r| r.cas_blake3 == fact.cas_blake3 && fact.locator_end_offset <= r.byte_len);
                if !raw_ok || !nonzero(*capture_record_digest) || fact.locator.trim().is_empty() {
                    mismatches.insert(ProvenanceMismatch { fact_id: fact.fact_id.clone(), refusal_code: 246, reason: "transcribed_oracle_broken_chain" });
                } else {
                    tr_ok += 1;
                }
            }
            FactOrigin::ParsedFromRaw => {
                rep_den += 1;
                let Some(raw) = raw_by_sha.get(&fact.raw_sha256) else {
                    mismatches.insert(ProvenanceMismatch { fact_id: fact.fact_id.clone(), refusal_code: 246, reason: "missing_raw_object" });
                    continue;
                };
                if raw.cas_blake3 != fact.cas_blake3 || fact.locator.trim().is_empty() || fact.locator_end_offset > raw.byte_len {
                    mismatches.insert(ProvenanceMismatch { fact_id: fact.fact_id.clone(), refusal_code: 246, reason: "cas_or_locator_out_of_bounds" });
                    continue;
                }
                if raw.schema_quarantined || raw.parser_id != fact.parser_id || raw.parser_version != fact.parser_version
                    || !input.registered_parsers.contains(&(fact.parser_id.clone(), fact.parser_version.clone()))
                {
                    mismatches.insert(ProvenanceMismatch { fact_id: fact.fact_id.clone(), refusal_code: 242, reason: "parser_unregistered_or_quarantined" });
                    continue;
                }
                expected_reparsed.insert(ReparsedFactKey {
                    fact_id: fact.fact_id.clone(), raw_sha256: fact.raw_sha256, parser_id: fact.parser_id.clone(),
                    parser_version: fact.parser_version.clone(), locator: fact.locator.clone(), canonical_fact_digest: fact.canonical_fact_digest,
                });
            }
        }
    }

    // Bidirectional re-parse set equality (catches altered facts, silent drops, and duplicate reparses).
    let mut actual_reparsed: BTreeSet<ReparsedFactKey> = BTreeSet::new();
    for rf in &input.reparsed_facts {
        if !actual_reparsed.insert(rf.clone()) {
            mismatches.insert(ProvenanceMismatch { fact_id: rf.fact_id.clone(), refusal_code: 247, reason: "duplicate_reparsed_fact" });
        }
    }
    let mut rep_ok = 0u64;
    for exp in &expected_reparsed {
        if actual_reparsed.contains(exp) { rep_ok += 1; } else {
            mismatches.insert(ProvenanceMismatch { fact_id: exp.fact_id.clone(), refusal_code: 247, reason: "cut_fact_missing_from_reparse" });
        }
    }
    for act in &actual_reparsed {
        if !expected_reparsed.contains(act) {
            mismatches.insert(ProvenanceMismatch { fact_id: act.fact_id.clone(), refusal_code: 247, reason: "reparsed_fact_missing_from_cut" });
        }
    }

    // Direct-control stage (strictly refuses GATE-RB-04 cross-gate receipts).
    let mut matrix_rows: BTreeMap<(DirectFaultClass, ProvenanceFamily), ClassCoverageRow> = BTreeMap::new();
    let mut provenance_only_rows: BTreeMap<DirectFaultClass, ClassCoverageRow> = BTreeMap::new();
    for tr in &input.direct_control_trials {
        if tr.gate_id != GATE_DATA_02_ID {
            return Err(ProvenanceGateError::CrossGateEvidenceRejected("GATE-DATA-02 refuses trial evidence registered under a different gate (e.g. GATE-RB-04)"));
        }
        if tr.library_digest != input.fault_library_digest {
            return Err(ProvenanceGateError::Invalid("trial library_digest disagrees with pinned fault_library_digest"));
        }
        let caught = tr.caught_by_control.as_deref() == Some(tr.expected_direct_control.as_str());
        let slot = if DirectFaultClass::PROVENANCE_ONLY_CLASSES.contains(&tr.class) {
            provenance_only_rows.entry(tr.class).or_insert(ClassCoverageRow { total: 0, caught_at_direct_control: 0, missed: 0 })
        } else {
            matrix_rows.entry((tr.class, tr.family)).or_insert(ClassCoverageRow { total: 0, caught_at_direct_control: 0, missed: 0 })
        };
        slot.total += 1;
        if caught { slot.caught_at_direct_control += 1; } else { slot.missed += 1; }
    }

    let matrix_ok = DirectFaultClass::REQUIRED_MATRIX_CLASSES.iter().all(|&cls| {
        ProvenanceFamily::REQUIRED_DIRECT_CONTROL_FAMILIES.iter().all(|&fam| matrix_rows.get(&(cls, fam)).is_some_and(|r| r.total > 0 && r.missed == 0))
    });
    let prov_only_ok = DirectFaultClass::PROVENANCE_ONLY_CLASSES.iter().all(|&cls| provenance_only_rows.get(&cls).is_some_and(|r| r.total > 0 && r.missed == 0));
    let passed = !input.cut_facts.is_empty() && mismatches.is_empty() && rep_ok == rep_den && der_ok == der_den && tr_ok == tr_den && matrix_ok && prov_only_ok;

    let mut sh = Hasher::new();
    sh.update(b"fpline.coupon.gate_data_02.subjects.v1\0");
    sh.update(&(subjects.len() as u64).to_le_bytes());
    for (s, v) in &subjects { put_str(&mut sh, s); put_str(&mut sh, v); }
    let ordered_subject_set_digest = sh.finalize();

    let mut hh = Hasher::new();
    hh.update(b"fpline.coupon.gate_data_02.handoff.v1\0");
    put_str(&mut hh, &input.anchor_id);
    for d in [input.candidate_digest, input.filing_cut_digest, input.ingest_manifest_digest, ordered_subject_set_digest, input.parser_registry_digest, input.fault_library_digest, input.testlog_cas_digest] {
        hh.update(d.as_bytes());
    }
    let handoff = SpineProvenanceHandoff {
        gate_id: GATE_DATA_02_ID, anchor_id: input.anchor_id.clone(), candidate_digest: input.candidate_digest,
        filing_cut_digest: input.filing_cut_digest, ingest_manifest_digest: input.ingest_manifest_digest,
        ordered_subject_set_digest, parser_registry_digest: input.parser_registry_digest,
        fault_library_digest: input.fault_library_digest, testlog_cas_digest: input.testlog_cas_digest,
        handoff_digest: hh.finalize(),
    };

    let mismatch_vec: Vec<ProvenanceMismatch> = mismatches.into_iter().collect();
    let mut rh = Hasher::new();
    rh.update(b"fpline.coupon.gate_data_02.report.v1\0");
    rh.update(handoff.handoff_digest.as_bytes());
    rh.update(&[u8::from(passed)]);
    for n in [input.cut_facts.len() as u64, rep_den, rep_ok, der_den, tr_den] { rh.update(&n.to_le_bytes()); }
    for m in &mismatch_vec { put_str(&mut rh, &m.fact_id); rh.update(&m.refusal_code.to_le_bytes()); put_str(&mut rh, m.reason); }

    Ok(ProvenanceGateReport {
        gate_id: GATE_DATA_02_ID, passed, total_facts: input.cut_facts.len() as u64, raw_object_count: raw_by_sha.len() as u64,
        reparsed_denominator: rep_den, reparsed_matched: rep_ok, derived_denominator: der_den, derived_matched: der_ok,
        transcribed_denominator: tr_den, transcribed_verified: tr_ok, mismatches: mismatch_vec,
        matrix_rows, provenance_only_rows, handoff, report_digest: rh.finalize(),
    })
}
