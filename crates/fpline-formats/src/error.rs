//! Unified typed S0 error enum for `fpline-formats` (BD-013).
//!
//! `fpline-formats` is an S0 library with no product verbs and never emits
//! product `FPLINE-REF-*` refusal codes; higher-layer services map these typed
//! errors to their registered refusal codes.

use core::fmt;

/// Typed codec error returned on any malformed, corrupt, non-canonical, or
/// unsupported-version wire input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatError {
    /// First four bytes were not the `FPLN` wire magic.
    BadMagic { got: [u8; 4] },
    /// Input ended before the header or declared body/field length completed.
    Truncated { expected: usize, actual: usize },
    /// Extra unconsumed bytes remained after the declared frame or record ended.
    TrailingBytes { expected: usize, actual: usize },
    /// Declared length exceeded the format's maximum allowed bound (refused before allocation).
    LengthExceedsBound { declared: u64, max: usize },
    /// Recomputed Castagnoli CRC32C differed from the frame header checksum.
    CrcMismatch { expected: u32, actual: u32 },
    /// Frame carried a different format kind tag than the requested decoder expects.
    FormatKindMismatch { expected: u16, actual: u16 },
    /// Unregistered format kind identifier.
    UnknownFormatKind { kind: u16 },
    /// Format version is 0 or newer than the live decoder's current version `N`.
    UnsupportedVersion {
        format: &'static str,
        version: u16,
        supported_current: u16,
        supported_prev: Option<u16>,
    },
    /// Format version is older than `N - 1` and must be decoded by an archived §39.13 decoder.
    ArchivedDecoderRequired {
        format: &'static str,
        version: u16,
        live_min_version: u16,
    },
    /// Set or map keys were not in strict ascending canonical byte order.
    NonCanonicalOrder { context: &'static str },
    /// Duplicate key or member detected in canonical map or set.
    DuplicateKey { context: &'static str },
    /// Canonical JSON/NDJSON byte representation did not match strict canonical serialization.
    NonCanonicalEncoding { detail: &'static str },
    /// Canonical float field contained `NaN` or `-0.0` (§43.4).
    InvalidFloat { detail: &'static str },
    /// String payload was not valid UTF-8.
    InvalidUtf8 { field: &'static str },
    /// Unrecognized enum tag byte on the wire.
    InvalidTag { field: &'static str, tag: u8 },
    /// Scale exceeded maximum supported decimal scale.
    InvalidScale { field: &'static str, scale: u8, max: u8 },
    /// Currency presence or ISO 4217 code violated FMT-QTY-1 rules.
    InvalidCurrency { detail: &'static str },
    /// Embedded `BasisId` failed `fpline-core` validation.
    InvalidBasis { detail: String },
    /// Required wire/protocol field was absent.
    MissingField { field: &'static str },
    /// Deprecated or forbidden wire field appeared (e.g., top-level `seed_commitment`).
    ForbiddenField { field: &'static str },
    /// Computed content digest did not match the declared digest field.
    DigestMismatch { field: &'static str },
    /// Structural parse error in a text/NDJSON or binary payload.
    MalformedPayload { detail: String },
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic { got } => write!(
                f,
                "bad FPLN magic: got {:02x} {:02x} {:02x} {:02x}",
                got[0], got[1], got[2], got[3]
            ),
            Self::Truncated { expected, actual } => {
                write!(f, "truncated wire input: expected at least {expected} bytes, got {actual}")
            }
            Self::TrailingBytes { expected, actual } => {
                write!(f, "trailing wire bytes: expected exactly {expected} bytes, got {actual}")
            }
            Self::LengthExceedsBound { declared, max } => {
                write!(f, "declared length {declared} exceeds maximum bound {max}")
            }
            Self::CrcMismatch { expected, actual } => {
                write!(f, "CRC32C mismatch: header 0x{expected:08x}, computed 0x{actual:08x}")
            }
            Self::FormatKindMismatch { expected, actual } => {
                write!(f, "format kind mismatch: expected 0x{expected:04x}, got 0x{actual:04x}")
            }
            Self::UnknownFormatKind { kind } => write!(f, "unknown format kind 0x{kind:04x}"),
            Self::UnsupportedVersion {
                format,
                version,
                supported_current,
                supported_prev,
            } => write!(
                f,
                "unsupported version {version} for {format} (live supports current={supported_current}, prev={supported_prev:?})"
            ),
            Self::ArchivedDecoderRequired {
                format,
                version,
                live_min_version,
            } => write!(
                f,
                "archived decoder required for {format} v{version} (live reader minimum is v{live_min_version})"
            ),
            Self::NonCanonicalOrder { context } => {
                write!(f, "non-canonical key order in {context}")
            }
            Self::DuplicateKey { context } => write!(f, "duplicate key in {context}"),
            Self::NonCanonicalEncoding { detail } => {
                write!(f, "non-canonical encoding: {detail}")
            }
            Self::InvalidFloat { detail } => write!(f, "invalid canonical float: {detail}"),
            Self::InvalidUtf8 { field } => write!(f, "invalid UTF-8 in field `{field}`"),
            Self::InvalidTag { field, tag } => write!(f, "invalid tag {tag} in field `{field}`"),
            Self::InvalidScale { field, scale, max } => {
                write!(f, "invalid scale {scale} in `{field}` (max {max})")
            }
            Self::InvalidCurrency { detail } => write!(f, "invalid currency: {detail}"),
            Self::InvalidBasis { detail } => write!(f, "invalid basis_id: {detail}"),
            Self::MissingField { field } => write!(f, "missing required field `{field}`"),
            Self::ForbiddenField { field } => write!(f, "forbidden field `{field}`"),
            Self::DigestMismatch { field } => write!(f, "digest mismatch in field `{field}`"),
            Self::MalformedPayload { detail } => write!(f, "malformed payload: {detail}"),
        }
    }
}

impl std::error::Error for FormatError {}
