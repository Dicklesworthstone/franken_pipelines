//! KA-RB-02 selected-notice service regressions over real governed captures,
//! admitted filings and retained legal history. Every source is synthetic;
//! these cases do not qualify the fourteen-version roster or movement stage.
#![cfg(all(feature = "m0", unix))]

#[path = "filing_capture_plan/mod.rs"] mod filing_capture_plan;
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;
#[path = "legal_store/fixture.rs"] #[allow(dead_code)] mod legal_fixture;
#[path = "filing_pct/sources.rs"] #[allow(dead_code)] mod filing_support;
#[path = "filing_config_common/mod.rs"] mod owner_config;
#[path = "filing_notice_known_answer/fixture.rs"] mod fixture;
#[path = "filing_notice_known_answer/cases.rs"] mod cases;
#[path = "filing_notice_known_answer/policy.rs"] mod policy;

use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicI64, AtomicU64, Ordering}}, time::{SystemTime, UNIX_EPOCH}};
use fpline_claim::*;
use fpline_claim::{filing_quarters::{FilingQuarterBinding, FilingQuarterSource}, rate_basis::*};
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_filing::{admission::*, etariff::decode_etariff};
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlanSpec,
    SourceOperation, governor::{GovernorConfig, HostClass, HostConfig}, response::ReceivedResponse};
use fpline_ledger::{ContextId, ContextRef};
use fpline_money::{Ccy, Price};
use fpline_service::{CallerSurface, FilingDeploymentConfig, ProcessRole, ServiceNode,
    ServiceRoleCap, SessionCredential, ServiceReply, ServiceRequest, clock::RecordClock,
    harvest_store::{CapturedBytes, CaptureReceipt, PrepareOutcome}, filing_store::*, legal_store::*,
    notice_inputs::*, pct_inputs::{PctRateSpec, EtariffRateSelector, EtariffRateUnit}};
use fpline_time::{AvailabilityTime, CivilDate, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::{BasisDefinition, BasisId, BasisRow, KindAndBasis, LiqBasis,
    Registry, RoundingMode, RuntimeId, Source, Unit};
use source_common::{Fixture, at, id, world};
use legal_fixture::Rig;
use fixture::{Case, Setup};

const MAPPING: &[u8] = b"Synthetic selected-notice interpretation: exact captured UTF8 spans; calendar-year BLS observations; explicitly published annual precision; signed PPI-FG adjustment; half-even multiplier at six decimals; native FIL/REG/SRC cuts. Not official evidence or a complete known-answer qualification.";
type Args = BTreeMap<String, JsonValue>;

fn sha(bytes: &[u8]) -> SourceSha256 { SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap() }
fn visible<T>(value: Projected<T>) -> T {
    match value { Projected::Visible(value) => value, _ => panic!("expected visible synthetic notice evidence") }
}
fn span(start: i64, end: i64) -> TimeInterval { TimeInterval::new(at(start), at(end)).unwrap() }
fn evidence(seconds: i64) -> TimeEvidence { TimeEvidence::new(TimeSource::Ntp, at(seconds), Some(0)).unwrap() }
fn config() -> GovernorConfig {
    GovernorConfig::new(vec![HostConfig { host: "example.invalid".into(), class: HostClass::FederalBulk,
        initial_backoff_seconds: 2, maximum_backoff_seconds: 16 }], hash(b"synthetic notice capture budget")).unwrap()
}
fn date(year: i32, month: u8, day: u8) -> Instant {
    Instant::from_utc(CivilDate::new(year, month, day).unwrap(), 0, 0, 0).unwrap()
}
fn year_span(year: i32) -> TimeInterval { TimeInterval::new(date(year, 7, 1), date(year + 1, 7, 1)).unwrap() }
fn registry() -> Registry { Registry::new([common::energy(1).basis_row().clone()], []).unwrap() }

// Required by the existing filing-support module's separate unused tariff
// helpers. Actual tests below use its real filed-fact admission path only.
fn barrel() -> BasisRow {
    BasisRow::new(BasisId::parse("BASE-CEILING-BBL-GSV60").unwrap(), Unit::Barrel,
        BasisDefinition::Liquid(LiqBasis::Gsv60F), Source::new(
            r#"{"algorithm":"blake3","locator":"fixture:ceiling-barrel","origin":"synthetic","reference":"BASE-SYNTHETIC-CEILING"}"#,
            hash(b"fixture:ceiling-barrel")).unwrap()).unwrap()
}
fn price(cents: i128) -> Price {
    Price::new(Ccy::Usd, cents, 2, KindAndBasis { kind: "liq_volume", basis: barrel().id().clone() }).unwrap()
}
fn movement(effective: TimeInterval) -> RateBasisMovement {
    RateBasisMovement { carrier: "C001060".into(), origin: "synthetic-origin".into(), destination: "synthetic-destination".into(),
        service_or_tariff_item: RateBasisService::TariffItem("Item 12".into()),
        customer_scope: RateBasisCustomerScope::AllCustomers("ordinary service".into()),
        effective: RateBasisInterval::new(effective.start().unix_seconds(), effective.end().unix_seconds()).unwrap() }
}
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue { owner_config::object(fields) }
fn array(value: &JsonValue) -> &[JsonValue] {
    let JsonValue::Array(value) = value else { panic!("expected bounded array") }; value
}
fn ok(reply: &ServiceReply) {
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human); assert!(reply.envelope.refusal().is_none());
}
fn refused(reply: &ServiceReply, code: u16) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.refusal().unwrap().code(), code, "{}", reply.human);
}
fn hidden(reply: &ServiceReply) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    for key in ["cases", "conforms", "selected_case_count", "resolved_case_count", "matched_case_count",
        "distinct_selected_version_count", "source_evidence", "notice_basis", "computed_millionths", "published_millionths"] {
        assert!(!reply.envelope.data().contains_key(key), "hidden notice evidence exposed {key}");
    }
    if let Some(value) = reply.envelope.data().get("untrusted") { assert!(array(value).is_empty()); }
}
fn args(anchor: &str, year: u64, selector: Option<&str>) -> Args {
    let mut args = BTreeMap::from([
        ("ka_id".into(), JsonValue::string("KA-RB-02")), ("index_year".into(), JsonValue::unsigned(year)),
        ("as_of".into(), JsonValue::string(anchor)), ("allow_older_cut".into(), JsonValue::Bool(true)),
    ]);
    if let Some(selector) = selector { args.insert("oracle".into(), JsonValue::string(selector)); }
    args
}
