use super::*;
use fpline_harvest::{SourceRoute, ebb_ioc::source_card};

/// A one-use transport mapping for the local fixture origin. Only a spent
/// DurableRequest can reach this adapter, and the server checks every path.
fn fetch(route: &str, d: &DurableRequest) -> TransportResponse {
    let port = env::var("BD326_PORT").unwrap().parse::<u16>().unwrap();
    let target = d.prepared().dispatch().endpoint();
    assert!(
        ["west.invalid", "north.invalid"]
            .iter()
            .any(|s| target.starts_with(&format!("https://{s}/")))
    );
    let uri = format!("http://127.0.0.1:{port}/{route}");
    LoopbackHttpTransport
        .get(
            &uri,
            d.prepared().headers().user_agent(),
            MAX_RESPONSE_BYTES,
        )
        .unwrap()
}

struct Trace {
    began: Timer,
}
impl Trace {
    fn emit(
        &mut self,
        step: &str,
        f: &Fixture,
        p: Pilot,
        code: u16,
        calls: u64,
        rows: usize,
        raw: Option<SourceSha256>,
    ) {
        let us = u64::try_from(self.began.elapsed().as_micros()).unwrap();
        let id = match p {
            West => "s01",
            North => "s02",
        };
        let data = V::Object(vec![
            ("step".into(), V::string(step)),
            ("host_id".into(), V::string(id)),
            ("code".into(), V::unsigned(code.into())),
            ("calls".into(), V::unsigned(calls)),
            ("row_count".into(), V::unsigned(rows as u64)),
            (
                "source_card_digest".into(),
                V::string(source_card(&f.catalog).unwrap().to_hex()),
            ),
            (
                "raw_object_sha256".into(),
                V::string(raw.map_or_else(|| "none".into(), |s| s.to_hex())),
            ),
            ("elapsed_us".into(), V::unsigned(us)),
        ]);
        println!(
            "BD326 {}",
            String::from_utf8(encode_sorted(&data).unwrap()).unwrap()
        );
        self.began = Timer::now();
    }
    fn plan(&mut self, key: &str, p: Pilot, f: &Fixture) -> Plan {
        let plan = p.plan(f).unwrap();
        assert_eq!(source_card(&f.catalog).unwrap(), plan.card());
        self.emit(&format!("plan.{key}"), f, p, 0, 0, 0, None);
        plan
    }
    fn refusal(&mut self, step: &str, f: &Fixture, code: u16) {
        self.emit(step, f, West, code, 0, 0, None)
    }
}
use fpline_claim::SourceSha256;
fn outcome(r: &CaptureReceipt) -> u16 {
    assert!(r.raw.is_none() && r.observation.is_some());
    match &r.disposition {
        CaptureDisposition::Response(ResponseDisposition::AdmissionRefused { code: Some(n) }) => *n,
        _ => panic!("missing refusal"),
    }
}

fn harvest(trace: &mut Trace, p: Pilot, key: &str) -> (Digest, Digest, Digest) {
    let f = p.fixture();
    let dir = fresh();
    let plan = trace.plan(key, p, &f);
    let (mut db, mut cas) = stores(&dir);
    let receipt = {
        let mut s = recover(p, &mut db, &mut cas);
        let d = dispatch(&mut s, p, &f, &plan);
        let t = fetch(
            match p {
                West => "s01",
                North => "s02",
            },
            &d,
        );
        let Projected::Visible(r) = finish(&mut s, &d, &f, &t) else {
            panic!("missing receipt")
        };
        assert!(matches!(
            &r.disposition,
            CaptureDisposition::Response(ResponseDisposition::Candidate)
        ));
        assert_eq!(r.status, Some(200));
        assert_eq!(r.plan, plan.harvest().fingerprint());
        assert_eq!(r.request_id, d.request_id());
        assert!(
            matches!(prepare(&mut s,p,&f,&plan,&f.request(),0).unwrap(),PrepareOutcome::Recorded(old) if old==r)
        );
        r
    };
    let handle = receipt.raw.as_ref().unwrap();
    let (manifest, stored) = cas.get_verified(handle.cas_root).unwrap();
    assert_eq!(stored, p.bytes());
    assert_eq!(manifest.raw_sha256, sha256_bytes(p.bytes()));
    assert_eq!(handle.content_digest, hash(&stored));
    assert_eq!(handle.source_sha256, proof::sha(&stored));
    let provenance = manifest.provenance.unwrap();
    assert_eq!(
        (
            provenance.locator,
            provenance.parser_id,
            provenance.source_key
        ),
        (f.endpoint(), "ebb_ioc_tsv".to_owned(), "ebb.ioc".to_owned())
    );
    let mut witness = Proof::new(p, f.clone(), p.bytes());
    let cut = CaptureCut {
        source: receipt.committed,
        at: at(0),
    };
    let current = Mode::Current {
        max_age_seconds: 60,
    };
    let result = read(
        &mut recover(p, &mut db, &mut cas),
        p,
        &witness,
        &receipt,
        cut,
        current,
    )
    .unwrap();
    assert_eq!(result.run().receipt(), &receipt);
    result.reported().require_current(&query(cut)).unwrap();
    let bytes = golden(p, &witness, &result);
    let count = result.reported().rows().len();
    trace.emit(
        &format!("parse.{key}"),
        &f,
        p,
        0,
        1,
        count,
        Some(handle.source_sha256),
    );
    drop(db);
    drop(cas);
    let (mut db, mut cas) = stores(&dir);
    let mut s = recover(p, &mut db, &mut cas);
    let replay = read(&mut s, p, &witness, &receipt, cut, Mode::Historical).unwrap();
    assert_eq!(
        replay.reported().require_current(&query(cut)),
        Err(Error::Stale)
    );
    assert_eq!(replay.run().canonical(), result.run().canonical());
    let restored = golden(p, &witness, &replay);
    assert_eq!(restored, bytes);
    assert_eq!(hash(&restored), hash(&bytes));
    trace.emit(
        &format!("offline.{key}"),
        &f,
        p,
        0,
        0,
        replay.reported().rows().len(),
        Some(handle.source_sha256),
    );
    if key == "a1" {
        let attempt = |s: &mut GovernedCaptureStore<'_>, w: &Proof, c: CaptureCut| {
            read(s, p, w, &receipt, c, current).err().unwrap().code()
        };
        let mut prior = cut;
        prior.at = at(-1);
        trace.refusal("fault.lookahead", &f, attempt(&mut s, &witness, prior));
        let mut wrong = Proof::new(p, f.clone(), p.bytes());
        wrong.xml = wrong.xml.replace("C900001", "C900002");
        trace.refusal("fault.substitution", &f, attempt(&mut s, &wrong, cut));
        let mut token = Proof::new(p, f.clone(), p.bytes());
        token.xml = wrong.xml;
        token.rebind_tariff();
        trace.refusal("fault.filer", &f, attempt(&mut s, &token, cut));
        let mut expired = Proof::new(p, f.clone(), p.bytes());
        expired.validity = fpline_time::TimeInterval::new(at(-1), at(1)).unwrap();
        trace.refusal("fault.scope", &f, attempt(&mut s, &expired, cut));
        let mut future = Proof::new(p, f.clone(), p.bytes());
        future.pudl.sequence = cut.source.seq + 1;
        trace.refusal("fault.link_future", &f, attempt(&mut s, &future, cut));
        witness.owner.set_time(61);
        let later = CaptureCut { at: at(61), ..cut };
        trace.refusal("fault.stale", &f, attempt(&mut s, &witness, later));
        let old = read(&mut s, p, &witness, &receipt, later, Mode::Historical).unwrap();
        assert_eq!(old.reported().ndjson(&witness.view()).unwrap(), bytes);
        trace.emit(
            "offline.stale",
            &f,
            p,
            0,
            0,
            count,
            Some(handle.source_sha256),
        );
        witness.owner.spec.epoch += 1;
        witness
            .owner
            .spec
            .permissions
            .retain(|grant| grant.operation != SourceOperation::ReplayOpen);
        trace.refusal(
            "fault.replay_rights",
            &f,
            read(&mut s, p, &witness, &receipt, later, Mode::Historical)
                .err()
                .unwrap()
                .code(),
        );
    }
    (handle.cas_root, hash(&bytes), result.run().id())
}

fn plans(trace: &mut Trace) {
    for (step, mut f) in [
        ("unknown", West.variant("unknown", "posted", GTN)),
        ("prohibited", West.variant("prohibited", "posted", GTN)),
        ("robots", West.variant("permitted", "blocked", GTN)),
        ("archive", West.fixture()),
        ("key", West.fixture()),
        ("grant", West.fixture()),
        ("cease", West.fixture()),
    ] {
        match step {
            "archive" => {
                f.spec.states[0].route = SourceRoute::EbbArchive {
                    operator: id("GTN"),
                    dataset: id("oac"),
                }
            }
            "key" => f.request_spec.credential = Some(id("reference-only")),
            "grant" => f
                .spec
                .permissions
                .retain(|grant| grant.operation != SourceOperation::Acquire),
            "cease" => {
                f.spec.states[0].cease = Some(CeaseNotice {
                    since: at(0),
                    record: digest("stop"),
                })
            }
            _ => {}
        }
        let code = West
            .plan(&f)
            .err()
            .expect("must fail before transport")
            .code();
        trace.refusal(&format!("fault.{step}"), &f, code)
    }
    for key in ["wall", "login", "script", "drift"] {
        let f = West.fixture();
        let plan = trace.plan(key, West, &f);
        let (mut db, mut cas) = stores(&fresh());
        let mut s = recover(West, &mut db, &mut cas);
        let d = dispatch(&mut s, West, &f, &plan);
        let t = fetch(key, &d);
        let Projected::Visible(r) = finish(&mut s, &d, &f, &t) else {
            panic!("wall receipt")
        };
        let code = outcome(&r);
        assert_eq!(r.status, Some(t.status));
        assert_eq!(r.received_bytes, t.body.len() as u64);
        if key == "drift" {
            let (schema, decoded) = West.layout().assess(&t.body, &West.scope(), at(0)).unwrap();
            assert!(schema.quarantined && decoded.err() == Some(Error::Drift));
        }
        drop(s);
        assert!(
            !db.batches_for(ContextId::CellSrc)
                .iter()
                .flat_map(|b| &b.deltas)
                .any(|d| d.kind == "harvest.store.raw")
        );
        let mut reopened = recover(West, &mut db, &mut cas);
        let PrepareOutcome::Recorded(replayed) =
            prepare(&mut reopened, West, &f, &plan, &f.request(), 0).unwrap()
        else {
            panic!("refused attempt was redispatched")
        };
        assert_eq!(replayed, r);
        trace.emit(&format!("fault.{key}"), &f, West, code, 1, 0, None)
    }
}

fn manual(
    s: &mut GovernedCaptureStore<'_>,
    f: &Fixture,
    data: &[u8],
) -> Result<fpline_service::ebb_ioc::ManualReceipt, Error> {
    let mut spec = f.request_spec.clone();
    spec.action = Some(AcquisitionAction::ManualRegister);
    s.register_customer_index(ManualImport {
        posting: &West.posting(f),
        request: &SourceRequest::new(spec).unwrap(),
        access: Access {
            catalog: &f.catalog,
            policy: &f.policy(),
            context: &f.context(),
        },
        time: time(f),
        collected: at(0),
        authorization: digest("[DESIGN] approved operator receipt"),
        bytes: data,
    })
}

fn policy_race(trace: &mut Trace) {
    let f = West.fixture();
    let plan = trace.plan("redirect", West, &f);
    let (mut db, mut cas) = stores(&fresh());
    let mut s = recover(West, &mut db, &mut cas);
    let d = dispatch(&mut s, West, &f, &plan);
    let t = fetch("redirect", &d);
    let Projected::Visible(r) = finish(&mut s, &d, &f, &t) else {
        panic!("redirect receipt")
    };
    let CaptureDisposition::Response(ResponseDisposition::Redirect { location }) = &r.disposition
    else {
        panic!("redirect not recorded")
    };
    assert_eq!(location, &f.endpoint().replace("/2026/", "/2026-current/"));
    assert!(r.raw.is_none());
    trace.emit("observe.redirect", &f, West, 0, 1, 0, None);

    let mut withdrawn = f.clone();
    withdrawn.spec.epoch = 2;
    withdrawn
        .spec
        .permissions
        .retain(|p| p.operation != SourceOperation::Acquire);
    let spec = West.spec(&withdrawn);
    for (key, i) in [("redirect", 2), ("retry", 1), ("preflight", 0)] {
        let n = if i == 0 { 0 } else { 1 };
        let code = prepare(&mut s, West, &withdrawn, &plan, &spec.requests[i], n)
            .err()
            .unwrap();
        trace.refusal(&format!("fault.{key}"), &withdrawn, code)
    }
    trace.refusal(
        "fault.manual",
        &withdrawn,
        manual(&mut s, &withdrawn, GTN).unwrap_err().code(),
    );
    drop(s);
    let mut reopened = recover(West, &mut db, &mut cas);
    trace.refusal(
        "fault.rollback",
        &f,
        manual(&mut reopened, &f, GTN).unwrap_err().code(),
    );
    drop(reopened);
    assert!(
        !db.batches_for(ContextId::CellSrc)
            .iter()
            .flat_map(|b| &b.deltas)
            .any(|v| v.kind == "harvest.store.raw" || v.kind.starts_with("ebb.ioc.manual"))
    );

    // A valid body arriving after revocation is still an observed response,
    // but must never reach the RawObject lane or become a reusable validator.
    let plan = trace.plan("inflight", West, &f);
    let (mut db, mut cas) = stores(&fresh());
    let mut s = recover(West, &mut db, &mut cas);
    let d = dispatch(&mut s, West, &f, &plan);
    let t = fetch("s01", &d);
    let policy = withdrawn.policy();
    let context = withdrawn.context();
    s.record_policy_fence(&withdrawn.catalog, &policy, &context, time(&withdrawn))
        .unwrap();
    let h = t
        .headers
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect::<Vec<_>>();
    let raw = ReceivedResponse {
        endpoint: d.prepared().dispatch().endpoint(),
        status: t.status,
        headers: &h,
        body: &t.body,
        transfer_complete: t.transfer_complete,
        retrieved_at: at(0),
    };
    let result = s.finish_response(
        &d,
        raw,
        &withdrawn.catalog,
        &policy,
        &context,
        time(&withdrawn),
    );
    let code = match result {
        Err(fpline_service::harvest_store::CaptureError::Harvest(e)) => e.refusal_code().unwrap(),
        Ok(Projected::Visible(r)) => outcome(&r),
        _ => panic!("expected typed refused completion"),
    };
    drop(s);
    let events = db.batches_for(ContextId::CellSrc);
    assert!(
        !events
            .iter()
            .flat_map(|b| &b.deltas)
            .any(|d| d.kind == "harvest.store.raw")
    );
    assert!(
        events
            .last()
            .unwrap()
            .deltas
            .iter()
            .any(|d| d.kind == "harvest.store.event"
                && String::from_utf8_lossy(&d.payload).contains("admission_refused"))
    );
    trace.emit("fault.inflight", &withdrawn, West, code, 1, 0, None);
}

fn cooldown(trace: &mut Trace) {
    let mut f = West.fixture();
    let plan = trace.plan("retry", West, &f);
    let (mut db, mut cas) = stores(&fresh());
    let mut s = recover(West, &mut db, &mut cas);
    let d = dispatch(&mut s, West, &f, &plan);
    let t = fetch("limited", &d);
    let Projected::Visible(r) = finish(&mut s, &d, &f, &t) else {
        panic!("429 receipt")
    };
    assert!(r.raw.is_none() && r.status == Some(429));
    assert!(matches!(
        r.disposition,
        CaptureDisposition::Response(ResponseDisposition::Rejected(_))
    ));
    trace.emit("observe.limit", &f, West, 0, 1, 0, None);
    drop(s);
    let mut s = recover(West, &mut db, &mut cas);
    let retry = West.spec(&f).requests[1].clone();
    f.set_time(29);
    let code = prepare(&mut s, West, &f, &plan, &retry, 1).err().unwrap();
    trace.refusal("fault.cooldown", &f, code);
    f.set_time(30);
    let PrepareOutcome::Dispatch(d) = prepare(&mut s, West, &f, &plan, &retry, 1).unwrap() else {
        panic!("retry after cooldown")
    };
    trace.emit("plan.resumed", &f, West, 0, 0, 0, None);
    let t = fetch("s01", &d);
    let Projected::Visible(ok) = finish(&mut s, &d, &f, &t) else {
        panic!("retry receipt")
    };
    let h = ok.raw.unwrap();
    assert_eq!(h.source_sha256, proof::sha(GTN));
    assert_eq!(ok.retrieved_at, at(30));
    trace.emit(
        "parse.resumed",
        &f,
        West,
        0,
        1,
        parse(&t.body, &West.scope(), &West.layout())
            .unwrap()
            .rows()
            .len(),
        Some(h.source_sha256),
    );
}

fn hand_entry(trace: &mut Trace) {
    let f = West.fixture();
    let (mut db, mut cas) = stores(&fresh());
    let mut s = recover(West, &mut db, &mut cas);
    let code = manual(&mut s, &f, NNG).unwrap_err().code();
    trace.refusal("fault.wrong_manual", &f, code);
    let receipt = manual(&mut s, &f, GTN).unwrap();
    assert_eq!(manual(&mut s, &f, GTN).unwrap(), receipt);
    assert_eq!(receipt.source_sha256, proof::sha(GTN));
    drop(s);
    assert_eq!(
        db.batches_for(ContextId::CellSrc)
            .iter()
            .flat_map(|b| &b.deltas)
            .filter(|d| d.kind == "ebb.ioc.manual")
            .count(),
        1
    );
    assert_eq!(cas.get_verified(receipt.root).unwrap().1, GTN);
    trace.emit(
        "manual.register",
        &f,
        West,
        0,
        0,
        0,
        Some(receipt.source_sha256),
    );
    let mut s = recover(West, &mut db, &mut cas);
    let replay = f.request().replay_open().unwrap();
    let bytes = s
        .replay_manual_index(
            &receipt,
            &West.posting(&f),
            &replay,
            &Access {
                catalog: &f.catalog,
                policy: &f.policy(),
                context: &f.context(),
            },
            CaptureCut {
                source: receipt.committed,
                at: at(0),
            },
            time(&f),
        )
        .unwrap();
    assert_eq!(bytes, GTN);
    trace.emit(
        "offline.manual",
        &f,
        West,
        0,
        0,
        parse(&bytes, &West.scope(), &West.layout())
            .unwrap()
            .rows()
            .len(),
        Some(receipt.source_sha256),
    )
}

pub(super) fn run() {
    let mut t = Trace {
        began: Timer::now(),
    };
    plans(&mut t);
    let first = harvest(&mut t, West, "a1");
    let second = harvest(&mut t, North, "a2");
    assert_eq!(harvest(&mut t, North, "b2"), second);
    assert_eq!(harvest(&mut t, West, "b1"), first);
    assert_ne!(first.0, second.0);
    policy_race(&mut t);
    cooldown(&mut t);
    hand_entry(&mut t);
}
