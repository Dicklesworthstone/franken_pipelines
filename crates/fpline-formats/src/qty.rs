//! `FMT-QTY-1` neutral quantity and money wire codec (§38.2, BDF-016, BD-013).
//!
//! Encodes a signed checked `i128` mantissa, stored scale, [`QuantityKind`],
//! `fpline_core::BasisId`, source precision, declared reporting scale, and
//! optional ISO 4217 [`CurrencyCode`].
//!
//! Invariants:
//! - Never converts through `f64`, never re-rounds, and never normalizes scales:
//!   `1.50` (`mantissa = 150, scale = 2`) and `1.500` (`mantissa = 1500, scale = 3`)
//!   produce distinct canonical wire bytes and decode with their source precision intact.
//! - Lives in S0 `fpline-formats` and depends only on `fpline-core`; checked domain
//!   adapters belong in `fpline-units` (BD-014) and `fpline-money` (BD-015).

use core::fmt;

use fpline_core::class::{ClassifiedOutput, FieldClass, OutputClass, OutputSchema};
use fpline_core::ids::BasisId;

use crate::error::FormatError;
use crate::kit::{
    CanonReader, CanonWriter, DurableFormat, VersionPolicy, decode_frame_for_kind, encode_frame,
};

/// Current shipped wire version of `FMT-QTY-1` (no predecessor version exists at v1).
pub const FMT_QTY_1_VERSION: u16 = 1;

/// Live version-dispatch policy for `FMT-QTY-1` (`current = 1`, `min_shipped = 1`).
pub const FMT_QTY_1_POLICY: VersionPolicy = VersionPolicy {
    format_name: "FMT-QTY-1",
    current: FMT_QTY_1_VERSION,
    min_shipped: 1,
};

/// Maximum body size in bytes for a single `FMT-QTY-1` record (enforced before allocation).
pub const MAX_QTY_BODY_BYTES: usize = 1024;

/// Maximum length in bytes of a `BasisId` inside `FMT-QTY-1`.
pub const MAX_QTY_BASIS_BYTES: usize = 128;

/// Maximum supported base-10 decimal scale (`10^38` fits comfortably within signed `i128`).
pub const MAX_DECIMAL_SCALE: u8 = 38;

/// Neutral wire quantity kind tag (`FMT-QTY-1`, §38.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum QuantityKind {
    /// Energy quantity (e.g., Dth at `10^-3`, MMBtu, GJ).
    Energy = 1,
    /// Gas standard volume (e.g., Mcf at `10^-3`, `10^3 m^3`).
    Volume = 2,
    /// Liquid volume (e.g., bbl at `10^-2`).
    LiquidVolume = 3,
    /// Transport work (e.g., bbl-mi).
    TransportWork = 4,
    /// Dimensionless fraction or ratio (target scale `10^-9`).
    Fraction = 5,
    /// Monetary amount (requires an ISO 4217 [`CurrencyCode`]).
    Money = 6,
    /// Unit price / tariff rate (may carry an ISO 4217 [`CurrencyCode`]).
    Rate = 7,
    /// Exact integer or decimal count.
    Count = 8,
    /// Pressure (e.g., psia, kPa).
    Pressure = 9,
    /// Temperature (e.g., °F, °C, K, °R).
    Temperature = 10,
    /// Heating value (e.g., Btu/scf, GJ/10^3 m^3).
    HeatingValue = 11,
}

impl QuantityKind {
    /// Returns the stable wire tag byte.
    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }

    /// Canonical lowercase name for JSON goldens and diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Energy => "energy",
            Self::Volume => "volume",
            Self::LiquidVolume => "liquid_volume",
            Self::TransportWork => "transport_work",
            Self::Fraction => "fraction",
            Self::Money => "money",
            Self::Rate => "rate",
            Self::Count => "count",
            Self::Pressure => "pressure",
            Self::Temperature => "temperature",
            Self::HeatingValue => "heating_value",
        }
    }

    /// Parses a wire tag byte into [`QuantityKind`].
    pub const fn from_tag(tag: u8) -> Result<Self, FormatError> {
        match tag {
            1 => Ok(Self::Energy),
            2 => Ok(Self::Volume),
            3 => Ok(Self::LiquidVolume),
            4 => Ok(Self::TransportWork),
            5 => Ok(Self::Fraction),
            6 => Ok(Self::Money),
            7 => Ok(Self::Rate),
            8 => Ok(Self::Count),
            9 => Ok(Self::Pressure),
            10 => Ok(Self::Temperature),
            11 => Ok(Self::HeatingValue),
            other => Err(FormatError::InvalidTag {
                field: "fmt_qty_1.kind",
                tag: other,
            }),
        }
    }

    /// Returns whether this kind requires an ISO 4217 currency code.
    #[must_use]
    pub const fn requires_currency(self) -> bool {
        matches!(self, Self::Money)
    }

    /// Returns whether this kind permits an ISO 4217 currency code.
    #[must_use]
    pub const fn allows_currency(self) -> bool {
        matches!(self, Self::Money | Self::Rate)
    }
}

/// Three-letter uppercase ISO 4217 currency identifier (e.g., `USD`, `CAD`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CurrencyCode([u8; 3]);

impl CurrencyCode {
    /// ISO 4217 US Dollar (`USD`, minor unit 2).
    pub const USD: Self = Self(*b"USD");
    /// ISO 4217 Canadian Dollar (`CAD`, minor unit 2).
    pub const CAD: Self = Self(*b"CAD");

    /// Validates and constructs an ISO 4217 3-uppercase-ASCII currency code.
    pub fn new(code: &str) -> Result<Self, FormatError> {
        let bytes = code.as_bytes();
        if bytes.len() != 3 || !bytes.iter().all(u8::is_ascii_uppercase) {
            return Err(FormatError::InvalidCurrency {
                detail: "ISO 4217 currency code must be exactly 3 uppercase ASCII letters",
            });
        }
        Ok(Self([bytes[0], bytes[1], bytes[2]]))
    }

    /// Validates and constructs from 3 raw ASCII bytes.
    pub fn from_bytes(bytes: [u8; 3]) -> Result<Self, FormatError> {
        if !bytes.iter().all(u8::is_ascii_uppercase) {
            return Err(FormatError::InvalidCurrency {
                detail: "ISO 4217 currency bytes must be uppercase ASCII",
            });
        }
        Ok(Self(bytes))
    }

    /// Returns the raw 3 ASCII bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 3] {
        &self.0
    }

    /// Returns the 3-character uppercase ASCII string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        // Safe without unsafe: every byte was validated uppercase ASCII on construction.
        std::str::from_utf8(&self.0).unwrap_or("???")
    }
}

impl fmt::Display for CurrencyCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl ClassifiedOutput for CurrencyCode {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_formats::qty::CurrencyCode",
            authoritative: true,
            fields: vec![FieldClass::classified("iso4217", OutputClass::Exact)],
        }
    }
}

/// Neutral wire value for `FMT-QTY-1` (`Exact`).
///
/// Consumed by checked adapters in `fpline-units` (BD-014) and `fpline-money` (BD-015).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireQty {
    /// Exact signed integer mantissa (`value = mantissa * 10^(-scale)`).
    pub mantissa: i128,
    /// Stored decimal scale of `mantissa`.
    pub scale: u8,
    /// Neutral quantity kind tag.
    pub kind: QuantityKind,
    /// Registered basis identifier (reused from `fpline-core`).
    pub basis_id: BasisId,
    /// Decimal scale the original source token was written at.
    pub source_precision: u8,
    /// Declared reporting scale.
    pub reporting_scale: u8,
    /// ISO 4217 currency code (`Some` iff `kind == Money`, optional for `Rate`, `None` otherwise).
    pub currency: Option<CurrencyCode>,
}

impl WireQty {
    /// Constructs and validates a [`WireQty`] neutral wire record.
    pub fn from_parts(
        mantissa: i128,
        scale: u8,
        kind: QuantityKind,
        basis_id: BasisId,
        source_precision: u8,
        reporting_scale: u8,
        currency: Option<CurrencyCode>,
    ) -> Result<Self, FormatError> {
        let q = Self {
            mantissa,
            scale,
            kind,
            basis_id,
            source_precision,
            reporting_scale,
            currency,
        };
        q.validate()?;
        Ok(q)
    }

    /// Validates scale bounds, basis length, and currency-vs-kind invariants.
    pub fn validate(&self) -> Result<(), FormatError> {
        if self.scale > MAX_DECIMAL_SCALE {
            return Err(FormatError::InvalidScale {
                field: "scale",
                scale: self.scale,
                max: MAX_DECIMAL_SCALE,
            });
        }
        if self.source_precision > MAX_DECIMAL_SCALE {
            return Err(FormatError::InvalidScale {
                field: "source_precision",
                scale: self.source_precision,
                max: MAX_DECIMAL_SCALE,
            });
        }
        if self.reporting_scale > MAX_DECIMAL_SCALE {
            return Err(FormatError::InvalidScale {
                field: "reporting_scale",
                scale: self.reporting_scale,
                max: MAX_DECIMAL_SCALE,
            });
        }
        if self.basis_id.as_str().len() > MAX_QTY_BASIS_BYTES {
            return Err(FormatError::LengthExceedsBound {
                declared: self.basis_id.as_str().len() as u64,
                max: MAX_QTY_BASIS_BYTES,
            });
        }
        if self.kind.requires_currency() && self.currency.is_none() {
            return Err(FormatError::InvalidCurrency {
                detail: "Money wire quantity requires an ISO 4217 currency code",
            });
        }
        if !self.kind.allows_currency() && self.currency.is_some() {
            return Err(FormatError::InvalidCurrency {
                detail: "non-monetary wire quantity must not carry a currency code",
            });
        }
        Ok(())
    }

    /// Encodes this record as canonical `FMT-QTY-1` v1 `FPLN`-framed bytes (`BitwisePortable`).
    pub fn encode_v1(&self) -> Result<Vec<u8>, FormatError> {
        encode_qty(self)
    }

    /// Formats the exact typed record as deterministic canonical JSON (keys sorted;
    /// `mantissa` encoded as an exact decimal string so JSON never loses precision to `f64`).
    #[must_use]
    pub fn to_canonical_json(&self) -> String {
        let ccy = match &self.currency {
            Some(c) => format!("\"{}\"", c.as_str()),
            None => "null".to_owned(),
        };
        format!(
            "{{\"basis_id\":\"{}\",\"currency\":{ccy},\"kind\":\"{}\",\"mantissa\":\"{}\",\"reporting_scale\":{},\"scale\":{},\"source_precision\":{},\"version\":{}}}",
            escape_json_str(self.basis_id.as_str()),
            self.kind.as_str(),
            self.mantissa,
            self.reporting_scale,
            self.scale,
            self.source_precision,
            FMT_QTY_1_VERSION
        )
    }
}

impl ClassifiedOutput for WireQty {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_formats::qty::WireQty",
            authoritative: true,
            fields: vec![
                FieldClass::classified("mantissa", OutputClass::Exact),
                FieldClass::classified("scale", OutputClass::Exact),
                FieldClass::classified("kind", OutputClass::Exact),
                FieldClass::classified("basis_id", OutputClass::Exact),
                FieldClass::classified("source_precision", OutputClass::Exact),
                FieldClass::classified("reporting_scale", OutputClass::Exact),
                FieldClass::classified("currency", OutputClass::Exact),
            ],
        }
    }
}

/// Encodes a [`WireQty`] into canonical `FMT-QTY-1` v1 bytes wrapped in an `FPLN` frame.
///
/// Body layout (all little-endian):
/// - `mantissa: i128` (16 bytes)
/// - `scale: u8` (1 byte)
/// - `kind: u8` (1 byte)
/// - `source_precision: u8` (1 byte)
/// - `reporting_scale: u8` (1 byte)
/// - `has_currency: u8` (`0` or `1`; if `1`, followed by 3 uppercase ASCII bytes)
/// - `basis_len: u16` + `basis_bytes` (UTF-8 `BasisId`)
pub fn encode_qty(qty: &WireQty) -> Result<Vec<u8>, FormatError> {
    qty.validate()?;
    let mut w = CanonWriter::with_capacity(32 + qty.basis_id.as_str().len());
    w.write_i128(qty.mantissa);
    w.write_u8(qty.scale);
    w.write_u8(qty.kind.tag());
    w.write_u8(qty.source_precision);
    w.write_u8(qty.reporting_scale);
    match qty.currency {
        Some(ccy) => {
            w.write_u8(1);
            w.write_raw(ccy.as_bytes());
        }
        None => {
            w.write_u8(0);
        }
    }
    w.write_basis_id(&qty.basis_id)?;
    encode_frame(
        DurableFormat::FmtQty.tag(),
        FMT_QTY_1_VERSION,
        w.as_bytes(),
        MAX_QTY_BODY_BYTES,
    )
}

/// Decodes a canonical `FMT-QTY-1` `FPLN` frame into a [`WireQty`].
///
/// Refuses bad magic, wrong format kind, version 0 or `> 1`, oversized body length,
/// truncation, trailing bytes, CRC32C mismatch, invalid tags/scales/currency, and
/// malformed `BasisId`.
pub fn decode_qty(bytes: &[u8]) -> Result<WireQty, FormatError> {
    let frame = decode_frame_for_kind(bytes, DurableFormat::FmtQty.tag(), MAX_QTY_BODY_BYTES)?;
    let _dispatch = FMT_QTY_1_POLICY.dispatch(frame.header.version)?;

    let mut r = CanonReader::new(frame.body);
    let mantissa = r.read_i128()?;
    let scale = r.read_u8()?;
    let kind = QuantityKind::from_tag(r.read_u8()?)?;
    let source_precision = r.read_u8()?;
    let reporting_scale = r.read_u8()?;
    let has_ccy = r.read_u8()?;
    let currency = match has_ccy {
        0 => None,
        1 => Some(CurrencyCode::from_bytes(r.read_fixed::<3>()?)?),
        other => {
            return Err(FormatError::InvalidTag {
                field: "fmt_qty_1.has_currency",
                tag: other,
            });
        }
    };
    let basis_id = r.read_basis_id(MAX_QTY_BASIS_BYTES)?;
    r.finish()?;

    WireQty::from_parts(
        mantissa,
        scale,
        kind,
        basis_id,
        source_precision,
        reporting_scale,
        currency,
    )
}

fn escape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use core::fmt::Write;
                let _ = write!(&mut out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}
