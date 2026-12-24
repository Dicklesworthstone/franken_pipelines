//! One or two synthetic legal intervals per annual fixture. The original XML,
//! its status witness and its interpretation have distinct source receipts.
use super::*;
use fpline_service::{legal_store::LegalWrite, tariff_capture::mapping_handle};
use fpline_time::Instant;

#[derive(Clone, Copy)]
pub(super) enum Case {
    Fixed,
    Tracker,
    Electric,
    Filed,
    MismatchedReview,
    WrongBasis,
    Amended,
    WrongBoundary,
    StaleSecond,
    MissingSecond,
    WrongSecondSpan,
    FiledSecond,
    Gap,
}
impl Case {
    pub(super) fn amended(self) -> bool {
        matches!(
            self,
            Self::Amended
                | Self::WrongBoundary
                | Self::StaleSecond
                | Self::MissingSecond
                | Self::WrongSecondSpan
                | Self::FiledSecond
                | Self::Gap
        )
    }
    fn clause(self) -> &'static str {
        match self {
            Self::Electric => "FT-1 electric costs are embedded in cost of service until reset.",
            Self::Tracker => {
                "FT-1 compressor fuel is recovered in kind with full true-up at settlement."
            }
            _ => "FT-1 retains fixed fuel of one percent of receipts until the next rate case.",
        }
    }
    fn rule(self) -> &'static str {
        match self {
            Self::Electric | Self::WrongBasis => "cos_embedded",
            Self::Tracker => "tracker_with_true_up",
            _ => "fixed_retention",
        }
    }
    pub(super) fn export(self) -> String {
        // One version, no contradictory RTF alternative.
        let xml = super::export(true).replace(
            "Electric drive costs are recovered in dollars.",
            self.clause(),
        );
        if matches!(self, Self::Electric) {
            return xml;
        }
        let xml = xml.replace("Electric compressor recovery", "Compressor fuel recovery");
        if self.amended() {
            super::amend(&xml, self.clause(), Self::Tracker.clause())
        } else {
            xml
        }
    }
    pub(super) fn admit(
        self,
        panel: &mut Panel,
        export: &CapturedBytes,
        review: &str,
    ) -> JsonValue {
        let rig = &mut panel.rig;
        let january = |y| Instant::from_utc(CivilDate::new(y, 1, 1).unwrap(), 0, 0, 0).unwrap();
        let period = TimeInterval::new(january(2025), january(2026)).unwrap();
        let pin = if matches!(self, Self::MismatchedReview) {
            sha(b"different review").to_hex()
        } else {
            review.to_owned()
        };
        let mut parts = vec![(self, "5.2.0", period)];
        if self.amended() {
            let july = Instant::from_utc(CivilDate::new(2025, 7, 1).unwrap(), 0, 0, 0).unwrap();
            let boundary = if matches!(self, Self::WrongBoundary) {
                july.checked_add_seconds(86400).unwrap()
            } else {
                july
            };
            let start = if matches!(self, Self::Gap) {
                july.checked_add_seconds(1).unwrap()
            } else {
                boundary
            };
            parts[0].2 = TimeInterval::new(period.start(), boundary).unwrap();
            parts.push((
                Self::Tracker,
                "5.3.0",
                TimeInterval::new(start, period.end()).unwrap(),
            ));
        }
        let witnesses: Vec<_> = parts
            .iter()
            .map(|(case, version, _)| {
                let status = if matches!(self, Self::Filed)
                    || (matches!(self, Self::FiledSecond) && *version == "5.3.0")
                {
                    LegalStatus::Filed
                } else {
                    LegalStatus::Final {
                        judicial_review_pending: false,
                    }
                };
                (
                    status,
                    format!(
                        "Synthetic FT-1 {version} issuer witness {status:?} for {} {}",
                        export.metadata().source_sha256.to_hex(),
                        case.clause()
                    ),
                )
            })
            .collect();
        let docs = witnesses
            .iter()
            .map(|(_, s)| s.as_bytes())
            .collect::<Vec<_>>();
        let (_, inputs) = capture_documents(rig, &docs, 150);
        let mut facts = Vec::new();
        let mut declarations = Vec::new();
        for (i, &(case, version, span)) in parts.iter().enumerate() {
            let fact = Self::fact(
                export,
                &inputs[i],
                case.clause(),
                version,
                span,
                witnesses[i].0,
            );
            let mut selector = object([
                ("source", text(export.metadata().source_sha256.to_hex())),
                (
                    "record",
                    object([
                        ("company_id", text("C001060")),
                        ("tariff_id", text("404")),
                        ("record_id", text("4001")),
                        ("option_code", text("A")),
                        ("version", text(version)),
                    ]),
                ),
                ("clause", text("CLAUSE-FT-1")),
                ("decoded_text_start", number(0)),
                ("decoded_text_end", number(case.clause().len() as i64)),
                ("original_tag", JsonValue::Null),
            ]);
            if i == 1 && matches!(self, Self::WrongSecondSpan) {
                owner::map(&mut selector).insert("decoded_text_start".into(), number(1));
            }
            declarations.push(object([
                ("expected_fact", text(fact.id())),
                ("selector", selector),
                ("rule", text(case.rule())),
            ]));
            facts.push(fact);
        }
        let mut mapping = object([
            (
                "schema",
                text(if self.amended() {
                    "fpline.tariff-capture/2"
                } else {
                    "fpline.tariff-capture/1"
                }),
            ),
            ("term", text("fuel.C001060.2025")),
            ("instrument", text("tariff-ft-1")),
            ("review_sha256", text(pin)),
            (
                "interval",
                JsonValue::Array(vec![
                    number(period.start().unix_seconds()),
                    number(period.end().unix_seconds()),
                ]),
            ),
        ]);
        let fields = owner::map(&mut mapping);
        if self.amended() {
            if matches!(self, Self::StaleSecond) {
                owner::map(&mut declarations[1])
                    .insert("expected_fact".into(), text(facts[0].id()));
            }
            if matches!(self, Self::MissingSecond) {
                declarations.truncate(1);
            }
            fields.insert("segments".into(), JsonValue::Array(declarations));
        } else {
            for name in ["rule", "selector"] {
                fields.insert(name.into(), declarations[0].get(name).unwrap().clone());
            }
        }
        let bytes = json::encode(&mapping).unwrap();
        let (_, mappings) = capture_documents(rig, &[&bytes], 180);
        for fact in &facts {
            for grant in &mut rig.fixture.current_rights {
                grant.byte_objects.insert(fact.id().digest());
            }
            for permission in &mut rig.fixture.spec.permissions {
                permission.rights.byte_objects.insert(fact.id().digest());
            }
        }
        rig.fixture.spec.epoch += 1;
        rig.fixture
            .refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        let mut legal = rig.scope.clone();
        legal.context = id("CELL-REG");
        for (i, fact) in facts.iter().enumerate() {
            let now = 200 + i as i64 * 10;
            rig.time(now);
            let commit = visible(
                rig.node
                    .admit_legal_fact(
                        &rig.credential,
                        501,
                        &legal,
                        &LegalWrite {
                            key: &format!("capture-ft-1-{i}"),
                            fact,
                            sources: vec![export],
                            evidence: &inputs[i],
                            available_to_decider: AvailabilityTime::at(at(now)),
                        },
                        &registry(),
                        &rig.fixture.context(),
                    )
                    .unwrap(),
            );
            panel.old_anchor = panel.anchor.clone();
            panel.anchor = commit.anchor;
        }
        rig.time(220);
        object([
            ("reader", text("reader")),
            ("term", text("fuel.C001060.2025")),
            ("expected_fact", text(facts[0].id())),
            ("mapping", mapping_handle(&mappings[0]).unwrap()),
        ])
    }

    fn fact(
        export: &CapturedBytes,
        witness: &CapturedBytes,
        clause: &str,
        version: &str,
        period: TimeInterval,
        status: LegalStatus,
    ) -> LegalFact {
        let at_act = at(-30);
        let mut spec = records_common::legal_spec(&world(), at_act.unix_seconds(), status);
        let locator = format!("synthetic/FT-1/4001/{version}");
        spec.instrument = LegalInstrument {
            identity: id("tariff-ft-1"),
            version: id(&format!("v{version}")),
            locator: locator.clone(),
        };
        spec.issuer = Issuer::Transporter(id("C001060"));
        spec.kind = LegalKind::TariffRecord;
        spec.act = RecordedIssuerAct::from_admitted(
            IssuerAct {
                actor: id("synthetic-regulator"),
                role: id("synthetic-tariff-officer"),
                world: world(),
                at: at_act,
                receipt: hash(witness.bytes()),
                origin: IssuerActOrigin::Ingested,
            },
            SupportedTime::at(at_act),
        )
        .unwrap();
        spec.payload = LegalPayload::clause(locator, sha(clause.as_bytes())).unwrap();
        spec.time = LegalTime::new(
            SupportedTime::at(at_act),
            period,
            AvailabilityTime::at(at(-10)),
            evidence(-10),
        );
        spec.conditions.clear();
        spec.refund_conditions.clear();
        spec.retroactivity = Retroactivity::None;
        spec.rights = RightsManifest::default();
        for material in [export, witness] {
            let source = material.metadata().source_sha256;
            let restrictions = material.admission().restrictions.clone();
            spec.provenance.sources.insert(source);
            spec.confidentiality = spec.confidentiality.join(&restrictions.label).unwrap();
            spec.rights = spec.rights.join(&restrictions.rights).unwrap();
            spec.input_restrictions
                .insert(RecordInputId::Source(source), restrictions);
        }
        LegalFact::from_admitted_act(spec, &Label::public()).unwrap()
    }
}

#[test]
fn ledger_and_clause_must_agree_at_the_same_cut() {
    let mut directory = None;
    let mut frames = BTreeMap::new();
    for (case, name, code) in [
        (Case::Filed, "filed", 222),
        (Case::MismatchedReview, "wrong_review", 270),
        (Case::WrongBasis, "wrong_basis", 270),
        (Case::WrongBoundary, "boundary", 270),
        (Case::StaleSecond, "stale_version", 222),
        (Case::MissingSecond, "missing_version", 270),
        (Case::WrongSecondSpan, "wrong_span", 270),
        (Case::FiledSecond, "filed_amendment", 222),
        (Case::Gap, "gap", 222),
    ] {
        let (mut panel, _) = deploy("synthetic_replay", "captured", Change::Authority(case));
        let reply = capture(&mut panel);
        refused(&reply, code);
        assert!(!reply.envelope.data().contains_key("cat_id"));
        let annual = show(&mut panel, "2025", false);
        withheld(&annual);
        assert!(!annual.envelope.data().contains_key("tariff_capture"));
        for (suffix, response) in [("capture", reply), ("ledger", annual)] {
            assert!(!response.envelope.data().contains_key("segments"));
            let reason = response.envelope.refusal().unwrap();
            frames.insert(
                format!("{name}_{suffix}"),
                object([
                    ("code", text(format!("FPLINE-REF-{:03}", reason.code()))),
                    ("title", text(reason.title())),
                    ("why", text(reason.why())),
                ]),
            );
        }
        directory = Some(panel.rig.dir.clone());
    }
    frames.insert("fuel_refusals".into(), JsonValue::Bool(true));
    capture_log::evidence_log(&directory.unwrap(), &JsonValue::Object(frames));
}

/// A capture reply's data without `untrusted`, the list every envelope carries. The ledger embeds the data alone.
fn attribution(reply: &ServiceReply) -> Args {
    let mut data = reply.envelope.data().clone();
    assert_eq!(data.remove("untrusted"), Some(JsonValue::Array(Vec::new())));
    data
}

pub(super) fn frames() -> JsonValue {
    let mut results = BTreeMap::new();
    for case in [Case::Fixed, Case::Tracker, Case::Electric] {
        let state = if matches!(case, Case::Electric) {
            "non_in_kind_clause"
        } else {
            "captured"
        };
        let (mut panel, digest) = deploy("synthetic_replay", state, Change::Authority(case));
        let ledger = show(&mut panel, "2025", false);
        ok(&ledger);
        let ledger_data = ledger.envelope.data();
        let review = &ledger_data["tariff_review"];
        assert_eq!(review.get("review_sha256"), Some(&text(&digest)));
        let reply = capture(&mut panel);
        ok(&reply);
        let data = attribution(&reply);
        assert_eq!(data["fuel_scope"], text("synthetic_replay"));
        assert!(reply.human.contains("Synthetic replay"));
        assert_eq!(data["review_sha256"], text(&digest));
        let basis = array(&ledger_data["rows"])[0].get("tariff_basis").unwrap();
        assert_eq!(
            ledger_data["tariff_capture"],
            JsonValue::Object(data.clone())
        );
        let mechanism = match case {
            Case::Electric => {
                assert_eq!(basis.get("reason"), Some(&text("non_in_kind_clause")));
                "unknown"
            }
            Case::Tracker => "tracker",
            _ => "fixed_retention",
        };
        assert_eq!(basis.get("state"), Some(&text(mechanism)));
        let coverage = &ledger_data["coverage"];
        let in_kind = !matches!(case, Case::Electric);
        assert_eq!(coverage.get("classified"), Some(&share(i64::from(in_kind))));
        let classes = coverage.get("classified_by_mechanism").unwrap();
        assert_eq!(
            classes.get("fixed_retention"),
            Some(&share(i64::from(matches!(case, Case::Fixed))))
        );
        assert_eq!(
            classes.get("tracker"),
            Some(&share(i64::from(matches!(case, Case::Tracker))))
        );
        assert_eq!(classes.get("mixed"), Some(&share(0)));
        let unknown = if in_kind {
            object([])
        } else {
            object([("non_in_kind_clause", share(1))])
        };
        assert_eq!(coverage.get("unknown"), Some(&unknown));
        assert_eq!(coverage.get("any_negative_lauf"), Some(&share(1)));
        assert_eq!(basis.get("cat_id"), Some(&data["cat_id"]));
        assert_eq!(basis.get("legal_fact"), data["capture"].get("legal_fact"));
        assert!(!ledger.human.contains("Mechanism unknown"));
        assert_eq!(data["capture"].get("class"), Some(&text(case.rule())));
        assert_eq!(
            data["capture"].get("span_sha256"),
            Some(&text(sha(case.clause().as_bytes()).to_hex()))
        );
        results.insert(
            case.rule().into(),
            object([
                ("data", JsonValue::Object(data.clone())),
                ("entitlement", ledger_data["tariff_capture"].clone()),
                ("coverage", coverage.clone()),
                ("row", array(&ledger_data["rows"])[0].clone()),
                ("review", review.clone()),
            ]),
        );
    }
    results.insert("amended".into(), amended_frame());
    JsonValue::Object(results)
}

fn amended_frame() -> JsonValue {
    let (mut panel, digest) = deploy(
        "synthetic_replay",
        "captured",
        Change::Authority(Case::Amended),
    );
    let config = json::parse(&fs::read(panel.rig.dir.join("page520-owner.json")).unwrap()).unwrap();
    let declaration = array(config.get("tariff_captures").unwrap())[0].clone();
    let before = show(&mut panel, "2025", true);
    withheld(&before);
    let ledger = show(&mut panel, "2025", false);
    ok(&ledger);
    let reply = capture(&mut panel);
    ok(&reply);
    let result = JsonValue::Object(attribution(&reply));
    let data = ledger.envelope.data();
    let row = &array(&data["rows"])[0];
    assert_eq!(data["tariff_capture"], result);
    assert_eq!(data["coverage"].get("classified"), Some(&share(1)));
    assert_eq!(
        data["coverage"]
            .get("classified_by_mechanism")
            .unwrap()
            .get("mixed"),
        Some(&share(1))
    );
    assert_eq!(data["coverage"].get("unknown"), Some(&object([])));
    assert_eq!(result.get("review_sha256"), Some(&text(digest)));
    assert_eq!(result.get("disposition"), Some(&text("segmented")));
    let parts = array(result.get("segments").unwrap());
    assert_eq!(parts.len(), 2);
    for (part, case) in parts.iter().zip([Case::Fixed, Case::Tracker]) {
        let body = part.get("capture").unwrap();
        assert_eq!(body.get("class"), Some(&text(case.rule())));
        assert_eq!(
            body.get("span_sha256"),
            Some(&text(sha(case.clause().as_bytes()).to_hex()))
        );
        assert!(
            ledger
                .human
                .contains(part.get("cat_id").unwrap().as_str().unwrap())
        );
    }
    let mut panel = panel.deploy_with_capture(true, Some(declaration.clone()));
    let again = capture(&mut panel);
    ok(&again);
    assert_eq!(
        json::encode_object(again.envelope.data()).unwrap(),
        json::encode_object(reply.envelope.data()).unwrap()
    );
    let month = show(&mut panel, "2025-07", false);
    ok(&month);
    assert_eq!(month.envelope.data()["tariff_capture"], result);
    assert_eq!(month.envelope.data()["coverage"], data["coverage"]);
    assert_eq!(
        array(&month.envelope.data()["rows"])[0].get("actual"),
        Some(&JsonValue::Null)
    );

    // Losing only the current mapping grant must withhold even a historical query.
    let mapping = parts[0]
        .get("capture")
        .unwrap()
        .get("interpretation_sha256")
        .unwrap()
        .as_str()
        .unwrap();
    let fixture = &mut panel.rig.fixture;
    let mut removed = false;
    for grant in &mut fixture.current_rights {
        if grant.source.source.to_hex() == mapping {
            removed |= grant.forms.remove(&DisclosureForm::FreeText);
        }
    }
    assert!(removed);
    fixture.refresh_disclosure(fixture.disclosure.epoch() + 1);
    let mut panel = panel.deploy_with_capture(true, Some(declaration));
    withheld(&show(&mut panel, "2025", false));
    let revoked = capture(&mut panel);
    refused(&revoked, 270);
    assert!(!revoked.envelope.data().contains_key("segments"));
    let reason = revoked.envelope.refusal().unwrap();
    object([
        ("data", result),
        ("review", data["tariff_review"].clone()),
        ("entitlement", data["tariff_capture"].clone()),
        ("coverage", data["coverage"].clone()),
        ("row", row.clone()),
        ("replay", JsonValue::Object(attribution(&again))),
        ("revoked", text(format!("{}: {}", reason.title(), reason.why()))),
    ])
}
