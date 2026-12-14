//! Offline Gym observation custody. Gym deliberately cannot acquire HTTP
//! sources; this is a separate authenticated synthetic-source producer, not an
//! invented successful transport or a relaxation of the acquisition boundary.
use super::*;
use fpline_claim::{Label, Restriction, RightsManifest, SourceRestrictions, SourceRights, ViewerContext};
use fpline_core::{WorldId, hash::sha256_bytes};
use fpline_envelope::{JsonValue, json};
use crate::{CallerSurface, ServiceNode, ServiceRoleCap, SessionCredential};

const SOURCE_KIND: &str = "prover.synthetic.source.captured";

pub struct ProverSourceCapture<'a> {
    pub key: &'a str,
    /// Original offline scenario observation document. No source quantities are
    /// synthesized from request fields and no sealed truth profile is accepted.
    pub bytes: &'a [u8],
    /// Current installed policy must authorize these exact source/terms and
    /// artifact bytes; this handoff cannot create a disclosure grant.
    pub restrictions: &'a SourceRestrictions,
}

/// Constructed only after its original bytes and source record are durable.
/// Keeping this handle grants no future disclosure; every consumer rechecks.
pub struct CapturedProverPeriod {
    pub(super) source: SyntheticSource,
    bytes: Vec<u8>,
}
impl CapturedProverPeriod {
    pub fn bytes(&self) -> &[u8] { &self.bytes }
    pub fn scope(&self) -> &FilingDecisionScope { &self.source.scope }
    pub fn source_sha256(&self) -> SourceSha256 { self.source.source_sha256 }
    pub fn cas_root(&self) -> Digest { self.source.cas_root }
    pub const fn committed(&self) -> ContextRef { self.source.committed }
}
impl fmt::Debug for CapturedProverPeriod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CapturedProverPeriod").finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct SourceRecord {
    key: String,
    pub scope: FilingDecisionScope,
    pub source_sha256: SourceSha256,
    pub cas_root: Digest,
    pub content_digest: Digest,
    pub restrictions: SourceRestrictions,
    size: u64,
    available: AvailabilityTime,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct SyntheticSource {
    record: SourceRecord,
    pub committed: ContextRef,
}
impl std::ops::Deref for SyntheticSource {
    type Target = SourceRecord;
    fn deref(&self) -> &Self::Target { &self.record }
}

fn invalid() -> ProverMeasurementError { ProverMeasurementError::Integrity("invalid retained synthetic source") }
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
fn field<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonValue, ProverMeasurementError> {
    value.get(key).ok_or_else(invalid)
}
fn string(value: &JsonValue) -> Result<&str, ProverMeasurementError> {
    value.as_str().filter(|value| value.len() <= 1024).ok_or_else(invalid)
}
fn unsigned(value: &JsonValue) -> Result<u64, ProverMeasurementError> {
    let JsonValue::Number(raw) = value else { return Err(invalid()); };
    let n: u64 = raw.parse().map_err(|_| invalid())?;
    if n.to_string() != *raw { return Err(invalid()); } Ok(n)
}
fn digest(value: &JsonValue) -> Result<Digest, ProverMeasurementError> {
    Digest::parse_hex(string(value)?).map_err(|_| invalid())
}
fn array(value: &JsonValue) -> Result<&[JsonValue], ProverMeasurementError> {
    match value { JsonValue::Array(rows) if rows.len() <= 64 => Ok(rows), _ => Err(invalid()) }
}
fn label_value(label: &Label) -> JsonValue {
    JsonValue::Array(label.restrictions().iter().map(|restriction| {
        let (kind, scope) = match restriction {
            Restriction::Internal => ("internal", None), Restriction::NonPublicTf => ("non_public_tf", None),
            Restriction::Ssi => ("ssi", None), Restriction::ShipperConfidential(scope) => ("shipper", Some(scope)),
            Restriction::OperatorConfidential(scope) => ("operator", Some(scope)), Restriction::Ceii(scope) => ("ceii", Some(scope)),
            Restriction::Restricted(scope) => ("restricted", Some(scope)),
        };
        object([("kind", text(kind)), ("scope", scope.map_or(JsonValue::Null, |scope| text(scope.as_str())))])
    }).collect())
}
fn read_label(value: &JsonValue) -> Result<Label, ProverMeasurementError> {
    let restrictions = array(value)?.iter().map(|row| {
        let scope = match field(row, "scope")? {
            JsonValue::Null => None, value => Some(ScopeId::parse(string(value)?)?),
        };
        Ok(match (string(field(row, "kind")?)?, scope) {
            ("internal", None) => Restriction::Internal, ("non_public_tf", None) => Restriction::NonPublicTf,
            ("ssi", None) => Restriction::Ssi, ("shipper", Some(scope)) => Restriction::ShipperConfidential(scope),
            ("operator", Some(scope)) => Restriction::OperatorConfidential(scope),
            ("ceii", Some(scope)) => Restriction::Ceii(scope), ("restricted", Some(scope)) => Restriction::Restricted(scope),
            _ => return Err(invalid()),
        })
    }).collect::<Result<Vec<_>, ProverMeasurementError>>()?;
    Label::new(restrictions).map_err(Into::into)
}
fn record_value(record: &SourceRecord) -> JsonValue {
    object([
        ("schema", text("fpline.prover.synthetic-source/1")), ("key", text(&record.key)),
        ("scope", object([("world", text(&record.scope.world)), ("context", text(record.scope.context.as_str())),
            ("principal", text(record.scope.principal.as_str())), ("policy", text(record.scope.observation_policy))])),
        ("sha256", text(record.source_sha256.to_hex())), ("root", text(record.cas_root)),
        ("content", text(record.content_digest)), ("size", number(record.size)),
        ("available", match record.available {
            AvailabilityTime::Unknown => JsonValue::Null,
            AvailabilityTime::Supported(time) => JsonValue::Array(vec![
                number(time.earliest().unix_seconds()), number(time.latest().unix_seconds())]),
        }),
        ("restrictions", object([("label", label_value(&record.restrictions.label)),
            ("rights", JsonValue::Array(record.restrictions.rights.sources().iter().map(|right|
                object([("source", text(right.source)), ("terms", text(right.terms))])).collect()))])),
    ])
}
fn record_bytes(record: &SourceRecord) -> Result<Vec<u8>, ProverMeasurementError> {
    json::encode(&record_value(record)).map_err(|_| invalid())
}
fn read_record(value: &JsonValue) -> Result<SourceRecord, ProverMeasurementError> {
    if string(field(value, "schema")?)? != "fpline.prover.synthetic-source/1" { return Err(invalid()); }
    let scope = field(value, "scope")?;
    let restrictions = field(value, "restrictions")?;
    let rights = array(field(restrictions, "rights")?)?.iter().map(|row|
        Ok(SourceRights { source: digest(field(row, "source")?)?, terms: digest(field(row, "terms")?)? }))
        .collect::<Result<Vec<_>, ProverMeasurementError>>()?;
    let record = SourceRecord {
        key: string(field(value, "key")?)?.into(),
        scope: FilingDecisionScope { world: WorldId::parse(string(field(scope, "world")?)?).map_err(|_| invalid())?,
            context: ScopeId::parse(string(field(scope, "context")?)?)?,
            principal: ScopeId::parse(string(field(scope, "principal")?)?)?,
            observation_policy: digest(field(scope, "policy")?)? },
        source_sha256: SourceSha256::parse_hex(string(field(value, "sha256")?)?).map_err(|_| invalid())?,
        cas_root: digest(field(value, "root")?)?, content_digest: digest(field(value, "content")?)?,
        restrictions: SourceRestrictions { label: read_label(field(restrictions, "label")?)?,
            rights: RightsManifest::new(rights)? }, size: unsigned(field(value, "size")?)?,
        available: document::availability(field(value, "available")?)?,
    };
    if record.key.is_empty() || !matches!(&record.scope.world, WorldId::Sim { .. })
        || record.scope.context.as_str() != ContextId::CellMeas.as_str()
        || record.scope.observation_policy == Digest::from_bytes([0; 32])
        || !(1..=MAX_SOURCE_BYTES as u64).contains(&record.size)
        || record.restrictions.rights.sources().is_empty()
        || !record.restrictions.rights.sources().iter().any(|right|
            right.source.as_bytes() == record.source_sha256.as_bytes())
        || record_value(&record) != *value { return Err(invalid()); }
    Ok(record)
}
pub(super) fn encode(source: &SyntheticSource) -> Result<JsonValue, ProverMeasurementError> {
    Ok(object([("record", record_value(&source.record)),
        ("committed", object([("context", text(source.committed.context.as_str())),
            ("sequence", number(source.committed.seq)), ("digest", text(source.committed.digest))]))]))
}
pub(super) fn decode(value: &JsonValue) -> Result<SyntheticSource, ProverMeasurementError> {
    let reference = field(value, "committed")?;
    let context = ContextId::parse(string(field(reference, "context")?)?).ok_or_else(invalid)?;
    let seq = unsigned(field(reference, "sequence")?)?;
    if context != ContextId::CellSrc || seq == 0 { return Err(invalid()); }
    let source = SyntheticSource { record: read_record(field(value, "record")?)?,
        committed: ContextRef { context, seq, digest: digest(field(reference, "digest")?)? } };
    if encode(&source)? != *value { return Err(invalid()); } Ok(source)
}
fn source_delta(record: &SourceRecord) -> Result<DeltaRecord, ProverMeasurementError> {
    let payload = record_bytes(record)?;
    Ok(DeltaRecord { subject: hash(&payload).to_hex(), kind: SOURCE_KIND.into(), lane: "operator".into(),
        cas_root: Some(record.cas_root), refs: vec![], payload })
}

fn current_guard(scope: &FilingDecisionScope, restrictions: &SourceRestrictions, content: Digest,
    context: &ViewContext<'_>, raw: bool) -> Result<bool, ProverMeasurementError> {
    let field = ScopeId::parse(PROVER_MEASUREMENT_FIELD)?;
    if restrictions.rights.sources().iter().any(|source| !context.usage.sources.get(source)
        .is_some_and(|usage| usage.fields.contains(&field))) { return Ok(false); }
    let output = GuardedOutput { world: &scope.world, label: &restrictions.label, rights: &restrictions.rights,
        existence: &Existence::ContentOnly, digest: content };
    let forms = if raw { vec![DisclosureForm::TypedValue, DisclosureForm::FreeText, DisclosureForm::Artifact] }
        else { vec![DisclosureForm::TypedValue, DisclosureForm::FreeText] };
    for form in forms {
        let mut usage = context.usage.clone(); usage.form = form;
        if !matches!(guard(Some(output.clone()), &ViewContext {
            viewer: context.viewer, policy: context.policy, usage: &usage,
        }, || ()), Ok(Projected::Visible(()))) { return Ok(false); }
    }
    Ok(true)
}

pub(super) fn guard_original_source(
    ledger: &LedgerStore, source: &SyntheticSource, context: &ViewContext<'_>,
) -> Result<bool, ProverMeasurementError> {
    if !current_guard(&source.scope, &source.restrictions, source.content_digest, context, false)? { return Ok(false); }
    let Some(batch) = ledger.batches_for(ContextId::CellSrc).iter().find(|batch| batch.seq == source.committed.seq)
        else { return Ok(false); };
    let records: Vec<_> = batch.deltas.iter().filter(|delta| delta.kind == SOURCE_KIND).collect();
    if records.len() != 1 { return Ok(false); }
    let Ok(value) = json::parse(&records[0].payload) else { return Ok(false); };
    let Ok(original) = read_record(&value) else { return Ok(false); };
    current_guard(&original.scope, &original.restrictions, original.content_digest, context, false)
}

pub(super) fn verify(
    ledger: &LedgerStore, cas: &CasStore, source: &SyntheticSource, context: &ViewContext<'_>,
) -> Result<Projected<Vec<ContextRef>>, ProverMeasurementError> {
    if !guard_original_source(ledger, source, context)? { return Ok(Projected::NotFound); }
    let batch = ledger.batches_for(ContextId::CellSrc).iter().find(|batch| batch.seq == source.committed.seq)
        .ok_or_else(invalid)?;
    if batch.digest() != source.committed.digest || batch.deltas != vec![source_delta(&source.record)?] {
        return Err(invalid());
    }
    let bytes = source_bytes(cas, source)?;
    if bytes.len() as u64 != source.size || hash(&bytes) != source.content_digest
        || &sha256_bytes(&bytes) != source.source_sha256.as_bytes() { return Err(invalid()); }
    let document = document::parse(&bytes, source.source_sha256)?;
    if document.world() != &source.scope.world || document.available != source.available { return Err(invalid()); }
    Ok(Projected::Visible(vec![source.committed]))
}

impl ServiceNode {
    /// Capture original offline Gym observation bytes under the source owner's
    /// actual current policy. This API performs no network operation and does
    /// not reuse or mint an HTTP acquisition receipt.
    pub fn capture_prover_period_source(
        &mut self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, write: &ProverSourceCapture<'_>, context: &ViewContext<'_>,
    ) -> Result<Projected<CapturedProverPeriod>, ProverMeasurementError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?.clone();
        self.sessions.require_role(&session, ServiceRoleCap::Owner)?;
        self.sessions.require_role(&session, ServiceRoleCap::FilingWrite)?;
        self.prover_measurement_context(&session, scope, context)?;
        if session.surface != CallerSurface::Service {
            return Err(AuthError::MintSurface("offline observation capture requires its authenticated service owner".into()).into());
        }
        if scope.principal.as_str() != session.principal_id {
            return Err(AuthError::RoleNotHeld("offline observation owner differs from authenticated principal".into()).into());
        }
        if self.ledger.is_degraded(ContextId::CellSrc).is_some() {
            return Err(ProverMeasurementError::Integrity("synthetic source authority is degraded"));
        }
        if write.bytes.is_empty() || write.bytes.len() > MAX_SOURCE_BYTES || write.key.is_empty() || write.key.len() > 1024 {
            return Err(ProverMeasurementError::Invalid("synthetic source needs bounded original bytes and an idempotency key"));
        }
        let source_sha256 = SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(write.bytes)).to_hex())
            .map_err(|_| invalid())?;
        let content_digest = hash(write.bytes);
        if !current_guard(scope, write.restrictions, content_digest, context, true)? {
            return Ok(Projected::NotFound);
        }
        if write.restrictions.rights.sources().is_empty() || write.restrictions.rights.sources().len() > 64
            || write.restrictions.label.restrictions().len() > 64
            || !write.restrictions.rights.sources().iter().any(|right| right.source.as_bytes() == source_sha256.as_bytes()) {
            return Err(ProverMeasurementError::Invalid("synthetic source policy must bind the exact original source SHA"));
        }
        let document = document::parse(write.bytes, source_sha256)?;
        if document.world() != &scope.world { return Err(ProverMeasurementError::Invalid("synthetic source world differs from owner")); }
        let mut count = 0_usize;
        for batch in self.ledger.batches_for(ContextId::CellSrc) {
            for delta in batch.deltas.iter().filter(|delta| delta.kind == SOURCE_KIND) {
                let value = json::parse(&delta.payload).map_err(|_| invalid())?;
                let record = read_record(&value)?;
                if &record.scope != scope { continue; }
                count += 1;
                if record.key != write.key { continue; }
                let source = SyntheticSource { record, committed: ContextRef {
                    context: ContextId::CellSrc, seq: batch.seq, digest: batch.digest() } };
                if !guard_original_source(&self.ledger, &source, context)? { return Ok(Projected::NotFound); }
                if source.source_sha256 != source_sha256 || source.content_digest != content_digest
                    || source.restrictions != *write.restrictions || source.size != write.bytes.len() as u64 {
                    return Err(ProverMeasurementError::Conflict("synthetic capture key names different original bytes or restrictions"));
                }
                if !matches!(verify(&self.ledger, &self.cas, &source, context)?, Projected::Visible(_)) {
                    return Ok(Projected::NotFound);
                }
                self.publish_prover_source_head()?;
                return Ok(Projected::Visible(CapturedProverPeriod { source, bytes: write.bytes.to_vec() }));
            }
        }
        if count >= MAX_SCOPE_RECORDS { return Err(ProverMeasurementError::Invalid("synthetic capture scope bound reached")); }
        let time = self.observe_record_time().map_err(ProverMeasurementError::Clock)?;
        if time.observed_at() < context.viewer.at() {
            return Err(ProverMeasurementError::Clock("source record precedes its current disclosure check".into()));
        }
        let viewer = ViewerContext::from_resolved(session.world.clone(), context.viewer.recipient().clone(),
            context.viewer.purpose().clone(), time.observed_at());
        if !current_guard(scope, write.restrictions, content_digest, &ViewContext {
            viewer: &viewer, policy: context.policy, usage: context.usage,
        }, true)? { return Ok(Projected::NotFound); }
        let root = self.cas.put_bytes(write.bytes)?.0.root;
        let record = SourceRecord { key: write.key.into(), scope: scope.clone(), source_sha256,
            cas_root: root, content_digest, restrictions: write.restrictions.clone(), size: write.bytes.len() as u64,
            available: document.available };
        read_record(&record_value(&record))?;
        if self.ledger.writer_owner(ContextId::CellSrc).is_none() {
            self.ledger.register_writer(ContextId::CellSrc, "fplined-CELL-SRC");
        }
        let producer = self.ledger.writer_owner(ContextId::CellSrc).ok_or_else(invalid)?.to_owned();
        let head = self.ledger.head(ContextId::CellSrc);
        let receipt = self.ledger.append_batch(ContextId::CellSrc, format!("prover-source-{}", hash(&record_bytes(&record)?)),
            producer, "m1-dev", self.stack_lock_digest, DurabilityClass::Durable, vec![source_delta(&record)?],
            vec![HeadWitness { context: ContextId::CellSrc, subject: "*".into(), expected_seq: head.seq,
                expected_digest: head.digest }], Some(time))?;
        let source = SyntheticSource { record, committed: ContextRef {
            context: ContextId::CellSrc, seq: receipt.seq, digest: receipt.digest } };
        self.publish_prover_source_head()?;
        Ok(Projected::Visible(CapturedProverPeriod { source, bytes: write.bytes.to_vec() }))
    }

    /// Recover the opaque offline source handoff after a restart. This raw-byte
    /// operation requires current artifact permission and complete availability.
    pub fn read_prover_period_source(
        &self, credential: &SessionCredential, peer_uid: u32, scope: &FilingDecisionScope,
        committed: ContextRef, context: &ViewContext<'_>,
    ) -> Result<Projected<CapturedProverPeriod>, ProverMeasurementError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?;
        self.sessions.require_role(session, ServiceRoleCap::OperatorRead)?;
        self.prover_measurement_context(session, scope, context)?;
        if committed.context != ContextId::CellSrc { return Ok(Projected::NotFound); }
        let Some(batch) = self.ledger.batches_for(ContextId::CellSrc).iter().find(|batch| batch.seq == committed.seq)
            else { return Ok(Projected::NotFound); };
        let Some(delta) = batch.deltas.iter().find(|delta| delta.kind == SOURCE_KIND)
            else { return Ok(Projected::NotFound); };
        let Ok(value) = json::parse(&delta.payload) else { return Ok(Projected::NotFound); };
        let Ok(record) = read_record(&value) else { return Ok(Projected::NotFound); };
        if &record.scope != scope || !current_guard(scope, &record.restrictions, record.content_digest, context, true)? {
            return Ok(Projected::NotFound);
        }
        let mut ready = BTreeMap::new();
        if !record.available.available_by(context.viewer.at())
            || !crate::filing_store::operationally_available(&self.ledger, committed, context.viewer.at(), &mut ready) {
            return Ok(Projected::NotFound);
        }
        let source = SyntheticSource { record, committed };
        if !matches!(verify(&self.ledger, &self.cas, &source, context)?, Projected::Visible(_)) {
            return Ok(Projected::NotFound);
        }
        let bytes = source_bytes(&self.cas, &source)?;
        Ok(Projected::Visible(CapturedProverPeriod { source, bytes }))
    }

    fn publish_prover_source_head(&mut self) -> Result<(), ProverMeasurementError> {
        let head = self.ledger.head(ContextId::CellSrc);
        self.supervisor.record_verified_commit(ContextId::CellSrc.as_str(), head.seq)
            .map_err(|e| ProverMeasurementError::Publication(e.to_string()))?;
        if self.latest_anchor_id.as_deref().and_then(|id| self.anchor_at(id))
            .is_some_and(|anchor| anchor.contexts.get(&ContextId::CellSrc).is_some_and(|h| *h == head)) {
            return Ok(());
        }
        let time = self.ledger.all_heads().keys().filter_map(|context|
            self.ledger.batches_for(*context).last().map(|batch| batch.record_time))
            .max_by_key(|time| time.observed_at()).ok_or_else(invalid)?;
        self.publish_current_anchor_with_evidence(time).map_err(ProverMeasurementError::Publication)?;
        Ok(())
    }
}
