//! Verify a retained cut against the physical log, and replay its scalar filing
//! projection from verified CAS inputs. All reads stop at the selected cut.
use super::*;
use fpline_formats::frame::{CHECKSUM_LEN, HEADER_LEN};
use fpline_ledger::{LedgerBatch, MAX_BATCH_BYTES, compute_state_root};
use fpline_projection::ProjectionError;
use fpline_runtime::storage::DurableFs;
use std::io::{Cursor, Read};

const VERB: &str = "replay.verify";

impl ServiceNode {
    pub(super) fn doctor_projection(&mut self) -> JsonValue {
        let cut = self.projection.cut().clone();
        let seq = cut.context_heads.get(ContextId::CellFil.as_str()).copied().unwrap_or(0);
        let retained = self.anchor_at(&cut.anchor_id).is_some_and(|anchor| {
            crate::meas_ep::PROJECTED_CONTEXTS.iter().all(|ctx| {
                let cut_seq = cut.context_heads.get(ctx.as_str()).copied().unwrap_or(0);
                let anc_seq = anchor.contexts.get(ctx).map_or(0, |h| h.seq);
                cut_seq == anc_seq
            })
        });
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
        let lag: u64 = crate::meas_ep::PROJECTED_CONTEXTS
            .iter()
            .map(|ctx| {
                let proj_seq = cut.context_heads.get(ctx.as_str()).copied().unwrap_or(0);
                self.ledger.head(*ctx).seq.saturating_sub(proj_seq)
            })
            .sum();
        let status = if lag == 0 { "pass" } else { "warn" };
        doctor_row(
            "CHK-PROJECTION-01",
            status,
            &format!(
                "anchor={} digest={} filing_hwm={seq} lag={lag} startup={} verified=true",
                cut.anchor_id,
                hex_bytes(&seal[..8]),
                self.projection_warm_status
            ),
            "none",
        )
    }

    pub(crate) fn handle_replay_verify(
        &mut self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        key: Option<&str>,
    ) -> ServiceReply {
        if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(VERB, &error);
        }
        if key.is_some()
            || args.keys().any(|k| {
                !matches!(k.as_str(), "anchor" | "as_of" | "expected_projection_digest")
            })
        {
            return self.reply_refusal_for(
                Some(session),
                None,
                VERB,
                201,
                "InvalidArgument",
                "replay.verify accepts optional --anchor and --expected-projection-digest and takes no idempotency key.",
                ExitCode::Usage,
                vec![],
            );
        }
        let requested_anc = match optional_opt_str_arg(args, "anchor") {
            Ok(Some(s)) if s.trim().is_empty() || anchor_number(s.trim()).is_none() => {
                return self.reply_refusal_for(
                    Some(session),
                    None,
                    VERB,
                    201,
                    "InvalidAnchor",
                    "Supply a canonical retained anchor ID using --anchor.",
                    ExitCode::Usage,
                    vec![],
                );
            }
            Ok(Some(s)) => Some(s.trim().to_owned()),
            Ok(None) => match optional_opt_str_arg(args, "as_of") {
                Ok(Some(s)) if s.trim().is_empty() || anchor_number(s.trim()).is_none() => {
                    return self.reply_refusal_for(
                        Some(session),
                        None,
                        VERB,
                        201,
                        "InvalidAnchor",
                        "Supply a canonical retained anchor ID using --as-of.",
                        ExitCode::Usage,
                        vec![],
                    );
                }
                Ok(o) => o.map(|s| s.trim().to_owned()),
                Err(m) => return self.reply_refusal(VERB, 201, "InvalidAnchor", m, ExitCode::Usage, vec![]),
            },
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidAnchor", m, ExitCode::Usage, vec![]),
        };
        let expected_proj = match optional_opt_str_arg(args, "expected_projection_digest") {
            Ok(Some(s)) => match Digest::parse_hex(s.trim()) {
                Ok(d) => Some(d),
                Err(_) => {
                    return self.reply_refusal(
                        VERB,
                        201,
                        "InvalidDigest",
                        "expected_projection_digest must be 64 lowercase hex chars.",
                        ExitCode::Usage,
                        vec![],
                    );
                }
            },
            Ok(None) => None,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidDigest", m, ExitCode::Usage, vec![]),
        };
        let is_explicit = requested_anc.is_some();
        let id = match requested_anc.or_else(|| self.latest_anchor_id.clone()) {
            Some(id) => id,
            None => {
                return self.reply_refusal_for(
                    Some(session),
                    None,
                    VERB,
                    561,
                    "StaleAnchor",
                    "No retained anchor is available on this service node.",
                    ExitCode::Conflict,
                    vec![],
                );
            }
        };
        let Some(anchor) = self.anchor_at(&id).cloned() else {
            return self.reply_refusal_for(
                Some(session),
                None,
                VERB,
                561,
                "StaleAnchor",
                "The requested anchor is unavailable or retired.",
                ExitCode::Conflict,
                vec![],
            );
        };
        let heads_before = self.ledger.all_heads();
        let live_digest_before = self.projection.canonical_digest().ok();
        let active = self.projection.cut().anchor_id == id;
        let seq = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
        let heads = Self::projected_heads_from_anchor(&anchor);
        let cut = ProjectionCut::from_heads(id.as_str(), heads.clone());

        let (batches_verified, checked_cas) = match self.verify_retained_prefixes(&anchor) {
            Ok(counts) => counts,
            Err(()) => {
                if active {
                    self.projection.begin_rebuild("replay could not verify retained authority or CAS evidence");
                }
                return self.replay_mismatch(session, &cut);
            }
        };
        let witness_deltas = self
            .ledger
            .batches_for(ContextId::CellFil)
            .iter()
            .take_while(|b| b.seq <= seq)
            .flat_map(|b| &b.deltas)
            .filter(|d| d.kind.starts_with("witness."))
            .count() as u64;
        #[cfg(feature = "m0")]
        if witness_deltas > 0
            && self.replay_witness_store(session, VERB, Some(seq)).is_err()
        {
            if active {
                self.projection.begin_rebuild("replay could not verify retained witness store");
            }
            return self.replay_mismatch(session, &cut);
        }
        #[cfg(not(feature = "m0"))]
        if witness_deltas > 0 {
            return self.replay_mismatch(session, &cut);
        }
        let target_dec_seq = anchor.contexts.get(&ContextId::CellDec).map_or(0, |h| h.seq);
        let mut stamp_drafts_verified = 0u64;
        for b in self
            .ledger
            .batches_for(ContextId::CellDec)
            .iter()
            .take_while(|b| b.seq <= target_dec_seq)
        {
            for d in b.deltas.iter().filter(|d| d.kind == "stamp.draft") {
                let Some(root) = d.cas_root else {
                    return self.replay_mismatch(session, &cut);
                };
                let Ok((_, bytes)) = self.cas.get_verified(root) else {
                    return self.replay_mismatch(session, &cut);
                };
                let Ok(JsonValue::Object(m)) = json::parse(&bytes) else {
                    return self.replay_mismatch(session, &cut);
                };
                if m.get("draft_id").and_then(JsonValue::as_str) != Some(d.subject.as_str()) {
                    return self.replay_mismatch(session, &cut);
                }
                match m.get("draft_bytes_cas_root") {
                    None => {}
                    Some(JsonValue::String(br_hex)) => {
                        let Ok(br) = Digest::parse_hex(br_hex) else {
                            return self.replay_mismatch(session, &cut);
                        };
                        let Ok((_, raw_b)) = self.cas.get_verified(br) else {
                            return self.replay_mismatch(session, &cut);
                        };
                        if m.get("canonical_bytes_digest").and_then(JsonValue::as_str)
                            != Some(hash(&raw_b).to_hex().as_str())
                        {
                            return self.replay_mismatch(session, &cut);
                        }
                    }
                    Some(_) => return self.replay_mismatch(session, &cut),
                }
                stamp_drafts_verified += 1;
            }
        }

        let reference = match self.replay_filing_cut(cut.clone()) {
            Ok(store) => store,
            Err(_) => {
                if active {
                    self.projection.begin_rebuild("replay could not rebuild filing projection");
                }
                return self.replay_mismatch(session, &cut);
            }
        };
        let Ok(digest) = reference.canonical_digest() else {
            if active {
                self.projection.begin_rebuild("replay could not compute projection digest");
            }
            return self.replay_mismatch(session, &cut);
        };
        #[cfg(feature = "projection-fsqlite")]
        {
            let Ok(scale) = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE) else {
                return self.replay_mismatch(session, &cut);
            };
            let mut seg = ProjectionStore::open_segments(scale);
            let mut seg_batches = Vec::new();
            for ctx in crate::meas_ep::PROJECTED_CONTEXTS {
                let cap = heads.get(ctx.as_str()).copied().unwrap_or(0);
                for batch in self
                    .ledger
                    .batches_for(ctx)
                    .iter()
                    .take_while(|b| b.seq <= cap)
                {
                    let Ok(pb) = self.project_context_batch(batch) else {
                        return self.replay_mismatch(session, &cut);
                    };
                    seg_batches.push(pb);
                }
            }
            if seg.rebuild_from_log(&seg_batches, cut.clone()).is_err()
                || seg.canonical_digest().ok() != Some(digest)
            {
                if active {
                    self.projection.begin_rebuild("dual-backend projection parity mismatch");
                }
                return self.replay_mismatch(session, &cut);
            }
        }
        if let Some(exp) = expected_proj
            && exp.as_bytes() != &digest
        {
            return self.replay_mismatch(session, &cut);
        }

        let projection_batches_replayed: u64 = crate::meas_ep::PROJECTED_CONTEXTS
            .iter()
            .map(|ctx| {
                let cap = heads.get(ctx.as_str()).copied().unwrap_or(0);
                self.ledger
                    .batches_for(*ctx)
                    .iter()
                    .take_while(|b| b.seq <= cap)
                    .count() as u64
            })
            .sum();

        // A retired serving anchor cannot be recovered. A verified latest cut can
        // replace that gated index without trusting the obsolete projection seal.
        let recover_latest =
            self.projection.is_rebuilding() && self.latest_anchor_id.as_deref() == Some(id.as_str());
        let (status, live_matched) = if active || recover_latest {
            if active && self.projection.sealed_digest().is_some_and(|pin| pin != digest) {
                self.projection.begin_rebuild("replay differs from the original whole-cut seal");
                return self.replay_mismatch(session, &cut);
            }
            if self.projection.check_read_gates(None, false).is_ok()
                && self.projection.sealed_digest() == Some(digest)
                && self.projection.canonical_digest().ok() == Some(digest)
            {
                ("matched", JsonValue::Bool(true))
            } else {
                self.projection.begin_rebuild("restoring disposable index from verified authority");
                if self.restore_served_filing_cut(&cut, digest).is_err() {
                    return self.replay_mismatch(session, &cut);
                }
                ("rebuilt", JsonValue::Bool(true))
            }
        } else if !is_explicit {
            if !self.projection.is_rebuilding() && self.projection.high_water_marks() == heads {
                let mut check_ref = reference;
                let exp_live = check_ref.seal_cut(self.projection.cut().clone());
                match (exp_live, live_digest_before) {
                    (Ok(ed), Some(ld))
                        if ld == ed
                            && self.projection.check_read_gates(None, false).is_ok()
                            && self.projection.sealed_digest() == Some(ed) =>
                    {
                        ("matched", JsonValue::Bool(true))
                    }
                    _ => return self.replay_mismatch(session, &cut),
                }
            } else if !self.projection.is_rebuilding() {
                return self.replay_mismatch(session, &cut);
            } else {
                ("historical_reconstruction", JsonValue::Bool(false))
            }
        } else if !self.projection.is_rebuilding() && self.projection.high_water_marks() == heads {
            // Explicit anchor matches the live projection's exact CELL-FIL high-water mark
            // (e.g. warm restart published a fresh anchor over unchanged ledger heads).
            let mut check_ref = reference;
            let exp_live = check_ref.seal_cut(self.projection.cut().clone());
            match (exp_live, live_digest_before) {
                (Ok(ed), Some(ld))
                    if ld == ed
                        && self.projection.check_read_gates(None, false).is_ok()
                        && self.projection.sealed_digest() == Some(ed) =>
                {
                    ("matched", JsonValue::Bool(true))
                }
                _ => ("historical_reconstruction", JsonValue::Bool(false)),
            }
        } else {
            // Old anchor archives carry ledger roots, not historical projection seals.
            ("historical_reconstruction", JsonValue::Null)
        };
        let digest_hex = hex_bytes(&digest);
        self.reply_ok(
            VERB,
            Some(id.clone()),
            BTreeMap::from([
                ("authority".into(), JsonValue::string("verified")),
                ("filing_projection".into(), JsonValue::string(status)),
                ("projection_digest".into(), JsonValue::string(&digest_hex)),
                ("verified".into(), JsonValue::Bool(true)),
                ("anchor_id".into(), JsonValue::string(&id)),
                ("anchor_digest".into(), JsonValue::string(anchor.digest().to_hex())),
                ("projection_backend".into(), JsonValue::string(self.projection.backend_kind().as_str())),
                ("dual_backend_parity".into(), JsonValue::Bool(cfg!(feature = "projection-fsqlite"))),
                ("contexts_verified".into(), JsonValue::unsigned(ALL_SERVICE_CONTEXTS.len() as u64)),
                ("batches_verified".into(), JsonValue::unsigned(batches_verified)),
                ("cas_objects_verified".into(), JsonValue::unsigned(checked_cas)),
                ("witness_records_verified".into(), JsonValue::unsigned(witness_deltas)),
                ("stamp_drafts_verified".into(), JsonValue::unsigned(stamp_drafts_verified)),
                ("projection_batches_replayed".into(), JsonValue::unsigned(projection_batches_replayed)),
                ("live_projection_matched".into(), live_matched),
                ("live_projection_unchanged".into(), JsonValue::Bool(self.projection.canonical_digest().ok() == live_digest_before)),
                ("authority_unchanged".into(), JsonValue::Bool(self.ledger.all_heads() == heads_before)),
            ]),
            format!("Replayed retained cut {id}."),
        )
    }

    fn replay_mismatch(&self, session: &VerifiedSession, cut: &ProjectionCut) -> ServiceReply {
        let reply = self.reply_refusal_for(Some(session), None, VERB, 614, "ReplayMismatch",
            "The retained cut or its filing projection could not be reproduced.", ExitCode::Verification, vec![]);
        self.filing_reply_at_cut(reply, cut)
    }

    fn restore_served_filing_cut(&mut self, cut: &ProjectionCut, digest: [u8; 32]) -> Result<(), ProjectionError> {
        let seq = cut.context_heads.get(ContextId::CellFil.as_str()).copied().unwrap_or(0);
        let mut candidate = ProjectionStore::open_profile_default(RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE)?, 1)?;
        for ctx in crate::meas_ep::PROJECTED_CONTEXTS {
            let cap = cut.context_heads.get(ctx.as_str()).copied().unwrap_or(0);
            for batch in self.ledger.batches_for(ctx).iter().take_while(|batch| batch.seq <= cap) {
                candidate.apply_batch(&self.project_context_batch(batch)?)?;
            }
        }
        candidate.seal_cut(cut.clone())?;
        candidate.doctor_verify_digest(digest)?;
        self.projection = candidate;
        let proj_dir = self.data_dir.join("projection");
        let _ = self.projection.persist_warm_checkpoint(&proj_dir, "snapshot.fproj");
        if self.ledger.is_degraded(ContextId::CellFil).is_none() {
            self.supervisor.set_projection_ready(seq);
        }
        Ok(())
    }

    fn verify_retained_prefixes(&self, anchor: &Anchor) -> Result<(u64, u64), ()> {
        if !ContextId::M0_CONTEXTS.iter().all(|ctx| anchor.contexts.contains_key(ctx))
            || anchor.contexts.len() != anchor.state_roots.len()
            || fpline_ledger::anchor::commit_record_head(&anchor.contexts) != anchor.commit_record_head {
            return Err(());
        }
        let mut batches_verified = 0u64;
        let mut checked_cas: BTreeSet<Digest> = BTreeSet::new();
        let osfs = OsDurableFs::new();
        for (&ctx, head) in &anchor.contexts {
            let cap = usize::try_from(head.seq).map_err(|_| ())?;
            let prefix = self.ledger.batches_for(ctx).get(..cap).ok_or(())?;
            if anchor.state_roots.get(&ctx) != Some(&compute_state_root(prefix, head.seq)) { return Err(()); }
            if cap == 0 {
                if *head != ContextHead::GENESIS { return Err(()); }
                continue;
            }
            let seg_bytes = osfs.read_bytes(&self.ledger.active_segment_path(ctx)).map_err(|_| ())?;
            let mut segment = Cursor::new(seg_bytes);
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
                batches_verified += 1;
                for root in batch.deltas.iter().filter_map(|delta| delta.cas_root) {
                    if checked_cas.insert(root) && self.cas.get_verified(root).is_err() {
                        return Err(());
                    }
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
        Ok((batches_verified, checked_cas.len() as u64))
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
        assert_eq!(verify(&mut node, &credential, "anc_8888888888888888").envelope.refusal().unwrap().code(), 561);
    }

    #[test]
    fn explicit_same_hwm_anchor_matches_and_rebuild_heals_checkpoint() {
        let (mut node, credential) = setup();
        let (first, first_digest, _) = ingest(&mut node, &credential, "23");
        // Publish a fresh anchor over identical CELL-FIL HWM, then gate and rebuild
        // onto `latest` so `node.projection.cut().anchor_id == latest != first`.
        let latest = node.publish_current_anchor().unwrap();
        assert_ne!(first, latest);
        let snap = node.data_dir.join("projection").join("snapshot.fproj");
        fs::write(&snap, b"corrupt-snapshot").unwrap();
        node.projection.begin_rebuild("test rebuild to latest anchor");
        let healed = verify(&mut node, &credential, &latest);
        assert_eq!(healed.exit, ExitCode::Ok, "{}", healed.human);
        assert_eq!(healed.envelope.data()["filing_projection"].as_str(), Some("rebuilt"));
        assert_eq!(node.projection.cut().anchor_id, latest);
        assert_ne!(fs::read(&snap).unwrap(), b"corrupt-snapshot");

        // Explicit verify on `first` (different anchor ID, identical CELL-FIL HWM)
        // must hit the same-HWM branch and report matched=true with `first_digest`.
        let ok_reply = verify(&mut node, &credential, &first);
        assert_eq!(ok_reply.exit, ExitCode::Ok, "{}", ok_reply.human);
        assert_eq!(ok_reply.envelope.data()["projection_digest"].as_str(), Some(first_digest.as_str()));
        assert_eq!(ok_reply.envelope.data()["filing_projection"].as_str(), Some("matched"));
        assert_eq!(ok_reply.envelope.data()["live_projection_matched"], JsonValue::Bool(true));

        #[cfg(feature = "projection-fsqlite")]
        {
            // Corrupt live projection in-place without gating it first: explicit verify on
            // same-HWM anchor must report live_projection_matched = false (not null/true).
            node.projection.inject_test_drift_corrupt_account("ff_replay", "drifted-account").unwrap();
            let drift_reply = verify(&mut node, &credential, &first);
            assert_eq!(drift_reply.exit, ExitCode::Ok, "{}", drift_reply.human);
            assert_eq!(drift_reply.envelope.data()["filing_projection"].as_str(), Some("historical_reconstruction"));
            assert_eq!(drift_reply.envelope.data()["live_projection_matched"], JsonValue::Bool(false));
        }
    }
}
