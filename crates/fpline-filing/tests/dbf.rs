//! Synthetic physical DBF records. No official row/oracle qualification is claimed.
use fpline_claim::FilingForm;
use fpline_filing::{dbf::*, mapping::ScheduleAddress};
use fpline_xbrl::{decode_dbf, sha256::sha256_bytes};
use std::collections::BTreeMap;

fn table(rows: &[(u32, i32, u32, &str, &str, bool)]) -> Vec<u8> {
    let fields = [("RESP_ID", 5u8, 0u8), ("YEAR", 4, 0), ("ROW", 4, 0), ("CURRENT", 14, 2), ("PRIOR", 14, 2)];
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
fn spec(bytes: &[u8]) -> DbfScheduleSpec {
    let rules = [("current", "CURRENT", DbfColumnPeriod::CurrentYear), ("prior", "PRIOR", DbfColumnPeriod::PriorYear)]
        .into_iter().map(|(id, field, period)| DbfScheduleRule {
            id: id.into(), address: ScheduleAddress { form: FilingForm::Form6, page: "700".into(), line: "11".into(), column: id.into() },
            row: DbfKeyValue::Integer(110), selectors: BTreeMap::new(), value_field: field.into(), period,
            unit: DbfUnitBinding { unit: "bbl".into(), basis: Some("BASE-fixture-liquid".into()), currency: None },
            required: true, collected: true,
        }).collect();
    DbfScheduleSpec { table: "synthetic_cost_serv".into(), first_report_year: 2020, last_report_year: 2020,
        structure_sha256: structure_sha256(&decode_dbf(bytes, None).unwrap()),
        respondent_field: "RESP_ID".into(), report_year_field: "YEAR".into(), row_field: "ROW".into(), rules }
}
fn mapping(bytes: &[u8]) -> DbfScheduleMap {
    let s = spec(bytes); let sha = s.sha256().unwrap(); DbfScheduleMap::from_pinned(s, sha).unwrap()
}
fn request(bytes: &[u8]) -> DbfExtractionRequest {
    DbfExtractionRequest { table: "synthetic_cost_serv".into(), respondent: 286, report_year: 2020,
        source_sha256: sha256_bytes(bytes), memo_sha256: None }
}
fn extract(bytes: &[u8]) -> DbfExtractionBatch<'_> {
    extract_dbf(bytes, None, &mapping(bytes), &request(bytes), DbfExtractionLimits::default()).unwrap()
}

#[test]
fn current_and_prior_bind_their_own_columns_periods_and_raw_offsets() {
    let mut bytes = table(&[(286, 2020, 110, "-00123.4500", "98.12", false)]);
    // VFP descriptor byte 17 declares the field's decimal places. This token
    // needs four; a two-place descriptor would make the fixture malformed.
    bytes[32 + 3 * 32 + 17] = 4;
    let batch = extract(&bytes); batch.require_complete().unwrap();
    let current = batch.cell("current").unwrap(); let prior = batch.cell("prior").unwrap();
    assert_eq!(current.reporting_year(), 2020); assert_eq!(prior.reporting_year(), 2019);
    let a = current.require_usable().unwrap(); let b = prior.require_usable().unwrap();
    assert_eq!(a.value().unwrap().mantissa, -1_234_500); assert_eq!(a.value().unwrap().scale, 4);
    assert_eq!(a.declared_decimal_count(), 4);
    assert_eq!(b.declared_decimal_count(), 2);
    assert_eq!(b.value().unwrap().mantissa, 9812);
    assert_ne!(a.field_index(), b.field_index()); assert_ne!(a.byte_range(), b.byte_range());
    assert_eq!(&bytes[a.byte_range().clone()], a.raw_token());
    assert_eq!(std::str::from_utf8(a.raw_token()).unwrap(), "   -00123.4500");
}

#[test]
fn lexical_scale_does_not_replace_the_field_decimal_count() {
    let mut bytes = table(&[(286, 2020, 110, "-00123.45", "98.12", false)]);
    bytes[32 + 3 * 32 + 17] = 4;
    let batch = extract(&bytes);
    let current = batch.cell("current").unwrap().require_usable().unwrap();
    assert_eq!(current.value().unwrap().mantissa, -12_345);
    assert_eq!(current.value().unwrap().scale, 2);
    assert_eq!(current.value().unwrap().source_scale, 2);
    assert_eq!(current.declared_decimal_count(), 4);
    assert_eq!(&bytes[current.byte_range().clone()], current.raw_token());
    assert_eq!(std::str::from_utf8(current.raw_token()).unwrap(), "     -00123.45");
}

#[test]
fn an_excess_decimal_token_refuses_before_schedule_extraction() {
    let valid = table(&[(286, 2020, 110, "-00123.45", "98.12", false)]);
    let map = mapping(&valid);
    for token in ["-00123.4500", "-00123.4567"] {
        let bytes = table(&[(286, 2020, 110, token, "98.12", false)]);
        let error = extract_dbf(&bytes, None, &map, &request(&bytes), DbfExtractionLimits::default()).unwrap_err();
        let DbfExtractionError::Decode(error) = error else { panic!("physical DBF refusal required") };
        assert_eq!(error.file, fpline_xbrl::InputFile::Dbf);
        assert_eq!(error.offset, 207);
        assert!(matches!(error.kind, fpline_xbrl::DecodeErrorKind::InvalidValue(_)));
    }
}

#[test]
fn respondent_year_row_and_unmapped_census_are_not_guessed() {
    let bytes = table(&[(285, 2020, 110, "111", "1", false), (286, 2019, 110, "222", "2", false),
        (286, 2020, 109, "333", "3", false), (286, 2020, 110, "444", "4", false)]);
    let batch = extract(&bytes);
    assert_eq!(batch.cell("current").unwrap().require_usable().unwrap().value().unwrap().mantissa, 444);
    assert_eq!(batch.unmatched_records(), &[2]);
}

#[test]
fn absent_blank_zero_and_unasked_have_distinct_results() {
    let bytes = table(&[(286, 2020, 110, "", "0.00", false)]);
    let batch = extract(&bytes);
    assert_eq!(batch.cell("current").unwrap().status(), DbfCellStatus::Blank);
    assert_eq!(batch.cell("prior").unwrap().status(), DbfCellStatus::Present);
    assert_eq!(batch.cell("prior").unwrap().require_usable().unwrap().value().unwrap().mantissa, 0);
    assert_eq!(batch.require_complete().unwrap_err().refusal_code(), Some(270));
    let empty = table(&[]); let absent = extract(&empty);
    assert_eq!(absent.cell("current").unwrap().status(), DbfCellStatus::Absent);
    let mut s = spec(&bytes); s.rules[0].collected = false; s.rules[0].required = false;
    let sha = s.sha256().unwrap(); let map = DbfScheduleMap::from_pinned(s, sha).unwrap();
    let unasked = extract_dbf(&bytes, None, &map, &request(&bytes), DbfExtractionLimits::default()).unwrap();
    let cell = unasked.cell("current").unwrap();
    assert_eq!(cell.status(), DbfCellStatus::NotCollected); assert!(cell.observations().is_empty());
    assert_eq!(cell.require_usable().unwrap_err().refusal_code(), Some(250));
}

#[test]
fn all_duplicates_remain_at_their_original_locators_and_refuse_use() {
    for other in ["7", "8"] {
        let bytes = table(&[(286, 2020, 110, "7", "1", false), (286, 2020, 110, other, "1", false)]);
        let batch = extract(&bytes); let cell = batch.cell("current").unwrap();
        assert_eq!(cell.status(), DbfCellStatus::Conflicted); assert_eq!(cell.observations().len(), 2);
        assert_ne!(cell.observations()[0].byte_range(), cell.observations()[1].byte_range());
        assert_eq!(cell.require_usable().unwrap_err().refusal_code(), Some(207));
    }
}

#[test]
fn deleted_rows_are_retained_and_cannot_win_over_live_rows() {
    let bytes = table(&[(286, 2020, 110, "999", "99", true), (286, 2020, 110, "7", "1", false)]);
    let batch = extract(&bytes); let cell = batch.cell("current").unwrap();
    assert_eq!(cell.observations().len(), 2); assert!(cell.observations()[0].deleted());
    assert_eq!(cell.require_usable().unwrap().record_index(), 1);
    assert_eq!(cell.require_usable().unwrap().value().unwrap().mantissa, 7);
    let bytes = table(&[(286, 2020, 110, "999", "99", true)]);
    let batch = extract(&bytes);
    assert_eq!(batch.cell("current").unwrap().status(), DbfCellStatus::Absent);
    assert_eq!(batch.cell("current").unwrap().observations().len(), 1);
}

#[test]
fn changed_raw_bytes_or_memo_pair_refuse_before_mapping() {
    let bytes = table(&[(286, 2020, 110, "7", "1", false)]);
    let mut req = request(&bytes); req.source_sha256[0] ^= 1;
    assert_eq!(extract_dbf(&bytes, None, &mapping(&bytes), &req, DbfExtractionLimits::default()).unwrap_err().refusal_code(), Some(247));
    let mut req = request(&bytes); req.memo_sha256 = Some([1; 32]);
    assert!(matches!(extract_dbf(&bytes, None, &mapping(&bytes), &req, DbfExtractionLimits::default()), Err(DbfExtractionError::SourceMismatch)));
}

#[test]
fn changed_mapping_and_structural_rename_refuse_242() {
    let bytes = table(&[(286, 2020, 110, "7", "1", false)]);
    let map = mapping(&bytes); let mut s = spec(&bytes); let pin = s.sha256().unwrap();
    s.rules[0].address.line = "12".into();
    assert_eq!(DbfScheduleMap::from_pinned(s, pin).unwrap_err().refusal_code(), Some(242));
    let mut changed = bytes.clone(); changed[32 + 3 * 32] = b'X';
    assert_eq!(extract_dbf(&changed, None, &map, &request(&changed), DbfExtractionLimits::default()).unwrap_err().refusal_code(), Some(242));
}

#[test]
fn structure_pin_is_independent_of_values_count_and_update_date() {
    let a = table(&[(286, 2020, 110, "7", "1", false)]);
    let mut b = table(&[(286, 2020, 110, "99", "2", false), (286, 2020, 109, "5", "3", false)]);
    b[1..4].copy_from_slice(&[126, 12, 1]);
    assert_eq!(structure_sha256(&decode_dbf(&a, None).unwrap()), structure_sha256(&decode_dbf(&b, None).unwrap()));
    assert_ne!(sha256_bytes(&a), sha256_bytes(&b));
    let batch = extract_dbf(&b, None, &mapping(&a), &request(&b), DbfExtractionLimits::default()).unwrap();
    assert_eq!(batch.cell("current").unwrap().require_usable().unwrap().value().unwrap().mantissa, 99);
}

#[test]
fn missing_mapped_field_and_wrong_field_type_are_drift() {
    let bytes = table(&[(286, 2020, 110, "7", "1", false)]);
    let mut s = spec(&bytes); s.rules[0].value_field = "UNKNOWN".into();
    let pin = s.sha256().unwrap(); let map = DbfScheduleMap::from_pinned(s, pin).unwrap();
    assert_eq!(extract_dbf(&bytes, None, &map, &request(&bytes), DbfExtractionLimits::default()).unwrap_err().refusal_code(), Some(242));
    let mut chars = bytes.clone(); chars[32 + 11] = b'C';
    let map = mapping(&chars);
    assert!(matches!(extract_dbf(&chars, None, &map, &request(&chars), DbfExtractionLimits::default()), Err(DbfExtractionError::SchemaDrift)));
}

#[test]
fn invalid_or_colliding_mapping_cannot_be_admitted() {
    let bytes = table(&[]);
    let mut s = spec(&bytes); s.rules[1].address = s.rules[0].address.clone();
    assert!(s.sha256().is_err());
    let mut s = spec(&bytes); s.rules[0].unit.currency = Some("USD".into());
    assert!(s.sha256().is_err());
    let mut s = spec(&bytes); s.report_year_field = s.respondent_field.clone();
    assert!(s.sha256().is_err());
    let mut s = spec(&bytes); s.rules[0].collected = false;
    assert!(s.sha256().is_err());
}

#[test]
fn one_source_cell_cannot_be_relabelled_as_two_addresses_or_reporting_years() {
    let bytes = table(&[]);
    for prior in [false, true] {
        let mut s = spec(&bytes);
        let mut duplicate = s.rules[0].clone();
        duplicate.id = "another-meaning".into(); duplicate.address.line = "12".into();
        if prior { duplicate.period = DbfColumnPeriod::PriorYear; }
        s.rules.push(duplicate);
        assert!(matches!(s.sha256(), Err(DbfExtractionError::InvalidMapping("overlapping source selectors"))));
    }
    let mut s = spec(&bytes);
    let mut disjoint = s.rules[0].clone();
    disjoint.id = "supplement".into(); disjoint.address.line = "12".into();
    s.rules[0].selectors.insert("PRIOR".into(), DbfKeyValue::Integer(1));
    disjoint.selectors.insert("PRIOR".into(), DbfKeyValue::Integer(2));
    s.rules.push(disjoint);
    let pin = s.sha256().unwrap();
    DbfScheduleMap::from_pinned(s, pin).unwrap();
    // Adding a constraint only on one side cannot prove non-overlap.
    let mut s = spec(&bytes);
    let mut overlapping = s.rules[0].clone();
    overlapping.id = "subset".into(); overlapping.address.line = "12".into();
    overlapping.selectors.insert("PRIOR".into(), DbfKeyValue::Integer(1));
    s.rules.push(overlapping);
    assert!(s.sha256().is_err());
}

#[test]
fn incompatible_row_and_selector_types_are_drift_not_apparent_absence() {
    let bytes = table(&[(286, 2020, 110, "7", "1", false)]);
    for which in 0..2 {
        let mut s = spec(&bytes);
        if which == 0 { s.rules[0].row = DbfKeyValue::ExactBytes(b" 110".to_vec()); }
        else { s.rules[0].selectors.insert("PRIOR".into(), DbfKeyValue::ExactBytes(b"             1".to_vec())); }
        let pin = s.sha256().unwrap(); let map = DbfScheduleMap::from_pinned(s, pin).unwrap();
        assert!(matches!(extract_dbf(&bytes, None, &map, &request(&bytes), DbfExtractionLimits::default()), Err(DbfExtractionError::SchemaDrift)));
    }
}

#[test]
fn bounds_refuse_amplification_without_partial_output() {
    let bytes = table(&[(286, 2020, 110, "7", "1", false)]);
    for limits in [
        DbfExtractionLimits { max_observations: 1, ..Default::default() },
        DbfExtractionLimits { max_selector_checks: 1, ..Default::default() },
    ] {
        assert!(matches!(extract_dbf(&bytes, None, &mapping(&bytes), &request(&bytes), limits), Err(DbfExtractionError::Limit)));
    }
}

#[test]
fn reparse_is_identical_and_unrelated_respondent_never_changes_value() {
    let a = table(&[(286, 2020, 110, "7", "1", false)]);
    assert_eq!(extract(&a), extract(&a));
    let b = table(&[(286, 2020, 110, "7", "1", false), (999, 2020, 110, "800", "900", false)]);
    let first = extract(&a); let second = extract(&b);
    assert_eq!(first.cell("current").unwrap().require_usable().unwrap().value(), second.cell("current").unwrap().require_usable().unwrap().value());
    assert_ne!(first.request().source_sha256, second.request().source_sha256);
}

#[test]
fn blank_identity_is_a_typed_failure_not_silently_missing_data() {
    let mut bytes = table(&[(286, 2020, 110, "7", "1", false)]);
    let start = usize::from(u16::from_le_bytes([bytes[8], bytes[9]])) + 1;
    bytes[start..start + 5].fill(b' ');
    assert!(matches!(extract_dbf(&bytes, None, &mapping(&bytes), &request(&bytes), DbfExtractionLimits::default()),
        Err(DbfExtractionError::InvalidIdentity { record_index: 0, field_index: 0 })));
}
