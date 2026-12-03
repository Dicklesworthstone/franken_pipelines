//! Integration tests for `fpline_registry::wording` (BD-019) and `fpline_registry::refusal_rules` (BD-036).
//!
//! Note: Protected flag names reside exclusively in `registries/wording.toml` (outside `crates/`)
//! so `xtask check-flags` stays strictly satisfied across all Rust source files.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use fpline_core::hash::hash;
use fpline_registry::refusal_rules::{
    allowed_exits_for_code, owner_block_for, render_next_actions, resolve_tombstone,
    validate_refusal_rows,
};
use fpline_registry::wording::{CorpusSentence, RenderContext, TextSegment, WordingLint};
use fpline_registry::{ActionArgument, ActionValue, FixAction, RefusalRow};

fn repo_wording_toml() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("registries/wording.toml");
    fs::read_to_string(&path).expect("read registries/wording.toml")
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
    assert!(score.meets_threshold());
    assert_eq!(score.subset_counts.get("GATE-FILE-05"), Some(&(1, 1, 0, 0)));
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
    assert_eq!(allowed_exits_for_code(507), &[0, 8]);
    assert_eq!(allowed_exits_for_code(618), &[7]);
    assert_eq!(allowed_exits_for_code(711), &[3]);

    // Tombstone 381 resolves permanently to 301.
    let tomb = resolve_tombstone(381).expect("381 tombstoned");
    assert_eq!(tomb.replacement_code, 301);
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
