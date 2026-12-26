//! Admitted M0 Trench structured-concurrency runtime on `asupersync` 0.7.0 at FD-AS-00's git revision (BD-022, BD-950).
//!
//! Confines `asupersync::Cx` per D-27, defines the §39.9 region tree and capability rows,
//! enforces Spork supervision (`one_for_one` node, `rest_for_one` storage, 5 restarts/60 s),
//! models the §39.9 budget table and batch-id status reconciliation, and provides the single
//! shared `publish_durable` persistence helper used by `fpline-ledger` (BD-023) and
//! `fpline-object` (BD-024).
#![forbid(unsafe_code)]

pub mod budget;
pub mod caps;
pub mod fs_ops;
pub mod region;
pub mod storage;
#[cfg(unix)]
pub mod unix_peer;

pub use asupersync::cx::Cx;
pub use asupersync::runtime::{Runtime, RuntimeBuilder};
pub use asupersync::types::{Budget, Time};

/// Query the kernel-authenticated effective UID of the connected peer on a local Unix socket
/// via `asupersync` (`SO_PEERCRED` on Linux, `getpeereid` on macOS/BSD), without `unsafe`.
///
/// Caller contract: `stream` must be a connected, blocking `UnixStream` without concurrent I/O
/// on shared duplicates because `asupersync::net::unix::UnixStream::from_std` transiently sets
/// `O_NONBLOCK` on the open file description before this helper restores blocking mode.
#[cfg(any(
    target_os = "linux",
    target_os = "macos",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
))]
pub fn unix_peer_uid(stream: &std::os::unix::net::UnixStream) -> std::io::Result<u32> {
    let cloned = stream.try_clone()?;
    let cred = match asupersync::net::unix::UnixStream::from_std(cloned) {
        Ok(async_stream) => {
            let res = async_stream.peer_cred();
            drop(async_stream);
            res
        }
        Err(e) => {
            let _ = stream.set_nonblocking(false);
            return Err(e);
        }
    };
    let restore = stream.set_nonblocking(false);
    let c = cred?;
    restore?;
    if c.uid == u32::MAX || (c.gid == u32::MAX && c.pid == Some(0)) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotConnected,
            "unix socket peer credentials unavailable (unconnected socket)",
        ));
    }
    Ok(c.uid)
}

#[cfg(all(
    unix,
    not(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    ))
))]
pub fn unix_peer_uid(_stream: &std::os::unix::net::UnixStream) -> std::io::Result<u32> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "unix_peer_uid unsupported on this unix target",
    ))
}

/// Query the current process's kernel-authenticated effective UID via an anonymous Unix socket
/// pair (`asupersync::net::unix::UnixStream::pair`), without `unsafe`.
#[cfg(any(
    target_os = "linux",
    target_os = "macos",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
))]
pub fn current_euid() -> std::io::Result<u32> {
    let (a, _b) = asupersync::net::unix::UnixStream::pair()?;
    let c = a.peer_cred()?;
    if c.uid == u32::MAX || (c.gid == u32::MAX && c.pid == Some(0)) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotConnected,
            "unix socketpair peer credentials unavailable",
        ));
    }
    Ok(c.uid)
}

#[cfg(all(
    unix,
    not(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    ))
))]
pub fn current_euid() -> std::io::Result<u32> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "current_euid unsupported on this unix target",
    ))
}

/// Execute `f` synchronously inside a single-threaded `asupersync` runtime with a live root `Cx`.
pub fn with_root_cx<R>(f: impl FnOnce(&Cx) -> R) -> Result<R, String> {
    let runtime = RuntimeBuilder::current_thread()
        .build()
        .map_err(|e| format!("failed to build asupersync current-thread runtime: {e}"))?;
    runtime.block_on(async {
        let root = Cx::current()
            .ok_or_else(|| "asupersync runtime block_on did not install a root Cx".to_owned())?;
        Ok(f(&root))
    })
}
pub use budget::{
    BatchLookupError, BatchStatus, BatchStatusLedger, BudgetClass, CommitOutcome,
    DURABLE_COMMIT_DEADLINE_MS, DURABLE_COMMIT_PRIORITY, EPISODIC_COMMIT_DEADLINE_MS,
    EpisodicBuffer, RuntimeRefusal, RuntimeRefusalCode, SIMWORKER_CORES, SIMWORKER_DEADLINE_SECS,
    SIMWORKER_MEMORY_BYTES, SimworkerRunOutcome, evaluate_simworker_budget,
};
pub use caps::{
    CapabilityDenied, CapabilityKind, CapabilityRow, CombinerCaps, EffectCaps, EngineRunCaps,
    EpisodeHostCaps, HarvestCaps, LawCaps, LedgerWriterCaps, ObjectStoreCaps, OperationsCaps,
    ProjectionCaps, RegionKind, SearchCaps, SubprocessBridgeCaps, combiner_cx, effect_cx,
    harvest_cx, law_cx, ledger_writer_cx, narrow_cx, object_store_cx, operations_cx,
    projection_cx,
};
pub use region::{
    ChildFailure, DoctorSnapshot, MAX_RESTARTS_PER_WINDOW, NodeSupervisor, ProjectionStatus,
    RESTART_WINDOW_SECS, RegionFailureTrace, SupervisorTopology, TraceEvent, WriterStatus,
};
pub use storage::{
    BackendManifest, BackendSupportStatus, DurabilityClass, DurableFs, DurableName, FlushMode,
    IntegrityCheck, OsDurableFs, PersistFault, crc32c_portable, publish_durable,
    publish_durable_with_fs, unlink_durable, unlink_durable_with_fs,
};
