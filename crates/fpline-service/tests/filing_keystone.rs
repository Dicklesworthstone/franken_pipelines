//! BD-080/092 source integration over real governed captures, DBF/XBRL
//! extraction and retained filing authority. Every byte and admission in this
//! fixture is synthetic regression evidence, never a qualified issuer or KA.
#![cfg(feature = "m0")]

#[path = "filing_capture_plan/mod.rs"] mod filing_capture_plan;
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;
#[path = "filing_config_common/mod.rs"] mod owner_config;
#[path = "filing_keystone/filings.rs"] mod filings;
#[path = "filing_keystone/resolve.rs"] mod resolve;
#[path = "filing_keystone/codec.rs"] mod codec;
#[path = "filing_keystone/rpc.rs"] mod rpc;

use fpline_regscreen::keystone::KeystoneError;
use fpline_service::keystone_inputs::decode_keystone_input;
use fpline_time::Month;
use fpline_units::Rational;

include!("filing_keystone/setup.rs");
