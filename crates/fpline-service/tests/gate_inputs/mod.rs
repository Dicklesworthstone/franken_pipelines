//! Controlled Ratebase operands. Commit a real governed capture to the same
//! deployment the test will reopen. This exercises provenance, not an official
//! workpaper or a live acquisition.
#[path = "../../../fpline-harvest/tests/source_common/mod.rs"]
mod source;

use std::{collections::BTreeSet, path::Path};
use fpline_claim::{EntitlementAccess, EntitlementGrant, Label, Projected, Restriction, ViewerContext};
use fpline_core::{WorldId, hash::hash};
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlan, HarvestPlanSpec,
    governor::{GovernorConfig, HostClass, HostConfig}, response::ReceivedResponse};
use fpline_service::{ProcessRole, ServiceNode, clock::RecordClock, harvest_store::{CaptureError, PrepareOutcome, RawHandle}};
use fpline_time::{TimeEvidence, TimeInterval, TimeSource};
use source::{at, id};

struct CaptureClock;
impl RecordClock for CaptureClock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        TimeEvidence::new(TimeSource::Ntp, at(0), Some(0)).map_err(|e| e.to_string())
    }
}

pub fn seed(dir: &Path) -> RawHandle {
    let bytes = b"synthetic Ratebase operands\nprior=13906\nppi=1019790\ncomparison_ppi=1018790\nscale=1000000\n";
    let world = WorldId::parse("sho.deplocal.1").unwrap();
    let registry = source::registry(&["fixture.ratebase"], source::ROBOTS)
        .replace("format = \"csv\"", "format = \"txt\"");
    let mut fixture = source::Fixture::from_text(registry, source::ROBOTS);
    fixture.request_spec.world = world.clone();
    fixture.viewer = ViewerContext::from_resolved(world.clone(), fixture.viewer.recipient().clone(),
        fixture.viewer.purpose().clone(), at(0));
    for grant in fixture.current_rights.iter_mut().chain(fixture.spec.permissions.iter_mut().map(|p| &mut p.rights)) {
        grant.world = world.clone();
        grant.byte_objects.insert(hash(bytes));
    }
    fixture.entitlements.push(EntitlementGrant {
        id: id("ratebase-internal"), principal: id("reader"), world: world.clone(),
        compartments: Label::new([Restriction::Internal]).unwrap(),
        purposes: BTreeSet::from([id("analysis")]), access: EntitlementAccess::Content,
        validity: source::validity(),
    });
    fixture.refresh_disclosure(1);
    let governor = GovernorConfig::new(vec![HostConfig {
        host: "example.invalid".into(), class: HostClass::FederalBulk,
        initial_backoff_seconds: 2, maximum_backoff_seconds: 16,
    }], hash(b"synthetic Ratebase harvest budget")).unwrap();
    let spec = HarvestPlanSpec {
        dataset: id("ratebase-operands"), action: AcquisitionAction::Fetch,
        window: TimeInterval::new(at(0), at(3600)).unwrap(),
        cadence: HarvestCadence::EverySeconds(10), coordinate: "2026-11-30".into(),
        generation: 1, client: "fpline-source".into(), governor_config: governor.fingerprint(),
        conditional_get: ConditionalGet::IfAvailable, requests: vec![fixture.request()],
    };
    let (catalog, policy, context) = (&fixture.catalog, fixture.policy(), fixture.context());
    let plan = source::visible(HarvestPlan::prepare(spec, catalog, &policy, &context));
    let mut owner = ServiceNode::open_with_clock(ProcessRole::Harvester, dir, world, [68; 32], None,
        Box::new(CaptureClock)).unwrap();
    let time = CaptureClock.observe().unwrap();
    let raw = owner.with_governed_capture(id("reader"), governor, at(0), |store| {
        let prepared = store.prepare(&plan, &fixture.request(), 0, 0, None, catalog, &policy, &context, time)?;
        let Projected::Visible(PrepareOutcome::Dispatch(request)) = prepared else {
            return Err(CaptureError::Invalid("expected a fresh Ratebase dispatch"));
        };
        let Projected::Visible(receipt) = store.finish_response(&request, ReceivedResponse {
            endpoint: &fixture.endpoint(), status: 200, body: bytes,
            headers: &[("Content-Type", "text/plain"), ("Content-Length", &bytes.len().to_string())],
            transfer_complete: true, retrieved_at: at(0),
        }, catalog, &policy, &context, time)? else {
            return Err(CaptureError::Invalid("capture not visible to source owner"));
        };
        receipt.raw.ok_or(CaptureError::Invalid("missing governed Ratebase input"))
    }).expect("commit the controlled Ratebase capture");
    assert_eq!(raw.content_digest, hash(bytes));
    assert_eq!(owner.cas().get_verified(raw.cas_root).unwrap().1, bytes);
    raw
}
