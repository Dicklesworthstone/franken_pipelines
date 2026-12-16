use super::*;
use crate::forecast_log::ForecastLogPolicies;
use fpline_claim::FilingQName;
use fpline_forecast::{
    ed25519_pubkey_from_seed,
    ledger::{BlindedCommitment, BlindingNonce},
    sign_ed25519,
    transparency::{LogReceiptProof, PinnedLog},
};
use fpline_formats::hex::encode;

#[test]
fn quarantined_prose_stays_data_through_the_public_export_reader() {
    use fpline_claim::{
        DisclosureForm, DisclosurePolicy, DisclosureUse, DisclosureVenue, Label, Projected,
        Recipient, RightsGrant, ScopeId, SourceUse, ViewContext, ViewerContext,
    };
    use fpline_core::WorldId;
    use fpline_filing::untrusted_ingest::{GuardedEnvelopeSlot, IngestFieldKind, RawSpanLocator};
    use fpline_time::TimeInterval;
    let xml =
        include_bytes!("../../../../data/fixtures/untrusted_ingest/etariff_m0_four_systems.xml");
    let dir = std::env::temp_dir().join(format!(
        "bd314-boundary-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let cas = CasStore::open(dir).unwrap();
    let at = Instant::from_unix_seconds(1_767_312_000);
    let intake = clause::Intake::new(&cas, at).unwrap();
    let batch = intake
        .parse(
            fpline_object::build_merkle_layout(xml).root,
            "C000702",
            at,
            xml,
        )
        .unwrap();
    let span=batch.text_spans.iter().find(|s|s.field_kind()==IngestFieldKind::EtariffPlainText &&
        matches!(s.raw_locator(),RawSpanLocator::EtariffXml{company_id:Some(cid),..} if cid=="C000702")).unwrap();
    let world = WorldId::parse("sho.fuelreview.1").unwrap();
    let purpose = ScopeId::parse("review").unwrap();
    let venue = DisclosureVenue::Internal(ScopeId::parse("fixture").unwrap());
    let viewer = ViewerContext::from_resolved(
        world.clone(),
        Recipient::Principal(ScopeId::parse("reader").unwrap()),
        purpose.clone(),
        at,
    );
    let mut usage = DisclosureUse {
        venue: venue.clone(),
        form: DisclosureForm::TypedValue,
        sources: BTreeMap::new(),
    };
    let grants = span
        .required_rights()
        .iter()
        .enumerate()
        .map(|(i, source)| {
            usage.sources.insert(*source, SourceUse::default());
            RightsGrant {
                id: ScopeId::parse(&format!("fixture-{i}")).unwrap(),
                source: *source,
                world: world.clone(),
                recipients: BTreeSet::from([viewer.recipient().clone()]),
                purposes: BTreeSet::from([purpose.clone()]),
                venues: BTreeSet::from([venue.clone()]),
                forms: BTreeSet::from([DisclosureForm::TypedValue, DisclosureForm::FreeText]),
                fields: BTreeSet::new(),
                byte_objects: BTreeSet::new(),
                reconstruction_inputs: BTreeSet::new(),
                required_conditions: BTreeSet::new(),
                validity: TimeInterval::new(
                    Instant::from_unix_seconds(0),
                    Instant::from_unix_seconds(1_800_000_000),
                )
                .unwrap(),
            }
        })
        .collect();
    let policy = DisclosurePolicy::new(1, vec![(world, Label::public())], vec![], grants).unwrap();
    let view = ViewContext {
        viewer: &viewer,
        policy: &policy,
        usage: &usage,
    };
    let Projected::Visible(Ok(data)) = span.project(&view).unwrap() else {
        panic!("expected fixture data")
    };
    assert_eq!(data.refusal_code(), Some(483));
    assert!(!data.quarantine().is_empty());
    assert_eq!(
        span.require_not_instruction_slot(GuardedEnvelopeSlot::EffectArg)
            .unwrap_err()
            .refusal_code(),
        483
    );
}

#[test]
fn panel_selection_independent_of_p520_residuals() {
    let mut inventory = Inventory {
        cut: Instant::from_unix_seconds(1_800_000_000),
        snapshot: String::new(),
        synthetic_replay: false,
        systems: BTreeMap::new(),
    };
    let member = |name: &str| {
        FilingDimensionValue::Explicit(FilingQName {
            namespace: "urn:fuel".into(),
            local_name: name.into(),
        })
    };
    for n in (1..=23).rev() {
        for year in 2023..=2025 {
            inventory
                .systems
                .insert((format!("C{n:06}"), year), BTreeSet::from([member("Main")]));
        }
    }
    inventory.systems.remove(&("C000001".into(), 2025));
    inventory
        .systems
        .get_mut(&("C000002".into(), 2023))
        .unwrap()
        .insert(member("Other"));
    let selected = inventory.select(2023).unwrap();
    assert_eq!(
        selected.0,
        (3..=22)
            .map(|n| format!("C{n:06}"))
            .collect::<BTreeSet<_>>()
    );
    let bytes = json::encode(&selected.1).unwrap();
    for measurements in [
        b"retained=1 used=999".as_slice(),
        b"retained=999 used=1",
        b"no fuel measurements",
    ] {
        inventory.snapshot = encode(&sha256_bytes(measurements));
        let (panel, order) = inventory.select(2023).unwrap();
        assert_eq!(panel, selected.0);
        assert_eq!(json::encode(&order).unwrap(), bytes);
    }
}

#[test]
fn superseding_tariff_selects_effective_interval() {
    // Two separate weekly exports, neither of which contains the other
    // version. The second begins on the leap day of the middle year.
    let original =
        include_str!("../../../../data/fixtures/untrusted_ingest/etariff_m0_four_systems.xml")
            .replace("2024-07-01", "2022-07-01")
            .replace("2024-06-15", "2022-06-15");
    let next = original
        .replace("5.2.0", "5.3.0")
        .replace("62601", "62602")
        .replace("2022-07-01", "2024-02-29")
        .replace("2022-06-15", "2024-02-12");
    let dir = std::env::temp_dir().join(format!(
        "bd314-dates-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let store = dir.join("exports");
    let cid = "C000626";
    let read = |name: &str, xml: &str| {
        let file = dir.join(name);
        std::fs::write(&file, xml).unwrap();
        let bytes = clause::import(
            cid,
            "https://etariff.ferc.gov/TariffList.aspx?cid=C000626",
            "2026-01-02T00:00:00Z",
            file.to_str().unwrap(),
            store.to_str().unwrap(),
        )
        .unwrap();
        json::parse(&bytes).unwrap()
    };
    let a = read("a.xml", &original);
    let b = read("b.xml", &next);
    let system = FilingDimensionValue::Explicit(FilingQName {
        namespace: "urn:bd314".into(),
        local_name: "Main".into(),
    });
    let inventory = Inventory {
        cut: Instant::from_unix_seconds(1_767_312_000),
        snapshot: encode(&sha256_bytes(b"synthetic annual roster")),
        synthetic_replay: true,
        systems: (2023..=2025)
            .map(|year| ((cid.into(), year), BTreeSet::from([system.clone()])))
            .collect(),
    };
    let cas = CasStore::open(&store).unwrap();
    let choose = |years: &[i32], records: Vec<Value>| {
        object([
            ("cid", text(cid)),
            ("years", Value::Array(years.iter().map(number).collect())),
            ("disposition", text("captured")),
            ("service", text("FT-1")),
            ("field", text("rtf")),
            ("unit", text("Dth")),
            ("basis", text("receipt")),
            ("records", Value::Array(records)),
        ])
    };
    let prepare = |choices| {
        prepare::draft(
            &inventory,
            2023,
            &Value::Array(choices),
            clause::Intake::new(&cas, inventory.cut).unwrap(),
        )
    };
    let plan = prepare(vec![choose(
        &[2025, 2023, 2024],
        vec![b.clone(), a.clone()],
    )])
    .unwrap();
    let rows = array(get(&plan, "rows").unwrap(), 3).unwrap();
    let dates: Vec<_> = rows
        .iter()
        .flat_map(|row| array(get(row, "clauses").unwrap(), 2).unwrap())
        .map(|v| {
            assert_eq!(field(v, "field").unwrap(), "rtf");
            assert_eq!(v.get("span_sha256"), a.get("rtf_sha256"));
            (
                field(v, "version").unwrap(),
                field(v, "from").unwrap(),
                field(v, "until").unwrap(),
            )
        })
        .collect();
    assert_eq!(
        dates,
        [
            ("5.2.0", "2023-01-01", "2024-01-01"),
            ("5.2.0", "2024-01-01", "2024-02-29"),
            ("5.3.0", "2024-02-29", "2025-01-01"),
            ("5.3.0", "2025-01-01", "2026-01-01"),
        ]
    );
    // The earlier export was used for all of 2024. The separately
    // selected 2025 export proves that this would overstate its interval.
    let stale = [choose(&[2023, 2024], vec![a]), choose(&[2025], vec![b])];
    for choices in [stale.to_vec(), stale.into_iter().rev().collect()] {
        assert!(matches!(
            prepare(choices),
            Err(Error::Invalid(
                "conflicting or superseded record in requested interval"
            ))
        ));
    }
}

#[test]
fn non_in_kind_kept_distinct() {
    let mut coverage = Coverage::default();
    let unresolved = object(CASH.map(|key| (key, Value::Null)));
    coverage.add("captured", &unresolved).unwrap();
    coverage.add("non_in_kind_clause", &unresolved).unwrap();
    for extra in 1..=100 {
        coverage.add("no_public_tariff", &unresolved).unwrap();
        assert_eq!(coverage.captured, 1);
        assert_eq!(coverage.non_in_kind, 1);
        assert_eq!(coverage.missing["no_public_tariff"], extra);
    }
    assert_eq!(coverage.render().get("filer_years"), Some(&number(102)));
}

#[test]
fn witnessed_opening_binds_declaration_nonce_log_and_both_clock_edges() {
    // Separate deterministic signing keys for an isolated test log and witness.
    let log = [13; 32];
    let witness = [71; 32];
    let public = ed25519_pubkey_from_seed(&log);
    let observer = ed25519_pubkey_from_seed(&witness);
    let empty = sha256_bytes(b"");
    let name = "bd314-synthetic";
    let policy = PinnedLog::new(name, public, observer, 0, empty, 1_700_000_000).unwrap();
    let row = object([
        ("question_id", text(GATE)),
        ("log_id", text(name)),
        ("log_key", text(encode(&public))),
        ("witness_key", text(encode(&observer))),
        ("pinned_size", number(0)),
        ("pinned_root", text(encode(&empty))),
        ("pinned_at_unix_secs", number(1_700_000_000)),
    ]);
    let doc = object([
        ("schema", text("fpline.forecast-log-policies/1")),
        ("logs", Value::Array(vec![row])),
    ]);
    let policies = ForecastLogPolicies::parse(&json::encode(&doc).unwrap()).unwrap();
    let mut declaration = Declaration {
        bytes: b"synthetic panel private declaration".to_vec(),
        cut: 1_770_000_000,
        opens: 1_780_000_000,
        policy: policy.policy_digest(),
        full: true,
    };
    let nonce = BlindingNonce::from_bytes(sha256_bytes(b"test nonce")).unwrap();
    let commitment =
        BlindedCommitment::commit_fuel_panel(declaration.digest(), nonce).commitment_digest;
    let signed = |time: i64| {
        let mut leaf = [0; 33];
        leaf[1..].copy_from_slice(commitment.as_bytes());
        let mut proof = LogReceiptProof {
            commitment,
            root: sha256_bytes(&leaf),
            leaf_index: 0,
            tree_size: 1,
            receipt_unix_secs: time,
            earliest_unix_secs: time - 1,
            latest_unix_secs: time + 1,
            log_signature: [0; 64],
            witness_signature: [0; 64],
            inclusion_path: vec![],
            consistency_path: vec![],
        };
        proof.log_signature = sign_ed25519(&log, &proof.checkpoint_signing_bytes(&policy)).1;
        proof.witness_signature = sign_ed25519(&witness, &proof.witness_signing_bytes(&policy)).1;
        proof.encode().unwrap()
    };
    let receipt = signed(1_775_000_000);
    let result = command::verify(&declaration, nonce, &policies, &receipt).unwrap();
    assert_eq!(
        json::parse(&result).unwrap().get("outcome_access"),
        Some(&Value::Bool(false))
    );
    assert!(
        !String::from_utf8(result)
            .unwrap()
            .contains("private declaration")
    );
    for t in [declaration.cut + 1, declaration.opens - 1] {
        assert!(matches!(
            command::verify(&declaration, nonce, &policies, &signed(t)),
            Err(Error::Refusal(608))
        ));
    }
    let wrong = BlindingNonce::from_bytes(sha256_bytes(b"other nonce")).unwrap();
    assert!(command::verify(&declaration, wrong, &policies, &receipt).is_err());
    assert!(
        command::verify(
            &declaration,
            nonce,
            &ForecastLogPolicies::default(),
            &receipt
        )
        .is_err()
    );
    declaration.bytes.push(b'!');
    assert!(command::verify(&declaration, nonce, &policies, &receipt).is_err());
}
