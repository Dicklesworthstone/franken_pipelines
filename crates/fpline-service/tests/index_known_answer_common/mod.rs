//! Capture the independent annual comparator after its component declarations.
//! Its numeric expectations are authored by each fixture, never copied from a run.
use super::*;
use fpline_envelope::{ExitCode, JsonValue};
use fpline_harvest::HarvestPlan;
use fpline_service::{ServiceReply, ServiceRequest};

pub(super) fn capture(rig: &mut Rig, bytes: &[u8], seconds: i64) -> CapturedBytes {
    let digest = hash(bytes);
    for grant in &mut rig.fixture.current_rights { grant.byte_objects.insert(digest); }
    for permission in &mut rig.fixture.spec.permissions { permission.rights.byte_objects.insert(digest); }
    rig.fixture.spec.epoch += 1;
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    rig.time(seconds - 1);
    rig.fixture.usage.form = DisclosureForm::Artifact;
    let fixture = &rig.fixture;
    rig.node.with_governed_capture(id("reader"), config(), at(0), |store|
        store.record_policy_fence(&fixture.catalog, &fixture.policy(), &fixture.context(), evidence(seconds - 1)))
        .unwrap();

    rig.time(seconds);
    let fixture = &rig.fixture;
    let request = fixture.request();
    let mut usage = fixture.usage.clone();
    usage.sources.retain(|source, _| request.manifest().sources().contains(source));
    let context = ViewContext { usage: &usage, ..fixture.context() };
    let mut spec = rig.plan.clone();
    spec.dataset = id("synthetic-index-known-answer-oracle");
    spec.generation = u64::try_from(seconds).unwrap() + 1;
    spec.window = span(seconds, seconds + 60);
    spec.cadence = HarvestCadence::Once;
    let plan = visible(HarvestPlan::prepare(spec, &fixture.catalog, &fixture.policy(), &context).unwrap()).unwrap();
    let receipt = rig.node.with_governed_capture(id("reader"), config(), at(0), |store| {
        let prepared = visible(store.prepare(&plan, &request, 0, 0, None,
            &fixture.catalog, &fixture.policy(), &context, evidence(seconds))?);
        let PrepareOutcome::Dispatch(request) = prepared else { panic!("new independent oracle capture required") };
        let length = bytes.len().to_string();
        let headers = [("Content-Type", "text/plain"), ("Content-Length", length.as_str())];
        Ok(visible(store.finish_response(&request, ReceivedResponse {
            endpoint: &fixture.endpoint(), status: 200, headers: &headers, body: bytes,
            transfer_complete: true, retrieved_at: at(seconds),
        }, &fixture.catalog, &fixture.policy(), &context, evidence(seconds))?))
    }).unwrap();
    // This material read is checked one second after its policy fence. The
    // caller reopens its real node before selecting the new serving anchor.
    rig.material(&[&receipt], seconds + 10).pop().unwrap()
}

pub(super) fn request(year: i32, anchor: &str) -> BTreeMap<String, JsonValue> {
    BTreeMap::from([
        ("ka_id".into(), JsonValue::string("KA-RB-02")),
        ("stage".into(), JsonValue::string("movements")),
        ("index_year".into(), JsonValue::Number(year.to_string())),
        ("as_of".into(), JsonValue::string(anchor)), ("allow_older_cut".into(), JsonValue::Bool(true)),
    ])
}

pub(super) fn call(rig: &mut Rig, verb: &str, args: BTreeMap<String, JsonValue>) -> ServiceReply {
    rig.node.dispatch(ServiceRequest { credential: rig.credential.clone(), peer_uid: 501,
        audience: "fplined".into(), verb: verb.into(), args, idempotency_key: None })
}

pub(super) fn anchor(rig: &mut Rig) -> String {
    let reply = call(rig, "anchor.show", BTreeMap::new());
    ok(&reply);
    reply.envelope.anchor().unwrap().to_owned()
}

pub(super) fn ok(reply: &ServiceReply) {
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert!(reply.envelope.refusal().is_none());
}

pub(super) fn refused(reply: &ServiceReply, code: u16, hidden: bool) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.refusal().unwrap().code(), code, "{}", reply.human);
    if hidden {
        for name in ["conforms", "oracle_sha256", "ceiling_comparisons", "pct_comparisons",
            "expected_ceiling_count", "expected_pct_count", "resolved_ceiling_count", "resolved_pct_count"] {
            assert!(!reply.envelope.data().contains_key(name), "hidden annual cohort disclosed {name}");
        }
    }
}

pub(super) fn array(value: &JsonValue) -> &[JsonValue] {
    let JsonValue::Array(rows) = value else { panic!("expected comparison rows") }; rows
}
