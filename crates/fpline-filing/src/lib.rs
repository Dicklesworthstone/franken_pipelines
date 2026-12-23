//! Source-bound filing interpretation, with exact values and explicit gaps.
//!
//! Pure parsers and schedule mappings consume pinned bytes. Loading a mapping
//! validates its contract; it does not qualify an official taxonomy or confer
//! filing authority. Admission requires the separate source-owner handoff.
#![forbid(unsafe_code)]

pub mod admission;
pub mod annual;
pub mod bls;
pub mod boundary_coverage;
pub mod dbf;
pub mod ecfr;
pub mod etariff;
pub mod extract;
pub mod ingest_codec;
pub mod lexical;
pub mod mapping;
pub mod quarters;
pub mod reg_quote;
pub mod score_codec;
pub mod staff_roe_codec;
pub mod untrusted_ingest;
pub mod vault_codec;
pub mod vintage_codec;
pub mod w26_bridge;
pub mod witness_codec;
