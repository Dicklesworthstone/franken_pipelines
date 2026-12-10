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
        "sec.edgar",
    ];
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
        assert!(
            terms.owner_ruling_refs.iter().any(|r| r == "OPEN-011"),
            "`{keyed}` must reference OPEN-011"
        );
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
