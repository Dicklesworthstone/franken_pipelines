//! BD-138. Only synthetic evidence. An offline daemon process role is
//! reopened after governed capture. Each CLI call crosses a real Unix socket.
#![cfg(all(unix, feature = "m0", feature = "m1"))]
#![forbid(unsafe_code)]
#[path = "firm/captures.rs"]
mod captures;
#[path = "../../fpline-harvest/tests/cer_common/mod.rs"]
mod cer_common;
#[path = "../../fpline-harvest/tests/ebb_ioc/common.rs"]
mod common;
#[path = "firm/evidence.rs"]
mod evidence;
#[path = "firm/filings.rs"]
mod filings;
#[path = "firm/liquids.rs"]
mod liquids;
#[path = "ebb_ioc/proof.rs"]
mod proof;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"]
mod source_common;
#[path = "firm/witness.rs"]
mod witness;

include!("firm/pilot.rs");
