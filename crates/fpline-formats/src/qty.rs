//! FMT-QTY-1 neutral exact-decimal record. No f64 conversion or implicit rounding.

use crate::{CodecError, frame};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};

pub const KIND: u16 = 1;
pub const VERSION: u16 = 1;
pub const MAX_SCALE: u8 = 38;
pub const MAX_KIND_LEN: usize = 64;
pub const MAX_BASIS_LEN: usize = 128;
pub const MAX_BODY_LEN: usize = 16 + 3 + 2 + MAX_KIND_LEN + 2 + MAX_BASIS_LEN + 1 + 3;

/// `mantissa * 10^-scale`, with independently retained source/reporting scales.
/// A source token is referenced by its owner's lineage, not duplicated here.
///
/// Fields are structurally checked by `encode`/`decode`; a units/money adapter
/// must additionally check registration, dimensional kind, basis and currency.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QtyParts {
    pub mantissa: i128,
    pub scale: u8,
    pub kind: String,
    pub basis: String,
    pub source_scale: u8,
    pub reporting_scale: u8,
    pub currency: Option<String>,
}

impl ClassifiedOutput for QtyParts {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl QtyParts {
    pub fn validate(&self) -> Result<(), CodecError> {
        for (name, scale) in [
            ("scale", self.scale),
            ("source_scale", self.source_scale),
            ("reporting_scale", self.reporting_scale),
        ] {
            if scale > MAX_SCALE {
                return Err(CodecError::InvalidField(name));
            }
        }
        validate_id(&self.kind, MAX_KIND_LEN, "kind")?;
        validate_id(&self.basis, MAX_BASIS_LEN, "basis")?;
        if let Some(currency) = &self.currency
            && (currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()))
        {
            return Err(CodecError::InvalidField("currency"));
        }
        Ok(())
    }
}

fn validate_id(value: &str, maximum: usize, field: &'static str) -> Result<(), CodecError> {
    if value.is_empty()
        || value.len() > maximum
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(CodecError::InvalidField(field));
    }
    Ok(())
}

/// Encode v1, retaining every signed integer and metadata field verbatim.
pub fn encode(value: &QtyParts) -> Result<Vec<u8>, CodecError> {
    value.validate()?;
    let mut body = Vec::with_capacity(MAX_BODY_LEN);
    body.extend_from_slice(&value.mantissa.to_le_bytes());
    body.extend_from_slice(&[value.scale, value.source_scale, value.reporting_scale]);
    for text in [&value.kind, &value.basis] {
        body.extend_from_slice(&(text.len() as u16).to_le_bytes());
        body.extend_from_slice(text.as_bytes());
    }
    match &value.currency {
        None => body.push(0),
        Some(currency) => {
            body.push(1);
            body.extend_from_slice(currency.as_bytes());
        }
    }
    frame::encode(KIND, VERSION, &body, MAX_BODY_LEN)
}

pub fn decode(bytes: &[u8]) -> Result<QtyParts, CodecError> {
    let frame = frame::decode(bytes, KIND, frame::VersionPolicy::initial(), MAX_BODY_LEN)?;
    let mut cursor = Cursor {
        bytes: frame.body,
        pos: 0,
    };
    let mut mantissa_bytes = [0; 16];
    mantissa_bytes.copy_from_slice(cursor.take(16)?);
    let mantissa = i128::from_le_bytes(mantissa_bytes);
    let scale = cursor.byte()?;
    let source_scale = cursor.byte()?;
    let reporting_scale = cursor.byte()?;
    let kind = cursor.text(MAX_KIND_LEN)?;
    let basis = cursor.text(MAX_BASIS_LEN)?;
    let currency = match cursor.byte()? {
        0 => None,
        1 => Some(
            std::str::from_utf8(cursor.take(3)?)
                .map_err(|_| CodecError::InvalidUtf8)?
                .to_owned(),
        ),
        _ => return Err(CodecError::InvalidField("currency tag")),
    };
    if cursor.pos != cursor.bytes.len() {
        return Err(CodecError::TrailingBytes);
    }
    let value = QtyParts {
        mantissa,
        scale,
        kind,
        basis,
        source_scale,
        reporting_scale,
        currency,
    };
    value.validate()?;
    Ok(value)
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], CodecError> {
        let remaining = self.bytes.len() - self.pos;
        if len > remaining {
            return Err(CodecError::Truncated {
                needed: len,
                available: remaining,
            });
        }
        let start = self.pos;
        self.pos += len;
        Ok(&self.bytes[start..self.pos])
    }

    fn byte(&mut self) -> Result<u8, CodecError> {
        Ok(self.take(1)?[0])
    }

    fn text(&mut self, maximum: usize) -> Result<String, CodecError> {
        let len_bytes = self.take(2)?;
        let len = u16::from_le_bytes([len_bytes[0], len_bytes[1]]) as usize;
        if len > maximum {
            return Err(CodecError::LengthLimit {
                declared: len,
                maximum,
            });
        }
        Ok(std::str::from_utf8(self.take(len)?)
            .map_err(|_| CodecError::InvalidUtf8)?
            .to_owned())
    }
}
