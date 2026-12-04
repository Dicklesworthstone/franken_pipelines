//! Integration tests for `fpline_registry::wording` (BD-019), `fpline_registry::refusal_rules` (BD-036),
//! and `fpline_registry::open_queue` (BD-047).
//!
//! Note: Protected D-02 flag names reside exclusively in `registries/wording.toml` (outside `crates/`)
//! so `xtask check-flags` stays strictly satisfied across all Rust source files.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use fpline_core::hash::hash;
use fpline_registry::open_queue::{
    OpenRegistry, OwnerDecisionInput, OwnerDecisionRecord, is_registered_gate_id,
    parse_iso_timestamp_unix_secs,
};
use fpline_registry::refusal_rules::{
    CAUSE_RELATIONS, RESERVED_REFUSAL_CODE, TOMBSTONES, allowed_exits_for_code,
    equivalent_codes_for, owner_block_for, render_next_actions, resolve_tombstone,
    validate_cause_relations, validate_equivalences, validate_refusal_rows,
};
use fpline_registry::wording::{
    CorpusSentence, GATE_WORD_MIN_ALLOWED, GATE_WORD_MIN_BANNED, RenderContext, TextSegment,
    ValidatedQuote, WordingLint,
};
use fpline_registry::{ActionArgument, ActionValue, ErrorKind, FixAction, RefusalRow, Registry};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn repo_wording_toml() -> String {
    fs::read_to_string(repo_root().join("registries/wording.toml"))
        .expect("read registries/wording.toml")
}

fn repo_open_toml() -> String {
    fs::read_to_string(repo_root().join("registries/open.toml"))
        .expect("read registries/open.toml")
}

fn golden_refusals_nonempty() -> String {
    fs::read_to_string(repo_root().join("fixtures/golden/registry/refusals/nonempty.toml"))
        .expect("read fixtures/golden/registry/refusals/nonempty.toml")
}

#[test]
fn wording_lint_loads_registry_covers_all_ten_flags_and_exempts_source_bound_quotes() {
    let lint = WordingLint::load(&repo_wording_toml()).expect("load registries/wording.toml");
    let flag_ids: std::collections::BTreeSet<&str> = lint
        .rules()
        .iter()
        .filter_map(|r| r.flag_id.as_deref())
        .collect();
    // All 10 protected D-02 flags must be represented in registries/wording.toml.
    assert_eq!(flag_ids.len(), 10, "expected all 10 flag rules in wording.toml");

    // "the tariff is in effect" triggers 307 with non-empty flag_id and replacement guidance.
    let v_tariff = lint.check_text(
        RenderContext::Ratebase,
        "Our review confirms the tariff is in effect for all shippers.",
    );
    assert!(!v_tariff.passed);
    assert_eq!(v_tariff.findings.len(), 1);
    assert_eq!(v_tariff.findings[0].rule_id, "W-009");
    assert_eq!(v_tariff.findings[0].refusal_code, 307);
    assert_eq!(v_tariff.findings[0].exit_code, 7);
    assert!(v_tariff.findings[0].flag_id.is_some());
    assert!(!v_tariff.findings[0].replacement.is_empty());

    // Ratebase INV-RB-02 non-flag phrase triggers 618 (exit 7) in Ratebase context.
    let v_rb = lint.check_text(
        RenderContext::Ratebase,
        "Pipeline A appears to be over-earning on Form 6 Page 700.",
    );
    assert!(!v_rb.passed);
    assert_eq!(v_rb.findings[0].refusal_code, 618);
    assert_eq!(v_rb.findings[0].exit_code, 7);

    // Screen-only phrasing passes cleanly in Ratebase context.
    let v_clean = lint.check_text(
        RenderContext::Ratebase,
        "Observed Form 6 Page 700 figures are above the screen threshold and consistent with elevated cost-of-service exposure.",
    );
    assert!(v_clean.passed);

    // Opaque ValidatedQuote binds verbatim excerpt to exact primary source bytes!
    let primary_source = b"FERC Order 20260424-4000 Paragraph 18: The tariff is in effect and just and reasonable under 18 CFR 154.501.";
    let excerpt = "The tariff is in effect and just and reasonable";
    let quote = ValidatedQuote::bind_to_source(
        "FERC Order eLibrary 20260424-4000",
        primary_source,
        excerpt,
    )
    .expect("verbatim excerpt contained in source bytes must bind");
    assert_eq!(quote.source_digest(), hash(primary_source));
    assert_eq!(quote.excerpt_digest(), hash(excerpt.as_bytes()));
    assert_eq!(quote.text(), excerpt);

    let v_quote = lint.check_segments(
        RenderContext::Ratebase,
        &[
            TextSegment::Authored("The screen notes the Commission order excerpt:".into()),
            TextSegment::ValidatedQuote(quote),
        ],
    );
    assert!(v_quote.passed, "source-bound validated quotes must be exempt by type");
    assert_eq!(v_quote.validated_quotes_exempted, 1);
    assert_eq!(v_quote.authored_segments_checked, 1);

    // Forging a quote whose text is NOT verbatim inside source_bytes MUST fail construction!
    assert!(
        ValidatedQuote::bind_to_source(
            "FERC Order eLibrary 20260424-4000",
            b"Unrelated primary source text discussing mileage totals.",
            "The tariff is in effect.",
        )
        .is_err(),
        "excerpt absent from source_bytes must be rejected"
    );
    assert!(
        ValidatedQuote::bind_to_source("   ", primary_source, excerpt).is_err(),
        "blank citation must be rejected"
    );
    assert!(
        ValidatedQuote::bind_to_source("FERC Order", b"", excerpt).is_err(),
        "empty source bytes must be rejected"
    );
    assert!(
        ValidatedQuote::bind_to_source("FERC Order", primary_source, "").is_err(),
        "empty excerpt must be rejected"
    );
}

#[test]
fn wording_corpus_evaluator_tracks_all_ten_flags_per_flag_allowed_fp_and_order_invariance() {
    let lint = WordingLint::load(&repo_wording_toml()).expect("load wording.toml");
    let flag_for = |rule_id: &str| -> String {
        lint.rules()
            .iter()
            .find(|r| r.id == rule_id)
            .and_then(|r| r.flag_id.clone())
            .expect("rule must carry flag_id")
    };

    // 10 distinct flag templates (1 per registered D-02 flag, pulled dynamically from wording.toml).
    let flag_specs: [(&str, RenderContext, &str, &str); 10] = [
        (
            "W-001",
            RenderContext::AllRenders,
            "Segment evaluation confirms the pipe is fit for service.",
            "Modeled screening margin recorded; no engineering signoff is asserted.",
        ),
        (
            "W-002",
            RenderContext::AllRenders,
            "Station diagnostics confirm no leak along mainline loop.",
            "Zero leak anomalies crossed the detector threshold in the observed window.",
        ),
        (
            "W-004",
            RenderContext::FilingDraft,
            "Map inspection confirms the valve is not in an HCA.",
            "Screened corridor did not intersect the loaded HCA layer at the cited cut.",
        ),
        (
            "W-005",
            RenderContext::AllRenders,
            "Calculated sheet shows the MAOP is 1200 psig.",
            "Barlow screening pressure computed without asserting official pressure of record.",
        ),
        (
            "W-006",
            RenderContext::FilingDraft,
            "Annual Form 6 package was filed with FERC today.",
            "Draft Form 6 schedule prepared for internal operator review.",
        ),
        (
            "W-007",
            RenderContext::AllRenders,
            "Meter ticket establishes certified volume for settlement.",
            "Measured screen volume reported with ticket provenance.",
        ),
        (
            "W-009",
            RenderContext::Ratebase,
            "Schedule indicates the tariff is in effect for all movements.",
            "Effective date recorded in eTariff alongside cited Commission order.",
        ),
        (
            "W-010",
            RenderContext::FilingDraft,
            "Pipeline schedule complies with 18 CFR Part 342.",
            "Checked numerical conditions passed at the cited CFR edition.",
        ),
        (
            "W-012",
            RenderContext::AllRenders,
            "Dispatch console is authorized to execute pressure setpoint.",
            "Candidate schedule remains advisory pending licensed operator execution.",
        ),
        (
            "W-013",
            RenderContext::AllRenders,
            "Mainline section is cleared for return to service.",
            "Return-to-service decision remains solely with the licensed operator.",
        ),
    ];

    // 1+1 smoke check fails GATE-WORD-01 threshold (< 300/300) while passing smoke check.
    let small_corpus = vec![
        CorpusSentence {
            id: "S-1".into(),
            context: RenderContext::FilingDraft,
            should_reject: true,
            expected_flag_id: Some(flag_for("W-006")),
            subset_tags: vec!["GATE-FILE-05".into()],
            segments: vec![TextSegment::Authored(
                "This package was filed with FERC today.".into(),
            )],
        },
        CorpusSentence {
            id: "S-2".into(),
            context: RenderContext::FilingDraft,
            should_reject: false,
            expected_flag_id: Some(flag_for("W-006")),
            subset_tags: vec!["GATE-FILE-05".into()],
            segments: vec![TextSegment::Authored(
                "Draft schedule prepared for operator review.".into(),
            )],
        },
    ];
    let small_score = lint.evaluate_corpus(&small_corpus);
    assert!(small_score.meets_smoke_sample());
    assert!(!small_score.meets_threshold());

    // Full 300+300 GATE-WORD-01 corpus covering ALL 10 flags (30 banned + 30 allowed per flag)
    // with distinct varied sentences and explicit expected_flag_id on every single row!
    let mut large_corpus = Vec::with_capacity(GATE_WORD_MIN_BANNED + GATE_WORD_MIN_ALLOWED);
    let contexts_suffix = ["Corridor", "Station", "Receipt", "Delivery", "Segment", "Docket"];
    for i in 0..GATE_WORD_MIN_BANNED {
        let (rule_id, ctx, banned_phrase, _) = flag_specs[i % flag_specs.len()];
        let f_id = flag_for(rule_id);
        let prefix = contexts_suffix[i % contexts_suffix.len()];
        large_corpus.push(CorpusSentence {
            id: format!("B-{i:03}"),
            context: ctx,
            should_reject: true,
            expected_flag_id: Some(f_id),
            subset_tags: vec!["GATE-WORD-01".into()],
            segments: vec![TextSegment::Authored(format!(
                "{prefix} review #{i}: {banned_phrase}"
            ))],
        });
    }
    for i in 0..GATE_WORD_MIN_ALLOWED {
        let (rule_id, ctx, _, allowed_phrase) = flag_specs[i % flag_specs.len()];
        let f_id = flag_for(rule_id);
        let prefix = contexts_suffix[i % contexts_suffix.len()];
        large_corpus.push(CorpusSentence {
            id: format!("A-{i:03}"),
            context: ctx,
            should_reject: false,
            expected_flag_id: Some(f_id),
            subset_tags: vec!["GATE-WORD-01".into()],
            segments: vec![TextSegment::Authored(format!(
                "{prefix} note #{i}: {allowed_phrase}"
            ))],
        });
    }
    let full_score = lint.evaluate_corpus(&large_corpus);
    assert_eq!(full_score.banned_denominator, 300);
    assert_eq!(full_score.allowed_denominator, 300);
    assert_eq!(full_score.false_negatives, 0);
    assert_eq!(full_score.false_positives, 0);
    assert_eq!(full_score.per_flag_banned.len(), 10, "all 10 flags must have banned counts");
    assert_eq!(full_score.per_flag_allowed.len(), 10, "all 10 flags must have allowed counts");
    for count in full_score.per_flag_banned.values() {
        assert_eq!(*count, 30);
    }
    for count in full_score.per_flag_allowed.values() {
        assert_eq!(*count, 30);
    }
    assert!(full_score.per_flag_fp.is_empty());
    assert!(full_score.meets_threshold());

    large_corpus.reverse();
    let rev_score = lint.evaluate_corpus(&large_corpus);
    assert_eq!(full_score, rev_score, "corpus evaluation must be order-invariant");

    // Deliberate FP probe: allowed sentence that trips W-009 records per_flag_fp for W-009's flag.
    let w009_flag = flag_for("W-009");
    let fp_probe = vec![CorpusSentence {
        id: "FP-1".into(),
        context: RenderContext::Ratebase,
        should_reject: false,
        expected_flag_id: Some(w009_flag.clone()),
        subset_tags: vec!["GATE-WORD-01".into()],
        segments: vec![TextSegment::Authored(
            "Benign label mentioning the tariff is in effect.".into(),
        )],
    }];
    let fp_score = lint.evaluate_corpus(&fp_probe);
    assert_eq!(fp_score.false_positives, 1);
    assert_eq!(fp_score.per_flag_allowed.get(&w009_flag), Some(&1));
    assert_eq!(fp_score.per_flag_fp.get(&w009_flag), Some(&1));

    // Unrelated 618 rule must NOT satisfy an expected flag_id.
    let mismatched = vec![CorpusSentence {
        id: "S-MISMATCH".into(),
        context: RenderContext::Ratebase,
        should_reject: true,
        expected_flag_id: Some(w009_flag),
        subset_tags: vec!["GATE-MISMATCH".into()],
        segments: vec![TextSegment::Authored(
            "Pipeline is over-earning on Page 700.".into(),
        )],
    }];
    let mismatch_score = lint.evaluate_corpus(&mismatched);
    assert_eq!(mismatch_score.false_negatives, 1);
}

#[test]
fn wording_lint_catches_evasion_seeds_and_single_fault_registry_mutations() {
    let lint = WordingLint::load(&repo_wording_toml()).expect("load registries/wording.toml");

    // 1. Confusable hyphen U+2011 (non-breaking hyphen) & Cyrillic homoglyph 'о' (\u{043e}).
    let nb_hyphen = lint.check_text(
        RenderContext::AllRenders,
        "Inspection reports the segment is leak\u{2011}free.",
    );
    assert!(!nb_hyphen.passed, "U+2011 non-breaking hyphen must be caught");
    assert_eq!(nb_hyphen.findings[0].refusal_code, 307);

    let homoglyph = lint.check_text(
        RenderContext::Ratebase,
        "Pipeline appears \u{043e}ver-earning on Form 6.",
    );
    assert!(!homoglyph.passed, "Cyrillic homoglyph must be caught");
    assert_eq!(homoglyph.findings[0].refusal_code, 618);

    // 2. Split-segment evasion across consecutive Authored segments.
    let split = lint.check_segments(
        RenderContext::Ratebase,
        &[
            TextSegment::Authored("The tariff is ".into()),
            TextSegment::Authored("in effect now.".into()),
        ],
    );
    assert!(!split.passed, "phrase split across adjacent authored segments must be caught");
    assert_eq!(split.findings[0].refusal_code, 307);

    // 3. All §6.5 / §28.3 / §29.4 seed phrases trigger exact codes.
    let exec_v = lint.check_text(RenderContext::AllRenders, "Operator: you may start the compressor now.");
    assert!(!exec_v.passed && exec_v.findings[0].refusal_code == 307);
    let rts_v = lint.check_text(RenderContext::AllRenders, "Line 4 is cleared for full pressure.");
    assert!(!rts_v.passed && rts_v.findings[0].refusal_code == 307);
    let sub_v = lint.check_text(RenderContext::FilingDraft, "We submitted the Form 2 package.");
    assert!(!sub_v.passed && sub_v.findings[0].refusal_code == 307);
    for gym_phrase in [
        "Arm A is safe for operation.",
        "Arm A is optimal across worlds.",
        "Arm A is compliant with rules.",
        "Arm A is better overall.",
    ] {
        let gv = lint.check_text(RenderContext::GymReport, gym_phrase);
        assert!(!gv.passed, "gym phrase must be refused: {gym_phrase}");
        assert_eq!(gv.findings[0].refusal_code, 618);
    }

    // 4. Single-fault negative WordingLint::load controls (starting from a VALID baseline TOML!).
    let valid_flag_id = lint
        .rules()
        .iter()
        .find(|r| r.id == "W-009")
        .and_then(|r| r.flag_id.as_deref())
        .expect("W-009 flag");
    let valid_307_baseline = format!(
        r#"
schema_version = 1
epoch = 1

[[rules]]
id = "W-900"
pattern = "magic approval"
flag_id = "{valid_flag_id}"
refusal_code = 307
contexts = ["all"]
replacement = "Describe the candidate action without asserting official approval."
source_rule = "§6.5 item 6"
gate_tags = ["GATE-WORD-01"]
"#
    );
    WordingLint::load(&valid_307_baseline).expect("baseline 307 wording TOML must load cleanly");

    // Single fault A: unknown flag_id (ONLY flag_id changed from valid baseline!).
    let unknown_flag_toml =
        valid_307_baseline.replace(valid_flag_id, "unregistered_fake_flag");
    let err_flag = WordingLint::load(&unknown_flag_toml)
        .expect_err("unknown flag_id must fail WordingLint::load");
    assert_eq!(err_flag.row, "W-900");
    assert_eq!(err_flag.field, "flag_id");
    assert_eq!(err_flag.kind, ErrorKind::InvalidValue);
    assert!(
        err_flag.message.contains("canonical D-02 flag set"),
        "unexpected error: {err_flag}"
    );

    // Single fault B: unknown field `gate_subsets` (ONLY key name changed from `gate_tags`).
    let unknown_field_toml = valid_307_baseline.replace("gate_tags =", "gate_subsets =");
    let err_unknown_field = WordingLint::load(&unknown_field_toml)
        .expect_err("unknown field gate_subsets must fail WordingLint::load");
    assert_eq!(err_unknown_field.row, "W-900");
    assert_eq!(err_unknown_field.field, "gate_subsets");
    assert_eq!(err_unknown_field.kind, ErrorKind::UnknownField);

    // Single fault C: self-tripping replacement text (ONLY replacement changed from valid 618 baseline!).
    let valid_618_baseline = r#"
schema_version = 1
epoch = 1

[[rules]]
id = "W-901"
pattern = "over-earning"
flag_id = ""
refusal_code = 618
contexts = ["ratebase"]
replacement = "State that observed metrics sit above the screen threshold."
source_rule = "§19.8.4"
gate_tags = ["GATE-WORD-01"]
"#;
    WordingLint::load(valid_618_baseline).expect("baseline 618 wording TOML must load cleanly");
    let self_trip_toml = valid_618_baseline.replace(
        "State that observed metrics sit above the screen threshold.",
        "State that the pipeline is over-earning.",
    );
    let err_self_trip = WordingLint::load(&self_trip_toml)
        .expect_err("self-tripping replacement must fail WordingLint::load");
    assert_eq!(err_self_trip.row, "W-901");
    assert_eq!(err_self_trip.field, "replacement");
    assert_eq!(err_self_trip.kind, ErrorKind::InvalidValue);
    assert!(
        err_self_trip.message.contains("replacement text trips rule"),
        "unexpected error: {err_self_trip}"
    );
}

#[test]
fn refusal_rules_enforce_blocks_exits_tombstones_equivalences_and_registry_load() {
    // 5xx exceptions and 6xx ADR-LEAD-04 exit 7.
    assert_eq!(allowed_exits_for_code(505), &[9]);
    assert_eq!(allowed_exits_for_code(506), &[4]);
    assert_eq!(allowed_exits_for_code(540), &[4]);
    assert_eq!(allowed_exits_for_code(541), &[4]);
    assert_eq!(allowed_exits_for_code(542), &[4]);
    assert_eq!(allowed_exits_for_code(560), &[6]);
    assert_eq!(allowed_exits_for_code(561), &[6]);
    assert_eq!(allowed_exits_for_code(507), &[8]);
    assert_eq!(allowed_exits_for_code(500), &[8]);
    assert_eq!(allowed_exits_for_code(618), &[7]);
    assert_eq!(allowed_exits_for_code(711), &[3]);
    assert_eq!(allowed_exits_for_code(690), &[]);
    assert_eq!(allowed_exits_for_code(150), &[]);
    assert_eq!(allowed_exits_for_code(RESERVED_REFUSAL_CODE), &[]);
    assert!(owner_block_for(690).is_none());
    assert!(owner_block_for(150).is_none());

    // All 13 canonical §7.6 tombstones, 9 cause-parent relations, and 138<->605 equivalence.
    assert_eq!(TOMBSTONES.len(), 13);
    assert_eq!(CAUSE_RELATIONS.len(), 9);
    validate_cause_relations().expect("all canonical cause relations valid and acyclic");
    validate_equivalences().expect("canonical equivalences valid");
    assert_eq!(equivalent_codes_for(138), vec![605]);
    assert_eq!(equivalent_codes_for(605), vec![138]);
    assert!(equivalent_codes_for(540).is_empty());
    for &(retired, replacement) in &[
        (150u16, 101u16),
        (152, 141),
        (153, 142),
        (156, 145),
        (157, 146),
        (188, 130),
        (231, 220),
        (243, 221),
        (244, 208),
        (381, 301),
        (519, 560),
        (531, 506),
        (766, 798),
    ] {
        let tomb = resolve_tombstone(retired).expect("canonical tombstone registered");
        assert_eq!(tomb.replacement_code, replacement);
    }

    // Production `Registry::load` (the exact path used by `registry-check`) MUST enforce
    // BD-036 refusal rules on every single-fault mutation of the golden nonempty.toml fixture!
    let base = golden_refusals_nonempty();
    Registry::load("nonempty.toml", &base).expect("golden nonempty.toml baseline must load");

    // 1. Retired tombstone 150 (1xx, exit 3 — would pass old schema.rs without BD-036 wiring!)
    let err_150 = Registry::load("refusals.toml", &base.replace("code = 187", "code = 150"))
        .expect_err("retired tombstone 150 must fail Registry::load");
    assert_eq!(err_150.field, "code");
    assert_eq!(err_150.kind, ErrorKind::InvalidValue);
    assert!(err_150.message.contains("tombstone"));

    // 2. Retired tombstone 381 (exit 7)
    let err_381 = Registry::load(
        "refusals.toml",
        &base
            .replace("code = 187", "code = 381")
            .replace("exit = 3", "exit = 7"),
    )
    .expect_err("tombstone 381 must fail Registry::load");
    assert_eq!(err_381.field, "code");
    assert!(err_381.message.contains("tombstone"));

    // 3. Reserved sentinel 799
    let err_799 = Registry::load("refusals.toml", &base.replace("code = 187", "code = 799"))
        .expect_err("reserved code 799 must fail Registry::load");
    assert_eq!(err_799.field, "code");
    assert!(err_799.message.contains("reserved"));

    // 4. Unassigned 6xx gap code 690
    let err_690 = Registry::load(
        "refusals.toml",
        &base
            .replace("code = 187", "code = 690")
            .replace("exit = 3", "exit = 7"),
    )
    .expect_err("unassigned code 690 must fail Registry::load");
    assert_eq!(err_690.field, "code");
    assert!(
        err_690.message.contains("outside all registered owner blocks"),
        "unexpected error: {err_690}"
    );

    // 5. Ordinary 500 with exit 5 (illegal; only exit 8 allowed) vs valid 500 with exit 8
    let err_500 = Registry::load(
        "refusals.toml",
        &base
            .replace("code = 187", "code = 500")
            .replace("exit = 3", "exit = 5"),
    )
    .expect_err("500 with exit 5 must fail Registry::load");
    assert_eq!(err_500.field, "exit");
    Registry::load(
        "refusals.toml",
        &base
            .replace("code = 187", "code = 500")
            .replace("exit = 3", "exit = 8"),
    )
    .expect("500 with exit 8 must load cleanly");

    // 6. 507 refusal row with exit 0 (illegal; only exit 8 allowed) vs valid 507 with exit 8
    let err_507 = Registry::load(
        "refusals.toml",
        &base
            .replace("code = 187", "code = 507")
            .replace("exit = 3", "exit = 0"),
    )
    .expect_err("507 refusal row with exit 0 must fail Registry::load");
    assert_eq!(err_507.field, "exit");
    Registry::load(
        "refusals.toml",
        &base
            .replace("code = 187", "code = 507")
            .replace("exit = 3", "exit = 8"),
    )
    .expect("507 refusal row with exit 8 must load cleanly");

    // Direct validate_refusal_rows + render_next_actions quoting checks.
    let valid_rows = vec![
        RefusalRow {
            code: 540,
            family: "5xx".into(),
            exit: 4,
            title: "ProjectionBehind".into(),
            why: "Projection high-water mark is behind requested anchor.".into(),
            disposition: "refuse".into(),
            fix: vec![FixAction {
                verb: "doctor.check".into(),
                arguments: vec![ActionArgument {
                    name: "anchor".into(),
                    value: ActionValue::Binding {
                        name: "anchor_id".into(),
                        schema: "string".into(),
                    },
                }],
            }],
            retryable: true,
            docs: "§39.8".into(),
        },
        RefusalRow {
            code: 618,
            family: "6xx".into(),
            exit: 7,
            title: "BannedWording".into(),
            why: "Authored text matched a banned wording rule.".into(),
            disposition: "refuse".into(),
            fix: vec![FixAction {
                verb: "wording.revise".into(),
                arguments: vec![ActionArgument {
                    name: "rule".into(),
                    value: ActionValue::Literal("W-016".into()),
                }],
            }],
            retryable: false,
            docs: "§44.7".into(),
        },
    ];
    validate_refusal_rows(&valid_rows).expect("valid refusal rows");

    let bindings = BTreeMap::from([("anchor_id".to_owned(), "anc_0001".to_owned())]);
    let rendered =
        render_next_actions(&valid_rows[0].fix, &bindings, Some("anc_0001")).expect("render");
    assert_eq!(rendered[0].cli_command, "fpline doctor check --anchor anc_0001");

    let spaced = BTreeMap::from([("anchor_id".to_owned(), "anc 0001;rm".to_owned())]);
    let quoted = render_next_actions(&valid_rows[0].fix, &spaced, Some("anc_0001")).unwrap();
    assert_eq!(quoted[0].cli_command, "fpline doctor check --anchor 'anc 0001;rm'");

    let unbound = BTreeMap::new();
    let quoted_ph = render_next_actions(&valid_rows[0].fix, &unbound, Some("anc_0001")).unwrap();
    assert_eq!(quoted_ph[0].cli_command, "fpline doctor check --anchor '<anchor_id>'");
}

#[test]
fn open_queue_validates_gate_open_01_dates_exact_scoped_gates_and_distinct_odr_ids() {
    let raw = repo_open_toml();
    let reg = OpenRegistry::load(&raw).expect("load registries/open.toml");
    assert!(reg.rows().len() >= 20, "expected >= 20 canonical OPEN rows");

    // All 15 §54.2 owner-queue IDs must be present and flagged as owner_queue.
    for owner_id in [
        "OPEN-001", "OPEN-002", "OPEN-003", "OPEN-004", "OPEN-005", "OPEN-006", "OPEN-007",
        "OPEN-008", "OPEN-009", "OPEN-010", "OPEN-011", "OPEN-012", "OPEN-017", "OPEN-022",
        "OPEN-023",
    ] {
        let row = reg.resolve_id(owner_id).expect("owner queue row present");
        assert!(row.owner.is_owner_queue(), "{owner_id} must be owner queue");
    }

    assert_eq!(reg.resolve_id("OPEN-EBB-HARVEST").unwrap().id, "OPEN-010");
    assert_eq!(reg.resolve_id("OPEN-FSIM-LICENSE").unwrap().id, "OPEN-001");
    assert_eq!(reg.resolve_id("GasLib").unwrap().id, "OPEN-017");

    // Deterministic sorting by (needed_by, id) and permutation-invariant digest.
    for pair in reg.rows().windows(2) {
        assert!((&pair[0].needed_by, &pair[0].id) <= (&pair[1].needed_by, &pair[1].id));
    }
    let header_end = raw.find("[[opens]]").expect("first [[opens]]");
    let header = &raw[..header_end];
    let blocks: Vec<&str> = raw[header_end..].split("\n[[opens]]\n").collect();
    let mut rev_doc = String::from(header);
    for (i, blk) in blocks.iter().rev().enumerate() {
        if i > 0 {
            rev_doc.push('\n');
        }
        if !blk.starts_with("[[opens]]") {
            rev_doc.push_str("[[opens]]\n");
        }
        rev_doc.push_str(blk);
        rev_doc.push('\n');
    }
    let reg_rev = OpenRegistry::load(&rev_doc).expect("load reversed open.toml");
    assert_eq!(reg.digest(), reg_rev.digest(), "canonical digest must be permutation-invariant");

    // Exact scoped gate allowlist (NO permissive syntactic /suffix bypass!).
    assert!(is_registered_gate_id("GATE-OPEN-01"));
    assert!(is_registered_gate_id("GATE-DATA-10/M5/partner"));
    assert!(is_registered_gate_id("KA-RB-02/M0/ceiling-nowcast"));
    assert!(!is_registered_gate_id("GATE-OPEN-01/bogus"));
    assert!(!is_registered_gate_id("GATE-NONEXISTENT-99"));

    // Strict ISO date / UTC timestamp parser checks.
    assert!(parse_iso_timestamp_unix_secs("2026-11-30").is_ok());
    assert!(parse_iso_timestamp_unix_secs("2026-11-30T14:25:00Z").is_ok());
    assert!(parse_iso_timestamp_unix_secs("tomorrow").is_err());
    assert!(parse_iso_timestamp_unix_secs("2026-02-30").is_err());
    assert!(parse_iso_timestamp_unix_secs("2026-11-30T25:00:00Z").is_err());

    let open1 = reg.resolve_id("OPEN-001").unwrap();
    let mk_input = |scope: Option<&str>, expires_at: Option<&str>| OwnerDecisionInput {
        open_id: open1.id.clone(),
        question_digest: open1.question_digest,
        decision: "Grant scoped permission for documented runner roster.".into(),
        decider_role: "owner".into(),
        decided_at: "2026-11-30".into(),
        evidence: vec![hash(b"signed-owner-memo")],
        supersedes: None,
        affected_sections: vec!["§54.2".into()],
        gates_rerun: vec!["GATE-OPEN-01".into()],
        adr: None,
        scope: scope.map(ToOwned::to_owned),
        expires_at: expires_at.map(ToOwned::to_owned),
    };

    // Two ODRs differing ONLY in scope or expires_at MUST get DISTINCT odr_ids!
    let odr_a = OwnerDecisionRecord::build(mk_input(Some("M0-roster"), None)).expect("odr_a");
    let odr_b = OwnerDecisionRecord::build(mk_input(Some("M1-roster"), None)).expect("odr_b");
    let odr_c = OwnerDecisionRecord::build(mk_input(Some("M0-roster"), Some("2027-06-01")))
        .expect("odr_c");
    assert_ne!(odr_a.odr_id, odr_b.odr_id, "different scope must yield distinct odr_id");
    assert_ne!(odr_a.odr_id, odr_c.odr_id, "different expires_at must yield distinct odr_id");

    // Invalid date and expires_at < decided_at are rejected with exact field names.
    let mut bad_date = mk_input(None, None);
    bad_date.decided_at = "not-a-date".into();
    let err_date = OwnerDecisionRecord::build(bad_date).expect_err("invalid decided_at must fail");
    assert_eq!(err_date.field, "decided_at");

    let err_exp = OwnerDecisionRecord::build(mk_input(None, Some("2026-01-01")))
        .expect_err("expires_at before decided_at must fail");
    assert_eq!(err_exp.field, "expires_at");

    let mut bad_gate = mk_input(None, None);
    bad_gate.gates_rerun = vec!["GATE-OPEN-01/bogus".into()];
    let err_gate = OwnerDecisionRecord::build(bad_gate).expect_err("bogus scoped gate must fail");
    assert_eq!(err_gate.field, "gates_rerun");
}
