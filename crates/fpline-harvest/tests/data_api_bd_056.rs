//! BD-056: Unit, property, and negative tests for owner-gated `ferc.data_api`
//! (datasets 26, 27, 28, 29, 34, 45, optional Form 552 0/1, catalogue-only Form 1 42–44/46).

use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::SourceSha256;
use fpline_core::hash::{hash, sha256_bytes};
use fpline_core::{DeploymentId, Digest, Opid, WorldId};
use fpline_harvest::data_api::{
    ApiKeySecret, DATA_API_KEY_HEADER, DataApiApproval, DataApiDataset, DataApiError,
    DataApiFormat, M0_TO_M2_ACCEPTANCE_DEPENDENCY, classify_http_status,
    forbid_dataset45_as_karb05_oracle, parse_549b_json, parse_552_json, plan_request,
    ranked_repairs,
};
use fpline_time::{Instant, TimeInterval};

fn shadow_world() -> WorldId {
    WorldId::ShadowOperator {
        deployment: DeploymentId::new("dapi").unwrap(),
        opid: Opid::new(1).unwrap(),
    }
}

fn sim_world() -> WorldId {
    WorldId::parse("sim.w7kq2ma.000f7fff").unwrap()
}

fn window() -> TimeInterval {
    TimeInterval::new(
        Instant::from_unix_seconds(1_790_000_000),
        Instant::from_unix_seconds(1_810_000_000),
    )
    .unwrap()
}

fn now() -> Instant {
    Instant::from_unix_seconds(1_796_000_000)
}

#[test]
fn dataset_routes_and_no_alias_golden() {
    const { assert!(!M0_TO_M2_ACCEPTANCE_DEPENDENCY) };
    for (id, expected) in [
        (0, DataApiDataset::Form552PurchaseSales),
        (1, DataApiDataset::Form552IndexReporting),
        (26, DataApiDataset::CompanyIdentifiers),
        (27, DataApiDataset::NepaSchedules),
        (28, DataApiDataset::Form549dIntrastate),
        (29, DataApiDataset::Form549dHinshaw),
        (34, DataApiDataset::Form549bIndexOfCustomers),
        (45, DataApiDataset::Form6Page700),
    ] {
        assert_eq!(DataApiDataset::from_id(id).unwrap(), expected);
        assert_eq!(
            DataApiDataset::from_source_key(&format!("ferc.data_api.{id}")).unwrap(),
            expected
        );
    }
    assert_eq!(DataApiDataset::Form6Page700.form_label(), "FERC Form 6 Page 700");

    // Catalogue-only Form 1 datasets 42, 43, 44, 46 never alias to dataset 45.
    for form1_id in [42, 43, 44, 46] {
        let err = DataApiDataset::from_id(form1_id).unwrap_err();
        assert_eq!(err, DataApiError::CatalogueOnlyForm1 { dataset_id: form1_id });
        assert_eq!(err.refusal_code(), Some(240));
    }

    // EBB archive route attempted through this adapter -> 340 TermsUnresolved;
    // keyless `ebb.ioc` remains distinct (Invalid, NOT EbbArchiveRouteRefused).
    let ebb_err = DataApiDataset::from_source_key("ebb.archive.nng").unwrap_err();
    assert_eq!(ebb_err, DataApiError::EbbArchiveRouteRefused);
    assert_eq!(ebb_err.refusal_code(), Some(340));

    let ioc_err = DataApiDataset::from_source_key("ebb.ioc").unwrap_err();
    assert!(matches!(ioc_err, DataApiError::Invalid { field: "source_key", .. }));
    assert_ne!(ioc_err, DataApiError::EbbArchiveRouteRefused);
}

#[test]
fn default_refusal_and_ranked_repairs_per_dataset() {
    let w = shadow_world();
    for ds in [
        DataApiDataset::Form552PurchaseSales,
        DataApiDataset::Form552IndexReporting,
        DataApiDataset::CompanyIdentifiers,
        DataApiDataset::NepaSchedules,
        DataApiDataset::Form549dIntrastate,
        DataApiDataset::Form549dHinshaw,
        DataApiDataset::Form549bIndexOfCustomers,
        DataApiDataset::Form6Page700,
    ] {
        let err = plan_request(ds, DataApiFormat::Json, &w, now(), None, None, true).unwrap_err();
        assert_eq!(err.refusal_code(), Some(342));
        assert_eq!(err.refusal_title(), Some("AccessControlPresent"));
        assert_eq!(err.exit_code(), 7);
    }

    let r26: Vec<&str> = ranked_repairs(DataApiDataset::CompanyIdentifiers)
        .iter()
        .map(|r| r.target_source)
        .collect();
    assert_eq!(r26, vec!["ferc.ecollection", "ferc.pudl"]);

    let r34: Vec<&str> = ranked_repairs(DataApiDataset::Form549bIndexOfCustomers)
        .iter()
        .map(|r| r.target_source)
        .collect();
    assert_eq!(r34, vec!["ebb.ioc"]);

    let r45: Vec<&str> = ranked_repairs(DataApiDataset::Form6Page700)
        .iter()
        .map(|r| r.target_source)
        .collect();
    assert_eq!(r45, vec!["ferc.ecollection", "ferc.pudl", "KA-RB-05/official"]);

    let r27: Vec<&str> = ranked_repairs(DataApiDataset::NepaSchedules)
        .iter()
        .map(|r| r.target_source)
        .collect();
    assert_eq!(r27, vec!["ferc.nepa.manual"]);

    assert!(ranked_repairs(DataApiDataset::Form549dIntrastate).is_empty());
    assert!(ranked_repairs(DataApiDataset::Form549dHinshaw).is_empty());
    assert!(ranked_repairs(DataApiDataset::Form552PurchaseSales).is_empty());
    assert!(ranked_repairs(DataApiDataset::Form552IndexReporting).is_empty());
}

#[test]
fn form552_two_gate_matrix_grant_scope_revocation_and_key_redaction() {
    let w = shadow_world();
    let secret = ApiKeySecret::new("ferc-live-super-secret-token-999").unwrap();
    assert_eq!(format!("{secret}"), "[REDACTED]");
    assert_eq!(format!("{secret:?}"), "ApiKeySecret([REDACTED])");

    // 1. Key-only for Form 552 dataset 0 without dataset-specific terms -> 340 TermsUnresolved.
    let key_only = DataApiApproval::new(
        "odr_open_008_test",
        hash(b"odr-key-only"),
        w.clone(),
        window(),
        BTreeSet::from([DataApiDataset::Form552PurchaseSales, DataApiDataset::Form549bIndexOfCustomers]),
        BTreeMap::new(),
    )
    .unwrap();
    let err = plan_request(
        DataApiDataset::Form552PurchaseSales,
        DataApiFormat::Json,
        &w,
        now(),
        Some(&key_only),
        Some(&secret),
        true,
    )
    .unwrap_err();
    assert_eq!(err.refusal_code(), Some(340));

    // 2. Terms-only without dataset key approval -> 342 AccessControlPresent.
    let terms_only = DataApiApproval::new(
        "odr_open_008_terms",
        hash(b"odr-terms-only"),
        w.clone(),
        window(),
        BTreeSet::new(),
        BTreeMap::from([(DataApiDataset::Form552PurchaseSales, hash(b"terms-552-0"))]),
    )
    .unwrap();
    let err_t = plan_request(
        DataApiDataset::Form552PurchaseSales,
        DataApiFormat::Json,
        &w,
        now(),
        Some(&terms_only),
        Some(&secret),
        true,
    )
    .unwrap_err();
    assert_eq!(err_t.refusal_code(), Some(342));

    // 3. Out-of-scope dataset -> 344 GrantConditionsExceeded.
    let err_scope = plan_request(
        DataApiDataset::CompanyIdentifiers,
        DataApiFormat::Json,
        &w,
        now(),
        Some(&key_only),
        Some(&secret),
        true,
    )
    .unwrap_err();
    assert_eq!(err_scope.refusal_code(), Some(344));

    // 4. Both key + dataset-specific terms approval for Form 552 (0 and 1) -> authorized, key-stripped URL.
    let mut both = DataApiApproval::new(
        "odr_open_008_both",
        hash(b"odr-both"),
        w.clone(),
        window(),
        BTreeSet::from([
            DataApiDataset::Form552PurchaseSales,
            DataApiDataset::Form552IndexReporting,
            DataApiDataset::Form549bIndexOfCustomers,
        ]),
        BTreeMap::from([
            (DataApiDataset::Form552PurchaseSales, hash(b"terms-552-0")),
            (DataApiDataset::Form552IndexReporting, hash(b"terms-552-1")),
        ]),
    )
    .unwrap();
    let planned = plan_request(
        DataApiDataset::Form552PurchaseSales,
        DataApiFormat::Json,
        &w,
        now(),
        Some(&both),
        Some(&secret),
        true,
    )
    .unwrap();
    assert_eq!(planned.auth_header_name, DATA_API_KEY_HEADER);
    assert_eq!(planned.recorded_url, "https://api.data.ferc.gov/v1/dataset/0/details?format=json");
    assert!(!secret.appears_in(planned.recorded_url.as_bytes()));
    assert!(!secret.appears_in(format!("{planned:?}").as_bytes()));

    // 5. Sim/Gym world refused with 305; robots disallowed -> 341.
    assert_eq!(
        plan_request(DataApiDataset::Form549bIndexOfCustomers, DataApiFormat::Json, &sim_world(), now(), Some(&both), Some(&secret), true)
            .unwrap_err()
            .refusal_code(),
        Some(305)
    );
    assert_eq!(
        plan_request(DataApiDataset::Form549bIndexOfCustomers, DataApiFormat::Json, &w, now(), Some(&both), Some(&secret), false)
            .unwrap_err()
            .refusal_code(),
        Some(341)
    );

    // 6. Narrowing and revoking immediately fence redirects/retries.
    both.narrow_to(BTreeSet::from([DataApiDataset::Form549bIndexOfCustomers]));
    assert_eq!(
        plan_request(DataApiDataset::Form552PurchaseSales, DataApiFormat::Json, &w, now(), Some(&both), Some(&secret), true)
            .unwrap_err()
            .refusal_code(),
        Some(344)
    );
    both.revoke();
    assert_eq!(
        plan_request(DataApiDataset::Form549bIndexOfCustomers, DataApiFormat::Json, &w, now(), Some(&both), Some(&secret), true)
            .unwrap_err()
            .refusal_code(),
        Some(342)
    );

    // 7. Struct-tampered approval (mutated owner_decision_id / zero digest) refused in plan_request.
    let mut tampered = key_only.clone();
    tampered.owner_decision_id = "forged".into();
    assert!(matches!(
        plan_request(DataApiDataset::Form549bIndexOfCustomers, DataApiFormat::Json, &w, now(), Some(&tampered), Some(&secret), true),
        Err(DataApiError::Invalid { field: "owner_decision_id", .. })
    ));
    let mut zero_dig = key_only;
    zero_dig.decision_digest = Digest::from_bytes([0; 32]);
    assert!(matches!(
        plan_request(DataApiDataset::Form549bIndexOfCustomers, DataApiFormat::Json, &w, now(), Some(&zero_dig), Some(&secret), true),
        Err(DataApiError::Invalid { field: "owner_decision_id", .. })
    ));
}

#[test]
fn parse_549b_and_552_offline_order_invariance_http403_and_oracle_refusal() {
    // Captured B5 Q8 403 API_KEY_MISSING maps to 342 with ranked repairs.
    let err_403 = classify_http_status(
        DataApiDataset::Form549bIndexOfCustomers,
        403,
        br#"{"error":{"code":"API_KEY_MISSING","message":"No api_key was supplied."}}"#,
    )
    .unwrap_err();
    assert_eq!(err_403.refusal_code(), Some(342));

    // Dataset 45 pull may never substitute for B3's archived KA-RB-05 oracle.
    assert_eq!(
        forbid_dataset45_as_karb05_oracle(DataApiDataset::Form6Page700)
            .unwrap_err()
            .refusal_code(),
        Some(270)
    );

    // Frozen Form 549B response replays offline without any key and is order-invariant.
    let raw_a = br#"{
      "rows": [
        {
          "cid": "C000060",
          "shipper": "Shipper Alpha LLC",
          "rate_schedule": "TF",
          "contract_number": "K-1001",
          "effective_date": "2026-01-01",
          "expiration_date": "2030-12-31",
          "mdq": "50000",
          "msq": "0",
          "receipt_points": ["REC-B", "REC-A"],
          "delivery_points": ["DEL-2", "DEL-1"],
          "negotiated_rate": true,
          "agent_or_asset_manager": "AssetMgr One",
          "affiliate": false,
          "reporting_period": "2026-Q4",
          "vintage": "2026-10-01",
          "locator": "dataset:34/row:1"
        },
        {
          "cid": "C000060",
          "shipper": "Shipper Beta Corp",
          "rate_schedule": "TFF",
          "contract_number": "K-1002",
          "effective_date": "2025-04-01",
          "expiration_date": "2028-03-31",
          "mdq": "25000",
          "msq": "100000",
          "receipt_points": ["REC-C"],
          "delivery_points": ["DEL-3"],
          "negotiated_rate": false,
          "agent_or_asset_manager": null,
          "affiliate": true,
          "reporting_period": "2026-Q4",
          "vintage": "2026-10-01",
          "locator": "dataset:34/row:2"
        }
      ]
    }"#;
    let raw_b = br#"{
      "rows": [
        {
          "cid": "C000060",
          "shipper": "Shipper Beta Corp",
          "rate_schedule": "TFF",
          "contract_number": "K-1002",
          "effective_date": "2025-04-01",
          "expiration_date": "2028-03-31",
          "mdq": "25000",
          "msq": "100000",
          "receipt_points": ["REC-C"],
          "delivery_points": ["DEL-3"],
          "negotiated_rate": false,
          "agent_or_asset_manager": null,
          "affiliate": true,
          "reporting_period": "2026-Q4",
          "vintage": "2026-10-01",
          "locator": "dataset:34/row:2"
        },
        {
          "cid": "C000060",
          "shipper": "Shipper Alpha LLC",
          "rate_schedule": "TF",
          "contract_number": "K-1001",
          "effective_date": "2026-01-01",
          "expiration_date": "2030-12-31",
          "mdq": "50000",
          "msq": "0",
          "receipt_points": ["REC-A", "REC-B"],
          "delivery_points": ["DEL-1", "DEL-2"],
          "negotiated_rate": true,
          "agent_or_asset_manager": "AssetMgr One",
          "affiliate": false,
          "reporting_period": "2026-Q4",
          "vintage": "2026-10-01",
          "locator": "dataset:34/row:1"
        }
      ]
    }"#;
    let parsed_a = parse_549b_json(
        raw_a,
        Some(SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(raw_a)).to_hex()).unwrap()),
    )
    .unwrap();
    let parsed_b = parse_549b_json(raw_b, None).unwrap();
    assert_eq!(parsed_a.rows.len(), 2);
    assert_eq!(parsed_a.rows, parsed_b.rows);
    assert_eq!(parsed_a.set_digest, parsed_b.set_digest);

    // Frozen Form 552 datasets 0 and 1 replay offline without any key.
    let f552_0 = br#"{"rows":[{"cid":"C000060","respondent_name":"Northern Natural","reporting_year":2025,"fact_kind":"physical_purchase","quantity":"1250000","unit":"TBtu","vintage":"2026-05-01","locator":"dataset:0/row:1"}]}"#;
    let f552_1 = br#"{"rows":[{"cid":"C000060","respondent_name":"Northern Natural","reporting_year":2025,"fact_kind":"index_price_report","quantity":"410000","unit":"TBtu","vintage":"2026-05-01","locator":"dataset:1/row:1"}]}"#;
    let p0 = parse_552_json(DataApiDataset::Form552PurchaseSales, f552_0, None).unwrap();
    let p1 = parse_552_json(DataApiDataset::Form552IndexReporting, f552_1, None).unwrap();
    assert_eq!(p0.rows.len(), 1);
    assert_eq!(p0.rows[0].reporting_year, 2025);
    assert_eq!(p1.rows.len(), 1);
    assert_eq!(p1.rows[0].fact_kind, "index_price_report");

    // Non-object row entries refused in both offline parsers.
    assert!(parse_549b_json(br#"{"rows":["not-an-object"]}"#, None).is_err());
    assert!(parse_552_json(DataApiDataset::Form552PurchaseSales, br#"{"rows":[42]}"#, None).is_err());
}
