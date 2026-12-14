//! Physical DBF bytes → pinned schedule → guarded immutable FilingFact.
//!
//! All rows, mappings, crosswalks and issuer handoffs are synthetic. These tests
//! exercise the actual bridge without claiming official FERC qualification.
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;

use common::{scope, time};
use fpline_claim::*;
use fpline_filing::{
    admission::*, dbf::*, lexical::LexicalError,
    mapping::{MemberRole, ScheduleAddress},
};
use fpline_money::Ccy;
use fpline_time::{AvailabilityTime, CivilDate};
use fpline_units::{Registry, WorldId};
use fpline_xbrl::{decode_dbf, sha256::sha256_bytes};
use std::collections::{BTreeMap, BTreeSet};

const TABLE: &str = "synthetic_cost_serv";

fn hex(bytes: [u8; 32]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }
fn sha(bytes: &[u8]) -> SourceSha256 { SourceSha256::parse_hex(&hex(sha256_bytes(bytes))).unwrap() }
fn convention() -> PeriodConvention {
    PeriodConvention::FixedOffset { minutes_east_of_utc: 0, authority: sha(b"synthetic DBF reporting offset witness") }
}
fn identity() -> LegacyRespondentBinding {
    LegacyRespondentBinding {
        table: TABLE.into(), report_year: 2020, legacy_respondent: 286,
        // Deliberately unrelated to the numeric DBF respondent's suffix.
        respondent: FilingRespondent::Cid(scope("C001060")),
        authority: sha(b"synthetic period-scoped legacy respondent crosswalk"),
    }
}

fn table(rows: &[(u32, i32, u32, &str, &str, bool)]) -> Vec<u8> {
    // Microsoft's VFP field structure declares decimal places at byte 17:
    // https://www.vfphelp.com/help/html/465e7a94-51b7-4e0c-98f9-432864fe5bcc.htm
    // Four-place tokens require a four-place field, even when their suffix is
    // zero. Fewer lexical places are retained separately by the bridge.
    let fields = [("RESP_ID", 5u8, 0u8), ("YEAR", 4, 0), ("ROW", 4, 0), ("CURRENT", 14, 4), ("PRIOR", 14, 4)];
    let header = 33 + fields.len() * 32;
    let width = 1 + fields.iter().map(|f| usize::from(f.1)).sum::<usize>();
    let mut bytes = vec![0; header];
    bytes[0] = 3;
    bytes[4..8].copy_from_slice(&(rows.len() as u32).to_le_bytes());
    bytes[8..10].copy_from_slice(&(header as u16).to_le_bytes());
    bytes[10..12].copy_from_slice(&(width as u16).to_le_bytes());
    for (i, (name, width, decimals)) in fields.iter().enumerate() {
        let start = 32 + i * 32;
        bytes[start..start + name.len()].copy_from_slice(name.as_bytes());
        bytes[start + 11] = b'N'; bytes[start + 16] = *width; bytes[start + 17] = *decimals;
    }
    bytes[32 + fields.len() * 32] = 13;
    for &(respondent, year, row, current, prior, deleted) in rows {
        let record = format!("{}{respondent:>5}{year:>4}{row:>4}{current:>14}{prior:>14}", if deleted { '*' } else { ' ' });
        assert_eq!(record.len(), width); bytes.extend_from_slice(record.as_bytes());
    }
    bytes
}
fn money_spec(bytes: &[u8]) -> DbfScheduleSpec {
    let rules = [("current", "CURRENT", DbfColumnPeriod::CurrentYear), ("prior", "PRIOR", DbfColumnPeriod::PriorYear)]
        .into_iter().map(|(id, field, period)| DbfScheduleRule {
            id: id.into(), address: ScheduleAddress {
                form: FilingForm::Form6, page: "700".into(), line: "11".into(), column: id.into(),
            },
            row: DbfKeyValue::Integer(110), selectors: BTreeMap::new(), value_field: field.into(), period,
            unit: DbfUnitBinding { unit: "USD".into(), basis: None, currency: Some("USD".into()) },
            required: true, collected: true,
        }).collect();
    DbfScheduleSpec {
        table: TABLE.into(), first_report_year: 2020, last_report_year: 2020,
        structure_sha256: structure_sha256(&decode_dbf(bytes, None).unwrap()),
        respondent_field: "RESP_ID".into(), report_year_field: "YEAR".into(), row_field: "ROW".into(), rules,
    }
}
fn pinned(spec: DbfScheduleSpec) -> DbfScheduleMap {
    let digest = spec.sha256().unwrap(); DbfScheduleMap::from_pinned(spec, digest).unwrap()
}
fn request(bytes: &[u8]) -> DbfExtractionRequest {
    DbfExtractionRequest { table: TABLE.into(), respondent: 286, report_year: 2020,
        source_sha256: sha256_bytes(bytes), memo_sha256: None }
}
fn extracted<'a>(bytes: &'a [u8], map: &DbfScheduleMap) -> DbfExtractionBatch<'a> {
    extract_dbf(bytes, None, map, &request(bytes), DbfExtractionLimits::default()).unwrap()
}
fn batch(bytes: &[u8]) -> DbfExtractionBatch<'_> { extracted(bytes, &pinned(money_spec(bytes))) }
fn registry() -> Registry { Registry::new([common::energy(1).basis_row().clone()], []).unwrap() }

fn handoff(bytes: &[u8]) -> (FilingAdmissionContext, LegalFact, SourceRestrictions) {
    handoff_with_act(bytes, |_| {})
}
fn handoff_with_act(bytes: &[u8], change: impl FnOnce(&mut LegalFactSpec)) -> (FilingAdmissionContext, LegalFact, SourceRestrictions) {
    let world = WorldId::parse("shp.fixture").unwrap();
    let source = SourceRestrictions { label: Label::public(), rights: records_common::rights() };
    let raw = sha(bytes);
    let mut spec = records_common::legal_spec(&world, 10, LegalStatus::Filed);
    spec.kind = LegalKind::FilingAct;
    spec.instrument = LegalInstrument { identity: scope("synthetic-dbf-filing"), version: scope("v1"), locator: "synthetic DBF filing admission".into() };
    spec.issuer = Issuer::Transporter(scope("C001060"));
    spec.payload = LegalPayload::clause("synthetic DBF filing bytes".into(), raw).unwrap();
    spec.conditions.clear(); spec.refund_conditions.clear(); spec.retroactivity = Retroactivity::None;
    spec.provenance.sources.insert(raw);
    spec.input_restrictions = BTreeMap::from([(RecordInputId::Source(raw), source.clone())]);
    change(&mut spec);
    let context = FilingAdmissionContext {
        world, filing_id: spec.instrument.identity.clone(), vintage: FilingVintage::OriginallyFiled,
        publication_time: AvailabilityTime::at(time(11)), confidentiality: Label::public(),
        rights: records_common::rights(), existence: Existence::ContentOnly,
    };
    (context, LegalFact::from_admitted_act(spec, &Label::public()).unwrap(), source)
}
fn admit(batch: &DbfExtractionBatch<'_>, rule: &str) -> Result<AdmittedExtraction, AdmissionError> {
    let (context, act, source) = handoff(batch.table().raw_bytes());
    admit_dbf(batch, rule, &identity(), &context, convention(), &registry(), &act, &source, &Label::public())
}
fn view(admitted: &AdmittedExtraction) -> FilingFactView {
    let reader = records_common::disclosure(admitted.fact().world(), false);
    records_common::visible(admitted.fact().project(&reader.context()).unwrap()).unwrap()
}
fn assert_year(view: &FilingFactView, year: i32, days: i64) {
    let FilingPeriod::Duration(period) = view.key().cell.period else { panic!("annual duration required") };
    assert_eq!(period.start().to_utc().unwrap().date(), CivilDate::new(year, 1, 1).unwrap());
    assert_eq!(period.end().to_utc().unwrap().date(), CivilDate::new(year + 1, 1, 1).unwrap());
    assert_eq!(period.seconds(), days * 86_400);
}

#[test]
fn money_current_and_prior_columns_admit_exact_keys_values_and_original_coordinates() {
    let bytes = table(&[(286, 2020, 110, "-00123.4500", "98.1200", false)]);
    let extracted = batch(&bytes); extracted.require_complete().unwrap();
    let current = admit(&extracted, "current").unwrap(); let prior = admit(&extracted, "prior").unwrap();
    let current_view = view(&current); let prior_view = view(&prior);
    assert!(current.fact().verify_identity()); assert!(prior.fact().verify_identity());
    assert_ne!(current.fact().id(), prior.fact().id());
    assert_eq!(current_view.key().cell.respondent, FilingRespondent::Cid(scope("C001060")));
    assert_eq!(prior_view.key().cell.respondent, current_view.key().cell.respondent);
    assert_eq!(current_view.key().cell.form, FilingForm::Form6);
    assert_eq!(current_view.key().vintage, FilingVintage::OriginallyFiled);
    assert_eq!(current_view.key().cell.locator, FilingLocator::PageLine {
        page: "700".into(), line: "11".into(), column: Some("current".into()),
    });
    assert_eq!(prior_view.key().cell.locator, FilingLocator::PageLine {
        page: "700".into(), line: "11".into(), column: Some("prior".into()),
    });
    assert_year(&current_view, 2020, 366); assert_year(&prior_view, 2019, 365);
    assert_eq!(current_view.publication_time(), AvailabilityTime::at(time(11)));
    assert_eq!(current_view.filing_status(), LegalStatus::Filed);
    assert_eq!(current_view.source_sha256(), sha(&bytes));
    assert_eq!(current_view.raw_token(), "   -00123.4500");
    let FilingValueView::Money(current_money) = current_view.value() else { panic!("money required") };
    let FilingValueView::Money(prior_money) = prior_view.value() else { panic!("money required") };
    assert_eq!(current_money.ccy(), Ccy::Usd); assert_eq!(current_money.minor(), -12_345);
    assert_eq!(prior_money.minor(), 9_812);
    assert_eq!((current_money.wire_scale(), current_money.source_scale(), current_money.reporting_scale()), (4, 4, 4));
    assert_eq!((prior_money.wire_scale(), prior_money.source_scale(), prior_money.reporting_scale()), (4, 4, 4));
    let provenance = current.provenance_for_storage();
    assert_eq!(provenance.source_sha256, sha(&bytes));
    assert_eq!(provenance.mapping_sha256, extracted.mapping().sha256());
    assert_eq!(provenance.mapping_authority, format!("sha256:{}", hex(extracted.mapping().sha256())));
    assert_eq!(provenance.mapping_effective_on, None);
    assert_eq!(provenance.respondent_authority, Some(identity().authority));
    assert_eq!(provenance.period_convention, convention());
    assert_eq!(provenance.member_role, MemberRole::Reported);
    assert_eq!(&provenance.parser, current_view.extraction());
    let ExtractionCoordinate::Dbf { table, record_index, record_byte_range, field_index, field_name, byte_range, declared_decimal_count, memo_sha256 } = &provenance.coordinate
        else { panic!("DBF coordinates required") };
    assert_eq!(table, TABLE); assert_eq!(*record_index, 0); assert_eq!(record_byte_range, &(193..235));
    assert_eq!(*field_index, 3); assert_eq!(field_name, "CURRENT"); assert_eq!(byte_range, &(207..221));
    assert_eq!(*declared_decimal_count, 4); assert_eq!(*memo_sha256, None);
    assert_eq!(&bytes[byte_range.clone()], current_view.raw_token().as_bytes());
    let ExtractionCoordinate::Dbf { field_index, byte_range, .. } = &prior.provenance_for_storage().coordinate
        else { panic!("prior DBF coordinate required") };
    assert_eq!(*field_index, 4); assert_eq!(byte_range, &(221..235));
    assert_eq!(&bytes[byte_range.clone()], prior_view.raw_token().as_bytes());
    assert_eq!(current.require_member().unwrap_err().refusal_code(), Some(105));
}

#[test]
fn quantity_bridge_uses_the_registered_unit_and_separate_source_and_reporting_scales() {
    let bytes = table(&[(286, 2020, 110, "-00123.45", "98.12", false)]);
    let mut spec = money_spec(&bytes);
    for rule in &mut spec.rules {
        rule.address.form = FilingForm::Form2; rule.address.page = "520".into();
        rule.unit = DbfUnitBinding { unit: "Dth".into(), basis: Some("BTU-IT".into()), currency: None };
    }
    let extracted = extracted(&bytes, &pinned(spec));
    let admitted = admit(&extracted, "current").unwrap(); let shown = view(&admitted);
    let FilingValueView::Quantity { quantity, unit, .. } = shown.value() else { panic!("quantity required") };
    assert_eq!(quantity.mantissa, -12_345);
    assert_eq!((quantity.scale, quantity.source_scale, quantity.reporting_scale), (2, 2, 4));
    assert_eq!(unit, "Dth"); assert_eq!(shown.key().cell.form, FilingForm::Form2);
    let (context, act, source) = handoff(&bytes);
    let empty = Registry::new([], []).unwrap();
    assert_eq!(admit_dbf(&extracted, "current", &identity(), &context, convention(), &empty, &act, &source, &Label::public())
        .unwrap_err().refusal_code(), Some(184));
}

#[test]
fn money_preserves_shorter_lexical_precision_with_each_valid_descriptor() {
    for declared in [2, 4] {
        let mut bytes = table(&[(286, 2020, 110, "-00123.45", "98.12", false)]);
        bytes[32 + 3 * 32 + 17] = declared;
        let extracted = batch(&bytes);
        let admitted = admit(&extracted, "current").unwrap();
        let shown = view(&admitted);
        let FilingValueView::Money(money) = shown.value() else { panic!("money required") };
        assert_eq!(money.minor(), -12_345);
        assert_eq!((money.wire_scale(), money.source_scale(), money.reporting_scale()), (2, 2, declared));
        assert_eq!(shown.raw_token(), "     -00123.45");
        let ExtractionCoordinate::Dbf { declared_decimal_count, byte_range, .. } = &admitted.provenance_for_storage().coordinate
            else { panic!("DBF coordinate required") };
        assert_eq!(*declared_decimal_count, declared);
        assert_eq!(&bytes[byte_range.clone()], shown.raw_token().as_bytes());
    }
}

#[test]
fn legacy_crosswalk_must_bind_the_actual_table_reporting_year_and_respondent() {
    let bytes = table(&[(286, 2020, 110, "7.00", "1.00", false)]);
    let extracted = batch(&bytes); let (context, act, source) = handoff(&bytes);
    for which in 0..3 {
        let mut binding = identity();
        match which { 0 => binding.table = "another_table".into(), 1 => binding.report_year = 2019, _ => binding.legacy_respondent = 285 }
        assert!(matches!(admit_dbf(&extracted, "current", &binding, &context, convention(), &registry(), &act, &source, &Label::public()),
            Err(AdmissionError::IdentityMismatch)));
    }
}

#[test]
fn changed_source_or_mapping_pin_cannot_produce_an_admissible_batch() {
    let bytes = table(&[(286, 2020, 110, "7.00", "1.00", false)]);
    let map = pinned(money_spec(&bytes)); let original = request(&bytes);
    let changed = table(&[(286, 2020, 110, "8.00", "1.00", false)]);
    assert_eq!(extract_dbf(&changed, None, &map, &original, DbfExtractionLimits::default()).unwrap_err().refusal_code(), Some(247));
    let mut drifted = bytes.clone(); drifted[32 + 3 * 32] = b'X';
    assert_eq!(extract_dbf(&drifted, None, &map, &request(&drifted), DbfExtractionLimits::default()).unwrap_err().refusal_code(), Some(242));
    let mut changed_spec = map.spec().clone(); changed_spec.rules[0].address.line = "12".into();
    assert_eq!(DbfScheduleMap::from_pinned(changed_spec, map.sha256()).unwrap_err().refusal_code(), Some(242));
}

#[test]
fn admitted_act_must_bind_the_original_source_instrument_and_publication() {
    let bytes = table(&[(286, 2020, 110, "7.00", "1.00", false)]);
    let extracted = batch(&bytes); let (context, act, source) = handoff(&bytes);
    let other_act = handoff(b"different acquisition bytes").1;
    for which in 0..3 {
        let mut changed = context.clone();
        if which == 0 { changed.filing_id = scope("different-filing"); }
        if which == 1 { changed.publication_time = AvailabilityTime::at(time(12)); }
        assert!(matches!(admit_dbf(&extracted, "current", &identity(), &changed, convention(), &registry(),
            if which == 2 { &other_act } else { &act }, &source, &Label::public()), Err(AdmissionError::Record(_))));
    }
}

#[test]
fn duplicate_or_deleted_only_rows_cannot_be_admitted_as_a_selected_fact() {
    for other in ["7.00", "8.00"] {
        let bytes = table(&[(286, 2020, 110, "7.00", "1.00", false), (286, 2020, 110, other, "1.00", false)]);
        let extracted = batch(&bytes);
        assert_eq!(extracted.cell("current").unwrap().observations().len(), 2);
        assert_eq!(admit(&extracted, "current").unwrap_err().refusal_code(), Some(207));
    }
    let bytes = table(&[(286, 2020, 110, "7.00", "1.00", true)]); let extracted = batch(&bytes);
    assert!(extracted.cell("current").unwrap().observations()[0].deleted());
    assert_eq!(admit(&extracted, "current").unwrap_err().refusal_code(), Some(270));
}

#[test]
fn blank_absent_and_unasked_cells_refuse_while_exact_zero_is_a_reported_value() {
    for current in ["", "0.00"] {
        let bytes = table(&[(286, 2020, 110, current, "1.00", false)]); let extracted = batch(&bytes);
        if current.is_empty() {
            assert_eq!(admit(&extracted, "current").unwrap_err().refusal_code(), Some(270));
        } else {
            let shown = view(&admit(&extracted, "current").unwrap());
            let FilingValueView::Money(money) = shown.value() else { panic!("reported zero money required") };
            assert_eq!(money.minor(), 0); assert_eq!(shown.raw_token().trim(), "0.00");
        }
    }
    let empty = table(&[]);
    assert_eq!(admit(&batch(&empty), "current").unwrap_err().refusal_code(), Some(270));
    let bytes = table(&[(286, 2020, 110, "7.00", "1.00", false)]);
    let mut spec = money_spec(&bytes); spec.rules[0].required = false; spec.rules[0].collected = false;
    assert_eq!(admit(&extracted(&bytes, &pinned(spec)), "current").unwrap_err().refusal_code(), Some(250));
}

#[test]
fn monetary_fractional_cents_never_round_at_admission() {
    let bytes = table(&[(286, 2020, 110, "12.345", "1.00", false)]);
    assert!(matches!(admit(&batch(&bytes), "current"), Err(AdmissionError::Lexical(LexicalError::FractionalMinorUnit))));
}

fn observe(batch: &DbfExtractionBatch<'_>, rule: &str) -> Result<AdmittedExtraction, AdmissionError> {
    let (context, act, source) = handoff(batch.table().raw_bytes());
    admit_dbf_observation(batch, rule, &identity(), &context, convention(), &registry(), &act, &source, &Label::public())
}

#[test]
fn dbf_blank_observation_preserves_padded_field_without_becoming_a_complete_schedule() {
    let bytes = table(&[(286, 2020, 110, "", "0.00", false)]); let extracted = batch(&bytes);
    let blank = observe(&extracted, "current").unwrap(); let shown = view(&blank);
    assert_eq!(shown.value(), &FilingValueView::Nil { reason: scope(DBF_BLANK_REASON) });
    assert_eq!(shown.raw_token(), "              ");
    assert_eq!(shown.source_sha256(), sha(&bytes)); assert_year(&shown, 2020, 366);
    assert!(blank.fact().verify_identity());
    let ExtractionCoordinate::Dbf { byte_range, record_index, field_name, .. } = &blank.provenance_for_storage().coordinate else { panic!("DBF locator") };
    assert_eq!(*record_index, 0); assert_eq!(field_name, "CURRENT");
    assert_eq!(&bytes[byte_range.clone()], shown.raw_token().as_bytes());
    assert_eq!(extracted.require_complete().unwrap_err().refusal_code(), Some(270));
    assert_eq!(extracted.cell("current").unwrap().require_usable().unwrap_err().refusal_code(), Some(270));
    assert_eq!(admit(&extracted, "current").unwrap_err().refusal_code(), Some(270));
    assert_eq!(blank.fact().id(), observe(&batch(&bytes), "current").unwrap().fact().id());
    let zero = observe(&extracted, "prior").unwrap(); let zero_view = view(&zero);
    let FilingValueView::Money(money) = zero_view.value() else { panic!("reported zero money") };
    assert_eq!(money.minor(), 0);
    assert_eq!(zero.fact().id(), admit(&extracted, "prior").unwrap().fact().id());
    let (_, act, _) = handoff(&bytes);
    let reader = records_common::disclosure(blank.fact().world(), false);
    let archive = records_common::visible(blank.fact().project_archive(&reader.context()).unwrap()).unwrap();
    let restored = FilingFact::restore(blank.fact().id(), blank.fact().world(), archive.body(), &registry(), &act, None).unwrap();
    let restored_view = records_common::visible(restored.project(&reader.context()).unwrap()).unwrap();
    assert_eq!(restored_view.value(), shown.value()); assert_eq!(restored_view.raw_token(), shown.raw_token());
}

#[test]
fn dbf_observation_cannot_invent_an_absent_deleted_unasked_or_conflicted_blank() {
    for rows in [vec![], vec![(286, 2020, 110, "", "1.00", true)]] {
        let bytes = table(&rows);
        assert_eq!(observe(&batch(&bytes), "current").unwrap_err().refusal_code(), Some(270));
    }
    for second in ["", "7.00"] {
        let bytes = table(&[(286, 2020, 110, "", "1.00", false), (286, 2020, 110, second, "1.00", false)]);
        assert_eq!(observe(&batch(&bytes), "current").unwrap_err().refusal_code(), Some(207));
    }
    let bytes = table(&[(286, 2020, 110, "", "1.00", false)]);
    let mut spec = money_spec(&bytes); spec.rules[0].required = false; spec.rules[0].collected = false;
    assert_eq!(observe(&extracted(&bytes, &pinned(spec)), "current").unwrap_err().refusal_code(), Some(250));
    let bytes = table(&[(286, 2020, 110, "", "1.00", true), (286, 2020, 110, "", "1.00", false)]);
    let blank = observe(&batch(&bytes), "current").unwrap();
    let ExtractionCoordinate::Dbf { record_index, .. } = &blank.provenance_for_storage().coordinate else { panic!("DBF locator") };
    assert_eq!(*record_index, 1);
}

#[test]
fn dbf_observation_preserves_source_guards_and_checked_money_admission() {
    let bytes = table(&[(286, 2020, 110, "", "1.00", false)]); let extracted = batch(&bytes);
    let (context, act, source) = handoff(&bytes);
    let other_act = handoff(b"unrelated source").1;
    assert!(admit_dbf_observation(&extracted, "current", &identity(), &context, convention(),
        &registry(), &other_act, &source, &Label::public()).is_err());
    let internal = Label::new([Restriction::Internal]).unwrap();
    let blank = admit_dbf_observation(&extracted, "current", &identity(), &context, convention(),
        &registry(), &act, &source, &internal).unwrap();
    let public_reader = records_common::disclosure(blank.fact().world(), false);
    assert!(!matches!(blank.fact().project(&public_reader.context()).unwrap(), Projected::Visible(_)));
    let reader = records_common::disclosure(blank.fact().world(), true);
    let shown = records_common::visible(blank.fact().project(&reader.context()).unwrap()).unwrap();
    assert_eq!(shown.value(), &FilingValueView::Nil { reason: scope(DBF_BLANK_REASON) });
    let fractional = table(&[(286, 2020, 110, "12.345", "1.00", false)]);
    assert!(matches!(observe(&batch(&fractional), "current"), Err(AdmissionError::Lexical(LexicalError::FractionalMinorUnit))));
}

#[test]
fn dbf_blank_reextraction_keeps_source_and_predecessor_under_a_changed_mapping() {
    let bytes = table(&[(286, 2020, 110, "", "1.00", false)]);
    let first = observe(&batch(&bytes), "current").unwrap();
    let mut spec = money_spec(&bytes); spec.rules[0].required = false;
    let changed = extracted(&bytes, &pinned(spec)); let (context, act, source) = handoff(&bytes);
    let next = reextract_dbf_observation(first.fact(), &changed, "current", &identity(), &context,
        convention(), &registry(), &act, &source, &Label::public()).unwrap();
    let shown = view(&next);
    assert_ne!(first.fact().id(), next.fact().id());
    assert_eq!(shown.supersedes_extraction(), Some(first.fact().id()));
    assert_eq!(shown.value(), view(&first).value());
    assert_eq!(shown.raw_token(), view(&first).raw_token());
    let replacement = table(&[(286, 2020, 110, "0.00", "1.00", false)]);
    let changed = batch(&replacement); let (context, act, source) = handoff(&replacement);
    assert_eq!(reextract_dbf_observation(first.fact(), &changed, "current", &identity(), &context,
        convention(), &registry(), &act, &source, &Label::public()).unwrap_err().refusal_code(), Some(108));
}

#[test]
fn source_and_sender_restrictions_survive_the_actual_dbf_bridge() {
    let bytes = table(&[(286, 2020, 110, "7.00", "1.00", false)]); let extracted = batch(&bytes);
    for restrict_sender in [false, true] {
        let (context, act, mut source) = handoff(&bytes);
        let internal = Label::new([Restriction::Internal]).unwrap();
        let sender = if restrict_sender { internal.clone() } else { source.label = internal; Label::public() };
        let admitted = admit_dbf(&extracted, "current", &identity(), &context, convention(), &registry(), &act, &source, &sender).unwrap();
        let public_reader = records_common::disclosure(admitted.fact().world(), false);
        assert!(!matches!(admitted.fact().project(&public_reader.context()).unwrap(), Projected::Visible(_)));
        let internal_reader = records_common::disclosure(admitted.fact().world(), true);
        let shown = records_common::visible(admitted.fact().project(&internal_reader.context()).unwrap()).unwrap();
        let FilingValueView::Money(money) = shown.value() else { panic!("internal money view required") };
        assert_eq!(money.minor(), 700);
    }
}

#[test]
fn identical_reparse_keeps_identity_and_crosswalk_authority_is_bound() {
    let bytes = table(&[(286, 2020, 110, "7.00", "1.00", false)]);
    let a = admit(&batch(&bytes), "current").unwrap(); let b = admit(&batch(&bytes), "current").unwrap();
    assert_eq!(a.fact().id(), b.fact().id()); assert_eq!(a.provenance_for_storage(), b.provenance_for_storage());
    let extracted = batch(&bytes); let (context, act, source) = handoff(&bytes);
    let mut binding = identity(); binding.authority = sha(b"another reviewed crosswalk witness");
    let changed = admit_dbf(&extracted, "current", &binding, &context, convention(), &registry(), &act, &source, &Label::public()).unwrap();
    assert_ne!(a.fact().id(), changed.fact().id());
    assert_eq!(view(&a).key(), view(&changed).key());
    assert_ne!(view(&a).extraction(), view(&changed).extraction());
}

fn corrected_spec(bytes: &[u8]) -> DbfScheduleSpec {
    let mut spec = money_spec(bytes);
    // A DBF field has no source unit tag. Correcting its pinned interpretation
    // changes the typed value while the field bytes and output cell stay fixed.
    spec.rules[0].unit = DbfUnitBinding { unit: "Dth".into(), basis: Some("BTU-IT".into()), currency: None };
    spec
}
fn corrected_batch(bytes: &[u8]) -> DbfExtractionBatch<'_> {
    extracted(bytes, &pinned(corrected_spec(bytes)))
}
fn archived(admitted: &AdmittedExtraction) -> Vec<u8> {
    let reader = records_common::disclosure(admitted.fact().world(), false);
    records_common::visible(admitted.fact().project_archive(&reader.context()).unwrap()).unwrap().body().to_vec()
}
fn licensed_reader(world: &WorldId, source: SourceRights) -> records_common::Disclosure {
    let mut reader = records_common::disclosure(world, false);
    let grant = RightsGrant {
        id: scope("dbf-reextraction-source-grant"), source, world: world.clone(),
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
fn corrected_dbf_map_links_a_new_typed_interpretation_without_changing_source_bytes() {
    let bytes = table(&[(286, 2020, 110, "-00123.4500", "98.1200", false)]);
    let previous = admit(&batch(&bytes), "current").unwrap(); let before = view(&previous); let saved = archived(&previous);
    let corrected = corrected_batch(&bytes); let (context, act, source) = handoff(&bytes);
    let run = || reextract_dbf(previous.fact(), &corrected, "current", &identity(), &context,
        convention(), &registry(), &act, &source, &Label::public()).unwrap();
    let next = run(); let shown = view(&next);
    assert!(next.fact().verify_identity()); assert_ne!(next.fact().id(), previous.fact().id());
    assert_eq!(shown.supersedes_extraction(), Some(previous.fact().id()));
    assert_eq!(shown.key(), before.key()); assert_eq!(shown.filing_act(), before.filing_act());
    assert_eq!(shown.publication_time(), before.publication_time());
    assert_eq!(shown.key().vintage, FilingVintage::OriginallyFiled);
    assert_eq!(shown.source_sha256(), sha(&bytes));
    assert_eq!(shown.raw_token(), format!("{:>14}", "-00123.4500"));
    assert_eq!(shown.raw_token(), before.raw_token()); assert_ne!(shown.value(), before.value());
    let FilingValueView::Money(original) = before.value() else { panic!("original monetary interpretation required") };
    assert_eq!(original.minor(), -12_345);
    let FilingValueView::Quantity { quantity, unit, .. } = shown.value() else { panic!("corrected quantity required") };
    assert_eq!(unit, "Dth"); assert_eq!(quantity.basis, "BTU-IT");
    assert_eq!((quantity.mantissa, quantity.scale, quantity.source_scale, quantity.reporting_scale), (-1_234_500, 4, 4, 4));
    assert_eq!(next.provenance_for_storage().coordinate, previous.provenance_for_storage().coordinate);
    assert_eq!(next.provenance_for_storage().mapping_sha256, corrected.mapping().sha256());
    assert_ne!(shown.extraction(), before.extraction());
    assert_eq!(run().fact().id(), next.fact().id());
    assert_eq!(view(&previous), before); assert_eq!(archived(&previous), saved);
}

#[test]
fn dbf_correction_requires_a_changed_parser_and_cannot_substitute_another_field_token() {
    let bytes = table(&[(286, 2020, 110, "7.00", "9.00", false)]);
    let original = batch(&bytes); let previous = admit(&original, "current").unwrap();
    let (context, act, source) = handoff(&bytes);
    assert_eq!(reextract_dbf(previous.fact(), &original, "current", &identity(), &context,
        convention(), &registry(), &act, &source, &Label::public()).unwrap_err().refusal_code(), Some(108));
    let corrected = corrected_batch(&bytes);
    assert_eq!(reextract_dbf(previous.fact(), &corrected, "current", &identity(), &context,
        convention(), &Registry::new([], []).unwrap(), &act, &source, &Label::public()).unwrap_err().refusal_code(), Some(184));
    let mut moved = corrected_spec(&bytes); moved.rules.truncate(1); moved.rules[0].value_field = "PRIOR".into();
    let moved = extracted(&bytes, &pinned(moved));
    assert_eq!(reextract_dbf(previous.fact(), &moved, "current", &identity(), &context,
        convention(), &registry(), &act, &source, &Label::public()).unwrap_err().refusal_code(), Some(108));
}

#[test]
fn dbf_reextraction_refuses_changed_source_key_period_vintage_publication_act_and_world() {
    let bytes = table(&[(286, 2020, 110, "7.00", "9.00", false)]);
    let previous = admit(&batch(&bytes), "current").unwrap(); let saved = archived(&previous);
    let corrected = corrected_batch(&bytes); let (context, act, source) = handoff(&bytes);
    let other_act = handoff_with_act(&bytes, |spec| spec.instrument.locator = "another DBF issuer-act record".into()).1;
    for change in 0..7 {
        let mut changed = context.clone(); let mut respondent = identity();
        match change {
            0 => respondent.respondent = FilingRespondent::Cid(scope("C009999")),
            1 => changed.vintage = FilingVintage::Amended(1),
            2 => changed.vintage = FilingVintage::Resubmitted(1),
            3 => changed.publication_time = AvailabilityTime::at(time(12)),
            4 => changed.filing_id = scope("another-dbf-filing"),
            5 => {},
            _ => changed.world = WorldId::parse("shp.other").unwrap(),
        }
        let result = reextract_dbf(previous.fact(), &corrected, "current", &respondent, &changed,
            convention(), &registry(), if change == 5 { &other_act } else { &act }, &source, &Label::public());
        assert_eq!(result.unwrap_err().refusal_code(), Some(if change == 6 { 305 } else { 108 }), "change {change}");
    }
    for change in 0..3 {
        let mut moved = corrected_spec(&bytes);
        match change {
            0 => moved.rules[0].address.line = "12".into(),
            1 => for rule in &mut moved.rules { rule.address.form = FilingForm::Form2; },
            _ => moved.rules[0].period = DbfColumnPeriod::PriorYear,
        }
        let moved = extracted(&bytes, &pinned(moved));
        assert_eq!(reextract_dbf(previous.fact(), &moved, "current", &identity(), &context,
            convention(), &registry(), &act, &source, &Label::public()).unwrap_err().refusal_code(), Some(108));
    }
    let changed_bytes = table(&[(286, 2020, 110, "8.00", "9.00", false)]);
    let changed = corrected_batch(&changed_bytes);
    assert_eq!(reextract_dbf(previous.fact(), &changed, "current", &identity(), &context,
        convention(), &registry(), &act, &source, &Label::public()).unwrap_err().refusal_code(), Some(108));
    assert_eq!(archived(&previous), saved);
}

#[test]
fn dbf_reextraction_keeps_duplicate_source_rows_conflicted() {
    let bytes = table(&[(286, 2020, 110, "7.00", "9.00", false)]);
    let previous = admit(&batch(&bytes), "current").unwrap();
    for other in ["7.00", "8.00"] {
        let duplicate = table(&[(286, 2020, 110, "7.00", "9.00", false), (286, 2020, 110, other, "9.00", false)]);
        let corrected = corrected_batch(&duplicate); let (context, act, source) = handoff(&duplicate);
        assert_eq!(reextract_dbf(previous.fact(), &corrected, "current", &identity(), &context,
            convention(), &registry(), &act, &source, &Label::public()).unwrap_err().refusal_code(), Some(207));
    }
}

#[test]
fn dbf_reextraction_keeps_previous_confidentiality_despite_weaker_new_inputs() {
    let bytes = table(&[(286, 2020, 110, "7.00", "9.00", false)]);
    let original = batch(&bytes); let corrected = corrected_batch(&bytes); let (context, act, source) = handoff(&bytes);
    for origin in 0..3 {
        let mut old_context = context.clone(); let mut old_source = source.clone(); let mut sender = Label::public();
        let internal = Label::new([Restriction::Internal]).unwrap();
        match origin { 0 => old_context.confidentiality = internal, 1 => old_source.label = internal, _ => sender = internal }
        let previous = admit_dbf(&original, "current", &identity(), &old_context, convention(), &registry(), &act, &old_source, &sender).unwrap();
        let next = reextract_dbf(previous.fact(), &corrected, "current", &identity(), &context,
            convention(), &registry(), &act, &source, &Label::public()).unwrap();
        let denied = records_common::disclosure(next.fact().world(), false);
        assert_eq!(previous.fact().project(&denied.context()).unwrap(), Projected::NotFound);
        assert_eq!(next.fact().project(&denied.context()).unwrap(), Projected::NotFound);
        let allowed = records_common::disclosure(next.fact().world(), true);
        let shown = records_common::visible(next.fact().project(&allowed.context()).unwrap()).unwrap();
        assert_eq!(shown.supersedes_extraction(), Some(previous.fact().id()));
        assert_eq!(shown.raw_token(), format!("{:>14}", "7.00"));
    }
}

#[test]
fn dbf_reextraction_retains_previous_rights_and_rechecks_current_authorization() {
    let bytes = table(&[(286, 2020, 110, "7.00", "9.00", false)]);
    let original = batch(&bytes); let corrected = corrected_batch(&bytes); let (context, act, source) = handoff(&bytes);
    let licensed = SourceRights { source: common::digest("licensed DBF source"), terms: common::digest("DBF source terms") };
    for origin in 0..2 {
        let mut old_context = context.clone(); let mut old_source = source.clone();
        let rights = RightsManifest::new([licensed]).unwrap();
        if origin == 0 { old_context.rights = rights; } else { old_source.rights = rights; }
        let previous = admit_dbf(&original, "current", &identity(), &old_context, convention(), &registry(), &act, &old_source, &Label::public()).unwrap();
        let next = reextract_dbf(previous.fact(), &corrected, "current", &identity(), &context,
            convention(), &registry(), &act, &source, &Label::public()).unwrap();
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

#[test]
fn source_trace_resolves_the_physical_dbf_field_and_precision() {
    use fpline_filing::admission::source_trace::{SourceTrace, TraceError};
    let bytes = table(&[(286, 2020, 110, "-00123.4500", "98.1200", false)]);
    let rows = batch(&bytes);
    for column in ["current", "prior"] {
        let admitted = admit(&rows, column).unwrap();
        let shown = view(&admitted);
        let p = admitted.provenance_for_storage();
        let trace = SourceTrace::open(&bytes, p).unwrap();
        trace.verify(&shown, p).unwrap();
        let mut wrong = p.clone();
        if let ExtractionCoordinate::Dbf { declared_decimal_count, .. } = &mut wrong.coordinate {
            *declared_decimal_count += 1;
        }
        assert_eq!(trace.verify(&shown, &wrong), Err(TraceError::ReparseMismatch));
        let mut wrong = p.clone();
        if let ExtractionCoordinate::Dbf { record_index, .. } = &mut wrong.coordinate {
            *record_index += 1;
        }
        assert_eq!(trace.verify(&shown, &wrong), Err(TraceError::NoProvenanceChain));
    }
}
