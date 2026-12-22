//! Sans-I/O filing decoders. Successful decoding grants no filing authority.
//!
//! The BD-053 decoders preserve exact source bytes and expose typed refusals.
//! XBRL instances resolve against verified local taxonomy packages. XML/XBRL,
//! taxonomy discovery and physical DBF/FPT decoding are bounded and pure;
//! their supported domains and remaining qualification gaps are in CONTRACT.md.
#![forbid(unsafe_code)]

pub mod dbf;
pub mod sha256;
pub mod taxonomy;
pub mod taxonomy_files;
pub mod xbrl;
pub mod xml;

pub use dbf::{
    DbfCell, DbfField, DbfHeader, DbfLimits, DbfRecord, DbfTable, DbfValue,
    DecodeError, DecodeErrorKind, Dialect, ExactDecimal, FieldType, FptHeader,
    InputFile, MemoBlock, Resource, decode_dbf, decode_dbf_with_limits,
};
pub use taxonomy::{
    PinnedResource, PinnedTaxonomyPackage, TaxonomyError, TaxonomyLimits,
    TaxonomySet, package_manifest_sha256,
};
pub use xbrl::{
    XBRL_PARSER_ID, XBRL_PARSER_VERSION, XbrlDocument, XbrlError, XbrlErrorKind,
    XbrlLimits, decode_xbrl, decode_xbrl_with_limits,
};

pub const DBF_PARSER_ID: &str = "fpline-xbrl.dbf";
pub const DBF_PARSER_VERSION: &str = "1";
