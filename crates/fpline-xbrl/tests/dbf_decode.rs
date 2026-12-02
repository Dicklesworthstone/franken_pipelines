//! Synthetic wire examples authored directly from the documented physical layout.
//! They are not official FERC captures or independently qualified filing oracles.

use fpline_xbrl::{
    DbfCell, DbfLimits, DbfTable, DbfValue, DecodeErrorKind as E, Dialect,
    ExactDecimal, FieldType, InputFile, Resource, decode_dbf, decode_dbf_with_limits,
};

#[path = "../fuzz/fuzz_targets/vfp_dbf_driver.rs"]
mod fuzz_driver;

#[derive(Clone, Copy)]
struct Field<'a> { name: &'a str, kind: u8, width: u8, decimals: u8, flags: u8 }

fn field(name: &str, kind: u8, width: u8, decimals: u8) -> Field<'_> {
    Field { name, kind, width, decimals, flags: 0 }
}

fn row(deleted: bool, values: &[&[u8]]) -> Vec<u8> {
    let mut bytes = vec![if deleted { b'*' } else { b' ' }];
    for value in values { bytes.extend_from_slice(value); }
    bytes
}

fn table(version: u8, fields: &[Field<'_>], rows: &[Vec<u8>]) -> Vec<u8> {
    let header = 33 + fields.len() * 32 + if version == 0x30 { 263 } else { 0 };
    let record = 1 + fields.iter().map(|f| usize::from(f.width)).sum::<usize>();
    let mut bytes = vec![0; header];
    bytes[0] = version;
    bytes[1..4].copy_from_slice(&[120, 12, 31]);
    bytes[4..8].copy_from_slice(&(rows.len() as u32).to_le_bytes());
    bytes[8..10].copy_from_slice(&(header as u16).to_le_bytes());
    bytes[10..12].copy_from_slice(&(record as u16).to_le_bytes());
    bytes[28] = if fields.iter().any(|f| f.kind == b'M') { 2 } else { 0 };
    bytes[29] = 0x03;
    let mut displacement = 1u32;
    for (i, field) in fields.iter().enumerate() {
        let start = 32 + 32 * i;
        assert!(!field.name.is_empty() && field.name.len() <= 10);
        bytes[start..start + field.name.len()].copy_from_slice(field.name.as_bytes());
        bytes[start + 11] = field.kind;
        if version == 0x30 { bytes[start + 12..start + 16].copy_from_slice(&displacement.to_le_bytes()); }
        bytes[start + 16] = field.width;
        bytes[start + 17] = field.decimals;
        bytes[start + 18] = field.flags;
        displacement += u32::from(field.width);
    }
    bytes[32 + 32 * fields.len()] = 0x0d;
    for row in rows { assert_eq!(row.len(), record); bytes.extend_from_slice(row); }
    bytes
}

fn fpt(payload: &[u8], block_size: u16, block_number: u32) -> Vec<u8> {
    let start = usize::from(block_size) * block_number as usize;
    assert!(start >= 512);
    let end = start + 8 + payload.len();
    let next = end.div_ceil(usize::from(block_size));
    let mut bytes = vec![0; next * usize::from(block_size)];
    bytes[0..4].copy_from_slice(&(next as u32).to_be_bytes());
    bytes[6..8].copy_from_slice(&block_size.to_be_bytes());
    bytes[start..start + 4].copy_from_slice(&1u32.to_be_bytes());
    bytes[start + 4..start + 8].copy_from_slice(&(payload.len() as u32).to_be_bytes());
    bytes[start + 8..end].copy_from_slice(payload);
    bytes
}

fn cell<'a>(table: &DbfTable<'a>, record: usize, field: usize) -> DbfCell<'a> {
    table.record(record).unwrap().cell(field).unwrap().unwrap()
}

fn one_numeric(token: &[u8], decimals: u8) -> Vec<u8> {
    table(0x03, &[field("VALUE", b'N', token.len() as u8, decimals)], &[row(false, &[token])])
}

fn memo_table(version: u8, pointer: &[u8]) -> Vec<u8> {
    table(version, &[field("NOTES", b'M', pointer.len() as u8, 0)], &[row(false, &[pointer])])
}

#[test]
fn dbf_current_prior_columns() {
    let fields = [field("RESPONDENT", b'N', 3, 0), field("ROW", b'N', 3, 0),
        field("CURRENT", b'N', 12, 4), field("PRIOR", b'N', 12, 4)];
    let raw = table(0x03, &fields, &[row(false, &[b" 17", b" 42", b" -00123.4500", b"     98.1200"]) ]);
    let decoded = decode_dbf(&raw, None).unwrap();
    assert_eq!(decoded.header().dialect, Dialect::LegacyWithoutMemo);
    assert_eq!(decoded.header().code_page, 0x03);
    assert_eq!(decoded.header().record_count, 1);
    assert_eq!(decoded.fields()[2].name, "CURRENT");
    assert_eq!(decoded.fields()[3].name, "PRIOR");
    assert_eq!(cell(&decoded, 0, 2).value, DbfValue::Decimal(ExactDecimal { coefficient: -1_234_500, scale: 4 }));
    assert_eq!(cell(&decoded, 0, 3).value, DbfValue::Decimal(ExactDecimal { coefficient: 981_200, scale: 4 }));
    assert_eq!(cell(&decoded, 0, 2).raw, b" -00123.4500");
    assert!(decoded.record(0).unwrap().cell(4).unwrap().is_none());
    assert!(decoded.record(1).is_none());
}

#[test]
fn dbf_negative_scaled_numeric_and_large_integer_are_exact() {
    for (raw, decimals, expected) in [
        (b" -12.3400".as_slice(), 4, ExactDecimal { coefficient: -123_400, scale: 4 }),
        (b"99999999999999999999".as_slice(), 0, ExactDecimal { coefficient: 99_999_999_999_999_999_999, scale: 0 }),
        (b"  +.125".as_slice(), 3, ExactDecimal { coefficient: 125, scale: 3 }),
        (b"   0012".as_slice(), 2, ExactDecimal { coefficient: 12, scale: 0 }),
    ] {
        let bytes = one_numeric(raw, decimals);
        let decoded = decode_dbf(&bytes, None).unwrap();
        assert_eq!(cell(&decoded, 0, 0).value, DbfValue::Decimal(expected));
        assert_eq!(cell(&decoded, 0, 0).raw, raw);
        assert_eq!(decoded.fields()[0].decimal_count, decimals);
    }
}

#[test]
fn blank_zero_negative_zero_and_absent_field_stay_distinct() {
    let raw = table(0x03, &[field("VALUE", b'N', 6, 2)], &[
        row(false, &[b"      "]), row(false, &[b"  0.00"]), row(false, &[b" -0.00"]),
    ]);
    let decoded = decode_dbf(&raw, None).unwrap();
    assert_eq!(cell(&decoded, 0, 0).value, DbfValue::BlankNumeric);
    assert_eq!(cell(&decoded, 1, 0).value, DbfValue::Decimal(ExactDecimal { coefficient: 0, scale: 2 }));
    assert_eq!(cell(&decoded, 2, 0).value, cell(&decoded, 1, 0).value);
    assert_ne!(cell(&decoded, 2, 0).raw, cell(&decoded, 1, 0).raw);
    assert!(decoded.record(0).unwrap().cell(1).unwrap().is_none());
}

#[test]
fn dbf_deleted_record_flag_keeps_every_physical_row() {
    let raw = table(0x03, &[field("VALUE", b'N', 2, 0)], &[
        row(true, &[b"11"]), row(false, &[b"22"]), row(true, &[b"33"]),
    ]);
    let decoded = decode_dbf(&raw, None).unwrap();
    assert_eq!(decoded.records().len(), 3);
    let observed: Vec<_> = decoded.records().map(|r| (r.index(), r.deleted())).collect();
    assert_eq!(observed, [(0, true), (1, false), (2, true)]);
    assert_eq!(cell(&decoded, 2, 0).value, DbfValue::Decimal(ExactDecimal { coefficient: 33, scale: 0 }));
}

#[test]
fn character_bytes_padding_and_codepage_are_not_normalized() {
    let raw = table(0x03, &[field("NAME", b'C', 5, 0)], &[row(false, &[b"\xff\0 A "])]);
    let decoded = decode_dbf(&raw, None).unwrap();
    assert_eq!(decoded.header().code_page, 3);
    assert_eq!(cell(&decoded, 0, 0).value, DbfValue::Character { bytes: b"\xff\0 A ", binary: false });
    assert_eq!(decoded.raw_bytes(), raw);
}

#[test]
fn visual_foxpro_binary_character_and_database_backlink_survive() {
    let mut spec = field("BYTES", b'C', 4, 0); spec.flags = 4;
    let mut raw = table(0x30, &[spec], &[row(false, &[b"\xff\x01\0 "])]);
    raw[65..74].copy_from_slice(b"data.dbc\0");
    let decoded = decode_dbf(&raw, None).unwrap();
    assert_eq!(decoded.header().dialect, Dialect::VisualFoxPro);
    assert_eq!(&decoded.header().database_backlink[..9], b"data.dbc\0");
    assert_eq!(decoded.header().database_backlink.len(), 263);
    assert_eq!(decoded.fields()[0].stored_displacement, 1);
    assert_eq!(cell(&decoded, 0, 0).value, DbfValue::Character { bytes: b"\xff\x01\0 ", binary: true });
}

#[test]
fn float_fields_decode_as_exact_lexical_decimals() {
    let raw = table(0x03, &[field("VALUE", b'F', 8, 3)], &[row(false, &[b" 123.450"])]);
    let decoded = decode_dbf(&raw, None).unwrap();
    assert_eq!(decoded.fields()[0].field_type, FieldType::Float);
    assert_eq!(cell(&decoded, 0, 0).value, DbfValue::Decimal(ExactDecimal { coefficient: 123_450, scale: 3 }));
}

#[test]
fn dbf_memo_fpt_legacy_pointer_and_borrowed_payload() {
    let raw = memo_table(0xf5, b"         8");
    let memos = fpt(b"first\0second  ", 64, 8);
    let decoded = decode_dbf(&raw, Some(&memos)).unwrap();
    assert_eq!(decoded.header().dialect, Dialect::FoxPro2Memo);
    assert_eq!(decoded.fpt_header().unwrap().block_size, 64);
    assert_eq!(decoded.fpt_bytes(), Some(memos.as_slice()));
    let DbfValue::Memo { block_number, block: Some(block), binary } = cell(&decoded, 0, 0).value else { panic!("memo missing") };
    assert_eq!((block_number, binary), (8, false));
    assert_eq!(block.byte_offset, 512);
    assert_eq!(block.signature, 1);
    assert_eq!(block.length, 14);
    assert_eq!(block.bytes, b"first\0second  ");
    assert_eq!(block.bytes.as_ptr(), memos[520..].as_ptr());
}

#[test]
fn visual_memo_uses_little_endian_pointer_and_big_endian_fpt_header() {
    let mut spec = field("NOTES", b'M', 4, 0); spec.flags = 4;
    let pointer = 8u32.to_le_bytes();
    let raw = table(0x30, &[spec], &[row(false, &[&pointer])]);
    let memos = fpt(b"\0\xff payload ", 64, 8);
    let decoded = decode_dbf(&raw, Some(&memos)).unwrap();
    let DbfValue::Memo { block_number, block: Some(block), binary } = cell(&decoded, 0, 0).value else { panic!("memo missing") };
    assert_eq!(block_number, 8);
    assert!(binary);
    assert_eq!(block.bytes, b"\0\xff payload ");
}

#[test]
fn memo_can_span_blocks_and_block_size_one_is_valid() {
    let long = vec![b'X'; 141];
    for (size, number) in [(64, 8), (1, 512)] {
        let raw = memo_table(0x30, &u32::to_le_bytes(number));
        let memos = fpt(&long, size, number);
        let decoded = decode_dbf(&raw, Some(&memos)).unwrap();
        let DbfValue::Memo { block: Some(block), .. } = cell(&decoded, 0, 0).value else { panic!("memo missing") };
        assert_eq!(block.bytes, long);
        assert_eq!(block.length, 141);
    }
}

#[test]
fn zero_memo_reference_differs_from_allocated_empty_memo() {
    let raw = table(0xf5, &[field("NOTES", b'M', 10, 0)], &[
        row(false, &[b"          "]), row(false, &[b"         0"]), row(false, &[b"         8"]),
    ]);
    let memos = fpt(b"", 64, 8);
    let decoded = decode_dbf(&raw, Some(&memos)).unwrap();
    assert!(matches!(cell(&decoded, 0, 0).value, DbfValue::Memo { block_number: 0, block: None, .. }));
    assert_ne!(cell(&decoded, 0, 0).raw, cell(&decoded, 1, 0).raw);
    assert!(matches!(cell(&decoded, 2, 0).value, DbfValue::Memo { block: Some(MemoBlock { length: 0, .. }), .. }));
}

use fpline_xbrl::MemoBlock;

#[test]
fn every_cell_and_descriptor_locator_points_to_source_bytes() {
    let raw = table(0x30, &[field("CURRENT", b'N', 6, 2), field("PRIOR", b'N', 6, 2)], &[
        row(false, &[b" 12.34", b" 56.78"]), row(true, &[b" -1.00", b"  0.00"]),
    ]);
    let decoded = decode_dbf(&raw, None).unwrap();
    for field in decoded.fields() { assert_eq!(field.raw, &raw[field.byte_offset..field.byte_offset + 32]); }
    for record in decoded.records() {
        assert_eq!(record.raw_bytes(), &raw[record.byte_offset()..record.byte_offset() + 13]);
        for value in record.cells() {
            let value = value.unwrap();
            assert_eq!(value.raw, &raw[value.byte_offset..value.byte_offset + value.raw.len()]);
        }
    }
    assert_eq!(decoded, decode_dbf(&raw, None).unwrap());
}

#[test]
fn empty_table_has_no_fabricated_record_and_eof_marker_is_optional() {
    let mut raw = table(0x03, &[field("VALUE", b'N', 4, 0)], &[]);
    let decoded = decode_dbf(&raw, None).unwrap();
    assert_eq!(decoded.records().len(), 0);
    assert!(decoded.record(0).is_none());
    assert!(!decoded.has_eof_marker());
    raw.push(0x1a);
    let decoded = decode_dbf(&raw, None).unwrap();
    assert!(decoded.has_eof_marker());
    assert_eq!(decoded.records().len(), 0);
}

#[test]
fn every_required_dbf_prefix_is_rejected() {
    for version in [0x03, 0x30] {
        let raw = table(version, &[field("VALUE", b'N', 7, 2)], &[row(false, &[b" -12.34"])]);
        for end in 0..raw.len() {
            assert!(decode_dbf(&raw[..end], None).is_err(), "accepted truncated {version:x} at {end}");
        }
    }
}

#[test]
fn every_required_fpt_prefix_is_rejected() {
    let raw = memo_table(0xf5, b"         8");
    let memos = fpt(b"payload", 64, 8);
    for end in 0..527 {
        assert!(decode_dbf(&raw, Some(&memos[..end])).is_err(), "accepted truncated memo at {end}");
    }
    assert!(decode_dbf(&raw, Some(&memos[..527])).is_ok());
}

#[test]
fn unknown_and_unsupported_versions_are_typed_errors() {
    for version in [0, 0x31, 0x32, 0x83, 0xff] {
        let mut raw = one_numeric(b" 1", 0); raw[0] = version;
        assert_eq!(decode_dbf(&raw, None).unwrap_err().kind, E::UnsupportedVersion(version));
    }
}

#[test]
fn unknown_fields_and_unimplemented_nullable_or_variable_semantics_fail() {
    let mut raw = one_numeric(b" 1", 0);
    raw[43] = b'Z';
    assert_eq!(decode_dbf(&raw, None).unwrap_err().kind, E::UnknownFieldType(b'Z'));
    for kind in [b'I', b'Y', b'D', b'T', b'L', b'B', b'V', b'Q', b'0'] {
        raw[43] = kind;
        assert_eq!(decode_dbf(&raw, None).unwrap_err().kind, E::UnsupportedFieldType(kind));
    }
    raw[43] = b'N';
    for flags in [1, 2, 4, 6, 12, 0x80] {
        raw[50] = flags;
        assert_eq!(decode_dbf(&raw, None).unwrap_err().kind, E::UnsupportedFieldFlags(flags));
    }
}

#[test]
fn inconsistent_headers_offsets_and_unsupported_extensions_are_rejected() {
    let raw = table(0x30, &[field("VALUE", b'N', 4, 0)], &[row(false, &[b"  12"])]);
    for (offset, byte) in [(8, 0), (10, 9), (12, 1), (14, 1), (15, 1), (30, 1),
        (44, 2), (48, 0), (49, 4), (51, 1), (56, 1), (64, 0)] {
        let mut changed = raw.clone(); changed[offset] = byte;
        assert!(decode_dbf(&changed, None).is_err(), "accepted corrupt header byte {offset}");
    }
    let mut changed = raw.clone(); changed[28] = 4;
    assert_eq!(decode_dbf(&changed, None).unwrap_err().kind, E::UnsupportedTableFlags(4));
}

#[test]
fn duplicate_field_names_and_bad_name_padding_are_rejected() {
    let fields = [field("CURRENT", b'N', 2, 0), field("current", b'N', 2, 0)];
    let raw = table(0x03, &fields, &[row(false, &[b"11", b"22"])]);
    assert!(matches!(decode_dbf(&raw, None).unwrap_err().kind, E::BadHeader(_)));
    let mut raw = one_numeric(b" 1", 0); raw[42] = b'X';
    assert!(matches!(decode_dbf(&raw, None).unwrap_err().kind, E::BadHeader(_)));
}

#[test]
fn invalid_numeric_values_are_never_zero_or_silently_rounded() {
    for token in [b" 1e2".as_slice(), b"12.3.4", b" *****", b" +", b"  .", b"1\t2", b" 1,000", b" 1.234"] {
        let raw = one_numeric(token, if token.len() > 2 { 2 } else { 0 });
        assert!(matches!(decode_dbf(&raw, None).unwrap_err().kind, E::InvalidValue(_)), "accepted {token:?}");
    }
}

#[test]
fn excess_decimal_places_are_invalid_even_when_the_extra_digits_are_zero() {
    // Microsoft fixes the Numeric field's decimal portion at creation:
    // https://www.vfphelp.com/help/html/f0945c58-08e4-46fc-a15b-e1714a064d91.htm
    // Keeping lexical bytes lossless does not admit a token wider than that
    // declaration or authorize silently trimming its zero suffix.
    for version in [0x03, 0x30] {
        for token in [b" 1.234".as_slice(), b" 1.230", b"-00123.4500", b" 0.000"] {
            let raw = table(version, &[field("VALUE", b'N', token.len() as u8, 2)], &[row(false, &[token])]);
            let error = decode_dbf(&raw, None).unwrap_err();
            assert_eq!(error.file, InputFile::Dbf);
            assert_eq!(error.offset, if version == 0x30 { 329 } else { 66 });
            assert!(matches!(error.kind, E::InvalidValue(_)), "accepted {token:?}");
        }
    }
}

#[test]
fn invalid_deleted_row_value_and_invalid_deletion_flag_are_rejected() {
    let mut raw = one_numeric(b" 1", 0);
    raw[65] = b'?';
    assert_eq!(decode_dbf(&raw, None).unwrap_err().kind, E::InvalidDeletionFlag(b'?'));
    raw[65] = b'*'; raw[67] = b'!';
    assert!(matches!(decode_dbf(&raw, None).unwrap_err().kind, E::InvalidValue(_)));
}

#[test]
fn count_mismatch_trailing_bytes_and_extra_eof_markers_are_rejected() {
    let raw = one_numeric(b" 1", 0);
    let mut short = raw.clone(); short[4..8].copy_from_slice(&2u32.to_le_bytes());
    assert_eq!(decode_dbf(&short, None).unwrap_err().kind, E::Truncated);
    let mut extra = raw.clone(); extra[4..8].copy_from_slice(&0u32.to_le_bytes());
    assert_eq!(decode_dbf(&extra, None).unwrap_err().kind, E::TrailingBytes);
    for tail in [b"\0".as_slice(), b"\x1a\x1a", b"\x1a\0"] {
        let mut extra = raw.clone(); extra.extend_from_slice(tail);
        assert_eq!(decode_dbf(&extra, None).unwrap_err().kind, E::TrailingBytes);
    }
}

#[test]
fn missing_unexpected_or_inconsistently_declared_memo_file_is_rejected() {
    let raw = memo_table(0x30, &0u32.to_le_bytes());
    assert_eq!(decode_dbf(&raw, None).unwrap_err().kind, E::MissingMemoFile);
    let memos = fpt(b"", 64, 8);
    let no_memo = one_numeric(b" 1", 0);
    assert_eq!(decode_dbf(&no_memo, Some(&memos)).unwrap_err().kind, E::UnexpectedMemoFile);
    let mut bad = raw; bad[28] = 0;
    assert!(matches!(decode_dbf(&bad, Some(&memos)).unwrap_err().kind, E::BadHeader(_)));
}

#[test]
fn memo_reference_must_be_unsigned_in_range_and_outside_header() {
    let memos = fpt(b"payload", 64, 8);
    for pointer in [b"        -8".as_slice(), b"        +8", b"       8.0", b"4294967296"] {
        let raw = memo_table(0xf5, pointer);
        assert!(decode_dbf(&raw, Some(&memos)).is_err(), "accepted {pointer:?}");
    }
    for block in [1u32, 7, 9, u32::MAX] {
        let raw = memo_table(0x30, &block.to_le_bytes());
        assert_eq!(decode_dbf(&raw, Some(&memos)).unwrap_err().kind, E::InvalidMemoReference);
    }
}

#[test]
fn malformed_fpt_block_size_next_free_type_and_length_are_rejected() {
    let raw = memo_table(0xf5, b"         8");
    let memos = fpt(b"payload", 64, 8);
    let mut bad = memos.clone(); bad[6..8].copy_from_slice(&0u16.to_be_bytes());
    assert!(matches!(decode_dbf(&raw, Some(&bad)).unwrap_err().kind, E::BadHeader(_)));
    let mut bad = memos.clone(); bad[0..4].copy_from_slice(&1u32.to_be_bytes());
    assert!(matches!(decode_dbf(&raw, Some(&bad)).unwrap_err().kind, E::BadHeader(_)));
    for signature in [0u32, 2, u32::MAX] {
        let mut bad = memos.clone(); bad[512..516].copy_from_slice(&signature.to_be_bytes());
        assert_eq!(decode_dbf(&raw, Some(&bad)).unwrap_err().kind, E::UnsupportedMemoType(signature));
    }
    let mut bad = memos; bad[516..520].copy_from_slice(&100u32.to_be_bytes());
    assert_eq!(decode_dbf(&raw, Some(&bad)).unwrap_err().kind, E::InvalidMemoReference);
}

#[test]
fn limits_bound_input_sizes_records_cells_and_memo_payloads() {
    let raw = table(0x03, &[field("A", b'N', 2, 0), field("B", b'N', 2, 0)], &[
        row(false, &[b"11", b"22"]), row(false, &[b"33", b"44"]),
    ]);
    let default = DbfLimits::default();
    for (limits, resource) in [
        (DbfLimits { max_dbf_bytes: raw.len() - 1, ..default }, Resource::DbfBytes),
        (DbfLimits { max_fields: 1, ..default }, Resource::Fields),
        (DbfLimits { max_records: 1, ..default }, Resource::Records),
        (DbfLimits { max_cells: 3, ..default }, Resource::Cells),
    ] {
        assert_eq!(decode_dbf_with_limits(&raw, None, limits).unwrap_err().kind, E::ResourceLimit(resource));
    }
    let raw = memo_table(0xf5, b"         8");
    let memos = fpt(b"payload", 64, 8);
    let limits = DbfLimits { max_fpt_bytes: memos.len() - 1, ..default };
    assert_eq!(decode_dbf_with_limits(&raw, Some(&memos), limits).unwrap_err().kind, E::ResourceLimit(Resource::FptBytes));
    let limits = DbfLimits { max_memo_bytes: 6, ..default };
    let error = decode_dbf_with_limits(&raw, Some(&memos), limits).unwrap_err();
    assert_eq!(error.file, InputFile::Fpt);
    assert_eq!(error.offset, 516);
    assert_eq!(error.kind, E::ResourceLimit(Resource::MemoBytes));
}

#[test]
fn hostile_advertised_counts_are_bounded_before_scanning() {
    let mut raw = one_numeric(b" 1", 0);
    raw[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(decode_dbf(&raw, None).unwrap_err().kind, E::ResourceLimit(Resource::Records));
}

#[test]
fn mutation_driver_exercises_dbf_and_fpt_with_lossless_replay_invariants() {
    let dbf = one_numeric(b" -12.34", 2);
    fuzz_driver::fuzz_one_input(&dbf);
    for index in 0..dbf.len() {
        for bit in 0..8 {
            let mut changed = dbf.clone(); changed[index] ^= 1 << bit;
            fuzz_driver::fuzz_one_input(&changed);
        }
    }
    let dbf = memo_table(0xf5, b"         8");
    let memos = fpt(b"payload", 64, 8);
    let mut envelope = Vec::new();
    envelope.extend_from_slice(&(dbf.len() as u32).to_le_bytes());
    envelope.extend_from_slice(&dbf);
    envelope.extend_from_slice(&memos);
    fuzz_driver::fuzz_one_input(&envelope);
    for index in 0..envelope.len() {
        let mut changed = envelope.clone(); changed[index] ^= 0xa5;
        fuzz_driver::fuzz_one_input(&changed);
    }
}
