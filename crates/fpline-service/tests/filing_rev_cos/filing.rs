use super::*;
use fpline_filing::{dbf::*, extract::{ExtractionRequest, extract_xbrl}, mapping::{ConceptMap, ScheduleAddress}};
use fpline_xbrl::{decode_dbf, taxonomy::{PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256},
    xbrl::{PeriodDate, PeriodDateKind, XbrlPeriod}};

const ENTRY: &str = "https://example.invalid/rev-cos-form6.xsd";
const NS: &str = "urn:synthetic:rev-cos-form6";

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Variation { Matched, RevenueLine11, CosLine8, CosCad, CosEnergy, CosHalfYear, NilRevenue }

struct Cell {
    name: String,
    page: String,
    line: String,
    period: TimeInterval,
    value: Option<String>,
}
pub(super) struct Filing {
    pub raw: Vec<u8>,
    pub witness: String,
    act: LegalFact,
    pub extracted: Vec<(String, AdmittedExtraction)>,
}
impl Filing {
    pub fn new(year: i32, revenue: &str, cos: Option<&str>, plans: &[Plan], variant: Variation) -> Self {
        let revenue_line = if variant == Variation::RevenueLine11 { "11" } else { "10" };
        let cos_line = if variant == Variation::CosLine8 { "8" } else { "9" };
        let cos_period = if variant == Variation::CosHalfYear {
            TimeInterval::new(date(year, 1, 1), date(year, 7, 1)).unwrap()
        } else { annual(year) };
        let mut cells = vec![
            Cell { name: "revenue".into(), page: "700".into(), line: revenue_line.into(), period: annual(year),
                value: (variant != Variation::NilRevenue).then(|| revenue.into()) },
            Cell { name: "cos".into(), page: "700".into(), line: cos_line.into(), period: cos_period, value: cos.map(str::to_owned) },
        ];
        for (index, plan) in plans.iter().enumerate() {
            if let Some(amount) = &plan.amount {
                cells.push(Cell { name: plan.name.into(), page: "900".into(), line: (index + 1).to_string(),
                    period: plan.period, value: Some(amount.clone()) });
            }
        }
        let declared_type = |index| if index == 1 && variant == Variation::CosEnergy { "decimalItemType" } else { "monetaryItemType" };
        let elements: String = cells.iter().enumerate().map(|(index, _)| format!(
            r#"<xs:element name="Value{index}" type="xbrli:{}" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>"#, declared_type(index))).collect();
        let schema = format!(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" targetNamespace="{NS}">{elements}</xs:schema>"#);
        let resources = [PinnedResource { uri: ENTRY, bytes: schema.as_bytes(), sha256: sha256_bytes(schema.as_bytes()) }];
        let mut package = PinnedTaxonomyPackage { package_id: "synthetic-rev-cos", version: "1", entrypoint: ENTRY,
            resources: &resources, package_sha256: [0; 32] };
        package.package_sha256 = package_manifest_sha256(&package).unwrap();
        let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).unwrap();
        let pin = taxonomy.resolve(ENTRY).unwrap();
        let mut mapping = format!(r#"schema_version = 1
id = "synthetic-rev-cos-map"
package_id = "synthetic-rev-cos"
taxonomy_version = "1"
entrypoint = "{ENTRY}"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "{year}-01-01"
effective_to = "{}-01-01"
"#, Digest::from_bytes(pin.package_sha256), Digest::from_bytes(pin.entrypoint_sha256), year + 1);
        let mut contexts = String::new(); let mut values = String::new(); let mut periods = BTreeMap::new(); let mut units = String::new();
        for (index, cell) in cells.iter().enumerate() {
            let currency = if index == 1 && variant == Variation::CosCad { "CAD" } else { "USD" };
            let (unit_mapping, measure) = if index == 1 && variant == Variation::CosEnergy {
                (format!(r#"{{ measures = ["{{{NS}}}Dth"], output = "Dth", basis = "BTU-IT" }}"#), "t:Dth".into())
            } else {
                (format!(r#"{{ measures = ["{{http://www.xbrl.org/2003/iso4217}}{currency}"], output = "{currency}", currency = "{currency}" }}"#), format!("iso:{currency}"))
            };
            units.push_str(&format!(r#"<xbrli:unit id="unit{index}"><xbrli:measure>{measure}</xbrli:measure></xbrli:unit>"#));
            mapping.push_str(&format!(r#"
[[concepts]]
id = "{}"
form = "6"
page = "{}"
line = "{}"
column = "current"
period = "period{index}"
required = true
collected = true
concept = "{{{NS}}}Value{index}"
declared_type = "{{http://www.xbrl.org/2003/instance}}{}"
transform = "decimal"
unit = {unit_mapping}
dimensions = []
authority = "synthetic:rev-cos:{}"
"#, cell.name, cell.page, cell.line, declared_type(index), cell.name));
            let start = cell.period.start().to_utc().unwrap().date().to_string();
            let end = cell.period.end().checked_add_seconds(-86_400).unwrap().to_utc().unwrap().date().to_string();
            contexts.push_str(&format!(r#"<xbrli:context id="period{index}"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:cid">C001060</xbrli:identifier></xbrli:entity><xbrli:period><xbrli:startDate>{start}</xbrli:startDate><xbrli:endDate>{end}</xbrli:endDate></xbrli:period></xbrli:context>"#));
            let date = |lexical| PeriodDate { lexical, kind: PeriodDateKind::Date };
            periods.insert(format!("period{index}"), XbrlPeriod::Duration { start: date(start), end: date(end) });
            match &cell.value {
                Some(value) => values.push_str(&format!(r#"<t:Value{index} contextRef="period{index}" unitRef="unit{index}" decimals="INF">{value}</t:Value{index}>"#)),
                None => values.push_str(&format!(r#"<t:Value{index} contextRef="period{index}" unitRef="unit{index}" xsi:nil="true"/>"#)),
            }
        }
        let raw = format!(r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:iso="http://www.xbrl.org/2003/iso4217" xmlns:t="{NS}"><link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/>{contexts}{units}{values}</xbrli:xbrl>"#);
        let request = ExtractionRequest { form: FilingForm::Form6, entity_scheme: "urn:synthetic:cid".into(), entity_identifier: "C001060".into(),
            effective_on: CivilDate::new(year, 7, 1).unwrap(), periods };
        let map = ConceptMap::load(&mapping, sha256_bytes(mapping.as_bytes())).unwrap();
        let batch = extract_xbrl(raw.as_bytes(), sha256_bytes(raw.as_bytes()), &taxonomy, &map, &request).unwrap();
        let (context, act, restrictions) = handoff(year, raw.as_bytes());
        let respondent = XbrlRespondentBinding { scheme: "urn:synthetic:cid".into(), identifier: "C001060".into(),
            respondent: FilingRespondent::Cid(id("C001060")), authority: sha(MAPPING) };
        let extracted = cells.iter().map(|cell| (cell.name.clone(), admit_xbrl(&batch, &cell.name, 0, &respondent, &context,
            PeriodConvention::FixedOffset { minutes_east_of_utc: 0, authority: sha(MAPPING) },
            &registry(), &act, &restrictions, &Label::public()).unwrap())).collect();
        let witness = format!("Synthetic Form6 {year} annual revenue/COS and separate same-vintage monetary determinants; source={}; explicitly published at fixture second-20.", sha(raw.as_bytes()).to_hex());
        Self { raw: raw.into_bytes(), witness, act, extracted }
    }
    pub fn dbf(aliased: Option<&str>) -> Self {
        let fields = [("RESP_ID", 5u8, 0u8), ("YEAR", 4, 0), ("ROW", 4, 0),
            ("REVENUE", 14, 2), ("COS", 14, 2), ("DETAIL", 14, 2)];
        let header = 33 + fields.len() * 32;
        let width = 1 + fields.iter().map(|field| usize::from(field.1)).sum::<usize>();
        let mut raw = vec![0; header]; raw[0] = 3;
        raw[4..8].copy_from_slice(&1u32.to_le_bytes()); raw[8..10].copy_from_slice(&(header as u16).to_le_bytes());
        raw[10..12].copy_from_slice(&(width as u16).to_le_bytes());
        for (index, (name, width, decimals)) in fields.iter().enumerate() {
            let start = 32 + index * 32; raw[start..start + name.len()].copy_from_slice(name.as_bytes());
            raw[start + 11] = b'N'; raw[start + 16] = *width; raw[start + 17] = *decimals;
        }
        raw[32 + fields.len() * 32] = 13;
        let record = format!(" {:>5}{:>4}{:>4}{:>14}{:>14}{:>14}", 286, 2025, 1, "84.00", "100.00", "84.00");
        assert_eq!(record.len(), width); raw.extend_from_slice(record.as_bytes());
        let table = "synthetic_rev_cos";
        let (context, act, restrictions) = handoff(2025, &raw);
        let identity = LegacyRespondentBinding { table: table.into(), report_year: 2025, legacy_respondent: 286,
            respondent: FilingRespondent::Cid(id("C001060")), authority: sha(MAPPING) };
        let mut extracted = Vec::new();
        for (name, page, line, physical) in [("revenue", "700", "10", "REVENUE"),
            ("cos", "700", "9", "COS"), ("negotiated", "900", "1", "DETAIL")]
        {
            // Each independent source-owner map is internally unambiguous.
            // Cross-map relabelling of one physical cell must still be caught.
            let field = if aliased == Some(name) { "REVENUE" } else { physical };
            let spec = DbfScheduleSpec { table: table.into(), first_report_year: 2025, last_report_year: 2025,
                structure_sha256: structure_sha256(&decode_dbf(&raw, None).unwrap()),
                respondent_field: "RESP_ID".into(), report_year_field: "YEAR".into(), row_field: "ROW".into(),
                rules: vec![DbfScheduleRule { id: name.into(), address: ScheduleAddress {
                    form: FilingForm::Form6, page: page.into(), line: line.into(), column: "current".into(),
                }, row: DbfKeyValue::Integer(1), selectors: BTreeMap::new(), value_field: field.into(),
                    period: DbfColumnPeriod::CurrentYear,
                    unit: DbfUnitBinding { unit: "USD".into(), basis: None, currency: Some("USD".into()) },
                    required: true, collected: true,
                }],
            };
            let map = DbfScheduleMap::from_pinned(spec.clone(), spec.sha256().unwrap()).unwrap();
            let batch = extract_dbf(&raw, None, &map, &DbfExtractionRequest { table: table.into(), respondent: 286,
                report_year: 2025, source_sha256: sha256_bytes(&raw), memo_sha256: None,
            }, DbfExtractionLimits::default()).unwrap();
            let value = admit_dbf(&batch, name, &identity, &context,
                PeriodConvention::FixedOffset { minutes_east_of_utc: 0, authority: sha(MAPPING) },
                &registry(), &act, &restrictions, &Label::public()).unwrap();
            extracted.push((name.into(), value));
        }
        let witness = format!("Synthetic Form6 DBF 2025 with independently mapped physical source cells; source={}; explicitly published at fixture second-20.", sha(&raw).to_hex());
        Self { raw, witness, act, extracted }
    }
    pub fn admit(&self, rig: &mut Rig, scope: &FilingDecisionScope, source: &CapturedBytes, witness: &CapturedBytes, first: i64) -> (String, i64) {
        let mut last_anchor = None; let mut last = first;
        for (index, (name, extraction)) in self.extracted.iter().enumerate() {
            for grant in &mut rig.fixture.current_rights { grant.byte_objects.insert(extraction.fact().digest()); }
            for permission in &mut rig.fixture.spec.permissions { permission.rights.byte_objects.insert(extraction.fact().digest()); }
            rig.grant_archive(&self.act); last = first + index as i64 * 10; rig.time(last);
            let raw = source.receipt(); let proof = witness.receipt();
            let write = FilingWrite { key: &format!("rev-cos-filing-{}-{name}", raw.committed.seq), extraction, filing_act: &self.act,
                source: RetainedFilingSource { raw: raw.raw.as_ref().unwrap().clone(), committed: raw.committed },
                evidence: FilingAvailabilityEvidence { witness: RetainedFilingSource {
                    raw: proof.raw.as_ref().unwrap().clone(), committed: proof.committed },
                    available_to_decider: AvailabilityTime::at(at(last)), public_at: Some(SupportedTime::at(at(-20))),
                }, replaces: None };
            let committed = visible(rig.node.admit_captured_filing(&rig.credential, 501, scope, &write,
                FilingMaterial { source, witness }, &registry(), &rig.fixture.context()).unwrap());
            last_anchor = Some(committed.anchor);
        }
        (last_anchor.unwrap(), last)
    }
    pub fn slot(&self, name: &str, rig: &Rig, scope: &FilingDecisionScope, anchor: &str, decided_at: i64) -> FilingQuarterSource {
        let extraction = &self.extracted.iter().find(|(key, _)| key == name).unwrap().1;
        let fact = visible(extraction.fact().project(&rig.fixture.context()).unwrap()).unwrap();
        let selected = visible(rig.node.read_admitted_filing(&rig.credential, 501, scope, &FilingRead {
            anchor: anchor.into(), cell: fact.key().cell.clone(), parser: fact.extraction().clone(),
            policy: Some(FilingVintagePolicy::LatestAsKnownAt(at(decided_at))), decided_at: at(decided_at),
            mode: FilingReadMode::Operational, require_fact: None,
        }, &registry(), &rig.fixture.context()).unwrap()).unwrap();
        FilingQuarterSource { binding: FilingQuarterBinding { cell: fact.key().cell.clone(), extraction: fact.extraction().clone(),
            source_sha256s: selected.material_source_sha256s().clone(), expected_fact: Some(fact.id().clone()),
        }, selected: None }
    }
}

fn handoff(year: i32, raw: &[u8]) -> (FilingAdmissionContext, LegalFact, SourceRestrictions) {
    let restrictions = SourceRestrictions { label: Label::public(), rights: RightsManifest::new([]).unwrap() };
    let mut spec = records_common::legal_spec(&world(), at(-30).unix_seconds(), LegalStatus::Filed);
    spec.kind = LegalKind::FilingAct; spec.issuer = Issuer::Transporter(id("C001060"));
    let filing_id = id(&format!("synthetic-rev-cos-filing-{year}"));
    spec.instrument = LegalInstrument { identity: filing_id.clone(), version: id("v1"), locator: "synthetic annual Form6 and scoped revenue detail".into() };
    spec.payload = LegalPayload::clause("synthetic filed revenue and COS".into(), sha(raw)).unwrap();
    spec.time = LegalTime::new(SupportedTime::at(at(-30)), span(-86_400, 86_400), AvailabilityTime::at(at(-20)), evidence(-20));
    spec.conditions.clear(); spec.refund_conditions.clear(); spec.retroactivity = Retroactivity::None;
    spec.provenance.sources.insert(sha(raw));
    spec.input_restrictions = BTreeMap::from([(RecordInputId::Source(sha(raw)), restrictions.clone())]);
    let act = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
    let context = FilingAdmissionContext { world: world(), filing_id, vintage: FilingVintage::OriginallyFiled,
        publication_time: AvailabilityTime::at(at(-20)), confidentiality: Label::public(), rights: RightsManifest::new([]).unwrap(),
        existence: Existence::ContentOnly };
    (context, act, restrictions)
}
