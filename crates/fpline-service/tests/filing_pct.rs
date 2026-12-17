//! Source-backed signed PCT from actual eTariff/XBRL parsers and durable owners.
//! Every capture and issuer interpretation is synthetic regression evidence.
//! These fixtures establish neither official tariff authority nor a KA pass.
#![cfg(feature = "m0")]

#[path = "filing_capture_plan/mod.rs"] mod filing_capture_plan;
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;
#[path = "legal_store/fixture.rs"] #[allow(dead_code)] mod legal_fixture;
#[path = "filing_pct/sources.rs"] mod sources;
#[path = "filing_pct/resolve.rs"] mod resolve;
#[path = "filing_pct/rpc.rs"] mod rpc;
#[path = "filing_pct/index_known_answer.rs"] mod index_known_answer;

use fpline_core::WorldId;
use fpline_regscreen::pct::{PctRole, PctUndecidableReason};
use fpline_units::Rational;
include!("filing_pct/setup.rs");
#[path = "filing_pct/discovery.rs"] mod discovery;
