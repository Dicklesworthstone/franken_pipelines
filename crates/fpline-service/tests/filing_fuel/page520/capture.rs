//! One synthetic legal interval per annual fixture. The original XML,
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
}
impl Case {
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
            xml
        } else {
            xml.replace("Electric compressor recovery", "Compressor fuel recovery")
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
        let mapping = object([
            ("schema", text("fpline.tariff-capture/1")),
            ("term", text("fuel.C001060.2025")),
            ("rule", text(self.rule())),
            ("instrument", text("tariff-ft-1")),
            ("review_sha256", text(pin)),
            (
                "interval",
                JsonValue::Array(vec![
                    number(period.start().unix_seconds()),
                    number(period.end().unix_seconds()),
                ]),
            ),
            (
                "selector",
                object([
                    ("source", text(export.metadata().source_sha256.to_hex())),
                    (
                        "record",
                        object([
                            ("company_id", text("C001060")),
                            ("tariff_id", text("404")),
                            ("record_id", text("4001")),
                            ("option_code", text("A")),
                            ("version", text("5.2.0")),
                        ]),
                    ),
                    ("clause", text("CLAUSE-FT-1")),
                    ("decoded_text_start", number(0)),
                    ("decoded_text_end", number(self.clause().len() as i64)),
                    ("original_tag", JsonValue::Null),
                ]),
            ),
        ]);
        let bytes = json::encode(&mapping).unwrap();
        let status = if matches!(self, Self::Filed) {
            LegalStatus::Filed
        } else {
            LegalStatus::Final {
                judicial_review_pending: false,
            }
        };
        let witness = format!(
            "Synthetic FT-1 issuer witness {status:?} for {}",
            export.metadata().source_sha256.to_hex()
        );
        let (_, inputs) = capture_documents(rig, &[witness.as_bytes(), &bytes], 150);
        let at_act = at(-30);
        let mut spec = records_common::legal_spec(&world(), at_act.unix_seconds(), status);
        let locator = "synthetic/FT-1/4001";
        spec.instrument = LegalInstrument {
            identity: id("tariff-ft-1"),
            version: id("v5.2.0"),
            locator: locator.into(),
        };
        spec.issuer = Issuer::Transporter(id("C001060"));
        spec.kind = LegalKind::TariffRecord;
        spec.act = RecordedIssuerAct::from_admitted(
            IssuerAct {
                actor: id("synthetic-regulator"),
                role: id("synthetic-tariff-officer"),
                world: world(),
                at: at_act,
                receipt: hash(inputs[0].bytes()),
                origin: IssuerActOrigin::Ingested,
            },
            SupportedTime::at(at_act),
        )
        .unwrap();
        spec.payload = LegalPayload::clause(locator.into(), sha(self.clause().as_bytes())).unwrap();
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
        for material in [export, &inputs[0]] {
            let source = material.metadata().source_sha256;
            let restrictions = material.admission().restrictions.clone();
            spec.provenance.sources.insert(source);
            spec.confidentiality = spec.confidentiality.join(&restrictions.label).unwrap();
            spec.rights = spec.rights.join(&restrictions.rights).unwrap();
            spec.input_restrictions
                .insert(RecordInputId::Source(source), restrictions);
        }
        let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
        for grant in &mut rig.fixture.current_rights {
            grant.byte_objects.insert(fact.id().digest());
        }
        for permission in &mut rig.fixture.spec.permissions {
            permission.rights.byte_objects.insert(fact.id().digest());
        }
        rig.fixture.spec.epoch += 1;
        rig.fixture
            .refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        rig.time(180);
        let mut legal = rig.scope.clone();
        legal.context = id("CELL-REG");
        let commit = visible(
            rig.node
                .admit_legal_fact(
                    &rig.credential,
                    501,
                    &legal,
                    &LegalWrite {
                        key: "capture-ft-1",
                        fact: &fact,
                        sources: vec![export],
                        evidence: &inputs[0],
                        available_to_decider: AvailabilityTime::at(at(180)),
                    },
                    &registry(),
                    &rig.fixture.context(),
                )
                .unwrap(),
        );
        rig.time(190);
        panel.old_anchor = panel.anchor.clone();
        panel.anchor = commit.anchor;
        object([
            ("reader", text("reader")),
            ("term", text("fuel.C001060.2025")),
            ("expected_fact", text(fact.id())),
            ("mapping", mapping_handle(&inputs[1]).unwrap()),
        ])
    }
}

#[test]
fn ledger_and_clause_must_agree_at_the_same_cut() {
    for (case, code) in [
        (Case::Filed, 222),
        (Case::MismatchedReview, 270),
        (Case::WrongBasis, 270),
    ] {
        let (mut panel, _) = deploy("synthetic_replay", "captured", Change::Authority(case));
        let reply = capture(&mut panel);
        refused(&reply, code);
        assert!(!reply.envelope.data().contains_key("cat_id"));
    }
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
        let review = &ledger.envelope.data()["tariff_review"];
        assert_eq!(review.get("review_sha256"), Some(&text(&digest)));
        let reply = capture(&mut panel);
        ok(&reply);
        let data = reply.envelope.data();
        assert_eq!(data["fuel_scope"], text("synthetic_replay"));
        assert!(reply.human.contains("Synthetic replay"));
        assert_eq!(data["review_sha256"], text(&digest));
        assert_eq!(data["capture"].get("class"), Some(&text(case.rule())));
        assert_eq!(
            data["capture"].get("span_sha256"),
            Some(&text(sha(case.clause().as_bytes()).to_hex()))
        );
        results.insert(
            case.rule().into(),
            object([
                ("data", JsonValue::Object(data.clone())),
                ("review", review.clone()),
            ]),
        );
    }
    JsonValue::Object(results)
}
