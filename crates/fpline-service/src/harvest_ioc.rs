//! The D-11 adapter uses the same exclusive CELL-SRC writer and recovered
//! budget as every other source. An epoch change must win before any new
//! dispatch, retry or final commit can proceed.
use super::*;
use fpline_harvest::ebb_ioc::Access;

impl GovernedCaptureStore<'_> {
    pub(crate) fn check_index_policy(&self, access: &Access<'_>) -> Result<(), CaptureError> {
        if !matches!(&self.scope.world, WorldId::ShadowPublic { .. })
            || access.context.viewer.world() != &self.scope.world
            || access.context.viewer.recipient()
                != &Recipient::Principal(self.scope.principal.clone())
        {
            return Err(CaptureError::ScopeMismatch);
        }
        self.check_policy(&PolicyPins::current(
            access.catalog,
            access.policy,
            access.context,
        ))
    }
}

impl GovernedCaptureStore<'_> {
    /// Rebuild the posting binding from the durable idempotency coordinate,
    /// independent of any layout proposed by today's caller.
    pub(crate) fn index_terms(
        &self,
        handle: &RawHandle,
        posting: &fpline_harvest::ebb_ioc::Posting,
    ) -> Result<Digest, CaptureError> {
        let bad = || CaptureError::Integrity("D-11 capture has no matching posting");
        let record = &self
            .state
            .dispatches
            .get(&handle.request_id)
            .ok_or_else(bad)?
            .value;
        let coordinate = posting.coordinate().map_err(|_| bad())?;
        let expected = format!(
            "fpline1:{}:harvest:ebb.ioc:ioc:{coordinate}:g",
            self.scope.world
        );
        let generation = record.key.strip_prefix(&expected).ok_or_else(bad)?;
        if generation.parse::<u64>().is_err()
            || record.admission.source != "ebb.ioc"
            || record.pipeline_day.as_ref().map(|d| d.pipeline.as_str())
                != Some(posting.operator().as_str())
        {
            return Err(bad());
        }
        let mut terms = record
            .admission
            .sources
            .iter()
            .filter(|s| s.key == "ebb.ioc")
            .map(|s| s.rights.terms);
        let first = terms.next().ok_or_else(bad)?;
        if terms.any(|v| v != first) {
            return Err(bad());
        }
        Ok(first)
    }
}

use crate::ebb_ioc::{ManualImport, ManualReceipt, capture, encode};
use fpline_harvest::ebb_ioc::{self as ioc, Error as IndexError, Posting};

const MANUAL: &str = "ebb.ioc.manual";
const MANUAL_RAW: &str = "ebb.ioc.manual.raw";

fn manual_subject(
    scope: Digest,
    principal: &ScopeId,
    authorization: Digest,
) -> Result<Digest, IndexError> {
    Ok(hash(&encode([
        ("scope", V::string(scope.to_hex())),
        ("principal", V::string(principal.as_str())),
        ("authorization", V::string(authorization.to_hex())),
    ])?))
}

/// A manual import has exactly one metadata delta and one object pointer
/// in the same batch. A torn or mixed pair cannot authorize a new import.
fn manual_pair(deltas: &[DeltaRecord]) -> Result<(&DeltaRecord, &DeltaRecord), IndexError> {
    let [item, raw] = deltas else {
        return Err(IndexError::Replay);
    };
    if item.kind != MANUAL
        || raw.kind != MANUAL_RAW
        || item.subject != raw.subject
        || item.lane != LANE
        || raw.lane != LANE
        || !item.refs.is_empty()
        || !raw.refs.is_empty()
        || item.cas_root.is_none()
        || raw.cas_root.is_none()
    {
        return Err(IndexError::Replay);
    }
    Ok((item, raw))
}

fn binding(posting: &Posting, view: &AdmissionView) -> Result<Digest, IndexError> {
    Ok(hash(&encode([
        ("posting", V::string(posting.fingerprint()?.to_hex())),
        ("url", V::string(&view.data.endpoint)),
        ("world", V::string(view.data.world.to_string())),
        ("label", V::string(view.data.label.digest().to_hex())),
        (
            "rights",
            V::string(hash(&view.data.rights.canonical_bytes()).to_hex()),
        ),
        (
            "inputs",
            V::Array(
                view.data
                    .sources
                    .iter()
                    .map(|s| {
                        V::Array(vec![
                            V::string(s.source_key()),
                            V::string(s.artifact_scope()),
                            V::string(s.rights().source.to_hex()),
                            V::string(s.rights().terms.to_hex()),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])?))
}
use fpline_formats::json::Value as V;

impl GovernedCaptureStore<'_> {
    /// Authorized hand entry uses no network request, response status,
    /// validator, retry token or governor refund. Register only bytes covered
    /// by the authorization, under the same policy fence as HTTP capture.
    pub fn register_customer_index(
        &mut self,
        input: ManualImport<'_>,
    ) -> Result<ManualReceipt, IndexError> {
        let ManualImport {
            posting,
            request,
            access,
            collected,
            authorization,
            bytes,
            time,
        } = input;
        self.record_policy_fence(access.catalog, access.policy, access.context, time)
            .map_err(capture)?;
        self.check_index_policy(&access).map_err(capture)?;
        let mut usage = access.context.usage.clone();
        let content = hash(bytes);
        for s in request.manifest().sources() {
            usage
                .sources
                .entry(*s)
                .or_default()
                .byte_objects
                .insert(content);
        }
        let current = ViewContext {
            usage: &usage,
            ..*access.context
        };
        let view = posting.manual(
            request,
            &Access {
                context: &current,
                ..access
            },
            bytes,
        )?;
        if authorization.as_bytes().iter().all(|b| *b == 0) {
            return Err(IndexError::NoAccess);
        }
        if collected > time.observed_at() {
            return Err(IndexError::Future);
        }
        if !posting.scope().period().contains(collected) {
            return Err(IndexError::Stale);
        }
        let source_sha256 =
            SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex())
                .map_err(|_| IndexError::Replay)?;
        let card = ioc::source_card(access.catalog)?;
        let scope = binding(posting, &view)?;
        let subject = manual_subject(scope, &self.scope.principal, authorization)?;
        // The authorization is an evidence reference. Always re-admit
        // under today's policy above. A repeated registration must still
        // cite the first decision and the first registration time below.
        let record = |registered: fpline_time::Instant, admission: Digest| {
            encode([
                ("domain", V::string("fpline.ebb.ioc.manual/1")),
                ("source_card_digest", V::string(card.to_hex())),
                ("endpoint", V::string(&view.data.endpoint)),
                ("authorization", V::string(authorization.to_hex())),
                (
                    "acquired_at",
                    V::Number(collected.unix_seconds().to_string()),
                ),
                (
                    "registered_at",
                    V::Number(registered.unix_seconds().to_string()),
                ),
                ("admission", V::string(admission.to_hex())),
                ("binding", V::string(scope.to_hex())),
                ("principal", V::string(self.scope.principal.as_str())),
                ("raw_object_sha256", V::string(source_sha256.to_hex())),
                ("content", V::string(content.to_hex())),
            ])
        };
        for batch in self.ledger.batches_for(ContextId::CellSrc) {
            if !batch
                .deltas
                .iter()
                .any(|delta| matches!(delta.kind.as_str(), MANUAL | MANUAL_RAW))
            {
                continue;
            }
            let (item, raw) = manual_pair(&batch.deltas)?;
            let prior = Digest::parse_hex(&item.subject).map_err(|_| IndexError::Replay)?;
            if subject.matches_tag(prior.as_bytes()) {
                let saved =
                    fpline_formats::json::parse(&item.payload).map_err(|_| IndexError::Replay)?;
                let admission = saved
                    .get("admission")
                    .and_then(V::as_str)
                    .and_then(|s| Digest::parse_hex(s).ok())
                    .ok_or(IndexError::Replay)?;
                let expected = record(batch.record_time.observed_at(), admission)?;
                if batch.producer != self.scope.producer
                    || item.payload != expected
                    || raw.payload != content.as_bytes()
                {
                    return Err(IndexError::Replay);
                }
                let root = raw.cas_root.ok_or(IndexError::Replay)?;
                // A shared content root can predate this authorization.
                // The committed pair binds the origin for this acquisition.
                let (_, metadata) = self
                    .cas
                    .get_verified(item.cas_root.ok_or(IndexError::Replay)?)
                    .map_err(|_| IndexError::Replay)?;
                let (manifest, object) = self
                    .cas
                    .get_verified(root)
                    .map_err(|_| IndexError::Replay)?;
                if metadata != expected
                    || object != bytes
                    || manifest.raw_sha256 != *source_sha256.as_bytes()
                {
                    return Err(IndexError::Replay);
                }
                return Ok(ManualReceipt {
                    committed: ContextRef {
                        context: ContextId::CellSrc,
                        seq: batch.seq,
                        digest: batch.digest(),
                    },
                    digest: hash(&expected),
                    root,
                    source_sha256,
                    content,
                });
            }
        }
        let payload = record(time.observed_at(), view.fingerprint)?;
        let digest = hash(&payload);
        let receipt = self
            .cas
            .put_raw_object(
                bytes,
                fpline_object::RawProvenance {
                    source_key: ioc::SOURCE.to_owned(),
                    parser_id: ioc::PARSER.to_owned(),
                    parser_version: ioc::VERSION.to_owned(),
                    locator: view.data.endpoint,
                    retrieved_at_utc: format!("unix:{}", collected.unix_seconds()),
                },
            )
            .map_err(|_| {
                self.stopped = true;
                IndexError::Replay
            })?;
        if receipt.raw_sha256 != *source_sha256.as_bytes()
            || receipt.total_bytes != bytes.len() as u64
        {
            self.stopped = true;
            return Err(IndexError::Replay);
        }
        let metadata = self.put(&payload).map_err(capture)?;
        let delta = |kind: &str, cas_root: Digest, payload: Vec<u8>| DeltaRecord {
            subject: subject.to_hex(),
            kind: kind.into(),
            lane: LANE.into(),
            cas_root: Some(cas_root),
            refs: Vec::new(),
            payload,
        };
        let head = self.ledger.head(ContextId::CellSrc);
        let batch = self
            .ledger
            .append_batch(
                ContextId::CellSrc,
                format!("ioc-manual-{digest}"),
                self.scope.producer.clone(),
                self.scope.code_revision.clone(),
                self.scope.stack_lock_digest,
                DurabilityClass::Durable,
                vec![
                    delta(MANUAL, metadata.root, payload),
                    delta(MANUAL_RAW, receipt.root, content.as_bytes().to_vec()),
                ],
                vec![HeadWitness {
                    context: ContextId::CellSrc,
                    subject: "*".into(),
                    expected_seq: head.seq,
                    expected_digest: head.digest,
                }],
                Some(time),
            )
            .map_err(|_| {
                self.stopped = true;
                IndexError::Replay
            })?;
        Ok(ManualReceipt {
            committed: ContextRef {
                context: batch.context,
                seq: batch.seq,
                digest: batch.digest,
            },
            digest,
            root: receipt.root,
            source_sha256,
            content,
        })
    }

    /// Offline inspection of hand-entered bytes. There is deliberately
    /// no conversion to a forward coverage receipt on this path.
    pub fn replay_manual_index(
        &mut self,
        receipt: &ManualReceipt,
        posting: &Posting,
        request: &SourceRequest,
        access: &Access<'_>,
        cut: CaptureCut,
        time: TimeEvidence,
    ) -> Result<Vec<u8>, IndexError> {
        self.record_policy_fence(access.catalog, access.policy, access.context, time)
            .map_err(capture)?;
        self.check_index_policy(access).map_err(capture)?;
        if request.operation() != SourceOperation::ReplayOpen
            || access.context.usage.form != DisclosureForm::Artifact
            || request.primary().rights().source.as_bytes() != receipt.source_sha256.as_bytes()
        {
            return Err(IndexError::NoAccess);
        }
        let mut usage = access.context.usage.clone();
        for s in request.manifest().sources() {
            usage
                .sources
                .entry(*s)
                .or_default()
                .byte_objects
                .insert(receipt.content);
        }
        let current = ViewContext {
            usage: &usage,
            ..*access.context
        };
        let view = posting.check(
            request,
            &Access {
                catalog: access.catalog,
                policy: access.policy,
                context: &current,
            },
        )?;
        let batches = self.ledger.batches_for(ContextId::CellSrc);
        let retained = |r: ContextRef| {
            batches.iter().find(|b| {
                r.context == ContextId::CellSrc && b.seq == r.seq && b.digest() == r.digest
            })
        };
        let batch = retained(receipt.committed).ok_or(IndexError::Replay)?;
        if retained(cut.source).is_none()
            || cut.at > time.observed_at()
            || receipt.committed.seq > cut.source.seq
            || !batch.record_time.supported().available_by(cut.at)
        {
            return Err(IndexError::Future);
        }
        let (item, raw) = manual_pair(&batch.deltas)?;
        if batch.producer != self.scope.producer
            || raw.cas_root != Some(receipt.root)
            || hash(&item.payload) != receipt.digest
            || raw.payload != receipt.content.as_bytes()
        {
            return Err(IndexError::Replay);
        }
        let payload = fpline_formats::json::parse(&item.payload).map_err(|_| IndexError::Replay)?;
        let scope = binding(posting, &view)?;
        let authorization = payload
            .get("authorization")
            .and_then(V::as_str)
            .and_then(|s| Digest::parse_hex(s).ok())
            .ok_or(IndexError::Replay)?;
        let subject = Digest::parse_hex(&item.subject).map_err(|_| IndexError::Replay)?;
        if !manual_subject(scope, &self.scope.principal, authorization)?
            .matches_tag(subject.as_bytes())
            || payload.get("binding") != Some(&V::string(scope.to_hex()))
            || payload.get("principal") != Some(&V::string(self.scope.principal.as_str()))
            || payload.get("raw_object_sha256") != Some(&V::string(receipt.source_sha256.to_hex()))
        {
            return Err(IndexError::NoAccess);
        }
        let (_, metadata) = self
            .cas
            .get_verified(item.cas_root.ok_or(IndexError::Replay)?)
            .map_err(|_| IndexError::Replay)?;
        let (manifest, bytes) = self
            .cas
            .get_verified(receipt.root)
            .map_err(|_| IndexError::Replay)?;
        if metadata != item.payload
            || manifest.raw_sha256 != *receipt.source_sha256.as_bytes()
            || hash(&bytes) != receipt.content
        {
            return Err(IndexError::Replay);
        }
        ioc::parse(&bytes, posting.scope(), posting.layout())?;
        Ok(bytes)
    }
}
