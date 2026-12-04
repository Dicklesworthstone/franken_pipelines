//! Integration tests for `fpline_registry::wording` (BD-019) and `fpline_registry::refusal_rules` (BD-036).
//!
//! Note: Protected flag names reside exclusively in `registries/wording.toml` (outside `crates/`)
//! so `xtask check-flags` stays strictly satisfied across all Rust source files.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use fpline_core::hash::hash;
use fpline_registry::open_queue::{
    OpenRegistry, OwnerDecisionInput, OwnerDecisionRecord, is_registered_gate_id,
};
use fpline_registry::refusal_rules::{
    CAUSE_RELATIONS, RESERVED_REFUSAL_CODE, TOMBSTONES, allowed_exits_for_code, owner_block_for,
    render_next_actions, resolve_tombstone, validate_cause_relations, validate_refusal_rows,
};
use fpline_registry::wording::{
    CorpusSentence, GATE_WORD_MIN_ALLOWED, GATE_WORD_MIN_BANNED, RenderContext, TextSegment,
    WordingLint,
};
use fpline_registry::{ActionArgument, ActionValue, FixAction, RefusalRow};

fn repo_wording_toml() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("registries/wording.toml");
    fs::read_to_string(&path).expect("read registries/wording.toml")
}

fn repo_open_toml() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("registries/open.toml");
    fs::read_to_string(&path).expect("read registries/open.toml")
}

#[test]
fn wording_lint_loads_registry_covers_all_ten_flags_and_exempts_validated_quotes() {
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

    // Validated primary-source quote containing banned prose is exempt BY TYPE!
    let quote_digest = hash(b"test.quote:18 CFR 154.501 order excerpt");
    let v_quote = lint.check_segments(
        RenderContext::Ratebase,
        &[
            TextSegment::Authored("The screen notes the Commission order excerpt:".into()),
            TextSegment::ValidatedQuote {
                citation: "FERC Order eLibrary 20260424-4000".into(),
                source_digest: quote_digest,
                text: "The tariff is in effect and just and reasonable.".into(),
            },
        ],
    );
    assert!(v_quote.passed, "validated quotes must be exempt by type");
    assert_eq!(v_quote.validated_quotes_exempted, 1);
    assert_eq!(v_quote.authored_segments_checked, 1);
}

#[test]
fn wording_corpus_evaluator_tracks_denominators_and_subsets() {
    let lint = WordingLint::load(&repo_wording_toml()).expect("load wording.toml");
    let corpus = vec![
        CorpusSentence {
            id: "S-1".into(),
            context: RenderContext::FilingDraft,
            should_reject: true,
            expected_flag_id: lint
                .rules()
                .iter()
                .find(|r| r.id == "W-006")
                .and_then(|r| r.flag_id.clone()),
            subset_tags: vec!["GATE-FILE-05".into()],
            segments: vec![TextSegment::Authored(
                "This package was filed with FERC today.".into(),
            )],
        },
        CorpusSentence {
            id: "S-2".into(),
            context: RenderContext::FilingDraft,
            should_reject: false,
            expected_flag_id: None,
            subset_tags: vec!["GATE-FILE-05".into()],
            segments: vec![TextSegment::Authored(
                "Draft schedule prepared for operator review.".into(),
            )],
        },
    ];
    let score = lint.evaluate_corpus(&corpus);
    assert_eq!(score.banned_denominator, 1);
    assert_eq!(score.allowed_denominator, 1);
    assert_eq!(score.false_negatives, 0);
    assert_eq!(score.false_positives, 0);
    // 1+1 sample satisfies smoke check ONLY; GATE-WORD-01 requires >= 300 banned and >= 300 allowed!
    assert!(score.meets_smoke_sample());
    assert!(!score.meets_threshold());
    assert_eq!(score.subset_counts.get("GATE-FILE-05"), Some(&(1, 1, 0, 0)));

    // Full 300+300 GATE-WORD-01 corpus satisfies meets_threshold() and is invariant to sentence order.
    let mut large_corpus = Vec::with_capacity(GATE_WORD_MIN_BANNED + GATE_WORD_MIN_ALLOWED);
    for i in 0..GATE_WORD_MIN_BANNED {
        large_corpus.push(CorpusSentence {
            id: format!("B-{i:03}"),
            context: RenderContext::FilingDraft,
            should_reject: true,
            expected_flag_id: None,
            subset_tags: vec!["GATE-FILE-05".into()],
            segments: vec![TextSegment::Authored(format!(
                "Draft note {i}: we submitted the schedule to FERC."
            ))],
        });
    }
    for i in 0..GATE_WORD_MIN_ALLOWED {
        large_corpus.push(CorpusSentence {
            id: format!("A-{i:03}"),
            context: RenderContext::FilingDraft,
            should_reject: false,
            expected_flag_id: None,
            subset_tags: vec!["GATE-FILE-05".into()],
            segments: vec![TextSegment::Authored(format!(
                "Draft note {i}: schedule prepared for internal review."
            ))],
        });
    }
    let full_score = lint.evaluate_corpus(&large_corpus);
    assert!(full_score.meets_threshold());
    large_corpus.reverse();
    let rev_score = lint.evaluate_corpus(&large_corpus);
    assert_eq!(full_score, rev_score, "corpus evaluation must be order-invariant");
}

#[test]
fn wording_lint_catches_evasion_new_seeds_forged_quotes_and_bad_registries() {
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

    // 3. Forged ValidatedQuote (empty citation or zero digest) is NOT exempt!
    let forged_empty = lint.check_segments(
        RenderContext::Ratebase,
        &[TextSegment::ValidatedQuote {
            citation: "   ".into(),
            source_digest: hash(b"some-source"),
            text: "The tariff is in effect.".into(),
        }],
    );
    assert!(!forged_empty.passed, "empty-citation quote must not bypass lint");

    let forged_zero = lint.check_segments(
        RenderContext::Ratebase,
        &[TextSegment::ValidatedQuote {
            citation: "FERC Order".into(),
            source_digest: fpline_core::Digest::from_bytes([0u8; 32]),
            text: "The tariff is in effect.".into(),
        }],
    );
    assert!(!forged_zero.passed, "zero-digest quote must not bypass lint");

    // 4. All new §6.5 / §28.3 / §29.4 seed phrases trigger exact codes.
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

    // 5. Unknown flag_id and self-tripping replacement text are rejected at WordingLint::load time.
    let unknown_flag_toml = r#"
schema_version = 1
[[rules]]
id = "W-900"
pattern = "magic approval"
flag_id = "unregistered_fake_flag"
refusal_code = 307
contexts = ["all"]
replacement = "Do not state approval."
gate_subsets = ["GATE-WORD-01"]
"#;
    assert!(WordingLint::load(unknown_flag_toml).is_err(), "unknown flag_id must fail load");

    let self_trip_toml = r#"
schema_version = 1
[[rules]]
id = "W-901"
pattern = "over-earning"
refusal_code = 618
contexts = ["ratebase"]
replacement = "State that the pipeline is over-earning."
gate_subsets = ["GATE-WORD-01"]
"#;
    assert!(WordingLint::load(self_trip_toml).is_err(), "self-tripping replacement must fail load");
}

#[test]
fn refusal_rules_validate_blocks_exits_tombstones_and_next_actions() {
    // 5xx exceptions and 6xx ADR-LEAD-04 exit 7.
    assert_eq!(allowed_exits_for_code(505), &[9]);
    assert_eq!(allowed_exits_for_code(506), &[4]);
    assert_eq!(allowed_exits_for_code(540), &[4]);
    assert_eq!(allowed_exits_for_code(541), &[4]);
    assert_eq!(allowed_exits_for_code(542), &[4]);
    assert_eq!(allowed_exits_for_code(560), &[6]);
    assert_eq!(allowed_exits_for_code(561), &[6]);
    // 507 refusal row itself is exit 8 (warning path is result envelope exit 0, never refusal row exit 0).
    assert_eq!(allowed_exits_for_code(507), &[8]);
    assert_eq!(allowed_exits_for_code(500), &[8]);
    assert_eq!(allowed_exits_for_code(618), &[7]);
    assert_eq!(allowed_exits_for_code(711), &[3]);
    // Unassigned 690, retired tombstone 150, and reserved 799 have NO allowed exit!
    assert_eq!(allowed_exits_for_code(690), &[]);
    assert_eq!(allowed_exits_for_code(150), &[]);
    assert_eq!(allowed_exits_for_code(RESERVED_REFUSAL_CODE), &[]);
    assert!(owner_block_for(690).is_none());
    assert!(owner_block_for(150).is_none());

    // All 13 canonical §7.6 tombstones and 9 cause-parent relations are registered and valid.
    assert_eq!(TOMBSTONES.len(), 13);
    assert_eq!(CAUSE_RELATIONS.len(), 9);
    validate_cause_relations().expect("all canonical cause relations valid and acyclic");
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
    assert!(owner_block_for(711).is_some());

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

    // Render next_actions independently of row parsing.
    let bindings = BTreeMap::from([("anchor_id".to_owned(), "anc_0001".to_owned())]);
    let rendered =
        render_next_actions(&valid_rows[0].fix, &bindings, Some("anc_0001")).expect("render");
    assert_eq!(rendered.len(), 1);
    assert_eq!(rendered[0].verb_id, "doctor.check");
    assert_eq!(rendered[0].cli_command, "fpline doctor check --anchor anc_0001");

    // Live tombstoned code 381 and exit 1 must both fail validation!
    let mut bad_rows = valid_rows;
    bad_rows.push(RefusalRow {
        code: 381,
        family: "3xx".into(),
        exit: 1,
        title: "RetiredAlias".into(),
        why: "Should be rejected.".into(),
        disposition: "refuse".into(),
        fix: vec![],
        retryable: false,
        docs: "§7.6".into(),
    });
    let errs = validate_refusal_rows(&bad_rows).expect_err("must reject tombstone + exit 1 + empty fix");
    assert!(errs.len() >= 3);

    // Shell quoting for next_actions with spaces/special characters AND shell redirections `<`/`>`.
    let spaced = BTreeMap::from([("anchor_id".to_owned(), "anc 0001;rm".to_owned())]);
    let quoted =
        render_next_actions(&bad_rows[0].fix, &spaced, Some("anc_0001")).expect("render quoted");
    assert_eq!(
        quoted[0].cli_command,
        "fpline doctor check --anchor 'anc 0001;rm'"
    );
    let redir = BTreeMap::from([("anchor_id".to_owned(), "<anchor_id>".to_owned())]);
    let quoted_redir =
        render_next_actions(&bad_rows[0].fix, &redir, Some("anc_0001")).expect("render redir");
    assert_eq!(
        quoted_redir[0].cli_command,
        "fpline doctor check --anchor '<anchor_id>'"
    );
    let unbound_redir = BTreeMap::new();
    let quoted_placeholder = render_next_actions(&bad_rows[0].fix, &unbound_redir, Some("anc_0001"))
        .expect("render unbound placeholder");
    assert_eq!(
        quoted_placeholder[0].cli_command,
        "fpline doctor check --anchor '<anchor_id>'"
    );

    // Corpus evaluator does not award false credit when an unrelated rule matches a different expected_flag_id.
    let lint = WordingLint::load(&repo_wording_toml()).expect("load wording.toml");
    let w009_flag = lint
        .rules()
        .iter()
        .find(|r| r.id == "W-009")
        .and_then(|r| r.flag_id.clone())
        .expect("W-009 flag");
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
    let score = lint.evaluate_corpus(&mismatched);
    assert_eq!(score.false_negatives, 1, "unrelated 618 rule must not satisfy expected flag");
}

#[test]
fn open_queue_validates_gate_open_01_sorting_aliases_and_odr() {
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

    // Alias resolution (`OPEN-EBB-HARVEST` -> `OPEN-010`, `OPEN-FSIM-LICENSE` -> `OPEN-001`, `GasLib` -> `OPEN-017`).
    assert_eq!(reg.resolve_id("OPEN-EBB-HARVEST").unwrap().id, "OPEN-010");
    assert_eq!(reg.resolve_id("OPEN-FSIM-LICENSE").unwrap().id, "OPEN-001");
    assert_eq!(reg.resolve_id("GasLib").unwrap().id, "OPEN-017");

    // Deterministic sorting by `(needed_by, id)` and filtering.
    let m0_owner = reg.list(true, Some("M0"), None);
    let m0_ids: Vec<&str> = m0_owner.iter().map(|r| r.id.as_str()).collect();
    assert!(m0_ids.contains(&"OPEN-001"));
    assert!(m0_ids.contains(&"OPEN-010"));
    for pair in reg.rows().windows(2) {
        assert!(
            (&pair[0].needed_by, &pair[0].id) <= (&pair[1].needed_by, &pair[1].id),
            "rows must be deterministically ordered by (needed_by, id)"
        );
    }

    // Input row permutation produces the EXACT same canonical digest!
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

    // GATE-OPEN-01: missing/empty blocks and colliding aliases must fail load!
    let bad_empty_blocks = r#"
registry = "open"
schema_version = 1
epoch = 1
[[opens]]
id = "OPEN-901"
aliases = []
question = "Missing blocks test"
owner = "owner"
owner_detail = "Owner"
decided_by = "odr_"
default = "Refuse."
blocks = []
blocking_milestones = []
needed_by = "2027-01-01"
needed_by_display = "2027-01-01"
options = ["Refuse"]
evidence_links = []
status = "open"
"#;
    assert!(OpenRegistry::load(bad_empty_blocks).is_err(), "empty blocks=[] must fail GATE-OPEN-01");

    // OwnerDecisionRecord validates registered gates_rerun[] including scoped gate IDs.
    assert!(is_registered_gate_id("GATE-OPEN-01"));
    assert!(is_registered_gate_id("GATE-DATA-10/M5/partner"));
    assert!(!is_registered_gate_id("GATE-NONEXISTENT-99"));

    let open1 = reg.resolve_id("OPEN-001").unwrap();
    let ok_odr = OwnerDecisionRecord::build(OwnerDecisionInput {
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
        scope: Some("M0-roster".into()),
        expires_at: None,
    })
    .expect("valid odr_");
    assert!(ok_odr.odr_id.starts_with("odr_"));

    assert!(
        OwnerDecisionRecord::build(OwnerDecisionInput {
            open_id: open1.id.clone(),
            question_digest: open1.question_digest,
            decision: "Attempt with unknown gate".into(),
            decider_role: "owner".into(),
            decided_at: "2026-11-30".into(),
            evidence: vec![hash(b"signed-owner-memo")],
            supersedes: None,
            affected_sections: vec![],
            gates_rerun: vec!["GATE-UNKNOWN-99".into()],
            adr: None,
            scope: None,
            expires_at: None,
        })
        .is_err(),
        "unknown gate in gates_rerun must fail ODR validation"
    );
}
