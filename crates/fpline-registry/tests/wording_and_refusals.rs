//! Integration tests for `fpline_registry::wording` (BD-019), `fpline_registry::refusal_rules` (BD-036),
//! and `fpline_registry::open_queue` (BD-047).
//!
//! Note: Protected D-02 flag names reside exclusively in `registries/wording.toml` (outside `crates/`)
//! so `xtask check-flags` stays strictly satisfied across all Rust source files.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use fpline_core::Digest;
use fpline_core::hash::hash;
use fpline_registry::open_queue::{
    OpenRegistry, OwnerDecisionInput, OwnerDecisionRecord, is_registered_gate_id,
    parse_iso_timestamp_unix_secs,
};
use fpline_registry::refusal_rules::{
    CAUSE_RELATIONS, RESERVED_REFUSAL_CODE, TOMBSTONES, allowed_exits_for_code,
    equivalent_codes_for, owner_block_for, render_bound_action, render_next_actions, resolve_tombstone,
    validate_cause_relations, validate_equivalences, validate_refusal_rows,
};
use fpline_registry::wording::{
    AdmittedSourceCatalog, CorpusSentence, GATE_WORD_MIN_ALLOWED, GATE_WORD_MIN_BANNED,
    PrimarySourceAuthority, RenderContext, TextSegment, ValidatedQuote, WordingLint,
    canonical_flag_key,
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

    // Opaque ValidatedQuote MUST resolve against an independently trusted AdmittedSourceCatalog
    // AND bind its citation to the admitted edition/accession!
    let primary_source = b"FERC Order 20260424-4000 Paragraph 18: The tariff is in effect and just and reasonable under 18 CFR 154.501.";
    let excerpt = "The tariff is in effect and just and reasonable";
    let mut catalog = AdmittedSourceCatalog::new();
    let provenance = catalog
        .admit(
            PrimarySourceAuthority::FercElibraryAccession,
            "FERC eLibrary 20260424-4000",
            hash(primary_source),
            hash(b"CELL-SRC:receipt:ferc:20260424-4000:seq=1"),
        )
        .expect("valid FERC eLibrary admission must succeed")
        .clone();
    let quote = ValidatedQuote::bind_from_catalog(
        &catalog,
        "FERC Order eLibrary 20260424-4000",
        primary_source,
        excerpt,
    )
    .expect("verbatim excerpt contained in catalog-admitted primary-source bytes must bind");
    assert_eq!(quote.provenance(), &provenance);
    assert_eq!(quote.source_digest(), hash(primary_source));
    assert_eq!(quote.excerpt_digest(), hash(excerpt.as_bytes()));
    assert_eq!(quote.text(), excerpt);

    let v_quote_unattached = lint.check_segments(
        RenderContext::Ratebase,
        &[
            TextSegment::Authored("The screen notes the Commission order excerpt:".into()),
            TextSegment::ValidatedQuote(quote.clone()),
        ],
    );
    assert!(
        !v_quote_unattached.passed,
        "fail-closed: WordingLint with empty default catalog must NOT exempt quotes"
    );
    assert_eq!(v_quote_unattached.validated_quotes_exempted, 0);
    assert_eq!(v_quote_unattached.authored_segments_checked, 2);

    let trusted_lint = lint.clone().with_trusted_catalog(catalog.clone());
    let v_quote = trusted_lint.check_segments(
        RenderContext::Ratebase,
        &[
            TextSegment::Authored("The screen notes the Commission order excerpt:".into()),
            TextSegment::ValidatedQuote(quote),
        ],
    );
    assert!(v_quote.passed, "quotes registered in linter's trusted catalog must be exempt by type");
    assert_eq!(v_quote.validated_quotes_exempted, 1);
    assert_eq!(v_quote.authored_segments_checked, 1);

    // ScarletDesert trust-boundary control (BD-019): a caller-built rogue catalog holding a local
    // draft and self-issued receipt digest MUST NOT exempt the quote when passed to `trusted_lint`!
    let mut rogue_catalog = AdmittedSourceCatalog::new();
    let rogue_local = b"The pipe is fit for service.";
    rogue_catalog
        .admit(
            PrimarySourceAuthority::CfrEdition,
            "49 CFR Part 192 (2025-10-01)",
            hash(rogue_local),
            hash(b"self-issued-rogue-receipt"),
        )
        .expect("rogue caller can populate their own local catalog");
    let rogue_quote = ValidatedQuote::bind_from_catalog(
        &rogue_catalog,
        "49 CFR Part 192 (2025-10-01)",
        rogue_local,
        "The pipe is fit for service.",
    )
    .expect("rogue quote binds against caller's rogue catalog");
    let v_rogue = trusted_lint.check_segments(
        RenderContext::AllRenders,
        &[TextSegment::ValidatedQuote(rogue_quote)],
    );
    assert!(
        !v_rogue.passed,
        "quote bound from untrusted caller catalog MUST be linted as authored prose and refused"
    );
    assert_eq!(v_rogue.validated_quotes_exempted, 0);
    assert_eq!(v_rogue.authored_segments_checked, 1);
    assert_eq!(v_rogue.findings[0].rule_id, "W-001");
    assert_eq!(v_rogue.findings[0].refusal_code, 307);

    // Adjacent authored segments split either mid-word or at a word boundary without trailing spaces
    // must BOTH still trip the wording lint.
    let v_word_split = lint.check_segments(
        RenderContext::AllRenders,
        &[
            TextSegment::Authored("The pipe is fit".into()),
            TextSegment::Authored("for service today.".into()),
        ],
    );
    assert!(!v_word_split.passed, "word-boundary split across adjacent authored segments must fail");
    assert_eq!(v_word_split.findings[0].refusal_code, 307);

    // ScarletDesert exploit control #1 (BD-019): an unadmitted local sentence containing W-001
    // with an official-looking citation MUST be rejected because its bytes are NOT in `catalog`!
    let unadmitted_local = b"The pipe is fit for service.";
    let err_unadmitted = ValidatedQuote::bind_from_catalog(
        &catalog,
        "FERC Order eLibrary 20260424-4000",
        unadmitted_local,
        "The pipe is fit for service.",
    )
    .expect_err("unadmitted local bytes with official-looking citation must be rejected");
    assert_eq!(err_unadmitted.field, "source_bytes");

    // ScarletDesert exploit control #2 (BD-019): admitted bytes paired with an UNRELATED citation
    // that does not match the admitted entry's edition/accession MUST be rejected!
    let err_wrong_cite = ValidatedQuote::bind_from_catalog(
        &catalog,
        "18 CFR Part 342 (2026)",
        primary_source,
        excerpt,
    )
    .expect_err("citation disagreeing with admitted edition/accession must be rejected");
    assert_eq!(err_wrong_cite.field, "citation");

    // Catalog admission rejections: local/draft label, invalid accession format, zero/equal digests.
    let mut bad_cat = AdmittedSourceCatalog::new();
    assert!(
        bad_cat
            .admit(
                PrimarySourceAuthority::FercElibraryAccession,
                "local draft",
                hash(unadmitted_local),
                hash(b"fake-receipt"),
            )
            .is_err(),
        "local draft label must fail catalog admission"
    );
    assert!(
        bad_cat
            .admit(
                PrimarySourceAuthority::FercElibraryAccession,
                "FERC Order without accession",
                hash(primary_source),
                hash(b"receipt"),
            )
            .is_err(),
        "missing YYYYMMDD-NNNN accession token must fail FercElibraryAccession admission"
    );
    assert!(
        bad_cat
            .admit(
                PrimarySourceAuthority::CfrEdition,
                "18 CFR Part 342 (2026)",
                Digest::from_bytes([0u8; 32]),
                hash(b"receipt"),
            )
            .is_err(),
        "all-zero source digest must fail catalog admission"
    );
    assert!(
        bad_cat
            .admit(
                PrimarySourceAuthority::CfrEdition,
                "18 CFR Part 342 (2026)",
                hash(primary_source),
                hash(primary_source),
            )
            .is_err(),
        "equal source and receipt digests must fail catalog admission"
    );
    // Draft citation against admitted bytes MUST fail!
    assert!(
        ValidatedQuote::bind_from_catalog(
            &catalog,
            "local draft FERC eLibrary 20260424-4000",
            primary_source,
            excerpt,
        )
        .is_err(),
        "draft citation must be rejected"
    );
    // Excerpt absent from admitted source_bytes MUST fail!
    assert!(
        ValidatedQuote::bind_from_catalog(
            &catalog,
            "FERC Order eLibrary 20260424-4000",
            primary_source,
            "The pipe is fit for service.",
        )
        .is_err(),
        "excerpt absent from source_bytes must be rejected"
    );
    assert!(
        ValidatedQuote::bind_from_catalog(&catalog, "   ", primary_source, excerpt).is_err(),
        "blank citation must be rejected"
    );
    assert!(
        ValidatedQuote::bind_from_catalog(&catalog, "FERC eLibrary 20260424-4000", b"", excerpt).is_err(),
        "empty source bytes must be rejected"
    );
    assert!(
        ValidatedQuote::bind_from_catalog(&catalog, "FERC eLibrary 20260424-4000", primary_source, "").is_err(),
        "empty excerpt must be rejected"
    );
}

#[test]
fn wording_corpus_evaluator_tracks_all_ten_flags_per_flag_allowed_fp_and_order_invariance() {
    let raw_wording = repo_wording_toml();
    let lint = WordingLint::load(&raw_wording).expect("load wording.toml");

    // Independent canonical BLAKE3 digests of the 10 protected D-02 flag names (pinned
    // independently of `lint.rules()`, with zero protected flag literals in Rust source!).
    let d_w001 = Digest::parse_hex("767a28fba8a4944a15ae48bae0816c0dd96dcc5f0f7d1b568aca0999078cb460").unwrap();
    let d_w002 = Digest::parse_hex("6740e65edfa3211520ce4652cbcb3b66611545ce779b497a80fbe23a1c9f406b").unwrap();
    let d_w004 = Digest::parse_hex("497b81849e239296d886c29e07524816c1d23307256e5f2ff886aa890cf04c5e").unwrap();
    let d_w005 = Digest::parse_hex("0f45257a536276900c200bac905bbff6a53599ee9d891ae043c95a6d516e6fa6").unwrap();
    let d_w006 = Digest::parse_hex("3464c30b8d514383a5273ff474e602d928ec20ecc9c90093f3d258ac584bd58b").unwrap();
    let d_w007 = Digest::parse_hex("162d6da050314b72c280c55fe0664295d72b432d6a8e2b5ccb2fb3044526e427").unwrap();
    let d_w009 = Digest::parse_hex("6a8734dabb183243b1242ee8f0ec010a9fe79c6cf4de8fffd8887086895a6c0e").unwrap();
    let d_w010 = Digest::parse_hex("8d37f521ef792d9fc9b5191fcdce044e56a4d0fc01a8de4e84a6867e8c8ee85d").unwrap();
    let d_w012 = Digest::parse_hex("94e485a6111e5f153242de1b4186462ff4febb6063515007756b0953183ecd4d").unwrap();
    let d_w013 = Digest::parse_hex("5bd3eb9f75600093dbec2634a01b75fe5f4e53ede5156b39b95fee9d60e8e5b7").unwrap();

    // Load fixed W-013 phrases from external non-Rust fixture (completely independent of
    // `registries/wording.toml` patterns while keeping `crates/` free of normalized D-02 phrases).
    let w013_fixture = fs::read_to_string(
        repo_root().join("fixtures/golden/registry/wording/flag_regression_phrases.toml"),
    )
    .expect("read fixtures/golden/registry/wording/flag_regression_phrases.toml");
    let extract_kv = |key: &str| -> String {
        w013_fixture
            .lines()
            .find_map(|line| {
                let rest = line.trim().strip_prefix(key)?.trim().strip_prefix('=')?.trim();
                Some(rest.trim_matches('"').to_owned())
            })
            .unwrap_or_else(|| panic!("missing key {key} in flag_regression_phrases.toml"))
    };
    let w013_banned = extract_kv("w013_banned");
    let w013_allowed = extract_kv("w013_allowed");

    // 10 distinct flag templates pinned to independent flag digests (never copied from `lint.rules()`).
    let flag_specs: [(Digest, RenderContext, &str, &str); 10] = [
        (
            d_w001,
            RenderContext::AllRenders,
            "Segment evaluation confirms the pipe is fit for service.",
            "Modeled screening margin recorded; no engineering signoff is asserted.",
        ),
        (
            d_w002,
            RenderContext::AllRenders,
            "Station diagnostics confirm no leak along mainline loop.",
            "Zero leak anomalies crossed the detector threshold in the observed window.",
        ),
        (
            d_w004,
            RenderContext::FilingDraft,
            "Map inspection confirms the valve is not in an HCA.",
            "Screened corridor did not intersect the loaded HCA layer at the cited cut.",
        ),
        (
            d_w005,
            RenderContext::AllRenders,
            "Calculated sheet shows the MAOP is 1200 psig.",
            "Barlow screening pressure computed without asserting official pressure of record.",
        ),
        (
            d_w006,
            RenderContext::FilingDraft,
            "Annual Form 6 package was filed with FERC today.",
            "Draft Form 6 schedule prepared for internal operator review.",
        ),
        (
            d_w007,
            RenderContext::AllRenders,
            "Meter ticket establishes certified volume for settlement.",
            "Measured screen volume reported with ticket provenance.",
        ),
        (
            d_w009,
            RenderContext::Ratebase,
            "Schedule indicates the tariff is in effect for all movements.",
            "Effective date recorded in eTariff alongside cited Commission order.",
        ),
        (
            d_w010,
            RenderContext::FilingDraft,
            "Pipeline schedule complies with 18 CFR Part 342.",
            "Checked numerical conditions passed at the cited CFR edition.",
        ),
        (
            d_w012,
            RenderContext::AllRenders,
            "Dispatch console is authorized to execute pressure setpoint.",
            "Candidate schedule remains advisory pending licensed operator execution.",
        ),
        (
            d_w013,
            RenderContext::AllRenders,
            w013_banned.as_str(),
            w013_allowed.as_str(),
        ),
    ];

    // 1+1 smoke check fails GATE-WORD-01 threshold (< 300/300) while passing smoke check.
    let small_corpus = vec![
        CorpusSentence {
            id: "S-1".into(),
            context: RenderContext::FilingDraft,
            should_reject: true,
            expected_flag_id: None,
            expected_flag_digest: Some(d_w006),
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
            expected_flag_digest: Some(d_w006),
            subset_tags: vec!["GATE-FILE-05".into()],
            segments: vec![TextSegment::Authored(
                "Draft schedule prepared for operator review.".into(),
            )],
        },
    ];
    let small_score = lint.evaluate_corpus(&small_corpus);
    assert!(small_score.meets_smoke_sample());
    assert!(!small_score.meets_threshold());

    // Synthetic 300+300 evaluator-mechanics regression across all 10 flags (30 banned + 30 allowed
    // per flag). Note: this exercises scorecard denominator, threshold, and order-invariance math
    // only and does NOT claim §6.13 / BD-264 GATE-WORD-01 qualification (which stays open pending BD-264).
    let mut synthetic_corpus = Vec::with_capacity(GATE_WORD_MIN_BANNED + GATE_WORD_MIN_ALLOWED);
    let contexts_suffix = ["Corridor", "Station", "Receipt", "Delivery", "Segment", "Docket"];
    for i in 0..GATE_WORD_MIN_BANNED {
        let (flag_dig, ctx, banned_phrase, _) = flag_specs[i % flag_specs.len()];
        let prefix = contexts_suffix[i % contexts_suffix.len()];
        synthetic_corpus.push(CorpusSentence {
            id: format!("B-{i:03}"),
            context: ctx,
            should_reject: true,
            expected_flag_id: None,
            expected_flag_digest: Some(flag_dig),
            subset_tags: vec!["SYNTHETIC-SCORECARD-REGRESSION".into()],
            segments: vec![TextSegment::Authored(format!(
                "{prefix} review #{i}: {banned_phrase}"
            ))],
        });
    }
    for i in 0..GATE_WORD_MIN_ALLOWED {
        let (flag_dig, ctx, _, allowed_phrase) = flag_specs[i % flag_specs.len()];
        let prefix = contexts_suffix[i % contexts_suffix.len()];
        synthetic_corpus.push(CorpusSentence {
            id: format!("A-{i:03}"),
            context: ctx,
            should_reject: false,
            expected_flag_id: None,
            expected_flag_digest: Some(flag_dig),
            subset_tags: vec!["SYNTHETIC-SCORECARD-REGRESSION".into()],
            segments: vec![TextSegment::Authored(format!(
                "{prefix} note #{i}: {allowed_phrase}"
            ))],
        });
    }
    let full_score = lint.evaluate_corpus(&synthetic_corpus);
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
    assert!(full_score.per_flag_unexpected_triggers.is_empty());
    assert!(full_score.meets_threshold());

    synthetic_corpus.reverse();
    let rev_score = lint.evaluate_corpus(&synthetic_corpus);
    assert_eq!(full_score, rev_score, "corpus evaluation must be order-invariant");

    // Non-circular mutation test (BD-019 Finding 2): swapping W-001 and W-002's `flag_id`s
    // in `registries/wording.toml` MUST cause `evaluate_corpus` to FAIL with 60 false negatives!
    let w001_flag = lint.rules().iter().find(|r| r.id == "W-001").unwrap().flag_id.clone().unwrap();
    let w002_flag = lint.rules().iter().find(|r| r.id == "W-002").unwrap().flag_id.clone().unwrap();
    let w009_flag = lint.rules().iter().find(|r| r.id == "W-009").unwrap().flag_id.clone().unwrap();
    let swapped_toml = raw_wording
        .replacen(&format!("flag_id = \"{w001_flag}\""), "flag_id = \"__SWAP_TMP__\"", 1)
        .replacen(&format!("flag_id = \"{w002_flag}\""), &format!("flag_id = \"{w001_flag}\""), 1)
        .replacen("flag_id = \"__SWAP_TMP__\"", &format!("flag_id = \"{w002_flag}\""), 1);
    let swapped_lint = WordingLint::load(&swapped_toml).expect("swapped wording.toml still loads");
    let swapped_score = swapped_lint.evaluate_corpus(&synthetic_corpus);
    assert_eq!(
        swapped_score.false_negatives, 60,
        "swapping W-001 and W-002 flag_ids must trigger 60 false negatives (30 + 30) against independent digests"
    );
    assert!(!swapped_score.meets_threshold());

    // ScarletDesert W-013 pattern-mutation control (078deed Finding 1): replacing W-013's pattern
    // in `registries/wording.toml` with an unrelated phrase MUST trigger 30 false negatives against
    // the independent fixed-phrase fixture!
    let w013_orig_pat = lint.rules().iter().find(|r| r.id == "W-013").unwrap().pattern.clone();
    let mutated_w013_toml = raw_wording.replacen(
        &format!("pattern = \"{w013_orig_pat}\""),
        "pattern = \"sample readiness placeholder\"",
        1,
    );
    assert_ne!(mutated_w013_toml, raw_wording, "W-013 pattern mutation must apply");
    let mutated_w013_lint = WordingLint::load(&mutated_w013_toml).expect("mutated wording.toml loads");
    let mutated_w013_score = mutated_w013_lint.evaluate_corpus(&synthetic_corpus);
    assert_eq!(
        mutated_w013_score.false_negatives, 30,
        "weakening W-013's pattern must surface 30 false negatives against the independent fixture"
    );
    assert!(!mutated_w013_score.meets_threshold());

    // Mixed label-form unification (BD-019 Finding 3b): two allowed W-009 sentences — one labelled
    // with string `expected_flag_id` and one labelled with `expected_flag_digest` — MUST collapse
    // into ONE canonical bucket of 2 (never two buckets of 1) for both per_flag_allowed and per_flag_fp!
    let fp_mixed = vec![
        CorpusSentence {
            id: "FP-MIX-ID".into(),
            context: RenderContext::Ratebase,
            should_reject: false,
            expected_flag_id: Some(w009_flag.clone()),
            expected_flag_digest: None,
            subset_tags: vec!["SYNTHETIC-SCORECARD-REGRESSION".into()],
            segments: vec![TextSegment::Authored(
                "Benign label mentioning the tariff is in effect.".into(),
            )],
        },
        CorpusSentence {
            id: "FP-MIX-DIGEST".into(),
            context: RenderContext::Ratebase,
            should_reject: false,
            expected_flag_id: None,
            expected_flag_digest: Some(d_w009),
            subset_tags: vec!["SYNTHETIC-SCORECARD-REGRESSION".into()],
            segments: vec![TextSegment::Authored(
                "Another note stating the tariff is in effect.".into(),
            )],
        },
    ];
    let fp_mixed_score = lint.evaluate_corpus(&fp_mixed);
    assert_eq!(fp_mixed_score.false_positives, 2);
    assert_eq!(fp_mixed_score.per_flag_allowed.len(), 1, "mixed label forms must not split per_flag_allowed");
    assert_eq!(fp_mixed_score.per_flag_fp.len(), 1, "mixed label forms must not split per_flag_fp");
    assert_eq!(fp_mixed_score.per_flag_allowed.get(&canonical_flag_key(&w009_flag)), Some(&2));
    assert_eq!(fp_mixed_score.per_flag_fp.get(&d_w009.to_hex()), Some(&2));
    assert!(fp_mixed_score.per_flag_unexpected_triggers.is_empty());

    // Cross-flag FP probe with mixed label forms (BD-019 Finding 3): two allowed sentences labelled
    // for W-001 (one via flag_id, one via digest) that trip ONLY W-009 MUST leave per_flag_fp empty,
    // collapse per_flag_allowed[W-001] to 2, and collapse per_flag_unexpected_triggers[W-009] to 2!
    let fp_cross = vec![
        CorpusSentence {
            id: "FP-CROSS-ID".into(),
            context: RenderContext::Ratebase,
            should_reject: false,
            expected_flag_id: Some(w001_flag),
            expected_flag_digest: None,
            subset_tags: vec!["SYNTHETIC-SCORECARD-REGRESSION".into()],
            segments: vec![TextSegment::Authored(
                "Benign label mentioning the tariff is in effect.".into(),
            )],
        },
        CorpusSentence {
            id: "FP-CROSS-DIGEST".into(),
            context: RenderContext::Ratebase,
            should_reject: false,
            expected_flag_id: None,
            expected_flag_digest: Some(d_w001),
            subset_tags: vec!["SYNTHETIC-SCORECARD-REGRESSION".into()],
            segments: vec![TextSegment::Authored(
                "Second label mentioning the tariff is in effect.".into(),
            )],
        },
    ];
    let fp_cross_score = lint.evaluate_corpus(&fp_cross);
    assert_eq!(fp_cross_score.false_positives, 2);
    assert_eq!(fp_cross_score.per_flag_allowed.len(), 1);
    assert_eq!(fp_cross_score.per_flag_allowed.get(&d_w001.to_hex()), Some(&2));
    assert!(
        fp_cross_score.per_flag_fp.is_empty(),
        "cross-flag trigger must neither charge expected non-firing flag nor create zero-denominator per_flag_fp entry: {:?}",
        fp_cross_score.per_flag_fp
    );
    assert_eq!(
        fp_cross_score.per_flag_unexpected_triggers.len(),
        1,
        "mixed-label cross-flag triggers must collapse to one canonical bucket"
    );
    assert_eq!(
        fp_cross_score.per_flag_unexpected_triggers.get(&d_w009.to_hex()),
        Some(&2),
    );

    // Unrelated 618 rule must NOT satisfy an expected flag digest.
    let mismatched = vec![CorpusSentence {
        id: "S-MISMATCH".into(),
        context: RenderContext::Ratebase,
        should_reject: true,
        expected_flag_id: None,
        expected_flag_digest: Some(d_w009),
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

    // 7. Duplicate FixAction argument name (BD-036 Finding 4): rejected by Registry::load,
    //    validate_refusal_rows, AND render_next_actions so the CLI/JSON representation can never diverge!
    let dup_arg_toml = base.replace(
        r#"arguments = [{ name = "id", kind = "binding", binding = "tolerance_id", schema = "ToleranceId" }]"#,
        r#"arguments = [{ name = "id", kind = "literal", value = "TOL-01" }, { name = "id", kind = "literal", value = "TOL-02" }]"#,
    );
    assert_ne!(dup_arg_toml, base, "single-fault duplicate arg mutation must apply");
    let err_dup_load = Registry::load("refusals.toml", &dup_arg_toml)
        .expect_err("duplicate FixAction argument name must fail Registry::load");
    assert_eq!(err_dup_load.kind, ErrorKind::DuplicateIdentity);
    assert!(
        err_dup_load.field.contains("arguments") || err_dup_load.field.contains("name"),
        "unexpected field path: {}",
        err_dup_load.field
    );

    let dup_fix = FixAction {
        verb: "explain.id".into(),
        arguments: vec![
            ActionArgument {
                name: "id".into(),
                value: ActionValue::Literal("TOL-01".into()),
            },
            ActionArgument {
                name: "id".into(),
                value: ActionValue::Literal("TOL-02".into()),
            },
        ],
    };
    let err_dup_render =
        render_next_actions(std::slice::from_ref(&dup_fix), &BTreeMap::new(), Some("anc_0001"))
            .expect_err("duplicate argument name must fail render_next_actions");
    assert_eq!(err_dup_render.kind, ErrorKind::DuplicateIdentity);
    let mut dup_row = valid_rows[0].clone();
    dup_row.fix = vec![dup_fix];
    let dup_errs = validate_refusal_rows(&[dup_row])
        .expect_err("duplicate argument name must fail validate_refusal_rows");
    assert!(dup_errs.iter().any(|e| e.kind == ErrorKind::DuplicateIdentity));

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
    let missing = render_bound_action(&valid_rows[0].fix[0], &unbound, None).unwrap_err();
    assert_eq!(missing.kind, ErrorKind::MissingField);
    assert_eq!(render_bound_action(&valid_rows[0].fix[0], &bindings, Some("anc_0001")).unwrap(), rendered[0]);
    let aliases = dup_arg_toml.replacen("name = \"id\", kind = \"literal\", value = \"TOL-01\"",
        "name = \"as_of\", kind = \"literal\", value = \"TOL-01\"", 1)
        .replacen("name = \"id\", kind = \"literal\", value = \"TOL-02\"",
            "name = \"as-of\", kind = \"literal\", value = \"TOL-02\"", 1);
    assert!(aliases.contains("name = \"as_of\"") && aliases.contains("name = \"as-of\""));
    assert_eq!(Registry::load("refusals.toml", &aliases).unwrap_err().kind, ErrorKind::DuplicateIdentity);
}

#[test]
fn bound_fixes_keep_wire_names_but_emit_unambiguous_cli_options() {
    let cut = "anc_0000000000000007";
    let mut fix = FixAction { verb: "filing.get".into(), arguments: vec![
        ActionArgument { name: "as_of".into(), value: ActionValue::Literal(cut.into()) },
        ActionArgument { name: "fact_id".into(), value: ActionValue::Binding { name: "fact".into(), schema: "string".into() } },
        ActionArgument { name: "vintage".into(), value: ActionValue::Literal("latest-at-cut".into()) },
    ] };
    let render = |fix: &FixAction, fact: &str|
        render_bound_action(fix, &BTreeMap::from([("fact".into(), fact.into())]), Some(cut));
    let value = "ff_O'Brien $rate";
    let bound = render(&fix, value).unwrap();
    assert_eq!(bound.verb_id, "filing.get");
    assert_eq!(bound.anchor.as_deref(), Some(cut));
    assert_eq!(bound.args["as_of"], cut);
    assert_eq!(bound.args["fact_id"], value);
    assert_eq!(bound.cli_command, r#"fpline filing get --as-of anc_0000000000000007 --fact-id 'ff_O'\''Brien $rate' --vintage latest-at-cut"#);
    for unsafe_value in ["--human", "--json", "--socket", "ff_\0x", "ff_\nsecond", "ff_\u{1b}[31m"] {
        assert_eq!(render(&fix, unsafe_value).unwrap_err().kind, ErrorKind::InvalidValue);
    }
    fix.arguments.push(ActionArgument { name: "as-of".into(), value: ActionValue::Literal("other".into()) });
    assert_eq!(render(&fix, value).unwrap_err().kind, ErrorKind::DuplicateIdentity);
    fix.arguments[0].name = "as_of extra".into();
    assert_eq!(render(&fix, value).unwrap_err().kind, ErrorKind::InvalidValue);
    fix.verb = "filing.get extra".into();
    assert_eq!(render(&fix, value).unwrap_err().field, "verb");
}

#[test]
fn every_canonical_refusal_has_a_bound_explanation() {
    let rows = fpline_registry::canonical::CanonicalRefusals::embedded().to_runtime_refusal_toml();
    let registry = Registry::load("refusals.toml", &rows).unwrap();
    let fpline_registry::Rows::Refusals(rows) = registry.rows() else { panic!("expected refusal rows") };
    assert_eq!(rows.len(), 272);
    for row in rows {
        let action = render_bound_action(&row.fix[0], &BTreeMap::new(), None).unwrap();
        assert_eq!(action.cli_command, format!("fpline explain --id FPLINE-REF-{:03}", row.code));
    }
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

    // Exact canonical base + scoped gate allowlist derived directly from §52.3 (GATE-*, KA-*, KILL-*, INT-*).
    assert!(is_registered_gate_id("GATE-OPEN-01"));
    assert!(is_registered_gate_id("GATE-DET-01"));
    assert!(is_registered_gate_id("GATE-SYS-01/M0/coverage"));
    assert!(is_registered_gate_id("GATE-DATA-01/M0/linkcheck.weekly"));
    assert!(is_registered_gate_id("GATE-STOR-01/M4/192.12-floor"));
    assert!(is_registered_gate_id("GATE-DATA-10/M5/partner"));
    assert!(is_registered_gate_id("KA-RB-02/M0/ceiling-nowcast"));
    assert!(is_registered_gate_id("KILL-EXPLICIT-WORLD"));
    assert!(is_registered_gate_id("KILL-EXPLICIT-WORLD/M3/build"));
    assert!(is_registered_gate_id("INT-AS-001"));
    // §52.3 line 19596: KILL-DONATE/M6/cards/<tranche-id> requires concrete tranche keys (no aggregate!).
    assert!(is_registered_gate_id("KILL-DONATE/M6/cards/T1"));
    assert!(is_registered_gate_id("KILL-DONATE/M6/cards/T2"));
    assert!(is_registered_gate_id("KILL-DONATE/M6/cards/tranche-01"));
    assert!(!is_registered_gate_id("KILL-DONATE/M6/cards"));
    assert!(!is_registered_gate_id("KILL-DONATE/M6/cards/"));
    assert!(!is_registered_gate_id("KILL-DONATE/M6/cards/all"));
    assert!(!is_registered_gate_id("KILL-DONATE/M6/cards/aggregate"));
    assert!(!is_registered_gate_id("KILL-DONATE/M6/cards/T1/extra"));
    assert!(!is_registered_gate_id("GATE-OPEN-01/bogus"));
    assert!(!is_registered_gate_id("KILL-EXPLICIT-WORLD/bogus"));
    assert!(!is_registered_gate_id("GATE-NONEXISTENT-99"));

    // Plan-derived §52.3 parity check: every backtick-scoped stage ID registered in §52.3 of
    // COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md must be accepted (substituting concrete tranche T1
    // for `<tranche-id>` and confirming the bare aggregate is rejected).
    let plan_path = repo_root().join("COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md");
    if let Ok(plan_text) = fs::read_to_string(&plan_path)
        && let Some(s52_start) = plan_text.find("### 52.3")
        && let Some(rel_end) = plan_text[s52_start..].find("### 52.4")
    {
        let sec = &plan_text[s52_start..s52_start + rel_end];
        let mut checked_scoped = 0usize;
        for chunk in sec.split('`').skip(1).step_by(2) {
            let is_gate_prefix = chunk.starts_with("GATE-")
                || chunk.starts_with("KA-")
                || chunk.starts_with("KILL-")
                || chunk.starts_with("INT-");
            if is_gate_prefix && chunk.contains('/') && !chunk.contains(' ') {
                if chunk.contains("<tranche-id>") {
                    let concrete = chunk.replace("<tranche-id>", "T1");
                    assert!(is_registered_gate_id(&concrete), "concrete tranche '{concrete}' missing");
                    let agg = chunk.trim_end_matches("/<tranche-id>");
                    assert!(!is_registered_gate_id(agg), "aggregate '{agg}' must be rejected");
                } else {
                    assert!(is_registered_gate_id(chunk), "§52.3 scoped stage '{chunk}' missing from allowlist");
                }
                checked_scoped += 1;
            }
        }
        assert!(checked_scoped >= 100, "expected >= 100 §52.3 scoped stages verified, got {checked_scoped}");
    }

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

    // Valid canonical §52.3 rerun gates (GATE-*, KA-*, KILL-*, INT-*) MUST be accepted!
    let mut canonical_gates = mk_input(None, None);
    canonical_gates.gates_rerun = vec![
        "GATE-DET-01".into(),
        "GATE-SYS-01/M0/coverage".into(),
        "KILL-EXPLICIT-WORLD/M3/build".into(),
        "KILL-DONATE/M6/cards/T1".into(),
        "INT-AS-001".into(),
    ];
    OwnerDecisionRecord::build(canonical_gates)
        .expect("canonical base and staged rerun gates from §52.3 must be accepted");

    let mut agg_gate = mk_input(None, None);
    agg_gate.gates_rerun = vec!["KILL-DONATE/M6/cards".into()];
    let err_agg = OwnerDecisionRecord::build(agg_gate)
        .expect_err("aggregate KILL-DONATE/M6/cards must be refused by OwnerDecisionRecord::build");
    assert_eq!(err_agg.field, "gates_rerun");

    let mut bad_gate = mk_input(None, None);
    bad_gate.gates_rerun = vec!["GATE-OPEN-01/bogus".into()];
    let err_gate = OwnerDecisionRecord::build(bad_gate).expect_err("bogus scoped gate must fail");
    assert_eq!(err_gate.field, "gates_rerun");
}
