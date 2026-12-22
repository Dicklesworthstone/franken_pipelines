//! Candidate inputs, backend admission negatives and retained CAS evidence.
//! The storage model cannot attest the native filesystem of either candidate.

use super::{
    cases::{Outcome, POSTING, Rig, State},
    digest, faults, repairs,
};
use fpline_automata::AutomatonTable;
use fpline_core::{
    Digest,
    hash::{Hasher, hash},
};
use fpline_coupon::{
    mutation::FaultLibrary,
    testlog::{Seed, StepInput, TestLog, TypedValue as V, format_elapsed_ms},
};
use fpline_lab::{FaultRecipe, LabProfile};
use fpline_object::CasStore;
use fpline_registry::profile::{Table, Value, parse};
use fpline_runtime::storage::{
    BackendManifest, BackendSupportStatus, FlushMode, SupportAdrRef, admit_backend_support,
};
use std::{collections::BTreeMap, fs, path::Path, time::Instant};

pub(super) const SCHEDULE: &str = include_str!("../../../../fixtures/trench/bd031-rehearsal.toml");
pub(super) const DAMAGE: [&str; 3] = [
    "corrupt_before_receipt",
    "uncommitted_torn_tail",
    "staged_tx_ambiguous",
];
pub(super) type Pins = BTreeMap<String, String>;

#[derive(Default)]
pub(super) struct Pack(pub Vec<u8>);

impl Pack {
    // A sequence of LE length-framed (UTF-8 name, bytes) entries, in insertion order.
    pub fn add(&mut self, label: &str, bytes: &[u8]) {
        let n = u16::try_from(label.len()).unwrap();
        self.0.extend_from_slice(&n.to_le_bytes());
        self.0.extend_from_slice(label.as_bytes());
        self.0
            .extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        self.0.extend_from_slice(bytes);
    }

    fn store(&self, cas: &mut CasStore) -> Digest {
        let (manifest, _) = cas.put_bytes(&self.0).unwrap();
        let (restored, data) = cas.get_verified(manifest.root).unwrap();
        assert_eq!(restored.root, manifest.root);
        assert_eq!(data, self.0);
        manifest.root
    }
}

fn string(v: &Value) -> Option<&str> {
    match v {
        Value::Str(s) => Some(s),
        _ => None,
    }
}

fn field<'a>(table: &'a Table, name: &str) -> &'a str {
    table.get(name).and_then(string).expect(name)
}

fn section<'a>(table: &'a Table, name: &str) -> &'a Table {
    table
        .get(name)
        .and_then(|v| match v {
            Value::Table(t) => Some(t),
            _ => None,
        })
        .expect(name)
}

fn list<'a>(table: &'a Table, name: &str) -> Vec<&'a str> {
    table
        .get(name)
        .and_then(|v| match v {
            Value::Array(items) => items.iter().map(string).collect::<Option<Vec<_>>>(),
            _ => None,
        })
        .expect(name)
}

pub(super) fn schedule(pins: &mut Pins) -> Table {
    let schedule = parse(SCHEDULE).unwrap();
    assert_eq!(field(&schedule, "schema"), "fpline.bd031.rehearsal/1");
    assert_eq!(schedule["seeds"], Value::Int(1000));
    assert_eq!(schedule["cas_abort_residue_mod_16"], Value::Int(5));
    assert_eq!(schedule["cas_commit_residue_mod_16"], Value::Int(13));
    let fixtures = section(&schedule, "fixtures");
    assert_eq!(fixtures.len(), 8);
    let classes = list(&schedule, "classes");
    assert_eq!(classes.len(), 8);
    assert_eq!(list(&schedule, "recipes").len(), 8);
    let library = faults::registered("BD-031").unwrap();
    for class in &classes {
        assert_eq!(library.trials(class), 1000);
        assert_eq!(library.controls(class).len(), 1);
    }
    let rows = [
        include_str!("../../../../fixtures/trench/po-trench-9/01_lost_unflushed_write.toml"),
        include_str!("../../../../fixtures/trench/po-trench-9/02_reordered_unflushed_write.toml"),
        include_str!("../../../../fixtures/trench/po-trench-9/03_torn_segment.toml"),
        include_str!("../../../../fixtures/trench/po-trench-9/04_failed_dir_publish.toml"),
        include_str!("../../../../fixtures/trench/po-trench-9/05_flush_error.toml"),
        include_str!("../../../../fixtures/trench/po-trench-10/01_corrupt_before_receipt.toml"),
        include_str!("../../../../fixtures/trench/po-trench-10/02_uncommitted_torn_tail.toml"),
        include_str!("../../../../fixtures/trench/po-trench-10/03_staged_tx_ambiguous.toml"),
    ];
    for (name, text) in classes[..5].iter().copied().chain(DAMAGE).zip(rows) {
        let expected = field(fixtures, name);
        assert_eq!(digest(hash(text.as_bytes())), expected);
        let fixture = parse(text).unwrap();
        assert_eq!(field(&fixture, "bead"), "BD-031");
        assert_eq!(field(&fixture, "id"), name);
        pins.insert(format!("fixture_{name}"), expected.into());
    }
    schedule
}

#[derive(Clone)]
pub(super) struct Candidate {
    pub manifest: BackendManifest,
    host: String,
    device: String,
    baseline: String,
}

impl Candidate {
    fn load(schedule: &Table, os: &str) -> Self {
        let row = section(schedule, os);
        let manifest = BackendManifest {
            os: os.into(),
            arch: field(row, "arch").into(),
            filesystem_label: field(row, "filesystem").into(),
            flush_mode: BTreeMap::from([
                ("linux", FlushMode::PosixFsyncDir),
                ("macos", FlushMode::DarwinFullFsync),
            ])[os],
            support_status: BackendSupportStatus::CandidateOnly,
        };
        assert_eq!(manifest.flush_mode.as_str(), field(row, "flush_mode"));
        assert_eq!(digest(manifest.digest()), field(row, "manifest"));
        Self {
            manifest,
            host: field(row, "host").into(),
            device: field(row, "device").into(),
            baseline: field(row, "baseline").into(),
        }
    }

    fn identity(&self) -> String {
        format!(
            "bd031.model.v1\nhost={}\ndevice={}\nmanifest={}\n",
            self.host,
            self.device,
            digest(self.manifest.digest())
        )
    }

    fn subject(&self, revision: &str, anchors: Digest) -> Digest {
        hash(
            format!(
                "{}candidate={revision}\nanchors={anchors}\n",
                self.identity()
            )
            .as_bytes(),
        )
    }

    fn admission(&self, revision: &str, anchors: Digest) -> BTreeMap<String, V> {
        let target = &self.manifest;
        let manifest = target.digest();
        let adr = SupportAdrRef {
            adr_id: "bd031-fixture".into(),
            qualified_manifest_digest: manifest,
            is_m1_gate_trench_lab_01: true,
        };
        let other = SupportAdrRef {
            qualified_manifest_digest: hash(b"other-backend"),
            ..adr.clone()
        };
        let mut rows = BTreeMap::new();
        for (name, m0, evidence, expected) in [
            (
                "rehearsal_as_m1",
                true,
                Some(&adr),
                "m0_rehearsal_cannot_close_m1_gate",
            ),
            ("missing_adr", false, None, "missing_support_adr"),
            (
                "other_adr",
                false,
                Some(&other),
                "adr_cites_different_backend",
            ),
        ] {
            let (status, reason) = admit_backend_support(target, manifest, m0, evidence);
            assert_eq!((status, reason), ("unsupported", expected));
            rows.insert(name.into(), V::Str(reason.into()));
        }
        let subject = self.subject(revision, anchors);
        assert_eq!(subject, self.clone().subject(revision, anchors));
        for substitution in [
            "host",
            "device",
            "filesystem",
            "flush_mode",
            "candidate",
            "anchors",
        ] {
            let mut changed = self.clone();
            let mut rev = revision.to_owned();
            let mut cut = anchors;
            match substitution {
                "host" => changed.host.push_str("-other"),
                "device" => changed.device.push_str("-other"),
                "filesystem" => changed.manifest.filesystem_label.push_str("-other"),
                "flush_mode" => {
                    changed.manifest.flush_mode = match target.flush_mode {
                        FlushMode::DarwinFullFsync => FlushMode::PosixFsyncDir,
                        FlushMode::PosixFsyncDir => FlushMode::DarwinFullFsync,
                    }
                }
                "candidate" => rev.push_str("-other"),
                "anchors" => cut = hash(b"other-cut"),
                _ => unreachable!(),
            }
            assert_ne!(subject, changed.subject(&rev, cut));
            if matches!(substitution, "filesystem" | "flush_mode") {
                assert_eq!(
                    admit_backend_support(&changed.manifest, manifest, false, Some(&adr)),
                    ("unsupported", "manifest_digest_mismatch")
                );
            }
            rows.insert(
                format!("different_{substitution}"),
                V::Str("ineligible".into()),
            );
        }
        rows
    }
}

fn refusal(code: u16) -> (String, String) {
    let title = BTreeMap::from([
        (505, "Indeterminate"),
        (542, "WriterDegraded"),
        (561, "StaleAnchor"),
    ])[&code];
    (format!("FPLINE-REF-{code:03}"), title.into())
}

fn step(
    ts: &str,
    name: String,
    seed: Seed,
    inputs: Pins,
    expected: V,
    observed: V,
    start: Instant,
) -> StepInput {
    let ok = expected == observed;
    StepInput {
        ts: ts.into(),
        gate: None,
        stage: None,
        step: name,
        seed,
        inputs,
        expected: Some((expected, "spec:BD-031".into())),
        observed: Some(observed),
        cmp: "eq".into(),
        tolerance_id: None,
        verdict: if ok { "PASS" } else { "FAIL" }.into(),
        decision: if ok { "verified" } else { "rejected" }.into(),
        reason: (!ok).then(|| "recovery mismatch".into()),
        refusal: None,
        fault: None,
        exec: None,
        vt_ns: None,
        elapsed_ms: format_elapsed_ms(start.elapsed()),
    }
}

fn attach_fault(row: &mut StepInput, class: &str, trial: u64, code: Option<u16>) {
    let library = faults::registered("BD-031").unwrap();
    let caught = row.verdict == "PASS";
    let control = if caught {
        library.controls(class)[0].as_str()
    } else {
        "missed"
    };
    row.decision = if caught { "caught" } else { "missed" }.into();
    row.fault = Some((
        class.into(),
        digest(library.library_digest()),
        trial,
        control.into(),
    ));
    row.refusal = code.map(refusal);
}

fn expected_action(seed: u64) -> &'static str {
    match seed % 8 {
        0 => "lost_write_rollback",
        1 => "reordered_rollback",
        2 => "torn_quarantined",
        3 => "rename_rolled_back",
        4 => "flush_degraded",
        5 if seed % 16 == 5 => "seal_aborted",
        5 => "seal_restaged",
        6 => "original_disposition",
        _ => "staged_stop",
    }
}

fn observation(state: &State, action: &str, affected: &str, boundary: &str, batch: &str) -> V {
    V::Map(BTreeMap::from([
        (
            "context".into(),
            V::Str(
                if action == "staged_stop" {
                    "CELL-FIL+CELL-AUD"
                } else {
                    "CELL-FIL"
                }
                .into(),
            ),
        ),
        ("batch".into(), V::Str(batch.into())),
        ("affected".into(), V::Str(affected.into())),
        ("action".into(), V::Str(action.into())),
        ("boundary".into(), V::Str(boundary.into())),
        ("head".into(), V::Digest(digest(state.head()))),
        (
            "posting".into(),
            V::Str(
                if state.aborted {
                    "aborted"
                } else {
                    "committed"
                }
                .into(),
            ),
        ),
        ("cents".into(), V::from_i128(state.amount)),
    ]))
}

fn case_step(
    ts: &str,
    candidate: &Candidate,
    seed: u64,
    class: &str,
    out: &Outcome,
    start: Instant,
) -> StepInput {
    let state = &out.state;
    let mut pins = Pins::from([
        (
            "backend_manifest".into(),
            digest(candidate.manifest.digest()),
        ),
        ("writer_manifest".into(), digest(out.writer)),
        (
            "model_identity".into(),
            digest(hash(candidate.identity().as_bytes())),
        ),
        ("ledger".into(), digest(state.ledger)),
        ("mmr".into(), digest(state.mmr)),
        ("segment_before".into(), digest(state.segment)),
        ("segment_after".into(), digest(out.recovered.segment)),
        ("cas_root".into(), digest(state.root)),
        ("filing".into(), digest(state.payload)),
        ("projection".into(), digest(state.projection)),
        ("posting".into(), digest(state.posting)),
        ("anchor".into(), digest(state.anchor)),
        ("case".into(), digest(out.lab.identity.identity_digest())),
        ("lab_trace".into(), digest(out.lab.trace_digest)),
        ("replay".into(), digest(out.replay)),
        ("evidence".into(), digest(hash(&out.bundle))),
    ]);
    if let Some(root) = out.seal {
        pins.insert("staged_root".into(), digest(root));
    }
    let boundary = out.lab.recipe.target_boundary.unwrap();
    let observed_boundary = out
        .lab
        .boundaries_reached
        .iter()
        .find(|&&b| b == boundary)
        .unwrap();
    let target = match seed % 8 {
        5 => digest(out.seal.unwrap()),
        6 => format!("fil-{seed:04}"),
        7 => format!("tx-{seed:04}"),
        _ => format!("next-{seed:04}"),
    };
    let mut row = step(
        ts,
        format!("fault.{}.{seed:04}", candidate.manifest.os),
        Seed::Lab(seed),
        pins,
        observation(
            state,
            expected_action(seed),
            &target,
            boundary.as_str(),
            &format!("fil-{seed:04}"),
        ),
        observation(
            &out.recovered,
            out.action,
            &out.affected,
            observed_boundary.as_str(),
            &out.batch,
        ),
        start,
    );
    row.vt_ns = Some(out.lab.vt_ns);
    attach_fault(&mut row, class, seed, out.refusal);
    row
}

#[derive(Default)]
pub(super) struct Failures {
    pub divergences: usize,
    pub duplicates: usize,
    pub leaks: usize,
}

pub(super) struct Run<'a> {
    pub ts: &'a str,
    pub revision: &'a str,
    pub lock: Digest,
    pub work: &'a Path,
    pub schedule: &'a Table,
}

impl Run<'_> {
    pub fn mode(
        &self,
        log: &mut TestLog,
        cas: &mut CasStore,
        os: &str,
        failures: &mut Failures,
    ) -> usize {
        let start = Instant::now();
        let candidate = Candidate::load(self.schedule, os);
        let model = &candidate.manifest;
        let classes = list(self.schedule, "classes");
        let recipes = list(self.schedule, "recipes");
        let catalog = FaultRecipe::ci_boundary_recipes();
        let posting = AutomatonTable::load(POSTING).unwrap();
        let dir = self.work.join(os);
        fs::create_dir(&dir).unwrap();
        let rig = Rig {
            work: &dir,
            revision: self.revision,
            lock: self.lock,
            posting: &posting,
            candidate: &candidate,
        };
        let mut pack = Pack::default();
        pack.add("backend", &model.canonical_bytes());
        pack.add("identity", candidate.identity().as_bytes());
        let mut baseline = Hasher::new();
        baseline.update(b"bd031.baseline.v1\0");
        baseline.update(model.digest().as_bytes());
        let mut anchors = Hasher::new();
        let mut replay = Hasher::new();
        let mut totals = [0u64; 8];
        let mut count = 0usize;
        let mut passed = 0u64;
        for seed in LabProfile::ci_seeds() {
            assert_eq!(seed as usize, count);
            let begin = Instant::now();
            let idx = (seed % 8) as usize;
            let recipe = catalog.iter().find(|r| r.id == recipes[idx]).unwrap();
            let out = rig.dispatch(seed, recipe.clone());
            let repeat = rig.dispatch(seed, recipe.clone());
            assert_eq!(
                out.lab.replay_difference(&repeat.lab),
                None,
                "lab {os}/{seed}"
            );
            assert_eq!(out.replay, repeat.replay, "replay {os}/{seed}");
            assert_eq!(out.bundle, repeat.bundle, "evidence {os}/{seed}");
            out.state.baseline(seed, &mut baseline);
            anchors.update(out.state.anchor.as_bytes());
            replay.update(out.replay.as_bytes());
            pack.add(&format!("{seed:04}"), &out.bundle);
            let row = case_step(self.ts, &candidate, seed, classes[idx], &out, begin);
            passed += u64::from(row.verdict == "PASS");
            failures.divergences +=
                usize::from(out.state != out.recovered || repeat.state != repeat.recovered);
            failures.duplicates += out.extra_effects.max(repeat.extra_effects);
            failures.leaks += out.live.max(repeat.live);
            log.push_step(row).unwrap();
            totals[idx] += 1;
            count += 1;
        }
        assert_eq!(totals, [125; 8]);
        let baseline = digest(baseline.finalize());
        let anchors = anchors.finalize();
        let root = pack.store(cas);
        let pins = Pins::from([
            ("backend_manifest".into(), digest(model.digest())),
            (
                "model_identity".into(),
                digest(hash(candidate.identity().as_bytes())),
            ),
            ("baseline".into(), baseline.clone()),
            ("anchors".into(), digest(anchors)),
            ("mode_digest".into(), digest(replay.finalize())),
            (
                "subject".into(),
                digest(candidate.subject(self.revision, anchors)),
            ),
            ("archive".into(), digest(root)),
            ("archive_bytes".into(), digest(hash(&pack.0))),
        ]);
        let mut data = candidate.admission(self.revision, anchors);
        data.extend([
            ("candidate".into(), V::Str(self.revision.into())),
            ("host".into(), V::Str(candidate.host)),
            ("device".into(), V::Str(candidate.device)),
            ("os".into(), V::Str(model.os.clone())),
            ("arch".into(), V::Str(model.arch.clone())),
            ("filesystem".into(), V::Str(model.filesystem_label.clone())),
            (
                "flush_mode".into(),
                V::Str(model.flush_mode.as_str().into()),
            ),
            (
                "support_status".into(),
                V::Str(model.support_status.as_str().into()),
            ),
            ("deployment".into(), V::Str("unsupported".into())),
            ("evidence_kind".into(), V::Str("m0_model_rehearsal".into())),
            ("baseline".into(), V::Digest(baseline)),
            (
                "outcomes".into(),
                V::Counts {
                    n: count as u64,
                    pass: passed,
                    fail: count as u64 - passed,
                    not_run: 0,
                },
            ),
            (
                "per_class".into(),
                V::Map(
                    classes
                        .iter()
                        .zip(totals)
                        .map(|(class, n)| (class.to_string(), V::from_u64(n)))
                        .collect(),
                ),
            ),
        ]);
        let mut expected = data.clone();
        expected.insert("baseline".into(), V::Digest(candidate.baseline));
        expected.insert(
            "outcomes".into(),
            V::Counts {
                n: 1000,
                pass: 1000,
                fail: 0,
                not_run: 0,
            },
        );
        let mut row = step(
            self.ts,
            format!("rehearsal.{os}"),
            Seed::Generator {
                value: 0,
                range: Some((0, 999)),
            },
            pins,
            V::Map(expected),
            V::Map(data),
            start,
        );
        row.decision = "unsupported".into();
        log.push_step(row).unwrap();
        count
    }

    pub fn damage(&self, log: &mut TestLog, cas: &mut CasStore) -> u64 {
        let mut rewrites = 0;
        for (name, target, code) in [
            (DAMAGE[0], "recorded_loss_copy_for_review", Some(542)),
            (DAMAGE[1], "quarantined_resumed", None),
            (DAMAGE[2], "stopped_reviewed_after_561", Some(561)),
        ] {
            let start = Instant::now();
            let result = repairs::exercise(self.work, name, self.revision, self.lock, cas);
            rewrites += u64::from(result.retained != result.source);
            let mut pins = Pins::from([
                ("source".into(), digest(result.source)),
                ("retained".into(), digest(result.retained)),
                ("receipt".into(), digest(result.receipt)),
                ("anchor".into(), digest(result.anchor)),
                ("archive".into(), digest(Pack(result.evidence).store(cas))),
            ]);
            if let Some(plan) = result.plan {
                pins.insert("plan".into(), digest(plan));
            }
            if let Some(clean) = result.restored {
                pins.insert("restored".into(), digest(clean));
            }
            let mut row = step(
                self.ts,
                format!("po_trench_10.{}", result.name),
                Seed::Fixture(name.into()),
                pins,
                V::Str(target.into()),
                V::Str(result.action.into()),
                start,
            );
            row.refusal = code.map(refusal);
            row.decision = if name == DAMAGE[0] {
                "recorded_loss"
            } else {
                "repaired"
            }
            .into();
            log.push_step(row).unwrap();
        }
        let start = Instant::now();
        let writer = super::cases::flush_fixture(self.work, self.revision, self.lock);
        let mut row = step(
            self.ts,
            "fault.ledger_flush_error".into(),
            Seed::Fixture("po-trench-9/05_flush_error".into()),
            Pins::from([("writer_manifest".into(), digest(writer))]),
            V::Str("writer_degraded_definite_absent".into()),
            V::Str("writer_degraded_definite_absent".into()),
            start,
        );
        attach_fault(&mut row, "flush_error", 0, Some(542));
        log.push_step(row).unwrap();
        rewrites
    }
}
