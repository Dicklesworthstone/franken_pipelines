//! Test-only `kit-dispatch` fixture codec proving the §39.12–§39.13 N / N-1 / N-2
//! version-dispatch and migration contract while `FMT-QTY-1` and `FMT-TESTLOG-1`
//! are at v1 (BD-013 PR4).
//!
//! `TEST_DISPATCH_KIND_TAG` (`0xFF01`) is **never** registered in [`crate::kit::DURABLE_FORMATS`].
//! - Live reader (`current = 3, min_shipped = 1`):
//!   - `v3` (`N`): decoded directly.
//!   - `v2` (`N - 1`): decoded directly by live reader (`note = None`), migrates losslessly to `v3`.
//!   - `v1` (`N - 2`): refused on live reader with [`FormatError::ArchivedDecoderRequired`].
//!   - `v0` and `v4` (`N + 1`): refused with [`FormatError::UnsupportedVersion`].
//! - Archived v1 decoder (`decode_kit_dispatch_v1_archived`): decodes `v1` bytes explicitly.

use std::collections::BTreeSet;

use fpline_core::class::{ClassifiedOutput, FieldClass, OutputClass, OutputSchema};

use crate::error::FormatError;
use crate::kit::{
    CanonReader, CanonWriter, DispatchVersion, MAX_COLLECTION_ITEMS, MAX_FIELD_BYTES,
    TEST_DISPATCH_KIND_TAG, VersionPolicy, decode_frame_for_kind, encode_frame,
};

/// Maximum body size in bytes for `kit-dispatch` test fixture records.
pub const MAX_KIT_DISPATCH_BODY_BYTES: usize = 4096;

/// Live version-dispatch policy for the test-only `kit-dispatch` fixture (`N = 3`).
pub const KIT_DISPATCH_POLICY: VersionPolicy = VersionPolicy {
    format_name: "kit-dispatch",
    current: 3,
    min_shipped: 1,
};

/// Typed record used by the test-only `kit-dispatch` fixture kind (`Exact`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitDispatchRecord {
    /// Logical record identifier.
    pub record_id: u64,
    /// Exact signed integer payload (`i128`, LE).
    pub value: i128,
    /// Canonical sorted label set (added in v2; empty in v1).
    pub labels: BTreeSet<String>,
    /// Optional human/audit note (added in v3; `None` in v1 and v2).
    pub note: Option<String>,
}

impl ClassifiedOutput for KitDispatchRecord {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_formats::dispatch::KitDispatchRecord",
            authoritative: true,
            fields: vec![
                FieldClass::classified("record_id", OutputClass::Exact),
                FieldClass::classified("value", OutputClass::Exact),
                FieldClass::classified("labels", OutputClass::Exact),
                FieldClass::classified("note", OutputClass::Exact),
            ],
        }
    }
}

/// Decoded `kit-dispatch` record tagged with the wire version it arrived at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedKitDispatch {
    pub wire_version: u16,
    pub record: KitDispatchRecord,
}

impl ClassifiedOutput for DecodedKitDispatch {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_formats::dispatch::DecodedKitDispatch",
            authoritative: true,
            fields: vec![
                FieldClass::classified("wire_version", OutputClass::Exact),
                FieldClass::classified("record", OutputClass::Exact),
            ],
        }
    }
}

/// Encodes a `kit-dispatch` v1 fixture record (`record_id: u64`, `value: i128`).
pub fn encode_kit_dispatch_v1(record_id: u64, value: i128) -> Result<Vec<u8>, FormatError> {
    let mut w = CanonWriter::with_capacity(24);
    w.write_u64(record_id);
    w.write_i128(value);
    encode_frame(
        TEST_DISPATCH_KIND_TAG,
        1,
        w.as_bytes(),
        MAX_KIT_DISPATCH_BODY_BYTES,
    )
}

/// Encodes a `kit-dispatch` v2 fixture record (`record_id: u64`, `value: i128`, canonical `labels`).
pub fn encode_kit_dispatch_v2<'a, I>(
    record_id: u64,
    value: i128,
    labels: I,
) -> Result<Vec<u8>, FormatError>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut w = CanonWriter::with_capacity(64);
    w.write_u64(record_id);
    w.write_i128(value);
    w.write_canonical_set(labels)?;
    encode_frame(
        TEST_DISPATCH_KIND_TAG,
        2,
        w.as_bytes(),
        MAX_KIT_DISPATCH_BODY_BYTES,
    )
}

/// Encodes a `kit-dispatch` v3 fixture record (`record_id`, `value`, canonical `labels`, optional `note`).
pub fn encode_kit_dispatch_v3(rec: &KitDispatchRecord) -> Result<Vec<u8>, FormatError> {
    let mut w = CanonWriter::with_capacity(96);
    w.write_u64(rec.record_id);
    w.write_i128(rec.value);
    w.write_canonical_set(rec.labels.iter().map(String::as_str))?;
    match &rec.note {
        Some(n) => {
            w.write_u8(1);
            w.write_str(n)?;
        }
        None => w.write_u8(0),
    }
    encode_frame(
        TEST_DISPATCH_KIND_TAG,
        3,
        w.as_bytes(),
        MAX_KIT_DISPATCH_BODY_BYTES,
    )
}

/// Live `kit-dispatch` v3 reader implementing the §39.12 N / N-1 dispatch rule:
/// - Accepts v3 (`N`) and v2 (`N - 1`).
/// - Refuses v1 (`N - 2`) with [`FormatError::ArchivedDecoderRequired`].
/// - Refuses v0 and v4+ (`N + 1`) with [`FormatError::UnsupportedVersion`].
pub fn decode_kit_dispatch_live(bytes: &[u8]) -> Result<DecodedKitDispatch, FormatError> {
    let frame = decode_frame_for_kind(bytes, TEST_DISPATCH_KIND_TAG, MAX_KIT_DISPATCH_BODY_BYTES)?;
    let dispatch = KIT_DISPATCH_POLICY.dispatch(frame.header.version)?;

    let mut r = CanonReader::new(frame.body);
    let record_id = r.read_u64()?;
    let value = r.read_i128()?;
    let labels = r.read_canonical_set(MAX_COLLECTION_ITEMS)?;
    let note = match dispatch {
        DispatchVersion::Previous(2) => None,
        DispatchVersion::Current(3) => match r.read_u8()? {
            0 => None,
            1 => Some(r.read_str("kit_dispatch.note", MAX_FIELD_BYTES)?.to_owned()),
            other => {
                return Err(FormatError::InvalidTag {
                    field: "kit_dispatch.has_note",
                    tag: other,
                });
            }
        },
        _ => {
            return Err(FormatError::UnsupportedVersion {
                format: KIT_DISPATCH_POLICY.format_name,
                version: frame.header.version,
                supported_current: KIT_DISPATCH_POLICY.current,
                supported_prev: KIT_DISPATCH_POLICY.previous(),
            });
        }
    };
    r.finish()?;

    Ok(DecodedKitDispatch {
        wire_version: frame.header.version,
        record: KitDispatchRecord {
            record_id,
            value,
            labels,
            note,
        },
    })
}

/// Explicit archived v1 decoder for `kit-dispatch` (§39.13 archived-decoder path).
pub fn decode_kit_dispatch_v1_archived(bytes: &[u8]) -> Result<DecodedKitDispatch, FormatError> {
    let frame = decode_frame_for_kind(bytes, TEST_DISPATCH_KIND_TAG, MAX_KIT_DISPATCH_BODY_BYTES)?;
    if frame.header.version != 1 {
        return Err(FormatError::UnsupportedVersion {
            format: "kit-dispatch-archived-v1",
            version: frame.header.version,
            supported_current: 1,
            supported_prev: None,
        });
    }
    let mut r = CanonReader::new(frame.body);
    let record_id = r.read_u64()?;
    let value = r.read_i128()?;
    r.finish()?;
    Ok(DecodedKitDispatch {
        wire_version: 1,
        record: KitDispatchRecord {
            record_id,
            value,
            labels: BTreeSet::new(),
            note: None,
        },
    })
}
