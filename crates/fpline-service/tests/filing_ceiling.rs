//! Source-backed movement ceilings through retained eTariff, BLS and Notice bytes.
//! All issuer acts and captures are synthetic integration evidence, never an
//! official notice cohort, qualification receipt or authorization to charge.
#![cfg(feature = "m0")]

#[path = "filing_capture_plan/mod.rs"] mod filing_capture_plan;
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;
#[path = "legal_store/fixture.rs"] #[allow(dead_code)] mod legal_fixture;
#[path = "filing_pct/sources.rs"] #[allow(dead_code)] mod filing_support;
#[path = "filing_ceiling/tariff.rs"] mod tariff;
#[cfg(feature = "m1")]
#[path = "filing_ceiling/capture.rs"] mod capture;
#[path = "filing_ceiling/notice.rs"] mod notice;
#[path = "filing_ceiling/fixture.rs"] mod fixture;
#[path = "filing_ceiling/resolve.rs"] mod resolve;
#[path = "filing_ceiling/rpc.rs"] mod rpc;
#[path = "filing_ceiling/index_known_answer.rs"] mod index_known_answer;

use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicI64, AtomicU64, Ordering}}, time::{SystemTime, UNIX_EPOCH}};
use fpline_claim::*;
use fpline_claim::{filing_quarters::{FilingQuarterBinding, FilingQuarterSource}, rate_basis::*};
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use fpline_filing::{admission::*, etariff::decode_etariff};
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlanSpec,
    SourceOperation, governor::{GovernorConfig, HostClass, HostConfig}, response::ReceivedResponse};
use fpline_ledger::{ContextId, ContextRef};
use fpline_money::{Ccy, Price};
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential,
    clock::RecordClock, harvest_store::{CapturedBytes, CaptureReceipt, PrepareOutcome},
    filing_store::*, legal_store::*, ceiling_inputs::*, notice_inputs::*,
    pct_inputs::{PctRateSpec, EtariffRateSelector, EtariffRateUnit},
    rev_cos_inputs::EtariffClauseSelector};
use fpline_tariff::{CeilingComparison, DecreaseDisposition, MovementChange};
use fpline_time::{AvailabilityTime, CivilDate, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::{BasisDefinition, BasisId, BasisRow, ClauseId, KindAndBasis, LiqBasis,
    Registry, RoundingMode, RuntimeId, Source, Unit};
use source_common::{Fixture, at, id, world};
use legal_fixture::Rig;
use fixture::{Case, Setup, setup};

const MAPPING: &[u8] = b"Synthetic movement interpretation: C001060 Item12; source-backed prior ceiling separately from filed rate; actual native FIL/REG/SRC cuts; independently selected tariff clauses and published notice. Internal screen only, no tariff effectiveness or qualification claim.";
const NOTICE_MAPPING: &[u8] = b"Synthetic notice interpretation: exact retained UTF8 spans and one complete BLS release; zero signed adjustment; published annual values at six decimals; half-even multiplier at six decimals; original native cuts retained.";

fn sha(bytes: &[u8]) -> SourceSha256 { SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap() }
fn visible<T>(value: Projected<T>) -> T { match value { Projected::Visible(value) => value, _ => panic!("expected visible synthetic ceiling inputs") } }
fn span(start: i64, end: i64) -> TimeInterval { TimeInterval::new(at(start), at(end)).unwrap() }
fn evidence(seconds: i64) -> TimeEvidence { TimeEvidence::new(TimeSource::Ntp, at(seconds), Some(0)).unwrap() }
fn config() -> GovernorConfig { GovernorConfig::new(vec![HostConfig {
    host: "example.invalid".into(), class: HostClass::FederalBulk, initial_backoff_seconds: 2, maximum_backoff_seconds: 16,
}], hash(b"synthetic source ceiling capture budget")).unwrap() }
fn date(year: i32, month: u8, day: u8) -> Instant { Instant::from_utc(CivilDate::new(year, month, day).unwrap(), 0, 0, 0).unwrap() }
fn year_span(year: i32) -> TimeInterval { TimeInterval::new(date(year, 7, 1), date(year + 1, 7, 1)).unwrap() }
fn current_span() -> TimeInterval { TimeInterval::new(date(2025, 8, 1), date(2026, 7, 1)).unwrap() }
fn previous_span() -> TimeInterval { TimeInterval::new(date(2024, 7, 1), date(2025, 8, 1)).unwrap() }
fn barrel() -> BasisRow { BasisRow::new(BasisId::parse("BASE-CEILING-BBL-GSV60").unwrap(), Unit::Barrel,
    BasisDefinition::Liquid(LiqBasis::Gsv60F), Source::new(
        r#"{"algorithm":"blake3","locator":"fixture:ceiling-barrel","origin":"synthetic","reference":"BASE-SYNTHETIC-CEILING"}"#,
        hash(b"fixture:ceiling-barrel")).unwrap()).unwrap() }
fn registry() -> Registry { Registry::new([barrel(), common::energy(1).basis_row().clone()], []).unwrap() }
// The reused filing-support module also defines an unused PCT tariff helper.
fn price(cents: i128) -> Price { Price::new(Ccy::Usd, cents, 2,
    KindAndBasis { kind: "liq_volume", basis: barrel().id().clone() }).unwrap() }
fn price_units(units: i128) -> Price { Price::new(Ccy::Usd, units, 4,
    KindAndBasis { kind: "liq_volume", basis: barrel().id().clone() }).unwrap() }
fn movement(effective: TimeInterval) -> RateBasisMovement { RateBasisMovement {
    carrier: "C001060".into(), origin: "synthetic-origin".into(), destination: "synthetic-destination".into(),
    service_or_tariff_item: RateBasisService::TariffItem("Item 12".into()),
    customer_scope: RateBasisCustomerScope::AllCustomers("ordinary service".into()),
    effective: RateBasisInterval::new(effective.start().unix_seconds(), effective.end().unix_seconds()).unwrap(),
} }
