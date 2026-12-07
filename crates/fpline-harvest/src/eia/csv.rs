//! Strict bounded CSV decoding, preserving source records and field spans.
use super::{EiaCsvRecord, EiaError, EiaField, MAX_EIA_CSV_COLUMNS,
    MAX_EIA_CSV_RECORDS, MAX_EIA_FIELD_BYTES};

pub(super) fn parse(bytes: &[u8]) -> Result<Vec<EiaCsvRecord>, EiaError> {
    let text = std::str::from_utf8(bytes).map_err(|_| EiaError::InvalidCsv)?;
    if text.contains('\0') { return Err(EiaError::InvalidCsv); }
    let mut position = if bytes.starts_with(&[0xef, 0xbb, 0xbf]) { 3 } else { 0 };
    let mut records = Vec::new();
    while position < bytes.len() {
        if records.len() == MAX_EIA_CSV_RECORDS { return Err(EiaError::Limit); }
        let start = position;
        let mut fields = Vec::new();
        loop {
            if fields.len() == MAX_EIA_CSV_COLUMNS { return Err(EiaError::Limit); }
            let field_start = position;
            let value = if bytes.get(position) == Some(&b'"') {
                position += 1;
                let mut value = String::new();
                let mut chunk = position;
                loop {
                    let Some(&byte) = bytes.get(position) else { return Err(EiaError::InvalidCsv); };
                    if position - field_start > MAX_EIA_FIELD_BYTES { return Err(EiaError::Limit); }
                    if byte == b'"' {
                        value.push_str(&text[chunk..position]);
                        position += 1;
                        if bytes.get(position) == Some(&b'"') {
                            value.push('"');
                            position += 1;
                            chunk = position;
                        } else { break; }
                    } else { position += 1; }
                }
                value
            } else {
                while let Some(&byte) = bytes.get(position) {
                    if matches!(byte, b',' | b'\r' | b'\n') { break; }
                    if byte == b'"' { return Err(EiaError::InvalidCsv); }
                    position += 1;
                    if position - field_start > MAX_EIA_FIELD_BYTES { return Err(EiaError::Limit); }
                }
                text[field_start..position].to_owned()
            };
            if position - field_start > MAX_EIA_FIELD_BYTES { return Err(EiaError::Limit); }
            fields.push(EiaField { value, raw_token: text[field_start..position].to_owned(),
                bytes: field_start..position });
            match bytes.get(position) {
                None => break,
                Some(b',') => position += 1,
                Some(b'\n') => { position += 1; break; }
                Some(b'\r') if bytes.get(position + 1) == Some(&b'\n') => { position += 2; break; }
                _ => return Err(EiaError::InvalidCsv),
            }
        }
        records.push(EiaCsvRecord { record: records.len() as u32 + 1,
            fields, bytes: start..position });
    }
    Ok(records)
}
