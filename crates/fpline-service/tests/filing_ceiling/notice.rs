use super::*;
use fpline_envelope::{JsonValue, json};

pub(super) struct Notice {
    pub raw: String,
    pub bls: String,
    pub witness: String,
}
impl Notice {
    pub fn new(recent: &str, published: &str) -> Self {
        let raw = format!("Synthetic regression notice, never official authority.\nDocket: RM-SYNTHETIC\nSeries: WPUFD49207\nPrior annual: 100.000000\nRecent annual: {recent}\nAdjustment: PPI-FG + 0%\nPublished multiplier: {published}\nRounding: nearest ties to even at six decimal places.\n");
        let months = ["January", "February", "March", "April", "May", "June",
            "July", "August", "September", "October", "November", "December"];
        let mut rows = Vec::new();
        for (year, value) in [(2023, "100.000000"), (2024, recent)] {
            for (index, name) in months.iter().enumerate() {
                rows.push(JsonValue::Object(BTreeMap::from([
                    ("year".into(), JsonValue::string(year.to_string())),
                    ("period".into(), JsonValue::string(format!("M{:02}", index + 1))),
                    ("periodName".into(), JsonValue::string(*name)),
                    ("value".into(), JsonValue::string(value)),
                    ("footnotes".into(), JsonValue::Array(vec![])),
                ])));
            }
        }
        let bls = String::from_utf8(json::encode_object(&BTreeMap::from([
            ("status".into(), JsonValue::string("REQUEST_SUCCEEDED")),
            ("message".into(), JsonValue::Array(vec![])),
            ("Results".into(), JsonValue::Object(BTreeMap::from([("series".into(), JsonValue::Array(vec![
                JsonValue::Object(BTreeMap::from([
                    ("seriesID".into(), JsonValue::string("WPUFD49207")),
                    ("data".into(), JsonValue::Array(rows)),
                ])),
            ]))]))),
        ])).unwrap()).unwrap();
        let witness = format!("Synthetic independent notice issuer witness: final ICA notice v1, raw SHA256 {}, publication at fixture second -10. No official or KA authority.", sha(raw.as_bytes()).to_hex());
        Self { raw, bls, witness }
    }
    fn term(&self, label: &str) -> NoticeTextSpan {
        let start = self.raw.find(label).unwrap() + label.len();
        let end = start + self.raw[start..].find('\n').unwrap();
        NoticeTextSpan { source: sha(self.raw.as_bytes()), start, end }
    }
    pub fn fact(&self, source: &CapturedBytes, witness: &CapturedBytes) -> LegalFact {
        let mut spec = legal_fixture::rate_spec(&[source], witness, 6, 1, year_span(2025),
            LegalStatus::Final { judicial_review_pending: false });
        spec.kind = LegalKind::Notice; spec.issuer = Issuer::Ferc; spec.jurisdiction = Jurisdiction::Ica;
        spec.instrument = LegalInstrument { identity: id("synthetic-ceiling-notice"),
            version: id("v1"), locator: "synthetic/notice/whole-document".into() };
        spec.payload = LegalPayload::clause("synthetic/notice/published-clause".into(), sha(self.raw.as_bytes())).unwrap();
        spec.conditions.clear(); spec.refund_conditions.clear(); spec.retroactivity = Retroactivity::None;
        LegalFact::from_admitted_act(spec, &Label::public()).unwrap()
    }
    pub fn input(&self, scope: &FilingDecisionScope, cut: &QueryCut, fact: &LegalFact,
        mapping: &CapturedBytes, source: &CapturedBytes, bls: &CapturedBytes) -> NoticeInput
    {
        let capture = |source, vintage: &str| NoticeCaptureSpec { source, vintage: vintage.into(),
            publication: AvailabilityTime::at(at(-10)), available_to_decider: AvailabilityTime::at(at(300)) };
        let spec = NoticeSpec {
            id: id("synthetic-notice-declaration"), scope: scope.clone(), cut: cut.clone(),
            admission: FilingAdmission { sequence: cut.sequence(), ordinal: 0,
                available_to_decider: AvailabilityTime::at(cut.at()), witness: hash(NOTICE_MAPPING),
                restrictions: mapping.admission().restrictions.clone() },
            instrument: id("synthetic-ceiling-notice"), index_year: 2025,
            effective: current_span(), reporting_utc_offset_seconds: 0,
            versions: BTreeMap::from([(fact.id(), NoticeVersionSpec {
                notice_source: sha(self.raw.as_bytes()),
                clause: NoticeTextSpan { source: sha(self.raw.as_bytes()), start: 0, end: self.raw.len() },
                docket: self.term("Docket: "), series: self.term("Series: "),
                adjustment: self.term("Adjustment: "),
                annual_precision: NoticeAnnualPrecision::PublishedFigures { decimal_places: 6,
                    prior: self.term("Prior annual: "), recent: self.term("Recent annual: ") },
                published_multiplier: self.term("Published multiplier: "),
                multiplier_rounding: NoticeRoundingSpec { id: "synthetic-half-even-six".into(),
                    mode: RoundingMode::HalfEven, authority: self.term("Rounding: ") },
                prior_monthly: sha(self.bls.as_bytes()), recent_monthly: sha(self.bls.as_bytes()),
            })]),
        };
        NoticeInput::from_captured(spec, Label::public(), mapping, vec![
            (capture(sha(self.raw.as_bytes()), "v1"), source),
            (capture(sha(self.bls.as_bytes()), "bls-release-v1"), bls),
        ]).unwrap()
    }
}
