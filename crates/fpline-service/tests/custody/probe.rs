//! Lab controller for the isolated process test. Runs under the private
//! lab user. Only public receipts or the result of a local verification
//! cross back to the test harness. No secret is a command-line argument.
use super::{lab::*, *};
use fpline_forecast::ed25519_pubkey_from_seed;
use fpline_gym_contract::{AccessView, SealReceipt};
use fpline_gym_scored::custody::verify_seal;
use std::{
    io::{self, Read, Write},
    net::Shutdown,
    os::unix::{fs::OpenOptionsExt, net::UnixStream},
    time::Duration,
};

pub(super) fn write_new(path: &str, data: &[u8]) {
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .unwrap();
    file.write_all(data).unwrap();
    file.sync_all().unwrap();
}
pub(super) fn read_key(name: &str) -> [u8; 32] {
    let mut file = fs::File::open(name).expect("open lab issuer key");
    assert_eq!(file.metadata().unwrap().len(), 32);
    let mut key = [0; 32];
    file.read_exact(&mut key).expect("read lab issuer key");
    key
}

fn publish(v: V) {
    let output = String::from_utf8(encode_sorted(&v).unwrap()).unwrap();
    println!("FPLINE_BD148_RESPONSE:{output}");
}

fn setup(req: &V) {
    let mut rng = OsEntropy::open().unwrap();
    let signing = rng.next().unwrap();
    let keys = Issuers::fresh(&mut rng);
    let uid = string(req, "actor").parse::<u32>().unwrap();
    let plan = keys.plan(digest(req, "binary"), 1, uid);
    let bytes = encode_sorted(&plan).unwrap();
    Plan::parse(&bytes).unwrap();
    write_new("signing.key", &signing);
    write_new("plan.json", &bytes);
    // These ephemeral lab issuers exist only in the process-test fixture.
    write_new("lab.clock", &keys.clock);
    write_new("lab.reviewer", &keys.reviewer);
    write_new("lab.board", &keys.board);
    for directory in ["journal", "draws"] {
        fs::DirBuilder::new().mode(0o700).create(directory).unwrap();
    }
    fs::File::open(".").unwrap().sync_all().unwrap();
    publish(obj([
        ("registration", keys.registration()),
        ("plan", pin(hash(&bytes))),
        (
            "public",
            V::string(hex(&ed25519_pubkey_from_seed(&signing))),
        ),
    ]));
}

pub(super) fn control(socket: &str, verb: &str, body: V) -> Result<V, u64> {
    let mut channel = UnixStream::connect(socket).unwrap();
    let uid = fpline_runtime::unix_peer::current_process_uid().unwrap();
    assert!(uid != 0 && fpline_runtime::unix_peer::blocking_peer_uid(&mut channel).unwrap() == uid);
    channel
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    channel
        .set_write_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut frame = encode_sorted(&obj([("verb", V::string(verb)), ("args", body)])).unwrap();
    frame.push(b'\n');
    channel.write_all(&frame).unwrap();
    channel.shutdown(Shutdown::Write).unwrap();
    let mut buffer = Vec::new();
    channel.take(1_048_577).read_to_end(&mut buffer).unwrap();
    assert!(buffer.pop() == Some(b'\n') && !buffer.contains(&b'\n'));
    let reply = parse(&buffer).unwrap();
    if let Some(V::Number(n)) = reply.get("refusal") {
        return Err(n.parse().unwrap());
    }
    Ok(at(&reply, "result").clone())
}

pub(super) fn inspect(socket: &str, req: &V, keys: &Issuers) -> Result<V, u64> {
    let run = |v, a| control(socket, v, a);
    Ok(match string(req, "op") {
        "reserve" | "changed_attempt" | "below_minimum" => {
            let op = string(req, "op");
            let official = digest(&run("attempt", obj([]))?, "attempt");
            let attempt = if op == "changed_attempt" {
                hash(b"spent in another release")
            } else {
                official
            };
            let debit = keys.debit(attempt, if op == "below_minimum" { 7 } else { 8 });
            let r = run("reserve", debit.clone())?;
            assert!(digest(&r, "reservation") == content(&debit));
            r
        }
        "draw" => run("draw", draw())?,
        "commit" => {
            let sent = keys.commit(at(req, "drawn"));
            let posted = run("commit", sent.clone())?;
            assert!(at(&posted, "time_receipt") == at(&sent, "time_receipt"));
            posted
        }
        "close" => {
            let ep = string(req, "episode");
            let sealed = run("close", close(ep, at(req, "frozen"), at(req, "drawn")))?;
            let r = SealReceipt::from_json(&sealed, AccessView::Actor).unwrap();
            verify_seal(&decoded(req, "public"), &r).unwrap();
            assert!(r.revealed_seed.is_none() && r.episode.as_str() == ep);
            assert!(
                digest(&sealed, "truth_commitment") == digest(at(req, "drawn"), "truth_commitment")
            );
            assert!(
                digest(&sealed, "seed_commitment") == digest(at(req, "drawn"), "seed_commitment")
            );
            sealed
        }
        "retire" => {
            let body = run("review", review())?;
            let retirement = keys.retire(body);
            let decided = run("retire", retirement.clone())?;
            assert!(digest(&decided, "retirement") == content(&retirement));
            decided
        }
        "open" => {
            let v = run("reveal", recipient())?;
            // Never export even an erroneously premature opening.
            let ok = req.get("retired").is_some_and(|r| {
                digest(r, "retirement") == content(at(&v, "retirement"))
                    && check_opening(&v, at(req, "drawn"), 1)
            });
            V::Bool(ok)
        }
        "stop" => run("stop", obj([]))?,
        _ => return Err(602),
    })
}

pub fn dispatch() {
    let mut input = Vec::new();
    io::stdin().take(1_048_577).read_to_end(&mut input).unwrap();
    let req = parse(&input).unwrap();
    if string(&req, "op") == "setup" {
        setup(&req);
        return;
    }
    let keys = Issuers {
        clock: read_key("lab.clock"),
        board: read_key("lab.board"),
        reviewer: read_key("lab.reviewer"),
    };
    let response = match inspect(string(&req, "socket"), &req, &keys) {
        Ok(body) => obj([("result", body)]),
        Err(n) => obj([("refusal", V::unsigned(n))]),
    };
    publish(response);
}
