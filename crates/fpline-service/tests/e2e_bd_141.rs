//! BD-141. Exercise both guarded, reopened index layouts through the real CLI.
#![cfg(all(unix, feature = "m0", feature = "m1"))]
#![forbid(unsafe_code)]
#[path = "firm/captures.rs"]
mod captures;
#[path = "../../fpline-harvest/tests/ebb_ioc/common.rs"]
mod common;
#[path = "firm/filings.rs"]
mod filings;
#[path = "firm/ladder.rs"]
mod ladder;
#[path = "ebb_ioc/proof.rs"]
mod proof;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"]
mod source_common;
#[path = "firm/witness.rs"]
mod witness;

include!("firm/pilot.rs");
