//! Real native curl + TCP loopback regressions. Source grants and record clocks
//! are explicitly synthetic; plain loopback HTTP is not a TLS/source qualification.
#![cfg(target_os = "linux")]

#[path = "../../../fpline-harvest/tests/source_common/mod.rs"]
mod source_common;
use super::*;
use crate::clock::RecordClock;
use fpline_claim::{EntitlementAccess, EntitlementGrant, Label, Restriction, ViewerContext};
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlanSpec,
    governor::{Governor, HostClass, HostConfig}};
use fpline_ledger::ContextId;
use fpline_time::{TimeInterval, TimeSource};
use source_common::{Fixture, at, digest, id, visible, world};
use std::{collections::{BTreeMap, VecDeque}, fs, io::Write,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener},
    path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering}},
    thread, time::{Instant as Monotonic, SystemTime, UNIX_EPOCH}};

fn scratch(label: &str) -> PathBuf {
    static NEXT: AtomicU64=AtomicU64::new(0);
    std::env::temp_dir().join(format!("fpline-real-transport-{label}-{}-{}-{}",std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,Ordering::Relaxed)))
}
#[derive(Clone)]
struct Clock { seconds:Arc<AtomicI64>, fail:Arc<AtomicBool> }
impl Clock {
    fn new() -> Self { Self { seconds:Arc::new(AtomicI64::new(0)),fail:Arc::new(AtomicBool::new(false)) } }
}
impl RecordClock for Clock {
    fn observe(&self) -> Result<TimeEvidence,String> {
        if self.fail.load(Ordering::SeqCst) { return Err("synthetic record clock unavailable".into()); }
        TimeEvidence::new(TimeSource::Ntp,at(self.seconds.load(Ordering::SeqCst)),Some(0)).map_err(|e| e.to_string())
    }
}
#[derive(Clone, Copy, Eq, PartialEq)]
enum Completion { Normal, Revoke, Pause }
struct Owner { fixture:Fixture, completion:Completion }
impl HarvestPolicyResolver for Owner {
    fn with_current<T>(&mut self, phase:PolicyPhase,time:TimeEvidence,
        operation:impl FnOnce(&SourceCatalog,&SourcePolicy,&ViewContext<'_>)->Result<T,TransportError>,
    ) -> Result<T,TransportError> {
        self.fixture.viewer=ViewerContext::from_resolved(world(),Recipient::Principal(id("reader")),id("analysis"),time.observed_at());
        if phase == PolicyPhase::Completion {
            match self.completion {
                Completion::Pause=>return Err(TransportError::Runtime("synthetic interruption before terminal recording".into())),
                Completion::Revoke=>{
                    self.fixture.current_rights.clear(); self.fixture.refresh_disclosure(2); self.completion=Completion::Normal;
                },
                Completion::Normal=>{},
            }
        }
        operation(&self.fixture.catalog,&self.fixture.policy(),&self.fixture.context())
    }
}
fn config() -> GovernorConfig {
    GovernorConfig::new(vec![HostConfig { host:"example.invalid".into(),class:HostClass::FederalBulk,
        initial_backoff_seconds:2,maximum_backoff_seconds:16 }],digest("real native transport budget")).unwrap()
}
fn plan(fixture:&Fixture) -> (HarvestPlan,SourceRequest) {
    plan_generation(fixture,1)
}
fn plan_generation(fixture:&Fixture,generation:u64) -> (HarvestPlan,SourceRequest) {
    let mut retry=fixture.request_spec.clone(); retry.action=Some(AcquisitionAction::Retry);
    let retry=SourceRequest::new(retry).unwrap();
    let plan=visible(HarvestPlan::prepare(HarvestPlanSpec { dataset:id("native-loopback-fixture"),action:AcquisitionAction::Fetch,
        window:TimeInterval::new(at(0),at(3600)).unwrap(),cadence:HarvestCadence::EverySeconds(10),coordinate:"2026-11-30".into(),
        generation,client:"fpline-source".into(),governor_config:config().fingerprint(),conditional_get:ConditionalGet::IfAvailable,
        requests:vec![fixture.request(),retry.clone()] },&fixture.catalog,&fixture.policy(),&fixture.context()));
    (plan,retry)
}
fn fixture(bodies:&[&[u8]]) -> Fixture {
    let mut fixture=Fixture::one();
    let hashes=bodies.iter().map(|b| hash(b)).collect::<Vec<_>>();
    for grant in &mut fixture.current_rights { grant.byte_objects.extend(hashes.iter().copied()); }
    for permission in &mut fixture.spec.permissions { permission.rights.byte_objects.extend(hashes.iter().copied()); }
    fixture.refresh_disclosure(1); fixture
}
fn native_profile() -> HttpsClientProfile {
    let path=["/usr/bin/curl","/usr/local/bin/curl"].into_iter().find(|p| {
        Path::new(p).is_file() && fs::canonicalize(p).is_ok_and(|v| v == Path::new(p))
    }).expect("the real native-transport regression requires an installed supported curl");
    let bytes=fs::read(path).unwrap();
    let version=Command::new(path).arg("--disable").arg("--version").env_clear().output().unwrap();
    assert!(version.status.success());
    HttpsClientProfile { canonical_path:path.into(),version:std::str::from_utf8(&version.stdout).unwrap().lines().next().unwrap().into(),
        executable_sha256:SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(&bytes)).to_hex()).unwrap(),
        executable_blake3:hash(&bytes),inventory_receipt:digest("synthetic test executable inventory"),
        user_agent:"fpline-source".into(),allowed_origins:BTreeSet::from(["https://example.invalid".into()]),
        connect_timeout_seconds:1,total_timeout_seconds:3,max_body_bytes:1024,max_header_bytes:4096 }
}
fn native_client(profile:HttpsClientProfile,address:SocketAddrV4) -> PinnedHttpsClient {
    let approved=profile.fingerprint().unwrap();
    let mut client=PinnedHttpsClient::new(profile,approved).unwrap();
    client.loopback=Some(address); client
}
fn open(dir:&Path,clock:&Clock) -> ServiceNode {
    ServiceNode::open_with_clock(ProcessRole::Harvester,dir,world(),[96;32],None,Box::new(clock.clone())).unwrap()
}
fn credential(node:&mut ServiceNode) -> SessionCredential {
    node.sessions_mut().issue("reader",[ServiceRoleCap::Harvester].into_iter().collect(),CallerSurface::Service,"fplined",501)
}
struct Rig { dir:PathBuf,node:ServiceNode,credential:SessionCredential,clock:Clock,owner:Owner,plan:HarvestPlan,retry:SourceRequest }
impl Rig {
    fn new(fixture:Fixture) -> Self {
        let (plan,retry)=plan(&fixture); let clock=Clock::new(); let dir=scratch("owner");
        let mut node=open(&dir,&clock); let credential=credential(&mut node);
        Self { dir,node,credential,clock,owner:Owner { fixture,completion:Completion::Normal },plan,retry }
    }
    fn run(&mut self,client:&mut PinnedHttpsClient,slot:u64,ordinal:u32) -> Result<Projected<HarvestAttemptResult>,TransportError> {
        let request=if ordinal == 0 { self.owner.fixture.request() } else { self.retry.clone() };
        self.node.run_harvest_attempt(&self.credential,501,client,&HarvestAttempt {
            plan:&self.plan,request:&request,slot,attempt:ordinal,pipeline_day:None,governor:config(),governor_started_at:at(0),
        },&mut self.owner)
    }
    fn reopen(self) -> Self {
        let Self { dir,node,clock,owner,plan,retry,.. }=self; drop(node);
        // On Linux, sibling parallel tests spawning curl can transiently inherit the
        // O_CLOEXEC ledger lock FD during the brief fork..execve window. Retry briefly
        // only on StoreLocked after explicitly dropping our own handle.
        let mut node = None;
        for attempt in 0..20 {
            match ServiceNode::open_with_clock(ProcessRole::Harvester,&dir,world(),[96;32],None,Box::new(clock.clone())) {
                Ok(opened) => { node = Some(opened); break; }
                Err(err) if err.to_string().contains("FPLINE-REF-542") && attempt + 1 < 20 => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(err) => panic!("reopen failed: {err}"),
            }
        }
        let mut node = node.unwrap();
        let credential=credential(&mut node);
        Self { dir,node,credential,clock,owner,plan,retry }
    }
    fn raw_rows(&self) -> usize {
        self.node.ledger.batches_for(ContextId::CellSrc).iter().flat_map(|b| &b.deltas).filter(|d| d.kind == "harvest.store.raw").count()
    }
    fn executions(&self) -> usize {
        self.node.ledger.batches_for(ContextId::CellSrc).iter().flat_map(|b| &b.deltas).filter(|d| d.kind == "harvest.transport.execution").count()
    }
    fn governor(&self) -> Governor {
        let delta=self.node.ledger.batches_for(ContextId::CellSrc).iter().rev().flat_map(|b| &b.deltas)
            .find(|d| d.kind == "harvest.store.governor.after").unwrap();
        Governor::restore(config(),&self.node.cas.get_verified(delta.cas_root.unwrap()).unwrap().1).unwrap()
    }
}
enum Reply { Bytes(Vec<u8>), Slow(Duration) }
struct Server {
    address:SocketAddrV4, requests:Arc<Mutex<Vec<String>>>, stop:Arc<AtomicBool>, thread:Option<thread::JoinHandle<()>>,
}
impl Server {
    fn new(replies:Vec<Reply>,hook:Option<Arc<dyn Fn()+Send+Sync>>) -> Self {
        let listener=TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST,0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let SocketAddr::V4(address)=listener.local_addr().unwrap() else { panic!("expected IPv4 loopback"); };
        let requests=Arc::new(Mutex::new(Vec::new())); let stop=Arc::new(AtomicBool::new(false));
        let collected=requests.clone(); let stopped=stop.clone();
        let thread=thread::spawn(move || {
            let deadline=Monotonic::now()+Duration::from_secs(15);
            let mut replies=VecDeque::from(replies);
            while !stopped.load(Ordering::SeqCst) && Monotonic::now() < deadline {
                let (mut stream,_)=match listener.accept() {
                    Ok(v)=>v,Err(e) if e.kind() == std::io::ErrorKind::WouldBlock=>{ thread::sleep(Duration::from_millis(5));continue; },
                    Err(e)=>panic!("loopback accept: {e}"),
                };
                stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                stream.set_write_timeout(Some(Duration::from_secs(2))).unwrap();
                let mut request=Vec::new(); let mut byte=[0;1];
                while !request.ends_with(b"\r\n\r\n") && request.len() < 16_384 {
                    match stream.read(&mut byte) { Ok(1)=>request.push(byte[0]),_=>break }
                }
                collected.lock().unwrap().push(String::from_utf8(request).unwrap());
                if let Some(hook)=&hook { hook(); }
                match replies.pop_front().expect("native transport issued an unexpected extra request") {
                    Reply::Bytes(bytes)=>{ let _=stream.write_all(&bytes); },
                    Reply::Slow(duration)=>thread::sleep(duration),
                }
            }
        });
        Self { address,requests,stop,thread:Some(thread) }
    }
    fn count(&self) -> usize { self.requests.lock().unwrap().len() }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true,Ordering::SeqCst);
        if let Some(worker)=self.thread.take() { worker.join().unwrap(); }
    }
}
fn response(status:u16,headers:&[(&str,&str)],body:&[u8]) -> Vec<u8> {
    let mut bytes=if status==304 && body.is_empty() {
        format!("HTTP/1.1 {status} Fixture\r\nConnection: close\r\n").into_bytes()
    } else {
        format!("HTTP/1.1 {status} Fixture\r\nContent-Length: {}\r\nConnection: close\r\n",body.len()).into_bytes()
    };
    for (name,value) in headers { bytes.extend_from_slice(format!("{name}: {value}\r\n").as_bytes()); }
    bytes.extend_from_slice(b"\r\n");bytes.extend_from_slice(body);bytes
}
fn recorded(result:Projected<HarvestAttemptResult>) -> (CaptureReceipt,ExecutionReceipt,bool) {
    match result { Projected::Visible(HarvestAttemptResult::Recorded { capture,execution:Some(execution),already_recorded })=>(capture,execution,already_recorded),
        other=>panic!("expected recorded execution: {other:?}") }
}
fn inventory(path:&Path) -> BTreeMap<PathBuf,Digest> {
    fn walk(path:&Path,rows:&mut BTreeMap<PathBuf,Digest>) {
        for entry in fs::read_dir(path).unwrap() {
            let path=entry.unwrap().path();
            if path.is_dir() { walk(&path,rows); } else { rows.insert(path.clone(),hash(&fs::read(path).unwrap())); }
        }
    }
    let mut rows=BTreeMap::new();walk(path,&mut rows);rows
}

#[test]
fn real_http_capture_has_terminal_evidence_before_raw_and_replay_uses_no_process() {
    let body=b"value\n7\n";
    let server=Server::new(vec![Reply::Bytes(response(200,&[("Content-Type","text/csv"),("ETag","\"first\"")],body))],None);
    let mut rig=Rig::new(fixture(&[body])); let profile=native_profile();
    let mut client=native_client(profile.clone(),server.address);
    let (capture,execution,already)=recorded(rig.run(&mut client,0,0).unwrap());
    assert!(!already); assert_eq!(capture.status,Some(200)); assert_eq!(server.count(),1);
    assert_eq!(execution.end,InvocationEnd::ProcessExited { code:0 });
    assert!(execution.reserved.seq < execution.committed.seq && execution.committed.seq < capture.committed.seq);
    assert_eq!(execution.observed_body_bytes,body.len() as u64);
    let raw=capture.raw.clone().expect("actual bytes admitted");
    assert_eq!(raw.content_digest,hash(body));
    assert_eq!(raw.source_sha256.as_bytes(),&sha256_bytes(body));
    assert_eq!(rig.raw_rows(),1); assert_eq!(rig.executions(),1);
    assert!(rig.governor().pending(capture.request_id).is_none());
    let request=rig.owner.fixture.request().replay_open().unwrap();
    let value=rig.node.with_governed_capture(id("reader"),config(),at(0),|store|
        store.read_raw(&raw,&request,&rig.owner.fixture.catalog,&rig.owner.fixture.policy(),&rig.owner.fixture.context())).unwrap();
    let Projected::Visible(value)=value else { panic!("current byte rights should disclose raw"); };
    assert_eq!(value.bytes(),body);

    let mut rig=rig.reopen();
    // The approved identity remains data; a missing local client must not make
    // an old Recorded/Pending/Reconciled attempt launch a version process.
    let mut missing=profile; missing.canonical_path="/opt/homebrew/bin/curl".into();
    let mut replay_client=native_client(missing,server.address);
    let before=inventory(&rig.dir);
    let (replayed,again,already)=recorded(rig.run(&mut replay_client,0,0).unwrap());
    assert!(already);assert_eq!(replayed,capture);assert_eq!(again,execution);assert_eq!(server.count(),1);
    assert!(replay_client.pinned_file.is_none());assert_eq!(inventory(&rig.dir),before);
    let wire=&server.requests.lock().unwrap()[0];
    assert!(wire.starts_with("GET /fixture.one/data/2026.csv HTTP/1.1\r\n"));
    assert!(wire.to_ascii_lowercase().contains("accept-encoding: identity\r\n"));
    assert!(!wire.to_ascii_lowercase().contains("authorization:"));
}

#[test]
fn conditional_304_reuses_exact_raw_and_redirect_is_never_followed() {
    let body=b"value\n8\n";
    let server=Server::new(vec![
        Reply::Bytes(response(200,&[("Content-Type","text/csv"),("ETag","\"same\"")],body)),
        Reply::Bytes(response(304,&[("ETag","\"same\"")],b"")),
        Reply::Bytes(response(302,&[("Location","https://unadmitted.invalid/elsewhere")],b"")),
    ],None);
    let mut rig=Rig::new(fixture(&[body]));let mut client=native_client(native_profile(),server.address);
    let (first,_,_)=recorded(rig.run(&mut client,0,0).unwrap());
    rig.clock.seconds.store(10,Ordering::SeqCst);
    let (second,_,_)=recorded(rig.run(&mut client,1,0).unwrap());
    assert_eq!(second.status,Some(304));assert_eq!(second.raw,first.raw);assert_eq!(rig.raw_rows(),1);
    assert!(server.requests.lock().unwrap()[1].to_ascii_lowercase().contains("if-none-match: \"same\"\r\n"));
    rig.clock.seconds.store(20,Ordering::SeqCst);
    let (redirect,_,_)=recorded(rig.run(&mut client,2,0).unwrap());
    assert_eq!(redirect.status,Some(302));assert!(redirect.raw.is_none());assert_eq!(server.count(),3);
    assert_eq!(rig.raw_rows(),1);assert_eq!(rig.executions(),3);
}

#[test]
fn bounded_body_failure_is_terminal_but_never_raw_and_retry_after_is_respected() {
    let response=b"HTTP/1.1 429 Too Many\r\nTransfer-Encoding: chunked\r\nRetry-After: 120\r\nConnection: close\r\n\r\n20\r\n01234567890123456789012345678901\r\n0\r\n\r\n";
    let server=Server::new(vec![Reply::Bytes(response.to_vec())],None);
    let mut profile=native_profile();profile.max_body_bytes=8;
    let mut rig=Rig::new(fixture(&[]));let mut client=native_client(profile,server.address);
    let (capture,execution,_)=recorded(rig.run(&mut client,0,0).unwrap());
    assert_eq!(capture.status,Some(429));assert!(capture.raw.is_none());assert!(execution.observed_body_bytes <= 9);
    assert_ne!(execution.end,InvocationEnd::TransportReturned);
    assert_eq!(rig.raw_rows(),0);assert!(rig.governor().pending(capture.request_id).is_none());
    rig.clock.seconds.store(119,Ordering::SeqCst);
    assert!(rig.run(&mut client,0,1).is_err());assert_eq!(server.count(),1);
}

#[test]
fn header_overflow_and_unknown_retry_after_remain_spent_across_restart() {
    for overflow in [false,true] {
        let bytes=if overflow { response(429,&[("X-Long",&"x".repeat(4096))],b"") }
            else { response(429,&[("Retry-After","unknown")],b"") };
        let server=Server::new(vec![Reply::Bytes(bytes)],None);
        let mut profile=native_profile();if overflow { profile.max_header_bytes=100; }
        let mut rig=Rig::new(fixture(&[]));let mut client=native_client(profile.clone(),server.address);
        let result=rig.run(&mut client,0,0).unwrap();
        let (request_id,execution)=match result {
            Projected::Visible(HarvestAttemptResult::Pending { capture,execution:Some(execution) })=>(capture.request_id,execution),
            Projected::Visible(HarvestAttemptResult::Recorded { capture,execution:Some(execution),.. })=>{
                assert_eq!(capture.disposition,CaptureDisposition::Uncertain);(capture.request_id,execution)
            },
            other=>panic!("uncertain response must retain its reservation: {other:?}"),
        };
        assert!(rig.governor().pending(request_id).is_some());assert_eq!(rig.raw_rows(),0);
        if overflow { assert_eq!(execution.observed_header_bytes,101);assert_eq!(execution.stop,ExecutionStop::HeaderLimit); }
        rig.clock.seconds.store(300,Ordering::SeqCst);let mut rig=rig.reopen();
        let mut no_executable=profile;no_executable.canonical_path="/opt/homebrew/bin/curl".into();
        let mut client=native_client(no_executable,server.address);
        assert!(matches!(rig.run(&mut client,0,0).unwrap(),Projected::Visible(HarvestAttemptResult::Pending { .. })
            | Projected::Visible(HarvestAttemptResult::Recorded { .. })));
        assert!(rig.governor().pending(request_id).is_some());assert_eq!(server.count(),1);
        assert!(client.pinned_file.is_none());
        assert!(rig.run(&mut client,0,1).is_err());assert_eq!(server.count(),1);
    }
}

#[test]
fn clock_failure_after_real_exit_keeps_owned_result_without_a_second_request() {
    let body=b"value\n9\n";let mut rig=Rig::new(fixture(&[body]));
    let fail=rig.clock.fail.clone();
    let server=Server::new(vec![Reply::Bytes(response(200,&[("Content-Type","text/csv")],body))],
        Some(Arc::new(move || { fail.store(true,Ordering::SeqCst); })));
    let mut client=native_client(native_profile(),server.address);
    assert!(matches!(rig.run(&mut client,0,0),Err(TransportError::Clock(_))));
    assert!(client.active.as_ref().is_some_and(|v| v.completed.is_some() && v.process.is_none()));
    assert_eq!(rig.executions(),0);assert_eq!(rig.raw_rows(),0);assert_eq!(server.count(),1);
    rig.clock.fail.store(false,Ordering::SeqCst);
    let (capture,_,_)=recorded(rig.run(&mut client,0,0).unwrap());
    assert!(capture.raw.is_some());assert!(client.active.is_none());assert_eq!(server.count(),1);assert_eq!(rig.executions(),1);
}

#[test]
fn rights_revoked_in_flight_account_execution_without_admitting_or_disclosing_raw() {
    let body=b"value\n10\n";
    let server=Server::new(vec![Reply::Bytes(response(200,&[("Content-Type","text/csv")],body))],None);
    let mut rig=Rig::new(fixture(&[body]));rig.owner.completion=Completion::Revoke;
    let mut client=native_client(native_profile(),server.address);
    assert!(matches!(rig.run(&mut client,0,0).unwrap(),Projected::NotFound));
    assert_eq!(server.count(),1);assert_eq!(rig.executions(),1);assert_eq!(rig.raw_rows(),0);
    let request=rig.plan.request_id(0,0).unwrap();assert!(rig.governor().pending(request).is_none());
    assert!(matches!(rig.run(&mut client,0,0).unwrap(),Projected::NotFound));assert_eq!(server.count(),1);
}

#[test]
fn retained_original_label_hides_corrupt_execution_cas_before_diagnosis() {
    let body=b"value\n11\n";let mut fixture=fixture(&[body]);
    fixture.spec.states[0].label=Label::new([Restriction::Internal]).unwrap();
    fixture.entitlements.push(EntitlementGrant { id:id("private-source"),principal:id("reader"),world:world(),
        compartments:Label::new([Restriction::Internal]).unwrap(),purposes:[id("analysis")].into_iter().collect(),
        access:EntitlementAccess::Content,validity:source_common::validity() });fixture.refresh_disclosure(1);
    let server=Server::new(vec![Reply::Bytes(response(200,&[("Content-Type","text/csv")],body))],None);
    let mut rig=Rig::new(fixture);let mut client=native_client(native_profile(),server.address);
    let (_,execution,_)=recorded(rig.run(&mut client,0,0).unwrap());
    let root=rig.node.ledger.batches_for(ContextId::CellSrc).iter().find(|b| b.seq == execution.committed.seq).unwrap()
        .deltas[0].cas_root.unwrap();
    fs::write(rig.node.cas.root_path(root),b"corrupted synthetic execution object").unwrap();
    let entitlements=rig.owner.fixture.entitlements.clone();
    rig.owner.fixture.entitlements.clear();rig.owner.fixture.spec.states[0].label=Label::public();
    rig.owner.fixture.spec.epoch=2;rig.owner.fixture.refresh_disclosure(2);
    assert!(matches!(rig.run(&mut client,0,0).unwrap(),Projected::NotFound));assert_eq!(server.count(),1);
    rig.owner.fixture.entitlements=entitlements;rig.owner.fixture.refresh_disclosure(3);
    assert!(rig.run(&mut client,0,0).is_err(),"authorized replay must verify the exact retained execution object");
    assert_eq!(server.count(),1);
}

#[test]
fn all_history_guard_precedes_original_raw_and_event_cas_even_for_a_new_public_plan() {
    for target in ["raw","event","unrelated"] {
        let body=b"value\n12\n";let mut fixture=fixture(&[body]);
        fixture.spec.states[0].label=Label::new([Restriction::Internal]).unwrap();
        fixture.entitlements.push(EntitlementGrant { id:id("private-history"),principal:id("reader"),world:world(),
            compartments:Label::new([Restriction::Internal]).unwrap(),purposes:[id("analysis")].into_iter().collect(),
            access:EntitlementAccess::Content,validity:source_common::validity() });fixture.refresh_disclosure(1);
        let server=Server::new(vec![Reply::Bytes(response(200,&[("Content-Type","text/csv")],body))],None);
        let profile=native_profile();let mut rig=Rig::new(fixture);let mut first=native_client(profile.clone(),server.address);
        let (capture,execution,_)=recorded(rig.run(&mut first,0,0).unwrap());
        let root=if target == "event" {
            rig.node.ledger.batches_for(ContextId::CellSrc).iter().find(|b| b.seq == execution.reserved.seq).unwrap()
                .deltas.iter().find(|d| d.kind == "harvest.store.event").unwrap().cas_root.unwrap()
        } else { capture.raw.unwrap().cas_root };
        fs::write(rig.node.cas.root_path(root),b"corrupted synthetic old source object").unwrap();
        rig.owner.fixture.entitlements.clear();rig.owner.fixture.spec.states[0].label=Label::public();
        rig.owner.fixture.spec.epoch=2;rig.owner.fixture.refresh_disclosure(2);
        if target == "unrelated" {
            // The new plan's current source/plan label is public. An unrelated
            // old private capture still cannot be loaded as a side effect of
            // reconstructing this owner's whole durable governor.
            rig.plan=plan_generation(&rig.owner.fixture,2).0;
        }
        let mut missing=profile;missing.canonical_path="/opt/homebrew/bin/curl".into();
        let mut client=native_client(missing,server.address);
        assert!(matches!(rig.run(&mut client,0,0).unwrap(),Projected::NotFound));
        assert!(client.pinned_file.is_none());assert_eq!(server.count(),1);assert_eq!(rig.executions(),1);
    }
}

#[test]
fn revoked_complete_byte_object_permission_guards_original_raw_cas() {
    let body=b"value\n13\n";
    let server=Server::new(vec![Reply::Bytes(response(200,&[("Content-Type","text/csv")],body))],None);
    let profile=native_profile();let mut rig=Rig::new(fixture(&[body]));let mut client=native_client(profile.clone(),server.address);
    let (capture,_,_)=recorded(rig.run(&mut client,0,0).unwrap());let raw=capture.raw.unwrap();
    fs::write(rig.node.cas.root_path(raw.cas_root),b"corrupted synthetic raw bytes").unwrap();
    // Source identity/metadata use remains permitted; complete object access
    // has independently expired. The guard must include the exact body digest.
    for right in &mut rig.owner.fixture.current_rights { right.byte_objects.remove(&raw.content_digest); }
    rig.owner.fixture.refresh_disclosure(2);
    let mut missing=profile;missing.canonical_path="/opt/homebrew/bin/curl".into();let mut client=native_client(missing,server.address);
    assert!(matches!(rig.run(&mut client,0,0).unwrap(),Projected::NotFound));assert!(client.pinned_file.is_none());
    for right in &mut rig.owner.fixture.current_rights { right.byte_objects.insert(raw.content_digest); }
    rig.owner.fixture.refresh_disclosure(3);
    assert!(rig.run(&mut client,0,0).is_err(),"restored whole-object permission exposes integrity refusal, never another HTTP attempt");
    assert_eq!(server.count(),1);assert_eq!(rig.executions(),1);
}

#[test]
fn retained_terminal_audit_recovers_crash_only_after_known_cooldown_without_redispatch() {
    let server=Server::new(vec![Reply::Bytes(response(503,&[("Retry-After","90")],b""))],None);
    let profile=native_profile();let mut rig=Rig::new(fixture(&[]));rig.owner.completion=Completion::Pause;
    let mut client=native_client(profile.clone(),server.address);
    assert!(matches!(rig.run(&mut client,0,0),Err(TransportError::Runtime(_))));
    let active=client.active.as_ref().unwrap();assert!(active.completed.is_some());
    let headers=Headers::parse(&active.completed.as_ref().unwrap().headers);
    // Simulate exactly the crash boundary after actual terminal evidence was
    // durably retained and before governor completion. No subprocess is faked.
    let evidence=receipt::retain(&mut rig.node,active,&profile,"test_loopback_http",&headers,rig.clock.observe().unwrap()).unwrap();
    let id=active.request.request_id();assert!(rig.governor().pending(id).is_some());
    drop(client);rig.owner.completion=Completion::Normal;let mut rig=rig.reopen();
    let mut missing=profile;missing.canonical_path="/opt/homebrew/bin/curl".into();let mut client=native_client(missing,server.address);
    rig.clock.seconds.store(89,Ordering::SeqCst);
    assert!(matches!(rig.run(&mut client,0,0).unwrap(),Projected::Visible(HarvestAttemptResult::Pending { .. })));
    assert!(rig.governor().pending(id).is_some());
    rig.clock.seconds.store(90,Ordering::SeqCst);
    let Projected::Visible(HarvestAttemptResult::Reconciled { capture,execution:Some(recovered),already_reconciled:false })=
        rig.run(&mut client,0,0).unwrap() else { panic!("actual retained terminal receipt should reconcile after its cooldown"); };
    assert_eq!(recovered,evidence.receipt);assert!(capture.retry_not_before > at(90));assert!(rig.governor().pending(id).is_none());
    assert!(matches!(rig.run(&mut client,0,0).unwrap(),Projected::Visible(HarvestAttemptResult::Reconciled { already_reconciled:true,.. })));
    assert_eq!(server.count(),1);assert!(client.pinned_file.is_none());assert_eq!(rig.raw_rows(),0);
}

#[test]
fn unauthorized_bad_pin_and_unavailable_clock_precede_reservation_and_io() {
    let server=Server::new(vec![],None);let mut rig=Rig::new(fixture(&[]));let request=rig.owner.fixture.request();
    let attempt=HarvestAttempt { plan:&rig.plan,request:&request,slot:0,attempt:0,pipeline_day:None,governor:config(),governor_started_at:at(0) };
    let mut profile=native_profile();profile.executable_blake3=digest("not the executable");
    let mut client=native_client(profile,server.address);
    let before=inventory(&rig.dir);
    assert!(matches!(rig.node.run_harvest_attempt(&rig.credential,502,&mut client,&attempt,&mut rig.owner),Err(TransportError::Authorization(_))));
    assert_eq!(inventory(&rig.dir),before);assert!(client.pinned_file.is_none());
    assert!(matches!(rig.node.run_harvest_attempt(&rig.credential,501,&mut client,&attempt,&mut rig.owner),Err(TransportError::ClientPin)));
    assert_eq!(inventory(&rig.dir),before);assert_eq!(server.count(),0);
    rig.clock.fail.store(true,Ordering::SeqCst);
    assert!(matches!(rig.node.run_harvest_attempt(&rig.credential,501,&mut client,&attempt,&mut rig.owner),Err(TransportError::Clock(_))));
    assert_eq!(inventory(&rig.dir),before);assert_eq!(rig.node.ledger.head(ContextId::CellSrc).seq,0);assert_eq!(server.count(),0);
}

#[test]
fn real_native_timeout_is_reaped_and_never_becomes_a_raw_capture() {
    let server=Server::new(vec![Reply::Slow(Duration::from_millis(1800))],None);
    let mut profile=native_profile();profile.total_timeout_seconds=1;
    let mut rig=Rig::new(fixture(&[]));let mut client=native_client(profile,server.address);
    let before=Monotonic::now();
    let (capture,execution,_)=recorded(rig.run(&mut client,0,0).unwrap());
    assert!(before.elapsed() < Duration::from_secs(6));
    assert!(matches!(execution.end,InvocationEnd::ProcessExited { code:1..=255 } | InvocationEnd::ProcessReaped { .. }));
    assert!(capture.raw.is_none());assert_eq!(rig.raw_rows(),0);assert!(client.active.is_none());
    assert!(rig.governor().pending(capture.request_id).is_none());assert_eq!(server.count(),1);
}

#[test]
fn verified_open_inode_is_used_even_if_its_other_path_is_replaced() {
    let profile=native_profile();let mut client=PinnedHttpsClient::new(profile.clone(),profile.fingerprint().unwrap()).unwrap();
    client.verify_executable().unwrap();
    let dir=scratch("inode");fs::create_dir_all(&dir).unwrap();
    let path=dir.join("original-client");let held=dir.join("held-client");
    fs::copy(&profile.canonical_path,&path).unwrap();
    assert_eq!(hash(&fs::read(&path).unwrap()),profile.executable_blake3);
    client.pinned_file=Some(File::open(&path).unwrap());
    fs::rename(&path,&held).unwrap();fs::write(&path,b"not an executable").unwrap();
    let mut command=client.command();command.arg("--version");
    assert!(command.get_program().to_string_lossy().starts_with(&format!("/proc/{}/fd/",std::process::id())));
    assert_eq!(command.get_args().next().unwrap(),"--disable");
    let mut running=with_root_cx(|cx| process::Running::spawn(&harvest_cx(cx),command,Duration::from_secs(3),8192,8192)).unwrap().unwrap();
    assert!(running.poll(Duration::from_secs(5)));
    let done=running.complete().ok().expect("native version process reaped");
    assert!(done.status.success());assert_eq!(std::str::from_utf8(&done.body.bytes).unwrap().lines().next(),Some(profile.version.as_str()));
    assert!(done.headers.bytes.is_empty());
}
