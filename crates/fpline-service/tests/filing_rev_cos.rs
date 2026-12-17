//! Source-backed revenue/COS through actual XBRL, eTariff and durable histories.
//! Every capture and owner interpretation here is synthetic regression evidence;
//! none qualifies an official filer, known-answer gate or production classifier.
#![cfg(feature = "m0")]

#[path = "filing_capture_plan/mod.rs"] mod filing_capture_plan;
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;
#[path = "legal_store/fixture.rs"] #[allow(dead_code)] mod legal_fixture;
#[path = "filing_rev_cos/filing.rs"] mod filing;
#[path = "filing_rev_cos/tariff.rs"] mod tariff;
#[path = "filing_rev_cos/resolve.rs"] mod resolve;
#[path = "filing_rev_cos/rpc.rs"] mod rpc;
#[path = "filing_rev_cos/packet.rs"] mod packet;
#[path = "filing_rev_cos/persistence.rs"] mod persistence;

use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicI64, AtomicU64, Ordering}}, time::{SystemTime, UNIX_EPOCH}};
use fpline_claim::*;
use fpline_claim::{filing_quarters::{FilingQuarterBinding, FilingQuarterSource}, rate_basis::*};
use fpline_core::{Digest, WorldId, hash::{hash, sha256_bytes}};
use fpline_filing::admission::*;
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlanSpec,
    SourceOperation, governor::{GovernorConfig, HostClass, HostConfig}, response::ReceivedResponse};
use fpline_ledger::{ContextId, ContextRef};
use fpline_money::{Ccy, Price};
use fpline_regscreen::rev_cos::*;
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential,
    clock::RecordClock, harvest_store::{CapturedBytes, CaptureReceipt, PrepareOutcome},
    filing_store::*, legal_store::*, rev_cos_inputs::*};
use fpline_time::{AvailabilityTime, CivilDate, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::{ClauseId, Rational, Registry, RuntimeId};
use source_common::{Fixture, at, id, world};
use legal_fixture::Rig;
use filing::{Filing, Variation};
use tariff::Tariff;

const MAPPING: &[u8] = b"Synthetic revenue/COS source-owner interpretation: C001060 annual Page700 line10 and line9; each movement revenue determinant is a separate USD filing cell at the same vintage and exact period; each basis classification cites an admitted eTariff clause. Internal draft diagnostic only; no index, rate-effectiveness or qualification finding.";

fn sha(bytes: &[u8]) -> SourceSha256 { SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap() }
fn visible<T>(value: Projected<T>) -> T { match value { Projected::Visible(value) => value, _ => panic!("expected visible synthetic revenue/COS sources") } }
fn span(start: i64, end: i64) -> TimeInterval { TimeInterval::new(at(start), at(end)).unwrap() }
fn evidence(seconds: i64) -> TimeEvidence { TimeEvidence::new(TimeSource::Ntp, at(seconds), Some(0)).unwrap() }
fn config() -> GovernorConfig { GovernorConfig::new(vec![HostConfig {
    host: "example.invalid".into(), class: HostClass::FederalBulk, initial_backoff_seconds: 2, maximum_backoff_seconds: 16,
}], hash(b"synthetic revenue/COS capture budget")).unwrap() }
fn registry() -> Registry { Registry::new([common::energy(1).basis_row().clone()], []).unwrap() }
fn date(year: i32, month: u8, day: u8) -> Instant { Instant::from_utc(CivilDate::new(year, month, day).unwrap(), 0, 0, 0).unwrap() }
fn annual(year: i32) -> TimeInterval { TimeInterval::new(date(year, 1, 1), date(year + 1, 1, 1)).unwrap() }

#[derive(Clone)]
struct Plan {
    name: &'static str,
    item: &'static str,
    period: TimeInterval,
    disposition: RateBasisDisposition,
    amount: Option<String>,
}
fn planned(name: &'static str, kind: RateBasisKind, amount: Option<&str>, year: i32) -> Plan {
    Plan { name, item: name, period: annual(year), disposition: RateBasisDisposition::Supported(kind),
        amount: amount.map(str::to_owned) }
}
fn negotiated(amount: &str, year: i32) -> Vec<Plan> { vec![planned("negotiated", RateBasisKind::Negotiated, Some(amount), year)] }
fn movement(plan: &Plan) -> RateBasisMovement { RateBasisMovement {
    carrier: "C001060".into(), origin: "synthetic-origin".into(), destination: "synthetic-destination".into(),
    service_or_tariff_item: RateBasisService::TariffItem(plan.item.into()),
    customer_scope: RateBasisCustomerScope::AllCustomers("declared customers".into()),
    effective: RateBasisInterval::new(plan.period.start().unix_seconds(), plan.period.end().unix_seconds()).unwrap(),
} }

struct Setup {
    rig: Rig,
    scope: FilingDecisionScope,
    input: RevCosInput,
    anchor: String,
    facts: Vec<LegalFactId>,
    source_roots: Vec<Digest>,
    clause_text: Vec<String>,
}
impl Setup {
    fn compute(&self, input: &RevCosInput, anchor: &str) -> Result<Projected<ResolvedRevCos>, RevCosInputError> {
        self.rig.node.resolve_rev_cos_input(&self.rig.credential, 501, &self.scope, input, anchor,
            &registry(), &self.rig.fixture.context())
    }
    fn selected(&self) -> ResolvedRevCos { visible(self.compute(&self.input, &self.anchor).unwrap()) }
    fn reopen(self) -> Self { Self { rig: self.rig.reopen(), ..self } }
}
fn setup(year: i32, revenue: &str, cos: Option<&str>, plans: Vec<Plan>) -> Setup {
    setup_with_variant(year, revenue, cos, plans, Variation::Matched)
}
fn setup_with_variant(year: i32, revenue: &str, cos: Option<&str>, plans: Vec<Plan>, variant: Variation) -> Setup {
    let filing = Filing::new(year, revenue, cos, &plans, variant);
    setup_filing(year, plans, filing)
}
fn setup_filing(year: i32, plans: Vec<Plan>, filing: Filing) -> Setup {
    let tariffs: Vec<_> = plans.iter().map(Tariff::new).collect();
    let mut bytes = vec![MAPPING, filing.raw.as_slice(), filing.witness.as_bytes()];
    for tariff in &tariffs { bytes.push(tariff.raw.as_bytes()); bytes.push(tariff.witness.as_bytes()); }
    let (rig, inputs) = capture_all(&bytes);
    admit_year(rig, year, &filing, &plans, &tariffs, &inputs[0], &inputs[1..])
}
fn capture_all(bytes: &[&[u8]]) -> (Rig, Vec<CapturedBytes>) {
    let mut rig = Rig::new(bytes);
    for grant in &mut rig.fixture.current_rights { grant.fields.insert(id(REV_COS_CLAUSE_FIELD)); }
    for permission in &mut rig.fixture.spec.permissions { permission.rights.fields.insert(id(REV_COS_CLAUSE_FIELD)); }
    for usage in rig.fixture.usage.sources.values_mut() { usage.fields.insert(id(REV_COS_CLAUSE_FIELD)); }
    rig.fixture.spec.epoch += 1; rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    let inputs = rig.inputs(bytes);
    (rig, inputs)
}
fn admit_year(mut rig: Rig, year: i32, filing: &Filing, plans: &[Plan], tariffs: &[Tariff],
    mapping: &CapturedBytes, inputs: &[CapturedBytes]) -> Setup {
    let mut scope = rig.scope.clone(); scope.context = id("CELL-FIL");
    let first = rig.clock.observe().unwrap().observed_at().unix_seconds() - at(0).unix_seconds() + 20;
    let (mut anchor, mut last) = filing.admit(&mut rig, &scope, &inputs[0], &inputs[1], first);
    let mut facts = Vec::new();
    for (index, tariff) in tariffs.iter().enumerate() {
        let fact = tariff.fact(&inputs[2 + index * 2], &inputs[3 + index * 2], index as u64 + 1);
        last += 10;
        anchor = rig.admit(&fact, vec![&inputs[2 + index * 2]], &inputs[3 + index * 2],
            &format!("rev-cos-clause-{}", plans[index].name), last).anchor;
        facts.push(fact);
    }
    let cut = QueryCut::new(RuntimeId::parse(&anchor).unwrap(), rig.node.ledger().head(ContextId::CellFil).seq, at(last)).unwrap();
    let admission = FilingAdmission { sequence: cut.sequence(), ordinal: 0,
        available_to_decider: AvailabilityTime::at(at(last)), witness: hash(MAPPING), restrictions: SourceRestrictions {
            label: Label::public(), rights: RightsManifest::new(rig.fixture.current_rights.iter().map(|grant| grant.source)).unwrap(),
        } };
    let basis = plans.iter().zip(tariffs).zip(&facts).map(|((plan, tariff), fact)| RevCosBasisSpec {
        id: id(plan.name), movement: movement(plan), disposition: plan.disposition.clone(),
        instruments: BTreeMap::from([(tariff.instrument(), BTreeMap::from([(fact.id(), tariff.selector())]))]),
        revenue: plan.amount.as_ref().map(|_| filing.slot(plan.name, &rig, &scope, &anchor, last)),
    }).collect();
    let spec = RevCosSpec { id: id("synthetic-rev-cos"), scope: scope.clone(), cut,
        policy: FilingVintagePolicy::LatestAsKnownAt(at(last)), admission,
        respondent: FilingRespondent::Cid(id("C001060")), calendar_year: year, reporting_utc_offset_seconds: 0,
        revenue: filing.slot("revenue", &rig, &scope, &anchor, last),
        filed_cos: filing.slot("cos", &rig, &scope, &anchor, last), basis,
    };
    let input = RevCosInput::from_captured(spec, Label::public(), mapping).unwrap();
    let source_roots = std::iter::once(mapping).chain(inputs).map(|capture| capture.receipt().raw.as_ref().unwrap().cas_root).collect();
    rig.time(last + 10);
    Setup { rig, scope, input, anchor, facts: facts.iter().map(LegalFact::id).collect(), source_roots,
        clause_text: tariffs.iter().map(|tariff| tariff.text.clone()).collect() }
}
