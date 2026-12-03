//! Synthetic pin/selector/disclosure regressions for the six-year public grain.
#[path = "../../fpline-cos/tests/common/mod.rs"]
mod common;

use common::*;
use fpline_claim::*;
use fpline_cos::Page700Line;
use fpline_regscreen::{keystone::*, multiplier::{SourcePin, SourcePinSpec}};
use fpline_time::{AvailabilityTime, Month, SupportedTime};
use fpline_units::{BasisDefinition, BasisId, BasisRow, Digest, ExactQty, LiqBasis, LiquidVolume,
    Registry, RuntimeId, Source, Unit, hash};
use std::collections::{BTreeMap, BTreeSet};

fn basis() -> BasisRow {
    BasisRow::new(BasisId::parse("BASE-PCT-BBL-GSV60").unwrap(), Unit::Barrel,
        BasisDefinition::Liquid(LiqBasis::Gsv60F),
        Source::new("fixture:keystone-barrel", hash(b"synthetic volume basis")).unwrap()).unwrap()
}

fn source_right(byte: u8) -> SourceRights {
    SourceRights { source: Digest::from_bytes([byte; 32]), terms: hash(b"synthetic terms") }
}

fn rights_reader(allow_cer: bool) -> Disclosure {
    let principal = scope("reviewer");
    let purpose = scope("keystone-review");
    let viewer = ViewerContext::from_resolved(world(), Recipient::Principal(principal.clone()), purpose.clone(), time(CUT));
    let mut usage = DisclosureUse { venue: DisclosureVenue::Internal(scope("review")),
        form: DisclosureForm::TypedValue, sources: BTreeMap::new() };
    let validity = interval(0, 4_000_000_000);
    let mut grants = Vec::new();
    for byte in [1, 2] {
        if byte == 1 && !allow_cer { continue; }
        let right = source_right(byte);
        usage.sources.insert(right, SourceUse::default());
        grants.push(RightsGrant { id: scope(&format!("pin-{byte}")), source: right, world: world(),
            recipients: BTreeSet::from([viewer.recipient().clone()]), purposes: BTreeSet::from([purpose.clone()]),
            venues: BTreeSet::from([usage.venue.clone()]), forms: BTreeSet::from([DisclosureForm::TypedValue]),
            fields: BTreeSet::new(), byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(), validity });
    }
    let policy = DisclosurePolicy::new(1, vec![(world(), Label::public())], vec![EntitlementGrant {
        id: scope("reviewer-grant"), principal, world: world(), compartments: Label::new([Restriction::Internal]).unwrap(),
        purposes: BTreeSet::from([purpose]), access: EntitlementAccess::Content, validity,
    }], grants).unwrap();
    Disclosure { viewer, policy, usage }
}

fn year_input(year: i32) -> KeystoneYear {
    let volume_basis = basis();
    let registry = Registry::new([volume_basis.clone()], []).unwrap();
    let days = if Month::new(year, 2).unwrap().end_inclusive().day() == 29 { 366 } else { 365 };
    let barrels = ExactQty::<LiquidVolume>::new(days, 0, 0, 0, volume_basis.id().clone(), &registry).unwrap();
    let fixture = fixture_with("C001060", year, MINOR, |line, spec, _| {
        if line != Page700Line::FiledTotal { return; }
        spec.key.cell.locator = if year == 2020 {
            FilingLocator::PageLine { page: "700".into(), line: "11".into(), column: Some("current-year".into()) }
        } else {
            FilingLocator::Xbrl { element: FilingQName { namespace: "urn:synthetic:ferc".into(),
                local_name: "NumberOfBarrelsReceivedAndDeliveredOutInterstate".into() },
                context: "annual".into(), dimensions: BTreeMap::new() }
        };
        spec.value = FilingValue::quantity(&barrels).unwrap();
        spec.raw_token = days.to_string();
    });
    let filing = fixture.selections.into_iter().find(|selection|
        matches!(selection.fact().value(), FilingValueView::Quantity { .. })).unwrap();
    let snapshot = SourcePin::from_supplied(SourcePinSpec { world: world(),
        receipt: RuntimeId::parse("rcpt_keystone").unwrap(), receipt_digest: hash(b"synthetic CER capture"),
        source_sha256: [1; 32], locator: "synthetic-CER.csv".into(), vintage: "v1".into(),
        publication_time: SupportedTime::at(time(PUBLICATION)), available_to_decider: AvailabilityTime::at(time(PUBLICATION)),
        sequence: 2 }).unwrap();
    let mut map_admission = admission(3, 0);
    map_admission.restrictions.rights = RightsManifest::new([source_right(2)]).unwrap();
    let binding = Line11Binding {
        raw_mapping_sha256: SourceSha256::parse_hex(&"02".repeat(32)).unwrap(), year,
        reporting_utc_offset_seconds: 0, published_company: "Synthetic".into(),
        cer_snapshot: snapshot.fingerprint(), selected_fact: filing.fact().id().clone(),
        selection_digest: filing.selection_digest(), filed_source_sha256: filing.fact().source_sha256(),
        coordinate: if year == 2020 {
            InterstateLine::LegacyDbf { table: "f6_annual_cost_serv".into(), respondent: 286, row: 110, column: "current-year".into() }
        } else { InterstateLine::Xbrl { taxonomy_namespace: "urn:synthetic:ferc".into() } },
        filed_basis: volume_basis, admission: map_admission,
    };
    let mut observations = Vec::new();
    for month in 1..=12 {
        for product in [Product::Light, Product::Heavy] {
            observations.push(CerFlow { source: snapshot.fingerprint(), record: (year - 2020) as u64 * 24 + observations.len() as u64 + 1,
                period: Month::new(year, month).unwrap(), product, company: binding.published_company.clone(),
                point: HASKETT.into(), trade_type: "Export".into(), direction: BorderDirection::IntoUnitedStates,
                unit: FlowUnit::CubicMetresPerDay,
                daily_token: if product == Product::Light { "0" } else { "0.158987294928" }.into() });
        }
    }
    let mut cer_admission = admission(2, 0);
    cer_admission.restrictions.rights = RightsManifest::new([source_right(1)]).unwrap();
    KeystoneYear { binding, snapshot, cer_admission, observations, filing }
}

fn policy() -> FilingVintagePolicy { FilingVintagePolicy::LatestAsKnownAt(time(CUT)) }

#[test]
fn six_actual_selections_require_each_annual_comparison_and_current_source_rights() {
    let mut years: Vec<_> = (2020..=2025).rev().map(year_input).collect();
    let reader = rights_reader(true);
    let panel = |years: &[KeystoneYear]| visible(reconcile_panel(years, &decision_scope(), &cut(),
        &policy(), &Label::public(), &reader.context()).unwrap());
    let matched = panel(&years).unwrap();
    assert_eq!(matched.years.len(), 6);
    assert!(matched.all_within_one_percent);
    for year in matched.years.values() { assert_eq!(year.comparison.absolute_relative_residual(), (0, 1)); }
    years[0].observations[1].daily_token = "4".into();
    let failed = panel(&years).unwrap();
    assert!(!failed.all_within_one_percent);
    assert!(!failed.years[&2025].comparison.within_one_percent);
    assert!(failed.years[&2024].comparison.within_one_percent);
    assert_eq!(panel(&years[1..]).unwrap_err(), KeystoneError::Incomplete);
    let record = years[0].observations[0].record;
    years[0].observations[0].record = years[1].observations[0].record;
    assert_eq!(panel(&years).unwrap_err(), KeystoneError::Duplicate);
    years[0].observations[0].record = record;
    years[0] = years[1].clone();
    assert_eq!(panel(&years).unwrap_err(), KeystoneError::Duplicate);
    let denied = rights_reader(false);
    // Current source rights refuse before revealing the duplicate-year diagnostic.
    assert!(matches!(reconcile_panel(&years, &decision_scope(), &cut(), &policy(),
        &Label::public(), &denied.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
}

#[test]
fn mismatched_raw_legacy_binding_and_unknown_availability_refuse() {
    let mut year = year_input(2020);
    let reader = rights_reader(true);
    let read = |input: &KeystoneYear| visible(reconcile_year(input, &decision_scope(), &cut(), &policy(),
        &Label::public(), &reader.context()).unwrap());
    let InterstateLine::LegacyDbf { row, .. } = &mut year.binding.coordinate else { unreachable!() };
    *row = 109;
    assert_eq!(read(&year).unwrap_err(), KeystoneError::SourceMismatch);
    year.cer_admission.available_to_decider = AvailabilityTime::Unknown;
    assert_eq!(read(&year).unwrap_err(), KeystoneError::VintageUnspecified);
}
