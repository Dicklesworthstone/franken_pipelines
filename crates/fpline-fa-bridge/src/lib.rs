//! `FMT-OUTBOX-1` neutral money-only accounting outbox, FERC Part 201/352 chart loader,
//! deterministic `ShadowUncertified` executor, and pack computations (`BD-090`).
//!
//! Optional at M0 behind the `D-12` firewall (outside `BD-107` `GATE-DLV-00` and `BD-240`
//! `GATE-RB-05` closures; zero `fpline-books` dependency).
#![forbid(unsafe_code)]

pub mod afudc;
pub mod chart;
pub mod depreciation;
pub mod error;
pub mod key;
pub mod lmdi;
pub mod month;
pub mod native;
pub mod outbox;
pub mod shadow;

pub use afudc::{AfudcInput, AfudcRates, AfudcResult, ExpansionState, build_afudc_post_entry, compute_afudc};
pub use chart::{
    ALLOWED_DIMENSIONS, ChartAccount, ChartOfAccounts, FORBIDDEN_DIMENSIONS, MAX_ACCOUNT_CODE_LEN,
    NormalBalance, StatementSection, validate_dimension_name,
};
pub use depreciation::{
    GroupMonthActivity, GroupMonthResult, ProspectiveRate, build_depreciation_entry,
    build_removal_cost_entry, build_retirement_entry, build_salvage_entry,
    compute_monthly_depreciation, resolve_prospective_rate, run_group_schedule,
};
pub use error::{BridgeError, RefusalExit, RefusalMeta};
pub use key::OutboxKey;
pub use lmdi::{
    AdditiveKind, AdditiveLine, FallbackSplit, LmdiContract, LmdiReport, compute_lmdi_bridge,
    log_mean,
};
pub use outbox::{
    EntryClass, OUTBOX_SCHEMA, OutboxBody, OutboxDocument, OutboxLog, OutboxReceipt,
    OutboxWriteOutcome, PREPARER_SIG_PREFIX, PostEntry, PostingLine, Side, WorkflowIntent,
    WorkpaperBinding, compile_workflow_intent, format_civil_date, format_money_string,
    parse_civil_date_strict, parse_money_string, sign_body_digest,
};
pub use shadow::{BasisState, PeriodStatus, RegisterRow, ShadowExecutor, ShadowFold, TrialBalanceKey, TrialBalanceRow};
