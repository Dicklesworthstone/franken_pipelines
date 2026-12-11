//! Actual DBF and XBRL source decoders feeding the service authority fixture.
use super::*;
use fpline_filing::{dbf::*, extract::{ExtractionRequest, extract_xbrl}, mapping::{ConceptMap, ScheduleAddress}};
use fpline_xbrl::{decode_dbf,
    taxonomy::{PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256},
    xbrl::{PeriodDate, PeriodDateKind, XbrlPeriod}};

pub(super) const NS: &str = "urn:synthetic:keystone-form6";
const ENTRY: &str = "https://example.invalid/keystone-form6.xsd";
const CONCEPT: &str = "NumberOfBarrelsReceivedAndDeliveredOutInterstate";
const TABLE: &str = "f6_annual_cost_serv";

pub(super) struct Filing {
    pub year: i32, pub raw: Vec<u8>, pub witness: String, pub act: LegalFact,
    pub extraction: AdmittedExtraction, pub published: i64,
}
impl Filing {
    pub fn new(year: i32) -> Self {
        if year == 2020 { Self::dbf() } else { Self::xbrl(year) }
    }
    fn finish(year: i32, raw: Vec<u8>, act: LegalFact, extraction: AdmittedExtraction) -> Self {
        let published = i64::from(year - 2020) + 1;
        let witness = format!("Synthetic source={} filed Form6 annual={year}; first available at fixture second {published}.", sha(&raw).to_hex());
        Self { year, raw, witness, act, extraction, published }
    }
    fn xbrl(year: i32) -> Self {
        let schema = format!(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" targetNamespace="{NS}"><xs:element name="{CONCEPT}" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/></xs:schema>"#);
        let resources = [PinnedResource { uri: ENTRY, bytes: schema.as_bytes(), sha256: sha256_bytes(schema.as_bytes()) }];
        let mut package = PinnedTaxonomyPackage { package_id: "synthetic-keystone", version: "1", entrypoint: ENTRY,
            resources: &resources, package_sha256: [0; 32] };
        package.package_sha256 = package_manifest_sha256(&package).unwrap();
        let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).unwrap();
        let pin = taxonomy.resolve(ENTRY).unwrap();
        let mapping = format!(r#"schema_version = 1
id = "synthetic-keystone-map"
package_id = "synthetic-keystone"
taxonomy_version = "1"
entrypoint = "{ENTRY}"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "2021-01-01"
effective_to = "2026-01-01"
[[concepts]]
id = "interstate"
form = "6"
page = "700"
line = "11"
column = "current"
period = "annual"
required = true
collected = true
concept = "{{{NS}}}{CONCEPT}"
declared_type = "{{http://www.xbrl.org/2003/instance}}decimalItemType"
transform = "decimal"
unit = {{ measures = ["{{{NS}}}bbl"], output = "bbl", basis = "BASE-KEYSTONE-BBL-GSV60" }}
dimensions = []
authority = "synthetic:keystone-map"
"#, Digest::from_bytes(pin.package_sha256), Digest::from_bytes(pin.entrypoint_sha256));
        // Issuer fixture values are independent expectations: one barrel/day,
        // including the two leap-year days in the required six-year panel.
        let filed = if year == 2024 { "366" } else { "365" };
        let xml = format!(r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:t="{NS}"><link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/><xbrli:context id="annual"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:cid">C001060</xbrli:identifier></xbrli:entity><xbrli:period><xbrli:startDate>{year}-01-01</xbrli:startDate><xbrli:endDate>{year}-12-31</xbrli:endDate></xbrli:period></xbrli:context><xbrli:unit id="u"><xbrli:measure>t:bbl</xbrli:measure></xbrli:unit><t:{CONCEPT} contextRef="annual" unitRef="u" decimals="INF">{filed}</t:{CONCEPT}></xbrli:xbrl>"#);
        let date = |value: String| PeriodDate { lexical: value, kind: PeriodDateKind::Date };
        let request = ExtractionRequest {
            form: FilingForm::Form6, entity_scheme: "urn:synthetic:cid".into(), entity_identifier: "C001060".into(),
            effective_on: CivilDate::new(year, 7, 1).unwrap(),
            periods: BTreeMap::from([("annual".into(), XbrlPeriod::Duration {
                start: date(format!("{year}-01-01")), end: date(format!("{year}-12-31")),
            })]),
        };
        let map = ConceptMap::load(&mapping, sha256_bytes(mapping.as_bytes())).unwrap();
        let extracted = extract_xbrl(xml.as_bytes(), sha256_bytes(xml.as_bytes()), &taxonomy, &map, &request).unwrap();
        let (context, act, restrictions) = handoff(year, xml.as_bytes());
        let respondent = XbrlRespondentBinding {
            scheme: "urn:synthetic:cid".into(), identifier: "C001060".into(),
            respondent: FilingRespondent::Cid(id("C001060")), authority: sha(MAPPING),
        };
        let extraction = admit_xbrl(&extracted, "interstate", 0, &respondent, &context, convention(),
            &registry(), &act, &restrictions, &Label::public()).unwrap();
        Self::finish(year, xml.into_bytes(), act, extraction)
    }
    fn dbf() -> Self {
        Self::legacy_table(TABLE)
    }
    pub fn legacy_table(table: &str) -> Self { Self::legacy_row(table, 110) }

    pub fn legacy_row(table: &str, printed: i32) -> Self {
        let fields = [("RESP_ID", 5u8), ("YEAR", 4), ("ROW", 4), ("CURRENT", 14)];
        let header = 33 + fields.len() * 32;
        let width = 1 + fields.iter().map(|field| usize::from(field.1)).sum::<usize>();
        let mut raw = vec![0; header]; raw[0] = 3;
        raw[4..8].copy_from_slice(&1u32.to_le_bytes());
        raw[8..10].copy_from_slice(&(header as u16).to_le_bytes());
        raw[10..12].copy_from_slice(&(width as u16).to_le_bytes());
        for (index, (name, width)) in fields.iter().enumerate() {
            let start = 32 + index * 32;
            raw[start..start + name.len()].copy_from_slice(name.as_bytes());
            raw[start + 11] = b'N'; raw[start + 16] = *width;
        }
        raw[32 + fields.len() * 32] = 13;
        let record = format!(" {:>5}{:>4}{:>4}{:>14}", 286, 2020, printed, 366);
        assert_eq!(record.len(), width); raw.extend_from_slice(record.as_bytes());
        let spec = DbfScheduleSpec {
            table: table.into(), first_report_year: 2020, last_report_year: 2020,
            structure_sha256: structure_sha256(&decode_dbf(&raw, None).unwrap()),
            respondent_field: "RESP_ID".into(), report_year_field: "YEAR".into(), row_field: "ROW".into(),
            rules: vec![DbfScheduleRule {
                id: "interstate".into(), address: ScheduleAddress {
                    form: FilingForm::Form6, page: "700".into(), line: "11".into(), column: "current".into(),
                }, row: DbfKeyValue::Integer(printed.into()), selectors: BTreeMap::new(), value_field: "CURRENT".into(),
                period: DbfColumnPeriod::CurrentYear,
                unit: DbfUnitBinding { unit: "bbl".into(), basis: Some("BASE-KEYSTONE-BBL-GSV60".into()), currency: None },
                required: true, collected: true,
            }],
        };
        let map = DbfScheduleMap::from_pinned(spec.clone(), spec.sha256().unwrap()).unwrap();
        let extracted = extract_dbf(&raw, None, &map, &DbfExtractionRequest {
            table: table.into(), respondent: 286, report_year: 2020, source_sha256: sha256_bytes(&raw), memo_sha256: None,
        }, DbfExtractionLimits::default()).unwrap();
        let (context, act, restrictions) = handoff(2020, &raw);
        let identity = LegacyRespondentBinding {
            table: table.into(), report_year: 2020, legacy_respondent: 286,
            respondent: FilingRespondent::Cid(id("C001060")), authority: sha(MAPPING),
        };
        let extraction = admit_dbf(&extracted, "interstate", &identity, &context, convention(),
            &registry(), &act, &restrictions, &Label::public()).unwrap();
        Self::finish(2020, raw, act, extraction)
    }
}

fn convention() -> PeriodConvention {
    PeriodConvention::FixedOffset { minutes_east_of_utc: 0, authority: sha(MAPPING) }
}
fn handoff(year: i32, bytes: &[u8]) -> (FilingAdmissionContext, LegalFact, SourceRestrictions) {
    let published = i64::from(year - 2020) + 1;
    let restrictions = SourceRestrictions { label: Label::public(), rights: RightsManifest::new([]).unwrap() };
    let filing_id = id(&format!("synthetic-keystone-{year}"));
    let mut spec = records_common::legal_spec(&world(), at(published - 1).unix_seconds(), LegalStatus::Filed);
    spec.kind = LegalKind::FilingAct; spec.issuer = Issuer::Transporter(id("C001060"));
    spec.instrument = LegalInstrument { identity: filing_id.clone(), version: id("v1"), locator: "synthetic annual Form6".into() };
    spec.payload = LegalPayload::clause("synthetic annual interstate barrels".into(), sha(bytes)).unwrap();
    spec.time = LegalTime::new(SupportedTime::at(at(published - 1)), TimeInterval::new(at(-86_400), at(86_400)).unwrap(),
        AvailabilityTime::at(at(published)), evidence(published));
    spec.conditions.clear(); spec.refund_conditions.clear(); spec.retroactivity = Retroactivity::None;
    spec.provenance.sources.insert(sha(bytes));
    spec.input_restrictions = BTreeMap::from([(RecordInputId::Source(sha(bytes)), restrictions.clone())]);
    let act = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
    (FilingAdmissionContext {
        world: world(), filing_id, vintage: FilingVintage::OriginallyFiled,
        publication_time: AvailabilityTime::at(at(published)), confidentiality: Label::public(),
        rights: RightsManifest::new([]).unwrap(), existence: Existence::ContentOnly,
    }, act, restrictions)
}
