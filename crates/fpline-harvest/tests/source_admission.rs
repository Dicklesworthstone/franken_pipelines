mod source_common;
use source_common::*;
use fpline_claim::{
    ClaimError, DisclosureVenue, EntitlementAccess, EntitlementGrant, Label, Projected, Recipient,
    Restriction, RightsManifest, SourceRights, ViewerContext,
};
use fpline_harvest::*;
use fpline_time::TimeInterval;
use std::collections::BTreeSet;

#[test]
fn actual_registry_bytes_and_common_rights_produce_pinned_admission() {
    let fixture = Fixture::one();
    let view = fixture.view();
    for (operation, expected) in [
        (SourceOperation::Acquire, fpline_registry::AccessOperation::Fetch),
        (SourceOperation::FitInternal, fpline_registry::AccessOperation::Derive),
    ] {
        let permission = fixture.spec.permissions.iter().find(|row| row.operation == operation).unwrap();
        assert_eq!(fixture.catalog.terms(permission.source.source_key()).unwrap().grants[permission.registry_grant].operation,
            expected);
    }
    assert_eq!(view.data.catalog, fixture.catalog.pin());
    assert_eq!(view.data.source_policy, fixture.policy().pin());
    assert_eq!(view.data.disclosure_policy, fixture.disclosure.digest());
    assert_eq!(view.data.checked_at, at(0));
    assert_eq!(view.data.endpoint, fixture.endpoint());
    assert_eq!(view.data.rights, fixture.request().manifest().clone());
    assert_eq!(view.data.attributions, ["Synthetic credit fixture.one"]);
    assert_eq!(view.data.permissions.len(), 1);
    assert_eq!(view.data.permissions[0].registry_conditions.len(), 2);
    assert_eq!(view.data.permissions[0].satisfied_conditions.len(), 2);
    assert_eq!(fixture.spec.states[0].current.as_ref().unwrap().terms_sha256(),
        fpline_core::hash::sha256_bytes(TERMS));
    assert_eq!(view, fixture.view());
}

#[test]
fn unknown_source_and_incomplete_material_bindings_cannot_enter() {
    let mut fixture = Fixture::one();
    assert_eq!(fixture.catalog.bind_source("missing.source", "fixture/missing", digest("missing"))
        .unwrap_err().refusal_code(), Some(240));
    fixture.request_spec.material_rights = RightsManifest::new([
        fixture.sources[0].rights(), SourceRights { source: digest("orphan"), terms: digest("orphan-terms") },
    ]).unwrap();
    assert!(SourceRequest::new(fixture.request_spec).is_err());
}

#[test]
fn recorded_reading_must_match_computed_raw_hashes() {
    let fixture = Fixture::one();
    let mut spec = fixture.spec.clone();
    let capture = spec.states[0].reading.as_ref().unwrap().documents.capture().clone();
    spec.states[0].reading.as_mut().unwrap().documents =
        PolicyDocuments::from_received_bytes(capture, LICENCE, b"changed reading bytes", ROBOTS).unwrap();
    assert!(SourcePolicy::from_admitted(&fixture.catalog, spec).is_err());
}

#[test]
fn ninety_day_boundary_is_inclusive_and_next_second_refuses() {
    let mut fixture = Fixture::one();
    fixture.set_time(TERMS_REVIEW_SECONDS);
    assert_eq!(fixture.view().data.checked_at, at(TERMS_REVIEW_SECONDS));
    fixture.set_time(TERMS_REVIEW_SECONDS + 1);
    assert_eq!(fixture.refusal(), 340);
}

#[test]
fn unread_missing_future_or_invalid_terms_fail_closed() {
    let mut unread = Fixture::one();
    unread.spec.states[0].reading = None;
    assert_eq!(unread.refusal(), 340);
    let mut missing = Fixture::one();
    missing.spec.states[0].current = None;
    assert_eq!(missing.refusal(), 340);
    let mut future = Fixture::one();
    future.spec.states[0].access.observed_at = at(1);
    assert_eq!(future.refusal(), 340);
    for edit in ["valid = false", "automated_access = \"unknown\""] {
        let text = if edit.starts_with("valid") {
            registry(&["fixture.one"], ROBOTS).replace("valid = true", edit)
        } else {
            registry(&["fixture.one"], ROBOTS).replace("automated_access = \"permitted\"", edit)
        };
        assert_eq!(Fixture::from_text(text, ROBOTS).refusal(), 340);
    }
}

#[test]
fn changed_licence_terms_or_robots_bytes_require_a_new_reading() {
    for changed in 0..3 {
        let mut fixture = Fixture::one();
        fixture.replace_current(
            if changed == 0 { b"changed licence" } else { LICENCE },
            if changed == 1 { b"changed terms" } else { TERMS },
            if changed == 2 { b"User-agent: *\nDisallow: /\n" } else { ROBOTS },
        );
        assert_eq!(fixture.refusal(), 340);
    }
}

#[test]
fn cease_and_observed_access_barriers_are_distinct_refusals() {
    for (barrier, expected) in [
        (AccessBarrier::Login, 342), (AccessBarrier::Captcha, 342),
        (AccessBarrier::BotChallenge, 342), (AccessBarrier::Blocked, 347),
    ] {
        let mut fixture = Fixture::one();
        fixture.spec.states[0].access.state = barrier;
        assert_eq!(fixture.refusal(), expected);
    }
    let mut fixture = Fixture::one();
    fixture.spec.states[0].cease = Some(CeaseNotice { since: at(0), record: digest("cease") });
    assert_eq!(fixture.refusal(), 347);
}

#[test]
fn restricted_class_and_manual_registration_do_not_bypass_source_policy() {
    let text = registry(&["fixture.one"], ROBOTS).replace("licence_class = \"L1\"", "licence_class = \"L4\"");
    assert_eq!(Fixture::from_text(text, ROBOTS).refusal(), 343);
    let text = registry(&["fixture.one"], ROBOTS).replace("access_method = \"http_get\"", "access_method = \"manual_import\"")
        .replace("operation = \"fetch\"", "operation = \"parse\"");
    let mut fixture = Fixture::from_text(text, ROBOTS);
    fixture.request_spec.action = Some(AcquisitionAction::ManualRegister);
    assert_eq!(fixture.refusal(), 342);
}

#[test]
fn entitled_ceii_and_ssi_still_cannot_be_acquired() {
    for (restriction, expected) in [(Restriction::Ceii(id("analysis")), 382), (Restriction::Ssi, 343)] {
        let mut fixture = Fixture::from_text(
            registry(&["fixture.one"], ROBOTS).replace("licence_class = \"L1\"", "licence_class = \"L3\""), ROBOTS);
        let label = Label::new([restriction]).unwrap();
        fixture.spec.states[0].label = label.clone();
        fixture.entitlements.push(EntitlementGrant {
            id: id("fixture-content"), principal: id("reader"), world: world(), compartments: label,
            purposes: BTreeSet::from([id("analysis")]), access: EntitlementAccess::Content, validity: validity(),
        });
        fixture.refresh_disclosure(1);
        assert_eq!(fixture.refusal(), expected);
    }
}

#[test]
fn raw_robots_and_registry_disallow_both_apply() {
    let robot_bytes = b"User-agent: *\nDisallow: /fixture.one/data/\n";
    assert_eq!(Fixture::from_text(registry(&["fixture.one"], robot_bytes), robot_bytes).refusal(), 341);
    let text = registry(&["fixture.one"], ROBOTS).replace("disallow = [\"/blocked\"]",
        "disallow = [\"/fixture.one/data/\"]");
    assert_eq!(Fixture::from_text(text, ROBOTS).refusal(), 341);
}

#[test]
fn all_archive_acquisition_actions_need_exact_owner_scope() {
    let mut fixture = Fixture::many(&["ebb.archive"]);
    for action in [
        AcquisitionAction::Fetch, AcquisitionAction::Retry, AcquisitionAction::Redirect,
        AcquisitionAction::Probe, AcquisitionAction::Bootstrap, AcquisitionAction::LinkCheck, AcquisitionAction::ManualRegister,
    ] {
        fixture.request_spec.action = Some(action);
        assert_eq!(fixture.refusal(), 340);
    }
    fixture.request_spec.action = Some(AcquisitionAction::Fetch);
    let scope = OwnerDecisionScope::Archive { source_key: "ebb.archive".into(), operator: id("operator"),
        dataset: id("archive"), endpoint: fixture.endpoint(), actions: BTreeSet::from([AcquisitionAction::Fetch]) };
    fixture.spec.owner_decisions.push(fixture.decision("OWNER-ARCHIVE", scope));
    assert_eq!(fixture.view().data.owner_decisions, [id("OWNER-ARCHIVE")]);
    fixture.request_spec.action = Some(AcquisitionAction::Probe);
    assert_eq!(fixture.refusal(), 340);
    fixture.request_spec.action = Some(AcquisitionAction::Fetch);
    fixture.spec.owner_decisions[0].world = fpline_core::WorldId::parse("shp.other").unwrap();
    assert_eq!(fixture.refusal(), 340);
    fixture.spec.owner_decisions[0].world = world();
    if let OwnerDecisionScope::Archive { dataset, .. } = &mut fixture.spec.owner_decisions[0].scope {
        *dataset = id("different-dataset");
    }
    assert_eq!(fixture.refusal(), 340);
}

#[test]
fn customer_index_has_independent_scope_even_on_the_archive_host() {
    let mut fixture = Fixture::many(&["ebb.ioc"]);
    fixture.spec.states[0].route = SourceRoute::CustomerIndex { operator: id("operator"), dataset: id("ioc") };
    assert!(fixture.view().data.owner_decisions.is_empty());
    fixture.spec.states[0].route = SourceRoute::EbbArchive { operator: id("operator"), dataset: id("archive") };
    assert_eq!(fixture.refusal(), 340);
}

#[test]
fn archive_cannot_be_reclassified_as_the_independent_customer_index() {
    for (key, dataset) in [
        ("ebb.alliance", "ioc"), ("ebb.viking", "ioc"), ("ebb.gtn", "ioc"), ("ebb.nbpl", "ioc"),
        ("ebb.ioc", "oac"), ("ebb.archive", "ioc"), ("ebb.customer.index", "customer-index"),
    ] {
        let mut fixture = Fixture::many(&[key]);
        fixture.spec.states[0].route = SourceRoute::CustomerIndex { operator: id("operator"), dataset: id(dataset) };
        assert!(SourcePolicy::from_admitted(&fixture.catalog, fixture.spec).is_err(), "{key}/{dataset}");
    }
}

#[test]
fn keyed_source_defaults_off_and_needs_exact_current_principal_key_decision() {
    let text = registry(&["fixture.one"], ROBOTS).replace("access = \"public_keyless\"", "access = \"keyed\"")
        .replace("key_requirement = \"none\"", "key_requirement = \"required\"");
    let mut fixture = Fixture::from_text(text, ROBOTS);
    assert_eq!(fixture.refusal(), 342);
    fixture.request_spec.credential = Some(id("service-key"));
    fixture.spec.states[0].key = Some(KeyAvailability { reference: id("service-key"), principal: id("reader"),
        validity: validity(), receipt: digest("key-availability") });
    let scope = OwnerDecisionScope::Key { source_key: "fixture.one".into(), endpoint: fixture.endpoint(), key: id("service-key") };
    fixture.spec.owner_decisions.push(fixture.decision("OWNER-KEY", scope));
    assert_eq!(fixture.view().data.owner_decisions, [id("OWNER-KEY")]);
    fixture.spec.states[0].key.as_mut().unwrap().principal = id("someone-else");
    assert_eq!(fixture.refusal(), 342);
    fixture.spec.states[0].key.as_mut().unwrap().principal = id("reader");
    fixture.request_spec.credential = None;
    assert_eq!(fixture.refusal(), 342);
}

#[test]
fn sec_contact_is_explicit_and_source_scoped() {
    let mut fixture = Fixture::many(&["sec.edgar.fixture"]);
    assert_eq!(fixture.refusal(), 340);
    fixture.spec.states[0].contact = Some(DeclaredContact { reference: id("owner-contact"), validity: validity(), receipt: digest("contact") });
    let scope = OwnerDecisionScope::Contact { source_key: "sec.edgar.fixture".into(), contact: id("owner-contact") };
    fixture.spec.owner_decisions.push(fixture.decision("OWNER-CONTACT", scope));
    assert_eq!(fixture.view().data.owner_decisions, [id("OWNER-CONTACT")]);
    fixture.spec.owner_decisions.clear();
    assert_eq!(fixture.refusal(), 340);
}

#[test]
fn owner_ruling_is_not_a_rights_holder_grant() {
    let text = registry(&["fixture.one"], ROBOTS).replace("permission_ref = \"PERM-fixture.one\"",
        "permission_ref = \"OWNER-ARCHIVE\"");
    assert_eq!(Fixture::from_text(text, ROBOTS).refusal(), 344);
}

#[test]
fn each_operation_requires_its_own_permission_and_venue() {
    for operation in [
        SourceOperation::Acquire, SourceOperation::FitInternal, SourceOperation::TransferToModelProvider,
        SourceOperation::ObservationDelivery, SourceOperation::Debrief, SourceOperation::ReplayOpen, SourceOperation::Publish,
    ] {
        let mut fixture = Fixture::one();
        fixture.set_operation(operation);
        assert_eq!(fixture.view().data.operation, operation);
        fixture.spec.permissions.retain(|permission| permission.operation != operation);
        // Actual current common rights are deliberately still broad.
        assert_eq!(fixture.refusal(), 344);
    }
    let mut fixture = Fixture::one();
    fixture.set_operation(SourceOperation::TransferToModelProvider);
    fixture.usage.venue = DisclosureVenue::Internal(id("research"));
    assert_eq!(fixture.refusal(), 344);
}

#[test]
fn exact_operation_grant_cannot_widen_field_or_reconstruction_permissions() {
    for narrow_fields in [true, false] {
        let mut fixture = Fixture::one();
        let permission = fixture.spec.permissions.iter_mut().find(|p| p.operation == SourceOperation::Acquire).unwrap();
        if narrow_fields { permission.rights.fields.clear(); } else { permission.rights.reconstruction_inputs.clear(); }
        assert_eq!(fixture.refusal(), 344);
    }
}

#[test]
fn every_transitive_source_and_its_attribution_remain_required() {
    let mut fixture = Fixture::many(&["fixture.one", "fixture.two"]);
    let view = fixture.view();
    assert_eq!(view.data.permissions.len(), 2);
    assert_eq!(view.data.attributions, ["Synthetic credit fixture.one", "Synthetic credit fixture.two"]);
    let omitted = fixture.sources[1].rights();
    fixture.spec.permissions.retain(|permission| permission.source.rights() != omitted);
    assert_eq!(fixture.refusal(), 344);
}

#[test]
fn all_condition_evidence_and_current_source_rights_are_enforced() {
    let mut fixture = Fixture::one();
    fixture.usage.sources.values_mut().next().unwrap().conditions.clear();
    assert_eq!(fixture.refusal(), 344);
    let mut fixture = Fixture::one();
    fixture.current_rights.clear();
    fixture.refresh_disclosure(2);
    assert!(matches!(fixture.result(), Err(ClaimError::Refused(refusal)) if refusal.code.number() == 344));
}

#[test]
fn share_alike_publication_needs_compatible_licence_and_separate_owner_disposition() {
    let text = registry(&["fixture.one"], ROBOTS).replace("licence_class = \"L1\"", "licence_class = \"L2\"");
    let mut fixture = Fixture::from_text(text, ROBOTS);
    fixture.set_operation(SourceOperation::Publish);
    fixture.request_spec.output_licence = Some(id("share-alike"));
    assert_eq!(fixture.refusal(), 344);
    let scope = OwnerDecisionScope::Publication { source_key: "fixture.one".into(), artifact_scope: "fixture/fixture.one".into(),
        operation: SourceOperation::Publish, output_licence: Some(id("share-alike")) };
    fixture.spec.owner_decisions.push(fixture.decision("OWNER-PUBLICATION", scope));
    assert_eq!(fixture.refusal(), 344);
    fixture.spec.permissions.iter_mut().find(|p| p.operation == SourceOperation::Publish).unwrap().output_licence = Some(id("share-alike"));
    assert_eq!(fixture.view().data.owner_decisions, [id("OWNER-PUBLICATION")]);
    fixture.request_spec.output_licence = Some(id("incompatible"));
    assert_eq!(fixture.refusal(), 344);
}

#[test]
fn incompatible_transitive_output_licences_cannot_be_joined() {
    let mut fixture = Fixture::many(&["fixture.one", "fixture.two"]);
    fixture.set_operation(SourceOperation::Publish);
    fixture.request_spec.output_licence = Some(id("licence-one"));
    for permission in &mut fixture.spec.permissions {
        if permission.operation == SourceOperation::Publish {
            permission.output_licence = Some(id(if permission.source.source_key() == "fixture.one" { "licence-one" } else { "licence-two" }));
        }
    }
    assert_eq!(fixture.refusal(), 344);
}

#[test]
fn hidden_source_suppresses_domain_diagnostics_and_missing_policy_is_hidden() {
    let mut fixture = Fixture::one();
    fixture.spec.states[0].label = Label::new([Restriction::Internal]).unwrap();
    fixture.spec.states[0].reading = None;
    assert!(matches!(fixture.result(), Ok(Projected::NotFound)));
    fixture.spec.states.clear();
    assert!(matches!(fixture.result(), Ok(Projected::NotFound)));
}

#[test]
fn foreign_world_is_hidden_before_source_diagnostics() {
    let mut fixture = Fixture::one();
    fixture.viewer = ViewerContext::from_resolved(fpline_core::WorldId::parse("shp.other").unwrap(),
        Recipient::Principal(id("reader")), id("analysis"), at(0));
    fixture.spec.states[0].reading = None;
    assert!(matches!(fixture.result(), Ok(Projected::NotFound)));
}

#[test]
fn policy_identity_is_order_independent_but_evidence_sensitive() {
    let mut fixture = Fixture::many(&["fixture.one", "fixture.two"]);
    let original = fixture.policy().pin();
    fixture.spec.states.reverse();
    fixture.spec.permissions.reverse();
    assert_eq!(fixture.policy().pin(), original);
    fixture.spec.permissions[0].evidence = digest("different-permission-evidence");
    assert_ne!(fixture.policy().pin(), original);
}

#[test]
fn exact_operation_expiry_is_enforced_against_broad_current_rights() {
    let mut fixture = Fixture::one();
    fixture.spec.permissions.iter_mut().find(|p| p.operation == SourceOperation::Acquire).unwrap().rights.validity =
        TimeInterval::new(at(-1), at(60)).unwrap();
    fixture.set_time(59);
    fixture.view();
    fixture.set_time(60);
    assert_eq!(fixture.refusal(), 344);
}

#[test]
fn cached_admission_rechecks_time_and_does_not_accept_changed_pins() {
    let mut fixture = Fixture::one();
    let admission = fixture.admission();
    fixture.set_time(1);
    assert_eq!(visible(admission.project(&fixture.catalog, &fixture.policy(), &fixture.context())).data.checked_at, at(1));
    fixture.set_time(TERMS_REVIEW_SECONDS + 1);
    assert_eq!(refusal(admission.project(&fixture.catalog, &fixture.policy(), &fixture.context())), 340);
    fixture.set_time(0);
    fixture.spec.epoch += 1;
    assert_eq!(refusal(admission.project(&fixture.catalog, &fixture.policy(), &fixture.context())), 340);
    fixture.spec.epoch -= 1;
    fixture.refresh_disclosure(2);
    assert_eq!(refusal(admission.project(&fixture.catalog, &fixture.policy(), &fixture.context())), 340);
}

#[test]
fn cached_admission_does_not_silently_change_material_use() {
    let mut fixture = Fixture::one();
    let admission = fixture.admission();
    fixture.usage.sources.values_mut().next().unwrap().byte_objects.clear();
    // Clearing a use remains permitted by rights, but is a different request context.
    assert_eq!(refusal(admission.project(&fixture.catalog, &fixture.policy(), &fixture.context())), 340);
}

#[test]
fn historical_metadata_replay_preserves_old_pins_but_checks_current_rights() {
    let original = Fixture::one();
    let admission = original.admission();
    let original_policy = original.policy();
    let expected = original.view();
    let mut current = original.clone();
    current.set_time(TERMS_REVIEW_SECONDS + 1);
    let replay = visible(admission.replay(&original.catalog, &original_policy, &original.context(), &current.context()));
    assert_eq!(replay.original, expected);
    assert_eq!(refusal(admission.project(&current.catalog, &current.policy(), &current.context())), 340);
    current.current_rights.clear();
    current.refresh_disclosure(2);
    assert_eq!(refusal(admission.replay(&original.catalog, &original_policy, &original.context(), &current.context())), 344);
}

#[test]
fn metadata_replay_does_not_substitute_for_current_replay_open_admission() {
    let mut fixture = Fixture::one();
    fixture.spec.permissions.retain(|permission| permission.operation != SourceOperation::ReplayOpen);
    let admission = fixture.admission();
    let policy = fixture.policy();
    visible(admission.replay(&fixture.catalog, &policy, &fixture.context(), &fixture.context()));
    fixture.set_operation(SourceOperation::ReplayOpen);
    assert_eq!(fixture.refusal(), 344);
}

#[test]
fn request_and_policy_resource_bounds_refuse_without_truncation() {
    let mut fixture = Fixture::one();
    fixture.request_spec.inputs = vec![fixture.sources[0].clone(); MAX_OPERATION_INPUTS + 1];
    assert!(SourceRequest::new(fixture.request_spec).is_err());
    let mut fixture = Fixture::one();
    fixture.spec.states.push(fixture.spec.states[0].clone());
    assert!(SourcePolicy::from_admitted(&fixture.catalog, fixture.spec).is_err());
}

#[test]
fn an_owner_decision_is_admitted_only_when_the_source_terms_reference_it() {
    let unreferenced = HarvestError::Invalid {
        field: "owner_decision",
        reason: "decision is not referenced by these source terms",
    };
    let archive = |fixture: &Fixture| OwnerDecisionScope::Archive {
        source_key: "ebb.archive".into(), operator: id("operator"), dataset: id("archive"),
        endpoint: fixture.endpoint(), actions: BTreeSet::from([AcquisitionAction::Fetch]),
    };
    let with = |fixture: &Fixture, name: &str| {
        let mut spec = fixture.spec.clone();
        spec.owner_decisions.push(fixture.decision(name, archive(fixture)));
        SourcePolicy::from_admitted(&fixture.catalog, spec)
    };
    let fixture = Fixture::many(&["ebb.archive"]);
    assert!(with(&fixture, "OWNER-ARCHIVE").is_ok());
    // The id the archive tests filed until bf473502, and a near miss: neither is a ruling these terms name.
    for name in ["odr_archive_test", "OWNER-ARCHIVES"] {
        assert_eq!(with(&fixture, name).unwrap_err(), unreferenced, "{name}");
    }
    // The same decision, once the terms stop naming that ruling.
    let full = registry(&["ebb.archive"], ROBOTS);
    let text = full.replacen("\"OWNER-ARCHIVE\", ", "", 1);
    assert_ne!(text, full);
    assert!(!text.contains("OWNER-ARCHIVE"));
    let without = Fixture::from_text(text, ROBOTS);
    assert_eq!(with(&without, "OWNER-ARCHIVE").unwrap_err(), unreferenced);
}

#[test]
fn each_malformed_owner_decision_is_refused_for_its_own_reason() {
    let fixture = Fixture::many(&["ebb.archive"]);
    let archive = |source_key: &str, actions: BTreeSet<AcquisitionAction>| OwnerDecisionScope::Archive {
        source_key: source_key.into(), operator: id("operator"), dataset: id("archive"), endpoint: fixture.endpoint(), actions,
    };
    let fetch = || BTreeSet::from([AcquisitionAction::Fetch]);
    let publication = |artifact_scope: &str, operation: SourceOperation| OwnerDecisionScope::Publication {
        source_key: "ebb.archive".into(), artifact_scope: artifact_scope.into(), operation, output_licence: None,
    };
    let admit = |decisions: Vec<OwnerDecision>| {
        let mut spec = fixture.spec.clone();
        spec.owner_decisions = decisions;
        SourcePolicy::from_admitted(&fixture.catalog, spec)
    };
    let refused = |reason| HarvestError::Invalid { field: "owner_decision", reason };
    // Controls: each well-formed decision on its own is admitted.
    let good_archive = fixture.decision("OWNER-ARCHIVE", archive("ebb.archive", fetch()));
    let good_publication = fixture.decision("OWNER-PUBLICATION", publication("fixture/ebb.archive", SourceOperation::Publish));
    assert!(admit(vec![good_archive.clone()]).is_ok());
    assert!(admit(vec![good_publication.clone()]).is_ok());
    assert!(admit(vec![good_archive.clone(), good_publication]).is_ok());

    let mut unrecorded = good_archive.clone();
    unrecorded.record = fpline_core::Digest::from_bytes([0; 32]);
    let cases = [
        (vec![unrecorded], "a decision must name its recorded evidence"),
        (vec![fixture.decision("OWNER-ARCHIVE", archive("ebb.archive", BTreeSet::new()))], "empty archive action scope"),
        (vec![fixture.decision("OWNER-PUBLICATION", publication("fixture/ebb.archive", SourceOperation::Acquire))],
            "publication disposition cannot approve acquisition"),
        (vec![fixture.decision("OWNER-ARCHIVE", archive("ebb.unregistered", fetch()))], "unregistered source"),
        (vec![fixture.decision("OWNER-PUBLICATION", publication("fixture", SourceOperation::Publish))],
            "publication scope exceeds the source artifact"),
        (vec![fixture.decision("OWNER-PUBLICATION", publication("fixture/ebb.other", SourceOperation::Publish))],
            "publication scope exceeds the source artifact"),
        (vec![good_archive.clone(), good_archive], "duplicate decision identity"),
    ];
    for (decisions, reason) in cases {
        assert_eq!(admit(decisions).unwrap_err(), refused(reason), "{reason}");
    }
}

#[test]
fn a_reading_must_match_each_recorded_digest_its_time_and_its_declared_origin() {
    let fixture = Fixture::one();
    let capture = fixture.spec.states[0].reading.as_ref().unwrap().documents.capture().clone();
    let documents = |capture: PolicyCapture, licence: &[u8], terms: &[u8], robots: &[u8]| {
        PolicyDocuments::from_received_bytes(capture, licence, terms, robots).unwrap()
    };
    let moved = |edit: fn(&mut PolicyCapture)| {
        let mut changed = capture.clone();
        edit(&mut changed);
        changed
    };
    let admit = |reading: Option<PolicyDocuments>, current: Option<PolicyDocuments>| {
        let mut spec = fixture.spec.clone();
        if let Some(documents) = reading { spec.states[0].reading.as_mut().unwrap().documents = documents; }
        if let Some(documents) = current { spec.states[0].current = Some(documents); }
        SourcePolicy::from_admitted(&fixture.catalog, spec)
    };
    let refused = |reason| HarvestError::Invalid { field: "capture", reason };
    // Control: the same bytes, capture and origin, received again, are admitted.
    assert!(admit(Some(documents(capture.clone(), LICENCE, TERMS, ROBOTS)), None).is_ok());

    // Each of the four recorded values on its own.
    let mismatch = "received bytes or capture time do not match the recorded reading";
    for (what, reading) in [
        ("licence", documents(capture.clone(), b"changed licence", TERMS, ROBOTS)),
        ("terms", documents(capture.clone(), LICENCE, b"changed terms", ROBOTS)),
        ("robots", documents(capture.clone(), LICENCE, TERMS, b"User-agent: *\nDisallow: /other\n")),
        ("fetched_at", documents(moved(|c| c.fetched_at = at(1)), LICENCE, TERMS, ROBOTS)),
    ] {
        assert_eq!(admit(Some(reading), None).unwrap_err(), refused(mismatch), "{what}");
    }

    // Each part of the declared origin, on the reading and on the current observation.
    let origin = "policy bytes have a different declared endpoint or fixed client";
    #[allow(clippy::type_complexity)]
    let edits: [(&str, fn(&mut PolicyCapture)); 3] = [
        ("client", |c| c.client = "other-agent".into()),
        ("terms_url", |c| c.terms_url = "https://example.invalid/other-terms".into()),
        ("robots_url", |c| c.robots_url = "https://example.invalid/other/robots.txt".into()),
    ];
    for (what, edit) in edits {
        let changed = documents(moved(edit), LICENCE, TERMS, ROBOTS);
        assert_eq!(admit(Some(changed.clone()), None).unwrap_err(), refused(origin), "reading {what}");
        assert_eq!(admit(None, Some(changed)).unwrap_err(), refused(origin), "current {what}");
    }
}

#[test]
fn each_malformed_source_state_is_refused_for_its_own_reason() {
    type Edit = Box<dyn Fn(&mut SourcePolicySpec)>;
    let one = Fixture::one();
    let ebb = Fixture::many(&["ebb.archive"]);
    let edgar = Fixture::many(&["sec.edgar.fixture"]);
    let admit = |fixture: &Fixture, edit: &Edit| {
        let mut spec = fixture.spec.clone();
        edit(&mut spec);
        SourcePolicy::from_admitted(&fixture.catalog, spec)
    };
    let unchanged: Edit = Box::new(|_| {});
    for fixture in [&one, &ebb, &edgar] {
        assert!(admit(fixture, &unchanged).is_ok());
    }
    let zero = fpline_core::Digest::from_bytes([0; 32]);
    let other_pin = Fixture::many(&["fixture.two"]).catalog.pin();
    assert_ne!(other_pin, one.catalog.pin());
    let capture = one.spec.states[0].reading.as_ref().unwrap().documents.capture().clone();
    let earlier = {
        let mut capture = capture;
        capture.fetched_at = at(-1);
        PolicyDocuments::from_received_bytes(capture, LICENCE, TERMS, ROBOTS).unwrap()
    };
    let bounds = "nonzero epoch, exact catalogue pin and bounded rows are required";
    let evidence = "observations must retain their nonzero evidence records";
    let reading = "reading needs a witness and cannot precede its captured bytes";
    let cases: Vec<(&Fixture, Edit, &str, &str)> = vec![
        (&one, Box::new(|s| s.epoch = 0), "policy", bounds),
        (&one, Box::new(move |s| s.catalog = other_pin), "policy", bounds),
        (&one, Box::new(|s| s.states[0].source_key = "fixture.unregistered".into()), "policy",
            "state names an unregistered source"),
        (&one, Box::new(move |s| s.states[0].access.receipt = zero), "policy", evidence),
        (&edgar, Box::new(move |s| s.states[0].contact = Some(DeclaredContact {
            reference: id("owner-contact"), validity: validity(), receipt: zero })), "policy", evidence),
        (&ebb, Box::new(|s| s.states[0].route = SourceRoute::Standard), "route",
            "EBB sources need an explicit archive or customer-index classification"),
        (&edgar, Box::new(|s| s.states[0].route = SourceRoute::Standard), "route",
            "EDGAR cannot omit its declared-contact condition"),
        (&one, Box::new(move |s| s.states[0].reading.as_mut().unwrap().witness = zero), "reading", reading),
        (&one, Box::new(|s| s.states[0].reading.as_mut().unwrap().read_at = at(-1)), "reading", reading),
        (&one, Box::new(move |s| s.states[0].current = Some(earlier.clone())), "current",
            "current observation predates the reading's capture"),
        (&one, Box::new(|s| s.states.push(s.states[0].clone())), "policy", "duplicate source state"),
    ];
    for (fixture, edit, field, reason) in &cases {
        assert_eq!(admit(fixture, edit).unwrap_err(), HarvestError::Invalid { field, reason }, "{reason}");
    }
}

#[test]
fn each_malformed_permission_row_is_refused_for_its_own_reason() {
    type Edit = Box<dyn Fn(&mut SourcePolicySpec)>;
    let fixture = Fixture::one();
    let row = |operation| fixture.spec.permissions.iter().position(|p| p.operation == operation).unwrap();
    let (acquire, fit) = (row(SourceOperation::Acquire), row(SourceOperation::FitInternal));
    let grants = fixture.catalog.terms(fixture.spec.permissions[acquire].source.source_key()).unwrap().grants.len();
    let admit = |edit: &Edit| {
        let mut spec = fixture.spec.clone();
        edit(&mut spec);
        SourcePolicy::from_admitted(&fixture.catalog, spec)
    };
    let endpoints = |count: usize| (0..count).map(|i| format!("https://example.invalid/e{i}")).collect::<BTreeSet<_>>();
    // Controls: the fixture as built, and an acquisition row at the 64-endpoint bound.
    let unchanged: Edit = Box::new(|_| {});
    let at_bound: Edit = Box::new(move |s| s.permissions[acquire].endpoints = endpoints(64));
    assert!(admit(&unchanged).is_ok());
    assert!(admit(&at_bound).is_ok());

    let binding = ("permission", "source, grant, endpoint or evidence binding is invalid");
    let cases: Vec<(Edit, (&str, &str))> = vec![
        (Box::new(move |s| s.permissions[acquire].evidence = fpline_core::Digest::from_bytes([0; 32])), binding),
        (Box::new(move |s| s.permissions[acquire].rights.source =
            SourceRights { source: digest("another source"), terms: digest("another source's terms") }), binding),
        (Box::new(move |s| s.permissions[acquire].registry_grant = grants), binding),
        (Box::new(move |s| s.permissions[acquire].endpoints = endpoints(65)), binding),
        (Box::new(move |s| { s.permissions[fit].endpoints.insert("https://example.invalid/e0".into()); }), binding),
        (Box::new(move |s| { let copy = s.permissions[acquire].clone(); s.permissions.push(copy); }),
            ("permission", "duplicate exact-operation permission identity")),
        // Parses, but its canonical form adds the path "/".
        (Box::new(move |s| { s.permissions[acquire].endpoints.insert("https://example.invalid".into()); }),
            ("endpoint", "policy endpoint must already be canonical")),
    ];
    for (edit, (field, reason)) in &cases {
        assert_eq!(admit(edit).unwrap_err(), HarvestError::Invalid { field, reason }, "{reason}");
    }
}
