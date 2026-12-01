//! Sans-I/O filing decoders. Successful decoding grants no filing authority.
//!
//! The BD-053 decoders preserve exact source bytes and expose typed refusals.
//! The bounded XML substrate supports the filing/taxonomy decoding layers;
//! physical DBF/FPT decoding and its validity domain are documented in CONTRACT.md.
#![forbid(unsafe_code)]

pub mod dbf;
pub mod sha256;
pub mod taxonomy;
pub mod xml;

pub use dbf::{
    DbfCell, DbfField, DbfHeader, DbfLimits, DbfRecord, DbfTable, DbfValue,
    DecodeError, DecodeErrorKind, Dialect, ExactDecimal, FieldType, FptHeader,
    InputFile, MemoBlock, Resource, decode_dbf, decode_dbf_with_limits,
};

pub const DBF_PARSER_ID: &str = "fpline-xbrl.dbf";
pub const DBF_PARSER_VERSION: &str = "1";
