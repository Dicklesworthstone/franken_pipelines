//! Sans-I/O filing decoders. Successful decoding grants no filing authority.
//!
//! The first BD-053 increment implements the fixed-width FoxPro DBF/FPT subset
//! documented in CONTRACT.md. XBRL and taxonomy decoding are not implemented.
#![forbid(unsafe_code)]

pub mod dbf;

pub use dbf::{
    DbfCell, DbfField, DbfHeader, DbfLimits, DbfRecord, DbfTable, DbfValue,
    DecodeError, DecodeErrorKind, Dialect, ExactDecimal, FieldType, FptHeader,
    InputFile, MemoBlock, Resource, decode_dbf, decode_dbf_with_limits,
};

pub const DBF_PARSER_ID: &str = "fpline-xbrl.dbf";
pub const DBF_PARSER_VERSION: &str = "1";
