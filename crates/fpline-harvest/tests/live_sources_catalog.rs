//! BD-049 (`GATE-DATA-01`) live `registries/sources.toml` integration tests.
//!
//! Proves the real repository `registries/sources.toml` loads cleanly through BOTH
//! `fpline_registry::Registry::load` and `fpline_harvest::SourceCatalog::load`,
//! matches the real SHA-256 of `data/fixtures/bd-049/pending_live_terms_notice.txt`,
//! covers every core §46 M0 source key, and fails closed (`valid == false`, empty grants)
//! under `SourceCatalog::admit` until live policy captures and owner rulings land.

use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::{
    DisclosureForm, DisclosurePolicy, DisclosureUse, DisclosureVenue, Label, Projected, Recipient,
    RightsManifest, ScopeId, SourceUse, ViewContext, ViewerContext,
};
use fpline_core::hash::{hash, sha256_bytes};
use fpline_core::{Digest, WorldId};
use fpline_harvest::{
    AccessBarrier, AccessObservation, AcquisitionAction, DryRunCheckResult, EndpointTarget,
    HarvestError, SourceCatalog, SourceOperation, SourcePolicy, SourcePolicySpec, SourceRefusal,
    SourceRequest, SourceRequestSpec, SourceRoute, SourceState,
};
use fpline_registry::{Registry, RegistryKind};
use fpline_time::{CivilDate, Instant};

const LIVE_SOURCES_TOML: &str = include_str!("../../../registries/sources.toml");
const PENDING_NOTICE: &[u8] = include_bytes!("../../../data/fixtures/bd-049/pending_live_terms_notice.txt");

fn id(s: &str) -> ScopeId {
    ScopeId::parse(s).expect("valid ScopeId")
}

fn at(secs: i64) -> Instant {
    Instant::from_utc(CivilDate::new(2026, 12, 1).unwrap(), 0, 0, 0)
        .unwrap()
        .checked_add_seconds(secs)
        .unwrap()
}

#[test]
fn live_sources_toml_loads_through_registry_and_harvest_catalog_with_honest_fail_closed_posture() {
    let reg = Registry::load("sources", LIVE_SOURCES_TOML)
        .expect("registries/sources.toml must pass BD-017/BD-049 schema validation");
    assert_eq!(reg.kind(), RegistryKind::SourceSchema);

    let catalog = SourceCatalog::load(LIVE_SOURCES_TOML)
        .expect("registries/sources.toml must load into fpline-harvest::SourceCatalog");
    let embedded = SourceCatalog::embedded()
        .expect("SourceCatalog::embedded() must load registries/sources.toml cleanly");
    assert_eq!(embedded.pin(), catalog.pin(), "embedded catalog pin must match file load");

    let expected_keys = [
        "ferc.ecollection",
        "ferc.elibrary",
        "ferc.etariff",
        "ferc.data_api",
        "ferc.data_api.0",
        "ferc.data_api.1",
        "ferc.data_api.26",
        "ferc.data_api.27",
        "ferc.data_api.28",
        "ferc.data_api.29",
        "ferc.data_api.34",
        "ferc.data_api.42",
        "ferc.data_api.43",
        "ferc.data_api.44",
        "ferc.data_api.45",
        "ferc.data_api.46",
        "ferc.pudl",
        "ebb.alliance",
        "ebb.viking",
        "ebb.gtn",
        "ebb.nbpl",
        "ebb.ioc",
        "reg.ecfr",
        "bls.ppi_fg",
        "cer.throughput",
        "cer.conditions",
        "eia.bulk",
        "eia.api_v2",
        "phmsa.files",
        "phmsa.files.opid_list",
        "phmsa.files.npms_county_mileage",
        "eia.files.ngqs_176",
        "sec.edgar",
    ];
    assert_eq!(catalog.cards().count(), expected_keys.len());
    let expected_notice_sha = Digest::from_bytes(sha256_bytes(PENDING_NOTICE)).to_hex();

    for key in expected_keys {
        let card = catalog
            .source(key)
            .unwrap_or_else(|| panic!("missing §46 M0 source_key `{key}` in registries/sources.toml"));
        let terms = catalog
            .terms(key)
            .unwrap_or_else(|| panic!("missing AccessTerms for `{key}`"));
        assert!(!card.parser_ids.is_empty(), "`{key}` must declare parser_ids");
        assert!(
            !terms.valid,
            "`{key}` must remain valid=false until live terms/robots capture lands"
        );
        assert!(
            terms.grants.is_empty(),
            "`{key}` must carry zero automated grants before live terms/owner ruling"
        );
        assert_eq!(
            terms.terms_sha256, expected_notice_sha,
            "`{key}` terms_sha256 must match real pending notice digest"
        );
        assert_eq!(
            terms.robots.sha256, expected_notice_sha,
            "`{key}` robots.sha256 must match real pending notice digest"
        );
        let bound = catalog
            .bind_source(key, &terms.artifact_scope, hash(key.as_bytes()))
            .unwrap_or_else(|e| panic!("bind_source({key}) failed: {e}"));
        assert_eq!(bound.source_key(), key);
    }

    // Verify owner-gated sources explicitly cite their controlling OPEN items.
    for ebb in ["ebb.alliance", "ebb.viking", "ebb.gtn", "ebb.nbpl"] {
        let terms = catalog.terms(ebb).expect("ebb terms");
        assert!(
            terms.owner_ruling_refs.iter().any(|r| r == "OPEN-010"),
            "`{ebb}` must reference OPEN-010"
        );
    }
    for keyed in ["ferc.data_api", "eia.api_v2"] {
        let terms = catalog.terms(keyed).expect("keyed terms");
        assert_eq!(terms.key_requirement.as_str(), "required");
        assert_eq!(terms.access_method.as_str(), "authenticated_api");
        assert_eq!(terms.automated_access.as_str(), "unknown");
        assert_eq!(catalog.source(keyed).unwrap().access.as_str(), "keyed");
    }
    // OPEN-008 governs FERC keys. OPEN-011 concerns Part 358, not credentials.
    for card in catalog.cards() {
        let key = card.source_key.as_str();
        let expected: &[&str] = if key == "ferc.elibrary" || key == "ferc.data_api" || key.starts_with("ferc.data_api.") {
            &["OPEN-008"]
        } else if key.starts_with("ebb.") {
            &["OPEN-010"]
        } else {
            &[]
        };
        assert_eq!(catalog.terms(key).unwrap().owner_ruling_refs.as_slice(), expected, "{key}");
    }
}

#[test]
fn live_sources_toml_refuses_automated_acquisition_while_uncaptured_and_unapproved() {
    let catalog = SourceCatalog::load(LIVE_SOURCES_TOML).expect("load live catalog");
    let world = WorldId::parse("shp.deplocal").expect("world");

    let mut states = Vec::new();
    for card in catalog.cards() {
        let route = if card.source_key.starts_with("ebb.") {
            SourceRoute::EbbArchive {
                operator: id("operator"),
                dataset: id("archive"),
            }
        } else if card.source_key == "sec.edgar" {
            SourceRoute::SecEdgar
        } else {
            SourceRoute::Standard
        };
        states.push(SourceState {
            source_key: card.source_key.clone(),
            route,
            label: Label::public(),
            reading: None,
            current: None,
            access: AccessObservation {
                state: AccessBarrier::NoneObserved,
                observed_at: at(0),
                receipt: hash(card.source_key.as_bytes()),
            },
            cease: None,
            key: None,
            contact: None,
        });
    }

    let policy = SourcePolicy::from_admitted(
        &catalog,
        SourcePolicySpec {
            epoch: 1,
            catalog: catalog.pin(),
            states,
            permissions: Vec::new(),
            owner_decisions: Vec::new(),
        },
    )
    .expect("SourcePolicy accepts fail-closed uncaptured states");

    let disclosure = DisclosurePolicy::new(1, vec![(world.clone(), Label::public())], vec![], vec![])
        .expect("empty disclosure policy");
    let viewer = ViewerContext::from_resolved(
        world.clone(),
        Recipient::Principal(id("harvester")),
        id("analysis"),
        at(0),
    );

    for (key, params) in [
        ("ferc.ecollection", BTreeMap::from([("month".into(), "11".into()), ("year".into(), "2026".into())])),
        ("ferc.data_api", BTreeMap::from([("dataset".into(), "45".into())])),
        ("ebb.alliance", BTreeMap::from([("dataset".into(), "oac".into())])),
    ] {
        let terms = catalog.terms(key).expect("terms");
        let bound = catalog
            .bind_source(key, &terms.artifact_scope, hash(key.as_bytes()))
            .expect("bind");
        let rights = RightsManifest::new([bound.rights()]).expect("manifest");
        let usage = DisclosureUse {
            venue: DisclosureVenue::Internal(id("research")),
            form: DisclosureForm::Artifact,
            sources: BTreeMap::from([(
                bound.rights(),
                SourceUse {
                    fields: BTreeSet::from([id("raw")]),
                    byte_objects: BTreeSet::from([bound.rights().source]),
                    reconstruction_inputs: BTreeSet::from([hash(b"reconstruct")]),
                    conditions: BTreeMap::new(),
                },
            )]),
        };
        let req = SourceRequest::new(SourceRequestSpec {
            world: world.clone(),
            primary: bound,
            inputs: Vec::new(),
            material_rights: rights,
            sender: Label::public(),
            operation: SourceOperation::Acquire,
            action: Some(AcquisitionAction::Fetch),
            target: EndpointTarget::Data,
            parameters: params,
            credential: None,
            output_licence: None,
        })
        .expect("build SourceRequest");
        let ctx = ViewContext {
            policy: &disclosure,
            viewer: &viewer,
            usage: &usage,
        };
        let admitted = catalog.admit(&req, &policy, &ctx);
        match admitted {
            Ok(Projected::Visible(Err(HarvestError::Refused(refusal)))) => {
                assert!(
                    matches!(
                        refusal,
                        SourceRefusal::TermsUnresolved
                            | SourceRefusal::RobotsDisallowed
                            | SourceRefusal::RestrictedClass
                            | SourceRefusal::GrantConditionsExceeded
                    ),
                    "expected fail-closed refusal for `{key}`, got {refusal:?}"
                );
                assert_eq!(refusal.exit_code(), 7, "authorization/policy refusal exit code");
            }
            Err(fpline_claim::ClaimError::Refused(refusal)) => {
                assert_eq!(
                    refusal.code.number(),
                    344,
                    "expected G-RIGHTS 344 GrantConditionsExceeded refusal for `{key}`, got {refusal:?}"
                );
            }
            other => panic!("uncaptured source `{key}` MUST be refused, got {other:?}"),
        }
    }

    // Also prove SourceCatalog::dry_run_check enforces 240, 201 (missing template param), and fail-closed refusal.
    let miss = catalog
        .dry_run_check(&world, "unknown.source", &BTreeMap::new(), at(0))
        .expect("dry_run_check unknown");
    assert!(matches!(miss, DryRunCheckResult::Refused { code: 240, .. }), "{miss:?}");

    let bad_param = catalog
        .dry_run_check(&world, "ferc.ecollection", &BTreeMap::new(), at(0))
        .expect("dry_run_check missing param");
    assert!(matches!(bad_param, DryRunCheckResult::Refused { code: 201, .. }), "{bad_param:?}");

    let ebb_chk = catalog
        .dry_run_check(
            &world,
            "ebb.alliance",
            &BTreeMap::from([("dataset".into(), "oac".into())]),
            at(0),
        )
        .expect("dry_run_check ebb");
    assert!(
        matches!(
            ebb_chk,
            DryRunCheckResult::Refused { code: 340 | 341 | 343 | 344, ref owner_ruling_refs, .. }
            if owner_ruling_refs.iter().any(|r| r == "OPEN-010")
        ),
        "expected fail-closed refusal carrying OPEN-010, got {ebb_chk:?}"
    );

    // Prove SourceCatalog::dry_run_link_check produces a real 3-target [data, terms, robots]
    // LinkCheckPlan under fail-closed SourcePolicy (every entry Unattempted with 340/343/344).
    let link_plan = catalog
        .dry_run_link_check(
            &world,
            "ferc.ecollection",
            &BTreeMap::from([("month".into(), "11".into()), ("year".into(), "2026".into())]),
            at(0),
        )
        .expect("dry_run_link_check ferc.ecollection");
    match link_plan {
        fpline_harvest::DryRunLinkCheckResult::Planned { entries, .. } => {
            assert_eq!(entries.len(), 3, "expected [data, terms, robots], got {entries:?}");
            let targets: Vec<&str> = entries.iter().map(|e| e.target).collect();
            assert_eq!(targets, vec!["data", "terms", "robots"]);
            for entry in &entries {
                assert!(!entry.attempt, "uncaptured source must stay fail-closed: {entry:?}");
                assert!(
                    matches!(entry.refusal_code, Some(340 | 343 | 344)),
                    "expected fail-closed terms/rights refusal on {entry:?}"
                );
            }
        }
        other => panic!("expected Planned LinkCheckPlan for ferc.ecollection, got {other:?}"),
    }
}

#[test]
fn a_pending_notice_cannot_serve_as_a_valid_policy_capture() {
    let pending = Digest::from_bytes(sha256_bytes(PENDING_NOTICE)).to_hex();
    let other = Digest::from_bytes(sha256_bytes(b"synthetic policy control")).to_hex();
    let active = LIVE_SOURCES_TOML.replacen("\nvalid = false\n", "\nvalid = true\n", 1);
    let control = active.replace(&pending, &other);
    assert!(SourceCatalog::load(&control).unwrap().terms("ferc.ecollection").unwrap().valid);
    for prefix in ["licence_sha256 = ", "terms_sha256 = ", ", sha256 = "] {
        let changed = control.replacen(&format!("{prefix}\"{other}\""), &format!("{prefix}\"{pending}\""), 1);
        let err = SourceCatalog::load(&changed).unwrap_err();
        assert_eq!(err.refusal_code(), Some(340), "{prefix}: {err}");
    }
}

#[test]
fn a_sibling_dataset_cannot_supply_the_endpoint_or_terms() {
    let zero = "access_terms = \"TERMS-ferc-data_api-0\"";
    let one = "access_terms = \"TERMS-ferc-data_api-1\"";
    let swapped = LIVE_SOURCES_TOML.replace(zero, "SWAP").replace(one, zero).replace("SWAP", one);
    for changed in [
        swapped,
        LIVE_SOURCES_TOML.replacen("/dataset/45/details", "/dataset/34/details", 1),
        LIVE_SOURCES_TOML.replace("OPEN-008", "OPEN-011"),
        LIVE_SOURCES_TOML.replace("manual_import", "public_download"),
        LIVE_SOURCES_TOML.replace("phmsa/files/npms_county_mileage", "eia/files/ngqs_176"),
        LIVE_SOURCES_TOML.replace("fpline.identity-sources", "unrelated.reader"),
    ] {
        let err = SourceCatalog::load(&changed).unwrap_err();
        assert_eq!(err.refusal_code(), Some(340), "{err}");
    }
}

#[test]
fn dataset_terms_and_dry_runs_are_bound_to_their_own_card() {
    let cat = SourceCatalog::embedded().unwrap();
    let world = WorldId::parse("shp.deplocal").unwrap();
    let mut identities = BTreeSet::new();
    let mut plans = BTreeSet::new();
    for card in cat.cards().filter(|c| c.source_key.starts_with("ferc.data_api.")
        || c.feeds.iter().any(|v| v == "crosswalk.identity")) {
        let key = card.source_key.as_str();
        let terms = cat.terms(key).unwrap();
        assert!(identities.insert(cat.terms_digest(key).unwrap()), "{key}");
        assert_eq!(terms.artifact_scope, key.replace('.', "/"));
        if let Some(dataset) = key.strip_prefix("ferc.data_api.") {
            assert_eq!(card.url_template, format!("https://api.data.ferc.gov/v1/dataset/{dataset}/details"));
            assert_eq!(terms.key_requirement.as_str(), "required");
            assert_eq!(card.access.as_str(), "keyed");
            assert_eq!(terms.owner_ruling_refs, ["OPEN-008"]);
            match dataset {
                "0" => assert!(card.content.contains("purchases and sales")),
                "1" => assert!(card.content.contains("index-reporting")),
                "34" => assert!(card.content.contains("549B")),
                "45" => assert!(card.content.contains("Form 6 Page 700")),
                "42" | "43" | "44" | "46" => assert_eq!(card.tag, "catalogue_only_form1"),
                _ => {}
            }
        } else {
            assert_eq!(terms.key_requirement.as_str(), "none");
            assert_eq!(terms.access_method.as_str(), if key == "phmsa.files.opid_list" {
                "manual_import"
            } else {
                "public_download"
            });
        }
        let plan = || cat.dry_run_link_check(&world, key, &BTreeMap::new(), at(0)).unwrap();
        let first = plan();
        assert_eq!(first, plan());
        let fpline_harvest::DryRunLinkCheckResult::Planned {
            entries, catalog_digest, terms_digest, plan_fingerprint, ..
        } = first else { panic!("expected a classified plan for {key}") };
        assert_eq!(catalog_digest, cat.pin().digest);
        assert_eq!(terms_digest, cat.terms_digest(key).unwrap());
        assert!(plans.insert(plan_fingerprint), "{key}");
        assert_eq!(entries.iter().map(|e| e.target).collect::<Vec<_>>(), ["data", "terms", "robots"]);
        assert_eq!(entries[0].endpoint, card.url_template);
        assert!(entries.iter().all(|e| !e.attempt && e.admission_fingerprint.is_none()
            && e.refusal_code == Some(340) && e.refusal_title.as_deref() == Some("TermsUnresolved")),
            "{key}: {entries:?}");
    }
    assert_eq!(plans.len(), 15);
}

#[test]
fn exact_plan_sections_preserve_named_feeds_and_distinct_policy_scopes() {
    use fpline_harvest::plan_codec::{SurveySourceFilter, encode_filtered_source_list_json};
    use fpline_formats::json::{self, Value};
    let cat = SourceCatalog::embedded().unwrap();
    assert_eq!(cat.pin().epoch, 3);
    for (feed, keys) in [
        ("48.6", &["phmsa.files", "phmsa.files.npms_county_mileage"][..]),
        ("48", &["eia.files.ngqs_176", "ferc.data_api"][..]),
        ("49.7", &["ebb.ioc", "ferc.data_api.34"][..]),
        ("ferc.552", &["ferc.data_api", "ferc.data_api.0", "ferc.data_api.1"][..]),
        ("48.60", &[][..]),
    ] {
        let (count, bytes) = encode_filtered_source_list_json(&cat, SurveySourceFilter {
            feeds: Some(feed), ..Default::default()
        }).unwrap();
        let result = json::parse(&bytes).unwrap();
        let Some(Value::Array(rows)) = result.get("sources") else { panic!("missing sources") };
        assert_eq!(count as usize, keys.len());
        assert_eq!(rows.iter().map(|r| r.get("source_key").unwrap().as_str().unwrap()).collect::<Vec<_>>(), keys);
        for key in keys {
            let terms = json::parse(&fpline_harvest::plan_codec::encode_survey_terms_show_json(&cat, key)
                .unwrap().unwrap().3).unwrap();
            assert_eq!(terms.get("publication").unwrap().as_str(), Some("terms_unresolved"));
        }
    }
}

#[test]
fn catalogue_filters_are_conjunctive_and_show_resolves_the_same_terms() {
    use fpline_formats::json::{self, Value};
    use fpline_harvest::plan_codec::{
        SurveySourceFilter, encode_filtered_source_list_json, encode_survey_source_show_json,
        encode_survey_terms_show_json,
    };
    let cat = SourceCatalog::embedded().unwrap();
    let filter = SurveySourceFilter {
        tag: None, family: Some("phmsa.files"), feeds: Some("crosswalk.identity"),
        access: Some("public_keyless"), licence: Some("L0"),
    };
    let list = |f| encode_filtered_source_list_json(&cat, f).unwrap();
    let (count, raw) = list(filter);
    assert_eq!(count, 2);
    assert_eq!(list(filter).1, raw);
    let result = json::parse(&raw).unwrap();
    let Some(Value::Array(rows)) = result.get("sources") else { panic!("missing source cards") };
    let keys: Vec<_> = rows.iter().map(|v| v.get("source_key").unwrap().as_str().unwrap()).collect();
    assert_eq!(keys, ["phmsa.files.npms_county_mileage", "phmsa.files.opid_list"]);
    for row in rows {
        let key = row.get("source_key").unwrap().as_str().unwrap();
        let show = json::parse(&encode_survey_source_show_json(&cat, key).unwrap().unwrap().2).unwrap();
        let terms = json::parse(&encode_survey_terms_show_json(&cat, key).unwrap().unwrap().3).unwrap();
        for field in ["source_key", "publisher", "url_template", "content", "granularity", "latency",
                      "format", "access", "feeds", "tag", "last_verified", "access_terms", "parser_ids"] {
            assert!(row.get(field).is_some(), "{field}");
            assert_eq!(row.get(field), show.get(field));
        }
        assert_eq!(row.get("terms_digest"), terms.get("terms_digest"));
        assert_eq!(row.get("access_terms"), terms.get("terms_id"));
        assert_eq!(terms.get("catalog_digest"), result.get("catalog_digest"));
        assert_eq!(terms.get("catalog_epoch"), show.get("catalog_epoch"));
        assert_eq!(terms.get("valid"), Some(&Value::Bool(false)));
    }
    assert_eq!(list(SurveySourceFilter { family: Some("phms"), ..filter }).0, 0);
    assert_eq!(list(SurveySourceFilter { licence: Some("L1"), ..filter }).0, 0);
    assert_eq!(list(SurveySourceFilter { feeds: Some("crosswalk"), ..filter }).0, 0);
    assert_eq!(list(SurveySourceFilter { tag: Some("m0_catalog_manual_host_403"), ..filter }).0, 1);
    assert!(SurveySourceFilter { family: Some("phmsa."), ..filter }.validate().is_err());
    assert!(SurveySourceFilter { feeds: Some(" "), ..filter }.validate().is_err());
}
