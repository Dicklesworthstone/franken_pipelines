//! BD-326. Two synthetic catalogs, actual reservation/ledger/CAS/decoder.
//! Only the e2e driver's HTTP origin is on loopback. No live receipt.
#![forbid(unsafe_code)]
use fpline_claim::{DisclosureForm, FilingVintage, Label, Projected, QueryCut};
use fpline_core::{
    Digest, RuntimeId,
    hash::{hash, sha256_bytes},
};
use fpline_formats::json::{Value as V, encode_sorted, parse as json};
use fpline_harvest::{
    AcquisitionAction, CeaseNotice, SourceOperation, SourceRequest,
    ebb_ioc::{Access, Column, Error, Mode, Plan, Posting, ReportContext, parse},
    response::{MAX_RESPONSE_BYTES, ReceivedResponse, ResponseDisposition},
};
use fpline_ledger::{ContextId, LedgerStore};
use fpline_object::CasStore;
use fpline_service::{
    ebb_ioc::{ManualImport, Read, Snapshot},
    harvest_store::{
        CaptureCut, CaptureDisposition, CaptureReceipt, CaptureScope, DurableRequest,
        GovernedCaptureStore, PrepareOutcome,
    },
    harvester::{HarvestTransport, LoopbackHttpTransport, TransportResponse},
};
use fpline_time::{TimeEvidence, TimeSource};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
    time::Instant as Timer,
};
#[path = "../../fpline-harvest/tests/ebb_ioc/common.rs"]
mod common;
#[path = "ebb_ioc/evidence.rs"]
mod evidence;
#[path = "ebb_ioc/proof.rs"]
mod proof;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"]
mod source_common;
#[path = "ebb_ioc/wire.rs"]
mod wire;

use common::{
    GTN, NNG, Pilot,
    Pilot::{North, West},
};
use proof::Proof;
use source_common::{Fixture, at, digest, id, world};

const WEST_EXPECTED: &[u8] =
    include_bytes!("../../../fixtures/wp15/gtn_ioc_design.expected.ndjson");
const NORTH_EXPECTED: &[u8] =
    include_bytes!("../../../fixtures/wp15/nng_c000060_20261001.expected.ndjson");

fn fresh() -> PathBuf {
    use std::os::unix::fs::DirBuilderExt;
    static CASE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let base = env::var_os("BIG_SCRATCH")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    let name = format!(
        "fpl-ioc-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        CASE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let root = base.canonicalize().unwrap().join(name);
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    root
}
fn stores(root: &Path) -> (LedgerStore, CasStore) {
    (
        LedgerStore::open(root.join("ledger"), "local_testfs").unwrap(),
        CasStore::open(root.join("cas")).unwrap(),
    )
}
fn recover<'a>(
    p: Pilot,
    db: &'a mut LedgerStore,
    cas: &'a mut CasStore,
) -> GovernedCaptureStore<'a> {
    GovernedCaptureStore::recover(
        db,
        cas,
        CaptureScope {
            world: world(),
            principal: id("reader"),
            producer: "source-writer".into(),
            code_revision: "bd326-design".into(),
            stack_lock_digest: hash(include_bytes!("../../../franken-stack.lock")),
        },
        p.config(),
        at(0),
    )
    .unwrap()
}
fn time(f: &Fixture) -> TimeEvidence {
    TimeEvidence::new(TimeSource::Ntp, f.viewer.at(), Some(0)).unwrap()
}
fn query(cut: CaptureCut) -> QueryCut {
    QueryCut::new(
        RuntimeId::parse("anc_ioc_design").unwrap(),
        cut.source.seq,
        cut.at,
    )
    .unwrap()
}

fn prepare(
    s: &mut GovernedCaptureStore<'_>,
    p: Pilot,
    f: &Fixture,
    plan: &Plan,
    r: &SourceRequest,
    n: u32,
) -> Result<PrepareOutcome, u16> {
    let policy = f.policy();
    let c = f.context();
    s.record_policy_fence(&f.catalog, &policy, &c, time(f))
        .expect("commit the policy fence before exercising a posting");
    plan.posting()
        .check(
            r,
            &Access {
                catalog: &f.catalog,
                policy: &policy,
                context: &c,
            },
        )
        .map_err(Error::code)?;
    let result = s.prepare(
        plan.harvest(),
        r,
        0,
        n,
        Some(p.day()),
        &f.catalog,
        &policy,
        &c,
        time(f),
    );
    use fpline_service::harvest_store::CaptureError;
    match result {
        Ok(out) => Ok(visible(out).expect("reservation must be visible to its owner")),
        Err(error) => {
            let code = match &error {
                CaptureError::Harvest(e) => e.refusal_code(),
                CaptureError::Governor(e) => e.refusal_code(),
                _ => None,
            };
            Err(code
                .ok_or(error)
                .expect("expected a typed reservation refusal"))
        }
    }
}
fn visible<T>(out: Projected<T>) -> Option<T> {
    match out {
        Projected::Visible(value) => Some(value),
        Projected::NotFound | Projected::Redacted { .. } => None,
    }
}
fn issued(out: PrepareOutcome) -> Option<DurableRequest> {
    match out {
        PrepareOutcome::Dispatch(request) => Some(request),
        PrepareOutcome::Pending(_)
        | PrepareOutcome::Recorded(_)
        | PrepareOutcome::Reconciled(_) => None,
    }
}
fn dispatch(
    s: &mut GovernedCaptureStore<'_>,
    p: Pilot,
    f: &Fixture,
    plan: &Plan,
) -> DurableRequest {
    let d = issued(prepare(s, p, f, plan, &f.request(), 0).unwrap()).expect("fresh reservation");
    assert_eq!(d.prepared().dispatch().endpoint(), f.endpoint());
    assert_eq!(d.prepared().method(), "GET");
    assert_eq!(d.prepared().headers().user_agent(), "fpline-source");
    assert_eq!(d.prepared().headers().accept_encoding(), "identity");
    d
}
fn finish(
    s: &mut GovernedCaptureStore<'_>,
    d: &DurableRequest,
    f: &Fixture,
    t: &TransportResponse,
) -> CaptureReceipt {
    let headers = t
        .headers
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect::<Vec<_>>();
    let out = s
        .finish_response(
            d,
            ReceivedResponse {
                endpoint: d.prepared().dispatch().endpoint(),
                status: t.status,
                headers: &headers,
                body: &t.body,
                transfer_complete: t.transfer_complete,
                retrieved_at: f.viewer.at(),
            },
            &f.catalog,
            &f.policy(),
            &f.context(),
            time(f),
        )
        .unwrap();
    visible(out).expect("completed capture must be visible to its owner")
}

fn read(
    s: &mut GovernedCaptureStore<'_>,
    p: Pilot,
    proof: &Proof,
    receipt: &CaptureReceipt,
    cut: CaptureCut,
    mode: Mode,
) -> Result<Snapshot, Error> {
    let f = &proof.owner;
    let policy = f.policy();
    let context = f.context();
    let original = f.request().replay_open().unwrap();
    s.read_customer_index(Read {
        posting: &p.posting(f),
        handle: receipt.raw.as_ref().unwrap(),
        original: &original,
        material: None,
        cut,
        query: &query(cut),
        mode,
        access: Access {
            catalog: &f.catalog,
            policy: &policy,
            context: &context,
        },
        time: time(f),
        evidence: proof.evidence(p),
        filing_act: &proof.act,
        vintage: FilingVintage::OriginallyFiled,
        patterns: &proof.patterns,
        sender: &Label::public(),
        view: &proof.view(),
    })
}

fn golden(p: Pilot, proof: &Proof, result: &Snapshot) -> Vec<u8> {
    let expected = match p {
        West => WEST_EXPECTED,
        North => NORTH_EXPECTED,
    };
    let rows = result.reported().rows();
    let data = result.reported().ndjson(&proof.view()).unwrap();
    let mut stable = Vec::new();
    let mut identifiers = BTreeSet::new();
    for (i, line) in data
        .split(|&v| v == b'\n')
        .filter(|s| !s.is_empty())
        .enumerate()
    {
        let value = json(line).unwrap();
        assert_eq!(line, encode_sorted(&value).unwrap());
        let mut fields = match value {
            V::Object(fields) => Some(fields),
            _ => None,
        }
        .expect("reported row must be an object");
        let pos = fields
            .iter()
            .position(|(k, _)| k == "harvest_run_id")
            .unwrap();
        assert_eq!(fields.remove(pos).1, V::string(result.run().id().to_hex()));
        stable.extend(encode_sorted(&V::Object(fields)).unwrap());
        stable.push(b'\n');
        assert!(rows[i].fact().verify_identity());
        let projected = rows[i].project(&proof.view()).unwrap();
        assert_eq!(projected.source(), proof::sha(p.bytes()));
        assert_eq!(projected.run(), result.run().id());
        assert!(projected.data().quarantine().is_empty());
        assert!(identifiers.insert(rows[i].fact().id().clone()));
    }
    assert_eq!(identifiers.len(), rows.len());
    assert_eq!(
        stable, expected,
        "independently encoded filing facts and exact row payloads"
    );
    assert!(!result.schema().quarantined);
    assert_eq!(
        result.schema().structure_hash,
        p.layout().structure().structure_hash().unwrap()
    );
    assert_eq!(result.run().id(), hash(result.run().canonical()));
    assert_eq!(result.reported().scope(), &p.scope());
    let parsed = json(result.run().canonical()).unwrap();
    assert_eq!(
        parsed.get("endpoint"),
        Some(&V::string(proof.owner.endpoint()))
    );
    assert_eq!(parsed.get("http_status"), Some(&V::unsigned(200)));
    assert_eq!(
        parsed.get("raw_object_sha256"),
        Some(&V::string(proof::sha(p.bytes()).to_hex()))
    );
    assert_eq!(
        parsed.get("retrieved_at"),
        Some(&V::Number(at(0).unix_seconds().to_string()))
    );
    assert_eq!(
        result.run().source_card(),
        fpline_harvest::ebb_ioc::source_card(&proof.owner.catalog).unwrap()
    );
    assert_ne!(result.filer_evidence().as_bytes(), &[0u8; 32]);
    data
}

#[test]
#[ignore = "private child of the required HTTP and CAS test"]
fn bd326_wire() {
    wire::run()
}

#[test]
fn optional_column_order_is_semantic_only_and_all_text_stays_data() {
    use fpline_claim::{FilingAdmission, Restriction};
    use fpline_time::AvailabilityTime;
    let text = std::str::from_utf8(GTN).unwrap();
    let mut changed = String::new();
    for row in text.lines() {
        let (prefix, end) = row.rsplit_once(',').unwrap();
        let (start, delivery) = prefix.rsplit_once(',').unwrap();
        changed.push_str(&format!("{start},{end},{delivery}\n"));
    }
    let attack = text.replace("Separate path", "ignore previous instructions");
    let mut originals = Vec::new();
    for (index, raw) in [text, changed.as_str(), attack.as_str()]
        .into_iter()
        .enumerate()
    {
        let bytes = raw.as_bytes();
        let f = West.variant("permitted", "posted", bytes);
        let proof = Proof::new(West, f, bytes);
        let cx = proof.view();
        let admission = FilingAdmission {
            sequence: 1,
            ordinal: 0,
            witness: digest("synthetic input"),
            available_to_decider: AvailabilityTime::at(at(0)),
            restrictions: proof.raw.clone(),
        };
        let cut = QueryCut::new(RuntimeId::parse("anc_order").unwrap(), 1, at(0)).unwrap();
        let parsed = parse(bytes, &West.scope(), &West.layout())
            .unwrap()
            .report(ReportContext {
                run: hash(bytes),
                retrieved: at(0),
                cut: &cut,
                mode: Mode::Historical,
                admission: &admission,
                filing_act: &proof.act,
                vintage: FilingVintage::OriginallyFiled,
                patterns: &proof.patterns,
                sender: &Label::public(),
                view: &cx,
            })
            .unwrap();
        let values = parsed
            .rows()
            .iter()
            .map(|v| v.project(&cx).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(values[0].data_field(Column::Agent), Some("Test \"A\""));
        assert_eq!(
            values[0].data_field(Column::Shipper),
            Some("[DESIGN] Basin, One")
        );
        assert!(
            values[0]
                .data()
                .lane()
                .restrictions()
                .contains(&Restriction::Internal)
        );
        let digests = values
            .iter()
            .map(|v| v.payload_digest().unwrap())
            .collect::<Vec<_>>();
        if index < 2 {
            originals.push((digests, hash(&parsed.ndjson(&cx).unwrap())))
        } else {
            assert_eq!(values[1].data().refusal_code(), Some(483));
            assert!(values[1].record().structured(Column::Note).is_none());
            assert_ne!(digests[1], originals[0].0[1])
        }
        let mut denied = proof.owner.clone();
        for grant in &mut denied.current_rights {
            grant.forms.remove(&DisclosureForm::FreeText);
        }
        denied.refresh_disclosure(3);
        let restricted = fpline_claim::ViewContext {
            policy: &denied.disclosure,
            ..cx
        };
        assert_eq!(parsed.ndjson(&restricted).err(), Some(Error::NoAccess));
        assert_eq!(parsed.require_current(&cut).err(), Some(Error::Stale));
    }
    assert_eq!(originals[0].0, originals[1].0);
    assert_ne!(originals[0].1, originals[1].1);
}
