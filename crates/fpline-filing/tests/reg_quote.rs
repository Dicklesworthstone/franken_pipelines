//! BD-066 (`GATE-REG-01`, IW-08) unit, metamorphic, golden, and negative tests.
//!
//! Covers every named test case required by BD-066:
//! - `quoted_one_word_drift`
//! - `whitespace_only` (governing `ws-collapse-v1` PASS + `raw_exact_match == false` diagnostic)
//! - `old_quote_new_action` (historic replay PASS; obsolete decision refuses `206 Stale`, NOT `404`)
//! - `canonicalization_logged` (`canonicalization_id == "ws-collapse-v1"`)
//! - `part_without_edition`
//! - `normalisation_scope` (NBSP/tab PASS; hyphen-for-en-dash, straight-for-curly, case, dropped `§`, changed word FAIL)
//! - Metamorphic historical `reg show` immutability and `reg diff` stability after later amendments
//! - Live `registries/reg_citations.toml` + `data/fixtures/bd-066/*.xml` 100% verification.

use std::collections::BTreeMap;
use std::path::PathBuf;

use fpline_filing::ecfr::{EcfrSource, decode_ecfr};
use fpline_filing::reg_quote::{
    CANONICALIZATION_ID, RegCitationCatalog, RegPartPin, RegQuoteError, RegulatoryBasis,
    verify_quote_against_ecfr, ws_collapse_v1,
};
use fpline_time::CivilDate;
use fpline_xbrl::sha256::sha256_bytes;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn live_catalog() -> RegCitationCatalog {
    RegCitationCatalog::load_from_repo_root(&repo_root()).expect("load live reg_citations.toml")
}

fn d(s: &str) -> CivilDate {
    s.parse().expect("valid CivilDate")
}

#[test]
fn live_repo_reg_citations_toml_verifies_100_percent() {
    let catalog = live_catalog();
    let comparisons = catalog.verify_all().expect("all live citations must verify");
    assert!(comparisons.len() >= 12, "expected >= 12 M0 citations");
    for cmp in &comparisons {
        assert_eq!(cmp.canonicalization_id, CANONICALIZATION_ID);
        assert!(cmp.governing_match, "citation {} failed", cmp.citation_id);
        assert!(cmp.matched_locator.is_some());
        assert!(cmp.matched_raw_sha256.is_some());
        assert!(cmp.matched_text_sha256.is_some());
    }
    // Verify at least one citation genuinely exercises ws-collapse-v1 normalization (raw_exact == false)
    // and at least one matches raw-exact == true.
    assert!(
        comparisons.iter().any(|c| !c.raw_exact_match),
        "expected at least one citation exercising whitespace/NBSP normalization diagnostic"
    );
    assert!(
        comparisons.iter().any(|c| c.raw_exact_match),
        "expected at least one citation matching raw_exact == true"
    );
    // Derived title/part set covers Titles 18 (284, 342) and 49 (192) directly from the registry.
    let derived = catalog.derived_title_parts();
    assert!(derived.contains(&(18, "284".into())));
    assert!(derived.contains(&(18, "342".into())));
    assert!(derived.contains(&(49, "192".into())));
}

#[test]
fn quoted_one_word_drift_and_whitespace_only_and_canonicalization_logged() {
    let xml = r#"<DIV5 N="284" TYPE="PART"><DIV8 N="284.13" TYPE="SECTION"><HEAD>§ 284.13 Reporting.</HEAD><P>(d)(1) Capacity&#xA0;postings
	must report all planned and actual service outages.</P></DIV8></DIV5>"#;
    let src = EcfrSource {
        title: 18,
        part: "284".into(),
        edition: d("2026-11-27"),
    };
    let doc = decode_ecfr(xml.as_bytes(), sha256_bytes(xml.as_bytes()), &src).expect("decode");

    // whitespace_only: passes under ws-collapse-v1 while recording raw_exact_match == false diagnostic.
    let ok = verify_quote_against_ecfr(
        &doc,
        "rc_ws_test",
        "18 CFR 284.13(d)(1)",
        "284.13",
        "Capacity postings must report all planned and actual service outages.",
    )
    .expect("verify");
    assert_eq!(ok.canonicalization_id, "ws-collapse-v1");
    assert!(ok.governing_match, "whitespace-only diff must pass under ws-collapse-v1");
    assert!(!ok.raw_exact_match, "raw_exact diagnostic must flag NBSP/newline/tab mismatch");
    assert!(ok.matched_locator.is_some());

    // quoted_one_word_drift: changing a single word fails governing comparison.
    let drift = verify_quote_against_ecfr(
        &doc,
        "rc_drift_test",
        "18 CFR 284.13(d)(1)",
        "284.13",
        "Capacity postings must report all scheduled and actual service outages.",
    )
    .expect("verify");
    assert_eq!(drift.canonicalization_id, "ws-collapse-v1");
    assert!(!drift.governing_match, "one-word drift must FAIL");
    assert!(!drift.raw_exact_match);
    assert!(drift.matched_locator.is_none());
}

#[test]
fn normalisation_scope_matches_bd066_pr4_contract_exactly() {
    // Source paragraph contains NBSP, tab, en-dash (–), curly quotes (“ ”), section sign (§), and mixed case.
    let xml = "<DIV5 N=\"192\" TYPE=\"PART\"><DIV8 N=\"192.933\" TYPE=\"SECTION\"><HEAD>§ 192.933 Scope.</HEAD><P>Under § 192.933\u{00A0}(2026–2031),\t“Immediate” repair applies.</P></DIV8></DIV5>";
    let src = EcfrSource {
        title: 49,
        part: "192".into(),
        edition: d("2026-11-27"),
    };
    let doc = decode_ecfr(xml.as_bytes(), sha256_bytes(xml.as_bytes()), &src).expect("decode");

    // 1. NBSP and tab replaced by regular spaces -> PASSES governing ws-collapse-v1, raw_exact == false.
    let ws_pass = verify_quote_against_ecfr(
        &doc,
        "scope_ws",
        "49 CFR 192.933",
        "192.933",
        "Under § 192.933 (2026–2031), “Immediate” repair applies.",
    )
    .expect("ws pass");
    assert!(ws_pass.governing_match);
    assert!(!ws_pass.raw_exact_match);
    assert_eq!(
        ws_collapse_v1("  a\u{00A0}\t\r\n  b  "),
        "a b"
    );

    // 2. Hyphen (-) in place of en-dash (–) -> MUST FAIL.
    let hyphen_fail = verify_quote_against_ecfr(
        &doc,
        "scope_hyphen",
        "49 CFR 192.933",
        "192.933",
        "Under § 192.933 (2026-2031), “Immediate” repair applies.",
    )
    .expect("hyphen check");
    assert!(!hyphen_fail.governing_match, "hyphen-for-en-dash MUST fail");

    // 3. Straight quotation mark (") in place of curly (“”) -> MUST FAIL.
    let quote_fail = verify_quote_against_ecfr(
        &doc,
        "scope_quote",
        "49 CFR 192.933",
        "192.933",
        "Under § 192.933 (2026–2031), \"Immediate\" repair applies.",
    )
    .expect("quote check");
    assert!(!quote_fail.governing_match, "straight-for-curly quote MUST fail");

    // 4. Case change ("immediate" vs "Immediate") -> MUST FAIL.
    let case_fail = verify_quote_against_ecfr(
        &doc,
        "scope_case",
        "49 CFR 192.933",
        "192.933",
        "Under § 192.933 (2026–2031), “immediate” repair applies.",
    )
    .expect("case check");
    assert!(!case_fail.governing_match, "case change MUST fail");

    // 5. Dropped section sign (§) -> MUST FAIL.
    let sec_fail = verify_quote_against_ecfr(
        &doc,
        "scope_sec",
        "49 CFR 192.933",
        "192.933",
        "Under 192.933 (2026–2031), “Immediate” repair applies.",
    )
    .expect("section sign check");
    assert!(!sec_fail.governing_match, "dropped section sign MUST fail");
}

#[test]
fn part_without_edition_and_missing_part_pin_fail_closed() {
    let missing_ed_toml = r#"
[[citation]]
id = "rc_no_ed"
cite = "18 CFR 284.13(d)(1)"
title = 18
part = "284"
section = "284.13"
owning_row = "§14.11"
quoted_span = "all planned and actual service outages"
"#;
    let err = RegCitationCatalog::from_toml_str_with_loader(missing_ed_toml, |_| Ok(Vec::new()))
        .expect_err("missing edition must fail");
    assert!(matches!(err, RegQuoteError::MissingEdition { ref citation_id } if citation_id == "rc_no_ed"));

    // Citation pointing to an unpinned part fails verify_all with MissingPartPin (270).
    let unpinned_part_toml = r#"
[[citation]]
id = "rc_unpinned"
cite = "40 CFR 98.233(a)"
title = 40
part = "98"
section = "98.233"
edition = "2026-11-27"
owning_row = "§22.10"
quoted_span = "methane emissions"
"#;
    let cat = RegCitationCatalog::from_toml_str_with_loader(unpinned_part_toml, |_| Ok(Vec::new()))
        .expect("parse");
    let err = cat.verify_all().expect_err("unpinned part must fail");
    assert!(matches!(err, RegQuoteError::MissingPartPin { title: 40, ref part, .. } if part == "98"));
    assert_eq!(err.refusal_code(), 270);
}

#[test]
fn old_quote_new_action_emits_206_stale_not_404_while_historical_replay_passes() {
    let catalog = live_catalog();

    // 1. Historical quote at 2025-07-01 still replays cleanly and verifies verbatim.
    let hist_show = catalog
        .show("18 CFR 342.3", Some(d("2025-07-01")))
        .expect("historical show");
    assert_eq!(hist_show.edition, d("2025-07-01"));
    assert!(hist_show.paragraphs[1].text.contains("historical 2021–2026"));

    // 2. Operative decision dated 2026-08-01 citing the superseded 2025-07-01 edition MUST refuse 206 Stale!
    let stale_basis = RegulatoryBasis {
        rule: "18 CFR 342.3(c)".into(),
        title: 18,
        part: "342".into(),
        section: "342.3".into(),
        edition: d("2025-07-01"),
        regime_pending_bannered: false,
        invoking_pending_rule: false,
    };
    let err = catalog
        .check_decision_edition(&stale_basis, d("2026-08-01"), d("2026-08-01"))
        .expect_err("superseded edition must refuse 206");
    assert_eq!(err.refusal_code(), 206, "must emit 206 Stale, never 404");
    assert_eq!(err.refusal_name(), "Stale");

    // 3. Decision dated 2025-10-01 using the 2025-07-01 edition (operative then) PASSES!
    let valid_hist = catalog
        .check_decision_edition(&stale_basis, d("2025-10-01"), d("2026-06-30"))
        .expect("edition valid during 2025-10-01..2026-06-30");
    assert_eq!(valid_hist.edition, d("2025-07-01"));

    // 4. Future effective date (2026-11-25 edition effective 2026-07-01) cannot replace 2025-10-01 duties.
    let future_basis = RegulatoryBasis {
        rule: "18 CFR 342.3(c)".into(),
        title: 18,
        part: "342".into(),
        section: "342.3".into(),
        edition: d("2026-11-25"),
        regime_pending_bannered: false,
        invoking_pending_rule: false,
    };
    let fut_err = catalog
        .check_decision_edition(&future_basis, d("2025-10-01"), d("2025-10-01"))
        .expect_err("future edition cannot replace current duties");
    assert_eq!(fut_err.refusal_code(), 206);
}

#[test]
fn metamorphic_historical_show_and_diff_stay_immutable_after_later_amendment() {
    let catalog = live_catalog();
    let before_show = catalog
        .show("18 CFR 342.3", Some(d("2025-07-01")))
        .expect("hist show before");
    let before_diff = catalog
        .diff("18 CFR 342.3", Some(d("2025-07-01")), Some(d("2026-11-25")))
        .expect("diff before");
    assert_eq!(before_diff.changed_count, 1);
    assert_eq!(before_diff.entries[1].change, "changed");
    assert_eq!(before_diff.entries[0].change, "unchanged");

    // Append a brand-new 2027-07-01 amendment to a cloned catalog.
    let future_xml = r#"<DIV5 N="342" TYPE="PART"><DIV8 N="342.3" TYPE="SECTION"><HEAD>§ 342.3 Indexing.</HEAD><P>(a) Amended 2027 text.</P></DIV8></DIV5>"#.as_bytes();
    let expanded = catalog.with_added_pin(
        RegPartPin {
            title: 18,
            part: "342".into(),
            edition: d("2027-07-01"),
            effective_from: d("2027-07-01"),
            superseded_on: None,
            source_fixture: "memory://2027-07-01.xml".into(),
            source_sha256: sha256_bytes(future_xml),
            provenance: "synthetic_metamorphic_test".into(),
        },
        future_xml.to_vec(),
    );

    let after_show = expanded
        .show("18 CFR 342.3", Some(d("2025-07-01")))
        .expect("hist show after");
    let after_diff = expanded
        .diff("18 CFR 342.3", Some(d("2025-07-01")), Some(d("2026-11-25")))
        .expect("diff after");
    assert_eq!(before_show, after_show, "adding later amendment must not mutate historical show");
    assert_eq!(before_diff, after_diff, "adding later amendment must not mutate existing edition diff");
}

#[test]
fn vintage_unspecified_221_and_phmsa_pending_406_and_in_force_floor() {
    let catalog = live_catalog();

    // Missing --as-of / --from / --to refuses 221 VintageUnspecified.
    assert_eq!(
        catalog.show("18 CFR 284.13", None).expect_err("missing as-of").refusal_code(),
        221
    );
    assert_eq!(
        catalog.diff("18 CFR 342.3", None, Some(d("2026-11-25"))).expect_err("missing from").refusal_code(),
        221
    );
    assert_eq!(
        catalog.diff("18 CFR 342.3", Some(d("2025-07-01")), None).expect_err("missing to").refusal_code(),
        221
    );

    // PHMSA-2025-0019 pending NPRM leaves 49 CFR 192.933 floor governed by the in-force 2026-11-27 edition
    // and attaches regime_pending == true; invoking the pending rule unbannered refuses 406!
    let show_192 = catalog
        .show("49 CFR 192.933", Some(d("2026-11-27")))
        .expect("show 192.933");
    assert!(show_192.regime_pending);
    assert!(
        show_192
            .pending_notices
            .iter()
            .any(|n| n.docket == "PHMSA-2025-0019" && n.fr_cite == "91 FR 42272")
    );
    assert_eq!(show_192.edition, d("2026-11-27"));

    let pending_rows = catalog.list(true);
    assert_eq!(pending_rows.len(), 5, "5 PHMSA-2025-0019 pending rows expected");

    let unbannered_pending = RegulatoryBasis {
        rule: "49 CFR 192.933(a)(1)(i)".into(),
        title: 49,
        part: "192".into(),
        section: "192.933".into(),
        edition: d("2026-11-27"),
        regime_pending_bannered: false,
        invoking_pending_rule: true,
    };
    let err406 = catalog
        .check_decision_edition(&unbannered_pending, d("2026-12-01"), d("2026-12-01"))
        .expect_err("unbannered pending rule must refuse 406");
    assert_eq!(err406.refusal_code(), 406);
    assert_eq!(err406.refusal_name(), "RegimePendingUnbannered");

    // Normal in-force floor decision passes with regime_pending == true flagged.
    let floor_basis = RegulatoryBasis {
        rule: "49 CFR 192.933(a)(1)(i)".into(),
        title: 49,
        part: "192".into(),
        section: "192.933".into(),
        edition: d("2026-11-27"),
        regime_pending_bannered: false,
        invoking_pending_rule: false,
    };
    let verdict = catalog
        .check_decision_edition(&floor_basis, d("2026-12-01"), d("2026-12-01"))
        .expect("in-force floor decision passes");
    assert!(verdict.regime_pending);
    assert_eq!(verdict.floor_in_force_edition, d("2026-11-27"));

    // Empty catalog verify_all edge sanity.
    let empty = RegCitationCatalog::from_parts(Vec::new(), Vec::new(), BTreeMap::new());
    assert!(empty.verify_all().expect("empty ok").is_empty());
}

#[test]
fn pass4a_raw_exact_preference_asof_status_missing_section_and_toml_invariants() {
    let catalog = live_catalog();

    // 1. Historical show at 2025-07-01 sees InForce on 2025-07-01 (before 2026-07-01 supersession),
    //    while still surfacing superseded_on = Some(2026-07-01) metadata.
    let hist = catalog.show("18 CFR 342.3", Some(d("2025-07-01"))).expect("hist show");
    assert_eq!(hist.superseded_on, Some(d("2026-07-01")));
    assert_eq!(hist.paragraphs[0].status.as_str(), "in_force");

    // 2. check_decision_edition MUST reject a fabricated missing section (270 MissingSection).
    let ghost_basis = RegulatoryBasis {
        rule: "18 CFR 342.999".into(),
        title: 18,
        part: "342".into(),
        section: "342.999".into(),
        edition: d("2026-11-25"),
        regime_pending_bannered: false,
        invoking_pending_rule: false,
    };
    let err = catalog
        .check_decision_edition(&ghost_basis, d("2026-12-01"), d("2026-12-01"))
        .expect_err("non-existent section must refuse 270");
    assert_eq!(err.refusal_code(), 270);

    // 3. verify_quote_against_ecfr prefers a later raw_exact paragraph over an earlier ws-only paragraph.
    let xml = "<DIV5 N=\"284\" TYPE=\"PART\"><DIV8 N=\"284.13\" TYPE=\"SECTION\"><P>Exact&#xA0;phrase here.</P><P>Exact phrase here.</P></DIV8></DIV5>";
    let src = EcfrSource { title: 18, part: "284".into(), edition: d("2026-11-27") };
    let doc = decode_ecfr(xml.as_bytes(), sha256_bytes(xml.as_bytes()), &src).expect("decode");
    let cmp = verify_quote_against_ecfr(&doc, "c_pref", "18 CFR 284.13", "284.13", "Exact phrase here.").expect("verify");
    assert!(cmp.governing_match && cmp.raw_exact_match);
    assert_eq!(cmp.matched_paragraph_ordinal, Some(2));

    // 4. Parse rejects pending_nprm without regime_pending=true and section/part mismatch.
    let bad_pending = r#"
[[citation]]
id = "c_bad_pending"
cite = "49 CFR 192.933"
title = 49
part = "192"
section = "192.933"
edition = "2026-11-27"
owning_row = "§6.8"
status = "pending_nprm"
regime_pending = false
pending_docket = "PHMSA-2025-0019"
pending_fr_cite = "91 FR 42272"
pending_comments_close = "2026-09-08"
quoted_span = "repair"
"#;
    assert!(RegCitationCatalog::from_toml_str_with_loader(bad_pending, |_| Ok(Vec::new())).is_err());

    let bad_sec = r#"
[[citation]]
id = "c_bad_sec"
cite = "18 CFR 342.3"
title = 18
part = "284"
section = "342.3"
edition = "2026-11-27"
owning_row = "§19.6"
quoted_span = "refund"
"#;
    assert!(RegCitationCatalog::from_toml_str_with_loader(bad_sec, |_| Ok(Vec::new())).is_err());

    #[cfg(unix)]
    {
        let base = std::env::temp_dir().join(format!("fpline_regq_sym_{}", std::process::id()));
        let ext = std::env::temp_dir().join(format!("fpline_regq_ext_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&ext);
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&ext).unwrap();
        std::fs::write(ext.join("reg_citations.toml"), "").unwrap();
        std::os::unix::fs::symlink(&ext, base.join("registries")).unwrap();
        let Err(e1) = RegCitationCatalog::load_from_repo_root(&base) else {
            panic!("symlinked registries/ must fail closed");
        };
        assert!(format!("{e1}").contains("symlink"), "symlinked registries/ must fail closed: {e1}");

        let _ = std::fs::remove_file(base.join("registries"));
        std::fs::create_dir_all(base.join("registries")).unwrap();
        std::fs::write(ext.join("sec.xml"), b"<sec>x</sec>").unwrap();
        std::os::unix::fs::symlink(&ext, base.join("escape")).unwrap();
        let toml = "schema = 1\nregistry = \"reg_citations\"\ncanonicalization_id = \"ws-collapse-v1\"\n\n[[part_pin]]\ntitle = 18\npart = \"284\"\nedition = \"2026-11-27\"\neffective_from = \"2026-11-27\"\nsource_fixture = \"escape/sec.xml\"\nsource_sha256 = \"sha256:0000000000000000000000000000000000000000000000000000000000000000\"\nprovenance = \"synthetic_ecfr_excerpt_fixture\"\n";
        std::fs::write(base.join("registries").join("reg_citations.toml"), toml).unwrap();
        let Err(e2) = RegCitationCatalog::load_from_repo_root(&base) else {
            panic!("intermediate symlink dir must fail closed");
        };
        assert!(format!("{e2}").contains("symlink"), "intermediate symlink dir must fail closed: {e2}");
        // Wave-10 SD-MED #6 & SD-LOW #16: symlinked repo_root itself and backslash in source_fixture refused!
        let sym_root = std::env::temp_dir().join(format!("fpline_regq_sroot_{}", std::process::id()));
        let _ = std::fs::remove_file(&sym_root);
        std::os::unix::fs::symlink(&base, &sym_root).unwrap();
        let sym_slash = std::path::PathBuf::from(format!("{}/", sym_root.display()));
        for bad_root in [&sym_root, &sym_slash] {
            let Err(e3) = RegCitationCatalog::load_from_repo_root(bad_root) else {
                panic!("symlinked repo_root `{}` must fail closed", bad_root.display());
            };
            assert!(format!("{e3}").contains("symlink"), "got {e3}");
        }
        let Err(e_dd) = RegCitationCatalog::load_from_repo_root(&sym_root.join("registries").join("..")) else {
            panic!("parent-traversal repo_root must fail closed");
        };
        assert!(format!("{e_dd}").contains("parent-traversal"), "got {e_dd}");
        // Wave-11 SD-7/SD-10: create literal backslash file so test proves non-canonical guard, not ENOENT.
        std::fs::write(base.join("escape\\sec.xml"), b"<sec>x</sec>").unwrap();
        let bs_toml = toml.replace("escape/sec.xml", "escape\\\\sec.xml");
        std::fs::write(base.join("registries").join("reg_citations.toml"), bs_toml).unwrap();
        let Err(e_bs) = RegCitationCatalog::load_from_repo_root(&base) else {
            panic!("backslash path must fail closed");
        };
        assert!(format!("{e_bs}").contains("non-canonical"), "got {e_bs}");
        for non_canon in [
            "escape/./sec.xml",
            "escape//sec.xml",
            "escape/sec.xml/",
            "escape/sec.xml/.",
            "escape/sec\t.xml",
            "escape/sec.xml:ads",
            "C:/escape/sec.xml",
            "escape/sec\u{202e}lmx.xml",
            "escape/sec\u{200b}.xml",
            "escape/sec.xml ",
            "escape/sec.xml.",
        ] {
            let nc_toml = toml.replace("escape/sec.xml", non_canon);
            std::fs::write(base.join("registries").join("reg_citations.toml"), nc_toml).unwrap();
            let Err(e_nc) = RegCitationCatalog::load_from_repo_root(&base) else {
                panic!("non-canonical path `{non_canon}` must fail closed");
            };
            assert!(format!("{e_nc}").contains("non-canonical"), "{non_canon}: {e_nc}");
        }
        let _ = std::fs::remove_file(&sym_root);
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&ext);
    }
    let Err(e_empty) = RegCitationCatalog::load_from_repo_root(std::path::Path::new("")) else {
        panic!("empty repo_root must fail closed");
    };
    assert!(format!("{e_empty}").contains("empty"), "got {e_empty}");
}
