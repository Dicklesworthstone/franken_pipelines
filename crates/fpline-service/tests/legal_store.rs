//! Durable legal authority over actual governed captures and canonical records.
//! The rates, issuer interpretations and availability evidence are synthetic
//! regression inputs, never a qualified tariff, issuer or known-answer gate.
#![cfg(feature = "m0")]

#[path = "filing_capture_plan/mod.rs"] mod filing_capture_plan;
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;
#[path = "legal_store/fixture.rs"] mod fixture;
#[path = "legal_store/history.rs"] mod history;
#[path = "legal_store/boundaries.rs"] mod boundaries;
#[path = "legal_store/disclosure.rs"] mod disclosure;

use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicI64, AtomicU64, Ordering}}, time::{SystemTime, UNIX_EPOCH}};
use fpline_claim::*;
use fpline_core::{Digest, WorldId, hash::{hash, sha256_bytes}};
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlanSpec,
    SourceOperation, governor::{GovernorConfig, HostClass, HostConfig}, response::ReceivedResponse};
use fpline_ledger::{ContextId, ContextRef};
use fpline_money::{Ccy, Price};
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential,
    clock::RecordClock, harvest_store::{CapturedBytes, CaptureReceipt, PrepareOutcome}, legal_store::*};
use fpline_time::{AvailabilityTime, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::Registry;
use source_common::{Fixture, at, id, world};
use fixture::{Rig, rate_spec};

const SOURCE_A: &[u8] = b"Synthetic tariff rate A: USD 0.4300 per Dth, schedule FT, effective fixture interval. No real tariff authority.";
const EVIDENCE_A: &[u8] = b"Synthetic source-owner admission A: ingested issuer act, publication and availability explicitly declared by regression fixture; not inferred from retrieval or viewer labels.";
const SOURCE_B: &[u8] = b"Synthetic tariff rate B: USD 0.4000 per Dth, correction or status change explicitly selected by the individual fixture.";
const EVIDENCE_B: &[u8] = b"Synthetic source-owner admission B: separate ingested issuer act, publication, status and availability evidence. Not independent issuer qualification.";
const SOURCE_OTHER: &[u8] = b"Synthetic unrelated source; must never substitute for a provenance-pinned tariff.";

fn sha(bytes: &[u8]) -> SourceSha256 {
    SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap()
}
fn visible<T>(result: Projected<T>) -> T {
    match result { Projected::Visible(value) => value, _ => panic!("expected visible synthetic legal evidence") }
}
fn span(start: i64, end: i64) -> TimeInterval { TimeInterval::new(at(start), at(end)).unwrap() }
fn evidence(seconds: i64) -> TimeEvidence { TimeEvidence::new(TimeSource::Ntp, at(seconds), Some(0)).unwrap() }
fn registry() -> Registry { Registry::new([common::energy(1).basis_row().clone()], []).unwrap() }
fn final_status() -> LegalStatus { LegalStatus::Final { judicial_review_pending: false } }
fn config() -> GovernorConfig { GovernorConfig::new(vec![HostConfig {
    host: "example.invalid".into(), class: HostClass::FederalBulk,
    initial_backoff_seconds: 2, maximum_backoff_seconds: 16,
}], hash(b"synthetic legal-history capture budget")).unwrap() }

fn rate(sources: &[&CapturedBytes], witness: &CapturedBytes, version: u64, amount: i128,
    effective: TimeInterval, status: LegalStatus) -> LegalFact {
    LegalFact::from_admitted_act(rate_spec(sources, witness, version, amount, effective, status),
        &Label::public()).unwrap()
}
fn selected(rig: &Rig, anchor: &str, decided_at: i64, effective: TimeInterval) -> StoredLegalSelection {
    visible(rig.read(anchor, decided_at, effective).unwrap()).unwrap()
}
fn timeline(selection: &StoredLegalSelection) -> Vec<(TimeInterval, LegalFactId, LegalStatus)> {
    selection.selection.segments().iter().map(|segment|
        (segment.interval(), segment.view().id(), segment.view().status())).collect()
}
fn assert_unavailable(result: Projected<Result<StoredLegalSelection, RecordError>>) {
    match result {
        Projected::NotFound => {},
        Projected::Visible(Err(error)) => assert_eq!(error.refusal_code(), Some(222)),
        other => panic!("unavailable legal history exposed a selection: {other:?}"),
    }
}
