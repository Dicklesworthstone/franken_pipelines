//! Small strict RFC-4180-style UTF-8 reader with original byte spans.
use super::{CerError, CerField, MAX_CER_BYTES, MAX_CER_COLUMNS, MAX_CER_FIELD_BYTES};
use std::ops::Range;

pub(super) struct Record {
    pub fields: Vec<CerField>,
    pub span: Range<usize>,
}
pub(super) struct Reader<'a> {
    text: &'a str,
    position: usize,
}
impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Result<Self, CerError> {
        if bytes.is_empty() || bytes.len() > MAX_CER_BYTES {
            return Err(CerError::Limit);
        }
        let text = std::str::from_utf8(bytes).map_err(|_| CerError::InvalidCsv)?;
        if text.contains('\0') {
            return Err(CerError::InvalidCsv);
        }
        Ok(Self {
            text,
            position: if bytes.starts_with(&[0xef, 0xbb, 0xbf]) {
                3
            } else {
                0
            },
        })
    }
    pub fn next(&mut self) -> Result<Option<Record>, CerError> {
        let bytes = self.text.as_bytes();
        if self.position == bytes.len() {
            return Ok(None);
        }
        let start = self.position;
        let mut fields = Vec::new();
        loop {
            if fields.len() >= MAX_CER_COLUMNS {
                return Err(CerError::Limit);
            }
            let field_start = self.position;
            let value = if bytes.get(self.position) == Some(&b'"') {
                self.position += 1;
                let mut decoded = String::new();
                let mut chunk = self.position;
                loop {
                    let Some(&byte) = bytes.get(self.position) else {
                        return Err(CerError::InvalidCsv);
                    };
                    if self.position - field_start > MAX_CER_FIELD_BYTES {
                        return Err(CerError::Limit);
                    }
                    if byte == b'"' {
                        decoded.push_str(&self.text[chunk..self.position]);
                        self.position += 1;
                        if bytes.get(self.position) == Some(&b'"') {
                            decoded.push('"');
                            self.position += 1;
                            chunk = self.position;
                        } else {
                            break;
                        }
                    } else {
                        self.position += 1;
                    }
                }
                decoded
            } else {
                while let Some(&byte) = bytes.get(self.position) {
                    if matches!(byte, b',' | b'\r' | b'\n') {
                        break;
                    }
                    if byte == b'"' {
                        return Err(CerError::InvalidCsv);
                    }
                    self.position += 1;
                    if self.position - field_start > MAX_CER_FIELD_BYTES {
                        return Err(CerError::Limit);
                    }
                }
                self.text[field_start..self.position].to_owned()
            };
            let end = self.position;
            if end - field_start > MAX_CER_FIELD_BYTES {
                return Err(CerError::Limit);
            }
            fields.push(CerField {
                value,
                raw_token: self.text[field_start..end].to_owned(),
                span: field_start..end,
            });
            match bytes.get(self.position) {
                None => break,
                Some(b',') => {
                    self.position += 1;
                }
                Some(b'\n') => {
                    self.position += 1;
                    break;
                }
                Some(b'\r') if bytes.get(self.position + 1) == Some(&b'\n') => {
                    self.position += 2;
                    break;
                }
                _ => return Err(CerError::InvalidCsv),
            }
        }
        Ok(Some(Record {
            fields,
            span: start..self.position,
        }))
    }
}
