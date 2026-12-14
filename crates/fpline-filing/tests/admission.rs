//! Real decoder → mapper → immutable FilingFact on synthetic source bytes.
//! The FilingAct/identity handoffs here are synthetic admitted-owner fixtures,
//! not official FERC acquisition, publication or independent oracle evidence.
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
use common::{scope, time};
use fpline_claim::*;
use fpline_filing::{admission::*, extract::{ExtractionBatch, ExtractionError, ExtractionRequest, extract_xbrl}, mapping::ConceptMap};
use fpline_time::{AvailabilityTime, CivilDate};
use fpline_units::{BasisDefinition, BasisId, BasisRow, Registry, Source, Unit, WorldId};
use fpline_xbrl::{sha256::sha256_bytes, taxonomy::{PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256}, xbrl::{PeriodDate, PeriodDateKind, XbrlErrorKind, XbrlPeriod, XbrlValue}};
use std::collections::{BTreeMap, BTreeSet};

const ENTRY: &str = "https://example.invalid/admission.xsd";
const SCHEMA: &[u8] = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" targetNamespace="urn:synthetic:admission">
<xs:element name="Energy" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="Money" type="xbrli:monetaryItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="StationName" type="xbrli:stringItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
<xs:element name="PeakDate" type="xbrli:stringItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
</xs:schema>"#;
fn hex(d: [u8; 32]) -> String { d.iter().map(|b| format!("{b:02x}")).collect() }
fn sha(bytes: &[u8]) -> SourceSha256 { SourceSha256::parse_hex(&hex(sha256_bytes(bytes))).unwrap() }
fn convention() -> PeriodConvention { PeriodConvention::FixedOffset { minutes_east_of_utc: 0, authority: sha(b"synthetic reporting offset witness") } }
fn period(start: &str, end: &str) -> XbrlPeriod {
    XbrlPeriod::Duration { start: date(start), end: date(end) }
}
fn date(text: &str) -> PeriodDate {
    PeriodDate { lexical: text.into(), kind: if text.contains('T') { PeriodDateKind::DateTime } else { PeriodDateKind::Date } }
}
fn source(facts: &str) -> String {
    format!(r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:t="urn:synthetic:admission" xmlns:iso="http://www.xbrl.org/2003/iso4217">
<link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/>
<xbrli:context id="c"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:cid">C001060</xbrli:identifier></xbrli:entity><xbrli:period><xbrli:startDate>2025-01-01</xbrli:startDate><xbrli:endDate>2025-12-31</xbrli:endDate></xbrli:period></xbrli:context>
<xbrli:unit id="u"><xbrli:measure>t:Dth</xbrli:measure></xbrli:unit>
<xbrli:unit id="usd"><xbrli:measure>iso:USD</xbrli:measure></xbrli:unit>
{facts}</xbrli:xbrl>"#)
}
fn energy(text: &str) -> String { format!(r#"<t:Energy contextRef="c" unitRef="u" decimals="INF">{text}</t:Energy>"#) }
fn batch<'a>(bytes: &'a str, monetary: bool, extra: &str) -> ExtractionBatch<'a> {
    batch_with_map(bytes, monetary, extra, |text| text)
}
fn batch_with_map<'a>(bytes: &'a str, monetary: bool, extra: &str, change: impl FnOnce(String) -> String) -> ExtractionBatch<'a> {
    try_batch_with_map(bytes, monetary, extra, change).unwrap()
}
fn try_batch_with_map<'a>(bytes: &'a str, monetary: bool, extra: &str, change: impl FnOnce(String) -> String) -> Result<ExtractionBatch<'a>, ExtractionError> {
    let resources = [PinnedResource { uri: ENTRY, bytes: SCHEMA, sha256: sha256_bytes(SCHEMA) }];
    let mut p = PinnedTaxonomyPackage { package_id: "synthetic", version: "1", entrypoint: ENTRY, resources: &resources, package_sha256: [0;32] };
    p.package_sha256 = package_manifest_sha256(&p).unwrap();
    let taxonomy = TaxonomySet::load(&[p], TaxonomyLimits::default()).unwrap();
    let pin = taxonomy.resolve(ENTRY).unwrap();
    let (concept, datatype, measure, output, binding) = if monetary {
        ("Money", "monetaryItemType", "{http://www.xbrl.org/2003/iso4217}USD", "USD", "currency = \"USD\"")
    } else { ("Energy", "decimalItemType", "{urn:synthetic:admission}Dth", "Dth", "basis = \"BTU-IT\"") };
    let text = format!(r#"schema_version = 1
id = "synthetic-admission"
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
page = "520"
line = "synthetic"
column = "current"
period = "current"
required = true
collected = true
concept = "{{urn:synthetic:admission}}{concept}"
declared_type = "{{http://www.xbrl.org/2003/instance}}{datatype}"
transform = "decimal"
unit = {{ measures = ["{measure}"], output = "{output}", {binding} }}
dimensions = []
authority = "synthetic:independent-map-handoff"
{extra}
"#, hex(pin.package_sha256), hex(pin.entrypoint_sha256));
    let text = change(text);
    let map = ConceptMap::load(&text, sha256_bytes(text.as_bytes())).unwrap();
    let request = ExtractionRequest { form: FilingForm::Form2, entity_scheme: "urn:synthetic:cid".into(),
        entity_identifier: "C001060".into(), effective_on: CivilDate::new(2025, 7, 1).unwrap(),
        periods: BTreeMap::from([("current".into(), period("2025-01-01", "2025-12-31"))]) };
    extract_xbrl(bytes.as_bytes(), sha256_bytes(bytes.as_bytes()), &taxonomy, &map, &request)
}
fn identity() -> XbrlRespondentBinding {
    XbrlRespondentBinding { scheme: "urn:synthetic:cid".into(), identifier: "C001060".into(),
        respondent: FilingRespondent::Cid(scope("C001060")), authority: sha(b"synthetic entity scheme admission") }
}
fn handoff(bytes: &[u8]) -> (FilingAdmissionContext, LegalFact, SourceRestrictions) {
    handoff_with_act(bytes, |_| {})
}
fn handoff_with_act(bytes: &[u8], change: impl FnOnce(&mut LegalFactSpec)) -> (FilingAdmissionContext, LegalFact, SourceRestrictions) {
    let world = WorldId::parse("shp.fixture").unwrap();
    let restrictions = SourceRestrictions { label: Label::public(), rights: records_common::rights() };
    let raw = sha(bytes);
    let mut spec = records_common::legal_spec(&world, 10, LegalStatus::Filed);
    spec.kind = LegalKind::FilingAct;
    spec.instrument = LegalInstrument { identity: scope("synthetic-filing"), version: scope("v1"), locator: "synthetic admission source".into() };
    spec.issuer = Issuer::Transporter(scope("C001060"));
    spec.payload = LegalPayload::clause("synthetic filing admission".into(), raw).unwrap();
    spec.conditions.clear(); spec.refund_conditions.clear(); spec.retroactivity = Retroactivity::None;
    spec.provenance.sources.insert(raw);
    spec.input_restrictions = BTreeMap::from([(RecordInputId::Source(raw), restrictions.clone())]);
    change(&mut spec);
    let context = FilingAdmissionContext { world, filing_id: spec.instrument.identity.clone(), vintage: FilingVintage::OriginallyFiled,
        publication_time: AvailabilityTime::at(time(11)), confidentiality: Label::public(), rights: records_common::rights(), existence: Existence::ContentOnly };
    (context, LegalFact::from_admitted_act(spec, &Label::public()).unwrap(), restrictions)
}
fn registry() -> Registry { Registry::new([common::energy(1).basis_row().clone()], []).unwrap() }
fn admitted(batch: &ExtractionBatch<'_>) -> AdmittedExtraction {
    let (context, act, restrictions) = handoff(batch.document().source().as_bytes());
    admit_xbrl(batch, "value", 0, &identity(), &context, convention(), &registry(), &act, &restrictions, &Label::public()).unwrap()
}
fn view(admitted: &AdmittedExtraction) -> FilingFactView {
    let reader = records_common::disclosure(admitted.fact().world(), false);
    records_common::visible(admitted.fact().project(&reader.context()).unwrap()).unwrap()
}

#[test]
fn exact_decoded_value_enters_a_real_content_addressed_filing_fact() {
    let xml = source(&energy("-00123.4500")); let extracted = batch(&xml, false, "");
    let a = admitted(&extracted); let shown = view(&a);
    assert!(a.fact().verify_identity()); assert_eq!(shown.raw_token(), "-00123.4500");
    assert_eq!(shown.source_sha256(), sha(xml.as_bytes()));
    assert_eq!(shown.key().cell.respondent, FilingRespondent::Cid(scope("C001060")));
    let FilingValueView::ReportedQuantity { quantity, unit, accuracy, .. } = shown.value() else { panic!("quantity required") };
    assert_eq!(quantity.mantissa, -1_234_500); assert_eq!((quantity.scale, quantity.source_scale), (4,4));
    assert_eq!(accuracy.declaration(), FilingAccuracyDeclaration::InfiniteDecimals);
    assert_eq!(unit, "Dth");
    let p = a.provenance_for_storage(); assert_eq!(p.mapping_sha256, extracted.mapping().sha256());
    let ExtractionCoordinate::Xbrl { locator, .. } = &p.coordinate else { panic!("XBRL locator required") };
    assert!(extracted.document().resolve_locator(locator).unwrap().contains("-00123.4500"));
    assert!(shown.extraction().parser_version.as_str().contains(&hex(extracted.mapping().sha256())));
}

#[test]
fn no_value_override_and_reparse_mints_identical_identity() {
    let xml = source(&energy("7")); let a = admitted(&batch(&xml, false, "")); let b = admitted(&batch(&xml, false, ""));
    assert_eq!(a.fact().id(), b.fact().id()); assert_eq!(a.provenance_for_storage(), b.provenance_for_storage());
    let changed = source(&energy("8")); let c = admitted(&batch(&changed, false, ""));
    assert_ne!(a.fact().id(), c.fact().id());
}

#[test]
fn changed_mapping_interpretation_changes_parser_and_record_identity() {
    let xml = source(&energy("7"));
    let a = admitted(&batch(&xml, false, ""));
    let b = admitted(&batch(&xml, false, "attributes = { deliveries_include_fuel = \"reported\" }"));
    assert_ne!(a.fact().id(), b.fact().id()); assert_ne!(view(&a).extraction(), view(&b).extraction());
    assert_eq!(b.provenance_for_storage().attributes["deliveries_include_fuel"], "reported");
}

#[test]
fn duplicate_observations_cannot_be_admitted_by_picking_an_occurrence() {
    let xml = source(&(energy("7") + &energy("8"))); let batch = batch(&xml, false, "");
    let (ctx, act, r) = handoff(xml.as_bytes());
    for occurrence in 0..2 {
        let e = admit_xbrl(&batch, "value", occurrence, &identity(), &ctx, convention(), &registry(), &act, &r, &Label::public()).unwrap_err();
        assert_eq!(e.refusal_code(), Some(207));
    }
}

#[test]
fn explicit_entity_scheme_binding_is_required_and_cannot_relabel_other_bytes() {
    let xml = source(&energy("7")); let batch = batch(&xml, false, ""); let (ctx, act, r) = handoff(xml.as_bytes());
    for which in 0..2 {
        let mut id = identity(); if which == 0 { id.scheme = "urn:other-account".into(); } else { id.identifier = "C009999".into(); }
        assert!(matches!(admit_xbrl(&batch,"value",0,&id,&ctx,convention(),&registry(),&act,&r,&Label::public()),Err(AdmissionError::IdentityMismatch)));
    }
}

#[test]
fn filing_act_must_bind_source_instrument_and_publication() {
    let xml = source(&energy("7")); let batch = batch(&xml, false, ""); let (ctx, act, r) = handoff(xml.as_bytes());
    for which in 0..3 {
        let mut changed = ctx.clone();
        if which == 0 { changed.filing_id = scope("another-filing"); }
        if which == 1 { changed.publication_time = AvailabilityTime::at(time(12)); }
        let other = handoff(b"another source").1;
        assert!(admit_xbrl(&batch,"value",0,&identity(),&changed,convention(),&registry(),if which==2 { &other } else { &act },&r,&Label::public()).is_err());
    }
}

#[test]
fn monetary_source_preserves_scale_and_rejects_fractional_cents() {
    let xml = source(r#"<t:Money contextRef="c" unitRef="usd" decimals="INF">-12.3400</t:Money>"#);
    let a = admitted(&batch(&xml, true, ""));
    let shown = view(&a);
    let FilingValueView::ReportedMoney { amount: money, accuracy } = shown.value() else { panic!("money required") };
    assert_eq!(money.minor, -1234); assert_eq!(money.scale, 4);
    assert_eq!(accuracy.declaration(), FilingAccuracyDeclaration::InfiniteDecimals);
    let xml = source(r#"<t:Money contextRef="c" unitRef="usd" decimals="INF">12.345</t:Money>"#);
    let b = batch(&xml,true,""); let (ctx,act,r)=handoff(xml.as_bytes());
    assert!(matches!(admit_xbrl(&b,"value",0,&identity(),&ctx,convention(),&registry(),&act,&r,&Label::public()),Err(AdmissionError::Lexical(_))));
}

#[test]
fn declared_reporting_accuracy_is_not_replaced_by_lexical_decimal_places() {
    for (attribute, expected, places) in [
        ("decimals=\"0\"", FilingAccuracyDeclaration::Decimals(0), FilingDecimalPlaces::Finite(0)),
        ("decimals=\"-3\"", FilingAccuracyDeclaration::Decimals(-3), FilingDecimalPlaces::Finite(-3)),
        ("precision=\"3\"", FilingAccuracyDeclaration::Precision(3), FilingDecimalPlaces::Finite(0)),
        ("precision=\"0\"", FilingAccuracyDeclaration::Precision(0), FilingDecimalPlaces::Unknown),
    ] {
        let xml = source(&energy("123.45").replace("decimals=\"INF\"", attribute));
        let shown = view(&admitted(&batch(&xml,false,"")));
        let FilingValueView::ReportedQuantity {quantity, accuracy, ..}=shown.value() else { panic!("quantity") };
        assert_eq!((quantity.mantissa,quantity.scale,quantity.source_scale),(12345,2,2));
        assert_eq!(accuracy.declaration(), expected);
        assert_eq!(shown.value().xbrl_decimal_places().unwrap(), Some(places));
        assert_eq!(shown.raw_token(), "123.45");
    }
}

#[test]
fn accuracy_whitespace_is_interpreted_but_the_original_token_survives() {
    for (token, expected) in [(" 0 ", FilingAccuracyDeclaration::Decimals(0)), (" INF ", FilingAccuracyDeclaration::InfiniteDecimals)] {
        let xml = source(&energy("123.45").replace("decimals=\"INF\"", &format!("decimals=\"{token}\"")));
        let a = admitted(&batch(&xml,false,"")); let shown = view(&a);
        let FilingValueView::ReportedQuantity {accuracy,..}=shown.value() else { panic!("quantity") };
        assert_eq!(accuracy.declaration(), expected);
        assert_eq!(accuracy.raw(), token);
        let ExtractionCoordinate::Xbrl {decimals,..}=&a.provenance_for_storage().coordinate else {panic!("XBRL")};
        assert_eq!(decimals.as_deref(),Some(token));
    }
}

#[test]
fn nil_stays_nil_and_is_not_a_numerical_zero() {
    let xml=source(r#"<t:Energy contextRef="c" unitRef="u" xsi:nil="true"/>"#);
    let a=admitted(&batch(&xml,false,""));
    assert!(matches!(view(&a).value(),FilingValueView::Nil{..}));
    assert_eq!(view(&a).raw_token(),"");
}

fn observed(batch: &ExtractionBatch<'_>) -> Result<AdmittedExtraction, AdmissionError> {
    let (context, act, restrictions) = handoff(batch.document().source().as_bytes());
    admit_xbrl_observation(batch, "value", 0, &identity(), &context, convention(),
        &registry(), &act, &restrictions, &Label::public())
}

#[test]
fn observed_xbrl_blanks_keep_exact_source_bytes_without_satisfying_numeric_completeness() {
    for token in ["", " \t\r\n", "&#32;", "&#x9;&#xD;&#xA;", "<![CDATA[ \t\r\n]]>"] {
        let xml = source(&energy(token)); let extracted = batch(&xml, false, "");
        let admitted = observed(&extracted).unwrap(); let shown = view(&admitted);
        assert_eq!(extracted.document().facts[0].value, XbrlValue::BlankNumeric);
        assert_eq!(shown.value(), &FilingValueView::Nil { reason: scope(XBRL_BLANK_REASON) });
        assert!(shown.extraction().parser_version.as_str().starts_with("4.map."));
        assert_eq!(shown.raw_token(), token);
        assert_eq!(shown.source_sha256(), sha(xml.as_bytes()));
        assert!(admitted.fact().verify_identity());
        assert_eq!(admitted.fact().id(), observed(&batch(&xml, false, "")).unwrap().fact().id());
        assert_eq!(extracted.require_complete().unwrap_err().refusal_code, 270);
        assert_eq!(extracted.cell("value").unwrap().facts()[0].require_usable().unwrap_err().refusal_code, 270);
        let (ctx, act, restrictions) = handoff(xml.as_bytes());
        assert_eq!(admit_xbrl(&extracted, "value", 0, &identity(), &ctx, convention(),
            &registry(), &act, &restrictions, &Label::public()).unwrap_err().refusal_code(), Some(270));
        let ExtractionCoordinate::Xbrl { locator, .. } = &admitted.provenance_for_storage().coordinate else { panic!("XBRL locator") };
        assert!(extracted.document().resolve_locator(locator).unwrap().contains(token));
        let reader = records_common::disclosure(admitted.fact().world(), false);
        let archive = records_common::visible(admitted.fact().project_archive(&reader.context()).unwrap()).unwrap();
        let restored = FilingFact::restore(admitted.fact().id(), admitted.fact().world(), archive.body(), &registry(), &act, None).unwrap();
        let restored_view = records_common::visible(restored.project(&reader.context()).unwrap()).unwrap();
        assert_eq!(restored_view.value(), shown.value());
        assert_eq!(restored_view.raw_token(), token);
    }
}

#[test]
fn observation_admission_preserves_xsi_nil_and_reported_zero_as_distinct_states() {
    let blank_xml = source(&energy(""));
    let blank = observed(&batch(&blank_xml, false, "")).unwrap();
    let nil_xml = source(r#"<t:Energy contextRef="c" unitRef="u" xsi:nil="true"/>"#);
    let nil = observed(&batch(&nil_xml, false, "")).unwrap();
    assert_eq!(view(&nil).value(), &FilingValueView::Nil { reason: scope("xsi-nil") });
    assert!(view(&nil).extraction().parser_version.as_str().starts_with("2.map."));
    assert_ne!(view(&blank).value(), view(&nil).value());
    let zero_xml = source(&energy("0.00")); let zero_batch = batch(&zero_xml, false, "");
    let zero = observed(&zero_batch).unwrap(); let shown = view(&zero);
    let FilingValueView::ReportedQuantity { quantity, .. } = shown.value() else { panic!("reported numeric zero") };
    assert_eq!(quantity.mantissa, 0); assert_eq!(quantity.source_scale, 2);
    assert!(shown.extraction().parser_version.as_str().starts_with("2.map."));
    assert_eq!(zero.fact().id(), admitted(&zero_batch).fact().id());
    let absent = source("");
    assert_eq!(observed(&batch(&absent, false, "")).unwrap_err().refusal_code(), Some(270));
}

#[test]
fn observation_admission_cannot_turn_invalid_or_duplicate_xbrl_cells_into_blanks() {
    for facts in [energy("") + &energy(""), energy("") + &energy("&#32;"), energy("") + &energy("7"),
        energy("") + r#"<t:Energy contextRef="c" unitRef="u" xsi:nil="true"/>"#] {
        let xml = source(&facts); let extracted = batch(&xml, false, "");
        let (ctx, act, restrictions) = handoff(xml.as_bytes());
        for occurrence in 0..2 {
            assert_eq!(admit_xbrl_observation(&extracted, "value", occurrence, &identity(), &ctx,
                convention(), &registry(), &act, &restrictions, &Label::public()).unwrap_err().refusal_code(), Some(207));
        }
    }
    let wrong_unit = source(&energy("").replace("unitRef=\"u\"", "unitRef=\"usd\""));
    assert_eq!(observed(&batch(&wrong_unit, false, "")).unwrap_err().refusal_code(), Some(184));
    let invalid = source(&energy("not-a-number"));
    assert!(matches!(try_batch_with_map(&invalid, false, "", |map| map),
        Err(ExtractionError::Decode(error)) if error.kind == XbrlErrorKind::InvalidFact));
}

#[test]
fn malformed_numeric_or_incomplete_documents_never_return_partial_blank_observations() {
    for token in ["not-a-number", "INF", "-INF", "NaN", "1e2", "&#160;", "&#x200B;"] {
        let xml = source(&(energy("") + &energy(token)));
        assert!(matches!(try_batch_with_map(&xml, false, "", |map| map),
            Err(ExtractionError::Decode(error)) if error.kind == XbrlErrorKind::InvalidFact), "{token}");
    }
    let xml = source(&energy(""));
    let truncated = xml.strip_suffix("</xbrli:xbrl>").unwrap();
    assert!(matches!(try_batch_with_map(truncated, false, "", |map| map),
        Err(ExtractionError::Decode(error)) if matches!(error.kind, XbrlErrorKind::MalformedXml(_))));
}

#[test]
fn preexisting_text_and_date_blank_observations_keep_their_parser_profiles() {
    let text = source(r#"<t:StationName contextRef="c" xml:lang="fr"> </t:StationName>"#);
    let extracted = station_text_batch(&text);
    assert_eq!(extracted.document().facts[0].value, XbrlValue::Text);
    let admitted = observed(&extracted).unwrap(); let shown = view(&admitted);
    assert_eq!(shown.value(), &FilingValueView::Nil { reason: scope(XBRL_BLANK_REASON) });
    assert!(shown.extraction().parser_version.as_str().starts_with("3.map."));
    assert!(matches!(&shown.key().cell.locator, FilingLocator::XbrlText { language, .. } if language == "fr"));
    let date = peak_date_source(" ");
    let admitted = observed(&peak_date_batch(&date)).unwrap();
    let shown = view(&admitted);
    assert_eq!(shown.value(), &FilingValueView::Nil { reason: scope(XBRL_BLANK_REASON) });
    assert!(shown.extraction().parser_version.as_str().starts_with("2.map."));
}

#[test]
fn observed_xbrl_blank_requires_the_original_source_and_keeps_current_disclosure() {
    let xml = source(&energy("")); let extracted = batch(&xml, false, "");
    let (ctx, act, mut restrictions) = handoff(xml.as_bytes());
    let other_act = handoff(b"other source").1;
    assert!(admit_xbrl_observation(&extracted, "value", 0, &identity(), &ctx, convention(),
        &registry(), &other_act, &restrictions, &Label::public()).is_err());
    restrictions.label = Label::new([Restriction::Internal]).unwrap();
    let admitted = admit_xbrl_observation(&extracted, "value", 0, &identity(), &ctx, convention(),
        &registry(), &act, &restrictions, &Label::public()).unwrap();
    let public_reader = records_common::disclosure(admitted.fact().world(), false);
    assert!(!matches!(admitted.fact().project(&public_reader.context()).unwrap(), Projected::Visible(_)));
    let internal_reader = records_common::disclosure(admitted.fact().world(), true);
    let shown = records_common::visible(admitted.fact().project(&internal_reader.context()).unwrap()).unwrap();
    assert_eq!(shown.value(), &FilingValueView::Nil { reason: scope(XBRL_BLANK_REASON) });
}

#[test]
fn xbrl_blank_reextraction_preserves_observation_lineage_and_rejects_source_replacement() {
    let xml = source(&energy(" \t"));
    let first = observed(&batch(&xml, false, "")).unwrap();
    let changed = batch(&xml, false, "attributes = { interpretation = \"reviewed\" }");
    let (ctx, act, restrictions) = handoff(xml.as_bytes());
    let next = reextract_xbrl_observation(first.fact(), &changed, "value", 0, &identity(), &ctx,
        convention(), &registry(), &act, &restrictions, &Label::public()).unwrap();
    let shown = view(&next);
    assert_ne!(first.fact().id(), next.fact().id());
    assert_eq!(shown.supersedes_extraction(), Some(first.fact().id()));
    assert_eq!(shown.value(), view(&first).value()); assert_eq!(shown.raw_token(), " \t");
    let replacement = source(&energy("")); let changed = batch(&replacement, false, "");
    let (ctx, act, restrictions) = handoff(replacement.as_bytes());
    assert_eq!(reextract_xbrl_observation(first.fact(), &changed, "value", 0, &identity(), &ctx,
        convention(), &registry(), &act, &restrictions, &Label::public()).unwrap_err().refusal_code(), Some(108));
}

#[test]
fn undeclared_registry_basis_and_reported_total_as_station_refuse() {
    let xml=source(&energy("7")); let b=batch(&xml,false,""); let (ctx,act,r)=handoff(xml.as_bytes());
    let empty=Registry::new([],[]).unwrap();
    assert_eq!(admit_xbrl(&b,"value",0,&identity(),&ctx,convention(),&empty,&act,&r,&Label::public()).unwrap_err().refusal_code(),Some(184));
    assert_eq!(admitted(&b).require_member().unwrap_err().refusal_code(),Some(105));
}

#[test]
fn source_restrictions_survive_admission_and_current_disclosure_guard() {
    let xml=source(&energy("7")); let b=batch(&xml,false,""); let (ctx,act,mut r)=handoff(xml.as_bytes());
    r.label=Label::new([Restriction::Internal]).unwrap();
    let a=admit_xbrl(&b,"value",0,&identity(),&ctx,convention(),&registry(),&act,&r,&Label::public()).unwrap();
    let reader=records_common::disclosure(a.fact().world(),false);
    assert!(!matches!(a.fact().project(&reader.context()).unwrap(),Projected::Visible(_)));
}

#[test]
fn date_only_reporting_period_is_inclusive_at_source_and_half_open_in_core() {
    let FilingPeriod::Duration(p)=filing_period(&period("2024-01-01","2024-12-31"),convention()).unwrap() else {panic!("duration")};
    assert_eq!(p.start().to_utc().unwrap().date(),CivilDate::new(2024,1,1).unwrap());
    assert_eq!(p.end().to_utc().unwrap().date(),CivilDate::new(2025,1,1).unwrap());
    assert_eq!(p.seconds(),366*86400);
    let FilingPeriod::Instant(i)=filing_period(&XbrlPeriod::Instant(date("2024-02-29")),convention()).unwrap() else {panic!("instant")};
    assert_eq!(i.to_utc().unwrap().date(),CivilDate::new(2024,3,1).unwrap());
}

#[test]
fn timezone_is_explicit_and_datetime_end_is_not_shifted_by_a_day() {
    assert!(matches!(filing_period(&period("2025-01-01","2025-12-31"),PeriodConvention::RequireTimezone),Err(AdmissionError::MissingTimezone)));
    let p=period("2025-01-01T00:00:00-06:00","2025-01-02T00:00:00-06:00");
    let FilingPeriod::Duration(p)=filing_period(&p,PeriodConvention::RequireTimezone).unwrap() else {panic!("duration")};
    assert_eq!(p.seconds(),86400); assert_eq!(p.start().to_utc().unwrap().time().hour(),6);
}

#[test]
fn fractional_time_unknown_zone_and_reversed_period_never_round_or_guess() {
    for p in [period("2025-01-01T00:00:00.1Z","2025-01-02T00:00:00Z"),
        period("2025-01-01+14:01","2025-01-02+14:01"),period("2025-02-01Z","2025-01-01Z"),XbrlPeriod::Forever] {
        assert!(filing_period(&p,PeriodConvention::RequireTimezone).is_err());
    }
    let a=filing_period(&XbrlPeriod::Instant(date("2025-01-01T24:00:00Z")),PeriodConvention::RequireTimezone).unwrap();
    let b=filing_period(&XbrlPeriod::Instant(date("2025-01-02T00:00:00.000Z")),PeriodConvention::RequireTimezone).unwrap();
    assert_eq!(a,b);
}

fn corrected_batch<'a>(xml: &'a str, extra: &str) -> ExtractionBatch<'a> {
    // The measure QName belongs to this synthetic schema. Its interpretation
    // changes only through the explicitly pinned owner map, never a value arg.
    batch_with_map(xml, false, extra, |text| text.replace(
        "output = \"Dth\", basis = \"BTU-IT\"", "output = \"GJ\", basis = \"SI\""))
}
fn corrected_registry() -> Registry {
    Registry::new([
        common::energy(1).basis_row().clone(),
        BasisRow::new(BasisId::parse("SI").unwrap(), Unit::Gigajoule, BasisDefinition::SiEnergy,
            Source::new("synthetic corrected unit interpretation", common::digest("corrected SI unit source")).unwrap()).unwrap(),
    ], []).unwrap()
}
fn archived(admitted: &AdmittedExtraction) -> Vec<u8> {
    let reader = records_common::disclosure(admitted.fact().world(), false);
    records_common::visible(admitted.fact().project_archive(&reader.context()).unwrap()).unwrap().body().to_vec()
}
fn licensed_reader(world: &WorldId, source: SourceRights) -> records_common::Disclosure {
    let mut reader = records_common::disclosure(world, false);
    let grant = RightsGrant {
        id: scope("reextraction-source-grant"), source, world: world.clone(),
        recipients: BTreeSet::from([reader.viewer.recipient().clone()]),
        purposes: BTreeSet::from([reader.viewer.purpose().clone()]),
        venues: BTreeSet::from([reader.usage.venue.clone()]),
        forms: BTreeSet::from([DisclosureForm::TypedValue]), fields: BTreeSet::new(),
        byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(),
        required_conditions: BTreeSet::new(), validity: common::interval(0, 2000),
    };
    reader.policy = DisclosurePolicy::new(2, vec![(world.clone(), Label::public())], vec![], vec![grant]).unwrap();
    reader.usage.sources.insert(source, SourceUse::default());
    reader
}

#[test]
fn corrected_xbrl_map_creates_a_linked_immutable_interpretation_of_the_same_token() {
    let xml = source(&energy("-00123.4500"));
    let previous = admitted(&batch(&xml, false, ""));
    let old_view = view(&previous); let old_bytes = archived(&previous);
    let corrected = corrected_batch(&xml, "");
    let (context, act, restrictions) = handoff(xml.as_bytes());
    let run = || reextract_xbrl(previous.fact(), &corrected, "value", 0, &identity(), &context,
        convention(), &corrected_registry(), &act, &restrictions, &Label::public()).unwrap();
    let next = run(); let shown = view(&next);
    assert!(next.fact().verify_identity()); assert_ne!(next.fact().id(), previous.fact().id());
    assert_eq!(shown.supersedes_extraction(), Some(previous.fact().id()));
    assert_eq!(shown.key(), old_view.key()); assert_eq!(shown.filing_act(), old_view.filing_act());
    assert_eq!(shown.publication_time(), old_view.publication_time());
    assert_eq!(shown.source_sha256(), sha(xml.as_bytes())); assert_eq!(shown.raw_token(), "-00123.4500");
    assert_eq!(shown.key().vintage, FilingVintage::OriginallyFiled);
    let FilingValueView::ReportedQuantity { quantity, unit, basis, accuracy } = shown.value() else { panic!("corrected quantity required") };
    assert_eq!((quantity.mantissa, quantity.scale, quantity.source_scale), (-1_234_500, 4, 4));
    assert_eq!(accuracy.declaration(), FilingAccuracyDeclaration::InfiniteDecimals);
    assert_eq!(unit, "GJ"); assert_eq!(basis.definition(), &BasisDefinition::SiEnergy);
    assert_ne!(shown.value(), old_view.value()); assert_ne!(shown.extraction(), old_view.extraction());
    assert_eq!(next.provenance_for_storage().mapping_sha256, corrected.mapping().sha256());
    assert_eq!(next.provenance_for_storage().coordinate, previous.provenance_for_storage().coordinate);
    assert_eq!(run().fact().id(), next.fact().id());
    assert_eq!(view(&previous), old_view); assert_eq!(archived(&previous), old_bytes);

    let revised = corrected_batch(&xml, "attributes = { correction = \"reviewed-again\" }");
    let third = reextract_xbrl(next.fact(), &revised, "value", 0, &identity(), &context,
        convention(), &corrected_registry(), &act, &restrictions, &Label::public()).unwrap();
    assert_eq!(view(&third).supersedes_extraction(), Some(next.fact().id()));
    assert_eq!(view(&third).value(), shown.value());
    assert_eq!(view(&next), shown); assert_eq!(view(&previous), old_view);
}

#[test]
fn xbrl_correction_requires_a_new_extraction_identity_and_an_admitted_unit_basis() {
    let xml = source(&energy("7")); let original = batch(&xml, false, ""); let previous = admitted(&original);
    let (context, act, source) = handoff(xml.as_bytes());
    assert_eq!(reextract_xbrl(previous.fact(), &original, "value", 0, &identity(), &context,
        convention(), &registry(), &act, &source, &Label::public()).unwrap_err().refusal_code(), Some(108));
    let old_row = common::energy(1).basis_row().clone();
    let changed_citation = BasisRow::new(old_row.id().clone(), old_row.unit(), old_row.definition().clone(),
        Source::new("different basis citation", common::digest("new basis citation")).unwrap()).unwrap();
    let changed_registry = Registry::new([changed_citation], []).unwrap();
    assert_eq!(reextract_xbrl(previous.fact(), &original, "value", 0, &identity(), &context,
        convention(), &changed_registry, &act, &source, &Label::public()).unwrap_err().refusal_code(), Some(108));
    let changed = corrected_batch(&xml, "");
    assert_eq!(reextract_xbrl(previous.fact(), &changed, "value", 0, &identity(), &context,
        convention(), &registry(), &act, &source, &Label::public()).unwrap_err().refusal_code(), Some(184));
}

#[test]
fn xbrl_parser_correction_cannot_change_source_key_vintage_publication_act_or_world() {
    let xml = source(&energy("7")); let previous = admitted(&batch(&xml, false, "")); let before = archived(&previous);
    let corrected = corrected_batch(&xml, ""); let (context, act, restrictions) = handoff(xml.as_bytes());
    let other_act = handoff_with_act(xml.as_bytes(), |spec| spec.instrument.locator = "another issuer-act record".into()).1;
    for change in 0..8 {
        let mut changed_context = context.clone(); let mut respondent = identity(); let mut zone = convention();
        match change {
            0 => respondent.respondent = FilingRespondent::Cid(scope("C009999")),
            1 => changed_context.vintage = FilingVintage::Amended(1),
            2 => changed_context.vintage = FilingVintage::Resubmitted(1),
            3 => changed_context.publication_time = AvailabilityTime::at(time(12)),
            4 => changed_context.filing_id = scope("another-filing"),
            5 => zone = PeriodConvention::FixedOffset { minutes_east_of_utc: 60, authority: sha(b"different period interpretation") },
            6 => {},
            _ => changed_context.world = WorldId::parse("shp.other").unwrap(),
        }
        let result = reextract_xbrl(previous.fact(), &corrected, "value", 0, &respondent, &changed_context,
            zone, &corrected_registry(), if change == 6 { &other_act } else { &act }, &restrictions, &Label::public());
        assert_eq!(result.unwrap_err().refusal_code(), Some(if change == 7 { 305 } else { 108 }), "change {change}");
    }
    let changed_xml = source(&energy("8")); let changed = corrected_batch(&changed_xml, "");
    assert_eq!(reextract_xbrl(previous.fact(), &changed, "value", 0, &identity(), &context,
        convention(), &corrected_registry(), &act, &restrictions, &Label::public()).unwrap_err().refusal_code(), Some(108));
    assert_eq!(archived(&previous), before);
}

#[test]
fn xbrl_reextraction_cannot_choose_one_duplicate_cell() {
    let xml = source(&energy("7")); let previous = admitted(&batch(&xml, false, ""));
    for other in ["7", "8"] {
        let duplicate = source(&(energy("7") + &energy(other))); let corrected = corrected_batch(&duplicate, "");
        let (context, act, restrictions) = handoff(duplicate.as_bytes());
        for occurrence in 0..2 {
            assert_eq!(reextract_xbrl(previous.fact(), &corrected, "value", occurrence, &identity(), &context,
                convention(), &corrected_registry(), &act, &restrictions, &Label::public()).unwrap_err().refusal_code(), Some(207));
        }
    }
}

#[test]
fn xbrl_reextraction_retains_predecessor_confidentiality_under_a_weaker_handoff() {
    let xml = source(&energy("7")); let original = batch(&xml, false, ""); let corrected = corrected_batch(&xml, "");
    let (context, act, restrictions) = handoff(xml.as_bytes());
    for origin in 0..3 {
        let mut old_context = context.clone(); let mut old_source = restrictions.clone(); let mut sender = Label::public();
        let internal = Label::new([Restriction::Internal]).unwrap();
        match origin { 0 => old_context.confidentiality = internal, 1 => old_source.label = internal, _ => sender = internal }
        let previous = admit_xbrl(&original, "value", 0, &identity(), &old_context, convention(), &registry(), &act, &old_source, &sender).unwrap();
        let next = reextract_xbrl(previous.fact(), &corrected, "value", 0, &identity(), &context,
            convention(), &corrected_registry(), &act, &restrictions, &Label::public()).unwrap();
        let outsider = records_common::disclosure(next.fact().world(), false);
        assert_eq!(previous.fact().project(&outsider.context()).unwrap(), Projected::NotFound);
        assert_eq!(next.fact().project(&outsider.context()).unwrap(), Projected::NotFound);
        let reviewer = records_common::disclosure(next.fact().world(), true);
        let shown = records_common::visible(next.fact().project(&reviewer.context()).unwrap()).unwrap();
        assert_eq!(shown.raw_token(), "7"); assert_eq!(shown.supersedes_extraction(), Some(previous.fact().id()));
    }
}

#[test]
fn xbrl_reextraction_retains_prior_rights_and_uses_current_grants() {
    let xml = source(&energy("7")); let original = batch(&xml, false, ""); let corrected = corrected_batch(&xml, "");
    let (context, act, restrictions) = handoff(xml.as_bytes());
    let licensed = SourceRights { source: common::digest("licensed XBRL source"), terms: common::digest("XBRL source terms") };
    for origin in 0..2 {
        let mut old_context = context.clone(); let mut old_source = restrictions.clone();
        let rights = RightsManifest::new([licensed]).unwrap();
        if origin == 0 { old_context.rights = rights; } else { old_source.rights = rights; }
        let previous = admit_xbrl(&original, "value", 0, &identity(), &old_context, convention(), &registry(), &act, &old_source, &Label::public()).unwrap();
        let next = reextract_xbrl(previous.fact(), &corrected, "value", 0, &identity(), &context,
            convention(), &corrected_registry(), &act, &restrictions, &Label::public()).unwrap();
        let denied = records_common::disclosure(next.fact().world(), false);
        assert_eq!(common::refusal(previous.fact().project(&denied.context()).unwrap_err()).code.number(), 344);
        assert_eq!(common::refusal(next.fact().project(&denied.context()).unwrap_err()).code.number(), 344);
        let allowed = licensed_reader(next.fact().world(), licensed);
        let before = records_common::visible(previous.fact().project(&allowed.context()).unwrap()).unwrap();
        let shown = records_common::visible(next.fact().project(&allowed.context()).unwrap()).unwrap();
        assert_eq!(shown.supersedes_extraction(), Some(previous.fact().id())); assert_eq!(shown.raw_token(), before.raw_token());
        assert_eq!(common::refusal(next.fact().project(&denied.context()).unwrap_err()).code.number(), 344);
        assert_eq!(records_common::visible(previous.fact().project(&allowed.context()).unwrap()).unwrap(), before);
    }
}

fn peak_date_batch(xml: &str) -> ExtractionBatch<'_> {
    batch_with_map(xml, false, "", |text| text
        .replace("{urn:synthetic:admission}Energy", "{urn:synthetic:admission}PeakDate")
        .replace("}decimalItemType", "}stringItemType")
        .replace("transform = \"decimal\"", "transform = \"date_support\"")
        .replace("page = \"520\"", "page = \"518\"")
        .lines().filter(|line| !line.starts_with("unit = ")).collect::<Vec<_>>().join("\n"))
}
fn peak_date_source(token: &str) -> String { source(&format!(r#"<t:PeakDate contextRef="c">{token}</t:PeakDate>"#)) }
fn admit_without_units(batch: &ExtractionBatch<'_>) -> Result<AdmittedExtraction, AdmissionError> {
    let (context, act, restrictions) = handoff(batch.document().source().as_bytes());
    admit_xbrl(batch, "value", 0, &identity(), &context, convention(),
        &Registry::new([], []).unwrap(), &act, &restrictions, &Label::public())
}

#[test]
fn observed_peak_dates_admit_exact_civil_support_without_a_quantity_basis() {
    let d = |month, day| CivilDate::new(2025, month, day).unwrap();
    for (token, expected) in [
        ("February 4, 2025", FilingDateSupport::Single(d(2, 4))),
        ("06/22/2025, 06/27/2025", FilingDateSupport::List(vec![d(6, 22), d(6, 27)])),
        ("April 30&#x2013;May 2, 2025", FilingDateSupport::InclusiveRange { start: d(4, 30), end: d(5, 2) }),
    ] {
        let xml = peak_date_source(token); let extracted = peak_date_batch(&xml);
        extracted.require_complete().unwrap();
        let admitted = admit_without_units(&extracted).unwrap(); let shown = view(&admitted);
        assert!(admitted.fact().verify_identity());
        assert_eq!(shown.value(), &FilingValueView::DateSupport(expected));
        assert_eq!(shown.raw_token(), token); assert_eq!(shown.source_sha256(), sha(xml.as_bytes()));
        assert_eq!(admitted.provenance_for_storage().address.page, "518");
        assert!(matches!(shown.source_evidence(), SourceEvidence::Reported { filing, .. } if &filing == admitted.fact().id()));
        assert_eq!(admit_without_units(&extracted).unwrap().fact().id(), admitted.fact().id());
    }
}

#[test]
fn a_reported_date_list_keeps_original_order_duplicates_and_unobserved_gaps() {
    let xml = peak_date_source("06/27/2025, 06/22/2025, 06/27/2025");
    let admitted = admit_without_units(&peak_date_batch(&xml)).unwrap(); let shown = view(&admitted);
    let FilingValueView::DateSupport(support) = shown.value() else { panic!("civil support required") };
    let a = CivilDate::new(2025, 6, 27).unwrap(); let b = CivilDate::new(2025, 6, 22).unwrap();
    assert_eq!(support, &FilingDateSupport::List(vec![a, b, a]));
    assert!(support.contains(a)); assert!(support.contains(b));
    assert!(!support.contains(CivilDate::new(2025, 6, 25).unwrap()));
    assert_eq!(shown.raw_token(), "06/27/2025, 06/22/2025, 06/27/2025");
}

#[test]
fn civil_observation_dates_do_not_invent_the_context_reporting_year() {
    let xml = peak_date_source("2022-02-04");
    let admitted = admit_without_units(&peak_date_batch(&xml)).unwrap(); let shown = view(&admitted);
    assert_eq!(shown.value(), &FilingValueView::DateSupport(FilingDateSupport::Single(CivilDate::new(2022, 2, 4).unwrap())));
    let FilingPeriod::Duration(reporting_period) = shown.key().cell.period else { panic!("reported interval required") };
    assert_eq!(reporting_period.start().to_utc().unwrap().date(), CivilDate::new(2025, 1, 1).unwrap());
}

#[test]
fn invalid_blank_absent_and_nil_dates_retain_separate_outcomes() {
    for token in ["February 29, 2025", "Spring 2025", "June 2025", ""] {
        let xml = peak_date_source(token); let batch = peak_date_batch(&xml);
        assert_eq!(admit_without_units(&batch).unwrap_err().refusal_code(), Some(270));
        assert_eq!(batch.document().facts[0].raw_lexical_token, token);
    }
    let absent = source("");
    assert_eq!(admit_without_units(&peak_date_batch(&absent)).unwrap_err().refusal_code(), Some(270));
    let nil = source(r#"<t:PeakDate contextRef="c" xsi:nil="true"/>"#);
    let shown = view(&admit_without_units(&peak_date_batch(&nil)).unwrap());
    assert!(matches!(shown.value(), FilingValueView::Nil { .. }));
    assert_eq!(shown.raw_token(), "");
}

#[test]
fn language_does_not_split_duplicate_observed_dates_into_two_usable_cells() {
    for second in ["February 4, 2025", "February 5, 2025"] {
        let xml = source(&format!(r#"<t:PeakDate contextRef="c" xml:lang="en">February 4, 2025</t:PeakDate><t:PeakDate contextRef="c" xml:lang="fr">{second}</t:PeakDate>"#));
        let batch = peak_date_batch(&xml); let (context, act, restrictions) = handoff(xml.as_bytes());
        assert_eq!(batch.cell("value").unwrap().facts().len(), 2);
        for occurrence in 0..2 {
            assert_eq!(admit_xbrl(&batch, "value", occurrence, &identity(), &context, convention(),
                &Registry::new([], []).unwrap(), &act, &restrictions, &Label::public()).unwrap_err().refusal_code(), Some(207));
        }
    }
}

#[test]
fn decoded_peak_date_support_survives_guarded_cold_filing_restoration() {
    let xml = peak_date_source("06/22/2025, 06/27/2025");
    let admitted = admit_without_units(&peak_date_batch(&xml)).unwrap(); let before = view(&admitted);
    let (_, act, _) = handoff(xml.as_bytes());
    let restored = FilingFact::restore(admitted.fact().id(), admitted.fact().world(), &archived(&admitted),
        &Registry::new([], []).unwrap(), &act, None).unwrap();
    let reader = records_common::disclosure(restored.world(), false);
    let shown = records_common::visible(restored.project(&reader.context()).unwrap()).unwrap();
    assert!(restored.verify_identity()); assert_eq!(shown, before);
}

fn station_text_batch(xml: &str) -> ExtractionBatch<'_> {
    batch_with_map(xml, false, "", |text| text
        .replace("{urn:synthetic:admission}Energy", "{urn:synthetic:admission}StationName")
        .replace("}decimalItemType", "}stringItemType")
        .replace("transform = \"decimal\"", "transform = \"text\"")
        .replace("page = \"520\"", "page = \"508\"")
        .lines().filter(|line| !line.starts_with("unit = ")).collect::<Vec<_>>().join("\n"))
}

#[test]
fn text_facts_preserve_source_spelling_and_distinguish_translations_after_restore() {
    let xml = source(r#"<t:StationName contextRef="c">  North &amp; West  </t:StationName>
<t:StationName contextRef="c" xml:lang="fr-CA">Nord &amp; Ouest</t:StationName>"#)
        .replace("<xbrli:xbrl ", "<xbrli:xbrl xml:lang=\"EN\" ");
    let batch = station_text_batch(&xml);
    let (context, act, restrictions) = handoff(xml.as_bytes());
    let empty_units = Registry::new([], []).unwrap();
    let mut cells = BTreeSet::new();
    for (n, (lang, token, text)) in [
        ("en", "  North &amp; West  ", "  North & West  "),
        ("fr-ca", "Nord &amp; Ouest", "Nord & Ouest"),
    ].into_iter().enumerate() {
        let result = admit_xbrl(&batch, "value", n, &identity(), &context, convention(),
            &empty_units, &act, &restrictions, &Label::public()).unwrap();
        let shown = view(&result);
        assert_eq!(shown.raw_token(), token);
        assert_eq!(shown.value(), &FilingValueView::Text(text.into()));
        assert!(matches!(&shown.key().cell.locator,
            FilingLocator::XbrlText { language, .. } if language == lang));
        assert!(cells.insert(shown.key().cell.clone()));
        let bytes = archived(&result);
        let fact = FilingFact::restore(result.fact().id(), &context.world, &bytes,
            &empty_units, &act, None).unwrap();
        let reader = records_common::disclosure(&context.world, false);
        assert_eq!(records_common::visible(fact.project(&reader.context()).unwrap()).unwrap(), shown);
    }
}

#[test]
fn language_case_reset_and_blank_cannot_create_a_second_text_observation() {
    for (first, second) in [(r#" xml:lang="EN""#, r#" xml:lang="en""#),
        ("", r#" xml:lang="""#)] {
        let xml = source(&format!(r#"<t:StationName contextRef="c"{first}>A</t:StationName><t:StationName contextRef="c"{second}>B</t:StationName>"#));
        let batch = station_text_batch(&xml);
        let (ctx, act, restrictions) = handoff(xml.as_bytes());
        for n in 0..2 {
            assert_eq!(admit_xbrl(&batch, "value", n, &identity(), &ctx, convention(),
                &registry(), &act, &restrictions, &Label::public()).unwrap_err().refusal_code(), Some(207));
        }
    }
    let blank = source(r#"<t:StationName contextRef="c">  </t:StationName>"#);
    assert_eq!(admit_without_units(&station_text_batch(&blank)).unwrap_err().refusal_code(), Some(270));
    let nil = source(r#"<t:StationName contextRef="c" xml:lang="fr" xsi:nil="true"/>"#);
    let a = admitted(&station_text_batch(&nil));
    let shown = view(&a);
    assert!(matches!(shown.value(), FilingValueView::Nil { .. }));
    assert!(matches!(&shown.key().cell.locator, FilingLocator::XbrlText { language, .. } if language == "fr"));
    let (_, act, _) = handoff(nil.as_bytes());
    assert!(FilingFact::restore(a.fact().id(), a.fact().world(), &archived(&a), &registry(), &act, None).is_ok());
}

#[test]
fn reporting_year_uses_source_local_date_kind_and_the_issued_support() {
    let strict = PeriodConvention::RequireTimezone;
    let fallback = PeriodConvention::FixedOffset { minutes_east_of_utc: -300,
        authority: sha(b"synthetic reporting timezone") };
    for (origin, convention, expected) in [
        (XbrlPeriod::Instant(date("2025-12-31+14:00")), strict, 2025),
        (XbrlPeriod::Instant(date("2025-12-31T23:30:00-02:00")), strict, 2025),
        (XbrlPeriod::Instant(date("2025-12-31T24:00:00Z")), strict, 2026),
        (XbrlPeriod::Instant(date("2026-01-01T00:15:00+14:00")), fallback, 2026),
        (XbrlPeriod::Instant(date("2025-12-31")), fallback, 2025),
        (XbrlPeriod::Duration { start: date("2025-10-01-03:00"), end: date("2026-01-01T00:00:00+14:00") },
            strict, 2025),
        (XbrlPeriod::Duration { start: date("2025-01-01-05:00"), end: date("2025-09-30-04:00") },
            strict, 2025),
    ] {
        let issued = filing_period(&origin, convention).unwrap();
        assert_eq!(xbrl_reporting_year(&origin, issued, convention).unwrap(), expected);
        let other = FilingPeriod::Instant(fpline_time::Instant::from_unix_seconds(0));
        assert!(xbrl_reporting_year(&origin, other, convention).is_err());
    }
}

#[test]
fn reporting_year_refuses_noncalendar_durations_in_the_source_timezone() {
    for (start, end) in [
        ("2025-01-01Z", "2025-01-01Z"),       // One reported day.
        ("2024-01-01Z", "2025-12-31Z"),       // Two calendar years.
        ("2025-04-01Z", "2025-09-30Z"),       // Six months outside calendar YTD.
        ("2025-07-01Z", "2026-06-30Z"),       // Fiscal year.
        ("2025-10-01Z", "2026-01-01T00:00:01+14:00"), // One second past quarter-end.
    ] {
        let origin = XbrlPeriod::Duration { start: date(start), end: date(end) };
        let convention = PeriodConvention::RequireTimezone;
        let issued = filing_period(&origin, convention).unwrap();
        assert!(matches!(xbrl_reporting_year(&origin, issued, convention), Err(AdmissionError::UnsupportedPeriod)));
    }
}

#[test]
fn source_trace_resolves_the_exact_xbrl_node_token_and_profile() {
    use source_trace::{SourceTrace, TraceError};
    for xml in [
        source(&energy("-00123.4500")), source(&energy(" ")), source(&energy("0.00")),
        source(r#"<t:Energy contextRef="c" unitRef="u" xsi:nil="true"/>"#),
    ] {
        let observation = observed(&batch(&xml, false, "")).unwrap();
        let fact = view(&observation);
        let pin = observation.provenance_for_storage();
        let trace = SourceTrace::open(xml.as_bytes(), pin).unwrap();
        trace.verify(&fact, pin).unwrap();
        assert!(matches!(SourceTrace::open(&xml.as_bytes()[1..], pin), Err(TraceError::NoProvenanceChain)));
        let mut wrong = pin.clone();
        wrong.mapping_sha256[0] ^= 1;
        assert_eq!(trace.verify(&fact, &wrong), Err(TraceError::SchemaDrift));
        let mut wrong = pin.clone();
        if let ExtractionCoordinate::Xbrl { locator, .. } = &mut wrong.coordinate {
            locator.byte_range.end += 1;
        }
        assert_eq!(trace.verify(&fact, &wrong), Err(TraceError::NoProvenanceChain));
        let mut wrong = pin.clone();
        if let ExtractionCoordinate::Xbrl { context, .. } = &mut wrong.coordinate {
            context.push_str("-other");
        }
        assert_eq!(trace.verify(&fact, &wrong), Err(TraceError::ReparseMismatch));
    }
    let text = source(r#"<t:StationName contextRef="c" xml:lang="fr"> </t:StationName>"#);
    let date = peak_date_source(" ");
    for (source, row) in [
        (&text, observed(&station_text_batch(&text)).unwrap()),
        (&date, observed(&peak_date_batch(&date)).unwrap()),
    ] {
        let p = row.provenance_for_storage();
        SourceTrace::open(source.as_bytes(), p).unwrap().verify(&view(&row), p).unwrap();
    }
}
