//! Source-backed regression with immutable FilingActs, filings and history projections.
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-claim/tests/filing_common/mod.rs"] mod filing_common;

use common::{digest, energy, scope, time};
use filing_common as fc;
use fpline_claim::*;
use fpline_ratebase::census::{CensusKey, CensusPins, source::*};
use fpline_time::{AvailabilityTime, CivilDate, Instant, TimeInterval};
use std::collections::{BTreeMap, BTreeSet};

fn q(name: &str) -> FilingQName {
    FilingQName { namespace: "urn:test:form2".into(), local_name: name.into() }
}
fn period(year: i32) -> TimeInterval {
    let start = |y| Instant::from_utc(CivilDate::new(y, 1, 1).unwrap(), 0, 0, 0).unwrap();
    TimeInterval::new(start(year), start(year + 1)).unwrap()
}
fn source_right() -> SourceRights {
    SourceRights { source: fpline_core::Digest::from_bytes(*fc::source().as_bytes()),
        terms: digest("synthetic-census-terms") }
}

fn authorized_reader() -> records_common::Disclosure {
    let mut reader = records_common::disclosure(&fc::world(), true);
    let principal = scope("reviewer");
    let purpose = scope("fixture");
    let validity = common::interval(-100_000, 40_000_000);
    let right = source_right();
    reader.usage.sources.insert(right, SourceUse::default());
    reader.policy = DisclosurePolicy::new(1, vec![(fc::world(), Label::public())], vec![
        EntitlementGrant { id: scope("census-reader"), principal, world: fc::world(),
            compartments: Label::new([Restriction::Internal]).unwrap(), purposes: [purpose.clone()].into(),
            access: EntitlementAccess::Content, validity },
    ], vec![RightsGrant {
        id: scope("census-source"), source: right, world: fc::world(),
        recipients: [reader.viewer.recipient().clone()].into(), purposes: [purpose].into(),
        venues: [reader.usage.venue.clone()].into(), forms: [DisclosureForm::TypedValue].into(),
        fields: BTreeSet::new(), byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(),
        required_conditions: BTreeSet::new(), validity,
    }]).unwrap();
    reader
}

fn snapshot() -> Page520Snapshot {
    snapshot_with_form(FilingForm::Form2)
}

fn snapshot_with_form(form: FilingForm) -> Page520Snapshot {
    // Test dates are 1970 and 1971 so the cut also falls after the reporting period.
    let key = CensusKey { cid: scope("C000001"), year: 1970,
        system: FilingDimensionValue::Typed("north".into()) };
    let decision = FilingDecisionScope { world: fc::world(), context: scope("review"),
        principal: scope("decider"), observation_policy: digest("census-policy") };
    let published = 32_000_000;
    let cut = records_common::known(10, published + 1);
    let reader = records_common::disclosure(&fc::world(), false);
    let axis = q("SystemAxis");
    let selected = |name: &str, amount| {
        let (mut spec, act) = fc::fixture(amount, FilingVintage::OriginallyFiled, published);
        spec.key.cell.form = form.clone();
        spec.key.cell.period = FilingPeriod::Duration(period(key.year));
        spec.key.cell.locator = FilingLocator::Xbrl { element: q(name), context: "annual".into(),
            dimensions: BTreeMap::from([(axis.clone(), FilingDimensionValue::Typed("<gas>north</gas>".into()))]) };
        let cell = spec.key.cell.clone();
        let history = FilingHistory::from_admitted(decision.clone(), vec![AdmittedFilingFact {
            fact: fc::build(spec, &act), public_proof: None, admission: FilingAdmission {
                sequence: 1, ordinal: 0, available_to_decider: AvailabilityTime::at(time(published)),
                witness: digest(name), restrictions: fc::restrictions(),
            },
        }], vec![], vec![]).unwrap();
        let query = FilingQuery { cell, policy: Some(FilingVintagePolicy::LatestAsKnownAt(cut.at())),
            cut: cut.clone(), parser: fc::parser("v1"), mode: FilingReadMode::Operational, require_fact: None };
        match history.project(&query, &reader.context()).unwrap() {
            Projected::Visible(Ok(selection)) => selection,
            other => panic!("expected visible filing selection: {other:?}"),
        }
    };
    let receipts = selected("Receipts", 100);
    let deliveries = selected("Deliveries", 103);
    let lauf = selected("Lauf", -3);
    let total = selected("Total", 100);
    let row = Page520Selections { key, filing_id: scope(&format!("filing-{published}")),
        published: time(published), source: fc::source(),
        receipts_16: Some(receipts), deliveries_30: Some(deliveries),
        lauf_32: Some(lauf), filed_total_34: Some(total) };
    Page520Snapshot {
        pins: CensusPins { snapshot: fc::source(), linkbase: fc::source(), tolerance_row: fc::source() },
        cut, decision, read_mode: FilingReadMode::Operational,
        concepts: Page520Concepts { receipts_16: q("Receipts"), deliveries_30: q("Deliveries"),
            lauf_32: q("Lauf"), filed_total_34: q("Total") },
        system_axis: axis, members: BTreeMap::from([(FilingDimensionValue::Typed("<gas>north</gas>".into()),
            FilingDimensionValue::Typed("north".into()))]), totals: BTreeSet::new(), basis: energy(1).basis_row().clone(),
        minutes_east_of_utc: 0, restrictions: SourceRestrictions { label: Label::public(),
            rights: RightsManifest::new([source_right()]).unwrap() }, roster: vec![row],
    }
}

#[test]
fn census_reads_actual_filing_values_and_rejects_swapped_operands_or_civil_windows() {
    let mut snapshot = snapshot();
    let reader = authorized_reader();
    let run = |s: &Page520Snapshot| s.project(&Label::public(), &reader.context()).unwrap();
    let Projected::Visible(Ok(result)) = run(&snapshot) else { panic!("expected a visible census"); };
    assert_eq!(result.complete_receipts.matched.len(), 1);
    assert_eq!(result.filed_arithmetic.matched.len(), 1);
    let row = &mut snapshot.roster[0];
    std::mem::swap(&mut row.deliveries_30, &mut row.lauf_32);
    assert!(matches!(run(&snapshot), Projected::Visible(Err(SourceCensusError::SourceMismatch))));
    let mut unmapped = self::snapshot();
    unmapped.members.clear();
    assert!(matches!(run(&unmapped), Projected::Visible(Err(SourceCensusError::SourceMismatch))));
    let mut other = self::snapshot();
    other.minutes_east_of_utc = -300;
    assert!(matches!(run(&other), Projected::Visible(Err(SourceCensusError::SourceMismatch))));
}

#[test]
fn census_roster_rights_hide_both_member_counts_and_diagnostics() {
    let mut snapshot = snapshot();
    snapshot.restrictions.label = Label::new([Restriction::Internal]).unwrap();
    snapshot.concepts.lauf_32 = snapshot.concepts.receipts_16.clone();
    let public = records_common::disclosure(&fc::world(), false);
    let internal = authorized_reader();
    let revoked = records_common::disclosure(&fc::world(), true);
    assert!(matches!(snapshot.project(&Label::public(), &public.context()).unwrap(), Projected::NotFound));
    assert!(matches!(snapshot.project(&Label::public(), &revoked.context()),
        Err(ClaimError::Refused(refusal)) if refusal.code == RefusalCode::GrantConditionsExceeded));
    assert!(matches!(snapshot.project(&Label::public(), &internal.context()).unwrap(),
        Projected::Visible(Err(SourceCensusError::InvalidMapping))));
    snapshot.restrictions.rights = RightsManifest::new([]).unwrap();
    assert!(matches!(snapshot.project(&Label::public(), &internal.context()).unwrap(),
        Projected::Visible(Err(SourceCensusError::MissingSourceRights))));
}

#[test]
fn census_accepts_nonmajor_form_2a_facts() {
    let snapshot = snapshot_with_form(FilingForm::Form2A);
    let reader = authorized_reader();
    let Projected::Visible(Ok(result)) = snapshot.project(&Label::public(), &reader.context()).unwrap() else {
        panic!("Form 2-A nonmajor census snapshot must be accepted");
    };
    assert_eq!(result.complete_receipts.matched.len(), 1);
    assert_eq!(result.filed_arithmetic.matched.len(), 1);
}

#[test]
fn pinned_release_reads_original_fact_names_and_preserves_canonical_system() {
    let mut snapshot = snapshot();
    let reader = authorized_reader();
    let release = Page520Taxonomy {
        concepts: snapshot.concepts.clone(),
        system_axis: snapshot.system_axis.clone(),
        members: snapshot.members.clone(),
    };
    let canonical_namespace = String::from("urn:test:subsequent-form2-release");
    for name in [&mut snapshot.concepts.receipts_16, &mut snapshot.concepts.deliveries_30,
        &mut snapshot.concepts.lauf_32, &mut snapshot.concepts.filed_total_34, &mut snapshot.system_axis] {
        name.namespace = canonical_namespace.clone();
    }
    let sender = Label::public();
    let view = reader.context();
    assert!(matches!(snapshot.project(&sender, &view).unwrap(),
        Projected::Visible(Err(SourceCensusError::SourceMismatch))));

    let source = snapshot.roster[0].source;
    let mapped = BTreeMap::from([(source, &release)]);
    let Projected::Visible(Ok(result)) = snapshot.project_with_taxonomies(&sender, &view, &mapped).unwrap()
        else { panic!("expected release-bound selection"); };
    assert!(result.complete_receipts.matched.contains(&snapshot.roster[0].key));
    assert!(result.filed_arithmetic.matched.contains(&snapshot.roster[0].key));
    let mut swapped = release.clone();
    std::mem::swap(&mut swapped.concepts.deliveries_30, &mut swapped.concepts.lauf_32);
    assert!(matches!(snapshot.project_with_taxonomies(&sender, &view, &BTreeMap::from([(source, &swapped)])).unwrap(),
        Projected::Visible(Err(SourceCensusError::SourceMismatch))));
}
