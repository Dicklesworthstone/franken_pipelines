//! The Emerson I CSV is an actual-byte excerpt. Publication, catalogue,
//! admission, world, rights and synthetic correction fixtures are test inputs.
mod cer_common;
mod source_common;

use cer_common::{Disclosure, at, capture, csv, cut, date, row, schema, sha, snapshot};
use fpline_claim::{ClaimError, Label, Projected, QueryCut, RefusalCode};
use fpline_harvest::{SourceCatalog, cer::*};
use fpline_time::{AvailabilityTime, CivilDate, SupportedTime};
use std::collections::BTreeSet;

const TEST_SOURCE: &str = "cer.throughput.synthetic";
const MAINLINE: &str = "cer.throughput.tcpl-mainline";
const EMERSON: &[u8] = include_bytes!("fixtures/cer/tcpl-mainline-excerpt.csv");

fn catalogue(key: &str, tolerance: u64) -> SourceCatalog {
    let toml = source_common::registry(&[key], source_common::ROBOTS)
        .replace("expected_seconds = 86400, tolerance_seconds = 3600",
                 &format!("expected_seconds = 20, tolerance_seconds = {tolerance}"));
    SourceCatalog::load(&toml).unwrap()
}

fn decision(catalog: &SourceCatalog) -> CerSliceRead<'_> {
    CerSliceRead::Decision { catalog, expected_catalog: catalog.pin() }
}

fn request(source: &CerGasSnapshot, start: CivilDate, end_exclusive: CivilDate) -> CerCoverageRequest {
    CerCoverageRequest {
        key: source.rows()[0].key.clone(),
        start,
        end_exclusive,
        required: BTreeSet::from([CerCoverageQuantity::Volume, CerCoverageQuantity::Energy]),
        schema: source.schema().fingerprint(),
        read: CerCoverageRead::LatestAtCut,
    }
}

struct Fixture {
    history: CerGasHistory,
    disclosure: Disclosure,
}
impl Fixture {
    fn new(snapshots: Vec<CerGasSnapshot>) -> Self {
        Self { disclosure: Disclosure::new(&snapshots), history: CerGasHistory::new(snapshots).unwrap() }
    }
    fn read(&self, request: &CerCoverageRequest, read: CerSliceRead<'_>, cut: &QueryCut)
        -> Result<Projected<Result<CerValidatedSlice, CerError>>, ClaimError>
    {
        self.history.project_validated_slice(request, read, cut, &Label::public(), &self.disclosure.context())
    }
    fn visible(&self, request: &CerCoverageRequest, read: CerSliceRead<'_>, cut: &QueryCut)
        -> Result<CerValidatedSlice, CerError>
    {
        match self.read(request, read, cut).unwrap() {
            Projected::Visible(result) => result,
            other => panic!("expected a visible outcome, got {other:?}"),
        }
    }
}

#[test]
fn emerson_source_tokens_survive_the_decision_read_and_exact_historical_replay() {
    assert_eq!(sha(EMERSON).to_hex(), "673087d7692ec6941dd5573a4e1fd76672a9b34b21fb74197c354c9042d098f5");
    let mut metadata = capture(EMERSON, 1, 0);
    metadata.source_key = MAINLINE.to_owned();
    metadata.publication = AvailabilityTime::Supported(SupportedTime::new(at(0), at(3)).unwrap());
    metadata.retrieved_at = at(10);
    metadata.admission.available_to_decider = AvailabilityTime::at(at(12));
    let mut later = metadata.clone();
    later.revision = 2;
    later.publication = AvailabilityTime::at(at(24));
    later.retrieved_at = at(24);
    later.admission.sequence = 2;
    later.admission.available_to_decider = AvailabilityTime::at(at(24));
    let original = CerGasSnapshot::parse(EMERSON, schema(), metadata).unwrap();
    let repeated = CerGasSnapshot::parse(EMERSON, schema(), later).unwrap();
    let start = CivilDate::new(2006, 1, 1).unwrap();
    let mut req = request(&original, start, start.checked_add_days(2).unwrap());
    let f = Fixture::new(vec![repeated, original]);
    let catalog = catalogue(MAINLINE, 5);
    let fresh = f.visible(&req, decision(&catalog), &cut(2, 25)).unwrap();
    assert_eq!(fresh.coverage().current().revision, 2);
    assert_eq!(fresh.coverage().last_complete().unwrap().revision, 1);
    assert_eq!(fresh.days().len(), 2);
    let first = &fresh.days()[0];
    assert_eq!(first.quantities[&CerCoverageQuantity::Volume].raw_token(), "13228.44");
    assert_eq!(first.quantities[&CerCoverageQuantity::Energy].raw_token(), "496066.5");
    assert_eq!(fresh.days()[1].quantities[&CerCoverageQuantity::Energy].raw_token(), "487154.25");
    assert_eq!(first.quantities.len(), 2);
    assert_eq!(first.date, start);
    assert_eq!(first.record, 1);
    assert_ne!(first.locator, fresh.days()[1].locator);
    assert!(matches!(fresh.usage(), CerSliceUse::Decision { expected_seconds: 20, tolerance_seconds: 5, .. }));
    assert_eq!(f.visible(&req, decision(&catalog), &cut(2, 26)).unwrap_err().refusal_code(), Some(241));
    req.read = CerCoverageRead::ExactAtCut { revision: 1, source_sha256: sha(EMERSON) };
    let historic = f.visible(&req, CerSliceRead::Historical, &cut(2, 200)).unwrap();
    assert_eq!(historic.usage(), CerSliceUse::Historical);
    assert_eq!(historic.days(), fresh.days());
    assert_eq!(historic.coverage().current().revision, 1);
    assert_ne!(historic.fingerprint(), fresh.fingerprint());
    assert_eq!(f.visible(&req, decision(&catalog), &cut(2, 200)), Err(CerError::InvalidCapture));
    assert_eq!(f.visible(&req, CerSliceRead::Historical, &cut(2, 11)), Err(CerError::AvailabilityLookahead));
}

#[test]
fn a_withdrawal_does_not_extend_freshness_and_a_reinstatement_has_its_own_clock() {
    let bytes = csv(&[row(1, "1", "37.5"), row(2, "2", "75")]);
    let original = snapshot(&bytes, 1, 0);
    let withdrawn = snapshot(&csv(&[row(2, "2", "75")]), 2, 10);
    let reinstated = snapshot(&bytes, 3, 30);
    let mut req = request(&original, date(1), date(3));
    let f = Fixture::new(vec![withdrawn.clone(), reinstated, original]);
    let catalog = catalogue(TEST_SOURCE, 0);
    assert_eq!(f.visible(&req, decision(&catalog), &cut(2, 15)), Err(CerError::NoObservation));
    assert_eq!(f.visible(&req, decision(&catalog), &cut(2, 21)), Err(CerError::StaleSource));
    let valid = f.visible(&req, decision(&catalog), &cut(3, 50)).unwrap();
    assert_eq!(valid.coverage().last_complete().unwrap().revision, 3);
    assert_eq!(f.visible(&req, decision(&catalog), &cut(3, 51)), Err(CerError::StaleSource));
    req.read = CerCoverageRead::ExactAtCut { revision: 2, source_sha256: withdrawn.capture().source_sha256 };
    assert_eq!(f.visible(&req, CerSliceRead::Historical, &cut(3, 100)), Err(CerError::NoObservation));
}

#[test]
fn the_exact_card_pin_and_authentication_boundary_guard_the_decision() {
    let original = snapshot(&csv(&[row(1, "1", "37.5")]), 1, 0);
    let req = request(&original, date(1), date(2));
    let mut f = Fixture::new(vec![original]);
    let first = catalogue(TEST_SOURCE, 0);
    let extended = catalogue(TEST_SOURCE, 8);
    let other = catalogue(MAINLINE, 0);
    let wrong_pin = CerSliceRead::Decision { catalog: &extended, expected_catalog: first.pin() };
    let fresh = f.visible(&req, decision(&first), &cut(1, 10)).unwrap();
    let extended_view = f.visible(&req, decision(&extended), &cut(1, 10)).unwrap();
    assert_ne!(fresh.fingerprint(), extended_view.fingerprint());
    assert_eq!(f.visible(&req, wrong_pin, &cut(1, 10)), Err(CerError::SourceMismatch));
    assert_eq!(f.visible(&req, decision(&other), &cut(1, 10)).unwrap_err().refusal_code(), Some(240));
    assert_eq!(f.visible(&req, CerSliceRead::Historical, &cut(1, 100)), Err(CerError::InvalidCapture));
    f.disclosure.grants.clear();
    f.disclosure.replace_grants();
    // Revocation takes precedence over an otherwise observable age or catalogue mismatch.
    let assert_rights = |outcome| match outcome {
        Err(ClaimError::Refused(refusal)) => assert_eq!(refusal.code, RefusalCode::GrantConditionsExceeded),
        Ok(Projected::Visible(Err(error))) => assert_eq!(CerError::refusal_code(&error), Some(344)),
        other => panic!("expected current source-rights refusal, got {other:?}"),
    };
    for read in [decision(&first), wrong_pin] {
        assert_rights(f.read(&req, read, &cut(1, 100)));
    }
    assert_rights(fresh.project(&Label::public(), &f.disclosure.context()));
}
