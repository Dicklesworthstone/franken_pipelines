//! Bounded authority metadata for an actually observed native invocation.
//! Raw arguments, endpoints, headers and body bytes are deliberately absent.
use super::*;
use fpline_ledger::{ContextId, DeltaRecord, HeadWitness};
use fpline_runtime::storage::DurabilityClass;

const KIND: &str = "harvest.transport.execution";
const SCHEMA: &str = "fpline.harvest.native-execution/1";
const LIMIT: usize = 65_536;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Summary {
    count: u64, sha256: SourceSha256, blake3: Digest, overflow: bool, failed: bool,
}
impl Summary {
    fn from_stream(stream: Option<&process::StreamBytes>) -> Result<Self,TransportError> {
        let bytes = stream.map_or(&[][..], |s| s.bytes.as_slice());
        Ok(Self { count: bytes.len() as u64, sha256: SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).map_err(|_| failure())?, blake3: hash(bytes),
            overflow: stream.is_some_and(|s| s.overflow), failed: stream.is_some_and(|s| s.failed) })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Data {
    world: WorldId, principal: ScopeId, request: Digest, plan: Digest, request_input: Digest,
    reserved: ContextRef, invocation: Digest, profile: HttpsClientProfile,
    endpoint_digest: Digest, headers_digest: Digest, protocol: String,
    started: Instant, deadline: Instant, ended: Instant, elapsed_ms: u64,
    pid: Option<u32>, end: InvocationEnd, stop: ExecutionStop,
    body: Summary, headers: Summary, status: Option<u16>, response_complete: bool,
    safe_reconcile_after: Option<Instant>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct StoredExecution {
    pub receipt: ExecutionReceipt,
    data: Data,
    bytes: Vec<u8>,
}
impl StoredExecution {
    pub fn termination(&self) -> TerminatedInvocation {
        TerminatedInvocation { request_id: self.data.request, reserved: self.data.reserved,
            invocation: self.data.invocation, started_at: self.data.started, deadline: self.data.deadline,
            ended_at: self.data.ended, end: self.data.end, evidence: self.bytes.clone() }
    }
    pub fn can_reconcile(&self, now: Instant) -> bool {
        self.data.safe_reconcile_after.is_some_and(|deadline| deadline <= now)
    }
    pub fn ended_at(&self) -> Instant { self.data.ended }
}

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(k,v)| (k.into(),v)).collect())
}
fn text(v: impl ToString) -> JsonValue { JsonValue::string(v.to_string()) }
fn number(v: impl ToString) -> JsonValue { JsonValue::Number(v.to_string()) }
fn optional<T>(v: Option<T>, f: impl FnOnce(T)->JsonValue) -> JsonValue { v.map_or(JsonValue::Null,f) }
fn failure() -> TransportError { TransportError::Integrity("invalid retained native execution evidence") }
fn get<'a>(v: &'a JsonValue, key: &str) -> Result<&'a JsonValue,TransportError> { v.get(key).ok_or_else(failure) }
fn string(v: &JsonValue) -> Result<&str,TransportError> { v.as_str().filter(|v| v.len() <= 4096).ok_or_else(failure) }
fn field<'a>(v: &'a JsonValue,key: &str) -> Result<&'a str,TransportError> { string(get(v,key)?) }
fn integer<T: std::str::FromStr + ToString>(v: &JsonValue) -> Result<T,TransportError> {
    let JsonValue::Number(s) = v else { return Err(failure()); };
    let n: T = s.parse().map_err(|_| failure())?;
    if n.to_string() != *s { return Err(failure()); } Ok(n)
}
fn boolean(v: &JsonValue) -> Result<bool,TransportError> { match v { JsonValue::Bool(b)=>Ok(*b), _=>Err(failure()) } }
fn dig(v: &JsonValue) -> Result<Digest,TransportError> { Digest::parse_hex(string(v)?).map_err(|_| failure()) }
fn opt<T>(v: &JsonValue, f: impl FnOnce(&JsonValue)->Result<T,TransportError>) -> Result<Option<T>,TransportError> {
    if v == &JsonValue::Null { Ok(None) } else { f(v).map(Some) }
}
fn instant(v: &JsonValue) -> Result<Instant,TransportError> { integer(v).map(Instant::from_unix_seconds) }

fn profile(p: &HttpsClientProfile) -> JsonValue {
    object([("contract",text("linux-open-inode-curl-http1-identity/1")), ("path",text(&p.canonical_path)),
        ("version",text(&p.version)), ("sha256",text(p.executable_sha256.to_hex())), ("blake3",text(p.executable_blake3)),
        ("inventory",text(p.inventory_receipt)), ("user_agent",text(&p.user_agent)),
        ("origins",JsonValue::Array(p.allowed_origins.iter().map(text).collect())),
        ("connect_seconds",number(p.connect_timeout_seconds)), ("total_seconds",number(p.total_timeout_seconds)),
        ("body_limit",number(p.max_body_bytes)), ("header_limit",number(p.max_header_bytes))])
}
pub(super) fn profile_bytes(p: &HttpsClientProfile) -> Result<Vec<u8>,TransportError> {
    json::encode(&profile(p)).map_err(|_| TransportError::Invalid("client profile exceeds canonical bounds"))
}
fn read_profile(v: &JsonValue) -> Result<HttpsClientProfile,TransportError> {
    if field(v,"contract")? != "linux-open-inode-curl-http1-identity/1" { return Err(failure()); }
    let JsonValue::Array(origins) = get(v,"origins")? else { return Err(failure()); };
    if origins.len() > 64 { return Err(failure()); }
    let p = HttpsClientProfile { canonical_path: field(v,"path")?.into(), version: field(v,"version")?.into(),
        executable_sha256: SourceSha256::parse_hex(field(v,"sha256")?).map_err(|_| failure())?,
        executable_blake3: dig(get(v,"blake3")?)?, inventory_receipt: dig(get(v,"inventory")?)?,
        user_agent: field(v,"user_agent")?.into(), allowed_origins: origins.iter().map(|v| string(v).map(str::to_owned)).collect::<Result<_,_>>()?,
        connect_timeout_seconds: integer(get(v,"connect_seconds")?)?, total_timeout_seconds: integer(get(v,"total_seconds")?)?,
        max_body_bytes: integer(get(v,"body_limit")?)?, max_header_bytes: integer(get(v,"header_limit")?)? };
    p.validate().map_err(|_| failure())?; Ok(p)
}
fn reference(r: ContextRef) -> JsonValue { object([("context",text(r.context.as_str())), ("seq",number(r.seq)), ("digest",text(r.digest))]) }
fn read_reference(v: &JsonValue) -> Result<ContextRef,TransportError> {
    Ok(ContextRef { context: ContextId::parse(field(v,"context")?).ok_or_else(failure)?,
        seq: integer(get(v,"seq")?)?, digest: dig(get(v,"digest")?)? })
}
fn summary(s: &Summary) -> JsonValue { object([("count",number(s.count)), ("sha256",text(s.sha256.to_hex())),
    ("blake3",text(s.blake3)), ("overflow",JsonValue::Bool(s.overflow)), ("failed",JsonValue::Bool(s.failed))]) }
fn read_summary(v: &JsonValue) -> Result<Summary,TransportError> {
    Ok(Summary { count: integer(get(v,"count")?)?, sha256: SourceSha256::parse_hex(field(v,"sha256")?).map_err(|_| failure())?,
        blake3: dig(get(v,"blake3")?)?, overflow: boolean(get(v,"overflow")?)?, failed: boolean(get(v,"failed")?)? })
}
fn end(e: InvocationEnd) -> JsonValue {
    let (kind, value) = match e { InvocationEnd::TransportReturned => ("returned",None),
        InvocationEnd::ProcessExited { code } => ("exited",Some(code)), InvocationEnd::ProcessReaped { signal } => ("reaped",Some(signal)) };
    object([("kind",text(kind)), ("value",optional(value,number))])
}
fn read_end(v: &JsonValue) -> Result<InvocationEnd,TransportError> {
    match (field(v,"kind")?,opt(get(v,"value")?,integer::<u8>)?) {
        ("returned",None)=>Ok(InvocationEnd::TransportReturned), ("exited",Some(code))=>Ok(InvocationEnd::ProcessExited { code }),
        ("reaped",Some(signal)) if signal > 0=>Ok(InvocationEnd::ProcessReaped { signal }), _=>Err(failure()),
    }
}
fn stop(s: ExecutionStop) -> &'static str { match s { ExecutionStop::Returned=>"returned", ExecutionStop::Deadline=>"deadline",
    ExecutionStop::BodyLimit=>"body_limit", ExecutionStop::HeaderLimit=>"header_limit", ExecutionStop::PipeFailure=>"pipe_failure",
    ExecutionStop::ObservationFailure=>"observation_failure", ExecutionStop::SpawnFailure=>"spawn_failure" } }
fn read_stop(v: &JsonValue) -> Result<ExecutionStop,TransportError> {
    Ok(match string(v)? { "returned"=>ExecutionStop::Returned, "deadline"=>ExecutionStop::Deadline, "body_limit"=>ExecutionStop::BodyLimit,
        "header_limit"=>ExecutionStop::HeaderLimit, "pipe_failure"=>ExecutionStop::PipeFailure, "observation_failure"=>ExecutionStop::ObservationFailure,
        "spawn_failure"=>ExecutionStop::SpawnFailure, _=>return Err(failure()) })
}
fn invocation(world: &WorldId, principal: &ScopeId, reserved: ContextRef,
    profile: &HttpsClientProfile, pid: Option<u32>,
) -> Result<Digest,TransportError> {
    let bytes=json::encode(&JsonValue::Array(vec![text("fpline.native-invocation/1"),text(world),
        text(principal.as_str()),reference(reserved),text(profile.fingerprint()?),optional(pid,number)])).map_err(|_| failure())?;
    Ok(hash(&bytes))
}
fn protocol_valid(protocol: &str) -> bool {
    protocol == "https" || cfg!(test) && protocol == "test_loopback_http"
}
fn encode(d: &Data) -> Result<Vec<u8>,TransportError> {
    let v = object([("schema",text(SCHEMA)), ("world",text(&d.world)), ("principal",text(d.principal.as_str())),
        ("request",text(d.request)), ("plan",text(d.plan)), ("request_input",text(d.request_input)), ("reserved",reference(d.reserved)),
        ("invocation",text(d.invocation)), ("profile",profile(&d.profile)), ("endpoint_digest",text(d.endpoint_digest)),
        ("headers_digest",text(d.headers_digest)), ("protocol",text(&d.protocol)), ("started",number(d.started.unix_seconds())),
        ("deadline",number(d.deadline.unix_seconds())), ("ended",number(d.ended.unix_seconds())), ("elapsed_ms",number(d.elapsed_ms)),
        ("pid",optional(d.pid,number)), ("end",end(d.end)), ("stop",text(stop(d.stop))), ("body",summary(&d.body)), ("headers",summary(&d.headers)),
        ("status",optional(d.status,number)), ("response_complete",JsonValue::Bool(d.response_complete)),
        ("safe_reconcile_after",optional(d.safe_reconcile_after,|t| number(t.unix_seconds()))) ]);
    let bytes = json::encode(&v).map_err(|_| failure())?;
    if bytes.len() > LIMIT { return Err(failure()); } Ok(bytes)
}
fn decode(bytes: &[u8]) -> Result<Data,TransportError> {
    if bytes.len() > LIMIT { return Err(failure()); }
    let v = json::parse(bytes).map_err(|_| failure())?;
    if field(&v,"schema")? != SCHEMA { return Err(failure()); }
    let d = Data { world: WorldId::parse(field(&v,"world")?).map_err(|_| failure())?, principal: ScopeId::parse(field(&v,"principal")?)?,
        request:dig(get(&v,"request")?)?, plan:dig(get(&v,"plan")?)?, request_input:dig(get(&v,"request_input")?)?,
        reserved:read_reference(get(&v,"reserved")?)?, invocation:dig(get(&v,"invocation")?)?, profile:read_profile(get(&v,"profile")?)?,
        endpoint_digest:dig(get(&v,"endpoint_digest")?)?, headers_digest:dig(get(&v,"headers_digest")?)?, protocol:field(&v,"protocol")?.into(),
        started:instant(get(&v,"started")?)?, deadline:instant(get(&v,"deadline")?)?, ended:instant(get(&v,"ended")?)?,
        elapsed_ms:integer(get(&v,"elapsed_ms")?)?, pid:opt(get(&v,"pid")?,integer::<u32>)?, end:read_end(get(&v,"end")?)?,
        stop:read_stop(get(&v,"stop")?)?, body:read_summary(get(&v,"body")?)?, headers:read_summary(get(&v,"headers")?)?,
        status:opt(get(&v,"status")?,integer::<u16>)?, response_complete:boolean(get(&v,"response_complete")?)?,
        safe_reconcile_after:opt(get(&v,"safe_reconcile_after")?,instant)? };
    let duration = d.deadline.unix_seconds().checked_sub(d.started.unix_seconds()).ok_or_else(failure)?;
    if encode(&d)? != bytes || d.reserved.context != ContextId::CellSrc || d.reserved.seq == 0
        || d.invocation == Digest::from_bytes([0;32]) || d.invocation != invocation(&d.world,&d.principal,d.reserved,&d.profile,d.pid)?
        || duration != d.profile.total_timeout_seconds as i64 || d.ended < d.started
        || d.body.count > d.profile.max_body_bytes as u64 + 1 || d.headers.count > d.profile.max_header_bytes as u64 + 1
        || d.body.overflow != (d.body.count > d.profile.max_body_bytes as u64)
        || d.headers.overflow != (d.headers.count > d.profile.max_header_bytes as u64)
        || d.pid == Some(0) || d.pid.is_none() != (d.stop == ExecutionStop::SpawnFailure)
        || (d.pid.is_none() && (d.end != InvocationEnd::TransportReturned || d.body.count != 0 || d.headers.count != 0))
        || (d.pid.is_some() && d.end == InvocationEnd::TransportReturned)
        || d.status.is_some_and(|s| !(200..=599).contains(&s))
        || d.status.is_some() && d.headers.count == 0
        || (d.headers.overflow || d.headers.failed) && (d.status.is_some() || d.safe_reconcile_after.is_some())
        || d.status.is_none() && (d.headers.count > 0 || d.body.count > 0) && d.safe_reconcile_after.is_some()
        || d.pid.is_none() && d.safe_reconcile_after != Some(d.ended)
        || d.response_complete && (d.status.is_none() || d.stop != ExecutionStop::Returned || d.end != (InvocationEnd::ProcessExited { code: 0 })
            || d.body.overflow || d.body.failed || d.headers.overflow || d.headers.failed)
        || d.safe_reconcile_after.is_some_and(|t| t < d.ended)
        || !protocol_valid(&d.protocol) { return Err(failure()); }
    Ok(d)
}

fn terminal(active: &Active) -> Result<(Option<u32>,InvocationEnd,ExecutionStop,u64),TransportError> {
    if active.spawn_failed { return Ok((None,InvocationEnd::TransportReturned,ExecutionStop::SpawnFailure,0)); }
    let done = active.completed.as_ref().ok_or(TransportError::TerminationUncertain)?;
    if let Some(code) = done.status.code() {
        let code = u8::try_from(code).map_err(|_| failure())?;
        return Ok((Some(done.pid),InvocationEnd::ProcessExited { code },done.stop,done.elapsed_ms));
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        let signal = done.status.signal().and_then(|s| u8::try_from(s).ok()).filter(|s| *s > 0).ok_or_else(failure)?;
        Ok((Some(done.pid),InvocationEnd::ProcessReaped { signal },done.stop,done.elapsed_ms))
    }
    #[cfg(not(unix))]
    Err(TransportError::UnsupportedClient)
}
fn receipt(data: &Data, bytes: &[u8], committed: ContextRef) -> Result<ExecutionReceipt,TransportError> {
    Ok(ExecutionReceipt { committed, evidence_digest:hash(bytes), invocation:data.invocation, request_id:data.request,
        reserved:data.reserved, profile:data.profile.fingerprint()?, end:data.end, stop:data.stop,
        observed_body_bytes:data.body.count, observed_header_bytes:data.headers.count })
}

/// Caller has authenticated and resolved current policy. This only records
/// bounded execution metadata about its own already reserved/terminated child.
pub(super) fn retain(node: &mut ServiceNode, active: &Active, client: &HttpsClientProfile,
    protocol: &str, headers: &Headers, time: TimeEvidence,
) -> Result<StoredExecution,TransportError> {
    let (pid,end,stop,elapsed_ms) = terminal(active)?;
    let prepared = active.request.prepared();
    let h = prepared.headers();
    let request_headers = json::encode(&JsonValue::Array(vec![text(h.user_agent()),text(h.accept_encoding()),
        optional(h.if_none_match(),text),optional(h.if_modified_since(),text)])).map_err(|_| failure())?;
    let data = Data { world:active.world.clone(),principal:active.principal.clone(),request:active.request.request_id(),plan:active.plan,
        request_input:active.request_digest,reserved:active.request.reserved(),
        invocation:invocation(&active.world,&active.principal,active.request.reserved(),client,pid)?,profile:client.clone(),
        endpoint_digest:hash(prepared.dispatch().endpoint().as_bytes()),headers_digest:hash(&request_headers),protocol:protocol.into(),
        started:active.started_at,deadline:active.deadline,ended:time.observed_at(),elapsed_ms,pid,end,stop,
        body:Summary::from_stream(active.completed.as_ref().map(|v| &v.body))?,headers:Summary::from_stream(active.completed.as_ref().map(|v| &v.headers))?,
        status:headers.status(),response_complete:active.completed.as_ref().is_some_and(|v| v.status.success()
            && v.stop == ExecutionStop::Returned && !v.body.overflow && !v.body.failed && !v.headers.overflow && !v.headers.failed && headers.status().is_some()),
        safe_reconcile_after:headers.recovery_after(time.observed_at()) };
    let bytes = encode(&data)?;
    // Ensure every retained field can be recovered before the first CAS write.
    if decode(&bytes)? != data { return Err(failure()); }
    if let Some(old) = find(node,&active.world,&active.principal,active.request.request_id(),active.plan,active.request_digest)? {
        if old.bytes != bytes { return Err(TransportError::Conflict("native invocation already has different terminal evidence")); } return Ok(old);
    }
    let head = node.ledger.head(ContextId::CellSrc);
    let reserved = node.ledger.batches_for(ContextId::CellSrc).iter().find(|b| b.seq == data.reserved.seq).ok_or_else(failure)?;
    if reserved.digest() != data.reserved.digest || reserved.record_time.observed_at() > data.started
        || node.ledger.all_heads().keys().any(|c| node.ledger.batches_for(*c).last().is_some_and(|b| b.record_time.observed_at() > time.observed_at())) {
        return Err(failure());
    }
    let producer = node.ledger.writer_owner(ContextId::CellSrc).ok_or_else(failure)?.to_owned();
    let root = node.cas.put_bytes(&bytes).map_err(CaptureError::from)?.0.root;
    let committed = node.ledger.append_batch(ContextId::CellSrc,format!("transport-{}",hash(&bytes)),producer,"m0-dev",
        node.stack_lock_digest,DurabilityClass::Durable,vec![DeltaRecord { subject:data.request.to_hex(),kind:KIND.into(),lane:"harvest".into(),
            cas_root:Some(root),refs:vec![data.reserved],payload:bytes.clone() }],
        vec![HeadWitness { context:ContextId::CellSrc,subject:"*".into(),expected_seq:head.seq,expected_digest:head.digest }],Some(time)).map_err(CaptureError::from)?;
    let committed = ContextRef { context:committed.context,seq:committed.seq,digest:committed.digest };
    Ok(StoredExecution { receipt:receipt(&data,&bytes,committed)?,data,bytes })
}

/// Private lookup: only after current admission AND the retained reservation's
/// disclosure guard succeeded through GovernedCaptureStore::prepare. It must
/// never be exposed as a raw execution-CAS or arbitrary-reference read API.
pub(super) fn find(node: &ServiceNode, world: &WorldId, principal: &ScopeId, request: Digest,
    plan: Digest, input: Digest,
) -> Result<Option<StoredExecution>,TransportError> {
    let mut found = None;
    for batch in node.ledger.batches_for(ContextId::CellSrc) {
        for delta in batch.deltas.iter().filter(|d| d.kind == KIND && d.subject == request.to_hex()) {
            if found.is_some() || batch.deltas.len() != 1 || delta.lane != "harvest" { return Err(failure()); }
            // Ledger metadata is authenticated before its referenced CAS bytes.
            let data = decode(&delta.payload)?;
            if data.world != *world || data.principal != *principal || data.request != request || data.plan != plan || data.request_input != input
                || delta.refs != vec![data.reserved] || data.reserved.seq >= batch.seq || data.ended != batch.record_time.observed_at() {
                return Err(failure());
            }
            let source = node.ledger.batches_for(ContextId::CellSrc).iter().find(|b| b.seq == data.reserved.seq).ok_or_else(failure)?;
            if source.digest() != data.reserved.digest || source.record_time.observed_at() > data.started
                || source.producer != batch.producer { return Err(failure()); }
            let original=source.deltas.iter().find(|d| d.kind == "harvest.store.event" && d.subject == request.to_hex()).ok_or_else(failure)?;
            // prepare already verified the full canonical store transition. Tie
            // this audit to that exact dispatch, rather than any source batch.
            let event=json::parse(&original.payload).map_err(|_| failure())?;
            let dispatch=get(&event,"record")?;
            let admission=get(dispatch,"admission")?;
            if field(&event,"schema")? != "fpline.harvest-store/1" || field(&event,"kind")? != "dispatch"
                || field(&event,"world")? != data.world.to_string() || field(&event,"principal")? != data.principal.as_str()
                || dig(get(dispatch,"request_id")?)? != data.request || dig(get(dispatch,"plan")?)? != data.plan
                || dig(get(admission,"request")?)? != data.request_input
                || hash(field(admission,"endpoint")?.as_bytes()) != data.endpoint_digest { return Err(failure()); }
            let root=delta.cas_root.ok_or_else(failure)?;
            let manifest=node.cas.verify_object(root).map_err(CaptureError::from)?;
            if manifest.total_bytes != delta.payload.len() as u64 || manifest.total_bytes > LIMIT as u64 { return Err(failure()); }
            let (_,bytes) = node.cas.get_verified(root).map_err(CaptureError::from)?;
            if bytes != delta.payload { return Err(failure()); }
            let committed = ContextRef { context:ContextId::CellSrc,seq:batch.seq,digest:batch.digest() };
            found = Some(StoredExecution { receipt:receipt(&data,&bytes,committed)?,data,bytes });
        }
    }
    Ok(found)
}
