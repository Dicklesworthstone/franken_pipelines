#![allow(dead_code)]
//! Admitted synthetic selections, not extraction or official KA fixtures.
use crate::{common::{digest, energy, interval, scope, time}, filing_common as fc, records_common};
use fpline_claim::*;
use fpline_claim::filing_quarters::*;
use fpline_time::{AvailabilityTime, TimeInterval};
use fpline_units::{Digest, Rational};
use std::collections::{BTreeMap, BTreeSet};

pub fn rights() -> SourceRights {
    SourceRights { source: Digest::from_bytes(*fc::source().as_bytes()), terms: digest("quarter-source-terms") }
}
pub fn reader() -> records_common::Disclosure {
    let mut reader = records_common::disclosure(&fc::world(), true);
    let right = rights();
    reader.usage.sources.insert(right, SourceUse::default());
    reader.policy = DisclosurePolicy::new(1, vec![(fc::world(), Label::public())], vec![
        EntitlementGrant { id: scope("quarter-internal"), principal: scope("reviewer"), world: fc::world(),
            compartments: Label::new([Restriction::Internal]).unwrap(), purposes: [scope("fixture")].into(),
            access: EntitlementAccess::Content, validity: interval(-100_000, 40_000_000) },
    ], vec![RightsGrant {
        id: scope("quarter-source"), source: right, world: fc::world(),
        recipients: [reader.viewer.recipient().clone()].into(), purposes: [scope("fixture")].into(),
        venues: [reader.usage.venue.clone()].into(), forms: [DisclosureForm::TypedValue].into(),
        fields: BTreeSet::new(), byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(),
        required_conditions: BTreeSet::new(), validity: interval(-100_000, 40_000_000),
    }]).unwrap();
    reader
}
pub fn admission() -> FilingAdmission {
    FilingAdmission { sequence: 1, ordinal: 0, available_to_decider: AvailabilityTime::at(time(1)),
        witness: digest("synthetic-quarter-interpretation"), restrictions: SourceRestrictions {
            label: Label::public(), rights: RightsManifest::new([rights()]).unwrap() } }
}
pub fn decision() -> FilingDecisionScope {
    FilingDecisionScope { world: fc::world(), context: scope("quarter-review"), principal: scope("decider"),
        observation_policy: digest("quarter-operational-policy") }
}
pub fn cut() -> QueryCut { records_common::known(10, 32_000_001) }
pub fn policy() -> FilingVintagePolicy { FilingVintagePolicy::LatestAsKnownAt(cut().at()) }
pub fn coordinate(line: &str) -> FilingQuantityCoordinate {
    FilingQuantityCoordinate::PageLine { page: "520".into(), line: line.into(), column: Some("value".into()) }
}
pub fn contract(line: &str) -> FilingQuarterContract {
    FilingQuarterContract { mapping_source: fc::source(), admission: admission(), scope: decision(),
        cut: cut(), policy: policy(), respondent: FilingRespondent::Cid(scope("C000001")), year: 1970,
        reporting_utc_offset_seconds: 0, family: FilingQuarterFamily::GasForm2,
        vintage: FilingVintage::OriginallyFiled, coordinate: coordinate(line), basis: energy(1).basis_row().clone() }
}
pub fn selected(cell: FilingCell, value: FilingValue, vintage: FilingVintage, mode: FilingReadMode) -> FilingQuarterSource {
    selected_with_raw_source(cell, value, vintage, mode, fc::source(), true)
}
pub fn selected_with_raw_source(cell: FilingCell, value: FilingValue, vintage: FilingVintage,
    mode: FilingReadMode, actual_source: SourceSha256, licensed: bool) -> FilingQuarterSource {
    let (mut spec, _) = fc::fixture(1, vintage, 32_000_000);
    let restrictions = if licensed { admission().restrictions } else { fc::restrictions() };
    let mut act_spec = fc::act_spec(32_000_000);
    act_spec.payload = LegalPayload::clause("synthetic quarter source".into(), actual_source).unwrap();
    act_spec.provenance.sources = [actual_source].into();
    act_spec.input_restrictions = BTreeMap::from([(RecordInputId::Source(actual_source), restrictions.clone())]);
    let act = LegalFact::from_admitted_act(act_spec, &Label::public()).unwrap();
    spec.key.cell = cell.clone(); spec.value = value;
    spec.source_sha256 = actual_source; spec.rights = restrictions.rights.clone();
    let history = FilingHistory::from_admitted(decision(), vec![AdmittedFilingFact {
        fact: fc::build(spec, &act), public_proof: None, admission: FilingAdmission {
            restrictions, ..admission() },
    }], vec![], vec![]).unwrap();
    let query = FilingQuery { cell: cell.clone(), policy: Some(policy()), cut: cut(),
        parser: fc::parser("v1"), mode, require_fact: None };
    let reader = if licensed { reader() } else { records_common::disclosure(&fc::world(), false) };
    let Projected::Visible(Ok(selected)) = history.project(&query, &reader.context()).unwrap()
        else { panic!("expected a synthetic filing selection"); };
    let binding = FilingQuarterBinding { cell, extraction: fc::parser("v1"),
        source_sha256s: selected.material_source_sha256s().clone(), expected_fact: Some(selected.fact().id().clone()) };
    FilingQuarterSource { binding, selected: Some(selected) }
}
pub fn source(form: FilingForm, period: TimeInterval, line: &str, value: i128) -> FilingQuarterSource {
    let mut cell = fc::cell("520", line); cell.form = form; cell.period = FilingPeriod::Duration(period);
    selected(cell, FilingValue::quantity(&energy(value)).unwrap(), FilingVintage::OriginallyFiled, FilingReadMode::Operational)
}
pub fn direct(quarter: u8, value: i128) -> FilingQuarterRequest {
    FilingQuarterRequest { contract: contract("fuel"), quarter, inputs: FilingQuarterInputs::Direct(source(
        if quarter == 4 { FilingForm::Form2 } else { FilingForm::Form3Q },
        filing_quarter_period(1970, quarter, 0).unwrap(), "fuel", value)) }
}
pub fn ytd(quarter: u8, value: i128) -> FilingQuarterSource {
    source(FilingForm::Form3Q, filing_ytd_period(1970, quarter, 0).unwrap(), "fuel", value)
}
pub fn annual(value: i128) -> FilingQuarterSource {
    source(FilingForm::Form2, filing_ytd_period(1970, 4, 0).unwrap(), "fuel", value)
}
pub fn value(request: &FilingQuarterRequest) -> Result<FilingQuarterView, FilingQuarterError> {
    let reader = reader();
    match request.project(&Label::public(), &reader.context()).unwrap() {
        Projected::Visible(result) => result, other => panic!("expected visible: {other:?}"),
    }
}
pub fn rat(value: i128) -> Rational { Rational::from_integer(value) }
