//! Real dispatch, authority logs, durable cuts and authenticated continuations.
//! The deterministic clock is test input, not production time evidence.

use super::*;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use fpline_core::{DeploymentId, Opid, WorldId};
use fpline_ledger::{DeltaRecord, F2Disposition, publish_anchor};
use fpline_runtime::storage::DurabilityClass;
use fpline_time::{Instant, TimeEvidence, TimeSource};
use crate::clock::RecordClock;
use crate::daemon::{ProcessRole, ServiceRequest, StoredAnchor};
use crate::session::SessionCredential;

struct FixedClock;
impl RecordClock for FixedClock {
    fn observe(&self) -> Result<TimeEvidence, String> { Ok(time()) }
}
fn time() -> TimeEvidence {
    TimeEvidence::new(TimeSource::DeviceRtc, Instant::from_unix_seconds(1_796_600_123), Some(17)).unwrap()
}
fn scratch(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!("fpline-diff-{label}-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()))
}
fn open(path: &Path) -> ServiceNode {
    ServiceNode::open_with_clock(ProcessRole::Daemon, path, WorldId::ShadowOperator {
        deployment: DeploymentId::new("anchordiff").unwrap(), opid: Opid::new(1).unwrap(),
    }, [43; 32], None, Box::new(FixedClock)).unwrap()
}
fn credential(node: &mut ServiceNode, principal: &str, operator: bool) -> SessionCredential {
    let mut roles = BTreeSet::from([ServiceRoleCap::PublicRead]);
    if operator { roles.insert(ServiceRoleCap::OperatorRead); }
    node.sessions.issue(principal, roles, CallerSurface::InteractiveHuman, "fplined", 501)
}
fn delta(subject: impl Into<String>, kind: impl Into<String>, lane: &str) -> DeltaRecord {
    DeltaRecord { subject: subject.into(), kind: kind.into(), lane: lane.into(), cas_root: None, refs: vec![], payload: b"retained-domain-input".to_vec() }
}
/// CELL-EP admits only sealed roots and aborts, so hidden activity there is an abort.
fn abort(subject: &str, lane: &str) -> DeltaRecord {
    DeltaRecord { payload: br#"{"aborted_reason":"private-canary","episode_id":"ep_hidden"}"#.to_vec(), ..delta(subject, "ep.abort", lane) }
}
fn append(node: &mut ServiceNode, context: ContextId, deltas: Vec<DeltaRecord>) {
    let seq = node.ledger.head(context).seq + 1;
    node.ledger.append_batch(context, format!("batch-{seq}"), format!("fplined-{}", context.as_str()), "diff-test",
        node.stack_lock_digest, DurabilityClass::Durable, deltas, vec![], Some(time())).unwrap();
}
fn args(from: &str, to: &str, limit: u64) -> BTreeMap<String, JsonValue> {
    BTreeMap::from([("from".into(), JsonValue::string(from)), ("to".into(), JsonValue::string(to)), ("limit".into(), JsonValue::unsigned(limit))])
}
fn diff(node: &mut ServiceNode, session: &SessionCredential, args: BTreeMap<String, JsonValue>) -> ServiceReply {
    node.dispatch(ServiceRequest { credential: session.clone(), peer_uid: 501, audience: "fplined".into(), verb: "anchor.diff".into(), args, idempotency_key: None })
}
fn rows(reply: &ServiceReply) -> &[JsonValue] {
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    match &reply.envelope.data()["entries"] { JsonValue::Array(rows) => rows, _ => panic!("expected entries") }
}
fn cursor(reply: &ServiceReply) -> String {
    reply.envelope.data()["next_cursor"].as_str().expect("unfinished page cursor").to_owned()
}
fn all_rows(node: &mut ServiceNode, session: &SessionCredential, from: &str, to: &str, limit: u64) -> Vec<JsonValue> {
    let mut query = args(from, to, limit);
    let mut all = Vec::new();
    loop {
        let reply = diff(node, session, query.clone());
        all.extend_from_slice(rows(&reply));
        if reply.envelope.data()["complete"] == JsonValue::Bool(true) {
            assert_eq!(reply.envelope.data()["next_cursor"], JsonValue::Null);
            assert_eq!(reply.envelope.data()["seen_delta_count"], JsonValue::unsigned(all.len() as u64));
            assert!(reply.envelope.next_actions().is_empty());
            return all;
        }
        assert!(!rows(&reply).is_empty(), "no empty incomplete page");
        query.insert("cursor".into(), JsonValue::string(cursor(&reply)));
    }
}

#[test]
fn pages_pin_latest_survive_later_append_and_replay_without_consuming_tokens() {
    let mut node = open(&scratch("paging"));
    let session = credential(&mut node, "alice", true);
    let from = node.latest_anchor_id.clone().unwrap();
    append(&mut node, ContextId::CellFil, (0..137).map(|n| delta(format!("fact-{n:03}"), "filing_fact", "operator")).collect());
    let to = node.publish_current_anchor().unwrap();
    let mut query = args(&from, "latest", 37);
    let first = diff(&mut node, &session, query.clone());
    assert_eq!(rows(&first).len(), 37);
    assert_eq!(first.envelope.anchor(), Some(to.as_str()));
    assert_eq!(first.envelope.data()["counts"].get("filing_fact"), Some(&JsonValue::unsigned(37)));
    let action = &first.envelope.next_actions()[0];
    assert_eq!(action.verb_id(), Some("anchor.diff"));
    assert_eq!(action.anchor(), Some(to.as_str()));
    assert_eq!(action.args().get("from"), Some(&JsonValue::string(&from)));
    assert_eq!(action.args().get("to"), Some(&JsonValue::string(&to)));
    assert_eq!(action.key(), &ActionKey::None);
    let first_cursor = cursor(&first);
    assert_eq!(action.bindings().cursor.as_deref(), Some(first_cursor.as_str()));

    append(&mut node, ContextId::CellFil, vec![delta("after-pinned-cut", "filing_fact", "operator")]);
    let advanced = node.publish_current_anchor().unwrap();
    assert_ne!(to, advanced);
    query.insert("cursor".into(), JsonValue::string(&first_cursor));
    query.insert("limit".into(), JsonValue::unsigned(100));
    let second = diff(&mut node, &session, query.clone());
    assert_eq!(rows(&second).len(), 100);
    assert_eq!(second.envelope.anchor(), Some(to.as_str()));
    assert_eq!(second.envelope.data()["complete"], JsonValue::Bool(true));
    assert_eq!(second.envelope.data()["counts"].get("filing_fact"), Some(&JsonValue::unsigned(137)));
    let replay = diff(&mut node, &session, query);
    assert_eq!(second.envelope.encode_line().unwrap(), replay.envelope.encode_line().unwrap());
    let expected: Vec<_> = rows(&first).iter().chain(rows(&second)).cloned().collect();
    assert_eq!(all_rows(&mut node, &session, &from, &to, 13), expected);
    assert_eq!(all_rows(&mut node, &session, &from, &to, 100), expected);
    assert_eq!(all_rows(&mut node, &session, &from, "latest", 100).len(), 138);
}

#[test]
fn forged_tokens_changed_filters_principals_roles_and_policy_cannot_resume() {
    let mut node = open(&scratch("scope"));
    let alice = credential(&mut node, "alice", true);
    let bob = credential(&mut node, "bob", true);
    let downgraded = credential(&mut node, "alice", false);
    let from = node.latest_anchor_id.clone().unwrap();
    append(&mut node, ContextId::CellFil, vec![delta("a", "fact", "operator"), delta("b", "fact", "operator")]);
    let to = node.publish_current_anchor().unwrap();
    let first = diff(&mut node, &alice, args(&from, &to, 1));
    let token = cursor(&first);
    let mut query = args(&from, &to, 1);
    query.insert("cursor".into(), JsonValue::string(&token));
    let mut cases = vec![(bob, query.clone()), (downgraded, query.clone())];
    for (key, value) in [("subject", "a"), ("kind", "other"), ("from", to.as_str()), ("to", from.as_str())] {
        let mut altered = query.clone();
        altered.insert(key.into(), JsonValue::string(value));
        cases.push((alice.clone(), altered));
    }
    let mut tampered = token.into_bytes();
    let last = tampered.last_mut().unwrap();
    *last = if *last == b'0' { b'1' } else { b'0' };
    let mut altered = query.clone();
    altered.insert("cursor".into(), JsonValue::string(String::from_utf8(tampered).unwrap()));
    cases.push((alice.clone(), altered));
    for (reader, altered) in cases {
        let refusal = diff(&mut node, &reader, altered);
        assert_eq!(refusal.exit, ExitCode::Authorization);
        assert_eq!(refusal.envelope.refusal().unwrap().code(), 305);
        assert!(!refusal.envelope.data().contains_key("counts"));
        assert!(!refusal.envelope.data().contains_key("entries"));
    }
    node.sessions.bump_policy_epoch();
    let expired = diff(&mut node, &alice, query.clone());
    assert_eq!(expired.exit, ExitCode::Authorization);
    let renewed = credential(&mut node, "alice", true);
    let old_token = diff(&mut node, &renewed, query);
    assert_eq!(old_token.envelope.refusal().unwrap().code(), 305);
    assert_eq!(rows(&diff(&mut node, &renewed, args(&from, &to, 100))).len(), 2);
}

#[test]
fn identity_reverse_and_missing_cuts_have_explicit_results_and_eligible_refresh() {
    let mut node = open(&scratch("cuts"));
    let session = credential(&mut node, "reader", false);
    let from = node.latest_anchor_id.clone().unwrap();
    append(&mut node, ContextId::CellSrc, vec![delta("visible", "source", "public")]);
    let to = node.publish_current_anchor().unwrap();
    let identity = diff(&mut node, &session, args(&to, &to, 100));
    assert!(rows(&identity).is_empty());
    assert_eq!(identity.envelope.data()["complete"], JsonValue::Bool(true));
    assert_eq!(identity.envelope.data()["counts"], JsonValue::Object(BTreeMap::new()));
    for (left, right) in [(to.as_str(), from.as_str()), (from.as_str(), "anc_9999999999999999")] {
        let refused = diff(&mut node, &session, args(left, right, 100));
        assert_eq!(refused.exit, ExitCode::Conflict);
        assert_eq!(refused.envelope.refusal().unwrap().code(), 561);
        assert_eq!(refused.envelope.next_actions()[0].verb_id(), Some("anchor.show"));
        assert_eq!(refused.envelope.next_actions()[0].key(), &ActionKey::None);
    }
    let earlier = node.anchor_at(&from).unwrap().clone();
    let later = node.anchor_at(&to).unwrap().clone();
    let mut regressed = earlier.clone();
    regressed.anchor_id = format!("anc_{:016}", anchor_number(&to).unwrap() + 1);
    assert!(!ordered_cuts(&later, &regressed));
    assert!(ordered_cuts(&earlier, &later));
}

fn remove_opaque(value: &mut JsonValue) {
    match value {
        JsonValue::Object(map) => {
            map.remove("opaque_commitments"); map.remove("record_ref"); map.remove("next_cursor");
            for child in map.values_mut() { remove_opaque(child); }
        }
        JsonValue::Array(items) => for child in items { remove_opaque(child); },
        _ => {}
    }
}

#[test]
fn adding_hidden_records_does_not_change_visible_page_boundaries_counts_or_completion() {
    for operator in [false, true] {
        let lane = if operator { "operator" } else { "public" };
        let mut observed = Vec::new();
        for hidden in [false, true] {
            let mut node = open(&scratch("noninterference"));
            let session = credential(&mut node, "reader", operator);
            let from = node.latest_anchor_id.clone().unwrap();
            for context in [ContextId::CellSrc, ContextId::CellQuar, ContextId::CellAud] {
                let mut records = vec![delta("b-visible", "fact", lane), delta("d-visible", "fact", lane)];
                if hidden {
                    for name in ["a-private-canary", "c-private-canary", "z-private-canary"] {
                        records.push(delta(name, "private-canary-kind", "sealed"));
                    }
                }
                append(&mut node, context, records);
            }
            let to = node.publish_current_anchor().unwrap();
            let mut query = args(&from, &to, 1);
            let mut pages = Vec::new();
            loop {
                let reply = diff(&mut node, &session, query.clone());
                assert_eq!(rows(&reply).len(), 1);
                let encoded = String::from_utf8(reply.envelope.encode_line().unwrap()).unwrap();
                assert!(!encoded.contains("private-canary"));
                assert!(!encoded.contains("\"seq\""));
                assert!(!encoded.contains("\"batch_id\""));
                let mut visible = JsonValue::Object(reply.envelope.data().clone());
                remove_opaque(&mut visible);
                pages.push(visible);
                if reply.envelope.data()["complete"] == JsonValue::Bool(true) { break; }
                query.insert("cursor".into(), JsonValue::string(cursor(&reply)));
            }
            assert_eq!(pages.len(), 6);
            let mut invisible = args(&from, &to, 1);
            invisible.insert("kind".into(), JsonValue::string("private-canary-kind"));
            let empty = diff(&mut node, &session, invisible);
            assert!(rows(&empty).is_empty());
            assert_eq!(empty.envelope.data()["complete"], JsonValue::Bool(true));
            assert_eq!(empty.envelope.data()["seen_delta_count"], JsonValue::unsigned(0));
            observed.push(pages);
        }
        assert_eq!(observed[0], observed[1]);
    }
}

fn publish_epochs(node: &mut ServiceNode, registry: u64, schema: u64) -> String {
    node.anchor_counter += 1;
    let id = format!("anc_{:016}", node.anchor_counter);
    let anchor = publish_anchor(&node.ledger, &id, registry, schema, node.sessions.policy_epoch(), node.tz_snapshot_digest,
        node.stack_lock_digest, "diff-test", time()).unwrap();
    let stored = StoredAnchor { anchor, observed_at: time().observed_at().unix_seconds() };
    stored.persist(&node.data_dir, node.sessions.active_world()).unwrap();
    node.anchors.insert(id.clone(), stored);
    node.latest_anchor_id = Some(id.clone());
    id
}

#[test]
fn recorded_epoch_deltas_are_filterable_and_compose_across_intermediate_cuts() {
    let mut node = open(&scratch("epochs"));
    let from = node.latest_anchor_id.clone().unwrap();
    append(&mut node, ContextId::CellSrc, vec![delta("a", "source", "public")]);
    node.sessions.bump_policy_epoch();
    let middle = publish_epochs(&mut node, 2, 2);
    append(&mut node, ContextId::CellFil, vec![delta("b", "fact", "operator")]);
    node.sessions.bump_policy_epoch();
    let to = publish_epochs(&mut node, 3, 2);
    let session = credential(&mut node, "reader", true);
    let whole = all_rows(&mut node, &session, &from, &to, 2);
    assert_eq!(whole.iter().filter(|row| row.get("record_type").and_then(JsonValue::as_str) == Some("epoch")).count(), 5);
    let mut composed = all_rows(&mut node, &session, &from, &middle, 1);
    composed.extend(all_rows(&mut node, &session, &middle, &to, 100));
    // The consumer concatenates pages. Sorting here would hide a misplaced
    // epoch transition or a later batch emitted before the previous cut.
    assert_eq!(whole, composed);
    let mut query = args(&from, &to, 100);
    query.insert("subject".into(), JsonValue::string("registry_epoch"));
    let epochs = diff(&mut node, &session, query);
    assert_eq!(rows(&epochs).len(), 2);
    assert_eq!(rows(&epochs)[0].get("old_epoch"), Some(&JsonValue::unsigned(1)));
    assert_eq!(rows(&epochs)[1].get("new_epoch"), Some(&JsonValue::unsigned(3)));
    assert_eq!(epochs.envelope.data()["counts"].get("epoch"), Some(&JsonValue::unsigned(2)));
}

#[test]
fn a_restart_keeps_the_policy_epoch_so_a_diff_can_cross_it() {
    let path = scratch("policy-restart");
    let mut node = open(&path);
    let from = node.latest_anchor_id.clone().unwrap();
    append(&mut node, ContextId::CellSrc, vec![delta("before", "source", "public")]);
    let epoch = node.sessions.bump_policy_epoch();
    node.publish_current_anchor().unwrap();
    drop(node);
    let mut node = open(&path);
    assert_eq!(node.sessions.policy_epoch(), epoch);
    append(&mut node, ContextId::CellSrc, vec![delta("after", "source", "public")]);
    let to = node.publish_current_anchor().unwrap();
    let session = credential(&mut node, "reader", true);
    let all = all_rows(&mut node, &session, &from, &to, 1);
    let named = |subject: &str| all.iter()
        .filter(|row| row.get("subject").and_then(JsonValue::as_str) == Some(subject)).count();
    assert_eq!((named("before"), named("after"), named("policy_epoch")), (1, 1, 1));
}

#[test]
fn mixed_publications_compose_in_exact_order_across_pages_and_restart() {
    let path = scratch("ordered-suffix");
    let mut node = open(&path);
    let session = credential(&mut node, "reader", true);
    let mut cuts = vec![node.latest_anchor_id.clone().unwrap()];
    let mut subjects = Vec::new();
    // A late context is followed by an early context. In one publication,
    // append in reverse context order to exercise canonical ties as well.
    for i in 0..12 {
        let name = format!("change-{i:02}");
        let context = if i % 2 == 0 { ContextId::CellMeas } else { ContextId::CellSrc };
        append(&mut node, context, vec![delta(&name, "observed", "operator")]);
        if i % 4 == 0 {
            let earlier = format!("earlier-{i:02}");
            append(&mut node, ContextId::CellSrc, vec![delta(&earlier, "observed", "operator")]);
            subjects.push(earlier);
        }
        subjects.push(name);
        append(&mut node, ContextId::CellEp, vec![abort("hidden", "gym")]);
        cuts.push(node.publish_current_anchor().unwrap());
    }
    let before = node.ledger.all_heads();
    let last = cuts.last().unwrap();
    let expected = all_rows(&mut node, &session, &cuts[0], last, 100);
    assert_eq!(expected.iter().map(|row| row.get("subject").unwrap().as_str().unwrap())
        .collect::<Vec<_>>(), subjects);
    for limit in [1, 7, 100] {
        assert_eq!(all_rows(&mut node, &session, &cuts[0], last, limit), expected);
    }
    let mut seed = 0xb027_5eed_u32;
    let mut pick = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as usize % cuts.len()
    };
    for _ in 0..24 {
        let mut indices = [pick(), pick(), pick()];
        indices.sort_unstable();
        let [a, b, c] = indices.map(|i| cuts[i].as_str());
        let mut joined = all_rows(&mut node, &session, a, b, 1);
        joined.extend(all_rows(&mut node, &session, b, c, 7));
        assert_eq!(joined, all_rows(&mut node, &session, a, c, 100), "{indices:?}");
        assert!(all_rows(&mut node, &session, b, b, 1).is_empty());
    }
    assert_eq!(node.ledger.all_heads(), before);
    let bytes = diff(&mut node, &session, args(&cuts[0], last, 100)).envelope.encode_line().unwrap();
    drop(node);
    let mut node = open(&path);
    let session = credential(&mut node, "reader", true);
    assert_eq!(diff(&mut node, &session, args(&cuts[0], last, 100)).envelope.encode_line().unwrap(), bytes);
}

#[test]
fn encoded_rows_and_cumulative_counts_are_bounded_with_no_truncation() {
    let mut node = open(&scratch("bytes"));
    let session = credential(&mut node, "reader", true);
    let from = node.latest_anchor_id.clone().unwrap();
    append(&mut node, ContextId::CellFil, (0..8).map(|n| delta(format!("{n}-{}", "x".repeat(80 * 1024)), "large", "operator")).collect());
    let to = node.publish_current_anchor().unwrap();
    let first = diff(&mut node, &session, args(&from, &to, 100));
    assert!(rows(&first).len() < 8);
    assert!(first.envelope.encode_line().unwrap().len() <= 900 * 1024);
    assert_eq!(all_rows(&mut node, &session, &from, &to, 100).len(), 8);

    let from = to;
    append(&mut node, ContextId::CellFil, vec![delta("a", "a".repeat(40 * 1024), "operator"), delta("b", "b".repeat(40 * 1024), "operator")]);
    let to = node.publish_current_anchor().unwrap();
    let first = diff(&mut node, &session, args(&from, &to, 1));
    assert_eq!(rows(&first).len(), 1);
    let mut query = args(&from, &to, 1);
    query.insert("cursor".into(), JsonValue::string(cursor(&first)));
    let refusal = diff(&mut node, &session, query);
    assert_eq!(refusal.exit, ExitCode::DomainLaw);
    assert_eq!(refusal.envelope.refusal().unwrap().title(), "NoClaimInDomain");
    assert!(refusal.envelope.refusal().unwrap().why().starts_with("DiffSummaryTooLarge: "), "{}", refusal.human);
    assert!(refusal.envelope.encode_line().unwrap().len() < 16 * 1024);
}

#[test]
fn continuations_refuse_after_restart_while_retained_cut_can_be_restarted() {
    let path = scratch("restart");
    let mut node = open(&path);
    let session = credential(&mut node, "reader", true);
    let from = node.latest_anchor_id.clone().unwrap();
    append(&mut node, ContextId::CellFil, vec![delta("a", "fact", "operator"), delta("b", "fact", "operator")]);
    let to = node.publish_current_anchor().unwrap();
    let first = diff(&mut node, &session, args(&from, &to, 1));
    let mut query = args(&from, &to, 1);
    query.insert("cursor".into(), JsonValue::string(cursor(&first)));
    drop(node);
    let mut restarted = open(&path);
    let session = credential(&mut restarted, "reader", true);
    let refused = diff(&mut restarted, &session, query);
    assert_eq!(refused.exit, ExitCode::Authorization);
    assert_eq!(refused.envelope.refusal().unwrap().code(), 305);
    assert_eq!(all_rows(&mut restarted, &session, &from, &to, 1).len(), 2);
}

#[test]
fn service_rejects_unbounded_and_ambiguous_arguments_before_reading_rows() {
    let mut node = open(&scratch("arguments"));
    let session = credential(&mut node, "reader", true);
    let cut = node.latest_anchor_id.clone().unwrap();
    for (name, value) in [("limit", JsonValue::unsigned(0)), ("limit", JsonValue::unsigned(101)),
        ("limit", JsonValue::string("2")), ("cursor", JsonValue::Bool(true)), ("kind", JsonValue::Bool(true)),
        ("to", JsonValue::unsigned(1)), ("unregistered_option", JsonValue::Bool(true))] {
        let mut query = args(&cut, &cut, 100);
        query.insert(name.into(), value);
        let refused = diff(&mut node, &session, query);
        assert_eq!(refused.exit, ExitCode::Usage);
        assert!(!refused.envelope.data().contains_key("entries"));
    }
}

fn authorize_registered_action(node: &ServiceNode, action: &Action, principal: &str) {
    let registry = fpline_registry::Registry::load(
        "diff-test-verbs", include_str!("../../fpline-cli/catalog/verbs.toml"),
    ).unwrap();
    let fpline_registry::Rows::Verbs(verbs) = registry.rows() else {
        panic!("expected registered verbs");
    };
    let row = verbs.iter().find(|row| Some(row.id.as_str()) == action.verb_id()).unwrap();
    let route = McpRoute {
        cluster: row.mcp_cluster.clone(), tool: row.id.replace('.', "_"),
    };
    let context = ActionContext {
        world: node.sessions.active_world(), mode: node.mode, principal,
        interactive: true, expected_schema_version: 1,
    };
    action.authorize(row, Some(&route), &context).expect("actual registered route and cursor bindings");
}

#[test]
fn typed_continuation_and_refresh_authorize_against_real_registry_and_dispatch() {
    let mut node = open(&scratch("actions"));
    let session = credential(&mut node, "reader", true);
    let from = node.latest_anchor_id.clone().unwrap();
    append(&mut node, ContextId::CellFil, vec![delta("a", "fact", "operator"), delta("b", "fact", "operator")]);
    let to = node.publish_current_anchor().unwrap();
    let first = diff(&mut node, &session, args(&from, &to, 1));
    assert_eq!(first.envelope.next_actions().len(), 1);
    let next = &first.envelope.next_actions()[0];
    authorize_registered_action(&node, next, "reader");
    let second = diff(&mut node, &session, next.args().clone());
    assert_eq!(rows(&second).len(), 1);
    assert_eq!(rows(&second)[0].get("subject"), Some(&JsonValue::string("b")));
    assert_eq!(second.envelope.data()["complete"], JsonValue::Bool(true));

    let stale = diff(&mut node, &session, args(&to, &from, 1));
    let refresh = &stale.envelope.next_actions()[0];
    authorize_registered_action(&node, refresh, "reader");
    let refreshed = node.dispatch(ServiceRequest {
        credential: session, peer_uid: 501, audience: "fplined".into(),
        verb: refresh.verb_id().unwrap().into(), args: refresh.args().clone(), idempotency_key: None,
    });
    assert_eq!(refreshed.exit, ExitCode::Ok);
    assert_eq!(refreshed.envelope.anchor(), Some(to.as_str()));
}

#[test]
fn immutable_repair_retires_endpoint_and_replacement_metadata_changes_record_identity() {
    let mut node = open(&scratch("retired"));
    let session = credential(&mut node, "reader", true);
    let from = node.latest_anchor_id.clone().unwrap();
    let context = ContextId::CellFil;
    append(&mut node, context, vec![delta("a", "old-kind", "operator"), delta("b", "old-kind", "operator")]);
    let to = node.publish_current_anchor().unwrap();
    let first = diff(&mut node, &session, args(&from, &to, 1));
    let old_ref = rows(&first)[0].get("record_ref").unwrap().clone();
    let mut query = args(&from, &to, 1);
    query.insert("cursor".into(), JsonValue::string(cursor(&first)));

    let old_path = node.ledger.active_segment_path(context);
    let old_bytes = std::fs::read(&old_path).unwrap();
    // Explicit test input requests review of a zero-prefix retirement. The
    // real repair path verifies the source digest and retained prefix, preserves
    // the old segment, and publishes a new authoritative generation.
    let disposition = F2Disposition::StoppedPossiblyCommitted {
        context, verified_prefix_seq: 0, verified_head_digest: ContextHead::GENESIS.digest,
        damaged_seq: 1, source_digest: fpline_core::hash::hash(&old_bytes),
        reason: "test fixture: explicitly reviewed retirement to genesis".into(),
    };
    let plan = node.ledger.repair_prepare(context, &disposition, vec![to.clone()]).unwrap();
    node.ledger.repair_run(&plan, plan.plan_digest).unwrap();
    assert_eq!(std::fs::read(old_path).unwrap(), old_bytes);
    let stale = diff(&mut node, &session, query);
    assert_eq!(stale.exit, ExitCode::Conflict);
    assert_eq!(stale.envelope.refusal().unwrap().code(), 561);

    // Same sequence, batch ID, ordinal and payload; only domain metadata
    // changes. A complete batch commitment must distinguish the new record.
    append(&mut node, context, vec![delta("a", "new-kind", "operator"), delta("b", "new-kind", "operator")]);
    let replacement = node.publish_current_anchor().unwrap();
    let current = diff(&mut node, &session, args(&from, &replacement, 100));
    assert_eq!(rows(&current).len(), 2);
    assert_ne!(rows(&current)[0].get("record_ref").unwrap(), &old_ref);
    assert_eq!(rows(&current)[0].get("kind"), Some(&JsonValue::string("new-kind")));
}

#[test]
fn first_hidden_activity_in_optional_contexts_does_not_change_served_shape() {
    let mut observed = Vec::new();
    for hidden in [false, true] {
        let mut node = open(&scratch("context-presence"));
        let session = credential(&mut node, "public-reader", false);
        let from = node.latest_anchor_id.clone().unwrap();
        append(&mut node, ContextId::CellSrc, vec![delta("visible", "source", "public")]);
        if hidden {
            for context in [ContextId::CellAud, ContextId::CellGate, ContextId::CellMeas] {
                append(&mut node, context, vec![delta("private-canary", "private-kind", "sealed")]);
            }
            append(&mut node, ContextId::CellEp, vec![abort("private-canary", "sealed")]);
        }
        let to = node.publish_current_anchor().unwrap();
        let reply = diff(&mut node, &session, args(&from, &to, 1));
        assert_eq!(rows(&reply).len(), 1);
        assert_eq!(reply.envelope.data()["complete"], JsonValue::Bool(true));
        for cut in ["from_cut", "to_cut"] {
            let JsonValue::Object(heads) = reply.envelope.data()[cut].get("opaque_commitments").unwrap()
            else { panic!("expected opaque commitments"); };
            assert_eq!(heads.len(), ContextId::ALL_KNOWN.len());
            for context in ContextId::ALL_KNOWN {
                assert!(heads.contains_key(context.as_str()));
            }
        }
        let mut visible = JsonValue::Object(reply.envelope.data().clone());
        remove_opaque(&mut visible);
        observed.push(visible);
    }
    assert_eq!(observed[0], observed[1]);
}

#[test]
fn unavailable_refresh_cut_returns_a_noncallable_action_without_panicking() {
    let mut node = open(&scratch("refresh-unavailable"));
    let credential = node.sessions.issue(
        "operator-only", BTreeSet::from([ServiceRoleCap::OperatorRead]),
        CallerSurface::InteractiveHuman, "fplined", 501,
    );
    let session = node.sessions.authenticate(&credential, 501, "fplined").unwrap().clone();
    node.latest_anchor_id = None;
    let reply = node.diff_refusal(
        &session, 561, "StaleAnchor", "No refresh cut is currently available.", ExitCode::Conflict,
    );
    assert_eq!(reply.exit, ExitCode::Conflict);
    let action = &reply.envelope.next_actions()[0];
    assert_eq!(action.disposition(), Disposition::AwaitOutcome);
    assert_eq!(action.verb_id(), None);
    assert_eq!(action.key(), &ActionKey::None);
    assert!(reply.envelope.encode_line().is_ok());
}
