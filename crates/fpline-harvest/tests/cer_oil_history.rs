//! BD-058/080 monthly revision regressions. Source-owner admissions, source
//! bytes and grants are synthetic test inputs, never qualification evidence.
mod cer_common;
mod source_common;
use cer_common::{at, capture, cut, id, sha, world};
use fpline_claim::*;
use fpline_core::Digest;
use fpline_harvest::cer::*;
use fpline_time::{AvailabilityTime, Month, SupportedTime, TimeInterval};
use fpline_units::Rational;
use std::collections::BTreeSet;

const HEADER: &str = "Date,Company,Pipeline,Key Point,Direction Of Flow,Trade Type,Product,Throughput (1000 m3/d),Commodity,Service\n";

fn schema() -> CerOilSchema {
    CerOilSchema::new(
        id("synthetic.cer.oil.history"),
        sha(b"synthetic CER schema evidence"),
        HEADER.trim_end().split(',').map(str::to_owned).collect(),
        CerMonthlyDateConvention::MonthStart,
    )
    .unwrap()
}
fn row(month: u8, product: &str, quantity: &str) -> String {
    format!(
        "2026-{month:02}-01,Synthetic company,Synthetic pipeline,Fixture Border,South,Export,{product},{quantity},Crude,Total\n"
    )
}
fn csv(rows: &[String]) -> Vec<u8> {
    format!("{HEADER}{}", rows.concat()).into_bytes()
}
fn snapshot(bytes: &[u8], revision: u64, n: i64) -> CerOilSnapshot {
    CerOilSnapshot::parse(bytes, schema(), capture(bytes, revision, n)).unwrap()
}
fn month(value: u8) -> Month {
    Month::new(2026, value).unwrap()
}
fn keys(snapshot: &CerOilSnapshot) -> BTreeSet<CerMonthlySeriesKey> {
    snapshot.rows().iter().map(|row| row.key.clone()).collect()
}
fn visible(value: Projected<Result<CerOilSeriesSnapshot, CerError>>) -> CerOilSeriesSnapshot {
    match value {
        Projected::Visible(Ok(value)) => value,
        other => panic!("expected monthly series, got {other:?}"),
    }
}
fn disclosure(snapshots: &[CerOilSnapshot]) -> cer_common::Disclosure {
    let rights: BTreeSet<_> = snapshots
        .iter()
        .flat_map(|snapshot| {
            snapshot
                .capture()
                .admission
                .restrictions
                .rights
                .sources()
                .iter()
                .copied()
        })
        .collect();
    let mut disclosure = cer_common::Disclosure::new(&[]);
    let fields = BTreeSet::from([id(CER_OIL_SERIES_FIELD)]);
    disclosure.grants = rights
        .iter()
        .enumerate()
        .map(|(index, source)| RightsGrant {
            id: id(&format!("oil-grant-{index}")),
            source: *source,
            world: world(),
            recipients: BTreeSet::from([Recipient::Principal(id("reader"))]),
            purposes: BTreeSet::from([id("analysis")]),
            venues: BTreeSet::from([disclosure.usage.venue.clone()]),
            forms: BTreeSet::from([DisclosureForm::TypedValue, DisclosureForm::FreeText]),
            fields: fields.clone(),
            byte_objects: BTreeSet::new(),
            reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(),
            validity: TimeInterval::new(at(-1000), at(10000)).unwrap(),
        })
        .collect();
    disclosure.usage.sources = rights
        .into_iter()
        .map(|source| {
            (
                source,
                SourceUse {
                    fields: fields.clone(),
                    ..SourceUse::default()
                },
            )
        })
        .collect();
    disclosure.replace_grants();
    disclosure
}

#[test]
fn products_and_months_use_one_revision_without_backfill() {
    let original = snapshot(
        &csv(&[
            row(1, "Heavy", "10"),
            row(1, "Light", "2"),
            row(2, "Heavy", "3"),
            row(2, "Light", "4"),
        ]),
        1,
        0,
    );
    let revised = snapshot(
        &csv(&[
            row(1, "Heavy", "11.00"),
            row(2, "Heavy", ""),
            row(3, "Light", "0"),
        ]),
        2,
        20,
    );
    let wanted = keys(&original);
    let all = vec![original.clone(), revised.clone()];
    let disclosure = disclosure(&all);
    let history = CerOilHistory::new(all).unwrap();
    let old = visible(
        history
            .project_series(
                &wanted,
                &cut(1, 10),
                &Label::public(),
                &disclosure.context(),
            )
            .unwrap(),
    );
    assert_eq!(old.rows().len(), 4);
    let selected = visible(
        history
            .project_series(
                &wanted,
                &cut(2, 30),
                &Label::public(),
                &disclosure.context(),
            )
            .unwrap(),
    );
    assert_eq!(selected.rows().len(), 3);
    assert_eq!(selected.capture().revision, 2);
    assert_eq!(selected.keys(), &wanted);
    let heavy = original.rows()[0].key.clone();
    let light = original.rows()[1].key.clone();
    assert_eq!(
        selected.withdrawn_months(),
        &BTreeSet::from([(light.clone(), month(1)), (light.clone(), month(2))])
    );
    assert_eq!(
        selected.rows()[0].throughput.as_ref().unwrap().value(),
        Rational::from_integer(11)
    );
    assert_eq!(
        selected.rows()[0].throughput.as_ref().unwrap().raw_token(),
        "11.00"
    );
    assert_eq!(selected.rows()[0].locator, revised.rows()[0].locator);
    assert!(selected.rows()[1].throughput.is_none());
    assert_eq!(
        selected.rows()[2].throughput.as_ref().unwrap().value(),
        Rational::ZERO
    );
    assert_eq!(
        selected
            .first_publication(&heavy, month(1))
            .unwrap()
            .revision,
        1
    );
    assert_eq!(
        selected
            .first_publication(&light, month(3))
            .unwrap()
            .revision,
        2
    );
    assert_eq!(selected.material_sequence(), 2);
    assert_eq!(
        selected.material_availability(),
        AvailabilityTime::at(at(20))
    );
    assert!(
        selected
            .material_sources()
            .contains(&original.capture().source_sha256)
    );
    assert!(
        selected
            .material_sources()
            .contains(&revised.capture().source_sha256)
    );
    assert!(
        selected
            .material_witnesses()
            .contains(&original.capture().admission.witness)
    );
    assert_eq!(
        old,
        visible(
            CerOilHistory::new(vec![original.clone()])
                .unwrap()
                .project_series(
                    &wanted,
                    &cut(1, 10),
                    &Label::public(),
                    &disclosure.context()
                )
                .unwrap()
        )
    );
    assert_eq!(
        selected,
        visible(
            CerOilHistory::new(vec![revised, original])
                .unwrap()
                .project_series(
                    &wanted,
                    &cut(2, 30),
                    &Label::public(),
                    &disclosure.context()
                )
                .unwrap()
        )
    );
    assert!(!format!("{selected:?}").contains("Synthetic company"));
}

#[test]
fn whole_series_withdrawal_keeps_the_new_capture_and_exact_identity() {
    let original = snapshot(&csv(&[row(1, "Heavy", "10"), row(1, "Light", "2")]), 1, 0);
    let wanted = keys(&original);
    let bytes = String::from_utf8(csv(&[row(1, "Heavy", "30")]))
        .unwrap()
        .replace("Synthetic company", "Renamed company");
    let renamed = snapshot(bytes.as_bytes(), 2, 1);
    let all = vec![original, renamed];
    let disclosure = disclosure(&all);
    let history = CerOilHistory::new(all).unwrap();
    let selected = visible(
        history
            .project_series(
                &wanted,
                &cut(2, 10),
                &Label::public(),
                &disclosure.context(),
            )
            .unwrap(),
    );
    assert_eq!(selected.capture().revision, 2);
    assert!(selected.rows().is_empty());
    assert_eq!(selected.withdrawn_months().len(), 2);
    for key in &wanted {
        assert!(
            selected
                .withdrawn_months()
                .contains(&(key.clone(), month(1)))
        );
    }
    let mut wrong_service = wanted.iter().next().unwrap().clone();
    wrong_service.service = Some("Uncommitted".into());
    assert!(matches!(
        history
            .project_series(
                &BTreeSet::from([wrong_service]),
                &cut(2, 10),
                &Label::public(),
                &disclosure.context()
            )
            .unwrap(),
        Projected::Visible(Err(CerError::NoObservation))
    ));
}

#[test]
fn publication_retrieval_admission_and_sequence_all_bound_operational_selection() {
    let original = snapshot(&csv(&[row(1, "Heavy", "1")]), 1, 0);
    let wanted = keys(&original);
    let bytes = csv(&[row(1, "Heavy", "2")]);
    for coordinate in 0..6 {
        let mut meta = capture(&bytes, 2, 5);
        match coordinate {
            0 => {
                meta.publication =
                    AvailabilityTime::Supported(SupportedTime::new(at(5), at(11)).unwrap())
            }
            1 => meta.retrieved_at = at(11),
            2 => meta.admission.available_to_decider = AvailabilityTime::at(at(11)),
            3 => meta.admission.sequence = 11,
            4 => meta.publication = AvailabilityTime::Unknown,
            _ => meta.admission.available_to_decider = AvailabilityTime::Unknown,
        }
        let later = CerOilSnapshot::parse(&bytes, schema(), meta).unwrap();
        let all = vec![original.clone(), later.clone()];
        let disclosure = disclosure(&all);
        let selected = visible(
            CerOilHistory::new(all)
                .unwrap()
                .project_series(
                    &wanted,
                    &cut(10, 10),
                    &Label::public(),
                    &disclosure.context(),
                )
                .unwrap(),
        );
        assert_eq!(selected.capture().revision, 1, "clock {coordinate}");
        assert!(matches!(
            CerOilHistory::new(vec![later])
                .unwrap()
                .project_series(
                    &wanted,
                    &cut(10, 10),
                    &Label::public(),
                    &disclosure.context()
                )
                .unwrap(),
            Projected::NotFound
        ));
    }
}

#[test]
fn conflicting_revision_requires_rights_before_revealing_the_conflict() {
    let a = snapshot(&csv(&[row(1, "Heavy", "1")]), 1, 0);
    let b = snapshot(&csv(&[row(1, "Heavy", "2")]), 1, 1);
    let wanted = keys(&a);
    let all = vec![a.clone(), b.clone()];
    let mut disclosure = disclosure(&all);
    let history = CerOilHistory::new(all).unwrap();
    assert!(matches!(
        history
            .project_series(
                &wanted,
                &cut(2, 10),
                &Label::public(),
                &disclosure.context()
            )
            .unwrap(),
        Projected::Visible(Err(CerError::Conflicted))
    ));
    for grant in &mut disclosure.grants {
        grant.forms.remove(&DisclosureForm::FreeText);
    }
    disclosure.replace_grants();
    assert!(matches!(
        history
            .project_series(
                &wanted,
                &cut(2, 10),
                &Label::public(),
                &disclosure.context()
            )
            .unwrap(),
        Projected::Visible(Err(error)) if error.refusal_code() == Some(344)
    ));
    for grant in &mut disclosure.grants {
        grant.forms.insert(DisclosureForm::FreeText);
    }
    disclosure.replace_grants();
    for usage in disclosure.usage.sources.values_mut() {
        usage.fields.clear();
    }
    assert!(matches!(
        history
            .project_series(
                &wanted,
                &cut(2, 10),
                &Label::public(),
                &disclosure.context()
            )
            .unwrap(),
        Projected::Visible(Err(CerError::GrantConditionsExceeded))
    ));
    assert!(!format!("{history:?}").contains("Synthetic"));
}

#[test]
fn retained_selection_rechecks_current_source_rights_and_required_text_field() {
    let a = snapshot(&csv(&[row(1, "Heavy", "1")]), 1, 0);
    let wanted = keys(&a);
    let mut disclosure = disclosure(std::slice::from_ref(&a));
    let selected = visible(
        CerOilHistory::new(vec![a])
            .unwrap()
            .project_series(
                &wanted,
                &cut(1, 10),
                &Label::public(),
                &disclosure.context(),
            )
            .unwrap(),
    );
    for grant in &mut disclosure.grants {
        grant.forms.remove(&DisclosureForm::FreeText);
    }
    disclosure.replace_grants();
    assert!(matches!(
        selected
            .project(&Label::public(), &disclosure.context())
            .unwrap(),
        Projected::Visible(Err(error)) if error.refusal_code() == Some(344)
    ));
    disclosure.grants.clear();
    disclosure.replace_grants();
    assert!(matches!(
        selected.project(&Label::public(), &disclosure.context()),
        Err(ClaimError::Refused(refusal)) if refusal.code == RefusalCode::GrantConditionsExceeded
    ));
}

#[test]
fn missing_material_rights_or_hidden_labels_never_fall_back_to_older_payloads() {
    let original = snapshot(&csv(&[row(1, "Heavy", "1")]), 1, 0);
    let wanted = keys(&original);
    let bytes = csv(&[row(1, "Heavy", "2")]);
    for fault in 0..3 {
        let mut meta = capture(&bytes, 2, 1);
        match fault {
            0 => {
                meta.admission.restrictions.rights = RightsManifest::new(
                    meta.admission
                        .restrictions
                        .rights
                        .sources()
                        .iter()
                        .copied()
                        .filter(|right| {
                            right.source.as_bytes() != meta.publication_source.as_bytes()
                        }),
                )
                .unwrap()
            }
            1 => {
                meta.admission.restrictions.rights =
                    RightsManifest::new(meta.admission.restrictions.rights.sources().iter().map(
                        |right| SourceRights {
                            source: right.source,
                            terms: Digest::from_bytes([0; 32]),
                        },
                    ))
                    .unwrap()
            }
            _ => meta.admission.restrictions.label = Label::new([Restriction::Internal]).unwrap(),
        }
        let later = CerOilSnapshot::parse(&bytes, schema(), meta).unwrap();
        let all = vec![original.clone(), later];
        let disclosure = disclosure(&all);
        assert!(
            matches!(
                CerOilHistory::new(all)
                    .unwrap()
                    .project_series(
                        &wanted,
                        &cut(2, 10),
                        &Label::public(),
                        &disclosure.context()
                    )
                    .unwrap(),
                Projected::NotFound
            ),
            "fault {fault}"
        );
    }
}

#[test]
fn duplicate_identical_payload_receipts_keep_all_material_witnesses() {
    let bytes = csv(&[row(1, "Heavy", "1")]);
    let original = snapshot(&bytes, 1, 0);
    let mut meta = capture(&bytes, 1, 5);
    meta.admission.sequence = 2;
    let duplicate = CerOilSnapshot::parse(&bytes, schema(), meta).unwrap();
    let wanted = keys(&original);
    let all = vec![duplicate.clone(), original.clone()];
    let disclosure = disclosure(&all);
    let selected = visible(
        CerOilHistory::new(all)
            .unwrap()
            .project_series(
                &wanted,
                &cut(2, 10),
                &Label::public(),
                &disclosure.context(),
            )
            .unwrap(),
    );
    assert_eq!(selected.rows().len(), 1);
    assert_eq!(selected.capture(), original.capture());
    assert_eq!(selected.material_sequence(), 2);
    assert_eq!(selected.material_witnesses().len(), 2);
    assert!(
        selected
            .material_witnesses()
            .contains(&duplicate.capture().admission.witness)
    );
}

#[test]
fn bounded_queries_and_exact_scope_are_required() {
    let original = snapshot(&csv(&[row(1, "Heavy", "1")]), 1, 0);
    let disclosure = disclosure(std::slice::from_ref(&original));
    let history = CerOilHistory::new(vec![original.clone()]).unwrap();
    assert!(matches!(
        history
            .project_series(
                &BTreeSet::new(),
                &cut(1, 10),
                &Label::public(),
                &disclosure.context()
            )
            .unwrap(),
        Projected::Visible(Err(CerError::Limit))
    ));
    let oversized: BTreeSet<_> = (0..=MAX_CER_OIL_SERIES_KEYS)
        .map(|index| {
            let mut key = original.rows()[0].key.clone();
            key.product = Some(format!("product {index}"));
            key
        })
        .collect();
    assert!(matches!(
        history
            .project_series(
                &oversized,
                &cut(1, 10),
                &Label::public(),
                &disclosure.context()
            )
            .unwrap(),
        Projected::Visible(Err(CerError::Limit))
    ));
    let bytes = csv(&[row(1, "Light", "1")]);
    let mut meta = capture(&bytes, 2, 1);
    meta.scope.context = id("different-owner-context");
    let foreign = CerOilSnapshot::parse(&bytes, schema(), meta).unwrap();
    assert!(matches!(
        CerOilHistory::new(vec![original, foreign]),
        Err(CerError::SourceMismatch)
    ));
}

#[test]
fn decision_clock_tracks_only_complete_requested_throughput_values() {
    let base = snapshot(&csv(&[row(1, "Heavy", "10"), row(1, "Light", "2")]), 1, 0);
    let required = CerOilPanelRequest { schema: schema().fingerprint(), months: keys(&base).into_iter()
        .map(|key| (key, BTreeSet::from([month(1)]))).collect() };
    let rearranged = snapshot(&csv(&[row(1, "Light", "2.000"), row(2, "Heavy", "99"), row(1, "Heavy", "10")]), 2, 10);
    let missing = snapshot(&csv(&[row(1, "Heavy", "10"), row(1, "Light", "")]), 3, 40);
    let restored = snapshot(&csv(&[row(1, "Heavy", "10"), row(1, "Light", "2")]), 4, 45);
    let changed = snapshot(&csv(&[row(1, "Heavy", "10"), row(1, "Light", "3")]), 5, 50);
    let all = vec![changed, base, restored, rearranged, missing];
    let grants = disclosure(&all);
    let history = CerOilHistory::new(all).unwrap();
    let registry = source_common::registry(&["cer.throughput.synthetic"], source_common::ROBOTS)
        .replace("expected_seconds = 86400, tolerance_seconds = 3600", "expected_seconds = 30, tolerance_seconds = 5");
    let catalog = fpline_harvest::SourceCatalog::load(&registry).unwrap();
    let read = |seq, time| history.project_throughput_panel(&required, &catalog, catalog.pin(),
        &cut(seq, time), &Label::public(), &grants.context()).unwrap();
    let selected = visible(read(2, 35));
    assert_eq!(selected.capture().revision, 2);
    let decision = selected.decision().unwrap();
    assert_eq!(decision.complete_since.as_ref().unwrap().revision, 1);
    assert_eq!(decision.required_product_months, 2);
    assert_eq!(decision.catalog, catalog.pin());
    assert!(matches!(read(2, 36), Projected::Visible(Err(CerError::StaleSource))));
    assert!(visible(read(3, 70)).decision().unwrap().complete_since.is_none());
    assert_eq!(visible(read(4, 70)).decision().unwrap().complete_since.as_ref().unwrap().revision, 4);
    assert_eq!(visible(read(5, 70)).decision().unwrap().complete_since.as_ref().unwrap().revision, 5);
    let wrong = fpline_harvest::CatalogPin { epoch: catalog.pin().epoch + 1, ..catalog.pin() };
    assert!(matches!(history.project_throughput_panel(&required, &catalog, wrong, &cut(5, 70),
        &Label::public(), &grants.context()).unwrap(), Projected::Visible(Err(CerError::SourceMismatch))));
}

#[test]
fn a_second_receipt_cannot_shorten_the_supported_age_of_the_same_revision() {
    let bytes = csv(&[row(1, "Heavy", "0")]);
    let earlier = snapshot(&bytes, 1, 0);
    let later = snapshot(&bytes, 1, 20);
    let request = CerOilPanelRequest { schema: schema().fingerprint(), months: keys(&earlier).into_iter()
        .map(|key| (key, BTreeSet::from([month(1)]))).collect() };
    let all = vec![later, earlier];
    let grants = disclosure(&all);
    let history = CerOilHistory::new(all).unwrap();
    let source = source_common::registry(&["cer.throughput.synthetic"], source_common::ROBOTS)
        .replace("expected_seconds = 86400, tolerance_seconds = 3600", "expected_seconds = 25, tolerance_seconds = 0");
    let catalog = fpline_harvest::SourceCatalog::load(&source).unwrap();
    let result = history.project_throughput_panel(&request, &catalog, catalog.pin(), &cut(1, 30),
        &Label::public(), &grants.context()).unwrap();
    assert!(matches!(result, Projected::Visible(Err(CerError::StaleSource))));
}
