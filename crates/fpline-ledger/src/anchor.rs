//! FMT-ANCHOR-1 causal cuts, dangling-reference checker, ADR-LEAD-08 lane-scoped
//! served anchors (N/N-1), snapshot verification, M0 as-of queries (BD-026),
//! and composable log-suffix anchor diffs (BD-027).

use crate::batch::{ContextId, ContextRef, DeltaRecord, LedgerBatch};
use crate::store::{ContextHead, LedgerStore};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{self, Digest, Hasher};
use fpline_formats::CodecError;
use fpline_formats::frame::{self, VersionPolicy};
use fpline_formats::json::{self, Value as JsonValue};
use fpline_time::{
    CutMembership, DecisionTimeFilter, EffectiveTimeFilter, Instant, LegalTime, QuadTemporalStamp,
    TimeEvidence, TimeSource,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const FMT_ANCHOR_KIND: u16 = 0xA10C;
pub const ANCHOR_VERSION_POLICY: VersionPolicy = match VersionPolicy::new(1, 2) {
    Ok(p) => p,
    Err(_) => panic!("valid anchor policy"),
};

/// Full authoritative `FMT-ANCHOR-1` causal cut stored in Trench (§39.8, BD-026).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Anchor {
    pub anchor_id: String,
    pub contexts: BTreeMap<ContextId, ContextHead>,
    pub commit_record_head: Digest,
    pub state_roots: BTreeMap<ContextId, Digest>,
    pub registry_epoch: u64,
    pub schema_epoch: u64,
    pub policy_epoch: u64,
    pub tz_snapshot: Digest,
    pub stack_lock_digest: Digest,
    pub code_rev: String,
    pub record_time: TimeEvidence,
}

impl Anchor {
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut s = format!(
            "fpline.anchor/1\nid={}\ncommit_head={}\nreg_epoch={}\nschema_epoch={}\npolicy_epoch={}\ntz={}\nstack_lock={}\ncode_rev={}\nrecord_time={}:{}\n",
            self.anchor_id,
            self.commit_record_head.to_hex(),
            self.registry_epoch,
            self.schema_epoch,
            self.policy_epoch,
            self.tz_snapshot.to_hex(),
            self.stack_lock_digest.to_hex(),
            self.code_rev,
            self.record_time.observed_at().unix_seconds(),
            self.record_time.offset_bound()
        );
        for (ctx, head) in &self.contexts {
            s.push_str(&format!(
                "ctx:{}={}:{}\n",
                ctx.as_str(),
                head.seq,
                head.digest.to_hex()
            ));
        }
        for (ctx, root) in &self.state_roots {
            s.push_str(&format!("root:{}={}\n", ctx.as_str(), root.to_hex()));
        }
        s.into_bytes()
    }

    pub fn digest(&self) -> Digest {
        hash::hash(&self.canonical_bytes())
    }

    pub fn cut_membership(&self, context: ContextId, seq: u64) -> CutMembership {
        match self.contexts.get(&context) {
            Some(head) if seq > 0 && seq <= head.seq => CutMembership::Included,
            _ => CutMembership::Excluded,
        }
    }
}

impl ClassifiedOutput for Anchor {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Rendered per-context entry inside a lane-scoped `ServedAnchor` (ADR-LEAD-08).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ServedContextHead {
    /// Context readable in full by the caller's lane: clear `(seq, digest)`.
    Clear(ContextHead),
    /// Shared context (`CELL-QUAR`, `CELL-AUD`): opaque per-lane commitment hiding `seq`.
    OpaqueCommitment(Digest),
}

impl ClassifiedOutput for ServedContextHead {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Lane-scoped served anchor rendered in envelopes (ADR-LEAD-08, N & N-1 codecs).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServedAnchor {
    pub anchor_id: String,
    pub lane: String,
    pub contexts: BTreeMap<ContextId, ServedContextHead>,
    pub anchor_digest: Digest,
    pub policy_epoch: u64,
}

impl ServedAnchor {
    /// Render a lane-scoped served view of `anchor` for `lane` and `readable_contexts`.
    /// Shared contexts (`CELL-QUAR`, `CELL-AUD`) ALWAYS render an opaque keyed commitment
    /// that binds the true head without revealing `seq`.
    pub fn from_anchor(
        anchor: &Anchor,
        lane: &str,
        readable_contexts: &BTreeSet<ContextId>,
        commitment_key: &[u8; 32],
    ) -> Self {
        let mut contexts = BTreeMap::new();
        for (&ctx, &head) in &anchor.contexts {
            if ctx.is_lane_shared() || !readable_contexts.contains(&ctx) {
                let mut input = Vec::new();
                input.extend_from_slice(lane.as_bytes());
                input.push(0);
                input.push(ctx.code());
                input.extend_from_slice(&head.seq.to_le_bytes());
                input.extend_from_slice(head.digest.as_bytes());
                let commitment = hash::keyed_hash(commitment_key, &input);
                contexts.insert(ctx, ServedContextHead::OpaqueCommitment(commitment));
            } else {
                contexts.insert(ctx, ServedContextHead::Clear(head));
            }
        }
        Self {
            anchor_id: anchor.anchor_id.clone(),
            lane: lane.to_owned(),
            contexts,
            anchor_digest: anchor.digest(),
            policy_epoch: anchor.policy_epoch,
        }
    }

    pub fn encode_frame(&self, version: u16) -> Result<Vec<u8>, CodecError> {
        ANCHOR_VERSION_POLICY.check(version)?;
        let mut body = Vec::new();
        write_str(&mut body, &self.anchor_id);
        write_str(&mut body, &self.lane);
        body.extend_from_slice(self.anchor_digest.as_bytes());
        if version >= 2 {
            body.extend_from_slice(&self.policy_epoch.to_le_bytes());
        }
        body.extend_from_slice(&(self.contexts.len() as u32).to_le_bytes());
        for (&ctx, entry) in &self.contexts {
            body.push(ctx.code());
            match entry {
                ServedContextHead::Clear(h) => {
                    body.push(1);
                    body.extend_from_slice(&h.seq.to_le_bytes());
                    body.extend_from_slice(h.digest.as_bytes());
                }
                ServedContextHead::OpaqueCommitment(c) => {
                    body.push(2);
                    body.extend_from_slice(c.as_bytes());
                }
            }
        }
        frame::encode(FMT_ANCHOR_KIND, version, &body, 1024 * 1024)
    }

    pub fn decode_frame(bytes: &[u8]) -> Result<(Self, u16), CodecError> {
        let f = frame::decode(bytes, FMT_ANCHOR_KIND, ANCHOR_VERSION_POLICY, 1024 * 1024)?;
        let mut cursor = 0usize;
        let anchor_id = read_str(f.body, &mut cursor)?;
        let lane = read_str(f.body, &mut cursor)?;
        let anchor_digest = Digest::from_bytes(read_array::<32>(f.body, &mut cursor)?);
        let policy_epoch = if f.version >= 2 {
            u64::from_le_bytes(read_array::<8>(f.body, &mut cursor)?)
        } else {
            0
        };
        let count = u32::from_le_bytes(read_array::<4>(f.body, &mut cursor)?) as usize;
        if count > 16 {
            return Err(CodecError::InvalidField("served_anchor.count"));
        }
        let mut contexts = BTreeMap::new();
        for _ in 0..count {
            let ctx = ContextId::from_code(read_u8(f.body, &mut cursor)?)
                .ok_or(CodecError::InvalidField("served_anchor.context"))?;
            let entry = match read_u8(f.body, &mut cursor)? {
                1 => {
                    let seq = u64::from_le_bytes(read_array::<8>(f.body, &mut cursor)?);
                    let digest = Digest::from_bytes(read_array::<32>(f.body, &mut cursor)?);
                    ServedContextHead::Clear(ContextHead { seq, digest })
                }
                2 => {
                    let c = Digest::from_bytes(read_array::<32>(f.body, &mut cursor)?);
                    ServedContextHead::OpaqueCommitment(c)
                }
                _ => return Err(CodecError::InvalidField("served_anchor.entry")),
            };
            if contexts.insert(ctx, entry).is_some() {
                return Err(CodecError::NonCanonical("duplicate context in served anchor"));
            }
        }
        if cursor != f.body.len() {
            return Err(CodecError::TrailingBytes);
        }
        Ok((
            Self {
                anchor_id,
                lane,
                contexts,
                anchor_digest,
                policy_epoch,
            },
            f.version,
        ))
    }
}

impl ClassifiedOutput for ServedAnchor {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Error returned when anchor publication or snapshot verification fails.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AnchorError {
    DanglingReference {
        from_context: ContextId,
        from_seq: u64,
        missing: ContextRef,
    },
    IncompleteCrossContextCommit {
        tx_id: String,
    },
    AvailabilityLookahead {
        code: u16,
        detail: String,
    },
    SnapshotStateRootMismatch {
        context: ContextId,
        expected: Digest,
        observed: Digest,
    },
}

impl fmt::Display for AnchorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DanglingReference {
                from_context,
                from_seq,
                missing,
            } => write!(
                f,
                "anchor publication refused: {from_context} seq {from_seq} references dangling ({}, seq {}, {})",
                missing.context, missing.seq, missing.digest
            ),
            Self::IncompleteCrossContextCommit { tx_id } => write!(
                f,
                "anchor publication refused: incomplete cross-context commit `{tx_id}`"
            ),
            Self::AvailabilityLookahead { code, detail } => {
                write!(f, "FPLINE-REF-{code} (AvailabilityLookahead): {detail}")
            }
            Self::SnapshotStateRootMismatch {
                context,
                expected,
                observed,
            } => write!(
                f,
                "snapshot root mismatch on {context}: expected {expected}, observed {observed}"
            ),
        }
    }
}

impl std::error::Error for AnchorError {}

/// The same prefix commitment is used at publication and when checking a
/// sequence of historical cuts during recovery.
pub(crate) struct StateRoot(Hasher);

impl StateRoot {
    pub(crate) fn new() -> Self {
        let mut h = Hasher::new();
        h.update(b"fpline.state_root.v1\0");
        Self(h)
    }

    pub(crate) fn append(&mut self, batch: &LedgerBatch) -> ContextHead {
        let head = ContextHead { seq: batch.seq, digest: batch.digest() };
        self.0.update(&head.seq.to_le_bytes());
        self.0.update(head.digest.as_bytes());
        head
    }

    pub(crate) fn digest(&self) -> Digest {
        self.0.finalize()
    }
}

/// Compute deterministic state root for a context up to `max_seq`.
pub fn compute_state_root(batches: &[LedgerBatch], max_seq: u64) -> Digest {
    let mut root = StateRoot::new();
    for batch in batches.iter().filter(|b| b.seq <= max_seq) {
        root.append(batch);
    }
    root.digest()
}

/// Reproduce the canonical whole-cut commitment from its ordered context heads.
pub fn commit_record_head(contexts: &BTreeMap<ContextId, ContextHead>) -> Digest {
    let mut h = Hasher::new();
    h.update(b"fpline.anchor.commit_head.v1\0");
    for (&ctx, head) in contexts {
        h.update(&[ctx.code()]);
        h.update(&head.seq.to_le_bytes());
        h.update(head.digest.as_bytes());
    }
    h.finalize()
}

/// Publish an `FMT-ANCHOR-1` cut from the current committed heads of `store` after
/// verifying zero dangling cross-context references.
#[allow(clippy::too_many_arguments)]
pub fn publish_anchor(
    store: &LedgerStore,
    anchor_id: impl Into<String>,
    registry_epoch: u64,
    schema_epoch: u64,
    policy_epoch: u64,
    tz_snapshot: Digest,
    stack_lock_digest: Digest,
    code_rev: impl Into<String>,
    record_time: TimeEvidence,
) -> Result<Anchor, AnchorError> {
    let contexts = store.all_heads();

    // Build lookup of every `(context, seq) -> digest` included in the cut.
    let mut included: BTreeMap<(ContextId, u64), Digest> = BTreeMap::new();
    let mut state_roots = BTreeMap::new();

    for (&ctx, &head) in &contexts {
        let batches = store.batches_for(ctx);
        for b in batches.iter().filter(|b| b.seq <= head.seq) {
            included.insert((ctx, b.seq), b.digest());
        }
        let root = compute_state_root(batches, head.seq);
        state_roots.insert(ctx, root);
    }

    // Dangling-reference checker across every delta in the cut.
    for (&ctx, &head) in &contexts {
        for b in store.batches_for(ctx).iter().filter(|b| b.seq <= head.seq) {
            for d in &b.deltas {
                for r in &d.refs {
                    let ok = included
                        .get(&(r.context, r.seq))
                        .is_some_and(|&dig| dig == r.digest);
                    if !ok {
                        return Err(AnchorError::DanglingReference {
                            from_context: ctx,
                            from_seq: b.seq,
                            missing: *r,
                        });
                    }
                }
            }
        }
    }

    Ok(Anchor {
        anchor_id: anchor_id.into(),
        commit_record_head: commit_record_head(&contexts),
        contexts,
        state_roots,
        registry_epoch,
        schema_epoch,
        policy_epoch,
        tz_snapshot,
        stack_lock_digest,
        code_rev: code_rev.into(),
        record_time,
    })
}

/// Snapshot restore outcome: either snapshot + log suffix matched `anchor.state_roots`,
/// or a root mismatch discarded the snapshot and rebuilt cleanly from genesis.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SnapshotRestoreResult {
    pub used_snapshot: bool,
    pub discarded_mismatched_snapshot: bool,
    pub verified_state_roots: BTreeMap<ContextId, Digest>,
}

impl ClassifiedOutput for SnapshotRestoreResult {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Verify snapshot state roots against `anchor`; if mismatched, discard the snapshot
/// and replay deterministically from genesis (§39.8, BD-026 AC3).
pub fn restore_snapshot_or_genesis(
    store: &LedgerStore,
    anchor: &Anchor,
    snapshot_roots: &BTreeMap<ContextId, Digest>,
    snapshot_anchor_heads: &BTreeMap<ContextId, ContextHead>,
) -> SnapshotRestoreResult {
    // Check if snapshot roots match computed roots and batch digests at snapshot heads,
    // cover every supplied snapshot root, and never exceed the target anchor cut.
    let mut snapshot_valid = !snapshot_anchor_heads.is_empty()
        && snapshot_roots.len() == snapshot_anchor_heads.len()
        && snapshot_roots
            .keys()
            .all(|ctx| snapshot_anchor_heads.contains_key(ctx));
    if snapshot_valid {
        for (&ctx, &snap_head) in snapshot_anchor_heads {
            let anchor_seq = anchor.contexts.get(&ctx).map_or(0, |h| h.seq);
            if snap_head.seq > anchor_seq {
                snapshot_valid = false;
                break;
            }
            let expected_digest = if snap_head.seq == 0 {
                Digest::from_bytes([0u8; 32])
            } else {
                match store
                    .batches_for(ctx)
                    .iter()
                    .find(|b| b.seq == snap_head.seq)
                {
                    Some(b) => b.digest(),
                    None => {
                        snapshot_valid = false;
                        break;
                    }
                }
            };
            if snap_head.digest != expected_digest {
                snapshot_valid = false;
                break;
            }
            let computed_snap = compute_state_root(store.batches_for(ctx), snap_head.seq);
            if snapshot_roots.get(&ctx) != Some(&computed_snap) {
                snapshot_valid = false;
                break;
            }
        }
    }

    // Recompute exact state roots at `anchor` from genesis (always authoritative).
    let mut verified_state_roots = BTreeMap::new();
    for (&ctx, &head) in &anchor.contexts {
        verified_state_roots.insert(ctx, compute_state_root(store.batches_for(ctx), head.seq));
    }

    let roots_match_anchor = verified_state_roots == anchor.state_roots;
    let used_snapshot = snapshot_valid && roots_match_anchor;
    SnapshotRestoreResult {
        used_snapshot,
        discarded_mismatched_snapshot: !snapshot_valid,
        verified_state_roots,
    }
}

/// Record stamped with quad-temporal evidence for BD-026 as-of filtering.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StampedRecord<T> {
    pub context: ContextId,
    pub seq: u64,
    pub stamp: QuadTemporalStamp,
    pub value: T,
}

/// `as_of_decision` query (G-TIME, D-26): returns ONLY records inside the anchor cut whose
/// `record_time` is <= anchor cut AND whose `availability_time` is supported and <= `decided_at`.
/// Zero lookahead: records with `Unknown` availability or later publication are excluded.
pub fn query_as_of_decision<'a, T>(
    anchor: &Anchor,
    decided_at: Instant,
    records: &'a [StampedRecord<T>],
) -> Vec<&'a StampedRecord<T>> {
    let filter = DecisionTimeFilter::new(decided_at);
    let anchor_rec_time = anchor.record_time.observed_at();
    records
        .iter()
        .filter(|r| {
            let mem = anchor.cut_membership(r.context, r.seq);
            r.stamp.record_time().observed_at() <= anchor_rec_time
                && filter.allows(&r.stamp, mem)
        })
        .collect()
}

/// Legal-time `as_of_effective` query: returns records inside the cut that were published
/// by `known_at` and legally effective at `effective_at`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalStampedRecord<T> {
    pub context: ContextId,
    pub seq: u64,
    pub legal_time: LegalTime,
    pub value: T,
}

pub fn query_as_of_effective<'a, T>(
    anchor: &Anchor,
    effective_at: Instant,
    known_at: Instant,
    records: &'a [LegalStampedRecord<T>],
) -> Vec<&'a LegalStampedRecord<T>> {
    let filter = EffectiveTimeFilter::new(effective_at, known_at);
    records
        .iter()
        .filter(|r| filter.allows(&r.legal_time, anchor.cut_membership(r.context, r.seq)))
        .collect()
}

/// One change item produced by `anchor_diff` (BD-027, IW-05), computed directly from
/// the authoritative log suffix `(from_anchor, to_anchor]`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiffEntry {
    pub context: ContextId,
    pub seq: u64,
    pub batch_id: String,
    pub delta: DeltaRecord,
}

impl ClassifiedOutput for DiffEntry {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Composable log-suffix diff between two anchors (BD-027).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnchorDiff {
    pub from_anchor_id: String,
    pub to_anchor_id: String,
    pub entries: Vec<DiffEntry>,
}

impl AnchorDiff {
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut s = format!(
            "fpline.anchor_diff/1\nfrom={}\nto={}\n",
            self.from_anchor_id, self.to_anchor_id
        );
        for e in &self.entries {
            s.push_str(&format!(
                "{}|{}|{}|{}|{}|{}\n",
                e.context.as_str(),
                e.seq,
                e.batch_id,
                e.delta.subject,
                e.delta.kind,
                hash::hash(&e.delta.payload).to_hex()
            ));
        }
        s.into_bytes()
    }

    pub fn digest(&self) -> Digest {
        hash::hash(&self.canonical_bytes())
    }

    /// Compose `diff(A, B)` followed by `diff(B, C)` -> canonically ordered entry sequence identical to `diff(A, C)`.
    pub fn compose(&self, next: &Self) -> Option<Self> {
        if self.to_anchor_id != next.from_anchor_id {
            return None;
        }
        let mut entries = self.entries.clone();
        entries.extend(next.entries.iter().cloned());
        entries.sort_by_key(|e| (e.context, e.seq));
        Some(Self {
            from_anchor_id: self.from_anchor_id.clone(),
            to_anchor_id: next.to_anchor_id.clone(),
            entries,
        })
    }
}

impl ClassifiedOutput for AnchorDiff {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Compute `fpline anchor diff --from <from> --to <to> [--subject] [--kind]` directly
/// from the authoritative log suffix, never from projections (BD-027, IW-05).
pub fn anchor_diff(
    store: &LedgerStore,
    from: &Anchor,
    to: &Anchor,
    subject_filter: Option<&str>,
    kind_filter: Option<&str>,
    visible_lane: Option<&str>,
) -> AnchorDiff {
    let mut entries = Vec::new();
    for (&ctx, &to_head) in &to.contexts {
        let from_seq = from.contexts.get(&ctx).map_or(0, |h| h.seq);
        if to_head.seq <= from_seq {
            continue;
        }
        for b in store
            .batches_for(ctx)
            .iter()
            .filter(|b| b.seq > from_seq && b.seq <= to_head.seq)
        {
            for d in &b.deltas {
                if subject_filter.is_some_and(|s| d.subject != s) {
                    continue;
                }
                if kind_filter.is_some_and(|k| d.kind != k) {
                    continue;
                }
                if let Some(lane) = visible_lane {
                    // Confidentiality invariant (INV-RB-09, ADR-LEAD-08):
                    // - Public callers ONLY ever observe `d.lane == "public"` across ALL contexts.
                    // - Lane-shared contexts (`CELL-QUAR`, `CELL-AUD`) strictly isolate every lane.
                    // - Non-public callers on non-lane-shared contexts observe `"public"` and their own lane,
                    //   never another private lane's deltas.
                    if d.lane != lane && (lane == "public" || ctx.is_lane_shared() || d.lane != "public") {
                        continue;
                    }
                }
                entries.push(DiffEntry {
                    context: ctx,
                    seq: b.seq,
                    batch_id: b.batch_id.clone(),
                    delta: d.clone(),
                });
            }
        }
    }
    AnchorDiff {
        from_anchor_id: from.anchor_id.clone(),
        to_anchor_id: to.anchor_id.clone(),
        entries,
    }
}

fn read_u8(buf: &[u8], cursor: &mut usize) -> Result<u8, CodecError> {
    let Some(&b) = buf.get(*cursor) else {
        return Err(CodecError::Truncated {
            needed: *cursor + 1,
            available: buf.len(),
        });
    };
    *cursor += 1;
    Ok(b)
}

fn read_array<const N: usize>(buf: &[u8], cursor: &mut usize) -> Result<[u8; N], CodecError> {
    let end = cursor.saturating_add(N);
    if end > buf.len() {
        return Err(CodecError::Truncated {
            needed: end,
            available: buf.len(),
        });
    }
    let mut out = [0u8; N];
    out.copy_from_slice(&buf[*cursor..end]);
    *cursor = end;
    Ok(out)
}

fn write_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn read_str(buf: &[u8], cursor: &mut usize) -> Result<String, CodecError> {
    let len = u32::from_le_bytes(read_array::<4>(buf, cursor)?) as usize;
    let end = cursor.saturating_add(len);
    if end > buf.len() {
        return Err(CodecError::Truncated {
            needed: end,
            available: buf.len(),
        });
    }
    let s = std::str::from_utf8(&buf[*cursor..end])
        .map_err(|_| CodecError::InvalidUtf8)?
        .to_owned();
    *cursor = end;
    Ok(s)
}

/// Parse a canonical 16-digit zero-padded anchor identifier (`anc_0000000000000001`).
pub fn anchor_number(id: &str) -> Option<u64> {
    let counter = id.strip_prefix("anc_")?.parse().ok()?;
    (id == format!("anc_{counter:016}")).then_some(counter)
}

/// Encode a durable `fpline.service.anchor/1` JSON archive envelope with canonical
/// sorted-key `body` and matching `body_blake3` digest.
pub fn encode_stored_anchor_json(
    anchor: &Anchor,
    observed_at: i64,
    world_str: &str,
) -> Result<Vec<u8>, String> {
    let contexts: Vec<(String, JsonValue)> = anchor
        .contexts
        .iter()
        .map(|(&context, head)| {
            let root = anchor
                .state_roots
                .get(&context)
                .ok_or_else(|| format!("missing state_root for {}", context.as_str()))?;
            Ok((
                context.as_str().to_owned(),
                JsonValue::Array(vec![
                    JsonValue::unsigned(head.seq),
                    JsonValue::string(head.digest.to_hex()),
                    JsonValue::string(root.to_hex()),
                ]),
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let time_source = match anchor.record_time.source() {
        TimeSource::Gnss => "gnss",
        TimeSource::Ntp => "ntp",
        TimeSource::DeviceRtc => "device-rtc",
        TimeSource::Filing => "filing",
        TimeSource::Manual => "manual",
    };
    let body = JsonValue::Object(vec![
        ("code_rev".into(), JsonValue::string(&anchor.code_rev)),
        ("commit_head".into(), JsonValue::string(anchor.commit_record_head.to_hex())),
        ("contexts".into(), JsonValue::Object(contexts)),
        ("id".into(), JsonValue::string(&anchor.anchor_id)),
        ("observed_at".into(), JsonValue::Number(observed_at.to_string())),
        ("policy_epoch".into(), JsonValue::unsigned(anchor.policy_epoch)),
        ("record_bound".into(), JsonValue::unsigned(anchor.record_time.offset_bound())),
        ("record_source".into(), JsonValue::string(time_source)),
        (
            "record_time".into(),
            JsonValue::Number(anchor.record_time.observed_at().unix_seconds().to_string()),
        ),
        ("registry_epoch".into(), JsonValue::unsigned(anchor.registry_epoch)),
        ("schema".into(), JsonValue::string("fpline.service.anchor/1")),
        ("schema_epoch".into(), JsonValue::unsigned(anchor.schema_epoch)),
        ("stack_lock".into(), JsonValue::string(anchor.stack_lock_digest.to_hex())),
        ("tz_snapshot".into(), JsonValue::string(anchor.tz_snapshot.to_hex())),
        ("world".into(), JsonValue::string(world_str)),
    ]);
    let body_bytes = json::encode_sorted(&body).map_err(|e| format!("encode anchor body: {e}"))?;
    let outer = JsonValue::Object(vec![
        ("body".into(), body),
        ("body_blake3".into(), JsonValue::string(hash::hash(&body_bytes).to_hex())),
    ]);
    json::encode_sorted(&outer).map_err(|e| format!("encode anchor archive: {e}"))
}

/// Decode and integrity-verify a durable `fpline.service.anchor/1` JSON archive envelope.
pub fn decode_stored_anchor_json(
    bytes: &[u8],
    expected_id: &str,
    expected_world: &str,
) -> Option<(i64, Anchor)> {
    let record = json::parse(bytes).ok()?;
    let body = record.get("body")?;
    let text = |key: &str| body.get(key)?.as_str();
    let unsigned = |key: &str| match body.get(key)? {
        JsonValue::Number(s) => s.parse::<u64>().ok(),
        _ => None,
    };
    let seconds = |key: &str| match body.get(key)? {
        JsonValue::Number(value) => value.parse::<i64>().ok(),
        _ => None,
    };
    let digest = |key: &str| Digest::parse_hex(text(key)?).ok();
    if text("schema")? != "fpline.service.anchor/1"
        || text("world")? != expected_world
        || text("id")? != expected_id
        || record.get("body_blake3")?.as_str()?
            != hash::hash(&json::encode_sorted(body).ok()?).to_hex()
    {
        return None;
    }
    let JsonValue::Object(rows) = body.get("contexts")? else {
        return None;
    };
    if rows.is_empty() {
        return None;
    }
    let mut contexts = BTreeMap::new();
    let mut state_roots = BTreeMap::new();
    for (label, value) in rows {
        let context = ContextId::parse(label)?;
        let JsonValue::Array(fields) = value else {
            return None;
        };
        let [seq, head, root] = fields.as_slice() else {
            return None;
        };
        let JsonValue::Number(seq_s) = seq else {
            return None;
        };
        contexts.insert(
            context,
            ContextHead {
                seq: seq_s.parse::<u64>().ok()?,
                digest: Digest::parse_hex(head.as_str()?).ok()?,
            },
        );
        state_roots.insert(context, Digest::parse_hex(root.as_str()?).ok()?);
    }
    let source = match text("record_source")? {
        "gnss" => TimeSource::Gnss,
        "ntp" => TimeSource::Ntp,
        "device-rtc" => TimeSource::DeviceRtc,
        "filing" => TimeSource::Filing,
        "manual" => TimeSource::Manual,
        _ => return None,
    };
    let record_time = TimeEvidence::new(
        source,
        Instant::from_unix_seconds(seconds("record_time")?),
        Some(unsigned("record_bound")?),
    )
    .ok()?;
    Some((
        seconds("observed_at")?,
        Anchor {
            anchor_id: expected_id.into(),
            contexts,
            state_roots,
            record_time,
            commit_record_head: digest("commit_head")?,
            registry_epoch: unsigned("registry_epoch")?,
            schema_epoch: unsigned("schema_epoch")?,
            policy_epoch: unsigned("policy_epoch")?,
            tz_snapshot: digest("tz_snapshot")?,
            stack_lock_digest: digest("stack_lock")?,
            code_rev: text("code_rev")?.into(),
        },
    ))
}

#[cfg(test)]
mod stored_anchor_tests {
    use super::*;

    #[test]
    fn stored_anchor_json_roundtrip_and_tamper_rejection() {
        assert_eq!(anchor_number("anc_0000000000000007"), Some(7));
        assert_eq!(anchor_number("anc_7"), None);
        let mut contexts = BTreeMap::new();
        let mut state_roots = BTreeMap::new();
        contexts.insert(
            ContextId::CellFil,
            ContextHead {
                seq: 3,
                digest: hash::hash(b"head-fil"),
            },
        );
        state_roots.insert(ContextId::CellFil, hash::hash(b"root-fil"));
        let anchor = Anchor {
            anchor_id: "anc_0000000000000007".into(),
            contexts,
            state_roots,
            commit_record_head: hash::hash(b"commit"),
            registry_epoch: 1,
            schema_epoch: 2,
            policy_epoch: 3,
            tz_snapshot: hash::hash(b"tz"),
            stack_lock_digest: hash::hash(b"lock"),
            code_rev: "rev-test".into(),
            record_time: TimeEvidence::new(TimeSource::Ntp, Instant::from_unix_seconds(1_750_000_000), Some(1)).unwrap(),
        };
        let bytes = encode_stored_anchor_json(&anchor, 1_750_000_001, "live:prod").unwrap();
        let (obs, decoded) = decode_stored_anchor_json(&bytes, "anc_0000000000000007", "live:prod").unwrap();
        assert_eq!(obs, 1_750_000_001);
        assert_eq!(decoded, anchor);
        assert!(decode_stored_anchor_json(&bytes, "anc_0000000000000007", "sim:other").is_none());
        let mut tampered = bytes.clone();
        if let Some(pos) = tampered.windows(8).position(|w| w == b"rev-test") {
            tampered[pos] = b'x';
        }
        assert!(decode_stored_anchor_json(&tampered, "anc_0000000000000007", "live:prod").is_none());
    }
}
