//! `fpline-service` (`fplined`, Layer H, BD-046): local Unix-socket daemon and harvester
//! integrating the Layer-R Trench (`fpline-runtime`, `fpline-object`, `fpline-ledger`,
//! `fpline-projection`), session credentials, durable idempotency, doctor, and reviewed repair.
#![forbid(unsafe_code)]

pub mod clock;
#[cfg(feature = "role-scorer")]
pub mod gym_storage;
#[cfg(feature = "role-scorer")]
pub mod scored;
#[cfg(feature = "m1")]
pub mod gym_gateway;
#[cfg(feature = "m1")]
mod books;
#[cfg(feature = "m1")]
pub mod books_export;
#[cfg(feature = "m1")]
pub mod decision_evidence;
#[cfg(feature = "m1")]
pub mod station_capture;
#[cfg(feature = "m1")]
mod meters;
#[cfg(feature = "m1")]
mod liquids;
#[cfg(feature = "m3")]
mod linepack;
#[cfg(any(feature = "m0", feature = "m3"))]
mod refusals;
mod check_twins;
#[cfg(feature = "m0")]
pub mod cos_store;
pub mod daemon;
mod domain_verbs;
mod ebb_posture;
#[cfg(feature = "m0")]
mod archive_monitor;
mod gate_verbs;
#[cfg(feature = "m0")]
mod ratebase_closure;
#[cfg(feature = "m0")]
pub mod harvester;
mod filing_page;
#[cfg(feature = "m0")]
mod page520_filings;
#[cfg(feature = "m0")]
mod page700_filings;
#[cfg(feature = "m0")]
mod page700_restated;
#[cfg(feature = "m0")]
mod stored_filings;
mod filing_read;
#[cfg(feature = "m0")]
mod filing_query;
#[cfg(feature = "m0")]
pub mod filing_store;
#[cfg(feature = "m0")]
pub mod legal_store;
#[cfg(feature = "m0")]
pub mod filing_access;
#[cfg(feature = "m0")]
pub mod forecast_verify;
#[cfg(feature = "m0")]
pub mod forecast_filing;
#[cfg(feature = "m0")]
pub mod forecast_wngsr;
#[cfg(feature = "m0")]
pub mod forecast_skill;
#[cfg(feature = "m0")]
pub mod forecast_log;
#[cfg(feature = "m0")]
pub mod filing_config;
#[cfg(all(feature = "m0", unix))]
pub mod filing_config_io;
#[cfg(feature = "m0")]
pub mod cos_compute;
#[cfg(feature = "m0")]
pub mod census_capture;
#[cfg(feature = "m0")]
mod census_inputs;
#[cfg(feature = "m0")]
mod census_resolve;
#[cfg(feature = "m0")]
mod census_wire;
#[cfg(feature = "m0")]
mod census_compute;
#[cfg(all(feature = "m0", feature = "m1"))]
mod retention;
#[cfg(all(feature = "m0", feature = "m1"))]
pub mod tariff_capture;
#[cfg(all(feature = "m0", feature = "m1"))]
pub mod fuel_manifest;
#[cfg(feature = "m0")]
pub mod stamp_xbrl;
#[cfg(feature = "m0")]
pub mod workpaper_capture;
#[cfg(feature = "m0")]
mod workpaper_inputs;
#[cfg(feature = "m0")]
mod workpaper_resolve;
#[cfg(feature = "m0")]
mod workpaper_wire;
#[cfg(feature = "m0")]
mod workpaper_compute;
#[cfg(feature = "m0")]
pub mod index_capture;
#[cfg(feature = "m0")]
mod index_known_answer;
#[cfg(feature = "m0")]
pub mod notice_history_capture;
#[cfg(feature = "m0")]
mod notice_history;
#[cfg(feature = "m0")]
pub mod ror_compute;
#[cfg(feature = "m0")]
pub mod ror_store;
#[cfg(feature = "m0")]
pub mod fuel_inputs;
#[cfg(feature = "m0")]
pub mod fuel_cer;
#[cfg(feature = "m0")]
pub mod keystone_inputs;
#[cfg(feature = "m0")]
pub mod pct_inputs;
#[cfg(feature = "m0")]
pub mod rev_cos_inputs;
#[cfg(feature = "m0")]
pub mod notice_inputs;
#[cfg(feature = "m0")]
mod notice_known_answer;
#[cfg(feature = "m0")]
mod notice_known_answer_wire;
#[cfg(feature = "m0")]
mod notice_known_answer_compute;
#[cfg(feature = "m0")]
mod reghazard_verbs;
#[cfg(feature = "m0")]
pub mod ceiling_inputs;
#[cfg(feature = "m0")]
mod ceiling_compute;
#[cfg(feature = "m0")]
mod ceiling_wire;
#[cfg(feature = "m0")]
mod rev_cos_compute;
#[cfg(feature = "m0")]
mod rev_cos_wire;
#[cfg(feature = "m0")]
mod pct_compute;
#[cfg(feature = "m0")]
mod pct_wire;
#[cfg(feature = "m0")]
mod keystone_compute;
#[cfg(feature = "m0")]
mod keystone_wire;
#[cfg(feature = "m0")]
mod fuel_cer_wire;
#[cfg(feature = "m0")]
mod fuel_compute;
#[cfg(feature = "m0")]
mod fuel_wire;
#[cfg(feature = "m0")]
mod filing_wire;
#[cfg(feature = "m0")]
pub mod harvest_store;
#[cfg(all(feature = "m0", feature = "m1"))]
pub mod ebb_ioc;
#[cfg(all(feature = "m0", feature = "m1"))]
pub mod firm;
#[cfg(feature = "m0")]
pub mod harvest_transport;
#[cfg(feature = "m0")]
pub mod wngsr_store;
pub mod idempotency;
mod meas_ep;
mod question_verbs;
mod unit_verbs;
pub mod session;
pub mod socket;
#[cfg(feature = "m0")]
mod witness_verbs;
#[cfg(feature = "m0")]
mod witness_verbs_w24;
#[cfg(feature = "m0")]
mod witness_verbs_w25;
#[cfg(feature = "m0")]
mod witness_verbs_w26;

pub use daemon::{CertificateRecord, ProcessRole, ServiceNode, ServiceReply, ServiceRequest};
#[cfg(feature = "m0")]
pub use harvester::{
    DefaultHarvesterTransport, HarvestItemOutcome, HarvestRunReport, HarvestTransport,
    HarvestWorkItem, HarvesterConfig, HarvesterEngine, LoopbackHttpTransport, PinnedCurlTransport,
    TransportResponse,
};
#[cfg(feature = "m0")]
pub use filing_access::{FilingReadConfig, FilingReader};
#[cfg(feature = "m0")]
pub use filing_config::{FilingConfigError, FilingDeploymentConfig};
#[cfg(feature = "m0")]
pub use forecast_filing::{FilingForecastLaw, FilingForecastMeasure, FilingForecastObservation, FilingForecastSource,
    FilingForecastTarget, FilingSupport};
#[cfg(feature = "m0")]
pub use workpaper_capture::WorkpaperKnownAnswer;
#[cfg(feature = "m0")]
pub use index_capture::IndexKnownAnswer;
#[cfg(feature = "m0")]
pub use notice_history_capture::NoticeHistoryKnownAnswer;
#[cfg(feature = "m0")]
pub use cos_compute::{Page700InputSet, Page700MappingSelector};
#[cfg(feature = "m0")]
pub use ror_compute::{ReturnPopulationInput, ReturnPopulationSelector};
#[cfg(feature = "m0")]
pub use fuel_inputs::{CrossScheduleInput, CrossScheduleSource, FuelInputError, ResolvedCrossSchedule};
#[cfg(feature = "m0")]
pub use keystone_inputs::{KeystoneInput, KeystoneInputError, KeystoneSpec, KeystoneYearSpec};
pub use idempotency::{IdempotencyDecision, IdempotencyTable, StoredIdempotencyRecord};
pub use session::{
    AuthError, CallerSurface, ServiceRoleCap, SessionAuthority, SessionCredential, VerifiedSession,
};
pub use socket::{
    DEFAULT_PEER_IO_TIMEOUT, handle_connection, handle_connection_with_timeout, serve_unix_socket,
    serve_unix_socket_with_timeout,
};
