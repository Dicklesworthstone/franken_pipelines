#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

//! E2E Cargo wrapper & compiled probe for `tests/e2e/bd091_stamp_p700.sh` (`BD-091`).
//!
//! Renders the 2021-2025 synthetic Keystone (`C001060`) Form 6 Page 700 fixture set through
//! the shared `registries/ferc_xbrl_concepts/2025-v0.toml` concept map, exercises the line-8
//! diff and `§28.10` three-prerequisite guard matrix, executes `GATE-FILE-04` static checks
//! (including sibling `xtask check-flags` when present) and `GATE-FILE-05` Stamp smoke wording
//! subset (`22` sentences; full 300-pair corpus awaits `BD-264`), plus 4 injected faults,
//! emitting a canonical `fpline.testlog/1` log cross-validated by both Rust and Python.
//!
//! No protected D-02 flag identifier appears literally anywhere in this file.

use fpline_claim::*;
use fpline_core::hash::{hash, sha256_bytes};
use fpline_cos::{Page700Binding, Page700Line, Page700Rules, Page700RulesSpec, annual_period};
use fpline_coupon::mutation::{ControlId, FaultLibrary, MutationKind};
use fpline_coupon::testlog::{
    RunnerManifest, Seed, StepInput, TestLog, TypedValue, ValidationContext, hash_binary_file,
    run_binary, validate_log_bytes,
};
use fpline_money::{Ccy, Money};
use fpline_object::CasStore;
use fpline_registry::profile::{self, Value};
use fpline_registry::wording::{RenderContext, TextSegment, WordingLint};
use fpline_stamp::{
    AssuranceDisposition, AssuranceGuard, Audience, ConceptMap, CrossScheduleInputs,
    DRAFT_WATERMARK, DraftFlags, EditCheckOutcome, FilingSpec, GateRecordCitation,
    GateRecordState, RenderRequest, hard_false_flag_names, render_form6_p700,
};
use fpline_time::{
    AvailabilityTime, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource,
};
use fpline_units::{Digest, RuntimeId, WorldId};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

const SHARED_MAP_TOML: &str =
    include_str!("../../../registries/ferc_xbrl_concepts/2025-v0.toml");
const KEYSTONE_TOML: &str =
    include_str!("../../../fixtures/stamp/keystone_p700_2021_2025.toml");
const WORDING_TOML: &str = include_str!("../../../registries/wording.toml");
const WORDING_SMOKE_TOML: &str =
    include_str!("../../../fixtures/stamp/wording_smoke_subset.toml");

const PUBLICATION: i64 = 1_780_000_000;
const CUT: i64 = 1_790_000_000;

struct Bd091FaultLib {
    digest: fpline_core::Digest,
    ctrls: BTreeMap<&'static str, Vec<ControlId>>,
}

impl Bd091FaultLib {
    fn new() -> Self {
        let mut ctrls = BTreeMap::new();
        for (cls, ctrl) in [
            ("flag_assertion", "gate_file_04_and_ref_307"),
            ("plugged_line_9", "inv_file_03_gap_check_ref_107"),
            ("concept_map_line8_drift", "inv_file_04_rerender_diff"),
            ("banned_wording", "gate_file_05_wording_lint_ref_307"),
        ] {
            ctrls.insert(cls, vec![ControlId(ctrl.to_owned())]);
        }
        Self {
            digest: hash(b"bd091.stamp_fault_library.v1"),
            ctrls,
        }
    }
}

impl FaultLibrary for Bd091FaultLib {
    fn library_digest(&self) -> fpline_core::Digest {
        self.digest
    }
    fn has_class(&self, class_id: &str) -> bool {
        self.ctrls.contains_key(class_id)
    }
    fn controls(&self, class_id: &str) -> &[ControlId] {
        self.ctrls.get(class_id).map_or(&[], Vec::as_slice)
    }
    fn trials(&self, _class_id: &str) -> u32 {
        8
    }
    fn kind(&self, _class_id: &str) -> Option<MutationKind> {
        Some(MutationKind::Deterministic)
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn fresh_scratch(label: &str) -> PathBuf {
    let base = std::env::var_os("BIG_SCRATCH")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = base.join(format!("fpline-bd091-{label}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn b3(data: &[u8]) -> String {
    format!("blake3:{}", hash(data).to_hex())
}

fn discover_xtask() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("FPLINE_BD091_XTASK_BIN")
        .or_else(|_| std::env::var("FPLINE_XTASK_BIN"))
        .or_else(|_| std::env::var("XTASK_BIN"))
        && !p.is_empty()
    {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    let exe = std::env::current_exe().ok()?;
    let cand = exe
        .parent()?
        .parent()?
        .join(format!("xtask{}", std::env::consts::EXE_SUFFIX));
    cand.is_file().then_some(cand)
}

fn scope(s: &str) -> ScopeId {
    ScopeId::parse(s).unwrap()
}

fn dig(s: &str) -> Digest {
    hash(s.as_bytes())
}

const fn inst(v: i64) -> Instant {
    Instant::from_unix_seconds(v)
}

fn world() -> WorldId {
    WorldId::parse("shp.stampfixture").unwrap()
}

fn rights() -> RightsManifest {
    RightsManifest::new([]).unwrap()
}

fn restrictions() -> SourceRestrictions {
    SourceRestrictions {
        label: Label::public(),
        rights: rights(),
    }
}

fn src_sha() -> SourceSha256 {
    SourceSha256::parse_hex(
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    )
    .unwrap()
}

fn dscope() -> FilingDecisionScope {
    FilingDecisionScope {
        world: world(),
        context: scope("bd091-e2e-ctx"),
        principal: scope("bd091-decider"),
        observation_policy: dig("bd091 obs policy"),
    }
}

fn cut() -> QueryCut {
    QueryCut::new(RuntimeId::parse("anc_bd091").unwrap(), 10, inst(CUT)).unwrap()
}

fn adm(seq: u64, ord: u32) -> FilingAdmission {
    FilingAdmission {
        sequence: seq,
        ordinal: ord,
        available_to_decider: AvailabilityTime::at(inst(PUBLICATION + 1)),
        witness: dig(&format!("bd091 adm {seq}/{ord}")),
        restrictions: restrictions(),
    }
}

fn extr() -> FilingExtraction {
    FilingExtraction {
        parser: scope("synthetic-xbrl-parser"),
        parser_version: scope("p700-v0"),
    }
}

struct Disc {
    viewer: ViewerContext,
    policy: DisclosurePolicy,
    usage: DisclosureUse,
}

impl Disc {
    fn ctx(&self) -> ViewContext<'_> {
        ViewContext {
            viewer: &self.viewer,
            policy: &self.policy,
            usage: &self.usage,
        }
    }
}

fn internal_disc() -> Disc {
    let p = scope("reviewer");
    let purp = scope("p700-review");
    let val = TimeInterval::new(inst(0), inst(4_000_000_000)).unwrap();
    Disc {
        viewer: ViewerContext::from_resolved(
            world(),
            Recipient::Principal(p.clone()),
            purp.clone(),
            inst(CUT),
        ),
        policy: DisclosurePolicy::new(
            1,
            vec![(world(), Label::public())],
            vec![EntitlementGrant {
                id: scope("int-grant"),
                principal: p,
                world: world(),
                compartments: Label::new([Restriction::Internal]).unwrap(),
                purposes: BTreeSet::from([purp]),
                access: EntitlementAccess::Content,
                validity: val,
            }],
            vec![],
        )
        .unwrap(),
        usage: DisclosureUse {
            venue: DisclosureVenue::Internal(scope("review")),
            form: DisclosureForm::TypedValue,
            sources: BTreeMap::new(),
        },
    }
}

fn build_fixture(cid: &str, year: i32, minor: [i128; 7]) -> (Page700Rules, Vec<FilingSelection>, Disc) {
    let period = annual_period(year, 0).unwrap();
    let issuer = RecordedIssuerAct::from_admitted(
        IssuerAct {
            actor: scope("synthetic-filer"),
            role: scope("filing-officer"),
            world: world(),
            at: inst(PUBLICATION),
            receipt: dig("bd091 issuer"),
            origin: IssuerActOrigin::Ingested,
        },
        SupportedTime::at(inst(PUBLICATION)),
    )
    .unwrap();
    let instr = scope(&format!("syn-{cid}-{year}"));
    let act = LegalFact::from_admitted_act(
        LegalFactSpec {
            kind: LegalKind::FilingAct,
            issuer: Issuer::Transporter(scope(cid)),
            instrument: LegalInstrument {
                identity: instr.clone(),
                version: scope("original"),
                locator: format!("synthetic Form 6 {cid} FY{year}"),
            },
            act: issuer,
            payload: LegalPayload::clause("synthetic Form 6 bytes".into(), src_sha()).unwrap(),
            time: LegalTime::new(
                SupportedTime::at(inst(PUBLICATION)),
                period,
                AvailabilityTime::at(inst(PUBLICATION)),
                TimeEvidence::new(TimeSource::Filing, inst(PUBLICATION), Some(0)).unwrap(),
            ),
            status: LegalStatus::Filed,
            retroactivity: Retroactivity::None,
            jurisdiction: Jurisdiction::Ica,
            record_support: None,
            conditions: BTreeSet::new(),
            refund_conditions: BTreeSet::new(),
            provenance: RecordProvenance {
                sources: BTreeSet::from([src_sha()]),
                ..RecordProvenance::default()
            },
            input_restrictions: BTreeMap::from([(RecordInputId::Source(src_sha()), restrictions())]),
            confidentiality: Label::public(),
            rights: rights(),
            existence: Existence::ContentOnly,
        },
        &Label::public(),
    )
    .unwrap();
    let mut bindings = Vec::new();
    let mut versions = Vec::new();
    let mut queries = Vec::new();
    for (idx, line) in Page700Line::ALL.into_iter().enumerate() {
        let cell = FilingCell {
            respondent: FilingRespondent::Cid(scope(cid)),
            form: FilingForm::Form6,
            period: FilingPeriod::Duration(period),
            locator: FilingLocator::PageLine {
                page: "700".into(),
                line: line.printed_line().into(),
                column: Some("current-year".into()),
            },
        };
        bindings.push(Page700Binding {
            line,
            cell: cell.clone(),
            extraction: extr(),
        });
        let amt = Money::new(Ccy::Usd, minor[idx]);
        let mag = amt.minor().unsigned_abs();
        let raw_token = format!(
            "{}{}.{:02}",
            if amt.minor() < 0 { "-" } else { "" },
            mag / 100,
            mag % 100
        );
        let fact = FilingFact::from_admitted_act(
            FilingFactSpec {
                key: FilingKey {
                    cell: cell.clone(),
                    vintage: FilingVintage::OriginallyFiled,
                },
                world: world(),
                filing_id: instr.clone(),
                value: FilingValue::money(amt),
                publication_time: AvailabilityTime::at(inst(PUBLICATION)),
                raw_token,
                source_sha256: src_sha(),
                extraction: extr(),
                confidentiality: Label::public(),
                rights: rights(),
                existence: Existence::ContentOnly,
            },
            &act,
            &restrictions(),
            &Label::public(),
        )
        .unwrap();
        versions.push(AdmittedFilingFact {
            fact,
            admission: adm(1, u32::try_from(idx).unwrap()),
            public_proof: None,
        });
        queries.push(FilingQuery {
            cell,
            policy: Some(FilingVintagePolicy::LatestAsKnownAt(inst(CUT))),
            cut: cut(),
            parser: extr(),
            mode: FilingReadMode::Operational,
            require_fact: None,
        });
    }
    let hist = FilingHistory::from_admitted(dscope(), versions, vec![], vec![]).unwrap();
    let disc = internal_disc();
    let sels = queries
        .iter()
        .map(|q| match hist.project(q, &disc.ctx()).unwrap() {
            Projected::Visible(Ok(s)) => s,
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    let rules = Page700Rules::from_admitted(Page700RulesSpec {
        rules_version: scope("p700-v1"),
        construction: scope("signed-filed-components"),
        mapping_digest: dig("shared-ferc-form6-p700-2025-v0"),
        scope: dscope(),
        cut: cut(),
        vintage_policy: FilingVintagePolicy::LatestAsKnownAt(inst(CUT)),
        respondent: FilingRespondent::Cid(scope(cid)),
        calendar_year: year,
        reporting_utc_offset_seconds: 0,
        admission: adm(2, 0),
        bindings,
        blank_zero_rules: vec![],
    })
    .unwrap();
    (rules, sels, disc)
}

fn spec_for(year: i32, map: &ConceptMap) -> FilingSpec {
    FilingSpec {
        id: format!("fsp_form6_p700_{year}"),
        form: "6".into(),
        form_year: year,
        rule_citation: "18 CFR 357.2; Order 783 App. B".into(),
        edition_date: format!("{year}-04-01"),
        filer_test: "interstate oil pipeline annual Form 6".into(),
        due_date_rule: "April 18 of following calendar year".into(),
        renderer_version: "fpline-stamp/0.0.1".into(),
        concept_map_version: map.taxonomy_version().to_owned(),
        concept_map_sha256: map.sha256(),
    }
}

fn req_i128(t: &profile::Table, k: &str) -> i128 {
    match t.get(k) {
        Some(Value::Int(v)) => i128::from(*v),
        other => panic!("expected int `{k}`, got {other:?}"),
    }
}

const FLAGS_TOML: &str = include_str!("../../../registries/flags.toml");

fn all_protected_flag_tokens() -> Vec<String> {
    let root = profile::parse(FLAGS_TOML).expect("parse registries/flags.toml");
    let mut out = BTreeSet::new();
    if let Some(Value::Array(rows)) = root.get("flag") {
        for item in rows {
            if let Value::Table(t) = item {
                if let Some(Value::Str(n)) = t.get("name")
                    && !n.trim().is_empty()
                {
                    out.insert(n.to_ascii_lowercase());
                }
                if let Some(Value::Array(aliases)) = t.get("retired_aliases") {
                    for a in aliases {
                        if let Value::Str(al) = a
                            && !al.trim().is_empty()
                        {
                            out.insert(al.to_ascii_lowercase());
                        }
                    }
                }
            }
        }
    }
    if let Some(Value::Array(rows)) = root.get("retired_flag") {
        for item in rows {
            if let Value::Table(t) = item
                && let Some(Value::Str(al)) = t.get("alias")
                && !al.trim().is_empty()
            {
                out.insert(al.to_ascii_lowercase());
            }
        }
    }
    out.into_iter().collect()
}

fn dir_rs_tree_is_flag_clean(dir: &Path, tokens: &[String]) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in rd {
        let Ok(entry) = entry else {
            return false;
        };
        let p = entry.path();
        if p.is_dir() {
            if !dir_rs_tree_is_flag_clean(&p, tokens) {
                return false;
            }
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            let Ok(txt) = std::fs::read_to_string(&p) else {
                return false;
            };
            let cleaned: String = txt
                .chars()
                .filter(|&c| {
                    !matches!(
                        c,
                        '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}' | '\u{00AD}' | '\u{2060}'
                    )
                })
                .map(|c| c.to_ascii_lowercase())
                .collect();
            if tokens.iter().any(|tok| cleaned.contains(tok.as_str())) {
                return false;
            }
        }
    }
    true
}

fn stamp_tree_is_flag_clean(root: &Path) -> bool {
    let tokens = all_protected_flag_tokens();
    !tokens.is_empty()
        && dir_rs_tree_is_flag_clean(&root.join("crates/fpline-stamp/src"), &tokens)
        && dir_rs_tree_is_flag_clean(&root.join("crates/fpline-stamp/tests"), &tokens)
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd091_stamp_p700.sh"]
fn bd091_probe_stamp_p700() {
    let log_path =
        PathBuf::from(std::env::var("FPLINE_BD091_LOG_PATH").expect("FPLINE_BD091_LOG_PATH"));
    let run_id = std::env::var("FPLINE_BD091_RUN_ID").expect("FPLINE_BD091_RUN_ID");
    let ts = std::env::var("FPLINE_BD091_TS").expect("FPLINE_BD091_TS");
    let root = repo_root();
    let work = fresh_scratch("e2e");
    let mut cas = CasStore::open(work.join("cas")).expect("open CAS");

    let map_sha = sha256_bytes(SHARED_MAP_TOML.as_bytes());
    let map = ConceptMap::load(SHARED_MAP_TOML, map_sha).expect("load concept map");
    let lint = WordingLint::load(WORDING_TOML).expect("load wording lint");
    let flib = Bd091FaultLib::new();
    let lib_dig = format!("blake3:{}", flib.library_digest().to_hex());

    let mut base_inputs = BTreeMap::from([
        ("commit".into(), b3(b"bd091.stamp_p700.commit")),
        ("concept_map".into(), b3(SHARED_MAP_TOML.as_bytes())),
        ("fixtures".into(), b3(KEYSTONE_TOML.as_bytes())),
        ("mutation_library".into(), lib_dig.clone()),
        ("registry".into(), b3(include_bytes!("../../../registries/flags.toml"))),
        ("stack_lock".into(), b3(include_bytes!("../../../franken-stack.lock"))),
        ("wording_registry".into(), b3(WORDING_TOML.as_bytes())),
        ("wording_smoke".into(), b3(WORDING_SMOKE_TOML.as_bytes())),
    ]);
    let xtask_opt = std::env::var("FPLINE_BD091_XTASK_BIN")
        .ok()
        .filter(|s| !s.is_empty());
    if let Some(ref xp) = xtask_opt {
        base_inputs.insert("bin:xtask".into(), hash_binary_file(Path::new(xp)).unwrap());
    }
    let runner = RunnerManifest {
        operator: "owner".into(),
        model_family: "gemini".into(),
        odr: "odr_open_001_b_20261202_01".into(),
    };
    let lane = format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS);
    let mut log = TestLog::start(
        &ts,
        &run_id,
        "BD-091",
        base_inputs,
        "local-worker",
        &lane,
        "m0",
        &b3(include_bytes!("../schema/testlog-1.json")),
        &runner,
        Some(0),
    )
    .expect("start BD-091 log");

    let mut vt = 1u64;
    let parsed = profile::parse(KEYSTONE_TOML).unwrap();
    let Value::Array(years) = parsed.get("year").unwrap() else {
        panic!("missing year array");
    };
    let mut rendered_years = 0u64;
    let mut minor_2025 = [0i128; 7];
    for yv in years {
        let Value::Table(t) = yv else { panic!("year table") };
        let year = i32::try_from(req_i128(t, "year")).unwrap();
        let minor = [
            req_i128(t, "l1_om"),
            req_i128(t, "l2_depr"),
            req_i128(t, "l3_afudc_depr"),
            req_i128(t, "l4_def_earn"),
            req_i128(t, "l7c_return"),
            req_i128(t, "l8_tax"),
            req_i128(t, "l9_total_cos"),
        ];
        if year == 2025 {
            minor_2025 = minor;
        }
        let (rules, sels, disc) = build_fixture("C001060", year, minor);
        let spec = spec_for(year, &map);
        let d = render_form6_p700(&RenderRequest {
            spec: Some(&spec),
            concept_map: &map,
            rules: &rules,
            selections: &sels,
            sender: &Label::public(),
            view_context: &disc.ctx(),
            audience: Audience::Internal,
            assurance: AssuranceGuard::m0_default(),
            wording_lint: &lint,
            extra: CrossScheduleInputs {
                line10_revenue: Some(Money::new(Ccy::Usd, req_i128(t, "l10_revenue"))),
                line11_barrels: Some(req_i128(t, "l11_barrels")),
                line12_barrel_miles: Some(req_i128(t, "l12_barrel_miles")),
                pages_600_barrels: Some(req_i128(t, "p600_barrels")),
                pages_601_barrel_miles: Some(req_i128(t, "p601_barrel_miles")),
                cer_annual_barrels: Some(req_i128(t, "cer_barrels")),
                ..CrossScheduleInputs::default()
            },
        })
        .expect("render year");
        let obs_l9 = d.computed_total_cos.map_or(0, Money::minor);
        let ok = obs_l9 == minor[6]
            && d.cos_residual == Some(Money::new(Ccy::Usd, 0))
            && d.watermark == DRAFT_WATERMARK
            && d.gaps.is_empty()
            && d.diffs.is_empty()
            && !d.edit_checks.is_empty()
            && d.edit_checks.iter().all(|e| e.outcome == EditCheckOutcome::Pass)
            && d.assurance.disposition == AssuranceDisposition::ScreenOnly
            && d.flags.entries().len() == 10
            && d.flags.entries().iter().all(|(_, hf)| !hf.value());
        rendered_years += 1;
        let obs_val = if ok || obs_l9 != minor[6] {
            TypedValue::exact(obs_l9, 2, "money", "USD")
        } else {
            TypedValue::Str(format!(
                "invariant_failed:gaps={},diffs={},checks_ok={}",
                d.gaps.len(),
                d.diffs.len(),
                d.edit_checks.iter().all(|e| e.outcome == EditCheckOutcome::Pass)
            ))
        };
        log.push_step(StepInput {
            ts: ts.clone(),
            gate: None,
            stage: None,
            step: format!("render.c001060.{year}"),
            seed: Seed::Fixture(format!("keystone_p700_{year}")),
            inputs: BTreeMap::new(),
            expected: Some((
                TypedValue::exact(minor[6], 2, "money", "USD"),
                format!("fixture:keystone_p700_2021_2025.toml#{year}"),
            )),
            observed: Some(obs_val),
            cmp: "eq".into(),
            tolerance_id: None,
            verdict: if ok { "PASS" } else { "FAIL" }.into(),
            decision: "measured".into(),
            reason: (!ok).then(|| "p700_rerender_mismatch".into()),
            refusal: None,
            fault: None,
            exec: None,
            vt_ns: Some(vt),
            elapsed_ms: "0.2".into(),
        })
        .unwrap();
        vt += 1;
    }

    // render.diff.l8: explicit line-8 amount difference listed with locator, never auto-corrected.
    let (rules25, sels25, disc25) = build_fixture("C001060", 2025, minor_2025);
    let spec25 = spec_for(2025, &map);
    let mut exp_amts = BTreeMap::new();
    exp_amts.insert("8".into(), Money::new(Ccy::Usd, minor_2025[5] + 250));
    let diff_draft = render_form6_p700(&RenderRequest {
        spec: Some(&spec25),
        concept_map: &map,
        rules: &rules25,
        selections: &sels25,
        sender: &Label::public(),
        view_context: &disc25.ctx(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs {
            expected_amounts: exp_amts,
            ..CrossScheduleInputs::default()
        },
    })
    .unwrap();
    let diff_ok = diff_draft.diffs.len() == 1
        && diff_draft.diffs[0].line == "8"
        && diff_draft.diffs[0].field == "amount"
        && diff_draft.pages[0].lines[5].amount == Some(Money::new(Ccy::Usd, minor_2025[5]));
    log.push_step(StepInput {
        ts: ts.clone(),
        gate: None,
        stage: None,
        step: "render.diff.l8".into(),
        seed: Seed::Fixture("keystone_p700_2025_diff_l8".into()),
        inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-091".into())),
        observed: Some(TypedValue::Bool(diff_ok)),
        cmp: "eq".into(),
        tolerance_id: None,
        verdict: if diff_ok { "PASS" } else { "FAIL" }.into(),
        decision: "measured".into(),
        reason: (!diff_ok).then(|| "diff_l8_not_recorded".into()),
        refusal: None,
        fault: None,
        exec: None,
        vt_ns: Some(vt),
        elapsed_ms: "0.1".into(),
    })
    .unwrap();
    vt += 1;

    // §28.10 guard steps (`guard.*`).
    let pass_f = GateRecordCitation::cited("KA-FILE-01", "gtr_f_pass", GateRecordState::Pass).unwrap();
    let fail_f = GateRecordCitation::cited("KA-FILE-01", "gtr_f_fail", GateRecordState::Fail).unwrap();
    let pass_r = GateRecordCitation::cited("KA-RB-05", "gtr_r_pass", GateRecordState::Pass).unwrap();
    let pass_t = GateRecordCitation::cited("GATE-TRF-01", "gtr_t_pass", GateRecordState::Pass).unwrap();
    for (st_name, guard, exp_disp) in [
        ("guard.m0_pending", AssuranceGuard::m0_default(), "screen-only"),
        (
            "guard.renderer_fail_oracle_pass",
            AssuranceGuard::evaluate(fail_f, pass_r.clone(), pass_t.clone()),
            "screen-only",
        ),
        (
            "guard.all_pass_assured",
            AssuranceGuard::evaluate(pass_f, pass_r, pass_t),
            "assured",
        ),
    ] {
        let obs = guard.disposition.as_str();
        let ok = obs == exp_disp;
        log.push_step(StepInput {
            ts: ts.clone(),
            gate: None,
            stage: None,
            step: st_name.into(),
            seed: Seed::None,
            inputs: BTreeMap::new(),
            expected: Some((
                TypedValue::Enum {
                    of: "assurance_disposition".into(),
                    v: exp_disp.into(),
                },
                "spec:BD-091".into(),
            )),
            observed: Some(TypedValue::Enum {
                of: "assurance_disposition".into(),
                v: obs.into(),
            }),
            cmp: "eq".into(),
            tolerance_id: None,
            verdict: if ok { "PASS" } else { "FAIL" }.into(),
            decision: "measured".into(),
            reason: (!ok).then(|| "assurance_guard_mismatch".into()),
            refusal: None,
            fault: None,
            exec: None,
            vt_ns: Some(vt),
            elapsed_ms: "0.1".into(),
        })
        .unwrap();
        vt += 1;
    }

    // GATE-FILE-04: flags.static (recursive dynamic src+tests scan incl. retired aliases +
    // live `xtask check-flags --live` when binary present; honest gate=None if xtask absent).
    let src_clean = stamp_tree_is_flag_clean(&root) && hard_false_flag_names().len() == 10;
    let (flags_ok, flags_exec, flags_refusal, flags_elapsed) = if let Some(ref xp) = xtask_opt {
        let cap = run_binary(
            "xtask",
            Path::new(xp),
            &["check-flags", "--live"],
            &BTreeMap::from([("TZ".into(), "UTC".into())]),
            false,
            None,
            Some(&root),
        )
        .expect("run xtask check-flags --live");
        (src_clean && cap.record.exit == Some(0), Some(cap.record), cap.refusal, cap.elapsed_ms)
    } else {
        (src_clean, None, None, "0.2".into())
    };
    log.push_step(StepInput {
        ts: ts.clone(),
        gate: xtask_opt.as_ref().map(|_| "GATE-FILE-04".into()),
        stage: None,
        step: "flags.static".into(),
        seed: Seed::None,
        inputs: BTreeMap::new(),
        expected: Some((
            TypedValue::Bool(true),
            if xtask_opt.is_some() { "gate_row:GATE-FILE-04" } else { "spec:BD-091" }.into(),
        )),
        observed: Some(TypedValue::Bool(flags_ok)),
        cmp: "eq".into(),
        tolerance_id: None,
        verdict: if flags_ok { "PASS" } else { "FAIL" }.into(),
        decision: if flags_ok { "accepted" } else { "refused" }.into(),
        reason: (!flags_ok).then(|| "gate_file_04_failed".into()),
        refusal: flags_refusal,
        fault: None,
        exec: flags_exec,
        vt_ns: Some(vt),
        elapsed_ms: flags_elapsed,
    })
    .unwrap();
    vt += 1;

    // Wording smoke subset (22 sentences = 11 pairs incl. W-009; gate=None honestly because
    // full 300-pair independent GATE-FILE-05 / GATE-WORD-01 corpus awaits BD-264).
    let smoke_root = profile::parse(WORDING_SMOKE_TOML).unwrap();
    let corpus_status = match smoke_root.get("corpus_status") {
        Some(Value::Str(s)) => s.clone(),
        _ => "m0_smoke_subset_pending_bd264".into(),
    };
    let Value::Array(s_rows) = smoke_root.get("sentence").unwrap() else {
        panic!("missing sentence array");
    };
    let mut w_total = 0u64;
    let mut w_pass = 0u64;
    let mut w_fail = 0u64;
    let mut w_fn = 0u64;
    let mut w_fp = 0u64;
    let mut first_banned = String::new();
    for sv in s_rows {
        let Value::Table(st) = sv else { panic!("sentence table") };
        let banned = matches!(st.get("banned"), Some(Value::Bool(true)));
        let Value::Str(text) = st.get("text").unwrap() else { panic!("text str") };
        if banned && first_banned.is_empty() {
            first_banned = text.clone();
        }
        let v = lint.check_text(RenderContext::FilingDraft, text);
        w_total += 1;
        if banned {
            if !v.passed { w_pass += 1; } else { w_fail += 1; w_fn += 1; }
        } else if v.passed {
            w_pass += 1;
        } else {
            w_fail += 1;
            w_fp += 1;
        }
    }
    let w_ok = w_total == 22 && w_fn == 0 && w_fp == 0;
    log.push_step(StepInput {
        ts: ts.clone(),
        gate: None,
        stage: None,
        step: "wording.stamp_subset".into(),
        seed: Seed::Fixture("wording_smoke_subset_v1".into()),
        inputs: BTreeMap::new(),
        expected: Some((
            TypedValue::Counts { n: 22, pass: 22, fail: 0, not_run: 0 },
            "fixture:fixtures/stamp/wording_smoke_subset.toml".into(),
        )),
        observed: Some(TypedValue::Counts { n: w_total, pass: w_pass, fail: w_fail, not_run: 0 }),
        cmp: "eq".into(),
        tolerance_id: None,
        verdict: if w_ok { "PASS" } else { "FAIL" }.into(),
        decision: "measured".into(),
        reason: (!w_ok).then(|| "wording_smoke_subset_failed".into()),
        refusal: None,
        fault: None,
        exec: None,
        vt_ns: Some(vt),
        elapsed_ms: "0.4".into(),
    })
    .unwrap();
    vt += 1;

    // 4 injected faults (`render.fault.<class>`), using dynamically loaded flag name (zero literals!).
    let target_flag = hard_false_flag_names()[2].clone();
    let mut f_flag = DraftFlags::refuse_flag_assertion(&target_flag)
        .err()
        .is_some_and(|e| e.refusal_code() == Some(307));
    if let Some(ref xp) = xtask_opt {
        // Stage a self-contained `--root` inside `work` so `resolve_contained_path(root, crate_dir)`
        // scans `seeded/src/lib.rs` instead of failing path-containment before reading the file!
        let seeded_root = work.join("seeded_flag_root");
        let seeded_regs = seeded_root.join("registries");
        let seeded_dir = seeded_root.join("crates/fpline-stamp");
        let seeded_src = seeded_dir.join("src");
        std::fs::create_dir_all(&seeded_regs).expect("create seeded registries dir");
        std::fs::create_dir_all(&seeded_src).expect("create seeded flag crate dir");
        std::fs::write(seeded_regs.join("flags.toml"), FLAGS_TOML).expect("write seeded flags.toml");
        std::fs::copy(
            root.join("registries/build_profiles.toml"),
            seeded_regs.join("build_profiles.toml"),
        )
        .expect("copy build_profiles.toml");
        std::fs::write(
            seeded_dir.join("Cargo.toml"),
            "[package]\nname = \"fpline-stamp\"\nversion = \"0.1.0\"\n",
        )
        .expect("write seeded Cargo.toml");
        std::fs::write(
            seeded_src.join("lib.rs"),
            format!("pub fn seeded() -> bool {{ let {target_flag} = true; {target_flag} }}\n"),
        )
        .expect("write seeded flag crate source");
        let crate_arg = format!("fpline-stamp={}", seeded_dir.display());
        let neg = Command::new(xp)
            .args([
                "check-flags",
                "--root",
                &seeded_root.to_string_lossy(),
                "--crate-dir",
                &crate_arg,
                "--json",
            ])
            .current_dir(&seeded_root)
            .output()
            .expect("run seeded xtask check-flags negative");
        fn val_contains_str(v: &fpline_formats::testlog::Value, needle: &str) -> bool {
            match v {
                fpline_formats::testlog::Value::String(s) => s.contains(needle),
                fpline_formats::testlog::Value::Array(xs) => xs.iter().any(|x| val_contains_str(x, needle)),
                fpline_formats::testlog::Value::Object(kvs) => kvs.iter().any(|(_, x)| val_contains_str(x, needle)),
                _ => false,
            }
        }
        let json_has_violation = fpline_formats::testlog::parse_source_json(&neg.stdout)
            .ok()
            .and_then(|v| {
                v.get("violations").and_then(|arr| match arr {
                    fpline_formats::testlog::Value::Array(items) => {
                        Some(items.iter().any(|it| val_contains_str(it, target_flag.as_str())))
                    }
                    _ => None,
                })
            })
            .unwrap_or(false);
        f_flag &= neg.status.code() == Some(1) && json_has_violation;
    }

    let mut plugs = BTreeMap::new();
    plugs.insert("9".into(), Money::new(Ccy::Usd, minor_2025[6]));
    let f_plug = render_form6_p700(&RenderRequest {
        spec: Some(&spec25),
        concept_map: &map,
        rules: &rules25,
        selections: &sels25,
        sender: &Label::public(),
        view_context: &disc25.ctx(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs {
            plug_overrides: plugs,
            ..CrossScheduleInputs::default()
        },
    })
    .err()
    .is_some_and(|e| e.refusal_code() == Some(107));

    let mut exp_concepts = BTreeMap::new();
    exp_concepts.insert("8".into(), "{http://example.invalid/ferc}MutatedLine8Concept".into());
    let f_cmap = render_form6_p700(&RenderRequest {
        spec: Some(&spec25),
        concept_map: &map,
        rules: &rules25,
        selections: &sels25,
        sender: &Label::public(),
        view_context: &disc25.ctx(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs {
            expected_concepts: exp_concepts,
            ..CrossScheduleInputs::default()
        },
    })
    .is_ok_and(|d| d.diffs.iter().any(|x| x.line == "8" && x.field == "concept"));

    let f_word = render_form6_p700(&RenderRequest {
        spec: Some(&spec25),
        concept_map: &map,
        rules: &rules25,
        selections: &sels25,
        sender: &Label::public(),
        view_context: &disc25.ctx(),
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs {
            notes: vec![TextSegment::Authored(first_banned)],
            ..CrossScheduleInputs::default()
        },
    })
    .err()
    .is_some_and(|e| e.refusal_code() == Some(307));

    let mut faults_caught = 0u64;
    for (cls, ctrl, caught, ref_opt) in [
        ("flag_assertion", "gate_file_04_and_ref_307", f_flag, Some(("FPLINE-REF-307", "FlagAssertion"))),
        ("plugged_line_9", "inv_file_03_gap_check_ref_107", f_plug, Some(("FPLINE-REF-107", "PlugAttempt"))),
        ("concept_map_line8_drift", "inv_file_04_rerender_diff", f_cmap, None),
        ("banned_wording", "gate_file_05_wording_lint_ref_307", f_word, Some(("FPLINE-REF-307", "FlagAssertion"))),
    ] {
        if caught {
            faults_caught += 1;
        }
        log.push_step(StepInput {
            ts: ts.clone(),
            gate: None,
            stage: None,
            step: format!("render.fault.{cls}"),
            seed: Seed::Fixture(format!("bd091_fault_{cls}")),
            inputs: BTreeMap::new(),
            expected: Some((TypedValue::Bool(true), "spec:BD-091".into())),
            observed: Some(TypedValue::Bool(caught)),
            cmp: "eq".into(),
            tolerance_id: None,
            verdict: if caught { "PASS" } else { "FAIL" }.into(),
            decision: if caught { "caught" } else { "missed" }.into(),
            reason: (!caught).then(|| "stamp_fault_missed".into()),
            refusal: if caught { ref_opt.map(|(c, t)| (c.into(), t.into())) } else { None },
            fault: Some((cls.into(), lib_dig.clone(), 0, if caught { ctrl } else { "missed" }.into())),
            exec: None,
            vt_ns: Some(vt),
            elapsed_ms: "0.1".into(),
        })
        .unwrap();
        vt += 1;
    }

    let mut ctx = ValidationContext {
        fault_library: Some(&flib),
        ..ValidationContext::default()
    };
    let (bytes, rcpt) = log
        .finish(&ts, Some("6"), None, "tests/e2e/bd091_stamp_p700.sh", &mut cas, &ctx)
        .expect("finish BD-091 log");
    let rep = validate_log_bytes(&bytes, &mut ctx);
    let end_verdict = if rcpt.crash_pack.is_some() { "FAIL" } else { "PASS" };
    std::fs::write(&log_path, &bytes).expect("write BD-091 log");
    println!(
        "FPLINE_BD091_SUMMARY:{{\"lane\":\"{}\",\"rendered_years\":{},\"concept_map_sha256\":\"{}\",\"corpus_status\":\"{}\",\"wording_total\":{},\"wording_fn\":{},\"wording_fp\":{},\"faults_caught\":{},\"xtask_check_flags_ran\":{},\"rust_validator_ok\":{},\"log_digest\":\"{}\",\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\",\"verdict\":\"{}\"}}",
        lane,
        rendered_years,
        map.sha256_hex(),
        corpus_status,
        w_total,
        w_fn,
        w_fp,
        faults_caught,
        xtask_opt.is_some(),
        rep.valid,
        rcpt.log_digest,
        rcpt.raw_log_digest,
        rcpt.trace_digest,
        end_verdict
    );
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn e2e_bd_091_stamp_p700() {
    let root = repo_root();
    let self_exe = std::env::current_exe().expect("current_exe");
    let work = fresh_scratch("wrapper");
    let out_path = work.join("bd091_stamp_p700.ndjson");
    let mut cmd = Command::new("bash");
    cmd.arg(root.join("tests/e2e/bd091_stamp_p700.sh"))
        .arg(&out_path)
        .env("FPLINE_BD091_PROBE_BIN", &self_exe);
    if let Some(xb) = discover_xtask() {
        cmd.env("FPLINE_XTASK_BIN", xb);
    }
    let output = cmd.output().expect("spawn bd091_stamp_p700.sh");
    assert!(
        output.status.success(),
        "bd091_stamp_p700.sh failed (rc={:?})\nstdout: {}\nstderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(out_path.is_file());
    let _ = std::fs::remove_dir_all(&work);
}
