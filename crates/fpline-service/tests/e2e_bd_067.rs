//! Controlled OPEN-010 evidence. Only the two local binaries share a socket.
//! The policy fixtures use example.invalid and have no network transport.
#![cfg(all(unix, feature = "m0"))]
#[path = "../../fpline-harvest/tests/source_common/mod.rs"]
mod source_common;

use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
use fpline_envelope::{JsonValue as J, json};
use fpline_harvest::{
    AccessBarrier, AcquisitionAction as Action, ConditionalGet, EndpointTarget, HarvestCadence,
    HarvestPlan, HarvestPlanSpec, OwnerDecisionScope, SourceOperation, SourceRoute,
    governor::{Governor, GovernorConfig, HostClass, HostConfig, PipelineDay},
};
use fpline_registry::open_queue::{OpenRegistry, OwnerDecisionInput, OwnerDecisionRecord};
use fpline_time::TimeInterval;
use source_common::{Fixture, ROBOTS, at, digest, id, refusal, registry};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const ACTIONS: [(&str, Action); 7] = [
    ("queued_fetch", Action::Fetch),
    ("retry", Action::Retry),
    ("redirect", Action::Redirect),
    ("retention_probe", Action::Probe),
    ("bootstrap", Action::Bootstrap),
    ("link_check", Action::LinkCheck),
    ("manual_register", Action::ManualRegister),
];

fn archive(source: &str, operator: &str, reference: &str) -> Fixture {
    let text = registry(&[source], ROBOTS).replace("OWNER-ARCHIVE", reference);
    let mut fixture = Fixture::from_text(text, ROBOTS);
    fixture.spec.states[0].route = SourceRoute::EbbArchive {
        operator: id(operator),
        dataset: id("oac"),
    };
    fixture
}

fn retry_fixture() -> Fixture {
    let mut f = archive("ebb.gtn", "gtn", "OWNER-ARCHIVE");
    f.request_spec.action = Some(Action::Retry);
    let scope = OwnerDecisionScope::Archive {
        source_key: "ebb.gtn".into(),
        operator: id("gtn"),
        dataset: id("oac"),
        endpoint: f.endpoint(),
        actions: BTreeSet::from([Action::Retry]),
    };
    let mut grant = f.decision("OWNER-ARCHIVE", scope);
    grant.validity = TimeInterval::new(at(0), at(60)).unwrap();
    f.spec.owner_decisions.push(grant);
    f
}

#[test]
fn grant_scope_check() {
    let mut f = retry_fixture();
    assert_eq!(f.view().data.owner_decisions, [id("OWNER-ARCHIVE")]);
    for target in [EndpointTarget::Terms, EndpointTarget::Robots] {
        f.request_spec.target = target;
        assert_eq!(f.refusal(), 340);
    }
    f.request_spec.target = EndpointTarget::Data;
    f.request_spec
        .parameters
        .insert("year".into(), "2025".into());
    assert_eq!(f.refusal(), 340);
    f.request_spec
        .parameters
        .insert("year".into(), "2026".into());
    f.set_time(59);
    assert_eq!(f.view().data.owner_decisions, [id("OWNER-ARCHIVE")]);
    f.set_time(60);
    assert_eq!(f.refusal(), 340);
}

#[test]
fn revoked_request() {
    let mut f = retry_fixture();
    let authorized = f.admission();
    let before = f.view();
    assert_eq!(
        before.data,
        source_common::visible(authorized.project(&f.catalog, &f.policy(), &f.context())).data
    );
    f.spec.owner_decisions.clear();
    f.spec.epoch += 1;
    assert_eq!(f.refusal(), 340);
    assert_eq!(
        refusal(authorized.project(&f.catalog, &f.policy(), &f.context())),
        340
    );
}

fn no_dispatch(fixture: &Fixture, governor: &mut Governor, day: &PipelineDay) -> u16 {
    let before = governor.clone();
    let request = fixture.request();
    let code = refusal(governor.dispatch(
        &fixture.catalog,
        &fixture.policy(),
        &request,
        request.fingerprint(),
        Some(day.clone()),
        &fixture.context(),
    ));
    assert_eq!(code, fixture.refusal());
    assert_eq!(
        &before, governor,
        "a refused operation spent governor budget"
    );
    code
}

fn denied_routes(fixture: &mut Fixture, governor: &mut Governor, day: &PipelineDay) -> J {
    let mut observed = BTreeMap::new();
    for (name, action) in ACTIONS {
        fixture.request_spec.action = Some(action);
        let code = no_dispatch(fixture, governor, day);
        observed.insert(name.to_owned(), J::unsigned(code.into()));
    }
    // A terms or robots check is itself a request, even without a data fetch.
    fixture.request_spec.action = Some(Action::LinkCheck);
    for target in [EndpointTarget::Terms, EndpointTarget::Robots] {
        fixture.request_spec.target = target;
        assert_eq!(no_dispatch(fixture, governor, day), 340);
    }
    fixture.request_spec.target = EndpointTarget::Data;
    fixture.request_spec.action = Some(Action::Fetch);
    J::Object(observed)
}

fn plan(fixture: &Fixture, governor: &Governor, dataset: &str) -> HarvestPlanSpec {
    HarvestPlanSpec {
        dataset: id(dataset),
        action: Action::Fetch,
        window: TimeInterval::new(at(0), at(100)).unwrap(),
        cadence: HarvestCadence::Once,
        coordinate: "2026-11-30".into(),
        generation: 1,
        client: "fpline-source".into(),
        governor_config: governor.config().fingerprint(),
        conditional_get: ConditionalGet::IfAvailable,
        requests: vec![fixture.request()],
    }
}

fn offline_cases() -> J {
    let queue = OpenRegistry::load(include_str!("../../../registries/open.toml")).unwrap();
    let row = queue.resolve_id("OPEN-EBB-HARVEST").unwrap();
    let decision = "Allow one synthetic GTN OAC fetch in shp.fixture only";
    let scope = "gtn.oac.fetch";
    let evidence = digest("BD-067 synthetic example.invalid GTN OAC fixture");
    let record = OwnerDecisionRecord::build(OwnerDecisionInput {
        open_id: row.id.clone(),
        question_digest: row.question_digest,
        decision: decision.into(),
        decider_role: "owner".into(),
        decided_at: "2026-11-29".into(),
        evidence: vec![evidence],
        supersedes: None,
        affected_sections: vec![],
        gates_rerun: vec![],
        adr: None,
        scope: Some(scope.into()),
        expires_at: Some("2026-12-01".into()),
    })
    .unwrap();
    let reference = &record.odr_id;
    let mut gtn = archive("ebb.gtn", "gtn", reference);
    let config = GovernorConfig::new(
        vec![HostConfig {
            host: "example.invalid".into(),
            class: HostClass::Ebb,
            initial_backoff_seconds: 2,
            maximum_backoff_seconds: 16,
        }],
        digest("BD-067 offline governor"),
    )
    .unwrap();
    let mut governor = Governor::new(config, at(0));
    let day = PipelineDay {
        pipeline: "gtn".into(),
        calendar: digest("fixture gas day"),
        interval: TimeInterval::new(at(0), at(86400)).unwrap(),
    };
    let pending = denied_routes(&mut gtn, &mut governor, &day);
    let no_plan = refusal(HarvestPlan::prepare(
        plan(&gtn, &governor, "oac"),
        &gtn.catalog,
        &gtn.policy(),
        &gtn.context(),
    ));
    let exact = OwnerDecisionScope::Archive {
        source_key: "ebb.gtn".into(),
        operator: id("gtn"),
        dataset: id("oac"),
        endpoint: gtn.endpoint(),
        actions: BTreeSet::from([Action::Fetch]),
    };
    let mut admitted = gtn.decision(reference, exact);
    admitted.validity = TimeInterval::new(at(-86400), at(86400)).unwrap();
    gtn.spec.owner_decisions.push(admitted.clone());
    gtn.spec.epoch += 1;
    let proof = gtn.admission();
    let view = gtn.view();
    assert_eq!(view.data.owner_decisions, [id(reference)]);
    // Reconstruct the policy from the same admitted rows as a fresh worker.
    let rebuilt = gtn.policy();
    let replay = source_common::visible(proof.project(&gtn.catalog, &rebuilt, &gtn.context()));
    assert_eq!(replay.data, view.data);
    let wrong_plan = refusal(HarvestPlan::prepare(
        plan(&gtn, &governor, "nonotice"),
        &gtn.catalog,
        &rebuilt,
        &gtn.context(),
    ));
    let queued = source_common::visible(HarvestPlan::prepare(
        plan(&gtn, &governor, "oac"),
        &gtn.catalog,
        &rebuilt,
        &gtn.context(),
    ));
    // Issue a typed dispatch to the in-memory governor only. No HTTP client.
    let mut approved_budget = Governor::new(governor.config().clone(), at(0));
    let allowed = source_common::visible(queued.dispatch(
        &gtn.request(),
        0,
        0,
        Some(day.clone()),
        &mut approved_budget,
        &gtn.catalog,
        &rebuilt,
        &gtn.context(),
    ));
    assert_eq!(allowed.dataset(), &id("oac"));
    assert_eq!(allowed.source_key(), "ebb.gtn");
    assert_eq!(allowed.plan_fingerprint(), queued.fingerprint());
    // Keep the same GTN identity, reviewed terms, rights and owner row but
    // change the actual request endpoint. A manual import or redirect via a
    // mirror must fail even when that host has a current robots reading.
    let mirror_registry = registry(&["ebb.gtn"], ROBOTS)
        .replace("OWNER-ARCHIVE", reference)
        .replace("/ebb.gtn/data/", "/ebb.gtn/mirror/");
    let mut mirror = Fixture::from_text(mirror_registry, ROBOTS);
    assert_ne!(mirror.endpoint(), gtn.endpoint());
    mirror.spec.states[0].route = gtn.spec.states[0].route.clone();
    mirror.spec.owner_decisions.push(admitted.clone());
    for action in [Action::Fetch, Action::Redirect, Action::ManualRegister] {
        mirror.request_spec.action = Some(action);
        assert_eq!(no_dispatch(&mirror, &mut governor, &day), 340);
    }
    let mut nbpl = archive("ebb.nbpl", "nbpl", reference);
    let nbpl_day = PipelineDay {
        pipeline: "nbpl".into(),
        ..day.clone()
    };
    nbpl.request_spec.action = Some(Action::Probe);
    assert_eq!(no_dispatch(&nbpl, &mut governor, &nbpl_day), 340);
    nbpl.spec.states[0].access.state = AccessBarrier::Login;
    assert_eq!(no_dispatch(&nbpl, &mut governor, &nbpl_day), 342);
    let mut partial = BTreeMap::new();
    for (key, action) in ACTIONS.into_iter().skip(1) {
        gtn.request_spec.action = Some(action);
        partial.insert(
            key.into(),
            J::unsigned(no_dispatch(&gtn, &mut governor, &day).into()),
        );
    }
    gtn.request_spec.action = Some(Action::Fetch);
    for field in ["operator", "dataset", "endpoint", "action"] {
        let mut changed = admitted.clone();
        if let OwnerDecisionScope::Archive {
            operator,
            dataset,
            endpoint,
            actions,
            ..
        } = &mut changed.scope
        {
            match field {
                "operator" => *operator = id("viking"),
                "dataset" => *dataset = id("nonotice"),
                "endpoint" => *endpoint = "https://example.invalid/mirror/2026.csv".into(),
                _ => *actions = BTreeSet::from([Action::ManualRegister]),
            }
        }
        gtn.spec.owner_decisions = vec![changed];
        partial.insert(
            format!("wrong_{field}"),
            J::unsigned(no_dispatch(&gtn, &mut governor, &day).into()),
        );
    }
    let mut viking = Fixture::from_text(
        registry(&["ebb.gtn", "ebb.viking"], ROBOTS).replace("OWNER-ARCHIVE", reference),
        ROBOTS,
    );
    viking.spec.owner_decisions.push(admitted.clone());
    let other = viking
        .sources
        .iter()
        .find(|v| v.source_key() == "ebb.viking")
        .unwrap()
        .clone();
    viking.request_spec.inputs = vec![
        viking
            .sources
            .iter()
            .find(|v| v.source_key() == "ebb.gtn")
            .unwrap()
            .clone(),
    ];
    viking.request_spec.primary = other;
    partial.insert(
        "other_pipeline".into(),
        J::unsigned(viking.refusal().into()),
    );
    let mut expired = admitted.clone();
    expired.validity = TimeInterval::new(at(-86400), at(0)).unwrap();
    gtn.spec.owner_decisions = vec![expired];
    let expired = denied_routes(&mut gtn, &mut governor, &day);
    gtn.spec.owner_decisions = vec![admitted];
    gtn.request_spec.action = Some(Action::Fetch);
    gtn.spec.states[0].access.state = AccessBarrier::Captcha;
    let captcha = no_dispatch(&gtn, &mut governor, &day);
    gtn.spec.states[0].access.state = AccessBarrier::Blocked;
    let blocked = no_dispatch(&gtn, &mut governor, &day);
    gtn.spec.states[0].access.state = AccessBarrier::NoneObserved;
    gtn.spec.owner_decisions.clear();
    gtn.spec.epoch += 1;
    let stale = refusal(proof.project(&gtn.catalog, &gtn.policy(), &gtn.context()));
    assert_eq!(
        refusal(
            allowed
                .governed()
                .revalidate(&gtn.catalog, &gtn.policy(), &gtn.context())
        ),
        340,
        "revocation must prevent admitting even an already dispatched body"
    );
    let late_dispatch = refusal(queued.dispatch(
        &gtn.request(),
        0,
        0,
        Some(day.clone()),
        &mut governor,
        &gtn.catalog,
        &gtn.policy(),
        &gtn.context(),
    ));
    assert!(governor.pending(queued.request_id(0, 0).unwrap()).is_none());
    let revoked = denied_routes(&mut gtn, &mut governor, &day);

    let mut ioc = Fixture::many(&["ebb.ioc"]);
    ioc.spec.states[0].route = SourceRoute::CustomerIndex {
        operator: id("gtn"),
        dataset: id("ioc"),
    };
    let acquired = ioc.view();
    ioc.set_operation(SourceOperation::ReplayOpen);
    let reopened = ioc.view();
    J::Object(BTreeMap::from([
        ("odr_id".into(), J::string(reference)),
        ("scope".into(), J::string(scope)),
        ("decision".into(), J::string(decision)),
        ("evidence".into(), J::string(evidence.to_hex())),
        ("pending".into(), pending),
        ("partial".into(), J::Object(partial)),
        ("expired".into(), expired),
        ("revoked".into(), revoked),
        ("captcha".into(), J::unsigned(captcha.into())),
        ("blocked".into(), J::unsigned(blocked.into())),
        ("stale".into(), J::unsigned(stale.into())),
        ("no_plan".into(), J::unsigned(no_plan.into())),
        ("wrong_plan".into(), J::unsigned(wrong_plan.into())),
        ("late_dispatch".into(), J::unsigned(late_dispatch.into())),
        (
            "approved_dataset".into(),
            J::string(allowed.dataset().as_str()),
        ),
        (
            "admitted_by".into(),
            J::string(view.data.owner_decisions[0].as_str()),
        ),
        (
            "independent_ioc".into(),
            J::Bool(
                acquired.data.owner_decisions.is_empty()
                    && reopened.data.owner_decisions.is_empty(),
            ),
        ),
    ]))
}

#[test]
fn default_no_admission_routes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let cli = std::env::var_os("FPLINE_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| daemon.with_file_name("fpline"));
    assert!(cli.is_file(), "supply same-candidate FPLINE_BIN");
    let dir = std::env::temp_dir().join(format!(
        "fpl067-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let input = dir.join("scopes.json");
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&input)
        .unwrap()
        .write_all(&json::encode(&offline_cases()).unwrap())
        .unwrap();
    let log = dir.join("posture.ndjson");
    let result = Command::new("bash")
        .arg(root.join("tests/e2e/bd067_ebb_posture.sh"))
        .env("FPLINE_BIN", &cli)
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_TESTLOG_OUT", &log)
        .env("FPLINE_TEST_INVENTORY", &input)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{log:?} {:?} {} {}",
        result.status.code(),
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    let mut ctx = ValidationContext::default();
    for (key, path) in [("fpline", cli.as_path()), ("fplined", daemon)] {
        ctx.expected_bin_digests
            .insert(key.into(), hash_binary_file(path).unwrap());
    }
    for (key, path) in [
        ("fixtures", input),
        ("sources", root.join("registries/sources.toml")),
        ("open_registry", root.join("registries/open.toml")),
    ] {
        ctx.expected_inputs
            .insert(key.into(), hash_binary_file(&path).unwrap());
    }
    let raw = fs::read(&log).unwrap();
    let report = validate_log_bytes(&raw, &mut ctx);
    assert!(report.valid, "{:?}", report.failures);
    let mut cas = fpline_object::CasStore::open(dir.join("evidence")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    assert_eq!(cas.get_verified(manifest.root).unwrap().1, raw);
    let rows = fpline_formats::testlog::decode(&raw).unwrap();
    let passed: Vec<_> = rows
        .iter()
        .filter(|row| row.get("verdict").and_then(|v| v.as_str()) == Some("PASS"))
        .filter_map(|row| row.get("step").and_then(|v| v.as_str()))
        .collect();
    let mut steps = passed.iter();
    for required in [
        "sourcecards_load",
        "packet_render",
        "open_show",
        "attempt_routes_default",
        "owner_resolve_fixture",
        "scoped_admit",
        "revoke",
        "attempt_after_revoke",
    ] {
        assert!(
            steps.any(|step| *step == required),
            "missing or out of order {required}"
        );
    }
}
