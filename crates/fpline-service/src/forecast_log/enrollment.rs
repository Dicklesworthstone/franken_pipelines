//! Durable trust-policy enrollment in the same ordered stream as forecast commitments.
use super::*;
use std::io::Read;
use fpline_core::{WorldId, hash::hash};
use fpline_ledger::{ContextId, DeltaRecord, HeadWitness, LedgerBatch};
use fpline_runtime::storage::DurabilityClass;

const KIND: &str = "forecast.log_policy.enroll";
const SUBJECT: &str = "forecast-log-policy";
const TAG: &[u8] = b"fpline.forecast.log-enrollment/1\0";

#[derive(Clone, Eq, PartialEq)]
struct Position {
    seq: u64,
    batch_digest: Digest,
    ordinal: usize,
}

#[derive(Default, Eq, PartialEq)]
pub(super) struct Index {
    positions: BTreeMap<(Digest, Digest), Position>,
}

fn family(world: &WorldId, question: &str) -> Digest {
    let mut bytes = b"fpline.forecast.question-family/1\0".to_vec();
    let world = world.to_canonical_bytes();
    bytes.extend_from_slice(&(world.len() as u64).to_be_bytes());
    bytes.extend_from_slice(&world);
    bytes.extend_from_slice(question.as_bytes());
    hash(&bytes)
}

fn body(world: &WorldId, family: Digest, log: &PinnedLog) -> Vec<u8> {
    let mut bytes = TAG.to_vec();
    bytes.extend_from_slice(hash(&world.to_canonical_bytes()).as_bytes());
    bytes.extend_from_slice(family.as_bytes());
    bytes.extend_from_slice(&log.canonical_policy_bytes());
    bytes
}

fn pin(node: &ServiceNode, batch: &LedgerBatch, row: &DeltaRecord) -> Option<(Digest, Digest)> {
    if row.kind != KIND || row.lane != "operator" || !row.refs.is_empty()
        || row.payload.len() > 2048 || batch.durability != DurabilityClass::Durable { return None; }
    let bytes = row.payload.strip_prefix(TAG)?;
    let (world, fields) = bytes.split_at_checked(32)?;
    if world != hash(&node.sessions.active_world().to_canonical_bytes()).as_bytes() { return None; }
    let (family, policy) = fields.split_at_checked(32)?;
    let family = Digest::from_bytes(family.try_into().ok()?);
    if row.subject != SUBJECT { return None; }
    let mut reader = node.cas.open_verified(row.cas_root?).ok()?;
    if reader.manifest().total_bytes != row.payload.len() as u64 { return None; }
    let mut actual = Vec::with_capacity(row.payload.len());
    reader.read_to_end(&mut actual).ok()?;
    if actual != row.payload { return None; }
    let log = PinnedLog::from_canonical_policy_bytes(policy).ok()?;
    if log.pinned_at_unix_secs() > batch.record_time.supported().earliest().unix_seconds() { return None; }
    Some((family, log.policy_digest()))
}

fn history(node: &ServiceNode) -> Result<(Index, BTreeMap<Digest, u64>), String> {
    let mut index = Index::default();
    let mut first = BTreeMap::new();
    for batch in node.ledger.batches_for(ContextId::CellFcst) {
        let mut batch_digest = None;
        for (ordinal, row) in batch.deltas.iter().enumerate() {
            if row.kind == "forecast.commit" {
                // The recovered private opening ties the historical blinded
                // commitment to its actual question without publishing its text.
                let fc = node.forecasts.get(&row.subject).filter(|entry| entry.committed)
                    .ok_or("forecast policy enrollment cannot verify a committed question")?;
                if &fc.registration.world != node.sessions.active_world() {
                    return Err("forecast commitment belongs to another world".into());
                }
                first.entry(family(&fc.registration.world, &fc.registration.question_id)).or_insert(batch.seq);
            } else if row.kind == KIND {
                let key = pin(node, batch, row).ok_or("invalid retained forecast log enrollment")?;
                let position = Position { seq: batch.seq, batch_digest: *batch_digest.get_or_insert_with(|| batch.digest()), ordinal };
                if index.positions.insert(key, position).is_some() {
                    return Err("duplicate retained forecast log enrollment".into());
                }
            }
        }
    }
    if index.positions.iter().any(|((id, _), position)|
        first.get(id).is_some_and(|earliest| position.seq >= *earliest)) {
        return Err("forecast trust policy was recorded after first registration".into());
    }
    Ok((index, first))
}

/// Install an owner-configured policy only after its actual public verification
/// material has been durably enrolled before this family's first forecast.
pub(super) fn enroll(node: &mut ServiceNode, policies: &ForecastLogPolicies) -> Result<(), String> {
    if policies.logs.is_empty() { return Ok(()); }
    let ctx = ContextId::CellFcst;
    if node.ledger.is_degraded(ctx).is_some() { return Err("CELL-FCST requires recovery".into()); }
    let (mut index, first) = history(node)?;
    let world = node.sessions.active_world().clone();
    let mut pending = Vec::new();
    let mut required_seq = 0;
    for (question, logs) in &policies.logs {
        let family = family(&world, question);
        for (digest, log) in logs {
            if let Some(position) = index.positions.get(&(family, *digest)) {
                required_seq = required_seq.max(position.seq);
            } else {
                if first.contains_key(&family) { return Err("cannot enroll a new log policy after the family's first forecast".into()); }
                pending.push((family, *digest, log));
            }
        }
    }
    if !pending.is_empty() {
        let evidence = node.observe_record_time()?;
        if pending.iter().any(|(_, _, log)| log.pinned_at_unix_secs() > evidence.supported().earliest().unix_seconds()) {
            return Err("forecast log checkpoint is later than its enrollment evidence".into());
        }
        let head = node.ledger.head(ctx);
        let seq = head.seq.checked_add(1).ok_or("forecast log sequence exhausted")?;
        let mut deltas = Vec::with_capacity(pending.len());
        for &(id, _, log) in &pending {
            let payload = body(&world, id, log);
            let (manifest, _) = node.cas.put_bytes(&payload).map_err(|e| e.to_string())?;
            deltas.push(DeltaRecord { subject: SUBJECT.to_owned(), kind: KIND.into(), lane: "operator".into(),
                cas_root: Some(manifest.root), payload, refs: Vec::new() });
        }
        let writer = node.ledger.writer_owner(ctx).unwrap_or("fplined-CELL-FCST").to_owned();
        let witness = HeadWitness { context: ctx, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
        let receipt = node.ledger.append_batch(ctx, format!("batch-fcst-trust-{seq}"), &writer,
            "m0-dev", node.stack_lock_digest, DurabilityClass::Durable, deltas, vec![witness], Some(evidence))
            .map_err(|e| format!("forecast log policy append: {e}"))?;
        let batch = node.ledger.batches_for(ctx).last().ok_or("missing forecast log enrollment batch")?;
        let batch_digest = batch.digest();
        // LedgerStore sorts deltas before sealing their batch. Locate each
        // stored policy in canonical order and verify its CAS bytes at that position.
        for (ordinal, row) in batch.deltas.iter().enumerate() {
            let key = pin(node, batch, row).ok_or("newly committed forecast log enrollment is invalid")?;
            index.positions.insert(key, Position { seq: receipt.seq, batch_digest, ordinal });
        }
        required_seq = receipt.seq;
        node.supervisor.record_verified_commit(ctx.as_str(), receipt.seq).map_err(|e| e.to_string())?;
        node.publish_current_anchor_with_evidence(evidence)?;
    } else {
        // A successful append can outlive a failed anchor publication. Recover
        // exactly that enrollment without producing a duplicate ledger event.
        let visible = node.latest_anchor_id.as_deref().and_then(|id| node.anchor_at(id))
            .and_then(|anchor| anchor.contexts.get(&ctx)).is_some_and(|head| head.seq >= required_seq);
        if !visible {
            node.supervisor.record_verified_commit(ctx.as_str(), node.ledger.head(ctx).seq).map_err(|e| e.to_string())?;
            node.publish_current_anchor()?;
        }
    }
    if let Some(existing) = policies.enrolled.get() {
        if existing != &index { return Err("forecast enrollment index changed during installation".into()); }
    } else {
        policies.enrolled.set(index).map_err(|_| "forecast enrollment index already initialized".to_owned())?;
    }
    Ok(())
}

pub(super) fn enrolled_before(node: &ServiceNode, question: &str, digest: Digest, commit_seq: u64) -> bool {
    let key = (family(node.sessions.active_world(), question), digest);
    let Some(position) = node.forecast_logs.enrolled.get().and_then(|index| index.positions.get(&key)) else { return false; };
    if position.seq >= commit_seq { return false; }
    let batches = node.ledger.batches_for(ContextId::CellFcst);
    let Ok(i) = batches.binary_search_by_key(&position.seq, |batch| batch.seq) else { return false; };
    let batch = &batches[i];
    batch.digest() == position.batch_digest && batch.deltas.get(position.ordinal)
        .and_then(|row| pin(node, batch, row)) == Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CallerSurface, ProcessRole, ServiceRoleCap, ServiceRequest};
    use ed25519_dalek::SigningKey;
    use fpline_core::{DeploymentId, Opid, hash::sha256_bytes};
    use fpline_envelope::ExitCode;
    use std::{fs, path::Path, time::{SystemTime, UNIX_EPOCH}};

    fn world() -> WorldId {
        WorldId::ShadowOperator { deployment: DeploymentId::new("enrolltest").unwrap(), opid: Opid::new(1).unwrap() }
    }
    fn open(dir: &Path) -> ServiceNode {
        ServiceNode::open(ProcessRole::Daemon, dir, world(), [77; 32], None).unwrap()
    }
    fn policies(questions: &[(&str, u8)]) -> ForecastLogPolicies {
        let mut policies = ForecastLogPolicies::default();
        for &(name, seed) in questions {
            let log = PinnedLog::new("audit-log", SigningKey::from_bytes(&[1; 32]).verifying_key().to_bytes(),
                SigningKey::from_bytes(&[seed; 32]).verifying_key().to_bytes(), 0, sha256_bytes(b""), 1).unwrap();
            policies.logs.entry(name.to_owned()).or_default().insert(log.policy_digest(), log);
        }
        policies
    }

    #[test]
    fn durable_enrollment_precedes_the_family_and_cannot_be_replaced_after_issue() {
        let dir = std::env::temp_dir().join(format!("fpline-fcst-enroll-{}-{}", std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        let mut node = open(&dir);
        let original = [("private-question-one", 2), ("private-question-two", 3), ("private-question-one", 4)];
        let config = policies(&original);
        let ids = config.logs["private-question-one"].keys().copied().collect::<Vec<_>>();
        enroll(&mut node, &config).unwrap();
        node.forecast_logs = config;
        let head = node.ledger.head(ContextId::CellFcst);
        for &id in &ids {
            assert!(!enrolled_before(&node, "private-question-one", id, head.seq));
            assert!(enrolled_before(&node, "private-question-one", id, head.seq + 1));
            assert!(!enrolled_before(&node, "private-question-two", id, head.seq + 1));
        }
        let retained = node.ledger.batches_for(ContextId::CellFcst).last().unwrap();
        for delta in &retained.deltas {
            assert_eq!(delta.subject, SUBJECT);
            assert!(!delta.payload.windows(b"private-question".len()).any(|part| part == b"private-question"));
        }
        let credential = node.sessions_mut().issue("owner", [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite].into_iter().collect(), CallerSurface::InteractiveHuman, "fplined", 501);
        let reply = node.dispatch(ServiceRequest { credential, peer_uid: 501, audience: "fplined".into(),
            verb: "forecast.register".into(), idempotency_key: None, args: BTreeMap::from([
                ("question_id".into(), JsonValue::string("private-question-one")),
                ("respondent_id".into(), JsonValue::string("C999001")),
                ("target_start_unix_secs".into(), JsonValue::unsigned(4_000_000_000)),
                ("law_kind".into(), JsonValue::string("bernoulli")),
                ("event".into(), JsonValue::string("event.fixture")), ("probability".into(), JsonValue::string("0.5")),
            ]) });
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        let issued = node.ledger.head(ContextId::CellFcst);
        drop(node);
        let mut node = open(&dir);
        let again = policies(&original);
        enroll(&mut node, &again).unwrap();
        node.forecast_logs = again;
        assert!(enrolled_before(&node, "private-question-one", ids[0], issued.seq));
        assert_eq!(node.ledger.head(ContextId::CellFcst), issued);
        let late = policies(&[("private-question-one", 5), ("new-unissued-question", 7)]);
        assert!(enroll(&mut node, &late).is_err());
        assert_eq!(node.ledger.head(ContextId::CellFcst), issued);

        // A retained enrollment with an unavailable publication is recovered
        // by republishing an anchor, never by appending another enrollment.
        node.latest_anchor_id = None;
        let again = policies(&original);
        enroll(&mut node, &again).unwrap();
        node.forecast_logs = again;
        assert_eq!(node.ledger.head(ContextId::CellFcst), issued);
        let restored = node.anchor_at(node.latest_anchor_id.as_deref().unwrap()).unwrap();
        assert_eq!(restored.contexts[&ContextId::CellFcst], issued);

        // Cached positions never authorize verification of damaged CAS bytes.
        let family = family(&world(), "private-question-one");
        let position = &node.forecast_logs.enrolled.get().unwrap().positions[&(family, ids[0])];
        let batch = &node.ledger.batches_for(ContextId::CellFcst)[position.seq as usize - 1];
        let root = batch.deltas[position.ordinal].cas_root.unwrap();
        let (manifest, _) = node.cas.get_verified(root).unwrap();
        let chunk = node.cas.chunk_path(manifest.chunks[0].digest);
        let mut bytes = fs::read(&chunk).unwrap(); bytes[0] ^= 1; fs::write(chunk, bytes).unwrap();
        assert!(!enrolled_before(&node, "private-question-one", ids[0], issued.seq));
        assert!(enroll(&mut node, &policies(&original)).is_err());
        drop(node);
        fs::remove_dir_all(dir).unwrap();
    }
}
