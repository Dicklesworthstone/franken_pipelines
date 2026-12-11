use super::*;
use super::rpc::{archive_body, args, call, configure, ok, refused};
use fpline_core::hash::Hasher;
use fpline_envelope::{JsonValue, json};
use fpline_ledger::DeltaRecord;
use fpline_object::CasStore;
use fpline_runtime::storage::DurabilityClass;

/// Encode an adversarial retained record using the actual service request format.
/// The record is deliberately not a successful packet or qualification admission.
fn packet_request_digest(request: &BTreeMap<String, JsonValue>) -> String {
    let encoded = json::encode_object(request).unwrap();
    let mut digest = Hasher::new();
    digest.update(b"fpline.service.req.v2:");
    for bytes in [b"reader".as_slice(), b"packet.prepare".as_slice(), encoded.as_slice()] {
        digest.update(&u32::try_from(bytes.len()).unwrap().to_le_bytes());
        digest.update(bytes);
    }
    digest.finalize().to_hex()
}

#[test]
fn source_backed_revenue_cos_cannot_be_promoted_through_packet_creation_or_retained_replay() {
    let mut setup = setup(2025, "84", Some("100"), negotiated("84", 2025));
    configure(&mut setup, true);
    let screen_request = args(&setup);
    let computed = call(&mut setup, "ratebase.screen", screen_request.clone(), None); ok(&computed);
    let screen_key = format!("fpline1:{}:rsc:C001060:rev_cos:FY2025:g0", world());
    let screen_body = archive_body(&computed, &screen_key);
    let screen_bytes = json::encode_object(&screen_body).unwrap();
    for grant in &mut setup.rig.fixture.current_rights { grant.byte_objects.insert(hash(&screen_bytes)); }
    setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1);
    configure(&mut setup, true);
    let registered = call(&mut setup, "ratebase.screen.register", screen_request, Some(&screen_key)); ok(&registered);
    let screen = registered.envelope.data()["screen_id"].as_str().unwrap().to_owned();
    let screen_root = Digest::parse_hex(registered.envelope.data()["screen_cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(setup.rig.node.cas().get_verified(screen_root).unwrap().1, screen_bytes);
    for flag in ["assured", "slot_promoted", "known_answer_qualified", "classifier_qualified"] {
        assert_eq!(registered.envelope.data()[flag], JsonValue::Bool(false));
    }
    let batch = setup.rig.node.ledger().batches_for(ContextId::CellScr).last().unwrap();
    let screen_ref = ContextRef { context: ContextId::CellScr, seq: batch.seq, digest: batch.digest() };
    let packet_key = format!("fpline1:{}:pkt:C001060:{screen}:FY2025:g0", world());
    let packet_request = BTreeMap::from([
        ("kind".into(), JsonValue::string("ratebase")),
        ("company_id".into(), JsonValue::string("C001060")),
        ("screen_ref".into(), JsonValue::string(&screen)),
        ("as_of".into(), screen_body["cut_anchor_id"].clone()),
    ]);
    let heads = setup.rig.node.ledger().all_heads();
    let roots = setup.rig.node.cas().published_roots().clone();
    refused(&call(&mut setup, "packet.prepare", packet_request.clone(), Some(&packet_key)), 272);
    assert_eq!(setup.rig.node.ledger().all_heads(), heads);
    assert_eq!(setup.rig.node.cas().published_roots(), &roots);

    // Retain an otherwise coherent packet and real CAS bytes without calling the
    // packet writer. No synthetic qualification witness is supplied. All source,
    // screen and packet artifact permissions remain granted to this reader.
    let world = world().to_string();
    let scoped_key = format!("{}:{world}:6:reader:{packet_key}", world.len());
    let packet_body = BTreeMap::from([
        ("schema".into(), JsonValue::string("fpline.packet.ratebase/1")),
        ("status".into(), JsonValue::string("screen-only-internal-draft")),
        ("recipe".into(), JsonValue::string("rev_cos")),
        ("anchor".into(), screen_body["cut_anchor_id"].clone()),
        ("cut_anchor_digest".into(), screen_body["cut_anchor_digest"].clone()),
        ("cell_fil_seq".into(), screen_body["cell_fil_seq"].clone()),
        ("company_id".into(), JsonValue::string("C001060")),
        ("report_year".into(), JsonValue::unsigned(2025)),
        ("facts".into(), screen_body["filing_inputs"].clone()),
        ("source_evidence_schema".into(), screen_body["source_evidence_schema"].clone()),
        ("screen_ref".into(), JsonValue::string(&screen)),
        ("screen_cell_scr_seq".into(), JsonValue::unsigned(screen_ref.seq)),
        ("screen_cas_blake3".into(), JsonValue::string(screen_root.to_hex())),
        ("write_key_digest".into(), JsonValue::string(hash(scoped_key.as_bytes()).to_hex())),
    ]);
    let packet_bytes = json::encode_object(&packet_body).unwrap();
    let packet_root = {
        let mut cas = CasStore::open(setup.rig.dir.join("cas")).unwrap();
        cas.put_bytes(&packet_bytes).unwrap().0.root
    };
    let packet = format!("pkt_{}", &packet_root.to_hex()[..16]);
    for grant in &mut setup.rig.fixture.current_rights { grant.byte_objects.insert(hash(&packet_bytes)); }
    setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1);
    let mut record = packet_body;
    record.extend([
        ("_idem_key".into(), JsonValue::string(scoped_key)),
        ("_idem_req_digest".into(), JsonValue::string(packet_request_digest(&packet_request))),
        ("_idem_principal".into(), JsonValue::string("reader")),
        ("_idem_status_ref".into(), JsonValue::string(&packet)),
        ("_idem_outcome".into(), JsonValue::string(String::from_utf8(json::encode_object(&BTreeMap::from([
            ("packet_id".into(), JsonValue::string(&packet)),
            ("cas_blake3".into(), JsonValue::string(packet_root.to_hex())),
        ])).unwrap()).unwrap())),
    ]);
    let writer = setup.rig.node.ledger().writer_owner(ContextId::CellScr).unwrap().to_owned();
    let record_time = setup.rig.clock.observe().unwrap();
    setup.rig.node.ledger_mut().append_batch(ContextId::CellScr, "adversarial-rev-cos-packet", writer,
        "packet-boundary-fixture", hash(b"synthetic packet boundary fixture"), DurabilityClass::Durable,
        vec![DeltaRecord { subject: packet.clone(), kind: "packet.ratebase".into(), lane: "operator".into(),
            cas_root: Some(packet_root), refs: vec![screen_ref], payload: json::encode_object(&record).unwrap() }],
        vec![], Some(record_time)).unwrap();

    // Restart recovers that actual packet record and its idempotency entry, but
    // the original screen remains only a screen. Its retained owner declaration
    // is usable without reinstalling today's declaration configuration.
    setup = setup.reopen(); configure(&mut setup, false);
    assert_eq!(setup.rig.node.cas().get_verified(packet_root).unwrap().1, packet_bytes);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    let explanation = call(&mut setup, "explain.id", BTreeMap::from([("id".into(), JsonValue::string(&screen))]), None);
    ok(&explanation); assert_eq!(explanation.envelope.data()["found_live"], JsonValue::Bool(true));
    let replay = call(&mut setup, "packet.prepare", packet_request, Some(&packet_key)); refused(&replay, 201);
    let explanation = call(&mut setup, "explain.id", BTreeMap::from([("id".into(), JsonValue::string(&packet))]), None);
    refused(&explanation, 201);
    for reply in [&replay, &explanation] {
        for field in ["outcome_json", "packet_id", "cas_blake3", "found_live"] {
            assert!(!reply.envelope.data().contains_key(field), "unsupported packet exposed {field}");
        }
    }
    let from = setup.anchor.clone();
    let diff = call(&mut setup, "anchor.diff", BTreeMap::from([
        ("from".into(), JsonValue::string(from)), ("kind".into(), JsonValue::string("packet.ratebase")),
        ("subject".into(), JsonValue::string(packet)), ("limit".into(), JsonValue::unsigned(1)),
    ]), None);
    ok(&diff);
    assert_eq!(diff.envelope.data()["entries"], JsonValue::Array(vec![]));
    assert_eq!(diff.envelope.data()["seen_delta_count"], JsonValue::unsigned(0));
    assert_eq!(diff.envelope.data()["complete"], JsonValue::Bool(true));
    assert_eq!(diff.envelope.data()["next_cursor"], JsonValue::Null);
    assert_eq!(setup.rig.node.ledger().all_heads(), heads);
    assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}
