//! BD-056 end-to-end daemon tests for `survey.source.check ferc.data_api.<id>` under OPEN-DATA-KEY default.
#![cfg(feature = "m0")]

use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::{DeploymentId, Opid, WorldId};
use fpline_envelope::{ExitCode, JsonValue};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceReply, ServiceRequest, ServiceRoleCap,
    SessionCredential,
};

fn setup() -> (ServiceNode, SessionCredential) {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("fpline-dapi-default-{}-{nanos}", std::process::id()));
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("dapi").unwrap(),
        opid: Opid::new(1).unwrap(),
    };
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, world, [57; 32], None).unwrap();
    let cred = node.sessions_mut().issue(
        "reader",
        BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    (node, cred)
}

fn check(node: &mut ServiceNode, cred: &SessionCredential, key: &str) -> ServiceReply {
    node.dispatch(ServiceRequest {
        credential: cred.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "survey.source.check".into(),
        args: BTreeMap::from([("source_key".into(), JsonValue::string(key))]),
        idempotency_key: None,
    })
}

#[test]
fn data_api_default_check_returns_342_with_ranked_keyless_repairs_and_rejects_form1_aliases() {
    let (mut node, cred) = setup();

    // Dataset 34 (Form 549B) -> 342 AccessControlPresent (exit 7) with repair `ebb.ioc`.
    let r34 = check(&mut node, &cred, "ferc.data_api.34");
    assert_eq!(r34.exit, ExitCode::Authorization);
    let ref34 = r34.envelope.refusal().expect("refusal");
    assert_eq!(ref34.code(), 342);
    assert_eq!(ref34.title(), "AccessControlPresent");
    let ev34 = String::from_utf8(r34.envelope.encode_line().unwrap()).unwrap();
    assert!(ev34.contains("OPEN-008"), "ev={ev34}");
    assert!(ev34.contains("ebb.ioc"), "ev={ev34}");

    // Dataset 26 (CIDs) -> 342 with ranked repairs ferc.ecollection then ferc.pudl.
    let r26 = check(&mut node, &cred, "ferc.data_api.26");
    assert_eq!(r26.exit, ExitCode::Authorization);
    let ev26 = String::from_utf8(r26.envelope.encode_line().unwrap()).unwrap();
    assert!(ev26.contains("repair.1: ferc.ecollection"), "ev={ev26}");
    assert!(ev26.contains("repair.2: ferc.pudl"), "ev={ev26}");

    // Dataset 45 (Form 6 Page 700) -> 342 with KA-RB-05/official repair.
    let r45 = check(&mut node, &cred, "ferc.data_api.45");
    assert_eq!(r45.exit, ExitCode::Authorization);
    let ev45 = String::from_utf8(r45.envelope.encode_line().unwrap()).unwrap();
    assert!(ev45.contains("KA-RB-05/official"), "ev={ev45}");

    // Form 552 datasets 0 and 1 default off -> 342.
    for id in ["ferc.data_api.0", "ferc.data_api.1"] {
        let r = check(&mut node, &cred, id);
        assert_eq!(r.exit, ExitCode::Authorization);
        assert_eq!(r.envelope.refusal().unwrap().code(), 342);
    }

    // Catalogue-only Form 1 datasets 42–44, 46 -> 240 NoSourceCard (never alias to 45).
    for id in ["ferc.data_api.42", "ferc.data_api.43", "ferc.data_api.44", "ferc.data_api.46"] {
        let r = check(&mut node, &cred, id);
        assert_eq!(r.exit, ExitCode::DomainLaw);
        assert_eq!(r.envelope.refusal().unwrap().code(), 240);
    }
}
