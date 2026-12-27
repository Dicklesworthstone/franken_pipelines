//! BD-054: Unit, property, and negative tests for release-pinned `ferc.pudl` staging.

use std::collections::BTreeMap;

use fpline_claim::SourceSha256;
use fpline_core::Digest;
use fpline_core::hash::{hash, sha256_bytes};
use fpline_harvest::pudl::{
    EquivalenceVerdict, KeyMismatchField, OfficialKeyProjection, PUDL_PARSER_ID, PudlArtifactPin,
    PudlAttribution, PudlColumnDef, PudlColumnPeriod, PudlError, PudlEvidenceClass, PudlPeriod,
    PudlReleasePin, PudlReleaseStore, PudlRespondentId, PudlStagedRow, PudlStagingIndex,
    PudlTableLocator, PudlTableSchema, PudlVintage, PudlVintagePolicy,
    parse_iso8601_duration_hours, staged_matches_official,
};
use fpline_time::Instant;

fn attribution() -> PudlAttribution {
    PudlAttribution::new(
        "Catalyst Cooperative PUDL (CC-BY-4.0); FERC Form 2/6 staging extract",
        hash(b"terms-reading:ferc.pudl:v1"),
    )
    .unwrap()
}

fn sha(bytes: &[u8]) -> SourceSha256 {
    SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap()
}

fn sample_pin(tag: &str, bytes: &[u8]) -> PudlReleasePin {
    PudlReleasePin::new(
        tag,
        attribution(),
        vec![PudlArtifactPin {
            artifact_name: "ferc6_xbrl.sqlite".into(),
            url: format!(
                "https://s3.us-west-2.amazonaws.com/pudl.catalyst.coop/{tag}/ferc6_xbrl.sqlite"
            ),
            sha256: sha(bytes),
            size_bytes: bytes.len() as u64,
            retrieved_at: Instant::from_unix_seconds(1_796_000_000),
            receipt_digest: hash(b"harvest-run-receipt:pudl:v2026.11.0"),
        }],
    )
    .unwrap()
}

fn sample_row(artifact_bytes: &[u8]) -> PudlStagedRow {
    PudlStagedRow {
        release_tag: "v2026.11.0".into(),
        artifact_sha256: sha(artifact_bytes),
        respondent: PudlRespondentId::Cid("C000123".into()),
        filing_id: "ferc6-2025-orig".into(),
        filing_name: "C000123_form6_2025_Q4.xbrl".into(),
        pudl_claimed_pub_time: Instant::from_unix_seconds(1_776_500_000),
        period: PudlPeriod::Duration {
            start_date: "2025-01-01".into(),
            end_date: "2025-12-31".into(),
        },
        vintage: PudlVintage::Original,
        line_or_concept: "TotalCostOfService".into(),
        context_id: "ctx_2025_dur".into(),
        dimensions: BTreeMap::from([("system_name_axis".into(), "Mainline".into())]),
        column: PudlColumnPeriod::Current,
        unit: "USD".into(),
        scale: 0,
        raw_token: "145000000".into(),
        locator: PudlTableLocator::XbrlTable {
            table: "raw_ferc6_xbrl__annual_cost_of_service_700".into(),
            row_id: 42,
        },
        attribution: attribution(),
    }
}

fn matching_official(row: &PudlStagedRow) -> OfficialKeyProjection {
    OfficialKeyProjection {
        respondent: row.respondent.clone(),
        filing_id: row.filing_id.clone(),
        filing_name: row.filing_name.clone(),
        publication_time: row.pudl_claimed_pub_time,
        period: row.period.clone(),
        vintage: row.vintage,
        line_or_concept: row.line_or_concept.clone(),
        context_id: row.context_id.clone(),
        dimensions: row.dimensions.clone(),
        column: row.column,
        unit: row.unit.clone(),
        scale: row.scale,
        official_instance_sha256: sha(b"official-ferc6-xbrl-instance-bytes"),
    }
}

#[test]
fn pin_vs_nightly_and_terms_enforcement() {
    let bytes = b"synthetic-pudl-ferc6-sqlite-bytes";
    let ok = sample_pin("v2026.11.0", bytes);
    assert_eq!(ok.release_tag(), "v2026.11.0");

    for bad_tag in ["nightly", "latest", "v2026.11-nightly", "main", "snapshot-1"] {
        let err = PudlReleasePin::new(
            bad_tag,
            attribution(),
            vec![PudlArtifactPin {
                artifact_name: "ferc6_xbrl.sqlite".into(),
                url: format!("https://s3.us-west-2.amazonaws.com/pudl.catalyst.coop/{bad_tag}/ferc6_xbrl.sqlite"),
                sha256: sha(bytes),
                size_bytes: bytes.len() as u64,
                retrieved_at: Instant::from_unix_seconds(1_796_000_000),
                receipt_digest: hash(b"receipt"),
            }],
        )
        .unwrap_err();
        assert!(matches!(err, PudlError::UnpinnedRelease(_)), "{bad_tag}: {err:?}");
    }

    // Valid tag but mutable URL path, query-string tag spoof, or dot-segment traversal -> refused.
    for bad_url in [
        "https://s3.us-west-2.amazonaws.com/pudl.catalyst.coop/nightly/ferc6_xbrl.sqlite",
        "https://s3.us-west-2.amazonaws.com/pudl.catalyst.coop/evil/ferc6_xbrl.sqlite?x=/v2026.11.0/",
        "https://s3.us-west-2.amazonaws.com/pudl.catalyst.coop/v2026.11.0/../other/ferc6_xbrl.sqlite",
    ] {
        let err = PudlReleasePin::new(
            "v2026.11.0",
            attribution(),
            vec![PudlArtifactPin {
                artifact_name: "ferc6_xbrl.sqlite".into(),
                url: bad_url.into(),
                sha256: sha(bytes),
                size_bytes: bytes.len() as u64,
                retrieved_at: Instant::from_unix_seconds(1_796_000_000),
                receipt_digest: hash(b"receipt"),
            }],
        )
        .unwrap_err();
        assert!(matches!(err, PudlError::UnpinnedRelease(_)), "url={bad_url}: {err:?}");
    }

    // Missing AccessTerms witness -> 340 TermsUnresolved.
    let bad_terms = PudlAttribution::new("Catalyst Cooperative CC-BY-4.0", fpline_core::Digest::from_bytes([0; 32]))
        .unwrap_err();
    assert_eq!(bad_terms.refusal_code(), Some(340));
}

#[test]
fn reingest_is_digest_stable_and_same_tag_drift_quarantines_without_overwriting() {
    let bytes = b"pinned-pudl-release-v2026.11.0-ferc6-sqlite";
    let pin = sample_pin("v2026.11.0", bytes);
    let mut store = PudlReleaseStore::new();

    let first = store.ingest_artifact(&pin, "ferc6_xbrl.sqlite", bytes).unwrap();
    let second = store.ingest_artifact(&pin, "ferc6_xbrl.sqlite", bytes).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.cas_blake3, hash(bytes));
    assert_eq!(first.attribution.licence_id, "CC-BY-4.0");
    assert!(store.quarantine_records().is_empty());

    // Changed bytes under the same release tag -> quarantined (FPLINE-REF-242), existing staging intact.
    let drifted = b"mutated-pudl-bytes-under-same-tag";
    let drift_err = store
        .ingest_artifact(&pin, "ferc6_xbrl.sqlite", drifted)
        .unwrap_err();
    assert_eq!(drift_err.refusal_code(), Some(242));
    assert_eq!(drift_err.refusal_title(), Some("SchemaDrift"));
    assert_eq!(store.quarantine_records().len(), 1);
    assert_eq!(
        store.artifact("v2026.11.0", "ferc6_xbrl.sqlite").unwrap().cas_blake3,
        first.cas_blake3
    );

    // Same raw bytes but altered pin sha256 under the same release tag -> also quarantined (242).
    let drifted_pin = sample_pin("v2026.11.0", drifted);
    let pin_drift_err = store
        .ingest_artifact(&drifted_pin, "ferc6_xbrl.sqlite", bytes)
        .unwrap_err();
    assert_eq!(pin_drift_err.refusal_code(), Some(242));
    assert_eq!(store.quarantine_records().len(), 2);

    // Table schema fingerprinting & schema drift quarantine.
    let s1 = PudlTableSchema::new(
        "raw_ferc6_xbrl__annual_cost_of_service_700",
        PUDL_PARSER_ID,
        vec![
            PudlColumnDef { name: "entity_id".into(), declared_type: "TEXT".into(), nullable: false },
            PudlColumnDef { name: "total_cost_of_service".into(), declared_type: "NUMERIC".into(), nullable: true },
        ],
    )
    .unwrap();
    let fp1 = store.register_schema("v2026.11.0", s1.clone()).unwrap();
    assert_eq!(store.register_schema("v2026.11.0", s1).unwrap(), fp1);

    let s2 = PudlTableSchema::new(
        "raw_ferc6_xbrl__annual_cost_of_service_700",
        PUDL_PARSER_ID,
        vec![
            PudlColumnDef { name: "entity_id".into(), declared_type: "TEXT".into(), nullable: false },
            PudlColumnDef { name: "total_cost_of_service_usd".into(), declared_type: "NUMERIC".into(), nullable: true },
        ],
    )
    .unwrap();
    let s_err = store.register_schema("v2026.11.0", s2).unwrap_err();
    assert_eq!(s_err.refusal_code(), Some(242));
    assert_eq!(store.quarantine_records().len(), 3);
    assert_eq!(
        store
            .schema("v2026.11.0", "raw_ferc6_xbrl__annual_cost_of_service_700")
            .unwrap()
            .fingerprint(),
        fp1
    );
}

#[test]
fn key_equivalence_requires_every_official_identity_field_and_forbids_oracle_use() {
    let bytes = b"pinned-pudl-bytes";
    let row = sample_row(bytes);
    assert_eq!(row.evidence_class(), PudlEvidenceClass::ReportedStagingOnly);
    assert!(!row.is_oracle_eligible());
    assert_eq!(row.forbid_oracle_use("KA-RB-01R").unwrap_err().refusal_code(), Some(270));
    assert_eq!(row.forbid_oracle_use("KA-RB-05").unwrap_err().refusal_code(), Some(270));

    let base_official = matching_official(&row);
    assert!(staged_matches_official(&row, &base_official).unwrap().is_matched());

    // Mutate each of the 12 official key fields in turn while preserving the headline raw_token.
    #[allow(clippy::type_complexity)]
    let mutations: Vec<(KeyMismatchField, Box<dyn Fn(&mut OfficialKeyProjection)>)> = vec![
        (KeyMismatchField::Respondent, Box::new(|o| o.respondent = PudlRespondentId::Cid("C999999".into()))),
        (KeyMismatchField::FilingId, Box::new(|o| o.filing_id = "ferc6-2025-other".into())),
        (KeyMismatchField::FilingName, Box::new(|o| o.filing_name = "other_file.xbrl".into())),
        (KeyMismatchField::PublicationTime, Box::new(|o| o.publication_time = Instant::from_unix_seconds(1_776_500_001))),
        (KeyMismatchField::Period, Box::new(|o| o.period = PudlPeriod::Duration { start_date: "2024-01-01".into(), end_date: "2024-12-31".into() })),
        (KeyMismatchField::Vintage, Box::new(|o| o.vintage = PudlVintage::Resubmission { sequence: 1 })),
        (KeyMismatchField::LineOrConcept, Box::new(|o| o.line_or_concept = "TotalRevenue".into())),
        (KeyMismatchField::ContextId, Box::new(|o| o.context_id = "ctx_other".into())),
        (KeyMismatchField::Dimensions, Box::new(|o| { o.dimensions.insert("system_name_axis".into(), "Lateral".into()); })),
        (KeyMismatchField::Column, Box::new(|o| o.column = PudlColumnPeriod::Prior)),
        (KeyMismatchField::Unit, Box::new(|o| o.unit = "MCF".into())),
        (KeyMismatchField::Scale, Box::new(|o| o.scale = 3)),
    ];

    for (expected_field, mutate) in mutations {
        let mut altered = base_official.clone();
        mutate(&mut altered);
        let verdict = staged_matches_official(&row, &altered).unwrap();
        assert_eq!(
            verdict,
            EquivalenceVerdict::Mismatch {
                mismatched_fields: vec![expected_field]
            }
        );
    }

    // All-zero official_instance_sha256 is structurally refused by SourceSha256::parse_hex.
    assert!(SourceSha256::parse_hex(&"00".repeat(32)).is_err());
}

#[test]
fn duration_instant_join_and_bd075_binding() {
    let bytes = b"pinned-ferc6-xbrl-for-bd075";
    let pin = sample_pin("v2026.11.0", bytes);
    let mut store = PudlReleaseStore::new();
    store.ingest_artifact(&pin, "ferc6_xbrl.sqlite", bytes).unwrap();

    let dur_row = sample_row(bytes);
    let mut inst_row = dur_row.clone();
    inst_row.period = PudlPeriod::Instant { date: "2025-12-31".into() };
    inst_row.line_or_concept = "RateBase".into();
    inst_row.context_id = "ctx_2025_inst".into();
    inst_row.locator = PudlTableLocator::XbrlTable {
        table: "raw_ferc6_xbrl__annual_cost_of_service_700".into(),
        row_id: 43,
    };

    // Seed an unmatched staged row with wrong filing_id and a verified Prior-column instant row;
    // neither may join with the Current-column duration row.
    let mut unmatched_inst = inst_row.clone();
    unmatched_inst.filing_id = "unverified-rogue-filing".into();
    let mut prior_inst = inst_row.clone();
    prior_inst.column = PudlColumnPeriod::Prior;
    prior_inst.context_id = "ctx_2025_inst_prior".into();

    let mut idx = PudlStagingIndex::new("v2026.11.0", PUDL_PARSER_ID, attribution()).unwrap();
    idx.insert(dur_row.clone()).unwrap();
    idx.insert(inst_row.clone()).unwrap();
    idx.insert(unmatched_inst).unwrap();
    idx.insert(prior_inst.clone()).unwrap();

    let official_keys = vec![
        matching_official(&dur_row),
        matching_official(&inst_row),
        matching_official(&prior_inst),
    ];
    let joined = idx
        .join_page700_duration_to_instant(
            &official_keys,
            Some("TotalCostOfService"),
            Some("RateBase"),
        )
        .unwrap();
    assert_eq!(joined.len(), 1);
    assert_eq!(joined[0].year, 2025);
    assert_eq!(joined[0].end_date, "2025-12-31");
    assert_eq!(joined[0].duration_row_digest, dur_row.canonical_digest());
    assert_eq!(joined[0].instant_row_digest, inst_row.canonical_digest());

    let binding = idx.bd075_binding(&store, "ferc6_xbrl.sqlite").unwrap();
    assert_eq!(binding.release_tag, "v2026.11.0");
    assert_eq!(binding.artifact_sha256, sha(bytes));
    assert_eq!(binding.staging_index_digest, idx.index_digest());
    assert_eq!(binding.attribution.licence_id, "CC-BY-4.0");
}

#[test]
fn vintage_pair_dbf_locator_iso_duration_and_row_order_invariance() {
    let bytes = b"northwest-2026-08-20-pudl-release";
    let mut orig = sample_row(bytes);
    orig.respondent = PudlRespondentId::Cid("C000059".into());
    orig.filing_id = "nw-2026-08-20-orig".into();
    orig.filing_name = "northwest_form2_2025_orig.xbrl".into();
    orig.pudl_claimed_pub_time = Instant::from_unix_seconds(1_787_184_000);
    orig.vintage = PudlVintage::Original;
    orig.raw_token = "PT8685H".into();
    assert_eq!(parse_iso8601_duration_hours(&orig.raw_token).unwrap(), 8685);
    assert_eq!(parse_iso8601_duration_hours("P1DT2H").unwrap(), 26);
    assert!(parse_iso8601_duration_hours("8685H").is_err());

    let mut resub = orig.clone();
    resub.filing_id = "nw-2026-08-20-resub".into();
    resub.filing_name = "northwest_form2_2025_resub.xbrl".into();
    resub.pudl_claimed_pub_time = Instant::from_unix_seconds(1_787_270_400);
    resub.vintage = PudlVintage::Resubmission { sequence: 1 };

    let mut dbf = sample_row(bytes);
    dbf.respondent = PudlRespondentId::DbfRespondent(42);
    dbf.locator = PudlTableLocator::LegacyDbf {
        table: "ferc2_dbf__f2_s3_gas_comp_stn".into(),
        respondent_id: 42,
        record_number: 108,
        row_number: Some(12),
        column_name: "hours_in_operation".into(),
    };

    let mut idx_a = PudlStagingIndex::new("v2026.11.0", PUDL_PARSER_ID, attribution()).unwrap();
    idx_a.insert(orig.clone()).unwrap();
    idx_a.insert(resub.clone()).unwrap();
    idx_a.insert(dbf.clone()).unwrap();

    let mut idx_b = PudlStagingIndex::new("v2026.11.0", PUDL_PARSER_ID, attribution()).unwrap();
    idx_b.insert(dbf.clone()).unwrap();
    idx_b.insert(resub.clone()).unwrap();
    idx_b.insert(orig.clone()).unwrap();

    // Property: row reordering leaves staging-index digest bit-identical.
    assert_eq!(idx_a.index_digest(), idx_b.index_digest());

    // Multi-vintage query without policy -> 221 VintageUnspecified.
    let nw = PudlRespondentId::Cid("C000059".into());
    let err = idx_a.query_respondent(&nw, None).unwrap_err();
    assert_eq!(err.refusal_code(), Some(221));
    assert_eq!(err.refusal_title(), Some("VintageUnspecified"));

    // Explicit vintage policies preserve both Northwest vintages.
    assert_eq!(idx_a.query_respondent(&nw, Some(PudlVintagePolicy::AllVintages)).unwrap().len(), 2);
    assert_eq!(idx_a.query_respondent(&nw, Some(PudlVintagePolicy::OriginalOnly)).unwrap().len(), 1);
    let latest = idx_a.query_respondent(&nw, Some(PudlVintagePolicy::LatestPublished)).unwrap();
    assert_eq!(latest.len(), 1);
    assert_eq!(latest[0].vintage, PudlVintage::Resubmission { sequence: 1 });

    // Legacy DBF locator preserved.
    let dbf_rows = idx_a.query_respondent(&PudlRespondentId::DbfRespondent(42), None).unwrap();
    assert_eq!(dbf_rows.len(), 1);
    assert!(matches!(dbf_rows[0].locator, PudlTableLocator::LegacyDbf { respondent_id: 42, .. }));

    // Multi-year LatestPublished keeps the latest vintage for EACH reporting period (FY2024 + FY2025).
    let mut fy24 = orig.clone();
    fy24.filing_id = "nw-2025-04-18-orig".into();
    fy24.filing_name = "northwest_form2_2024_orig.xbrl".into();
    fy24.pudl_claimed_pub_time = Instant::from_unix_seconds(1_744_934_400);
    fy24.period = PudlPeriod::Duration {
        start_date: "2024-01-01".into(),
        end_date: "2024-12-31".into(),
    };
    idx_a.insert(fy24).unwrap();
    let multi_year_latest = idx_a
        .query_respondent(&nw, Some(PudlVintagePolicy::LatestPublished))
        .unwrap();
    assert_eq!(multi_year_latest.len(), 2);

    // Impossible calendar dates & blank dimensions refused; leap day accepted.
    for bad_date in ["2025-02-29", "2025-02-31", "2025-04-31"] {
        let mut bad = sample_row(bytes);
        bad.period = PudlPeriod::Instant { date: bad_date.into() };
        assert!(bad.validate().is_err(), "expected invalid date {bad_date}");
    }
    let mut leap = sample_row(bytes);
    leap.period = PudlPeriod::Instant { date: "2024-02-29".into() };
    assert!(leap.validate().is_ok());

    let mut bad_dim = sample_row(bytes);
    bad_dim.dimensions.insert("axis".into(), "   ".into());
    assert!(bad_dim.validate().is_err());
}
