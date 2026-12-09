//! Verify a retained cut against the physical log, and replay its scalar filing
//! projection from verified CAS inputs. All reads stop at the selected cut.
use super::*;
use fpline_formats::frame::{CHECKSUM_LEN, HEADER_LEN};
use fpline_ledger::{LedgerBatch, MAX_BATCH_BYTES, compute_state_root};
use fpline_projection::ProjectionError;
use std::io::Read;

const VERB: &str = "replay.verify";

impl ServiceNode {
    pub(super) fn doctor_projection(&mut self) -> JsonValue {
        let cut = self.projection.cut().clone();
        let seq = cut.context_heads.get(ContextId::CellFil.as_str()).copied().unwrap_or(0);
        let retained = self.anchor_at(&cut.anchor_id)
            .is_some_and(|anchor| anchor.contexts.get(&ContextId::CellFil).is_some_and(|head| head.seq == seq));
        let repair_anchor = if retained { &cut.anchor_id } else { self.latest_anchor_id.as_ref().unwrap_or(&cut.anchor_id) };
        let fix = format!("fpline replay verify --anchor {repair_anchor}");
        if self.projection.is_rebuilding() {
            return doctor_row("CHK-PROJECTION-01", "rebuilding", "Projection reads are gated.", &fix);
        }
        if !retained || self.projection.check_read_gates(None, false).is_err() {
            self.projection.begin_rebuild("projection high-water marks differ from its retained cut");
            return doctor_row("CHK-PROJECTION-01", "fail", "Projection high-water marks differ from the retained cut.", &fix);
        }
        let Some(seal) = self.projection.sealed_digest() else {
            self.projection.begin_rebuild("missing projection seal");
            return doctor_row("CHK-PROJECTION-01", "fail", "The served projection has no verified seal.", &fix);
        };
        if self.projection.doctor_verify_digest(seal).is_err() {
            self.projection.begin_rebuild("projection no longer matches its whole-cut seal");
            return doctor_row("CHK-PROJECTION-01", "fail", "Projection data differ from the sealed digest.", &fix);
        }
        let lag = self.ledger.head(ContextId::CellFil).seq.saturating_sub(seq);
        let status = if lag == 0 { "pass" } else { "warn" };
        doctor_row("CHK-PROJECTION-01", status, &format!("anchor={} digest={} filing_hwm={seq} lag={lag}",
            cut.anchor_id, hex_bytes(&seal[..8])), "none")
    }

    pub(super) fn handle_replay_verify(
        &mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, key: Option<&str>,
    ) -> ServiceReply {
        if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(VERB, &error);
        }
        let Some(id) = args.get("anchor").and_then(JsonValue::as_str)
            .filter(|id| key.is_none() && args.len() == 1 && anchor_number(id).is_some()) else {
            return self.reply_refusal_for(Some(session), None, VERB, 201, "InvalidAnchor",
                "Supply one retained anchor using --anchor.", ExitCode::Usage, vec![]);
        };
        let Some(anchor) = self.anchor_at(id).cloned() else {
            return self.reply_refusal_for(Some(session), None, VERB, 201, "UnknownAnchor",
                "The requested anchor is unavailable.", ExitCode::DomainLaw, vec![]);
        };
        let active = self.projection.cut().anchor_id == id;
        let seq = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
        let heads = (seq != 0).then(|| (ContextId::CellFil.as_str().to_owned(), seq)).into_iter().collect();
        let cut = ProjectionCut::from_heads(id, heads);
        let verified = self.verify_retained_prefixes(&anchor)
            .and_then(|()| self.replay_filing_cut(cut.clone()).map_err(|_| ()))
            .and_then(|reference| reference.canonical_digest().map_err(|_| ()));
        let Ok(digest) = verified else {
            if active { self.projection.begin_rebuild("replay could not verify retained authority or filing evidence"); }
            return self.replay_mismatch(session, &cut);
        };
        // A retired serving anchor cannot be recovered. A verified latest cut can
        // replace that gated index without trusting the obsolete projection seal.
        let recover_latest = self.projection.is_rebuilding() && self.latest_anchor_id.as_deref() == Some(id);
        let status = if active || recover_latest {
            if active && self.projection.sealed_digest().is_some_and(|pin| pin != digest) {
                self.projection.begin_rebuild("replay differs from the original whole-cut seal");
                return self.replay_mismatch(session, &cut);
            }
            if self.projection.check_read_gates(None, false).is_ok()
                && self.projection.sealed_digest() == Some(digest)
                && self.projection.canonical_digest().ok() == Some(digest) {
                "matched"
            } else {
                self.projection.begin_rebuild("restoring disposable index from verified authority");
                if self.restore_served_filing_cut(&cut, digest).is_err() {
                    return self.replay_mismatch(session, &cut);
                }
                "rebuilt"
            }
        } else {
            // Old anchor archives carry ledger roots, not historical projection seals.
            "historical_reconstruction"
        };
        self.reply_ok(VERB, Some(id.into()), BTreeMap::from([
            ("authority".into(), JsonValue::string("verified")),
            ("filing_projection".into(), JsonValue::string(status)),
            ("projection_digest".into(), JsonValue::string(hex_bytes(&digest))),
        ]), format!("Replayed retained cut {id}."))
    }

    fn replay_mismatch(&self, session: &VerifiedSession, cut: &ProjectionCut) -> ServiceReply {
        let reply = self.reply_refusal_for(Some(session), None, VERB, 614, "ReplayMismatch",
            "The retained cut or its filing projection could not be reproduced.", ExitCode::Verification, vec![]);
        self.filing_reply_at_cut(reply, cut)
    }

    fn restore_served_filing_cut(&mut self, cut: &ProjectionCut, digest: [u8; 32]) -> Result<(), ProjectionError> {
        let seq = cut.context_heads.get(ContextId::CellFil.as_str()).copied().unwrap_or(0);
        let mut candidate = ProjectionStore::open_profile_default(RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE)?, 1)?;
        for batch in self.ledger.batches_for(ContextId::CellFil).iter().take_while(|batch| batch.seq <= seq) {
            candidate.apply_batch(&self.project_filing_batch(batch)?)?;
        }
        candidate.seal_cut(cut.clone())?;
        candidate.doctor_verify_digest(digest)?;
        self.projection = candidate;
        if self.ledger.is_degraded(ContextId::CellFil).is_none() {
            self.supervisor.set_projection_ready(seq);
        }
        Ok(())
    }

    fn verify_retained_prefixes(&self, anchor: &Anchor) -> Result<(), ()> {
        if !ContextId::M0_CONTEXTS.iter().all(|ctx| anchor.contexts.contains_key(ctx))
            || anchor.contexts.len() != anchor.state_roots.len()
            || fpline_ledger::anchor::commit_record_head(&anchor.contexts) != anchor.commit_record_head {
            return Err(());
        }
        for (&ctx, head) in &anchor.contexts {
            let cap = usize::try_from(head.seq).map_err(|_| ())?;
            let prefix = self.ledger.batches_for(ctx).get(..cap).ok_or(())?;
            if anchor.state_roots.get(&ctx) != Some(&compute_state_root(prefix, head.seq)) { return Err(()); }
            if cap == 0 {
                if *head != ContextHead::GENESIS { return Err(()); }
                continue;
            }
            let mut segment = fs::File::open(self.ledger.active_segment_path(ctx)).map_err(|_| ())?;
            let mut previous = ContextHead::GENESIS.digest;
            let mut frame = Vec::new();
            for (index, expected) in prefix.iter().enumerate() {
                // Reopening the actual frame catches post-open disk damage. CRC and
                // version are verified by the format reader, identity by the retained
                // batch digest and previous link. No footer or later batch is needed.
                let mut len = [0u8; 4];
                segment.read_exact(&mut len).map_err(|_| ())?;
                let len = u32::from_le_bytes(len) as usize;
                if !(HEADER_LEN + CHECKSUM_LEN..=HEADER_LEN + MAX_BATCH_BYTES + CHECKSUM_LEN).contains(&len) {
                    return Err(());
                }
                frame.resize(len, 0);
                segment.read_exact(&mut frame).map_err(|_| ())?;
                let (batch, _) = LedgerBatch::decode_frame(&frame).map_err(|_| ())?;
                let digest = batch.digest();
                if batch.context != ctx || batch.seq != index as u64 + 1 || batch.seq != expected.seq
                    || batch.prev_hash != previous || digest != expected.digest() {
                    return Err(());
                }
                for reference in batch.deltas.iter().flat_map(|delta| &delta.refs) {
                    let cap = anchor.contexts.get(&reference.context).ok_or(())?.seq;
                    if reference.seq == 0 || reference.seq > cap { return Err(()); }
                    let index = usize::try_from(reference.seq - 1).map_err(|_| ())?;
                    if self.ledger.batches_for(reference.context).get(index).is_none_or(|b| b.digest() != reference.digest) {
                        return Err(());
                    }
                }
                previous = digest;
            }
            if previous != head.digest { return Err(()); }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CallerSurface, SessionCredential};
    use fpline_core::{DeploymentId, Opid};
    use std::io::{Seek, SeekFrom, Write};

    fn setup() -> (ServiceNode, SessionCredential) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("fpline-replay-{}-{now}", std::process::id()));
        let world = WorldId::ShadowOperator { deployment: DeploymentId::new("replay").unwrap(), opid: Opid::new(1).unwrap() };
        let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, world, [91; 32], None).unwrap();
        let roles = [ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite].into_iter().collect();
        let credential = node.sessions_mut().issue("operator", roles, CallerSurface::InteractiveHuman, "fplined", 501);
        (node, credential)
    }

    fn call(node: &mut ServiceNode, credential: &SessionCredential, verb: &str, args: BTreeMap<String, JsonValue>) -> ServiceReply {
        node.dispatch(ServiceRequest { credential: credential.clone(), peer_uid: 501, audience: "fplined".into(),
            verb: verb.into(), args, idempotency_key: None })
    }

    fn ingest(node: &mut ServiceNode, credential: &SessionCredential, amount: &str) -> (String, String, Digest) {
        let out = call(node, credential, "filing.ingest", BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_replay")), ("amount_mantissa".into(), JsonValue::string(amount)),
            ("amount_scale".into(), JsonValue::unsigned(0)),
        ]));
        assert_eq!(out.exit, ExitCode::Ok, "{}", out.human);
        (out.envelope.anchor().unwrap().into(), out.envelope.data()["projection_digest"].as_str().unwrap().into(),
            Digest::parse_hex(out.envelope.data()["cas_blake3"].as_str().unwrap()).unwrap())
    }

    fn verify(node: &mut ServiceNode, credential: &SessionCredential, anchor: &str) -> ServiceReply {
        call(node, credential, VERB, BTreeMap::from([("anchor".into(), JsonValue::string(anchor))]))
    }

    #[test]
    fn historical_replay_uses_only_the_pinned_disk_prefix_and_its_cas() {
        let (mut node, credential) = setup();
        let (first, first_digest, _) = ingest(&mut node, &credential, "17");
        let (second, second_digest, raw) = ingest(&mut node, &credential, "29");
        let query = verify(&mut node, &credential, &second);
        assert_eq!(query.envelope.data()["filing_projection"].as_str(), Some("matched"));
        assert_eq!(query.envelope.data()["projection_digest"].as_str(), Some(second_digest.as_str()));

        let segment = node.ledger.active_segment_path(ContextId::CellFil);
        let original = fs::read(&segment).unwrap();
        let first_length = u32::from_le_bytes(original[..4].try_into().unwrap()) as u64;
        let mut file = fs::OpenOptions::new().write(true).open(&segment).unwrap();
        file.seek(SeekFrom::Start(4 + first_length)).unwrap();
        file.write_all(&u32::MAX.to_le_bytes()).unwrap();
        let earlier = verify(&mut node, &credential, &first);
        assert_eq!(earlier.exit, ExitCode::Ok);
        assert_eq!(earlier.envelope.anchor(), Some(first.as_str()));
        assert_eq!(earlier.envelope.data()["filing_projection"].as_str(), Some("historical_reconstruction"));
        assert_eq!(earlier.envelope.data()["projection_digest"].as_str(), Some(first_digest.as_str()));
        assert_eq!(verify(&mut node, &credential, &second).envelope.refusal().unwrap().code(), 614);
        assert!(node.projection.is_rebuilding());
        fs::write(&segment, &original).unwrap();
        let recovered = verify(&mut node, &credential, &second);
        assert_eq!(recovered.envelope.data()["filing_projection"].as_str(), Some("rebuilt"));
        assert_eq!(node.projection.cut().anchor_id, second);
        assert_eq!(fs::read(&segment).unwrap(), original);

        fs::write(node.cas.root_path(raw), b"damaged").unwrap();
        assert_eq!(verify(&mut node, &credential, &first).exit, ExitCode::Ok);
        assert_eq!(verify(&mut node, &credential, &second).envelope.refusal().unwrap().code(), 614);
        let read = call(&mut node, &credential, "filing.query", BTreeMap::new());
        assert_eq!(read.envelope.refusal().unwrap().code(), 541);
    }

    #[cfg(feature = "projection-fsqlite")]
    #[test]
    fn doctor_gates_stale_rows_and_replay_restores_the_active_sql_backend() {
        let (mut node, credential) = setup();
        let (anchor, expected, _) = ingest(&mut node, &credential, "19");
        node.projection.inject_test_drift_corrupt_account("ff_replay", "changed-account").unwrap();
        let check = node.doctor_projection();
        assert_eq!(check.get("status").and_then(JsonValue::as_str), Some("fail"));
        assert!(node.projection.is_rebuilding());
        let reply = verify(&mut node, &credential, &anchor);
        assert_eq!(reply.envelope.data()["filing_projection"].as_str(), Some("rebuilt"));
        assert_eq!(reply.envelope.data()["projection_digest"].as_str(), Some(expected.as_str()));
        assert_eq!(node.projection.backend_kind().as_str(), "fsqlite");
    }

    #[test]
    fn replay_authenticates_before_anchor_discovery() {
        let (mut node, credential) = setup();
        let (anchor, _, _) = ingest(&mut node, &credential, "11");
        let public = node.sessions_mut().issue("public", [ServiceRoleCap::PublicRead].into_iter().collect(),
            CallerSurface::Agent, "fplined", 501);
        for id in [&*anchor, "anc_8888888888888888"] {
            assert_eq!(verify(&mut node, &public, id).envelope.refusal().unwrap().code(), 306);
        }
        assert_eq!(verify(&mut node, &credential, "anc_8888888888888888").envelope.refusal().unwrap().code(), 201);
    }
}
