//! Source-backed signed PCT from actual eTariff/XBRL parsers and durable owners.
//! Every capture and issuer interpretation is synthetic regression evidence.
//! These fixtures establish neither official tariff authority nor a KA pass.
#![cfg(feature = "m0")]

#[path = "filing_capture_plan/mod.rs"] mod filing_capture_plan;
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;
#[path = "legal_store/fixture.rs"] #[allow(dead_code)] mod legal_fixture;
#[path = "filing_pct/sources.rs"] mod sources;
#[path = "filing_pct/resolve.rs"] mod resolve;
#[path = "filing_pct/rpc.rs"] mod rpc;
#[path = "filing_pct/index_known_answer.rs"] mod index_known_answer;

use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicI64, AtomicU64, Ordering}}, time::{SystemTime, UNIX_EPOCH}};
use fpline_claim::*;
use fpline_claim::{filing_quarters::{FilingQuarterBinding, FilingQuarterSource}, rate_basis::*};
use fpline_core::{Digest, WorldId, hash::{hash, sha256_bytes}};
use fpline_filing::{admission::*, etariff::{EtariffRecordKey, decode_etariff}};
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlanSpec,
    SourceOperation, governor::{GovernorConfig, HostClass, HostConfig}, response::ReceivedResponse};
use fpline_ledger::{ContextId, ContextRef};
use fpline_money::{Ccy, Price};
use fpline_regscreen::pct::{PctDisposition, PctRole, PctUndecidableReason};
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential,
    clock::RecordClock, harvest_store::{CapturedBytes, CaptureReceipt, PrepareOutcome},
    filing_store::*, legal_store::*, pct_inputs::*};
use fpline_time::{AvailabilityTime, CivilDate, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::{BasisDefinition, BasisId, BasisRow, KindAndBasis, LiqBasis, Rational, Registry, RuntimeId, Source, Unit};
use source_common::{Fixture, at, id, world};
use legal_fixture::Rig;
use sources::{Filing, Tariff};

const MAPPING: &[u8] = b"Synthetic PCT source-owner mapping: carrier C001060; same movement; explicit prior/proposed source tokens and USD/barrel interpretations; actual annual Page700 line9, years2024 and2025, for index year2026. Synthetic internal diagnostic only; no legal effectiveness or qualification claim.";
const OWNER_PRIOR: &[u8] = b"Synthetic owner witness: prior rate source is an independently ingested final tariff act; its status is a declared regression input, never inferred from the export's Suspended viewer label.";
const OWNER_PROPOSED: &[u8] = b"Synthetic owner witness: proposed rate source is an independently ingested filed tariff act; publication and availability are explicit regression declarations, not eTariff retrieval timestamps.";

fn sha(bytes: &[u8]) -> SourceSha256 { SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap() }
fn visible<T>(result: Projected<T>) -> T { match result { Projected::Visible(value) => value, _ => panic!("expected visible synthetic PCT sources") } }
fn span(start: i64, end: i64) -> TimeInterval { TimeInterval::new(at(start), at(end)).unwrap() }
fn evidence(seconds: i64) -> TimeEvidence { TimeEvidence::new(TimeSource::Ntp, at(seconds), Some(0)).unwrap() }
fn config() -> GovernorConfig { GovernorConfig::new(vec![HostConfig {
    host: "example.invalid".into(), class: HostClass::FederalBulk, initial_backoff_seconds: 2, maximum_backoff_seconds: 16,
}], hash(b"synthetic PCT source capture budget")).unwrap() }
fn barrel() -> BasisRow { BasisRow::new(BasisId::parse("BASE-PCT-BBL-GSV60").unwrap(), Unit::Barrel,
    BasisDefinition::Liquid(LiqBasis::Gsv60F), Source::new("fixture:pct-barrel", hash(b"fixture:pct-barrel")).unwrap()).unwrap() }
fn registry() -> Registry { Registry::new([barrel(), common::energy(1).basis_row().clone()], []).unwrap() }
fn price(cents: i128) -> Price { Price::new(Ccy::Usd, cents, 2,
    KindAndBasis { kind: "liq_volume", basis: barrel().id().clone() }).unwrap() }
fn year_span(year: i32) -> TimeInterval {
    let date = |year| Instant::from_utc(CivilDate::new(year, 7, 1).unwrap(), 0, 0, 0).unwrap();
    TimeInterval::new(date(year), date(year + 1)).unwrap()
}
fn movement(effective: TimeInterval) -> RateBasisMovement { RateBasisMovement {
    carrier: "C001060".into(), origin: "synthetic-origin".into(), destination: "synthetic-destination".into(),
    service_or_tariff_item: RateBasisService::TariffItem("Item 12".into()),
    customer_scope: RateBasisCustomerScope::AllCustomers("ordinary service".into()),
    effective: RateBasisInterval::new(effective.start().unix_seconds(), effective.end().unix_seconds()).unwrap(),
} }

struct Setup {
    rig: Rig,
    scope: FilingDecisionScope,
    input: PctInput,
    anchor: String,
    rates: Vec<LegalFactId>,
    source_roots: Vec<Digest>,
}
impl Setup {
    fn compute(&self, input: &PctInput, anchor: &str) -> Result<Projected<ResolvedPct>, PctInputError> {
        self.rig.node.resolve_pct_input(&self.rig.credential, 501, &self.scope, input, anchor,
            &registry(), &self.rig.fixture.context())
    }
    fn selected(&self) -> ResolvedPct { visible(self.compute(&self.input, &self.anchor).unwrap()) }
    fn reopen(self) -> Self { Self { rig: self.rig.reopen(), ..self } }
}
fn setup(prior: i128, proposed: i128, earlier: i128, later: i128, unit: EtariffRateUnit) -> Setup {
    setup_with_line(prior, proposed, earlier, later, unit, "9")
}
fn setup_with_line(prior: i128, proposed: i128, earlier: i128, later: i128, unit: EtariffRateUnit, line: &str) -> Setup {
    let filings = [Filing::new(2023, "90", line), Filing::new(2024, &earlier.to_string(), line), Filing::new(2025, &later.to_string(), line)];
    let tariffs = [Tariff::new(prior, unit), Tariff::new(proposed, unit)];
    let mut bytes = vec![MAPPING, tariffs[0].raw.as_bytes(), OWNER_PRIOR, tariffs[1].raw.as_bytes(), OWNER_PROPOSED];
    for filing in &filings { bytes.push(filing.raw.as_bytes()); bytes.push(filing.witness.as_bytes()); }
    let mut rig = Rig::new(&bytes);
    for grant in &mut rig.fixture.current_rights { grant.fields.insert(id(PCT_RATE_FIELD)); }
    for permission in &mut rig.fixture.spec.permissions { permission.rights.fields.insert(id(PCT_RATE_FIELD)); }
    for usage in rig.fixture.usage.sources.values_mut() { usage.fields.insert(id(PCT_RATE_FIELD)); }
    rig.fixture.spec.epoch += 1; rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    let inputs = rig.inputs(&bytes);
    let mut scope = rig.scope.clone(); scope.context = id("CELL-FIL");
    for (index, filing) in filings.iter().enumerate() {
        filing.admit(&mut rig, &scope, &inputs[5 + 2 * index], &inputs[6 + 2 * index], 120 + index as i64 * 20);
    }
    let prior_fact = tariffs[0].fact(&inputs[1], &inputs[2], false);
    let proposed_fact = tariffs[1].fact(&inputs[3], &inputs[4], true);
    rig.admit(&prior_fact, vec![&inputs[1]], &inputs[2], "pct-prior-rate", 180);
    let anchor = rig.admit(&proposed_fact, vec![&inputs[3]], &inputs[4], "pct-proposed-rate", 200).anchor;
    let cut = QueryCut::new(RuntimeId::parse(&anchor).unwrap(), rig.node.ledger().head(ContextId::CellFil).seq, at(200)).unwrap();
    let admission = FilingAdmission { sequence: cut.sequence(), ordinal: 0,
        available_to_decider: AvailabilityTime::at(at(200)), witness: hash(MAPPING), restrictions: SourceRestrictions {
            label: Label::public(), rights: RightsManifest::new(rig.fixture.current_rights.iter().map(|grant| grant.source)).unwrap(),
        } };
    let spec = PctSpec { id: id("synthetic-pct-movement"), scope: scope.clone(), cut,
        policy: FilingVintagePolicy::LatestAsKnownAt(at(200)), admission, index_year: 2026, reporting_utc_offset_seconds: 0,
        movement: movement(year_span(2026)), earlier_total: filings[1].slot(&rig, &scope, &anchor),
        later_total: filings[2].slot(&rig, &scope, &anchor),
        prior_rate: Some(tariffs[0].binding(&prior_fact, false)), proposed_rate: Some(tariffs[1].binding(&proposed_fact, true)),
    };
    let input = PctInput::from_captured(spec, Label::public(), &inputs[0]).unwrap();
    let source_roots = inputs.iter().map(|capture| capture.receipt().raw.as_ref().unwrap().cas_root).collect();
    rig.time(210);
    Setup { rig, scope, input, anchor, rates: vec![prior_fact.id(), proposed_fact.id()], source_roots }
}
