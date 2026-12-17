//! Source-backed movement ceilings through retained eTariff, BLS and Notice bytes.
//! All issuer acts and captures are synthetic integration evidence, never an
//! official notice cohort, qualification receipt or authorization to charge.
#![cfg(feature = "m0")]

#[path = "filing_capture_plan/mod.rs"] mod filing_capture_plan;
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;
#[cfg(feature = "m1")]
#[path = "filing_ceiling/capture.rs"] mod capture;
#[path = "filing_ceiling/resolve.rs"] mod resolve;
#[path = "filing_ceiling/rpc.rs"] mod rpc;
#[path = "filing_ceiling/index_known_answer.rs"] mod index_known_answer;

use fpline_tariff::{CeilingComparison, DecreaseDisposition, MovementChange};
include!("filing_ceiling/setup.rs");

fn setup(case: Case) -> Setup {
    fixture::paired(case, None).0
}
