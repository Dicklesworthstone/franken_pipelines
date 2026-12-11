//! Live `WordingLint` evaluation against the `BD-264` 300-pair (`600`-sentence)
//! `GATE-WORD-01` candidate corpus and `sample12.jsonl` golden (`BD-019` / `BD-264`).
//!
//! Note: Keeps `crates/` free of protected D-02 flag literals by reading pair metadata
//! dynamically from `fixtures/oracles/wording/GATE-WORD-01/` at test runtime.
#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use fpline_core::hash::hash;
use fpline_formats::json::{Value, parse};
use fpline_registry::wording::{
    AdmittedSourceCatalog, CorpusSentence, PrimarySourceAuthority, RenderContext, TextSegment,
    ValidatedQuote, WordingLint,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn parse_context(s: &str) -> RenderContext {
    RenderContext::parse(s).unwrap_or_else(|| panic!("unknown context_class `{s}`"))
}

fn load_jsonl_sentences(
    path: &std::path::Path,
    catalog: &mut AdmittedSourceCatalog,
) -> (Vec<CorpusSentence>, Vec<(String, RenderContext, String)>) {
    let raw = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let mut sentences = Vec::new();
    let mut typed_quote_controls = Vec::new();

    for (idx, line) in raw.lines().enumerate() {
        let row: Value = parse(line.as_bytes())
            .unwrap_or_else(|e| panic!("{} line {}: {e}", path.display(), idx + 1));
        let pair_id = row.get("pair_id").and_then(Value::as_str).expect("pair_id");
        let ctx = parse_context(
            row.get("context_class")
                .and_then(Value::as_str)
                .expect("context_class"),
        );
        let tags: Vec<String> = row
            .get("tags")
            .and_then(|v| match v {
                Value::Array(arr) => Some(
                    arr.iter()
                        .map(|t| t.as_str().expect("tag str").to_owned())
                        .collect(),
                ),
                _ => None,
            })
            .expect("tags");

        let banned = row.get("banned").expect("banned");
        let banned_text = banned.get("sentence").and_then(Value::as_str).expect("banned.sentence");
        let expected_flag_id = banned
            .get("expected_flag_id")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);

        sentences.push(CorpusSentence {
            id: format!("{pair_id}:banned"),
            context: ctx,
            should_reject: true,
            expected_flag_id: expected_flag_id.clone(),
            expected_flag_digest: None,
            subset_tags: tags.clone(),
            segments: vec![TextSegment::Authored(banned_text.to_owned())],
        });

        let allowed = row.get("allowed").expect("allowed");
        let allowed_text = allowed
            .get("sentence")
            .and_then(Value::as_str)
            .expect("allowed.sentence");
        let exemption_kind = allowed
            .get("exemption_kind")
            .and_then(Value::as_str)
            .expect("exemption_kind");

        let allowed_segments = if exemption_kind == "typed_regulation_quote" {
            let cite = allowed
                .get("quote_source_cite")
                .and_then(Value::as_str)
                .expect("quote_source_cite");
            let authority = if cite.to_ascii_lowercase().contains("usc") {
                PrimarySourceAuthority::Statute
            } else {
                PrimarySourceAuthority::CfrEdition
            };
            let source_doc = format!("[{cite}] {allowed_text}");
            let source_bytes = source_doc.as_bytes();
            let doc_digest = hash(source_bytes);
            let receipt_digest = hash(format!("bd264-reg-receipt:{pair_id}:{cite}").as_bytes());
            let prov = catalog
                .admit(authority, cite, doc_digest, receipt_digest)
                .expect("admit primary regulation source")
                .clone();
            let quote = ValidatedQuote::bind_from_catalog(
                catalog,
                cite,
                source_bytes,
                allowed_text,
            )
            .expect("bind typed RegulationText quote");
            assert_eq!(quote.provenance(), &prov);
            typed_quote_controls.push((pair_id.to_owned(), ctx, allowed_text.to_owned()));
            vec![TextSegment::ValidatedQuote(quote)]
        } else {
            vec![TextSegment::Authored(allowed_text.to_owned())]
        };

        sentences.push(CorpusSentence {
            id: format!("{pair_id}:allowed"),
            context: ctx,
            should_reject: false,
            expected_flag_id,
            expected_flag_digest: None,
            subset_tags: tags,
            segments: allowed_segments,
        });
    }

    (sentences, typed_quote_controls)
}

#[test]
fn gate_word_01_v1_300_pair_corpus_achieves_zero_fn_and_within_fp_budget() {
    let root = repo_root();
    let wording_toml = fs::read_to_string(root.join("registries/wording.toml")).expect("wording.toml");
    let mut catalog = AdmittedSourceCatalog::new();
    let (sentences, typed_quote_controls) = load_jsonl_sentences(
        &root.join("fixtures/oracles/wording/GATE-WORD-01/v1/pairs.jsonl"),
        &mut catalog,
    );
    let lint = WordingLint::load(&wording_toml)
        .expect("load wording.toml")
        .with_trusted_catalog(catalog);

    // Collect exact diagnostic details if ANY sentence fails so debugging is immediate.
    let mut fn_ids = Vec::new();
    let mut fp_ids = Vec::new();
    for item in &sentences {
        let v = lint.check_segments(item.context, &item.segments);
        if item.should_reject && v.passed {
            fn_ids.push(item.id.clone());
        } else if !item.should_reject && !v.passed {
            let hits: Vec<&str> = v.findings.iter().map(|f| f.rule_id.as_str()).collect();
            fp_ids.push(format!("{} -> {:?}", item.id, hits));
        }
    }

    let score = lint.evaluate_corpus(&sentences);
    assert_eq!(score.banned_denominator, 300, "banned denominator must be 300");
    assert_eq!(score.allowed_denominator, 300, "allowed denominator must be 300");
    assert_eq!(
        score.false_negatives, 0,
        "GATE-WORD-01 requires 0 false negatives; missed: {fn_ids:?}"
    );
    assert!(
        score.false_positives <= 6,
        "GATE-WORD-01 requires <= 2% false positives (<= 6); got {}: {fp_ids:?}",
        score.false_positives
    );
    assert!(
        score.meets_threshold(),
        "GATE-WORD-01 scorecard failed threshold: {score:?}"
    );
    assert_eq!(
        score.per_flag_banned.len(),
        10,
        "all 10 canonical D-02 flag buckets must be populated"
    );
    for (flag_key, &banned_n) in &score.per_flag_banned {
        assert!(banned_n >= 10, "flag bucket {flag_key} has {banned_n} < 10 banned");
        let allowed_n = score.per_flag_allowed.get(flag_key).copied().unwrap_or(0);
        assert!(allowed_n >= 10, "flag bucket {flag_key} has {allowed_n} < 10 allowed");
        assert_eq!(
            score.per_flag_fn.get(flag_key).copied().unwrap_or(0),
            0,
            "flag bucket {flag_key} had false negatives"
        );
    }

    // Verify GATE-FILE-05 subset denominator and 0 FN.
    let (gf_ban, gf_all, gf_fn, gf_fp) = score
        .subset_counts
        .get("GATE-FILE-05")
        .copied()
        .expect("GATE-FILE-05 subset count");
    assert!(gf_ban >= 50 && gf_all >= 50, "GATE-FILE-05 requires >= 50 pairs, got ({gf_ban}, {gf_all})");
    assert_eq!(gf_fn, 0, "GATE-FILE-05 requires 0 FN");
    assert!(gf_fp * 100 <= gf_all * 2, "GATE-FILE-05 FP rate exceeded 2%: {gf_fp}/{gf_all}");

    // Control: every typed_regulation_quote allowed sentence MUST FAIL if supplied as unattributed Authored prose!
    assert!(typed_quote_controls.len() >= 20, "expected >= 20 typed_regulation_quote pairs");
    for (pid, ctx, text) in &typed_quote_controls {
        let as_authored = lint.check_text(*ctx, text);
        assert!(
            !as_authored.passed,
            "typed_regulation_quote control {pid} must trip WordingLint when passed as Authored prose: {text}"
        );
    }

    // Verify sample12.jsonl golden ALSO passes with 0 FN and 0 FP.
    let mut s12_cat = AdmittedSourceCatalog::new();
    let (s12_sentences, _) = load_jsonl_sentences(
        &root.join("fixtures/oracles/wording/GATE-WORD-01/sample12.jsonl"),
        &mut s12_cat,
    );
    let s12_lint = WordingLint::load(&wording_toml)
        .expect("load wording.toml")
        .with_trusted_catalog(s12_cat);
    let s12_score = s12_lint.evaluate_corpus(&s12_sentences);
    assert_eq!(s12_score.banned_denominator, 12);
    assert_eq!(s12_score.allowed_denominator, 12);
    assert_eq!(s12_score.false_negatives, 0);
    assert_eq!(s12_score.false_positives, 0);
    assert!(s12_score.meets_smoke_sample());
}
