use super::*;
use fpline_filing::{extract::{ExtractionRequest, extract_xbrl}, mapping::ConceptMap};
use fpline_xbrl::{taxonomy::{PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256},
    xbrl::{PeriodDate, PeriodDateKind, XbrlPeriod}};

const ENTRY: &str = "https://example.invalid/pct-form6.xsd";
const NS: &str = "urn:synthetic:pct-form6";
const EXPORT: &str = include_str!("../../../fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml");

pub(super) struct Filing {
    year: i32,
    pub raw: String,
    pub witness: String,
    published: i64,
    act: LegalFact,
    extracted: AdmittedExtraction,
}
impl Filing {
    pub fn new(year: i32, amount: &str, line: &str) -> Self {
        Self::version(year, amount, line, FilingVintage::OriginallyFiled, -20)
    }
    pub fn version(year: i32, amount: &str, line: &str, vintage: FilingVintage, published: i64) -> Self {
        let schema = format!(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" targetNamespace="{NS}"><xs:element name="FiledTotal" type="xbrli:monetaryItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/></xs:schema>"#);
        let resources = [PinnedResource { uri: ENTRY, bytes: schema.as_bytes(), sha256: sha256_bytes(schema.as_bytes()) }];
        let mut package = PinnedTaxonomyPackage { package_id: "synthetic-pct", version: "1", entrypoint: ENTRY,
            resources: &resources, package_sha256: [0; 32] };
        package.package_sha256 = package_manifest_sha256(&package).unwrap();
        let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).unwrap(); let pin = taxonomy.resolve(ENTRY).unwrap();
        let mapping = format!(r#"schema_version = 1
id = "synthetic-pct-line9"
package_id = "synthetic-pct"
taxonomy_version = "1"
entrypoint = "{ENTRY}"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "2023-01-01"
effective_to = "2026-01-01"
[[concepts]]
id = "line9"
form = "6"
page = "700"
line = "{line}"
column = "current"
period = "annual"
required = true
collected = true
concept = "{{{NS}}}FiledTotal"
declared_type = "{{http://www.xbrl.org/2003/instance}}monetaryItemType"
transform = "decimal"
unit = {{ measures = ["{{http://www.xbrl.org/2003/iso4217}}USD"], output = "USD", currency = "USD" }}
dimensions = []
authority = "synthetic:pct-line9"
"#, Digest::from_bytes(pin.package_sha256), Digest::from_bytes(pin.entrypoint_sha256));
        let raw = format!(r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:iso="http://www.xbrl.org/2003/iso4217" xmlns:t="{NS}"><link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/><xbrli:context id="annual"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:cid">C001060</xbrli:identifier></xbrli:entity><xbrli:period><xbrli:startDate>{year}-01-01</xbrli:startDate><xbrli:endDate>{year}-12-31</xbrli:endDate></xbrli:period></xbrli:context><xbrli:unit id="usd"><xbrli:measure>iso:USD</xbrli:measure></xbrli:unit><t:FiledTotal contextRef="annual" unitRef="usd" decimals="INF">{amount}</t:FiledTotal></xbrli:xbrl>"#);
        let date = |value: String| PeriodDate { lexical: value, kind: PeriodDateKind::Date };
        let request = ExtractionRequest { form: FilingForm::Form6, entity_scheme: "urn:synthetic:cid".into(), entity_identifier: "C001060".into(),
            effective_on: CivilDate::new(year, 7, 1).unwrap(), periods: BTreeMap::from([("annual".into(), XbrlPeriod::Duration {
                start: date(format!("{year}-01-01")), end: date(format!("{year}-12-31")),
            })]) };
        let map = ConceptMap::load(&mapping, sha256_bytes(mapping.as_bytes())).unwrap();
        let batch = extract_xbrl(raw.as_bytes(), sha256_bytes(raw.as_bytes()), &taxonomy, &map, &request).unwrap();
        let restrictions = SourceRestrictions { label: Label::public(), rights: RightsManifest::new([]).unwrap() };
        let mut spec = records_common::legal_spec(&world(), at(published-10).unix_seconds(), LegalStatus::Filed);
        spec.kind = LegalKind::FilingAct; spec.issuer = Issuer::Transporter(id("C001060"));
        let filing_id = if vintage == FilingVintage::OriginallyFiled { id(&format!("synthetic-pct-filing-{year}")) }
            else { id(&format!("synthetic-pct-amended-{year}")) };
        spec.instrument = LegalInstrument { identity: filing_id.clone(), version: id("v1"), locator: "synthetic annual Form6 line9".into() };
        spec.payload = LegalPayload::clause("synthetic filed cost of service".into(), sha(raw.as_bytes())).unwrap();
        spec.time = LegalTime::new(SupportedTime::at(at(published-10)), span(-86_400, 86_400), AvailabilityTime::at(at(published)), evidence(published));
        spec.conditions.clear(); spec.refund_conditions.clear(); spec.retroactivity = Retroactivity::None;
        spec.provenance.sources.insert(sha(raw.as_bytes()));
        spec.input_restrictions = BTreeMap::from([(RecordInputId::Source(sha(raw.as_bytes())), restrictions.clone())]);
        let act = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
        let context = FilingAdmissionContext { world: world(), filing_id, vintage,
            publication_time: AvailabilityTime::at(at(published)), confidentiality: Label::public(), rights: RightsManifest::new([]).unwrap(),
            existence: Existence::ContentOnly };
        let respondent = XbrlRespondentBinding { scheme: "urn:synthetic:cid".into(), identifier: "C001060".into(),
            respondent: FilingRespondent::Cid(id("C001060")), authority: sha(MAPPING) };
        let extracted = admit_xbrl(&batch, "line9", 0, &respondent, &context,
            PeriodConvention::FixedOffset { minutes_east_of_utc: 0, authority: sha(MAPPING) },
            &registry(), &act, &restrictions, &Label::public()).unwrap();
        let witness = format!("Synthetic annual Form6 line9 {year}; source={}; explicitly published at fixture second{published}.", sha(raw.as_bytes()).to_hex());
        Self { year, raw, witness, published, act, extracted }
    }
    pub fn admit(&self, rig: &mut Rig, scope: &FilingDecisionScope, source: &CapturedBytes, witness: &CapturedBytes, seconds: i64) {
        self.grant(rig);
        self.commit(rig, scope, source, witness, seconds, None);
    }
    pub fn grant(&self, rig: &mut Rig) {
        for grant in &mut rig.fixture.current_rights { grant.byte_objects.insert(self.extracted.fact().digest()); }
        for permission in &mut rig.fixture.spec.permissions { permission.rights.byte_objects.insert(self.extracted.fact().digest()); }
        rig.grant_archive(&self.act);
    }
    pub fn commit(&self, rig: &mut Rig, scope: &FilingDecisionScope, source: &CapturedBytes, witness: &CapturedBytes,
        seconds: i64, replaces: Option<FilingFactId>) -> FilingCommit {
        rig.time(seconds);
        let raw = source.receipt(); let proof = witness.receipt();
        let key = if replaces.is_some() { format!("pct-amend-{}", self.year) } else { format!("pct-line9-{}", self.year) };
        let write = FilingWrite { key: &key, extraction: &self.extracted, filing_act: &self.act,
            source: RetainedFilingSource { raw: raw.raw.as_ref().unwrap().clone(), committed: raw.committed },
            evidence: FilingAvailabilityEvidence { witness: RetainedFilingSource {
                raw: proof.raw.as_ref().unwrap().clone(), committed: proof.committed },
                available_to_decider: AvailabilityTime::at(at(seconds)), public_at: Some(SupportedTime::at(at(self.published))),
            }, replaces };
        visible(rig.node.admit_captured_filing(&rig.credential, 501, scope, &write, FilingMaterial { source, witness },
            &registry(), &rig.fixture.context()).unwrap())
    }
    pub fn slot(&self, rig: &Rig, scope: &FilingDecisionScope, anchor: &str) -> FilingQuarterSource {
        self.slot_at(rig, scope, anchor, 200)
    }
    pub fn slot_at(&self, rig: &Rig, scope: &FilingDecisionScope, anchor: &str, seconds: i64) -> FilingQuarterSource {
        let fact = visible(self.extracted.fact().project(&rig.fixture.context()).unwrap()).unwrap();
        let selected = visible(rig.node.read_admitted_filing(&rig.credential, 501, scope, &FilingRead {
            anchor: anchor.into(), cell: fact.key().cell.clone(), parser: fact.extraction().clone(),
            policy: Some(FilingVintagePolicy::LatestAsKnownAt(at(seconds))), decided_at: at(seconds),
            mode: FilingReadMode::Operational, require_fact: None,
        }, &registry(), &rig.fixture.context()).unwrap()).unwrap();
        FilingQuarterSource { binding: FilingQuarterBinding { cell: fact.key().cell.clone(), extraction: fact.extraction().clone(),
            source_sha256s: selected.material_source_sha256s().clone(), expected_fact: Some(fact.id().clone()),
        }, selected: None }
    }
}

pub(super) struct Tariff { pub raw: String, cents: i128, token: String, unit: EtariffRateUnit }
impl Tariff {
    pub fn new(cents: i128, unit: EtariffRateUnit) -> Self {
        assert!(cents > 0);
        let token = match unit {
            EtariffRateUnit::CentsPerBarrel => format!("{cents}.00"),
            EtariffRateUnit::DollarsPerBarrel => format!("{}.{:02}", cents / 100, cents % 100),
        };
        // Keep the export's deliberately contradictory Suspended viewer label.
        // Only the separately admitted issuer act supplies the LegalFact status.
        let text = format!("Synthetic rate = {token}; USD denomination explicitly interpreted by owner.");
        let raw = EXPORT.replace("Synthetic tariff text.</record_plain_text>", &format!("{text}</record_plain_text>"));
        Self { raw, cents, token, unit }
    }
    pub fn fact(&self, source: &CapturedBytes, evidence: &CapturedBytes, proposed: bool) -> LegalFact {
        let status = if proposed { LegalStatus::Filed } else { LegalStatus::Final { judicial_review_pending: false } };
        let year = if proposed { 2026 } else { 2025 };
        let mut spec = legal_fixture::rate_spec(&[source], evidence, if proposed { 2 } else { 1 }, 1, year_span(year), status);
        spec.kind = if proposed { LegalKind::TariffRecord } else { LegalKind::RateComponent };
        spec.issuer = Issuer::Transporter(id("C001060")); spec.jurisdiction = Jurisdiction::Ica;
        spec.instrument.identity = id(if proposed { "pct-proposed" } else { "pct-prior" });
        spec.payload = LegalPayload::rate(id("schedule"), id("oil-rate"), price(self.cents), None, None).unwrap();
        spec.conditions.clear(); spec.refund_conditions.clear(); spec.retroactivity = Retroactivity::None;
        LegalFact::from_admitted_act(spec, &Label::public()).unwrap()
    }
    pub fn binding(&self, fact: &LegalFact, proposed: bool) -> PctRateSpec {
        let document = decode_etariff(self.raw.as_bytes()).unwrap();
        let tariff = &document.tariffs()[0]; let record = &tariff.records()[0];
        let text = record.field("record_plain_text").unwrap().value().unwrap();
        let token_start = text.find(&self.token).unwrap();
        PctRateSpec { instrument: id(if proposed { "pct-proposed" } else { "pct-prior" }),
            movement: movement(year_span(if proposed { 2026 } else { 2025 })), schedule: id("schedule"), component: id("oil-rate"),
            denominator: barrel(), sources: BTreeMap::from([(fact.id(), EtariffRateSelector {
                source: sha(self.raw.as_bytes()), record: tariff.record_key(record).unwrap(),
                token_start, token_end: token_start + self.token.len(), unit: self.unit,
            })]),
        }
    }
}
