//! BD-051: Unit, property, metamorphic, negative, and synthetic KA-DATA-04 / GATE-CORE-10
//! tests for `fpline_harvest::vintage` (vintages, amendment edges, `SchemaFingerprint`
//! quarantine `FPLINE-REF-242`, freshness vs. transport health, and operational/historical as-of reads).

use std::collections::BTreeSet;

use fpline_claim::SourceSha256;
use fpline_core::Digest;
use fpline_core::hash::{hash, sha256_bytes};
use fpline_harvest::vintage::{
    AdmissionCoordinate, AmendmentEdge, AmendmentScope, AsOfQueryOptions, AsOfReadMode,
    AsOfResolution, AvailabilityWindow, FactDisposition, HarvestEvidenceClass, HarvestFactRecord,
    HarvestVintagePolicy, ProvenanceChain, ReadLabel, ReportingInterval, SchemaStructure,
    SourceDelta, SourceFreshnessPolicy, VintageError, VintageSeriesKey, VintageSeriesStore,
};
use fpline_time::Instant;

fn sha(tag: &[u8]) -> SourceSha256 {
    SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(tag)).to_hex()).unwrap()
}

fn series(source: &str, resp: &str, sched: &str, concept: &str) -> VintageSeriesKey {
    VintageSeriesKey {
        source_key: source.into(),
        respondent_id: resp.into(),
        schedule: sched.into(),
        concept_or_line: concept.into(),
        period_key: "2025".into(),
    }
}

fn prov(raw: &[u8], parser_ver: &str, locator: &str, tok: &str, unit: &str) -> ProvenanceChain {
    ProvenanceChain {
        raw_sha256: sha(raw),
        cas_blake3: hash(raw),
        harvest_receipt_digest: hash(b"rcpt:harvest:v1"),
        parser_id: "xbrl_form2".into(),
        parser_version: parser_ver.into(),
        locator: locator.into(),
        raw_token: tok.into(),
        unit: unit.into(),
        transform_chain: vec!["parse_xbrl_fact".into()],
    }
}

#[allow(clippy::too_many_arguments)]
fn make_fact(
    s: VintageSeriesKey,
    vintage_id: &str,
    is_original: bool,
    avail: Option<AvailabilityWindow>,
    retrieved: i64,
    seq: u64,
    schema_fp: Digest,
    val: &str,
) -> HarvestFactRecord {
    let raw = format!("{}:{}:{val}", s.display_key(), vintage_id).into_bytes();
    HarvestFactRecord {
        series: s,
        vintage_id: vintage_id.into(),
        is_original,
        reporting_interval: ReportingInterval::new(1_735_689_600, 1_767_225_599).unwrap(),
        public_availability: avail,
        private_receipt_lag_secs: None,
        posting_deadline_unix_secs: None,
        retrieved_at: Instant::from_unix_seconds(retrieved),
        admission: AdmissionCoordinate {
            parser_id: "xbrl_form2".into(),
            parser_version: "1.0.0".into(),
            admission_seq: seq,
            anchor_id: format!("anc_{seq:016x}"),
            // This synthetic fixture explicitly declares recipient availability
            // alongside publication; production adapters must supply its own
            // scoped delivery evidence. Tests below separate the two clocks.
            available_to_decider: avail,
        },
        evidence_class: HarvestEvidenceClass::OfficialFiling,
        schema_fingerprint: schema_fp,
        disposition: FactDisposition::Value {
            raw_token: val.into(),
            unit: "Dth".into(),
            canonical_value: val.into(),
        },
        provenance: Some(prov(&raw, "1.0.0", "xbrl:fact#1", val, "Dth")),
        order_refs: BTreeSet::new(),
    }
}

#[test]
fn unit_support_vs_availability_straddle_unordered_and_no_policy() {
    let mut store = VintageSeriesStore::new();
    let fp = store
        .register_admitted_schema(
            "cer.throughput",
            &SchemaStructure::Tabular {
                columns: vec![("gas_day".into(), "DATE".into()), ("vol".into(), "NUMERIC".into())],
            },
            Instant::from_unix_seconds(1_760_000_000),
            hash(b"golden:cer:v1"),
        )
        .unwrap();

    // 1. support_vs_availability: CER gas day (Jan 1) vs publication time (Jan 20) kept separate.
    let cer_s = series("cer.throughput", "alliance", "daily", "throughput");
    let mut cer_row = make_fact(
        cer_s.clone(),
        "cer-2026-01-20",
        true,
        Some(AvailabilityWindow::exact(1_768_867_200)), // 2026-01-20
        1_768_953_600,
        1,
        fp,
        "1450000",
    );
    cer_row.reporting_interval = ReportingInterval::new(1_767_225_600, 1_767_311_999).unwrap();
    cer_row.posting_deadline_unix_secs = Some(1_769_000_000); // later deadline never excludes early posting
    store.ingest_fact(cer_row).unwrap();

    // Before publication (Jan 10): excluded despite gas day being Jan 1.
    let before = store
        .query_as_of(
            &cer_s,
            &AsOfReadMode::OperationalAsKnownAt {
                cut_seq: 10,
                decision_time: Instant::from_unix_seconds(1_768_003_200),
                force_vintage: None,
            },
            &AsOfQueryOptions::default(),
        )
        .unwrap();
    assert_eq!(before.label, ReadLabel::OperationalAsKnownAt);
    assert_eq!(before.resolution, AsOfResolution::Empty);

    // At actual acquisition (Jan 21, still before D+deadline): admitted
    // (GATE-CORE-10 §9.8 early posting). Publication alone cannot move the later
    // acquisition into the Jan 20 operational information set.
    let at_receipt = store
        .query_as_of(
            &cer_s,
            &AsOfReadMode::OperationalAsKnownAt {
                cut_seq: 10,
                decision_time: Instant::from_unix_seconds(1_768_953_600),
                force_vintage: None,
            },
            &AsOfQueryOptions::default(),
        )
        .unwrap();
    assert_eq!(at_receipt.require_resolved().unwrap().vintage_id, "cer-2026-01-20");

    // 2. straddle_excluded: interval [a, b] with a <= t < b excluded; forced -> 208 AvailabilityLookahead.
    let s2 = series("ferc.form2", "C000640", "p.521", "line_1");
    let fp2 = store
        .register_admitted_schema(
            "ferc.form2",
            &SchemaStructure::XbrlTaxonomy {
                taxonomy_version: "2025-v1".into(),
                entry_point: "ferc-form2-2025.xsd".into(),
            },
            Instant::from_unix_seconds(1_760_000_000),
            hash(b"golden:form2:v1"),
        )
        .unwrap();
    let straddle = make_fact(
        s2.clone(),
        "v-straddle",
        true,
        Some(AvailabilityWindow::new(1_770_000_000, 1_770_003_600).unwrap()),
        1_770_001_000,
        2,
        fp2,
        "100",
    );
    store.ingest_fact(straddle).unwrap();
    let cut_mid = Instant::from_unix_seconds(1_770_001_800);
    let excl = store
        .query_as_of(
            &s2,
            &AsOfReadMode::OperationalAsKnownAt {
                cut_seq: 10,
                decision_time: cut_mid,
                force_vintage: None,
            },
            &AsOfQueryOptions::default(),
        )
        .unwrap();
    assert_eq!(excl.resolution, AsOfResolution::Empty);

    let forced_err = store
        .query_as_of(
            &s2,
            &AsOfReadMode::OperationalAsKnownAt {
                cut_seq: 10,
                decision_time: cut_mid,
                force_vintage: Some("v-straddle".into()),
            },
            &AsOfQueryOptions::default(),
        )
        .unwrap_err();
    assert_eq!(forced_err.refusal_code(), Some(208));
    assert_eq!(forced_err.refusal_title(), Some("AvailabilityLookahead"));

    // 3. unordered_conflicted & no_policy (221) -> never broken by retrieved_at!
    let s3 = series("ferc.form2", "C000640", "p.331", "line_9");
    store
        .ingest_fact(make_fact(
            s3.clone(),
            "v-alpha",
            true,
            Some(AvailabilityWindow::exact(1_770_000_000)),
            1_770_000_010,
            3,
            fp2,
            "500",
        ))
        .unwrap();
    store
        .ingest_fact(make_fact(
            s3.clone(),
            "v-beta",
            false,
            Some(AvailabilityWindow::exact(1_770_000_100)),
            1_770_999_999, // later retrieval time MUST NOT break revision order!
            4,
            fp2,
            "600",
        ))
        .unwrap();

    // Missing VintagePolicy on multi-vintage series -> 221 VintageUnspecified.
    let no_pol = store
        .query_as_of(
            &s3,
            &AsOfReadMode::OperationalAsKnownAt {
                cut_seq: 10,
                decision_time: Instant::from_unix_seconds(1_775_000_000),
                force_vintage: None,
            },
            &AsOfQueryOptions { policy: None, ..Default::default() },
        )
        .unwrap_err();
    assert_eq!(no_pol.refusal_code(), Some(221));

    // Unordered eligible vintages -> Conflicted; decision use -> 207 Conflicted.
    let conf = store
        .query_as_of(
            &s3,
            &AsOfReadMode::OperationalAsKnownAt {
                cut_seq: 10,
                decision_time: Instant::from_unix_seconds(1_775_000_000),
                force_vintage: None,
            },
            &AsOfQueryOptions::default(),
        )
        .unwrap();
    assert!(matches!(conf.resolution, AsOfResolution::Conflicted { .. }));
    assert_eq!(conf.require_resolved().unwrap_err().refusal_code(), Some(207));
}

#[test]
fn partial_amendment_northwest_nil_withdrawal_ambiguous_and_parser_rerun() {
    let mut store = VintageSeriesStore::new();
    let fp = store
        .register_admitted_schema(
            "ferc.form2",
            &SchemaStructure::XbrlTaxonomy {
                taxonomy_version: "2025-v1".into(),
                entry_point: "ferc-form2-2025.xsd".into(),
            },
            Instant::from_unix_seconds(1_760_000_000),
            hash(b"golden:form2:v1"),
        )
        .unwrap();

    // Synthetic Northwest (C000640) 2026-08-20 partial amendment: p.521 & p.331 amended; p.520 unchanged.
    let p520 = series("ferc.form2", "C000640", "p.520", "total_deliveries");
    let p521 = series("ferc.form2", "C000640", "p.521", "fuel_used");
    let p331 = series("ferc.form2", "C000640", "p.331", "station_expense");
    let orig_t = 1_776_470_400; // 2026-04-18
    let resub_t = 1_787_097_600; // 2026-08-20

    store.ingest_fact(make_fact(p520.clone(), "nw-orig", true, Some(AvailabilityWindow::exact(orig_t)), orig_t + 60, 1, fp, "900000")).unwrap();
    store.ingest_fact(make_fact(p521.clone(), "nw-orig", true, Some(AvailabilityWindow::exact(orig_t)), orig_t + 60, 2, fp, "12000")).unwrap();
    store.ingest_fact(make_fact(p331.clone(), "nw-orig", true, Some(AvailabilityWindow::exact(orig_t)), orig_t + 60, 3, fp, "450000")).unwrap();

    store.ingest_fact(make_fact(p521.clone(), "nw-resub", false, Some(AvailabilityWindow::exact(resub_t)), resub_t + 60, 4, fp, "12850")).unwrap();
    store.ingest_fact(make_fact(p331.clone(), "nw-resub", false, Some(AvailabilityWindow::exact(resub_t)), resub_t + 60, 5, fp, "462000")).unwrap();

    // Ambiguous overlay refused.
    assert!(matches!(
        store.record_amendment(AmendmentEdge {
            source_key: "ferc.form2".into(),
            respondent_id: "C000640".into(),
            from_vintage_id: "nw-orig".into(),
            to_vintage_id: "nw-resub".into(),
            scope: AmendmentScope::Ambiguous,
            recorded_at_seq: 6,
        }),
        Err(VintageError::AmbiguousAmendment(_))
    ));

    // Named-schedule amendment affecting ONLY p.521 and p.331.
    store
        .record_amendment(AmendmentEdge {
            source_key: "ferc.form2".into(),
            respondent_id: "C000640".into(),
            from_vintage_id: "nw-orig".into(),
            to_vintage_id: "nw-resub".into(),
            scope: AmendmentScope::NamedSchedules(BTreeSet::from(["p.521".into(), "p.331".into()])),
            recorded_at_seq: 6,
        })
        .unwrap();

    // Cut BEFORE 2026-08-20 returns original p.521, p.331, and p.520.
    let pre = AsOfReadMode::OperationalAsKnownAt {
        cut_seq: 10,
        decision_time: Instant::from_unix_seconds(resub_t - 1),
        force_vintage: None,
    };
    assert_eq!(store.query_as_of(&p521, &pre, &AsOfQueryOptions::default()).unwrap().require_resolved().unwrap().vintage_id, "nw-orig");
    assert_eq!(store.query_as_of(&p331, &pre, &AsOfQueryOptions::default()).unwrap().require_resolved().unwrap().vintage_id, "nw-orig");
    assert_eq!(store.query_as_of(&p520, &pre, &AsOfQueryOptions::default()).unwrap().require_resolved().unwrap().vintage_id, "nw-orig");

    // After acquisition of the 2026-08-20 filing, revised p.521 & p.331 become
    // operationally eligible while p.520 keeps `nw-orig`.
    let post = AsOfReadMode::OperationalAsKnownAt {
        cut_seq: 10,
        decision_time: Instant::from_unix_seconds(resub_t + 60),
        force_vintage: None,
    };
    assert_eq!(store.query_as_of(&p521, &post, &AsOfQueryOptions::default()).unwrap().require_resolved().unwrap().vintage_id, "nw-resub");
    assert_eq!(store.query_as_of(&p331, &post, &AsOfQueryOptions::default()).unwrap().require_resolved().unwrap().vintage_id, "nw-resub");
    assert_eq!(store.query_as_of(&p520, &post, &AsOfQueryOptions::default()).unwrap().require_resolved().unwrap().vintage_id, "nw-orig");

    // `survey vintage diff` reports ONLY changed schedules (p.521 & p.331); unaffected p.520 carries forward!
    let diffs = store.diff_vintages("ferc.form2", "C000640", "nw-orig", "nw-resub");
    let diff_scheds: BTreeSet<&str> = diffs.iter().map(|d| d.schedule.as_str()).collect();
    assert_eq!(diff_scheds, BTreeSet::from(["p.521", "p.331"]));

    // AsOriginallyFiled policy returns `nw-orig` even after resubmission.
    let orig_only = store
        .query_as_of(
            &p521,
            &post,
            &AsOfQueryOptions {
                policy: Some(HarvestVintagePolicy::AsOriginallyFiled),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(orig_only.require_resolved().unwrap().vintage_id, "nw-orig");

    // Cycle-forming amendment edge is rejected.
    assert!(store
        .record_amendment(AmendmentEdge {
            source_key: "ferc.form2".into(),
            respondent_id: "C000640".into(),
            from_vintage_id: "nw-resub".into(),
            to_vintage_id: "nw-orig".into(),
            scope: AmendmentScope::NamedSchedules(BTreeSet::from(["p.521".into()])),
            recorded_at_seq: 10,
        })
        .is_err());

    // Explicit historical vintage in HistoricalPublicAsOf still refuses lookahead (208).
    let lookahead_hist = store
        .query_as_of(
            &p521,
            &AsOfReadMode::HistoricalPublicAsOf {
                public_time: Instant::from_unix_seconds(resub_t - 1),
            },
            &AsOfQueryOptions {
                explicit_historical_vintage: Some("nw-resub".into()),
                ..Default::default()
            },
        )
        .unwrap_err();
    assert_eq!(lookahead_hist.refusal_code(), Some(208));

    // nil_and_withdrawal preserved as first-class states, never deletions or silent reverts.
    let s_nil = series("ferc.form2", "C000640", "p.521", "optional_line");
    let mut f_nil = make_fact(s_nil.clone(), "v1", true, Some(AvailabilityWindow::exact(orig_t)), orig_t, 7, fp, "0");
    f_nil.disposition = FactDisposition::ExplicitNil;
    store.ingest_fact(f_nil).unwrap();
    let mut f_wd = make_fact(s_nil.clone(), "v2", false, Some(AvailabilityWindow::exact(resub_t)), resub_t, 8, fp, "0");
    f_wd.disposition = FactDisposition::Withdrawn { reason: "issuer_withdrawn".into() };
    store.ingest_fact(f_wd).unwrap();
    store.record_amendment(AmendmentEdge {
        source_key: "ferc.form2".into(),
        respondent_id: "C000640".into(),
        from_vintage_id: "v1".into(),
        to_vintage_id: "v2".into(),
        scope: AmendmentScope::FullReplacement,
        recorded_at_seq: 9,
    }).unwrap();
    assert_eq!(
        store.query_as_of(&s_nil, &pre, &AsOfQueryOptions::default()).unwrap().require_resolved().unwrap().disposition,
        FactDisposition::ExplicitNil
    );
    assert!(matches!(
        store.query_as_of(&s_nil, &post, &AsOfQueryOptions::default()).unwrap().require_resolved().unwrap().disposition,
        FactDisposition::Withdrawn { .. }
    ));

    // parser_rerun_old_anchor: parser v2 re-extracts `nw-orig` at seq=11; old cut seq=5 stays on v1.0.0;
    // newer cut seq=12 preserves exact same source vintage `nw-orig` (never creates a new vintage).
    let mut rerun = make_fact(p520.clone(), "nw-orig", true, Some(AvailabilityWindow::exact(orig_t)), orig_t + 9999, 11, fp, "900000");
    rerun.admission.parser_version = "2.0.0".into();
    store.ingest_fact(rerun).unwrap();
    let old_cut = store.query_as_of(
        &p520,
        &AsOfReadMode::OperationalAsKnownAt { cut_seq: 5, decision_time: Instant::from_unix_seconds(resub_t), force_vintage: None },
        &AsOfQueryOptions::default(),
    ).unwrap();
    assert_eq!(old_cut.require_resolved().unwrap().admission.parser_version, "1.0.0");
    let new_cut = store.query_as_of(
        &p520,
        &AsOfReadMode::OperationalAsKnownAt { cut_seq: 12, decision_time: Instant::from_unix_seconds(resub_t), force_vintage: None },
        &AsOfQueryOptions::default(),
    ).unwrap();
    assert_eq!(new_cut.require_resolved().unwrap().admission.parser_version, "2.0.0");
    assert_eq!(new_cut.require_resolved().unwrap().vintage_id, "nw-orig");
    assert_eq!(store.list_vintages(&p520), vec!["nw-orig"]);
}

#[test]
fn schema_quarantine_freshness_ebb_provenance_reparse_and_ka_failure() {
    let mut store = VintageSeriesStore::new();
    let fp1 = store
        .register_admitted_schema(
            "ferc.pudl",
            &SchemaStructure::Tabular {
                columns: vec![("cid".into(), "TEXT".into()), ("cos".into(), "NUMERIC".into())],
            },
            Instant::from_unix_seconds(1_760_000_000),
            hash(b"golden:pudl:v1"),
        )
        .unwrap();
    let fp2 = SchemaStructure::Tabular {
        columns: vec![("cid".into(), "TEXT".into()), ("cos_usd".into(), "NUMERIC".into())],
    }
    .structure_hash()
    .unwrap();

    let s = series("ferc.pudl", "C000123", "p.700", "cos");
    let (d1, q1) = store.ingest_fact(make_fact(s.clone(), "v1", true, Some(AvailabilityWindow::exact(1_760_000_000)), 1_760_000_010, 1, fp1, "100")).unwrap();
    assert!(!q1);
    assert_ne!(d1, Digest::from_bytes([0; 32]));

    // fingerprint_change: new schema quarantines new fact -> 242 SchemaDrift on decision use.
    let s_new = series("ferc.pudl", "C000123", "p.700", "rev");
    let (_, q2) = store.ingest_fact(make_fact(s_new.clone(), "v2", true, Some(AvailabilityWindow::exact(1_761_000_000)), 1_761_000_010, 2, fp2, "200")).unwrap();
    assert!(q2);
    assert!(store.deltas().iter().any(|d| matches!(d, SourceDelta::SchemaQuarantined { source_key, .. } if source_key == "ferc.pudl")));

    let mode = AsOfReadMode::OperationalAsKnownAt {
        cut_seq: 10,
        decision_time: Instant::from_unix_seconds(1_762_000_000),
        force_vintage: None,
    };
    let drift_err = store.query_as_of(&s_new, &mode, &AsOfQueryOptions::default()).unwrap_err();
    assert_eq!(drift_err.refusal_code(), Some(242));

    // Old fact remains available for historical replay even while new schema is quarantined!
    assert_eq!(store.query_as_of(&s, &mode, &AsOfQueryOptions::default()).unwrap().require_resolved().unwrap().vintage_id, "v1");

    // Revalidating exact new fingerprint after goldens pass lifts quarantine.
    store.revalidate_schema("ferc.pudl", fp2, hash(b"golden:pudl:v2"), Instant::from_unix_seconds(1_762_000_100), 3).unwrap();
    assert_eq!(store.query_as_of(&s_new, &mode, &AsOfQueryOptions::default()).unwrap().require_resolved().unwrap().vintage_id, "v2");

    // stale_boundary & not_modified_after_expected_update (§47.10).
    store.set_freshness_policy("ferc.pudl", SourceFreshnessPolicy::new(86_400, 3_600).unwrap()).unwrap();
    store.record_complete_coverage("ferc.pudl", Instant::from_unix_seconds(1_762_000_000), BTreeSet::new()).unwrap();
    // 304 Not Modified at +89_900s NEVER advances coverage!
    store.record_transport_not_modified("ferc.pudl", Instant::from_unix_seconds(1_762_089_900)).unwrap();
    assert_eq!(store.dataset_coverage("ferc.pudl").unwrap().last_complete_validated_at, Some(Instant::from_unix_seconds(1_762_000_000)));
    // Exactly at window + tolerance (90_000s): fresh.
    let fresh_opts = AsOfQueryOptions { check_freshness_at: Some(Instant::from_unix_seconds(1_762_090_000)), ..Default::default() };
    assert!(store.query_as_of(&s, &mode, &fresh_opts).is_ok());
    // One second past window + tolerance (90_001s): 241 StaleSource for decision read, SERVED for explicit historical vintage!
    let stale_opts = AsOfQueryOptions { check_freshness_at: Some(Instant::from_unix_seconds(1_762_090_001)), ..Default::default() };
    assert_eq!(store.query_as_of(&s, &mode, &stale_opts).unwrap_err().refusal_code(), Some(241));
    let hist_opts = AsOfQueryOptions { explicit_historical_vintage: Some("v1".into()), ..stale_opts };
    assert_eq!(store.query_as_of(&s, &mode, &hist_opts).unwrap().require_resolved().unwrap().vintage_id, "v1");

    // ebb_measured -> 245 ScheduledAsMeasured.
    let s_ebb = series("ebb.alliance", "alliance", "ob_oac", "sched_qty");
    let mut ebb_fact = make_fact(s_ebb.clone(), "cyc-timely", true, Some(AvailabilityWindow::exact(1_760_000_000)), 1_760_000_010, 4, fp1, "55000");
    ebb_fact.evidence_class = HarvestEvidenceClass::ScheduledPosting;
    store.ingest_fact(ebb_fact).unwrap();
    let meas_opts = AsOfQueryOptions { require_measured: true, ..Default::default() };
    assert_eq!(store.query_as_of(&s_ebb, &mode, &meas_opts).unwrap_err().refusal_code(), Some(245));

    // no_provenance -> 246 NoProvenanceChain.
    let s_np = series("ferc.pudl", "C000999", "p.700", "no_prov");
    let mut no_prov = make_fact(s_np.clone(), "v1", true, Some(AvailabilityWindow::exact(1_760_000_000)), 1_760_000_010, 5, fp1, "1");
    no_prov.provenance = None;
    store.ingest_fact(no_prov).unwrap();
    assert_eq!(store.query_as_of(&s_np, &mode, &AsOfQueryOptions::default()).unwrap_err().refusal_code(), Some(246));

    // reparse_mismatch -> 247 ReparseMismatch.
    let rec = store.query_as_of(&s, &mode, &AsOfQueryOptions::default()).unwrap();
    let resolved = rec.require_resolved().unwrap();
    assert!(resolved.verify_reparse(resolved.reparse_digest().unwrap()).is_ok());
    assert_eq!(resolved.verify_reparse(hash(b"drifted-reparse")).unwrap_err().refusal_code(), Some(247));

    // Historical public-as-of reconstruction: admits late-retrieved bytes ONLY with independent public availability evidence;
    // unknown availability stays UnknownAvailability (never inferred from retrieved_at).
    let s_hist = series("ferc.pudl", "C000888", "p.700", "hist_rec");
    let late_known = make_fact(s_hist.clone(), "v-known", true, Some(AvailabilityWindow::exact(1_750_000_000)), 1_790_000_000, 6, fp1, "777");
    store.ingest_fact(late_known).unwrap();
    let hist_resp = store.query_as_of(&s_hist, &AsOfReadMode::HistoricalPublicAsOf { public_time: Instant::from_unix_seconds(1_750_000_000) }, &AsOfQueryOptions::default()).unwrap();
    assert_eq!(hist_resp.label, ReadLabel::HistoricalPublicReconstruction);
    assert_eq!(hist_resp.require_resolved().unwrap().vintage_id, "v-known");

    let s_unk = series("ferc.pudl", "C000888", "p.700", "hist_unk");
    store.ingest_fact(make_fact(s_unk.clone(), "v-unk", true, None, 1_740_000_000, 7, fp1, "888")).unwrap();
    let unk_resp = store.query_as_of(&s_unk, &AsOfReadMode::HistoricalPublicAsOf { public_time: Instant::from_unix_seconds(1_760_000_000) }, &AsOfQueryOptions::default()).unwrap();
    assert_eq!(unk_resp.resolution, AsOfResolution::UnknownAvailability);

    // KA-DATA-04 failure leaves all as-of reads refused (§52.3).
    store.set_ka_data_04_failure(Some("KA-DATA-04 Northwest replay mismatch"));
    assert_eq!(store.query_as_of(&s, &mode, &AsOfQueryOptions::default()).unwrap_err().refusal_code(), Some(614));
}

#[test]
fn property_ingest_order_invariance_and_unrelated_series_isolation() {
    let fp = SchemaStructure::JsonKeySet { keys: BTreeSet::from(["val".into()]) }
        .structure_hash()
        .unwrap();
    let s1 = series("eia.wngsr", "lower48", "weekly", "working_gas");
    let s2 = series("eia.wngsr", "east", "weekly", "working_gas");
    let f1 = make_fact(s1.clone(), "w1", true, Some(AvailabilityWindow::exact(1_760_000_000)), 1_760_000_010, 1, fp, "3500");
    let f2 = make_fact(s1.clone(), "w2", false, Some(AvailabilityWindow::exact(1_760_604_800)), 1_760_604_810, 2, fp, "3520");
    let f3 = make_fact(s2, "w1", true, Some(AvailabilityWindow::exact(1_760_000_000)), 1_760_000_010, 3, fp, "800");
    let edge = AmendmentEdge {
        source_key: "eia.wngsr".into(),
        respondent_id: "lower48".into(),
        from_vintage_id: "w1".into(),
        to_vintage_id: "w2".into(),
        scope: AmendmentScope::FullReplacement,
        recorded_at_seq: 4,
    };

    let mut store_a = VintageSeriesStore::new();
    store_a.ingest_fact(f1.clone()).unwrap();
    store_a.ingest_fact(f2.clone()).unwrap();
    store_a.ingest_fact(f3.clone()).unwrap();
    store_a.record_amendment(edge.clone()).unwrap();

    let mut store_b = VintageSeriesStore::new();
    store_b.record_amendment(edge).unwrap();
    store_b.ingest_fact(f3).unwrap();
    store_b.ingest_fact(f2).unwrap();
    store_b.ingest_fact(f1).unwrap();

    assert_eq!(store_a.canonical_chain_digest(), store_b.canonical_chain_digest());
    let mode = AsOfReadMode::OperationalAsKnownAt {
        cut_seq: 10,
        decision_time: Instant::from_unix_seconds(1_761_000_000),
        force_vintage: None,
    };
    assert_eq!(
        store_a.query_as_of(&s1, &mode, &AsOfQueryOptions::default()).unwrap(),
        store_b.query_as_of(&s1, &mode, &AsOfQueryOptions::default()).unwrap()
    );
}

fn availability_fixture() -> (VintageSeriesStore, VintageSeriesKey, Digest) {
    let mut store = VintageSeriesStore::new();
    let key = series("eia.wngsr", "lower48", "weekly", "working_gas");
    let fingerprint = store.register_admitted_schema(
        &key.source_key,
        &SchemaStructure::JsonKeySet { keys: BTreeSet::from(["value".into()]) },
        Instant::from_unix_seconds(0),
        hash(b"golden:availability:v1"),
    ).unwrap();
    (store, key, fingerprint)
}

#[test]
fn operational_reads_require_acquisition_and_evidenced_recipient_delivery() {
    let cases = [
        // Publication precedes acquisition, even though the supplied sequence
        // fits. The independent public reconstruction is still available.
        ("late-acquisition", 200, Some(AvailabilityWindow::exact(100)), None, 200),
        // The source was acquired, but the recipient's supported delivery window
        // straddles the decision. The upper endpoint is inclusive.
        ("private-delivery", 110, Some(AvailabilityWindow::new(140, 160).unwrap()), Some(60), 160),
        // A missing supported delivery is unknown; neither absent lag nor an
        // explicitly zero lag replaces the evidence interval.
        ("unknown-delivery", 110, None, None, 200),
        ("zero-lag-without-delivery", 110, None, Some(0), 200),
    ];
    for (vintage, retrieved, recipient, lag, boundary) in cases {
        let (mut store, key, fingerprint) = availability_fixture();
        let mut fact = make_fact(key.clone(), vintage, true,
            Some(AvailabilityWindow::exact(100)), retrieved, 1, fingerprint, "3500");
        fact.admission.available_to_decider = recipient;
        fact.private_receipt_lag_secs = lag;
        store.ingest_fact(fact.clone()).unwrap();
        let mode = AsOfReadMode::OperationalAsKnownAt {
            cut_seq: 1, decision_time: Instant::from_unix_seconds(150), force_vintage: None,
        };
        let absent = store.query_as_of(&key, &mode, &AsOfQueryOptions::default()).unwrap();
        assert_eq!(absent.label, ReadLabel::OperationalAsKnownAt);
        assert_eq!(absent.resolution, AsOfResolution::Empty, "{vintage}");

        let forced = AsOfReadMode::OperationalAsKnownAt {
            cut_seq: 1, decision_time: Instant::from_unix_seconds(150),
            force_vintage: Some(vintage.into()),
        };
        assert_eq!(store.query_as_of(&key, &forced, &AsOfQueryOptions::default())
            .unwrap_err().refusal_code(), Some(208), "{vintage}");
        let explicit = AsOfQueryOptions {
            explicit_historical_vintage: Some(vintage.into()), ..Default::default()
        };
        assert_eq!(store.query_as_of(&key, &mode, &explicit).unwrap_err().refusal_code(),
            Some(208), "{vintage}");

        let public_mode = AsOfReadMode::HistoricalPublicAsOf {
            public_time: Instant::from_unix_seconds(100),
        };
        for options in [AsOfQueryOptions::default(), explicit] {
            let historical = store.query_as_of(&key, &public_mode, &options).unwrap();
            assert_eq!(historical.label, ReadLabel::HistoricalPublicReconstruction);
            assert_eq!(historical.require_resolved().unwrap(), &fact);
        }

        let at_boundary = AsOfReadMode::OperationalAsKnownAt {
            cut_seq: 1, decision_time: Instant::from_unix_seconds(boundary), force_vintage: None,
        };
        let outcome = store.query_as_of(&key, &at_boundary, &AsOfQueryOptions::default()).unwrap();
        if recipient.is_some() {
            assert_eq!(outcome.require_resolved().unwrap(), &fact);
            assert_eq!(outcome.require_resolved().unwrap().private_receipt_lag_secs, lag);
        } else {
            assert_eq!(outcome.resolution, AsOfResolution::Empty, "{vintage}");
        }
    }
}

#[test]
fn recipient_evidence_never_establishes_publication_or_cut_membership() {
    let (mut store, key, fingerprint) = availability_fixture();
    let mut fact = make_fact(key.clone(), "private-only", true, None, 100, 2, fingerprint, "3500");
    fact.admission.available_to_decider = Some(AvailabilityWindow::exact(100));
    store.ingest_fact(fact.clone()).unwrap();
    let historical = store.query_as_of(&key,
        &AsOfReadMode::HistoricalPublicAsOf { public_time: Instant::from_unix_seconds(200) },
        &AsOfQueryOptions::default()).unwrap();
    assert_eq!(historical.resolution, AsOfResolution::UnknownAvailability);

    let before_admission = AsOfReadMode::OperationalAsKnownAt {
        cut_seq: 1, decision_time: Instant::from_unix_seconds(200), force_vintage: None,
    };
    assert_eq!(store.query_as_of(&key, &before_admission, &AsOfQueryOptions::default())
        .unwrap().resolution, AsOfResolution::Empty);
    let explicit = AsOfQueryOptions {
        explicit_historical_vintage: Some("private-only".into()), ..Default::default()
    };
    assert_eq!(store.query_as_of(&key, &before_admission, &explicit).unwrap_err().refusal_code(), Some(208));
    let forced = AsOfReadMode::OperationalAsKnownAt {
        cut_seq: 1, decision_time: Instant::from_unix_seconds(200),
        force_vintage: Some("private-only".into()),
    };
    assert_eq!(store.query_as_of(&key, &forced, &AsOfQueryOptions::default())
        .unwrap_err().refusal_code(), Some(208));

    let admitted = AsOfReadMode::OperationalAsKnownAt {
        cut_seq: 2, decision_time: Instant::from_unix_seconds(100), force_vintage: None,
    };
    assert_eq!(store.query_as_of(&key, &admitted, &AsOfQueryOptions::default())
        .unwrap().require_resolved().unwrap(), &fact);
}

#[test]
fn later_reparse_cannot_replace_an_eligible_parse_at_an_older_delivery_cut() {
    let (mut store, key, fingerprint) = availability_fixture();
    let original = make_fact(key.clone(), "v1", true,
        Some(AvailabilityWindow::exact(100)), 100, 1, fingerprint, "3500");
    let mode = AsOfReadMode::OperationalAsKnownAt {
        cut_seq: 10, decision_time: Instant::from_unix_seconds(150), force_vintage: None,
    };
    store.ingest_fact(original.clone()).unwrap();
    let before = store.query_as_of(&key, &mode, &AsOfQueryOptions::default()).unwrap();

    let mut reparse = original.clone();
    reparse.admission.admission_seq = 2;
    reparse.admission.anchor_id = "anc_reparse".into();
    reparse.admission.parser_version = "2.0.0".into();
    reparse.admission.available_to_decider = Some(AvailabilityWindow::exact(200));
    store.ingest_fact(reparse.clone()).unwrap();
    assert_eq!(store.query_as_of(&key, &mode, &AsOfQueryOptions::default()).unwrap(), before);
    let explicit = AsOfQueryOptions {
        explicit_historical_vintage: Some("v1".into()), ..Default::default()
    };
    assert_eq!(store.query_as_of(&key, &mode, &explicit).unwrap(), before);
    let forced = AsOfReadMode::OperationalAsKnownAt {
        cut_seq: 10, decision_time: Instant::from_unix_seconds(150), force_vintage: Some("v1".into()),
    };
    assert_eq!(store.query_as_of(&key, &forced, &AsOfQueryOptions::default()).unwrap(), before);

    let current = AsOfReadMode::OperationalAsKnownAt {
        cut_seq: 10, decision_time: Instant::from_unix_seconds(200), force_vintage: Some("v1".into()),
    };
    assert_eq!(store.query_as_of(&key, &current, &AsOfQueryOptions::default())
        .unwrap().require_resolved().unwrap(), &reparse);

    // Forcing an eligible source vintage selects that exact version even after a
    // different issuer revision supersedes it.
    let newer = make_fact(key.clone(), "v2", false,
        Some(AvailabilityWindow::exact(120)), 120, 3, fingerprint, "3600");
    store.ingest_fact(newer).unwrap();
    store.record_amendment(AmendmentEdge {
        source_key: key.source_key.clone(), respondent_id: key.respondent_id.clone(),
        from_vintage_id: "v1".into(), to_vintage_id: "v2".into(),
        scope: AmendmentScope::FullReplacement, recorded_at_seq: 4,
    }).unwrap();
    let latest = AsOfQueryOptions {
        policy: Some(HarvestVintagePolicy::LatestAsKnownAt), ..Default::default()
    };
    assert_eq!(store.query_as_of(&key, &mode, &latest)
        .unwrap().require_resolved().unwrap().vintage_id, "v2");
    assert_eq!(store.query_as_of(&key, &forced, &AsOfQueryOptions::default()).unwrap(), before);
    let contradictory = AsOfQueryOptions {
        explicit_historical_vintage: Some("v2".into()), ..Default::default()
    };
    assert!(matches!(store.query_as_of(&key, &forced, &contradictory),
        Err(VintageError::Invalid { field: "vintage", .. })));
}

fn operational_cut(seq: u64, at: i64) -> AsOfReadMode {
    AsOfReadMode::OperationalAsKnownAt {
        cut_seq: seq, decision_time: Instant::from_unix_seconds(at), force_vintage: None,
    }
}

#[test]
fn a_later_coverage_check_cannot_make_an_old_stale_decision_fresh() {
    let (mut store, key, fp) = availability_fixture();
    store.ingest_fact(make_fact(key.clone(), "v1", true,
        Some(AvailabilityWindow::exact(100)), 100, 1, fp, "10")).unwrap();
    store.set_freshness_policy(&key.source_key, SourceFreshnessPolicy::new(10, 2).unwrap()).unwrap();
    let opts = AsOfQueryOptions::default();
    let stale = operational_cut(1, 113);
    for at in [200, 100] {
        store.record_complete_coverage(&key.source_key, Instant::from_unix_seconds(at), BTreeSet::new()).unwrap();
        assert_eq!(store.query_as_of(&key, &stale, &opts).unwrap_err().refusal_code(), Some(241));
    }
    assert!(store.query_as_of(&key, &operational_cut(1, 112), &opts).unwrap().require_resolved().is_ok());
    store.record_transport_not_modified(&key.source_key, Instant::from_unix_seconds(113)).unwrap();
    let coverage = store.dataset_coverage(&key.source_key).unwrap();
    assert_eq!(coverage.last_complete_validated_at, Some(Instant::from_unix_seconds(200)));
    for check in [100, 200] {
        let explicit = AsOfQueryOptions {
            check_freshness_at: Some(Instant::from_unix_seconds(check)), ..Default::default()
        };
        assert_eq!(store.query_as_of(&key, &stale, &explicit).unwrap_err().refusal_code(), Some(241));
    }
    assert!(store.query_as_of(&key, &operational_cut(2, 200), &opts).unwrap().require_resolved().is_ok());
}

#[test]
fn a_new_validation_cannot_refresh_a_period_it_lists_as_missing() {
    let (mut store, key, fp) = availability_fixture();
    let mut next = key.clone();
    next.period_key = "next-period".into();
    for series in [&key, &next] {
        store.ingest_fact(make_fact(series.clone(), "v1", true,
            Some(AvailabilityWindow::exact(100)), 100, 1, fp, "10")).unwrap();
    }
    store.set_freshness_policy(&key.source_key, SourceFreshnessPolicy::new(10, 0).unwrap()).unwrap();
    for (at, missing) in [(130, BTreeSet::new()), (120, BTreeSet::from([key.period_key.clone()])),
                          (120, BTreeSet::new()), (100, BTreeSet::new())] {
        store.record_complete_coverage(&key.source_key, Instant::from_unix_seconds(at), missing).unwrap();
    }
    let opts = AsOfQueryOptions::default();
    let read = |series, at| store.query_as_of(series, &operational_cut(1, at), &opts);
    assert_eq!(read(&key, 120).unwrap_err().refusal_code(), Some(241));
    assert!(read(&next, 120).unwrap().require_resolved().is_ok());
    assert!(read(&key, 130).unwrap().require_resolved().is_ok());
}

#[test]
fn schema_release_is_pinned_to_its_admission_and_cannot_be_backdated_by_registration() {
    let (mut store, key, _) = availability_fixture();
    let changed = SchemaStructure::JsonKeySet { keys: BTreeSet::from(["renamed".into()]) };
    let fp = changed.structure_hash().unwrap();
    let at = Instant::from_unix_seconds(200);
    let fact = make_fact(key.clone(), "v1", true, Some(AvailabilityWindow::exact(100)), 100, 2, fp, "10");
    assert!(store.ingest_fact(fact).unwrap().1);
    assert_eq!(store.register_admitted_schema(&key.source_key, &changed, at, hash(b"other"))
        .unwrap_err().refusal_code(), Some(242));
    let opts = AsOfQueryOptions::default();
    for seq in [4, 6] {
        store.revalidate_schema(&key.source_key, fp, hash(b"verified"), at, seq).unwrap();
        assert_eq!(store.query_as_of(&key, &operational_cut(3, 250), &opts)
            .unwrap_err().refusal_code(), Some(242));
        assert!(store.query_as_of(&key, &operational_cut(4, 250), &opts).unwrap().require_resolved().is_ok());
    }
}

#[test]
fn projected_chain_and_parser_ties_are_order_invariant() {
    let (base, key, fp) = availability_fixture();
    let row = |id: &str, seq, token: &str| make_fact(key.clone(), id, true,
        Some(AvailabilityWindow::exact(100)), 100, seq, fp, token);
    let old = operational_cut(1, 150);
    let mut expected = None;
    for (first, second) in [("11", "12"), ("12", "11")] {
        let mut store = base.clone();
        store.ingest_fact(row("a", 1, "10")).unwrap();
        let pinned = store.as_of_chain_digest(&key, &old);
        let mut other = row("a", 1, "7");
        other.series.period_key = "unrelated".into();
        store.ingest_fact(other).unwrap();
        for token in [first, second] {
            let mut parse = row("a", 2, token);
            parse.is_original = token == "11";
            if token == "12" { parse.order_refs.insert("order-1".into()); }
            store.ingest_fact(parse).unwrap();
        }
        assert_eq!(store.as_of_chain_digest(&key, &old), pinned);
        let current = operational_cut(2, 150);
        let digest = store.as_of_chain_digest(&key, &current);
        assert_eq!(*expected.get_or_insert(digest), digest);
        assert_ne!(digest, pinned);
        // No single tied row can settle original/order membership.
        for policy in [HarvestVintagePolicy::AsOriginallyFiled,
            HarvestVintagePolicy::AsUsedByOrder("order-1".into())] {
            let opts = AsOfQueryOptions { policy: Some(policy), ..Default::default() };
            let response = store.query_as_of(&key, &current, &opts).unwrap();
            assert_eq!(response.require_resolved().unwrap_err().refusal_code(), Some(207));
        }
        for force_vintage in [None, Some("a".to_owned())] {
            let query = AsOfReadMode::OperationalAsKnownAt {
                cut_seq: 2, decision_time: Instant::from_unix_seconds(150), force_vintage,
            };
            let answer = store.query_as_of(&key, &query, &AsOfQueryOptions::default()).unwrap();
            assert_eq!(answer.require_resolved().unwrap_err().refusal_code(), Some(207));
        }
        assert_eq!(store.checked_diff_vintages(&key.source_key, &key.respondent_id, "a", "b")
            .unwrap_err().refusal_code(), Some(207));
        store.ingest_fact(row("a", 3, "13")).unwrap();
        assert!(store.checked_diff_vintages(&key.source_key, &key.respondent_id, "a", "a").unwrap().is_empty());
        let next = store.query_as_of(&key, &operational_cut(3, 150), &AsOfQueryOptions::default()).unwrap();
        assert_eq!(next.require_resolved().unwrap().admission.admission_seq, 3);
    }
}

#[test]
fn named_schedule_cycles_refuse_even_before_facts_and_transitive_order_respects_the_cut() {
    let (mut store, key, fp) = availability_fixture();
    let edge = |from: &str, to: &str, scope, seq| AmendmentEdge {
        source_key: key.source_key.clone(), respondent_id: key.respondent_id.clone(),
        from_vintage_id: from.into(), to_vintage_id: to.into(), scope, recorded_at_seq: seq,
    };
    let named = AmendmentScope::NamedSchedules(BTreeSet::from([key.schedule.clone()]));
    store.record_amendment(edge("a", "b", named.clone(), 2)).unwrap();
    store.record_amendment(edge("a", "b", named, 2)).unwrap();
    assert_eq!(store.deltas().len(), 1);
    assert!(store.record_amendment(edge("b", "a", AmendmentScope::FullReplacement, 3)).is_err());
    for (id, seq) in [("a", 1), ("c", 3)] {
        store.ingest_fact(make_fact(key.clone(), id, id == "a",
            Some(AvailabilityWindow::exact(100)), 100, seq, fp, id)).unwrap();
    }
    let old = operational_cut(3, 150);
    let pinned = store.as_of_chain_digest(&key, &old);
    store.record_amendment(edge("b", "c", AmendmentScope::FullReplacement, 4)).unwrap();
    let opts = AsOfQueryOptions::default();
    assert_eq!(store.as_of_chain_digest(&key, &old), pinned);
    assert_eq!(store.query_as_of(&key, &old, &opts).unwrap().require_resolved().unwrap_err().refusal_code(), Some(207));
    let current = operational_cut(4, 150);
    assert_ne!(store.as_of_chain_digest(&key, &current), pinned);
    assert_eq!(store.query_as_of(&key, &current, &opts).unwrap().require_resolved().unwrap().vintage_id, "c");
}

#[test]
fn successive_partial_revisions_carry_untouched_schedules_in_both_diff_directions() {
    let (mut store, mut key, fp) = availability_fixture();
    for (schedule, id, seq, value) in [
        ("p.520", "a", 1, "5"), ("p.521", "a", 1, "10"), ("p.331", "a", 1, "20"),
        // The full resubmission repeats p.520 outside the amendment.
        ("p.520", "b", 2, "5"),
        ("p.521", "b", 2, "11"), ("p.331", "c", 3, "21"),
    ] {
        key.schedule = schedule.into();
        store.ingest_fact(make_fact(key.clone(), id, id == "a",
            Some(AvailabilityWindow::exact(100)), 100, seq, fp, value)).unwrap();
    }
    for (from, to, schedule, seq) in [("a", "b", "p.521", 2), ("b", "c", "p.331", 3)] {
        store.record_amendment(AmendmentEdge {
            source_key: key.source_key.clone(), respondent_id: key.respondent_id.clone(),
            from_vintage_id: from.into(), to_vintage_id: to.into(),
            scope: AmendmentScope::NamedSchedules(BTreeSet::from([schedule.into()])),
            recorded_at_seq: seq,
        }).unwrap();
    }
    for (schedule, expected) in [("p.520", "a"), ("p.521", "b"), ("p.331", "c")] {
        key.schedule = schedule.into();
        let result = store.query_as_of(&key, &operational_cut(3, 150), &AsOfQueryOptions::default()).unwrap();
        assert_eq!(result.require_resolved().unwrap().vintage_id, expected);
    }
    let diff = |from, to| store.checked_diff_vintages(&key.source_key, &key.respondent_id, from, to).unwrap();
    for (a, b) in [("b", "c"), ("c", "b")] {
        let changes = diff(a, b);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].schedule, "p.331");
        assert!(changes[0].from_disposition.is_some() && changes[0].to_disposition.is_some());
    }
    let changes = diff("a", "c");
    assert_eq!(changes.iter().map(|e| e.schedule.as_str()).collect::<BTreeSet<_>>(),
        BTreeSet::from(["p.521", "p.331"]));
}

#[test]
fn supported_recipient_interval_is_validated_and_binds_fact_identity() {
    let (mut store, key, fingerprint) = availability_fixture();
    let mut fact = make_fact(key, "v1", true,
        Some(AvailabilityWindow::exact(100)), 100, 1, fingerprint, "3500");
    let original_digest = fact.canonical_digest();
    fact.admission.available_to_decider = Some(AvailabilityWindow::new(100, 101).unwrap());
    let latest_changed = fact.canonical_digest();
    assert_ne!(original_digest, latest_changed);
    fact.admission.available_to_decider = Some(AvailabilityWindow::exact(101));
    assert_ne!(latest_changed, fact.canonical_digest());
    fact.admission.available_to_decider = None;
    assert_ne!(original_digest, fact.canonical_digest());
    fact.admission.available_to_decider = Some(AvailabilityWindow {
        earliest_unix_secs: 101, latest_unix_secs: 100,
    });
    assert!(matches!(store.ingest_fact(fact),
        Err(VintageError::Invalid { field: "available_to_decider", .. })));
}
