#![allow(dead_code)]
//! Synthetic admitted source-owner handoffs. These do not exercise an extractor,
//! authenticate a real issuer, or qualify a public-data known-answer gate.
use crate::common::*;
use crate::records_common::{disclosure, legal_spec, rights, visible};
use fpline_claim::*;
use fpline_time::AvailabilityTime;
use fpline_units::WorldId;
use std::collections::BTreeMap;

pub const SOURCE_BYTES: &[u8] = include_bytes!("../../../../data/fixtures/filingfact/record_source.txt");
pub const SOURCE_SHA256: &str = "562d64eb72aedac4646598c4d17c890d005a35fa0fed75770fc3fe6d2e3df166";
pub fn source() -> SourceSha256 { SourceSha256::parse_hex(SOURCE_SHA256).unwrap() }
pub fn world() -> WorldId { WorldId::parse("shp.fixture").unwrap() }
pub fn restrictions() -> SourceRestrictions {
    SourceRestrictions { label: Label::public(), rights: rights() }
}
pub fn parser(version: &str) -> FilingExtraction {
    FilingExtraction { parser: scope("synthetic-parser"), parser_version: scope(version) }
}
pub fn cell(page: &str, line: &str) -> FilingCell {
    FilingCell {
        respondent: FilingRespondent::Cid(scope("C000001")), form: FilingForm::Form2,
        period: FilingPeriod::Duration(interval(0,100)),
        locator: FilingLocator::PageLine { page: page.into(), line: line.into(), column: Some("value".into()) },
    }
}
pub fn act_spec(published: i64) -> LegalFactSpec {
    let mut act = legal_spec(&world(), published - 1, LegalStatus::Filed);
    act.kind = LegalKind::FilingAct;
    act.issuer = Issuer::Transporter(scope("C000001"));
    act.instrument = LegalInstrument {
        identity: scope(&format!("filing-{published}")), version: scope("v1"),
        locator: format!("synthetic source filing at {published}"),
    };
    act.payload = LegalPayload::clause("synthetic filing bytes".into(), source()).unwrap();
    act.refund_conditions.clear(); act.conditions.clear(); act.retroactivity = Retroactivity::None;
    act.provenance.sources.insert(source());
    act.input_restrictions = BTreeMap::from([(RecordInputId::Source(source()), restrictions())]);
    act
}
pub fn fixture(value: i128, vintage: FilingVintage, published: i64) -> (FilingFactSpec, LegalFact) {
    let act_spec = act_spec(published);
    let spec = FilingFactSpec {
        key: FilingKey { cell: cell("520", "synthetic-receipts"), vintage },
        world: world(), filing_id: act_spec.instrument.identity.clone(),
        value: FilingValue::quantity(&energy(value)).unwrap(),
        publication_time: AvailabilityTime::at(time(published)), raw_token: value.to_string(),
        source_sha256: source(), extraction: parser("v1"), confidentiality: Label::public(),
        rights: rights(), existence: Existence::ContentOnly,
    };
    (spec, LegalFact::from_admitted_act(act_spec, &Label::public()).unwrap())
}
pub fn build(spec: FilingFactSpec, act: &LegalFact) -> FilingFact {
    FilingFact::from_admitted_act(spec, act, &restrictions(), &Label::public()).unwrap()
}
pub fn make_fact(value: i128, vintage: FilingVintage, published: i64) -> FilingFact {
    let (spec, act) = fixture(value, vintage, published); build(spec, &act)
}
pub fn view(fact: &FilingFact) -> FilingFactView {
    let reader = disclosure(&world(), false);
    visible(fact.project(&reader.context()).unwrap()).unwrap()
}
pub fn amount(view: &FilingFactView) -> i128 {
    match view.value() {
        FilingValueView::Quantity { quantity, .. } => quantity.mantissa,
        other => panic!("expected quantity, got {other:?}"),
    }
}
