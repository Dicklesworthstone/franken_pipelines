//! Bind the four Survey families to the BD-043 library *before* executing
//! trials. Only the registered control can contribute to the direct count.
use super::*;
use crate::mutation::{
    LibraryRegistry, MutationLibrary, MutationReport, MutationRunner, RegisteredLibrary, RequiredInputKind,
    TrialOutcome, derive_trial_seed, pr3_consumer_extension_entries,
};
use fpline_object::CasStore;

type Error = ProvenanceGateError;

fn class_id(class: DirectFaultClass) -> &'static str {
    use DirectFaultClass::*;
    match class {
        Identity => "survey.identity",
        PeriodVintage => "survey.period_vintage",
        Scale => "survey.scale",
        Duplicate => "survey.duplicate",
        SilentDrop => "survey.silent_drop",
        TruncatedObject => "survey.truncated_raw_object",
        ChangedParser => "survey.changed_parser_version",
    }
}

/// One original raw SHA-256 per direct-control family. Each must contribute a
/// parsed observation in the subject cut. Inputs name bytes, never gate records.
pub type SurveyFixtures = BTreeMap<ProvenanceFamily, Digest>;

fn cut_binding(input: &ProvenanceGateInput) -> Digest {
    let mut h = Hasher::new();
    h.update(b"fpline.coupon.gate_data_02.trial_cut.v1\0");
    put_str(&mut h, &input.anchor_id);
    for digest in [
        input.candidate_digest,
        input.filing_cut_digest,
        input.ingest_manifest_digest,
        input.parser_registry_digest,
    ] {
        h.update(digest.as_bytes());
    }
    h.finalize()
}

pub struct SurveyControls {
    cut: Digest,
    registry: LibraryRegistry,
    registration: RegisteredLibrary,
    slots: BTreeMap<String, (ProvenanceFamily, DirectFaultClass)>,
}

impl SurveyControls {
    /// Expand BD-043's seven Survey definitions into twenty family-specific
    /// cells and two provenance-only cases. Both latter cases use the pinned
    /// Form 6 source. No Ratebase mutation classes enter this registration.
    /// The library and log pins are outputs of later steps and do not enter
    /// the registration preimage.
    pub fn register(
        cas: &mut CasStore,
        input: &ProvenanceGateInput,
        registry_digest: Digest,
        fixtures: &SurveyFixtures,
    ) -> Result<Self, Error> {
        let candidate = input.candidate_digest;
        let cut = cut_binding(input);
        if !nonzero(candidate)
            || !nonzero(registry_digest)
            || fixtures.len() != 4
            || !nonzero(input.filing_cut_digest)
            || !nonzero(input.ingest_manifest_digest)
            || !nonzero(input.parser_registry_digest)
            || !input.anchor_id.starts_with("anc_")
        {
            return Err(Error::Invalid(
                "expected a candidate, registry and four Survey fixtures",
            ));
        }
        let mut slots = BTreeMap::new();
        let mut entries = Vec::new();
        for (family, kind) in [
            (ProvenanceFamily::Form6, RequiredInputKind::Form6),
            (ProvenanceFamily::Form2, RequiredInputKind::Form2),
            (ProvenanceFamily::Tariff, RequiredInputKind::Tariff),
            (ProvenanceFamily::BlsPpiFg, RequiredInputKind::Bls),
        ] {
            let sha = fixtures
                .get(&family)
                .copied()
                .filter(|d| nonzero(*d))
                .ok_or(Error::Invalid("missing Survey family source SHA-256"))?;
            let definitions = pr3_consumer_extension_entries(sha);
            for class in DirectFaultClass::REQUIRED_MATRIX_CLASSES.into_iter().chain(
                DirectFaultClass::PROVENANCE_ONLY_CLASSES
                    .into_iter()
                    .filter(|_| family == ProvenanceFamily::Form6),
            ) {
                let mut entry = definitions
                    .iter()
                    .find(|e| {
                        e.class_id == class_id(class)
                            && e.owner_bead == "BD-099"
                            && !e.in_gate_rb04_denominator
                            && e.controls.len() == 1
                    })
                    .ok_or(Error::Invalid("missing BD-043 Survey control"))?
                    .clone();
                entry.class_id = format!("{}.{}", entry.class_id, kind.as_str());
                entry.inputs = vec![kind];
                entry.applicability = format!("GATE-DATA-02 {} cut={cut}", kind.as_str());
                entry.capture_record_id = format!("sha256:{sha}");
                slots.insert(entry.class_id.clone(), (family, class));
                entries.push(entry);
            }
        }
        let library = MutationLibrary::build(GATE_DATA_02_ID, candidate, registry_digest, entries)
            .map_err(|_| Error::Invalid("invalid Survey mutation definitions"))?;
        let mut registry = LibraryRegistry::new();
        let registration = registry
            .register_in_cas(cas, library)
            .map_err(|_| Error::Invalid("Survey library CAS registration failed"))?;
        Ok(Self {
            cut,
            registry,
            registration,
            slots,
        })
    }

    pub fn registration(&self) -> &RegisteredLibrary {
        &self.registration
    }

    /// Admit exactly the registered trials. A missing run, downstream catch
    /// or non-applicable result leaves its cell incomplete or missed.
    pub fn evaluate(
        &self,
        mut input: ProvenanceGateInput,
        trials: Vec<TrialOutcome>,
    ) -> Result<(ProvenanceGateReport, MutationReport), Error> {
        let registered = &self.registration;
        let library = &registered.library;
        if !input.direct_control_trials.is_empty() {
            return Err(Error::CrossGateEvidenceRejected("supply raw Survey trials only"));
        }
        if self.cut != cut_binding(&input)
            || input.fault_library_digest != registered.library_digest
            || input.candidate_digest != library.candidate_digest
        {
            return Err(Error::CutSubstitutionMismatch(
                "trial library, cut or candidate mismatch",
            ));
        }
        let parsed: BTreeSet<_> = input
            .cut_facts
            .iter()
            .filter(|f| matches!(f.origin, FactOrigin::ParsedFromRaw))
            .map(|f| (f.family, f.raw_sha256))
            .collect();
        for entry in library.entries() {
            let &(family, _) = self
                .slots
                .get(&entry.class_id)
                .ok_or(Error::Invalid("unknown Survey slot"))?;
            if !parsed.contains(&(family, entry.fixture_digest)) {
                return Err(Error::CutSubstitutionMismatch(
                    "registered source absent from its filing family",
                ));
            }
        }
        for t in &trials {
            let entry = library.get(&t.class_id).ok_or(Error::CrossGateEvidenceRejected(
                "unregistered Survey trial class",
            ))?;
            if t.seed != derive_trial_seed(registered.library_digest, &t.class_id, t.trial_idx)
                || entry.fixture_digest != t.original_digest
                || !nonzero(t.mutated_digest)
                || t.original_digest == t.mutated_digest
            {
                return Err(Error::Invalid(
                    "trial seed, source or mutation differs from registration",
                ));
            }
        }
        let report = MutationRunner::evaluate_trials(&self.registry, registered.library_digest, trials)
            .map_err(|_| Error::Invalid("invalid Survey trial census"))?;
        for t in &report.attributed_trials {
            let &(family, class) = self
                .slots
                .get(&t.class_id)
                .ok_or(Error::Invalid("unknown Survey slot"))?;
            let entry = library
                .get(&t.class_id)
                .ok_or(Error::Invalid("missing registered control"))?;
            input.direct_control_trials.push(DirectControlTrial {
                gate_id: GATE_DATA_02_ID.into(),
                class,
                family,
                library_digest: registered.library_digest,
                trial_id: format!("{}:{}:{}:{}", t.class_id, t.trial_idx, t.seed, t.mutated_digest),
                expected_direct_control: entry
                    .controls
                    .first()
                    .ok_or(Error::Invalid("missing Survey control"))?
                    .as_str()
                    .to_owned(),
                caught_by_control: t.catching_control.clone(),
            });
        }
        let gate = evaluate_gate_data_02(&input)?;
        if gate.passed && !report.passed {
            return Err(Error::Invalid("direct-control census disagrees with BD-043"));
        }
        Ok((gate, report))
    }
}
