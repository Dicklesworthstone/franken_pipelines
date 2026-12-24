//! Synthetic governed captures, a separate legal issuer witness, daemon
//! restart, authority changes and BD-042 evidence. No official source claim.
use super::*;
#[path = "../tariff_capture/log.rs"]
mod log;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_service::{
    ServiceReply, ServiceRequest, filing_config::FilingDeploymentConfig,
    tariff_capture::mapping_handle,
};
#[path = "../filing_config_common/mod.rs"]
mod owner;
use owner::{object, text};

fn mapping(t: &tariff::Tariff, term: &str, rule: &str) -> JsonValue {
    let doc = decode_etariff(t.raw.as_bytes()).unwrap();
    let tariff = &doc.tariffs()[0];
    let row = &tariff.records()[0];
    let k = tariff.record_key(row).unwrap();
    let start = row
        .field("record_plain_text")
        .unwrap()
        .value()
        .unwrap()
        .find(&t.text)
        .unwrap();
    let period = current_span();
    object([
        ("schema", text("fpline.tariff-capture/1")),
        ("term", text(term)),
        ("rule", text(rule)),
        ("instrument", text(t.instrument())),
        ("review_sha256", JsonValue::Null),
        (
            "interval",
            JsonValue::Array(vec![
                JsonValue::Number(period.start().unix_seconds().to_string()),
                JsonValue::Number(period.end().unix_seconds().to_string()),
            ]),
        ),
        (
            "selector",
            object([
                ("source", text(sha(t.raw.as_bytes()).to_hex())),
                ("clause", text("CLAUSE-current-basis")),
                (
                    "record",
                    object([
                        ("company_id", text(k.company_id)),
                        ("tariff_id", text(k.tariff_id)),
                        ("record_id", text(k.record_id)),
                        ("option_code", text(k.option_code)),
                        ("version", text(k.version)),
                    ]),
                ),
                ("decoded_text_start", JsonValue::unsigned(start as u64)),
                (
                    "decoded_text_end",
                    JsonValue::unsigned((start + t.text.len()) as u64),
                ),
                ("original_tag", JsonValue::Null),
            ]),
        ),
    ])
}

fn read(
    node: &mut ServiceNode,
    credential: &SessionCredential,
    anchor: &str,
    term: &str,
    override_share: bool,
) -> ServiceReply {
    let mut args = BTreeMap::from([
        ("term".into(), text(term)),
        ("as_of".into(), text(anchor)),
        ("allow_older_cut".into(), JsonValue::Bool(true)),
    ]);
    if override_share {
        args.insert("owner_share".into(), JsonValue::unsigned(1));
    }
    node.dispatch(ServiceRequest {
        credential: credential.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "tariff.capture.show".into(),
        args,
        idempotency_key: None,
    })
}

fn denied(reply: ServiceReply, code: u16) -> JsonValue {
    assert_eq!(
        reply.envelope.refusal().unwrap().code(),
        code,
        "{}",
        reply.human
    );
    for k in ["capture", "cat_id", "review_sha256", "clause"] {
        assert!(!reply.envelope.data().contains_key(k));
    }
    let refusal = reply.envelope.refusal().unwrap();
    object([
        ("code", text(format!("FPLINE-REF-{:03}", refusal.code()))),
        ("title", text(refusal.title())),
        ("why", text(refusal.why())),
    ])
}

fn parse(value: &JsonValue) -> FilingDeploymentConfig {
    FilingDeploymentConfig::parse(&json::encode(value).unwrap()).unwrap()
}

#[test]
fn governed_capture_restarts_rechecks_and_logs() {
    let mut t = tariff::Tariff::basis("current-basis", current_span());
    let clause =
        "Synthetic fixed price for transport. The carrier keeps cost savings. Taxes pass through.";
    t.raw = t.raw.replace(&t.text.replace('&', "&amp;"), clause);
    t.text = clause.to_owned();
    t.witness = format!(
        "Synthetic final issuer witness for {} and {}",
        sha(t.raw.as_bytes()).to_hex(),
        sha(t.text.as_bytes()).to_hex()
    );
    let mut bad_span = mapping(&t, "bad.span", "contract_fixed");
    *owner::path(&mut bad_span, &["selector", "decoded_text_start"]) = JsonValue::unsigned(0);
    let declarations = [
        ("transport", mapping(&t, "transport", "contract_fixed")),
        ("tax", mapping(&t, "tax", "pass_through")),
        ("formula", mapping(&t, "formula", "negotiated_formula")),
        ("fitted", mapping(&t, "fitted", "fitted_share")),
        ("bad.span", bad_span),
        ("bad.term", mapping(&t, "different", "contract_fixed")),
    ];
    let documents: Vec<_> = declarations
        .iter()
        .map(|(_, v)| json::encode(v).unwrap())
        .collect();
    let mut bytes = vec![t.raw.as_bytes(), t.witness.as_bytes()];
    bytes.extend(documents.iter().map(Vec::as_slice));
    let mut rig = Rig::new(&bytes);
    let captures = rig.inputs(&bytes);
    let fact = t.fact(&captures[0], &captures[1], 1);
    let anchor = rig
        .admit(
            &fact,
            vec![&captures[0]],
            &captures[1],
            "tariff-capture",
            120,
        )
        .anchor;
    rig.time(130);
    let mut scope = rig.scope.clone();
    scope.context = id("CELL-FIL");
    let f = &rig.fixture;
    let mut config = owner::bundle(
        &world(),
        f.disclosure.epoch(),
        &Label::public(),
        &f.entitlements,
        &f.current_rights,
        &scope,
        &f.usage,
    );
    let fields = owner::map(&mut config);
    fields.insert("schema".into(), text("fpline.filing-deployment/16"));
    for key in [
        "return_mappings",
        "cross_schedule_inputs",
        "keystone_inputs",
        "pct_inputs",
        "page520_panels",
        "rev_cos_inputs",
        "ceiling_inputs",
        "workpaper_inputs",
        "notice_inputs",
        "index_known_answers",
        "notice_history_known_answers",
        "forecast_filing_sources",
    ] {
        fields.insert(key.into(), JsonValue::Array(vec![]));
    }
    let rows: Vec<_> = declarations
        .iter()
        .zip(&captures[2..])
        .map(|((term, _), capture)| {
            object([
                ("reader", text("reader")),
                ("term", text(term)),
                ("expected_fact", text(fact.id())),
                ("mapping", mapping_handle(capture).unwrap()),
            ])
        })
        .collect();
    fields.insert("tariff_captures".into(), JsonValue::Array(rows.clone()));
    let mut duplicate = config.clone();
    let JsonValue::Array(entries) = owner::path(&mut duplicate, &["tariff_captures"]) else {
        unreachable!()
    };
    entries.push(rows[0].clone());
    assert!(FilingDeploymentConfig::parse(&json::encode(&duplicate).unwrap()).is_err());
    let mut changed = config.clone();
    owner::map(&mut changed).insert(
        "tariff_captures".into(),
        JsonValue::Array(rows[1..].to_vec()),
    );
    assert_ne!(
        parse(&config).authorization_digest(),
        parse(&changed).authorization_digest()
    );
    // Revoke only the mapping's free-text permission at a later policy
    // epoch. The selected legal version and historical anchor are unchanged.
    let mut rights = f.current_rights.clone();
    let mut removed = false;
    for grant in &mut rights {
        if grant.source.source.to_hex() == sha(&documents[0]).to_hex() {
            removed |= grant.forms.remove(&DisclosureForm::FreeText);
        }
    }
    assert!(removed);
    let next = owner::bundle(
        &world(),
        f.disclosure.epoch() + 1,
        &Label::public(),
        &f.entitlements,
        &rights,
        &scope,
        &f.usage,
    );
    let mut revoked = config.clone();
    *owner::path(&mut revoked, &["policy"]) = next.get("policy").unwrap().clone();
    let Rig {
        dir, node, clock, ..
    } = rig;
    drop(node);
    let open = |config: &JsonValue| {
        let mut node = ServiceNode::open_with_clock(
            ProcessRole::Daemon,
            &dir,
            world(),
            [73; 32],
            None,
            Box::new(clock.clone()),
        )
        .unwrap();
        node.install_filing_deployment(parse(config)).unwrap();
        let credential = node.sessions_mut().issue(
            "reader",
            [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]
                .into_iter()
                .collect(),
            CallerSurface::Service,
            "fplined",
            501,
        );
        (node, credential)
    };
    let (mut node, credential) = open(&config);
    let mut show = |term: &str| {
        let reply = read(&mut node, &credential, &anchor, term, false);
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        assert!(!reply.human.contains(clause));
        let data = reply.envelope.data();
        let body = &data["capture"];
        assert_eq!(body.get("legal_fact"), Some(&text(fact.id())));
        assert_eq!(
            body.get("span_sha256"),
            Some(&text(sha(t.text.as_bytes()).to_hex()))
        );
        assert_eq!(
            data["cat_id"],
            text(format!("cat_{}", hash(&json::encode(body).unwrap())))
        );
        let JsonValue::Object(flags) = &data["flags"] else {
            unreachable!()
        };
        assert_eq!(flags.len(), 10);
        assert!(flags.values().all(|v| *v == JsonValue::Bool(false)));
        JsonValue::Object(data.clone())
    };
    let first = show("transport");
    let pass = show("tax");
    let formula = denied(read(&mut node, &credential, &anchor, "formula", false), 704);
    let fitted = denied(read(&mut node, &credential, &anchor, "fitted", false), 704);
    let wrong_span = denied(
        read(&mut node, &credential, &anchor, "bad.span", false),
        270,
    );
    let wrong_term = denied(
        read(&mut node, &credential, &anchor, "bad.term", false),
        270,
    );
    let injected = denied(
        read(&mut node, &credential, &anchor, "transport", true),
        201,
    );
    drop(node);
    let (mut node, credential) = open(&config);
    let reply = read(&mut node, &credential, &anchor, "transport", false);
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    let replay = JsonValue::Object(reply.envelope.data().clone());
    assert_eq!(
        json::encode(&first).unwrap(),
        json::encode(&replay).unwrap()
    );
    drop(node);
    let (mut node, credential) = open(&revoked);
    denied(
        read(&mut node, &credential, &anchor, "transport", false),
        270,
    );
    let still_visible = read(&mut node, &credential, &anchor, "tax", false);
    assert_eq!(still_visible.exit, ExitCode::Ok, "{}", still_visible.human);
    assert_eq!(
        JsonValue::Object(still_visible.envelope.data().clone()),
        pass
    );
    let frames = object([
        ("first", first),
        ("pass", pass),
        ("replay", replay),
        ("formula", formula),
        ("fitted", fitted),
        ("span", wrong_span),
        ("term", wrong_term),
        ("override", injected),
        ("authority", text(fact.id())),
        ("source", text(sha(t.raw.as_bytes()).to_hex())),
        ("mapping", text(sha(&documents[0]).to_hex())),
    ]);
    log::evidence_log(&dir, &frames);
}
