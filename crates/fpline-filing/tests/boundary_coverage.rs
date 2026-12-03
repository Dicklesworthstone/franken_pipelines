//! Actual CSV decoding/history selection into the checked filing calculation.
//! These generated source bytes are synthetic, not official gate evidence.
#[path = "../../fpline-claim/tests/boundary_common/mod.rs"]
mod boundary_common;
#[path = "../../fpline-claim/tests/common/mod.rs"]
mod common;
#[path = "../../fpline-claim/tests/filing_common/mod.rs"]
mod filing_common;
#[path = "../../fpline-claim/tests/quarter_common/mod.rs"]
mod quarter_common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"]
mod records_common;

use boundary_common as bc;
use common::{digest, rat, scope, time};
use filing_common as fc;
use fpline_claim::*;
use fpline_filing::boundary_coverage::*;
use fpline_harvest::cer::{
    CerCapture, CerGasHistory, CerGasSchema, CerGasSnapshot, CerSeriesSnapshot,
};
use fpline_time::{AvailabilityTime, CivilDate};
use fpline_units::{Digest, Rational};
use fpline_xbrl::sha256::sha256_bytes;
use quarter_common as qc;

const HEADER: &str = "Date,Company,Pipeline,Key Point,Direction Of Flow,Trade Type,Throughput (1000 m3/d),Throughput (GJ/d)\r\n";

fn csv(first_year: i32, gap: Option<CivilDate>, duplicate: Option<CivilDate>) -> String {
    let mut output = HEADER.to_owned();
    let mut date = CivilDate::new(first_year, 1, 1).unwrap();
    let end = CivilDate::new(1971, 1, 1).unwrap();
    while date < end {
        if Some(date) != gap {
            // Exact decimal source observation equals nine IT Dth. Volume is
            // explicitly blank; no conversion factor is inferred from a ratio.
            let row = format!(
                "{date},Synthetic company,\"Synthetic\r\npipeline\",Synthetic border,export,international,,9.49550267358\r\n"
            );
            output.push_str(&row);
            if Some(date) == duplicate {
                output.push_str(&row);
            }
        }
        date = date.checked_add_days(1).unwrap();
    }
    output
}
fn parse(
    raw: &str,
    revision: u64,
    sequence: u64,
    publication: i64,
) -> (CerGasSnapshot, SourceRights) {
    let hash: String = sha256_bytes(raw.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let source = SourceSha256::parse_hex(&hash).unwrap();
    let rights = SourceRights {
        source: Digest::from_bytes(*source.as_bytes()),
        terms: digest("synthetic CER source terms"),
    };
    let schema = CerGasSchema::new(
        scope("synthetic-cer-schema"),
        fc::source(),
        HEADER.trim_end().split(',').map(str::to_owned).collect(),
    )
    .unwrap();
    let capture = CerCapture {
        source_key: "cer.throughput.synthetic-daily-gas".into(),
        source_sha256: source,
        revision,
        revision_source: fc::source(),
        publication: AvailabilityTime::at(time(publication)),
        publication_source: fc::source(),
        retrieved_at: time(32_000_000),
        scope: qc::decision(),
        admission: FilingAdmission {
            sequence,
            available_to_decider: AvailabilityTime::at(time(32_000_000)),
            witness: digest(&format!("synthetic CER capture {revision}/{sequence}")),
            restrictions: SourceRestrictions {
                label: Label::public(),
                rights: RightsManifest::new([qc::rights(), rights]).unwrap(),
            },
            ..qc::admission()
        },
    };
    (
        CerGasSnapshot::parse(raw.as_bytes(), schema, capture).unwrap(),
        rights,
    )
}
fn selection(
    snapshots: Vec<CerGasSnapshot>,
    rights: impl IntoIterator<Item = SourceRights>,
) -> (CerSeriesSnapshot, records_common::Disclosure) {
    let key = snapshots[0].rows()[0].key.clone();
    let reader = bc::reader_with_sources(rights);
    let history = CerGasHistory::new(snapshots).unwrap();
    let Projected::Visible(Ok(selected)) = history
        .project_series(&key, &qc::cut(), &Label::public(), &reader.context())
        .unwrap()
    else {
        panic!("expected authorized CER selection")
    };
    (selected, reader)
}
fn request(
    source: &CerSeriesSnapshot,
    reader: &records_common::Disclosure,
) -> BoundaryCoverageRequest {
    let mut request = bc::request();
    let Projected::Visible(Ok(series)) = project_cer_series(
        source,
        request.last_complete_year,
        request.reporting_utc_offset_seconds,
        request.series.heat_basis.clone(),
        &Label::public(),
        &reader.context(),
    )
    .unwrap() else {
        panic!("expected authorized neutral source handoff")
    };
    request.series = series;
    request
}
fn value(
    input: &CerBoundaryCoverage,
    reader: &records_common::Disclosure,
) -> Result<BoundaryCoverageView, CerBoundaryError> {
    match input.project(&Label::public(), &reader.context()).unwrap() {
        Projected::Visible(result) => result,
        other => panic!("expected visible boundary: {other:?}"),
    }
}

#[test]
fn raw_csv_to_coverage_preserves_exact_energy_and_slices_a_long_source_history() {
    let raw = csv(1950, None, None);
    let (parsed, rights) = parse(&raw, 1, 1, 32_000_000);
    assert!(parsed.rows().len() > MAX_BOUNDARY_DAYS);
    let (selected, reader) = selection(vec![parsed], [rights]);
    let request = request(&selected, &reader);
    assert_eq!(request.series.days.len(), 1096);
    assert_eq!(request.series.key.pipeline, "Synthetic\r\npipeline");
    assert_eq!(request.series.selection_digest, selected.fingerprint());
    assert_eq!(request.series.sources, *selected.material_sources());
    let input = CerBoundaryCoverage::from_admitted(request, selected);
    let view = value(&input, &reader).unwrap();
    assert_eq!(view.windows().len(), 15);
    assert!(
        view.windows()
            .values()
            .all(|window| window.share() == Some(rat(9, 10)))
    );
    assert_eq!(
        view.windows()[&BoundaryWindowKey::Annual(1968)].numerator_dth(),
        Some(Rational::from_integer(3294))
    );
    assert_eq!(view.state(), BoundaryState::Provisional);
}

#[test]
fn source_rows_cannot_be_edited_under_unchanged_hashes_or_admission() {
    let (parsed, rights) = parse(&csv(1968, None, None), 1, 1, 32_000_000);
    let (selected, reader) = selection(vec![parsed], [rights]);
    let original = request(&selected, &reader);
    for mutation in 0..4 {
        let mut changed = original.clone();
        match mutation {
            0 => changed.series.days[0].energy_gj = Some(Rational::from_integer(999)),
            1 => changed.series.days[0].locator.push_str(" changed"),
            2 => {
                changed.series.days.pop();
            }
            _ => changed.series.selection_digest = digest("unrelated selected capture"),
        }
        let input = CerBoundaryCoverage::from_admitted(changed, selected.clone());
        assert_eq!(
            value(&input, &reader),
            Err(CerBoundaryError::Boundary(BoundaryError::SourceMismatch))
        );
    }
    let mut reordered = original.clone();
    reordered.series.days.reverse();
    let original = value(
        &CerBoundaryCoverage::from_admitted(original, selected.clone()),
        &reader,
    )
    .unwrap();
    let replay = value(
        &CerBoundaryCoverage::from_admitted(reordered, selected),
        &reader,
    )
    .unwrap();
    assert_eq!(original.fingerprint(), replay.fingerprint());
}

#[test]
fn a_missing_date_plus_duplicate_survive_parser_and_adapter_with_unchanged_count() {
    let missing = CivilDate::new(1968, 2, 29).unwrap();
    let duplicated = CivilDate::new(1968, 2, 28).unwrap();
    let (parsed, rights) = parse(
        &csv(1968, Some(missing), Some(duplicated)),
        1,
        1,
        32_000_000,
    );
    let (selected, reader) = selection(vec![parsed], [rights]);
    let request = request(&selected, &reader);
    assert_eq!(request.series.days.len(), 1096);
    let view = value(
        &CerBoundaryCoverage::from_admitted(request, selected),
        &reader,
    )
    .unwrap();
    let window = &view.windows()[&BoundaryWindowKey::Quarter {
        year: 1968,
        quarter: 1,
    }];
    assert_eq!(window.missing_days(), &[missing]);
    assert_eq!(window.duplicate_days(), &[duplicated]);
    assert_eq!(
        window.refusal(),
        Some(&BoundaryError::IncompleteDailySeries)
    );
    assert_eq!(view.state(), BoundaryState::Failed);
}

#[test]
fn withdrawn_rows_and_later_admitted_earlier_revision_evidence_remain_material() {
    let withdrawn = CivilDate::new(1969, 1, 1).unwrap();
    let (earlier, old_rights) = parse(&csv(1968, None, None), 1, 8, 31_000_000);
    let old_witness = earlier.capture().admission.witness;
    let (latest, new_rights) = parse(&csv(1968, Some(withdrawn), None), 2, 2, 32_000_000);
    let (selected, mut reader) = selection(vec![earlier, latest], [old_rights, new_rights]);
    assert!(selected.withdrawn_dates().contains(&withdrawn));
    let request = request(&selected, &reader);
    assert_eq!(request.series.admission.sequence, 2);
    assert_eq!(request.series.material_sequence, 8);
    assert!(request.series.material_witnesses.contains(&old_witness));
    let input = CerBoundaryCoverage::from_admitted(request.clone(), selected.clone());
    let view = value(&input, &reader).unwrap();
    assert_eq!(
        view.windows()[&BoundaryWindowKey::Quarter {
            year: 1969,
            quarter: 1
        }]
            .missing_days(),
        &[withdrawn]
    );
    let mut spliced = request;
    spliced.series.material_sequence = 2;
    assert_eq!(
        value(
            &CerBoundaryCoverage::from_admitted(spliced, selected),
            &reader
        ),
        Err(CerBoundaryError::Boundary(BoundaryError::SourceMismatch))
    );
    reader.usage.sources.remove(&old_rights);
    assert!(matches!(
        input.project(&Label::public(), &reader.context()).unwrap(),
        Projected::NotFound
    ));
}

#[test]
fn retained_source_rights_are_rechecked_before_changed_mapping_diagnostics() {
    let (parsed, rights) = parse(&csv(1968, None, None), 1, 1, 32_000_000);
    let (selected, mut reader) = selection(vec![parsed], [rights]);
    let mut request = request(&selected, &reader);
    request.cid = scope("invalid-cid");
    let input = CerBoundaryCoverage::from_admitted(request, selected);
    reader.usage.sources.remove(&rights);
    assert!(matches!(
        input.project(&Label::public(), &reader.context()).unwrap(),
        Projected::NotFound
    ));
}

#[test]
fn a_tainted_factory_handoff_composes_with_its_original_opaque_selection() {
    let (parsed, rights) = parse(&csv(1968, None, None), 1, 1, 32_000_000);
    let (selected, reader) = selection(vec![parsed], [rights]);
    let internal = Label::new([Restriction::Internal]).unwrap();
    let mut request = bc::request();
    let Projected::Visible(Ok(series)) = project_cer_series(
        &selected,
        request.last_complete_year,
        request.reporting_utc_offset_seconds,
        request.series.heat_basis.clone(),
        &internal,
        &reader.context(),
    )
    .unwrap() else {
        panic!("expected authorized tainted handoff")
    };
    assert_eq!(series.selection_digest, selected.fingerprint());
    assert!(series.admission.restrictions.label.contains_all(&internal));
    request.series = series;
    let input = CerBoundaryCoverage::from_admitted(request, selected);
    let view = value(&input, &reader).unwrap();
    assert!(
        view.request()
            .series
            .admission
            .restrictions
            .label
            .contains_all(&internal)
    );
    assert!(
        view.windows()
            .values()
            .all(|window| window.share() == Some(rat(9, 10)))
    );
}

#[test]
fn substituted_actual_source_requires_its_own_text_rights_before_binding_diagnostics() {
    use std::collections::BTreeSet;
    let raw = csv(1968, None, None);
    let (declared, declared_rights) = parse(&raw, 1, 1, 32_000_000);
    let (actual, actual_rights) = parse(&raw.replacen("9.49550267358", "9.0", 1), 1, 1, 32_000_000);
    let (declared, mut reader) = selection(vec![declared], [declared_rights, actual_rights]);
    let (actual, _) = selection(vec![actual], [declared_rights, actual_rights]);
    let request = request(&declared, &reader);
    let grants = reader
        .usage
        .sources
        .iter()
        .enumerate()
        .map(|(index, (source, usage))| RightsGrant {
            id: scope(&format!("adapter-current-{index}")),
            source: *source,
            world: fc::world(),
            recipients: [reader.viewer.recipient().clone()].into(),
            purposes: [scope("fixture")].into(),
            venues: [reader.usage.venue.clone()].into(),
            forms: if *source == actual_rights {
                [DisclosureForm::TypedValue].into_iter().collect()
            } else {
                [DisclosureForm::TypedValue, DisclosureForm::FreeText]
                    .into_iter()
                    .collect()
            },
            fields: usage.fields.clone(),
            byte_objects: BTreeSet::new(),
            reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(),
            validity: common::interval(-100_000, 40_000_000),
        })
        .collect();
    reader.policy = DisclosurePolicy::new(
        2,
        vec![(fc::world(), Label::public())],
        vec![EntitlementGrant {
            id: scope("adapter-internal"),
            principal: scope("reviewer"),
            world: fc::world(),
            compartments: Label::new([Restriction::Internal]).unwrap(),
            purposes: [scope("fixture")].into(),
            access: EntitlementAccess::Content,
            validity: common::interval(-100_000, 40_000_000),
        }],
        grants,
    )
    .unwrap();
    let input = CerBoundaryCoverage::from_admitted(request, actual);
    let Projected::Visible(Err(error)) =
        input.project(&Label::public(), &reader.context()).unwrap()
    else {
        panic!("expected only a bounded current-rights refusal")
    };
    assert_eq!(error.refusal_code(), Some(344));
}
