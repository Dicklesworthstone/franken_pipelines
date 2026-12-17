use super::*;

const EXPORT: &str = include_str!("../../../fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml");

pub(super) struct Tariff {
    pub raw: String,
    pub witness: String,
    pub text: String,
    pub name: &'static str,
    period: TimeInterval,
    kind: LegalKind,
    units: Option<i128>,
    token: Option<String>,
    status: LegalStatus,
}
impl Tariff {
    pub fn basis(name: &'static str, period: TimeInterval) -> Self {
        Self::new(name, period, LegalKind::TariffRecord, None)
    }
    pub fn rate(name: &'static str, period: TimeInterval, kind: LegalKind, units: i128) -> Self {
        Self::new(name, period, kind, Some(units))
    }
    fn new(name: &'static str, period: TimeInterval, kind: LegalKind, units: Option<i128>) -> Self {
        let token = units.map(|units| { assert!(units >= 0); format!("{}.{:02}", units / 100, units % 100) });
        let text = match &token {
            Some(token) => format!("Synthetic {name} amount: {token} cents per barrel; source & role retained."),
            None => format!("Synthetic {name} provision: indexed service & distinct dated movement evidence."),
        };
        let decoded = format!("Preamble α. {text} End of synthetic record.");
        // Keep the contradictory Suspended viewer status; only the separate
        // admitted issuer act supplies final status in these regressions.
        let raw = EXPORT.replace("Synthetic tariff text.</record_plain_text>",
            &format!("{}</record_plain_text>", decoded.replace('&', "&amp;")));
        let witness = format!("Synthetic independent issuer witness for {name}; final ICA input; raw source {}; clause {}; no official authority claim.",
            sha(raw.as_bytes()).to_hex(), sha(text.as_bytes()).to_hex());
        Self { raw, witness, text, name, period, kind, units, token,
            status: LegalStatus::Final { judicial_review_pending: false } }
    }
    pub fn mark_filed_only(&mut self) {
        self.status = LegalStatus::Filed;
        self.witness = self.witness.replace("final ICA input", "filed ICA input pending review");
    }
    pub fn instrument(&self) -> ScopeId { id(&format!("ceiling-{}", self.name)) }
    pub fn fact(&self, source: &CapturedBytes, witness: &CapturedBytes, version: u64) -> LegalFact {
        let mut spec = legal_fixture::rate_spec(&[source], witness, version, 1, self.period,
            self.status);
        spec.kind = self.kind; spec.issuer = Issuer::Transporter(id("C001060")); spec.jurisdiction = Jurisdiction::Ica;
        let locator = format!("synthetic/ceiling/{}", self.name);
        spec.instrument = LegalInstrument { identity: self.instrument(), version: id("v1"), locator: locator.clone() };
        spec.payload = match self.units {
            Some(units) => LegalPayload::rate(id("schedule"), id(self.name), price_units(units), None, None).unwrap(),
            None => LegalPayload::clause(locator, sha(self.text.as_bytes())).unwrap(),
        };
        spec.conditions.clear(); spec.refund_conditions.clear(); spec.retroactivity = Retroactivity::None;
        LegalFact::from_admitted_act(spec, &Label::public()).unwrap()
    }
    pub fn basis_binding(&self, fact: &LegalFact) -> CeilingBasisSpec {
        let document = decode_etariff(self.raw.as_bytes()).unwrap();
        let tariff = &document.tariffs()[0]; let record = &tariff.records()[0];
        let decoded = record.field("record_plain_text").unwrap().value().unwrap();
        let text_start = decoded.find(&self.text).unwrap();
        CeilingBasisSpec { id: id(self.name), movement: movement(self.period),
            disposition: RateBasisDisposition::Supported(RateBasisKind::Index),
            instruments: BTreeMap::from([(self.instrument(), BTreeMap::from([(fact.id(), EtariffClauseSelector {
                source: sha(self.raw.as_bytes()), record: tariff.record_key(record).unwrap(),
                clause: ClauseId::parse(&format!("CLAUSE-{}", self.name)).unwrap(),
                text_start, text_end: text_start + self.text.len(), original_tag: Some("explicit synthetic index".into()),
            })]))]) }
    }
    pub fn rate_binding(&self, fact: &LegalFact) -> CeilingPriceSpec {
        let document = decode_etariff(self.raw.as_bytes()).unwrap();
        let tariff = &document.tariffs()[0]; let record = &tariff.records()[0];
        let decoded = record.field("record_plain_text").unwrap().value().unwrap();
        let token = self.token.as_ref().unwrap(); let token_start = decoded.find(token).unwrap();
        CeilingPriceSpec { instrument: self.instrument(), movement: movement(self.period),
            schedule: id("schedule"), component: id(self.name), denominator: barrel(),
            sources: BTreeMap::from([(fact.id(), EtariffRateSelector {
                source: sha(self.raw.as_bytes()), record: tariff.record_key(record).unwrap(),
                token_start, token_end: token_start + token.len(), unit: EtariffRateUnit::CentsPerBarrel,
            })]) }
    }
}
