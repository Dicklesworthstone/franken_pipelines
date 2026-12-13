//! Evidence Recovery Bundle (`FMT-ERB-1`, `erb_`) wire codec & replay-class evaluator (`BD-308`, `§39.13`).
//!
//! Defines the sealed closure manifest binding a candidate anchor to all Durable ledger segments,
//! CAS object roots, external receipts, registry epochs, mandatory absence list, monotone
//! confidentiality lane join (`INV-OT-04`, `D-05`), and optional blinding-vault custody.
//! Supports `FPLN` framed binary encoding with N (`v2`) and N-1 (`v1`) live reader policy,
//! canonical digesting, honest per-class status (`met`, `partial` with named missing items,
//! `not_met`), separate failure-domain verification, and genesis-rebuild enforcement (`§39.5`).

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{Hasher, hash};

use crate::frame::{self, VersionPolicy};
use crate::{CodecError, canonical_set};

/// Unique `FPLN` binary frame kind for `FMT-ERB-1`.
pub const FMT_ERB_KIND: u16 = 0xE2B1;
/// Current `FMT-ERB-1` wire version (`N = 2` so both `v1` (N-1) and `v2` (N) live readers decode).
pub const ERB_CURRENT_VERSION: u16 = 2;
/// Canonical projection digest at the original cut. Only a genesis rebuild
/// can supply the observation for this receipt (§39.5).
pub const PROJECTION_DIGEST_RECEIPT: &str = "projection:genesis:v1";
/// Exact franken-stack.lock bytes archived for this anchor. Older bundles
/// retain the digest alone and have no such receipt.
pub const STACK_LOCK_RECEIPT: &str = "ops:franken-stack.lock";
pub const ANCHOR_RECEIPT: &str = "ops:sealed_anchor";
/// M0 has one zone. The suffix preserves the historical release and the
/// receipt digest pins raw TZif bytes, distinct from the anchor snapshot.
pub const TZIF_RECEIPT_PREFIX: &str = "tzif:America/Chicago:";
pub const TZ_SNAPSHOT: &str = "ops:tz_snapshot";
/// Maximum bounded wire body size (8 MiB).
pub const MAX_ERB_BODY_BYTES: usize = 8 * 1024 * 1024;
/// Maximum entries in any single ERB collection (prevents DoS on malformed length prefixes).
pub const MAX_ERB_ENTRIES: usize = 65_536;
/// Live version policy (`first = 1`, `current = 2` -> accepts v1 and v2; rejects v0 and v3+).
pub const ERB_VERSION_POLICY: VersionPolicy = match VersionPolicy::new(1, ERB_CURRENT_VERSION) {
    Ok(p) => p,
    Err(_) => unreachable!(),
};

/// Four replay classes defined in `§39.13` (`BD-308` M0 qualifies `Integrity` and `Decode`;
/// `Reproduce` and `Reexecute` are declared and qualified at M1 by `BD-241`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ReplayClass {
    Integrity,
    Decode,
    Reproduce,
    Reexecute,
}

impl ReplayClass {
    pub const ALL: [Self; 4] = [Self::Integrity, Self::Decode, Self::Reproduce, Self::Reexecute];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Integrity => "integrity",
            Self::Decode => "decode",
            Self::Reproduce => "reproduce",
            Self::Reexecute => "reexecute",
        }
    }

    #[must_use]
    pub const fn wire_tag(self) -> u8 {
        match self {
            Self::Integrity => 1,
            Self::Decode => 2,
            Self::Reproduce => 3,
            Self::Reexecute => 4,
        }
    }

    pub fn from_wire_tag(tag: u8) -> Result<Self, CodecError> {
        match tag {
            1 => Ok(Self::Integrity),
            2 => Ok(Self::Decode),
            3 => Ok(Self::Reproduce),
            4 => Ok(Self::Reexecute),
            _ => Err(CodecError::InvalidField("replay_class")),
        }
    }
}

/// Honest per-class recovery status (`§39.13` / `BD-308`): never a bare "restored".
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReplayClassStatus {
    Met,
    Partial { missing: Vec<String> },
    NotMet { reason: String },
}

impl ReplayClassStatus {
    #[must_use]
    pub const fn tag(&self) -> &'static str {
        match self {
            Self::Met => "met",
            Self::Partial { .. } => "partial",
            Self::NotMet { .. } => "not_met",
        }
    }
}

/// Sealed ledger segment entry pinned inside an `EvidenceRecoveryBundle`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BundleSegmentEntry {
    pub context: String,
    pub seq: u64,
    /// Version of the first frame. Later batches and the footer may differ.
    pub format_version: u16,
    pub digest: [u8; 32],
    pub byte_len: u64,
    /// Confidentiality restriction tags on this segment (empty set = public; monotone join per `INV-OT-04`).
    pub lanes: BTreeSet<String>,
}

/// Content-addressed object root pinned inside an `EvidenceRecoveryBundle`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BundleCasEntry {
    pub root_digest: [u8; 32],
    pub byte_len: u64,
    /// Confidentiality restriction tags on this CAS object (empty set = public; monotone join per `INV-OT-04`).
    pub lanes: BTreeSet<String>,
}

/// External receipt entry (RFC 3161 / transparency log / anchor receipt) pinned in the bundle.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BundleExternalReceipt {
    pub receipt_id: String,
    pub digest: [u8; 32],
}

/// Mandatory absence-list entry naming any reachable object the bundle cannot hold (`§39.13`, `BD-308`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BundleAbsenceEntry {
    pub object_ref: String,
    pub reason: String,
}

/// Complete `FMT-ERB-1` Evidence Recovery Bundle (`erb_...`, `BD-308`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvidenceRecoveryBundle {
    pub anchor_id: String,
    pub anchor_digest: [u8; 32],
    pub world_id: String,
    pub requested_class: ReplayClass,
    pub stack_lock_digest: [u8; 32],
    pub registry_epochs: BTreeMap<String, u64>,
    pub segments: Vec<BundleSegmentEntry>,
    pub cas_objects: Vec<BundleCasEntry>,
    pub external_receipts: Vec<BundleExternalReceipt>,
    /// Mandatory explicit absence list for any reachable object excluded (e.g., licensed artifact).
    pub absence_list: Vec<BundleAbsenceEntry>,
    /// Bundle confidentiality lane set (`INV-OT-04`, `D-05`): must be a superset of every content item's lanes.
    pub lane_tags: BTreeSet<String>,
    /// Whether the operator's forecast blinding vault (`OPEN-SUB-14`) is included in this backup.
    pub blinding_vault_included: bool,
    /// Identifier of the separate failure domain destination (`v2` wire field).
    pub failure_domain_id: String,
}

impl ClassifiedOutput for EvidenceRecoveryBundle {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl EvidenceRecoveryBundle {
    /// Earlier bundles may lack a reference digest for the decoded state.
    #[must_use]
    pub fn expected_projection_digest(&self) -> Option<[u8; 32]> {
        self.external_receipts.iter()
            .find(|r| r.receipt_id == PROJECTION_DIGEST_RECEIPT)
            .map(|r| r.digest)
    }

    /// Compute the exact monotone set-union confidentiality lane join across all contents (`INV-OT-04`).
    #[must_use]
    pub fn compute_lane_join(&self) -> BTreeSet<String> {
        let mut joined = self.lane_tags.clone();
        for s in &self.segments {
            for tag in &s.lanes {
                joined.insert(tag.clone());
            }
        }
        for c in &self.cas_objects {
            for tag in &c.lanes {
                joined.insert(tag.clone());
            }
        }
        joined
    }

    /// Populate `lane_tags` with the monotone set-union join of all bundle contents.
    #[must_use]
    pub fn with_computed_lane_join(mut self) -> Self {
        self.lane_tags = self.compute_lane_join();
        self
    }

    /// Normalize all unordered entry lists into canonical byte order, refusing duplicates,
    /// zero digests, empty identifiers, or downgraded confidentiality lanes (`INV-OT-04`).
    pub fn canonicalized(mut self) -> Result<Self, CodecError> {
        if !self.anchor_id.starts_with("anc_")
            || self.anchor_id[4..].trim().is_empty()
            || self.anchor_id.chars().any(char::is_whitespace)
        {
            return Err(CodecError::InvalidField("anchor_id"));
        }
        if self.anchor_digest == [0u8; 32] || self.stack_lock_digest == [0u8; 32] {
            return Err(CodecError::InvalidField("nonzero_digest"));
        }
        if self.world_id.trim().is_empty() || self.failure_domain_id.trim().is_empty() {
            return Err(CodecError::InvalidField("world_or_failure_domain"));
        }
        if self.segments.is_empty() && self.cas_objects.is_empty() && self.absence_list.is_empty() {
            return Err(CodecError::InvalidField("empty_bundle_closure"));
        }
        for (reg, &epoch) in &self.registry_epochs {
            if reg.trim().is_empty() || epoch == 0 {
                return Err(CodecError::InvalidField("registry_epoch"));
            }
        }
        for tag in &self.lane_tags {
            if tag.trim().is_empty() {
                return Err(CodecError::InvalidField("lane_tag"));
            }
        }
        for s in &self.segments {
            if s.context.trim().is_empty() || s.format_version == 0 || s.digest == [0u8; 32] {
                return Err(CodecError::InvalidField("segment_entry"));
            }
            for tag in &s.lanes {
                if tag.trim().is_empty() {
                    return Err(CodecError::InvalidField("segment_lane_tag"));
                }
                if !self.lane_tags.contains(tag) {
                    return Err(CodecError::InvalidField("lane_join"));
                }
            }
        }
        for c in &self.cas_objects {
            if c.root_digest == [0u8; 32] {
                return Err(CodecError::InvalidField("cas_entry"));
            }
            for tag in &c.lanes {
                if tag.trim().is_empty() {
                    return Err(CodecError::InvalidField("cas_lane_tag"));
                }
                if !self.lane_tags.contains(tag) {
                    return Err(CodecError::InvalidField("lane_join"));
                }
            }
        }
        let mut has_tzif = false;
        for r in &self.external_receipts {
            if r.receipt_id.trim().is_empty() || r.digest == [0u8; 32] {
                return Err(CodecError::InvalidField("external_receipt"));
            }
            if r.receipt_id == STACK_LOCK_RECEIPT && r.digest != self.stack_lock_digest {
                return Err(CodecError::InvalidField("stack_lock_receipt"));
            }
            if let Some(release) = r.receipt_id.strip_prefix(TZIF_RECEIPT_PREFIX) {
                if has_tzif || release.trim().is_empty() {
                    return Err(CodecError::InvalidField("tzif_receipt"));
                }
                has_tzif = true;
            }
        }
        if has_tzif && (!self.external_receipts.iter().any(|r| r.receipt_id == ANCHOR_RECEIPT)
            || self.absence_list.iter().any(|a| a.object_ref == TZ_SNAPSHOT))
        {
            return Err(CodecError::InvalidField("tz_snapshot"));
        }
        for a in &self.absence_list {
            if a.object_ref.trim().is_empty() || a.reason.trim().is_empty() {
                return Err(CodecError::InvalidField("absence_entry"));
            }
        }

        self.segments = canonical_set(self.segments, |s| segment_sort_key(&s.context, s.seq))?;
        self.cas_objects = canonical_set(self.cas_objects, |c| c.root_digest.to_vec())?;
        self.external_receipts =
            canonical_set(self.external_receipts, |r| r.receipt_id.as_bytes().to_vec())?;
        self.absence_list =
            canonical_set(self.absence_list, |a| a.object_ref.as_bytes().to_vec())?;
        Ok(self)
    }

    /// Canonical BLAKE3 digest over the anchor-cut closure payload (invariant to entry input order,
    /// wire version `v1`/`v2`, and target backup `failure_domain_id`).
    pub fn bundle_digest(&self) -> Result<[u8; 32], CodecError> {
        let canon = self.clone().canonicalized()?;
        let body = canon.encode_body(1)?;
        let mut h = Hasher::new();
        h.update(b"fpline.erb.v1\0");
        h.update(&body);
        Ok(*h.finalize().as_bytes())
    }

    /// Canonical `erb_` bundle identifier (`erb_<16-hex>`).
    pub fn erb_id(&self) -> Result<String, CodecError> {
        let dig = self.bundle_digest()?;
        Ok(format!("erb_{}", hex16(&dig)))
    }

    /// Encode as a CRC32C-checked `FPLN` binary frame at `version` (`1` = N-1, `2` = current N).
    pub fn encode_frame(&self, version: u16) -> Result<Vec<u8>, CodecError> {
        ERB_VERSION_POLICY.check(version)?;
        let canon = self.clone().canonicalized()?;
        let body = canon.encode_body(version)?;
        frame::encode(FMT_ERB_KIND, version, &body, MAX_ERB_BODY_BYTES)
    }

    /// Decode a `FPLN`-framed `FMT-ERB-1` bundle using the N / N-1 live version policy.
    pub fn decode_frame(bytes: &[u8]) -> Result<(Self, u16), CodecError> {
        Self::decode_frame_with_policy(bytes, ERB_VERSION_POLICY)
    }

    /// Decode with an explicit `VersionPolicy` (supports testing archived-decoder boundaries).
    pub fn decode_frame_with_policy(
        bytes: &[u8],
        policy: VersionPolicy,
    ) -> Result<(Self, u16), CodecError> {
        let f = frame::decode(bytes, FMT_ERB_KIND, policy, MAX_ERB_BODY_BYTES)?;
        let parsed = Self::decode_body(f.body, f.version)?;
        Ok((parsed, f.version))
    }

    fn encode_body(&self, version: u16) -> Result<Vec<u8>, CodecError> {
        let mut b = Vec::new();
        put_str(&mut b, &self.anchor_id)?;
        b.extend_from_slice(&self.anchor_digest);
        put_str(&mut b, &self.world_id)?;
        b.push(self.requested_class.wire_tag());
        b.extend_from_slice(&self.stack_lock_digest);

        put_count(&mut b, self.registry_epochs.len())?;
        for (k, v) in &self.registry_epochs {
            put_str(&mut b, k)?;
            b.extend_from_slice(&v.to_le_bytes());
        }

        put_count(&mut b, self.segments.len())?;
        for s in &self.segments {
            put_str(&mut b, &s.context)?;
            b.extend_from_slice(&s.seq.to_le_bytes());
            b.extend_from_slice(&s.format_version.to_le_bytes());
            b.extend_from_slice(&s.digest);
            b.extend_from_slice(&s.byte_len.to_le_bytes());
            put_str_set(&mut b, &s.lanes)?;
        }

        put_count(&mut b, self.cas_objects.len())?;
        for c in &self.cas_objects {
            b.extend_from_slice(&c.root_digest);
            b.extend_from_slice(&c.byte_len.to_le_bytes());
            put_str_set(&mut b, &c.lanes)?;
        }

        put_count(&mut b, self.external_receipts.len())?;
        for r in &self.external_receipts {
            put_str(&mut b, &r.receipt_id)?;
            b.extend_from_slice(&r.digest);
        }

        put_count(&mut b, self.absence_list.len())?;
        for a in &self.absence_list {
            put_str(&mut b, &a.object_ref)?;
            put_str(&mut b, &a.reason)?;
        }

        put_str_set(&mut b, &self.lane_tags)?;
        b.push(u8::from(self.blinding_vault_included));
        if version >= 2 {
            put_str(&mut b, &self.failure_domain_id)?;
        }
        Ok(b)
    }

    fn decode_body(body: &[u8], version: u16) -> Result<Self, CodecError> {
        let mut cur = Cursor { bytes: body, pos: 0 };
        let anchor_id = cur.str()?;
        let anchor_digest = cur.arr32()?;
        let world_id = cur.str()?;
        let requested_class = ReplayClass::from_wire_tag(cur.u8()?)?;
        let stack_lock_digest = cur.arr32()?;

        let reg_n = cur.count()?;
        let mut registry_epochs = BTreeMap::new();
        let mut prev_reg: Option<String> = None;
        for _ in 0..reg_n {
            let k = cur.str()?;
            let v = cur.u64()?;
            if let Some(ref p) = prev_reg {
                match k.cmp(p) {
                    std::cmp::Ordering::Equal => return Err(CodecError::DuplicateKey),
                    std::cmp::Ordering::Less => return Err(CodecError::NonCanonical("registry_epochs")),
                    std::cmp::Ordering::Greater => {}
                }
            }
            prev_reg = Some(k.clone());
            if registry_epochs.insert(k, v).is_some() {
                return Err(CodecError::DuplicateKey);
            }
        }

        let seg_n = cur.count()?;
        let mut segments = Vec::with_capacity(seg_n.min(4096));
        let mut prev_seg_key: Option<Vec<u8>> = None;
        for _ in 0..seg_n {
            let context = cur.str()?;
            let seq = cur.u64()?;
            let sk = segment_sort_key(&context, seq);
            if let Some(ref p) = prev_seg_key {
                match sk.cmp(p) {
                    std::cmp::Ordering::Equal => return Err(CodecError::DuplicateKey),
                    std::cmp::Ordering::Less => return Err(CodecError::NonCanonical("segments")),
                    std::cmp::Ordering::Greater => {}
                }
            }
            prev_seg_key = Some(sk);
            segments.push(BundleSegmentEntry {
                context,
                seq,
                format_version: cur.u16()?,
                digest: cur.arr32()?,
                byte_len: cur.u64()?,
                lanes: cur.str_set()?,
            });
        }

        let cas_n = cur.count()?;
        let mut cas_objects = Vec::with_capacity(cas_n.min(4096));
        let mut prev_cas: Option<[u8; 32]> = None;
        for _ in 0..cas_n {
            let root_digest = cur.arr32()?;
            if let Some(p) = prev_cas {
                match root_digest.cmp(&p) {
                    std::cmp::Ordering::Equal => return Err(CodecError::DuplicateKey),
                    std::cmp::Ordering::Less => return Err(CodecError::NonCanonical("cas_objects")),
                    std::cmp::Ordering::Greater => {}
                }
            }
            prev_cas = Some(root_digest);
            cas_objects.push(BundleCasEntry {
                root_digest,
                byte_len: cur.u64()?,
                lanes: cur.str_set()?,
            });
        }

        let rcpt_n = cur.count()?;
        let mut external_receipts = Vec::with_capacity(rcpt_n.min(4096));
        let mut prev_rcpt: Option<String> = None;
        for _ in 0..rcpt_n {
            let receipt_id = cur.str()?;
            if let Some(ref p) = prev_rcpt {
                match receipt_id.as_bytes().cmp(p.as_bytes()) {
                    std::cmp::Ordering::Equal => return Err(CodecError::DuplicateKey),
                    std::cmp::Ordering::Less => return Err(CodecError::NonCanonical("external_receipts")),
                    std::cmp::Ordering::Greater => {}
                }
            }
            prev_rcpt = Some(receipt_id.clone());
            external_receipts.push(BundleExternalReceipt {
                receipt_id,
                digest: cur.arr32()?,
            });
        }

        let abs_n = cur.count()?;
        let mut absence_list = Vec::with_capacity(abs_n.min(4096));
        let mut prev_abs: Option<String> = None;
        for _ in 0..abs_n {
            let object_ref = cur.str()?;
            if let Some(ref p) = prev_abs {
                match object_ref.as_bytes().cmp(p.as_bytes()) {
                    std::cmp::Ordering::Equal => return Err(CodecError::DuplicateKey),
                    std::cmp::Ordering::Less => return Err(CodecError::NonCanonical("absence_list")),
                    std::cmp::Ordering::Greater => {}
                }
            }
            prev_abs = Some(object_ref.clone());
            absence_list.push(BundleAbsenceEntry {
                object_ref,
                reason: cur.str()?,
            });
        }

        let lane_tags = cur.str_set()?;
        let blinding_vault_included = match cur.u8()? {
            0 => false,
            1 => true,
            _ => return Err(CodecError::InvalidField("blinding_vault_included")),
        };
        let failure_domain_id = if version >= 2 {
            cur.str()?
        } else {
            "legacy-v1-domain".into()
        };
        if cur.pos != cur.bytes.len() {
            return Err(CodecError::TrailingBytes);
        }

        Self {
            anchor_id,
            anchor_digest,
            world_id,
            requested_class,
            stack_lock_digest,
            registry_epochs,
            segments,
            cas_objects,
            external_receipts,
            absence_list,
            lane_tags,
            blinding_vault_included,
            failure_domain_id,
        }
        .canonicalized()
    }
}

/// Observed artifacts present at a destination failure domain during `replay bundle verify` /
/// `replay restore run` (`BD-308`).
#[derive(Clone, Debug, Default)]
pub struct DestinationInventory {
    pub destination_domain_id: String,
    pub source_domain_id: String,
    /// `(context, seq) -> actual blake3 digest of stored segment bytes`
    pub segment_digests: BTreeMap<(String, u64), [u8; 32]>,
    /// Other FMT-SEG-1 versions observed in digest-matched segment bytes.
    /// A uniform segment needs no entry. FMT-ERB-1 pins the entire file.
    pub additional_segment_versions: BTreeMap<[u8; 32], BTreeSet<u16>>,
    /// `root_digest -> actual blake3 digest of stored CAS object bytes`
    pub cas_digests: BTreeMap<[u8; 32], [u8; 32]>,
    /// `receipt_id -> actual blake3 digest`
    pub receipt_digests: BTreeMap<String, [u8; 32]>,
    /// Available live decoder versions for ledger segments (N and N-1).
    pub live_segment_versions: BTreeSet<u16>,
    /// Available registry snapshots `(name -> epoch)` at the destination.
    pub available_registry_epochs: BTreeMap<String, u64>,
    /// Whether the forecast blinding vault is present at the destination (`OPEN-SUB-14`).
    pub blinding_vault_present: bool,
    /// Whether projections at the destination were rebuilt from genesis (never trusted from copies, `§39.5`).
    pub projections_rebuilt_from_genesis: bool,
    /// Observed canonical state, independent of stored file and receipt digests.
    pub rebuilt_projection_digest: Option<[u8; 32]>,
    /// Count of any copied projection files found in the transfer and explicitly ignored before rebuild.
    pub copied_projections_ignored: usize,
}

/// Complete honest per-class verification / restore report (`BD-308`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecoveryVerificationReport {
    pub erb_id: String,
    pub anchor_id: String,
    pub separate_failure_domain: bool,
    pub projections_rebuilt_from_genesis: bool,
    pub copied_projections_ignored: usize,
    pub effective_lane_tags: BTreeSet<String>,
    pub class_statuses: BTreeMap<ReplayClass, ReplayClassStatus>,
    pub report_digest: [u8; 32],
}

/// Evaluate all four `§39.13` replay classes (`integrity`, `decode`, `reproduce`, `reexecute`)
/// honestly against a destination inventory.
///
/// - `Integrity`:
///   - `NotMet` on same-domain backup, any corrupted chunk (segment/CAS/receipt digest mismatch),
///     or zero verified authority objects when the bundle is non-empty.
///   - `Partial { missing }` naming every missing reachable object, every `absence_list` entry,
///     and `forecast_blinding_vault(OPEN-SUB-14)` if omitted or absent.
///   - `Met` iff separate failure domain + every reachable object present & matching digest +
///     empty `absence_list` + blinding vault included & present.
/// - `Decode`:
///   - `NotMet` if integrity fails, genesis replay is skipped, or a sealed projection
///     digest lacks a matching observation from that replay (`§39.5`).
///   - `Partial { missing }` naming every missing segment format decoder version, missing registry
///     epoch, or inherited `Integrity::Partial` item.
///   - `Met` iff `Integrity` is `Met` + projections rebuilt from genesis + all decoders & registry
///     epochs present.
/// - `Reproduce` & `Reexecute`: declared in M0 and honestly reported `NotMet` (qualified at M1 by `BD-241`).
pub fn evaluate_replay_classes(
    bundle: &EvidenceRecoveryBundle,
    dest: &DestinationInventory,
) -> Result<RecoveryVerificationReport, CodecError> {
    let canon = bundle.clone().canonicalized()?;
    let erb_id = canon.erb_id()?;
    let separate_failure_domain = !dest.destination_domain_id.trim().is_empty()
        && !dest.source_domain_id.trim().is_empty()
        && dest.destination_domain_id.trim() != dest.source_domain_id.trim();

    let mut integrity_errors = Vec::new();
    let mut partial_missing = Vec::new();
    let mut total_authority_objects = 0usize;
    let mut verified_authority_objects = 0usize;

    if !separate_failure_domain {
        integrity_errors.push("backup destination is not a separate failure domain".to_owned());
    }
    for s in &canon.segments {
        total_authority_objects += 1;
        match dest.segment_digests.get(&(s.context.clone(), s.seq)) {
            Some(obs) if *obs == s.digest => verified_authority_objects += 1,
            Some(_) => integrity_errors.push(format!("segment digest mismatch: {}#{}", s.context, s.seq)),
            None => partial_missing.push(format!("missing_segment:{}#{}", s.context, s.seq)),
        }
    }
    for c in &canon.cas_objects {
        total_authority_objects += 1;
        match dest.cas_digests.get(&c.root_digest) {
            Some(obs) if *obs == c.root_digest => verified_authority_objects += 1,
            Some(_) => integrity_errors.push(format!("CAS object digest mismatch: {}", hex16(&c.root_digest))),
            None => partial_missing.push(format!("missing_cas:{}", hex16(&c.root_digest))),
        }
    }
    for r in &canon.external_receipts {
        // This receipt describes a derived result. It neither requires a
        // stored projection nor counts as a verified authority object.
        if r.receipt_id == PROJECTION_DIGEST_RECEIPT {
            continue;
        }
        total_authority_objects += 1;
        match dest.receipt_digests.get(&r.receipt_id) {
            Some(obs) if *obs == r.digest => verified_authority_objects += 1,
            Some(_) => integrity_errors.push(format!("external receipt digest mismatch: {}", r.receipt_id)),
            None => partial_missing.push(format!("missing_receipt:{}", r.receipt_id)),
        }
    }
    if total_authority_objects > 0 && verified_authority_objects == 0 && integrity_errors.is_empty() {
        integrity_errors.push("no reachable authority objects present at destination".to_owned());
    }
    for a in &canon.absence_list {
        partial_missing.push(format!("absent:{}({})", a.object_ref, a.reason));
    }
    // Legacy service frames sealed only a snapshot digest inside the anchor.
    // Keep their original identity and report the missing bytes explicitly.
    if canon.external_receipts.iter().any(|r| r.receipt_id == ANCHOR_RECEIPT)
        && !canon.external_receipts.iter().any(|r| r.receipt_id.starts_with(TZIF_RECEIPT_PREFIX))
        && !canon.absence_list.iter().any(|a| a.object_ref == TZ_SNAPSHOT)
    {
        partial_missing.push(format!("missing_receipt:{TZ_SNAPSHOT}"));
    }
    if !canon.blinding_vault_included || !dest.blinding_vault_present {
        partial_missing.push("forecast_blinding_vault(OPEN-SUB-14)".to_owned());
    }

    let integrity_status = if !integrity_errors.is_empty() {
        ReplayClassStatus::NotMet {
            reason: integrity_errors.join("; "),
        }
    } else if !partial_missing.is_empty() {
        ReplayClassStatus::Partial {
            missing: partial_missing.clone(),
        }
    } else {
        ReplayClassStatus::Met
    };

    let decode_status = match &integrity_status {
        ReplayClassStatus::NotMet { reason } => ReplayClassStatus::NotMet {
            reason: format!("integrity not met: {reason}"),
        },
        _ if !dest.projections_rebuilt_from_genesis => ReplayClassStatus::NotMet {
            reason: "projections were not rebuilt from genesis; copied projections have no authority (§39.5)"
                .into(),
        },
        _ if canon.expected_projection_digest().is_some_and(|expected| {
            dest.rebuilt_projection_digest != Some(expected)
        }) => ReplayClassStatus::NotMet {
            reason: "rebuilt projection digest is missing or differs from the sealed cut".into(),
        },
        _ => {
            let mut decode_missing = partial_missing.clone();
            for s in &canon.segments {
                let additional = dest.additional_segment_versions.get(&s.digest)
                    .into_iter().flatten().copied().filter(|&v| v != s.format_version);
                for version in std::iter::once(s.format_version).chain(additional) {
                    if dest.live_segment_versions.contains(&version) {
                        continue;
                    }
                    decode_missing.push(format!(
                        "format_version:{}#{}@v{}",
                        s.context, s.seq, version
                    ));
                }
            }
            for (reg, &epoch) in &canon.registry_epochs {
                match dest.available_registry_epochs.get(reg) {
                    Some(&have) if have == epoch => {}
                    _ => decode_missing.push(format!("registry:{reg}@epoch{epoch}")),
                }
            }
            if !decode_missing.is_empty() {
                ReplayClassStatus::Partial {
                    missing: decode_missing,
                }
            } else {
                ReplayClassStatus::Met
            }
        }
    };

    let mut class_statuses = BTreeMap::new();
    class_statuses.insert(ReplayClass::Integrity, integrity_status);
    class_statuses.insert(ReplayClass::Decode, decode_status);
    class_statuses.insert(
        ReplayClass::Reproduce,
        ReplayClassStatus::NotMet {
            reason: "reproduce class is declared in M0 and qualified at M1 (BD-241)".into(),
        },
    );
    class_statuses.insert(
        ReplayClass::Reexecute,
        ReplayClassStatus::NotMet {
            reason: "reexecute class is declared in M0 and qualified at M1 (BD-241)".into(),
        },
    );

    let effective_lane_tags = canon.lane_tags;
    let mut h = Hasher::new();
    h.update(b"fpline.erb.verify-report.v2\0");
    h.update(erb_id.as_bytes());
    h.update(b"\0");
    h.update(canon.anchor_id.as_bytes());
    h.update(&[
        u8::from(separate_failure_domain),
        u8::from(dest.projections_rebuilt_from_genesis),
    ]);
    h.update(&(dest.copied_projections_ignored as u64).to_le_bytes());
    for tag in &effective_lane_tags {
        h.update(b"\0lane:");
        h.update(tag.as_bytes());
    }
    for (cls, st) in &class_statuses {
        h.update(&[cls.wire_tag()]);
        h.update(st.tag().as_bytes());
        match st {
            ReplayClassStatus::Met => {}
            ReplayClassStatus::Partial { missing } => {
                for m in missing {
                    h.update(b"\0");
                    h.update(m.as_bytes());
                }
            }
            ReplayClassStatus::NotMet { reason } => {
                h.update(b"\0");
                h.update(reason.as_bytes());
            }
        }
    }
    let inner = *h.finalize().as_bytes();
    let report_digest = *hash(&inner).as_bytes();

    Ok(RecoveryVerificationReport {
        erb_id,
        anchor_id: canon.anchor_id,
        separate_failure_domain,
        projections_rebuilt_from_genesis: dest.projections_rebuilt_from_genesis,
        copied_projections_ignored: dest.copied_projections_ignored,
        effective_lane_tags,
        class_statuses,
        report_digest,
    })
}

fn segment_sort_key(context: &str, seq: u64) -> Vec<u8> {
    let mut k = context.as_bytes().to_vec();
    k.push(0);
    k.extend_from_slice(&seq.to_be_bytes());
    k
}

fn hex16(dig: &[u8; 32]) -> String {
    let mut hex = String::with_capacity(16);
    for b in &dig[..8] {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

fn put_count(out: &mut Vec<u8>, len: usize) -> Result<(), CodecError> {
    if len > MAX_ERB_ENTRIES {
        return Err(CodecError::LengthLimit {
            declared: len,
            maximum: MAX_ERB_ENTRIES,
        });
    }
    let v = u32::try_from(len).map_err(|_| CodecError::LengthLimit {
        declared: len,
        maximum: MAX_ERB_ENTRIES,
    })?;
    out.extend_from_slice(&v.to_le_bytes());
    Ok(())
}

fn put_str(out: &mut Vec<u8>, s: &str) -> Result<(), CodecError> {
    let len = u16::try_from(s.len()).map_err(|_| CodecError::LengthLimit {
        declared: s.len(),
        maximum: u16::MAX as usize,
    })?;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

fn put_str_set(out: &mut Vec<u8>, set: &BTreeSet<String>) -> Result<(), CodecError> {
    put_count(out, set.len())?;
    for s in set {
        put_str(out, s)?;
    }
    Ok(())
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], CodecError> {
        let end = self.pos.checked_add(n).ok_or(CodecError::Truncated {
            needed: n,
            available: self.bytes.len().saturating_sub(self.pos),
        })?;
        if end > self.bytes.len() {
            return Err(CodecError::Truncated {
                needed: n,
                available: self.bytes.len() - self.pos,
            });
        }
        let s = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    fn take_array<const N: usize>(&mut self) -> Result<[u8; N], CodecError> {
        let mut out = [0u8; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, CodecError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, CodecError> {
        Ok(u16::from_le_bytes(self.take_array()?))
    }

    fn u32(&mut self) -> Result<u32, CodecError> {
        Ok(u32::from_le_bytes(self.take_array()?))
    }

    fn count(&mut self) -> Result<usize, CodecError> {
        let n = self.u32()? as usize;
        if n > MAX_ERB_ENTRIES {
            return Err(CodecError::LengthLimit {
                declared: n,
                maximum: MAX_ERB_ENTRIES,
            });
        }
        Ok(n)
    }

    fn u64(&mut self) -> Result<u64, CodecError> {
        Ok(u64::from_le_bytes(self.take_array()?))
    }

    fn arr32(&mut self) -> Result<[u8; 32], CodecError> {
        self.take_array()
    }

    fn str(&mut self) -> Result<String, CodecError> {
        let len = self.u16()? as usize;
        let raw = self.take(len)?;
        std::str::from_utf8(raw)
            .map(ToOwned::to_owned)
            .map_err(|_| CodecError::InvalidUtf8)
    }

    fn str_set(&mut self) -> Result<BTreeSet<String>, CodecError> {
        let n = self.count()?;
        let mut set = BTreeSet::new();
        let mut prev: Option<String> = None;
        for _ in 0..n {
            let s = self.str()?;
            if let Some(ref p) = prev {
                match s.cmp(p) {
                    std::cmp::Ordering::Equal => return Err(CodecError::DuplicateKey),
                    std::cmp::Ordering::Less => return Err(CodecError::NonCanonical("lane_set")),
                    std::cmp::Ordering::Greater => {}
                }
            }
            prev = Some(s.clone());
            if !set.insert(s) {
                return Err(CodecError::DuplicateKey);
            }
        }
        Ok(set)
    }
}

/// Encode an ERB manifest summary object as canonical sorted JSON bytes (`BD-954`).
pub fn encode_manifest_json(
    erb_id: &str,
    digest_hex: &str,
    b: &EvidenceRecoveryBundle,
    m0_qualified_classes: &[&str],
) -> Result<Vec<u8>, CodecError> {
    use crate::json::{Value, encode_sorted};
    let tzif = b.external_receipts.iter().find_map(|r| {
        let release = r.receipt_id.strip_prefix(TZIF_RECEIPT_PREFIX)?;
        Some(Value::Object(vec![
            ("zone".into(), Value::string("America/Chicago")),
            ("release".into(), Value::string(release)),
            ("blake3".into(), Value::string(fpline_core::Digest::from_bytes(r.digest).to_hex())),
        ]))
    });
    let val = Value::Object(vec![
        ("erb_id".into(), Value::string(erb_id)),
        ("bundle_digest".into(), Value::string(digest_hex)),
        ("anchor_id".into(), Value::string(&b.anchor_id)),
        ("world_id".into(), Value::string(&b.world_id)),
        ("requested_class".into(), Value::string(b.requested_class.as_str())),
        ("segment_count".into(), Value::unsigned(b.segments.len() as u64)),
        ("cas_count".into(), Value::unsigned(b.cas_objects.len() as u64)),
        ("receipt_count".into(), Value::unsigned(b.external_receipts.len() as u64)),
        ("tzif".into(), tzif.unwrap_or(Value::Null)),
        ("blinding_vault_included".into(), Value::Bool(b.blinding_vault_included)),
        ("failure_domain_id".into(), Value::string(&b.failure_domain_id)),
        (
            "lane_tags".into(),
            Value::Array(b.lane_tags.iter().map(Value::string).collect()),
        ),
        (
            "absence_list".into(),
            Value::Array(
                b.absence_list
                    .iter()
                    .map(|a| {
                        Value::Object(vec![
                            ("object_ref".into(), Value::string(&a.object_ref)),
                            ("reason".into(), Value::string(&a.reason)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "m0_qualified_classes".into(),
            Value::Array(m0_qualified_classes.iter().map(|c| Value::string(*c)).collect()),
        ),
    ]);
    encode_sorted(&val)
}

/// Encode a `RecoveryVerificationReport` object as canonical sorted JSON bytes (`BD-954`).
pub fn encode_report_json(rep: &RecoveryVerificationReport) -> Result<Vec<u8>, CodecError> {
    use crate::json::{Value, encode_sorted};
    let mut classes = Vec::with_capacity(rep.class_statuses.len());
    for (cls, st) in &rep.class_statuses {
        let mut obj = vec![("status".into(), Value::string(st.tag()))];
        match st {
            ReplayClassStatus::Met => {}
            ReplayClassStatus::Partial { missing } => {
                obj.push((
                    "missing".into(),
                    Value::Array(missing.iter().map(Value::string).collect()),
                ));
            }
            ReplayClassStatus::NotMet { reason } => {
                obj.push(("reason".into(), Value::string(reason)));
            }
        }
        classes.push((cls.as_str().to_owned(), Value::Object(obj)));
    }
    let val = Value::Object(vec![
        ("erb_id".into(), Value::string(&rep.erb_id)),
        ("anchor_id".into(), Value::string(&rep.anchor_id)),
        ("separate_failure_domain".into(), Value::Bool(rep.separate_failure_domain)),
        (
            "projections_rebuilt_from_genesis".into(),
            Value::Bool(rep.projections_rebuilt_from_genesis),
        ),
        (
            "copied_projections_ignored".into(),
            Value::unsigned(rep.copied_projections_ignored as u64),
        ),
        (
            "effective_lane_tags".into(),
            Value::Array(rep.effective_lane_tags.iter().map(Value::string).collect()),
        ),
        (
            "report_digest".into(),
            Value::string(crate::hex::encode(&rep.report_digest)),
        ),
        ("classes".into(), Value::Object(classes)),
    ]);
    encode_sorted(&val)
}
