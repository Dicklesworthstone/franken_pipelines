//! Actual XBRL decoding and admission for the p.508/p.514 quantity shapes.
//! Synthetic schemas and owner handoffs are not qualified official FERC maps.
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;

use common::{scope, time};
use fpline_claim::*;
use fpline_filing::{admission::*, extract::{ExtractionBatch, ExtractionRequest, extract_xbrl}, mapping::ConceptMap};
use fpline_time::{AvailabilityTime, CivilDate};
use fpline_units::{BasisDefinition, BasisId, BasisRow, Registry, Source, Unit, WorldId};
use fpline_xbrl::{sha256::sha256_bytes, taxonomy::{PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256}, xbrl::{PeriodDate, PeriodDateKind, XbrlPeriod}};
use std::collections::BTreeMap;

const ENTRY: &str = "https://example.invalid/physical-admission.xsd";
const SCHEMA: &[u8] = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" targetNamespace="urn:synthetic:physical">
<xs:element name="Elapsed" type="xbrli:durationItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration"/>
<xs:element name="Hours" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration"/>
<xs:element name="Horsepower" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration"/>
<xs:element name="Mileage" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration"/>
</xs:schema>"#;

#[derive(Clone, Copy)]
enum Shape { Elapsed, Hours, Horsepower, Mileage }
impl Shape {
    fn concept(self) -> &'static str { match self { Self::Elapsed => "Elapsed", Self::Hours => "Hours", Self::Horsepower => "Horsepower", Self::Mileage => "Mileage" } }
    fn unit(self) -> &'static str { match self { Self::Elapsed | Self::Hours => "h", Self::Horsepower => "hp_mechanical", Self::Mileage => "mi" } }
    fn basis(self) -> &'static str { match self { Self::Elapsed | Self::Hours => "BASE-reported-hours", Self::Horsepower => "BASE-mechanical-horsepower", Self::Mileage => "BASE-international-mile" } }
    fn datatype(self) -> &'static str { if matches!(self, Self::Elapsed) { "durationItemType" } else { "decimalItemType" } }
}
fn hex(bytes: [u8; 32]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }
fn sha(bytes: &[u8]) -> SourceSha256 { SourceSha256::parse_hex(&hex(sha256_bytes(bytes))).unwrap() }
fn source(shape: Shape, token: &str) -> String {
    let concept = shape.concept(); let unit = shape.unit();
    let fact = if matches!(shape, Shape::Elapsed) { format!(r#"<t:{concept} contextRef="c">{token}</t:{concept}>"#) }
        else { format!(r#"<t:{concept} contextRef="c" unitRef="u" decimals="2">{token}</t:{concept}>"#) };
    format!(r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:t="urn:synthetic:physical">
<link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/>
<xbrli:context id="c"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:cid">C001060</xbrli:identifier></xbrli:entity><xbrli:period><xbrli:startDate>2025-01-01</xbrli:startDate><xbrli:endDate>2025-12-31</xbrli:endDate></xbrli:period></xbrli:context>
<xbrli:unit id="u"><xbrli:measure>t:{unit}</xbrli:measure></xbrli:unit>{fact}</xbrli:xbrl>"#)
}
fn batch<'a>(xml: &'a str, shape: Shape, output: &str, basis: &str) -> ExtractionBatch<'a> {
    let resources = [PinnedResource { uri: ENTRY, bytes: SCHEMA, sha256: sha256_bytes(SCHEMA) }];
    let mut package = PinnedTaxonomyPackage { package_id: "synthetic", version: "1", entrypoint: ENTRY, resources: &resources, package_sha256: [0; 32] };
    package.package_sha256 = package_manifest_sha256(&package).unwrap();
    let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).unwrap();
    let pin = taxonomy.resolve(ENTRY).unwrap();
    let measures = if matches!(shape, Shape::Elapsed) { "[]".into() } else { format!(r#"["{{urn:synthetic:physical}}{}"]"#, shape.unit()) };
    let transform = if matches!(shape, Shape::Elapsed) { "duration_hours" } else { "decimal" };
    let page = if matches!(shape, Shape::Mileage) { "514" } else { "508" };
    let mapping = format!(r#"schema_version = 1
id = "synthetic-physical-admission"
package_id = "synthetic"
taxonomy_version = "1"
entrypoint = "{ENTRY}"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "2025-01-01"
effective_to = "2026-01-01"
[[concepts]]
id = "value"
form = "2"
page = "{page}"
line = "synthetic"
column = "current"
period = "current"
required = true
collected = true
concept = "{{urn:synthetic:physical}}{}"
declared_type = "{{http://www.xbrl.org/2003/instance}}{}"
transform = "{transform}"
unit = {{ measures = {measures}, output = "{output}", basis = "{basis}" }}
dimensions = []
attributes = {{ reported_scope = "as-filed", availability = "not-established" }}
authority = "synthetic:reviewed-physical-unit-definition"
"#, hex(pin.package_sha256), hex(pin.entrypoint_sha256), shape.concept(), shape.datatype());
    let map = ConceptMap::load(&mapping, sha256_bytes(mapping.as_bytes())).unwrap();
    let request = ExtractionRequest {
        form: FilingForm::Form2, entity_scheme: "urn:synthetic:cid".into(), entity_identifier: "C001060".into(),
        effective_on: CivilDate::new(2025, 7, 1).unwrap(),
        periods: BTreeMap::from([("current".into(), XbrlPeriod::Duration {
            start: PeriodDate { kind: PeriodDateKind::Date, lexical: "2025-01-01".into() },
            end: PeriodDate { kind: PeriodDateKind::Date, lexical: "2025-12-31".into() },
        })]),
    };
    extract_xbrl(xml.as_bytes(), sha256_bytes(xml.as_bytes()), &taxonomy, &map, &request).unwrap()
}
fn registry() -> Registry {
    let source = Source::new("synthetic physical basis qualification handoff", common::digest("synthetic basis source")).unwrap();
    Registry::new([
        ("BASE-reported-hours", Unit::Hour, BasisDefinition::Duration),
        ("BASE-reported-seconds", Unit::Second, BasisDefinition::Duration),
        ("BASE-mechanical-horsepower", Unit::MechanicalHorsepower, BasisDefinition::Power),
        ("BASE-international-mile", Unit::Mile, BasisDefinition::Length),
    ].into_iter().map(|(id, unit, definition)| BasisRow::new(BasisId::parse(id).unwrap(), unit, definition, source.clone()).unwrap()), []).unwrap()
}
fn admit(batch: &ExtractionBatch<'_>, registry: &Registry) -> Result<AdmittedExtraction, AdmissionError> {
    let world = WorldId::parse("shp.fixture").unwrap();
    let source = SourceRestrictions { label: Label::public(), rights: records_common::rights() };
    let raw = sha(batch.document().source().as_bytes());
    let mut spec = records_common::legal_spec(&world, 10, LegalStatus::Filed);
    spec.kind = LegalKind::FilingAct; spec.issuer = Issuer::Transporter(scope("C001060"));
    spec.instrument = LegalInstrument { identity: scope("synthetic-physical-filing"), version: scope("v1"), locator: "synthetic admitted filing".into() };
    spec.payload = LegalPayload::clause("synthetic physical source bytes".into(), raw).unwrap();
    spec.conditions.clear(); spec.refund_conditions.clear(); spec.retroactivity = Retroactivity::None;
    spec.provenance.sources.insert(raw);
    spec.input_restrictions = BTreeMap::from([(RecordInputId::Source(raw), source.clone())]);
    let context = FilingAdmissionContext {
        world, filing_id: spec.instrument.identity.clone(), vintage: FilingVintage::OriginallyFiled,
        publication_time: AvailabilityTime::at(time(11)), confidentiality: Label::public(),
        rights: records_common::rights(), existence: Existence::ContentOnly,
    };
    let act = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
    let identity = XbrlRespondentBinding { scheme: "urn:synthetic:cid".into(), identifier: "C001060".into(),
        respondent: FilingRespondent::Cid(scope("C001060")), authority: sha(b"synthetic respondent authority") };
    let convention = PeriodConvention::FixedOffset { minutes_east_of_utc: 0, authority: sha(b"synthetic reporting offset") };
    admit_xbrl(batch, "value", 0, &identity, &context, convention, registry, &act, &source, &Label::public())
}
fn view(admitted: &AdmittedExtraction) -> FilingFactView {
    let reader = records_common::disclosure(admitted.fact().world(), false);
    records_common::visible(admitted.fact().project(&reader.context()).unwrap()).unwrap()
}

#[test]
fn iso_operating_durations_become_exact_hours_and_retain_original_tokens() {
    for (token, mantissa, scale) in [("PT8081H", 8081, 0), ("P2DT1H30M", 495, 1), ("PT0H", 0, 0)] {
        let xml = source(Shape::Elapsed, token);
        let batch = batch(&xml, Shape::Elapsed, "h", Shape::Elapsed.basis());
        let admitted = admit(&batch, &registry()).unwrap(); let shown = view(&admitted);
        assert!(admitted.fact().verify_identity()); assert_eq!(shown.raw_token(), token);
        let FilingValueView::Quantity { quantity, unit, .. } = shown.value() else { panic!("duration quantity required") };
        assert_eq!(quantity.kind, "duration"); assert_eq!(unit, "h");
        assert_eq!((quantity.mantissa, quantity.scale), (mantissa, scale));
        assert_eq!(quantity.source_scale, scale); assert_eq!(quantity.reporting_scale, scale);
        assert_eq!(admitted.provenance_for_storage().address.page, "508");
        assert_eq!(admitted.provenance_for_storage().attributes["availability"], "not-established");
    }
}

#[test]
fn decimal_hours_horsepower_and_mileage_remain_distinct_exact_quantities() {
    for (shape, token, kind, amount, scale) in [
        (Shape::Hours, "8081.00", "duration", 808100, 2),
        (Shape::Horsepower, "27500.00", "power", 2750000, 2),
        (Shape::Mileage, "123.4567", "length", 1234567, 4),
    ] {
        let xml = source(shape, token); let batch = batch(&xml, shape, shape.unit(), shape.basis());
        let admitted = admit(&batch, &registry()).unwrap(); let shown = view(&admitted);
        let FilingValueView::ReportedQuantity { quantity, unit, basis, accuracy } = shown.value() else { panic!("physical quantity required") };
        assert_eq!(basis.unit().kind().name(), kind); assert_eq!(unit, shape.unit()); assert_eq!(basis.id().as_str(), shape.basis());
        assert_eq!((quantity.mantissa, quantity.scale, quantity.source_scale), (amount, scale, scale));
        assert_eq!(accuracy.declaration(), FilingAccuracyDeclaration::Decimals(2));
        assert_eq!(shown.raw_token(), token); assert_eq!(shown.filing_status(), LegalStatus::Filed);
        assert_eq!(admitted.provenance_for_storage().attributes["reported_scope"], "as-filed");
    }
}

#[test]
fn physical_basis_must_be_registered_and_must_match_the_exact_output_unit() {
    let xml = source(Shape::Elapsed, "PT8081H");
    let good = batch(&xml, Shape::Elapsed, "h", Shape::Elapsed.basis());
    assert_eq!(admit(&good, &Registry::new([], []).unwrap()).unwrap_err().refusal_code(), Some(184));
    let seconds_basis = batch(&xml, Shape::Elapsed, "h", "BASE-reported-seconds");
    assert_eq!(admit(&seconds_basis, &registry()).unwrap_err().refusal_code(), Some(184));
    let power_basis = batch(&xml, Shape::Elapsed, "h", Shape::Horsepower.basis());
    assert_eq!(admit(&power_basis, &registry()).unwrap_err().refusal_code(), Some(184));
}

#[test]
fn ambiguous_horsepower_label_never_defaults_to_a_mechanical_definition() {
    let xml = source(Shape::Horsepower, "27500");
    let extracted = batch(&xml, Shape::Horsepower, "hp", Shape::Horsepower.basis());
    assert_eq!(admit(&extracted, &registry()).unwrap_err().refusal_code(), Some(184));
}

#[test]
fn calendar_duration_and_nonterminating_hours_cannot_be_rounded_into_a_filing_fact() {
    for token in ["P1M", "P1Y", "PT1S", "PT1M"] {
        let xml = source(Shape::Elapsed, token);
        let batch = batch(&xml, Shape::Elapsed, "h", Shape::Elapsed.basis());
        assert_eq!(admit(&batch, &registry()).unwrap_err().refusal_code(), Some(270));
        assert_eq!(batch.document().facts[0].raw_lexical_token, token);
    }
}
