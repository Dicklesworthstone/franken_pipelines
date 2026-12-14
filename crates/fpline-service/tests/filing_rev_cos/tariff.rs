use super::*;
use fpline_filing::etariff::decode_etariff;

const EXPORT: &str = include_str!("../../../fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml");

pub(super) struct Tariff {
    pub raw: String,
    pub witness: String,
    pub text: String,
    plan: Plan,
}
impl Tariff {
    pub fn instrument(&self) -> ScopeId { id(&format!("rev-cos-basis-{}", self.plan.name)) }
    pub fn new(plan: &Plan) -> Self {
        let text = match plan.name {
            "committed-clause" => "Committed rate.".to_owned(),
            "indexed-clause" => "Indexed rate.".to_owned(),
            _ => format!("Synthetic {} provision for {}: separately evidenced & scoped service.", plan.name, plan.item),
        };
        let decoded = format!("Preamble α. {text} End of synthetic record.");
        let escaped = decoded.replace('&', "&amp;");
        // Retain the export's Suspended viewer status. Authority comes from the
        // separately captured issuer witness and admitted LegalFact instead.
        let raw = EXPORT.replace("Synthetic tariff text.</record_plain_text>", &format!("{escaped}</record_plain_text>"));
        let witness = format!("Synthetic source-owner witness {}: final ICA tariff clause, exact text SHA256 {}, source SHA256 {}. No official authority claim.",
            plan.name, sha(text.as_bytes()).to_hex(), sha(raw.as_bytes()).to_hex());
        Self { raw, witness, text, plan: plan.clone() }
    }
    pub fn fact(&self, source: &CapturedBytes, witness: &CapturedBytes, version: u64) -> LegalFact {
        let mut spec = legal_fixture::rate_spec(&[source], witness, version, 1, self.plan.period,
            LegalStatus::Final { judicial_review_pending: false });
        spec.kind = LegalKind::TariffRecord; spec.issuer = Issuer::Transporter(id("C001060"));
        spec.jurisdiction = Jurisdiction::Ica;
        let locator = format!("synthetic/rev-cos/{}/basis", self.plan.name);
        spec.instrument = LegalInstrument { identity: self.instrument(),
            version: id("v1"), locator: locator.clone() };
        spec.payload = LegalPayload::clause(locator, sha(self.text.as_bytes())).unwrap();
        spec.conditions.clear(); spec.refund_conditions.clear(); spec.retroactivity = Retroactivity::None;
        LegalFact::from_admitted_act(spec, &Label::public()).unwrap()
    }
    pub fn selector(&self) -> EtariffClauseSelector {
        let document = decode_etariff(self.raw.as_bytes()).unwrap();
        let tariff = &document.tariffs()[0]; let record = &tariff.records()[0];
        let decoded = record.field("record_plain_text").unwrap().value().unwrap();
        let text_start = decoded.find(&self.text).unwrap();
        EtariffClauseSelector { source: sha(self.raw.as_bytes()), record: tariff.record_key(record).unwrap(),
            clause: ClauseId::parse(&format!("CLAUSE-{}", self.plan.name)).unwrap(),
            text_start, text_end: text_start + self.text.len(), original_tag: Some(self.plan.name.into()) }
    }
}
