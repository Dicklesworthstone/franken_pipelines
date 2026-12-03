#![allow(dead_code)]
//! Synthetic admitted numerical panel; no official CER/FERC fixture or gate.
//! Filing operands use the actual immutable FilingHistory selection owner.
use crate::{
    common::{digest, energy, interval, scope, time},
    filing_common as fc, quarter_common as qc, records_common,
};
use fpline_claim::boundary_coverage::*;
use fpline_claim::filing_quarters::*;
use fpline_claim::*;
use fpline_time::{AvailabilityTime, CivilDate, TimeInterval};
use fpline_units::{Digest, Rational, constants};
use std::collections::{BTreeMap, BTreeSet};

pub fn heat_bound_source() -> SourceSha256 {
    SourceSha256::parse_hex("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
        .unwrap()
}
pub fn heat_rights() -> SourceRights {
    SourceRights {
        source: Digest::from_bytes(*heat_bound_source().as_bytes()),
        terms: digest("synthetic-independent-heat-terms"),
    }
}
pub fn reader() -> records_common::Disclosure {
    reader_with_sources([])
}
/// Additional current rights for composite-screen explanation tests.
pub fn reader_with_sources(
    extra: impl IntoIterator<Item = SourceRights>,
) -> records_common::Disclosure {
    let mut reader = records_common::disclosure(&fc::world(), true);
    let sources: BTreeSet<_> = [qc::rights(), heat_rights()]
        .into_iter()
        .chain(extra)
        .collect();
    let fields: BTreeSet<_> = [scope("cer.gas.series"), scope("cer.comparison.explanation")].into();
    let grants = sources
        .iter()
        .enumerate()
        .map(|(index, source)| RightsGrant {
            id: scope(&format!("boundary-source-{index}")),
            source: *source,
            world: fc::world(),
            recipients: [reader.viewer.recipient().clone()].into(),
            purposes: [scope("fixture")].into(),
            venues: [reader.usage.venue.clone()].into(),
            forms: [DisclosureForm::TypedValue, DisclosureForm::FreeText].into(),
            fields: fields.clone(),
            byte_objects: BTreeSet::new(),
            reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(),
            validity: interval(-100_000, 40_000_000),
        })
        .collect();
    reader.policy = DisclosurePolicy::new(
        1,
        vec![(fc::world(), Label::public())],
        vec![EntitlementGrant {
            id: scope("boundary-internal"),
            principal: scope("reviewer"),
            world: fc::world(),
            compartments: Label::new([Restriction::Internal]).unwrap(),
            purposes: [scope("fixture")].into(),
            access: EntitlementAccess::Content,
            validity: interval(-100_000, 40_000_000),
        }],
        grants,
    )
    .unwrap();
    reader.usage.sources = sources
        .into_iter()
        .map(|right| {
            (
                right,
                SourceUse {
                    fields: fields.clone(),
                    ..SourceUse::default()
                },
            )
        })
        .collect();
    reader
}
pub fn key() -> BoundarySeriesKey {
    BoundarySeriesKey {
        company: "Synthetic company".into(),
        pipeline: "Synthetic\r\npipeline".into(),
        point: "Synthetic border".into(),
        direction: "export".into(),
        trade_type: "international".into(),
        commodity: None,
        product: None,
    }
}
pub fn days(period: TimeInterval) -> i128 {
    i128::from((period.end().unix_seconds() - period.start().unix_seconds()) / 86_400)
}
pub fn quarter(year: i32, quarter: u8) -> FilingQuarterRequest {
    let mut contract = qc::contract("16");
    contract.year = year;
    let period = filing_quarter_period(year, quarter, 0).unwrap();
    FilingQuarterRequest {
        contract,
        quarter,
        inputs: FilingQuarterInputs::Direct(qc::source(
            if quarter == 4 {
                FilingForm::Form2
            } else {
                FilingForm::Form3Q
            },
            period,
            "16",
            days(period) * 10,
        )),
    }
}
pub fn request() -> BoundaryCoverageRequest {
    let mut annual_receipts = BTreeMap::new();
    let mut quarterly_receipts = BTreeMap::new();
    for year in 1968..=1970 {
        let period = filing_ytd_period(year, 4, 0).unwrap();
        annual_receipts.insert(
            year,
            qc::source(FilingForm::Form2, period, "16", days(period) * 10),
        );
        for number in 1..=4 {
            quarterly_receipts.insert((year, number), quarter(year, number));
        }
    }
    let mut days = vec![];
    let mut date = CivilDate::new(1968, 1, 1).unwrap();
    let end = CivilDate::new(1971, 1, 1).unwrap();
    while date < end {
        days.push(BoundaryEnergyDay {
            date,
            energy_gj: Some(
                constants::dth_it_gigajoules()
                    .checked_mul(Rational::from_integer(9))
                    .unwrap(),
            ),
            source: fc::source(),
            locator: format!("synthetic CER daily row {date}"),
        });
        date = date.checked_add_days(1).unwrap();
    }
    BoundaryCoverageRequest {
        system: scope("synthetic-gas-system"),
        cid: scope("C000001"),
        commodity: scope("natural_gas"),
        family: FilingQuarterFamily::GasForm2,
        filing_system: BoundarySystemScope::LegacyPageLines,
        last_complete_year: 1970,
        decision: qc::decision(),
        cut: qc::cut(),
        policy: qc::policy(),
        reporting_utc_offset_seconds: 0,
        energy_basis: energy(1).basis_row().clone(),
        mapping_source: fc::source(),
        admission: qc::admission(),
        series_key: key(),
        series: BoundarySeries {
            key: key(),
            kind: BoundarySeriesKind::ReportedGasEnergy,
            decision: qc::decision(),
            cut: qc::cut(),
            publication: AvailabilityTime::at(time(32_000_000)),
            retrieved_at: time(32_000_000),
            admission: qc::admission(),
            selection_digest: digest("synthetic CER selected history"),
            material_sequence: qc::admission().sequence,
            material_availability: qc::admission().available_to_decider,
            material_witnesses: [qc::admission().witness].into(),
            sources: [fc::source()].into(),
            reporting_utc_offset_seconds: 0,
            heat_basis: BoundaryHeatBasis::Fixed {
                gigajoules_per_thousand_cubic_metres: Rational::new(75, 2).unwrap(),
                source: fc::source(),
            },
            days,
        },
        annual_receipts,
        quarterly_receipts,
        adverse_heat: None,
        meter_independence: BoundaryMeterIndependence::Unknown,
    }
}
pub fn bound(request: &BoundaryCoverageRequest, adverse_fraction: Rational) -> BoundaryHeatBound {
    let first = filing_ytd_period(
        request.last_complete_year - 2,
        4,
        request.reporting_utc_offset_seconds,
    )
    .unwrap();
    let last = filing_ytd_period(
        request.last_complete_year,
        4,
        request.reporting_utc_offset_seconds,
    )
    .unwrap();
    BoundaryHeatBound {
        series_key: request.series_key.clone(),
        series_selection_digest: request.series.selection_digest,
        heat_basis: request.series.heat_basis.clone(),
        reporting_utc_offset_seconds: request.reporting_utc_offset_seconds,
        period: TimeInterval::new(first.start(), last.end()).unwrap(),
        adverse_fraction,
        source: heat_bound_source(),
        locator: "synthetic independent bound, entire panel".into(),
        admission: FilingAdmission {
            witness: digest("synthetic independent heat witness"),
            restrictions: SourceRestrictions {
                label: Label::public(),
                rights: RightsManifest::new([heat_rights()]).unwrap(),
            },
            ..qc::admission()
        },
    }
}
pub fn qualified_request() -> BoundaryCoverageRequest {
    let mut request = request();
    request.adverse_heat = Some(bound(&request, Rational::new(1, 100).unwrap()));
    request
}
pub fn set_share(request: &mut BoundaryCoverageRequest, share: Rational) {
    let energy = constants::dth_it_gigajoules()
        .checked_mul(Rational::from_integer(10))
        .unwrap()
        .checked_mul(share)
        .unwrap();
    for day in &mut request.series.days {
        day.energy_gj = Some(energy);
    }
}
pub fn value(request: &BoundaryCoverageRequest) -> Result<BoundaryCoverageView, BoundaryError> {
    let reader = reader();
    match request
        .project(&Label::public(), &reader.context())
        .unwrap()
    {
        Projected::Visible(result) => result,
        other => panic!("expected visible boundary: {other:?}"),
    }
}
