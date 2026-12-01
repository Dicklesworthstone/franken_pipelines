//! Shared DBF/FPT driver used by cargo-fuzz and the synthetic integration smoke.
//! Pair framing is u32 little-endian DBF length, DBF bytes, then FPT bytes.

use fpline_xbrl::{DbfLimits, decode_dbf_with_limits};

#[forbid(unsafe_code)]
pub fn fuzz_one_input(data: &[u8]) {
    let limits = DbfLimits {
        max_dbf_bytes: 1024 * 1024,
        max_fpt_bytes: 1024 * 1024,
        max_fields: 64,
        max_records: 4096,
        max_cells: 65_536,
        max_memo_bytes: 65_536,
    };
    verify(data, None, limits);
    if data.len() >= 4 {
        let length = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        if let Ok(length) = usize::try_from(length)
            && length <= data.len() - 4
        {
            let (dbf, fpt) = data[4..].split_at(length);
            verify(dbf, Some(fpt), limits);
        }
    }
}

fn verify(dbf: &[u8], fpt: Option<&[u8]>, limits: DbfLimits) {
    let first = decode_dbf_with_limits(dbf, fpt, limits);
    let replay = decode_dbf_with_limits(dbf, fpt, limits);
    assert_eq!(first, replay, "identical inputs must decode identically");
    if let Ok(table) = first {
        assert_eq!(table.raw_bytes(), dbf);
        assert_eq!(table.records().len() as u64, u64::from(table.header().record_count));
        for record in table.records() {
            let end = record.byte_offset() + usize::from(table.header().record_length);
            assert_eq!(record.raw_bytes(), &dbf[record.byte_offset()..end]);
            assert_eq!(record.cells().len(), table.fields().len());
            for cell in record.cells() {
                let cell = cell.expect("a validated table must remain decodable");
                assert_eq!(cell.raw, &dbf[cell.byte_offset..cell.byte_offset + cell.raw.len()]);
                if let fpline_xbrl::DbfValue::Memo { block: Some(block), .. } = cell.value {
                    let fpt = fpt.expect("a referenced memo requires FPT bytes");
                    let start = block.byte_offset + 8;
                    assert_eq!(block.bytes, &fpt[start..start + block.length as usize]);
                }
            }
        }
    }
}
