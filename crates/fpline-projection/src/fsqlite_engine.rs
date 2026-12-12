//! Pinned `fsqlite` SQL + B-tree projection backend (`INT-FSQL-01`).
//!
//! Opens every connection through `ConnectionEnv::new_with_root_cx` on a dedicated
//! 16 MiB-stack worker thread (preventing debug-build parser/VDBE stack overflows on
//! default 2 MiB test threads while keeping `Connection` single-thread owned),
//! stores all indexed exact decimals strictly as 16-byte `BLOB` keys
//! (`OrderedDecimalKey`), never mixes INTEGER/REAL into decimal key columns, and
//! performs all sums and averages in Rust with checked `i128` arithmetic.

use std::collections::BTreeMap;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, JoinHandle, Thread};

use fsqlite::{Connection, ConnectionEnv, Row, RuntimeConfig, SqliteValue};
use fsqlite_types::cx::Cx as FsqliteCx;

use crate::keys::{ExactAggregate, OrderedDecimalKey, RegisteredScale, checked_aggregate_i128};
use crate::model::{
    EpisodeLeaderboardQuery, EpisodeLeaderboardRow, FilingFactRow, FilingQuery, MeasVintageQuery,
    MeasVintageRow, PeriodCloseRow, ProjectionBatch, ProjectionCut, ProjectionError,
    ProjectionEvent, TariffTextRow, compute_canonical_digest_full, tokenize_text,
};
use crate::snapshot::{DecodedSnapshot, encode_verified_snapshot_full};

/// Dedicated worker stack size (16 MiB) for unoptimized debug-mode `fsqlite` SQL execution.
const FSQLITE_WORKER_STACK_BYTES: usize = 16 * 1024 * 1024;

/// Minimal current-thread future poller with heap-pinned future (`#![forbid(unsafe_code)]`).
#[inline(never)]
fn block_on_inline<F: Future>(future: F) -> F::Output {
    struct ThreadWaker {
        thread: Thread,
        notified: AtomicBool,
    }

    impl Wake for ThreadWaker {
        fn wake(self: Arc<Self>) {
            self.wake_by_ref();
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.notified.store(true, Ordering::Release);
            self.thread.unpark();
        }
    }

    let tw = Arc::new(ThreadWaker {
        thread: thread::current(),
        notified: AtomicBool::new(false),
    });
    let waker = Waker::from(Arc::clone(&tw));
    let mut cx = Context::from_waker(&waker);
    let mut fut = Box::pin(future);
    loop {
        if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
            return out;
        }
        while !tw.notified.swap(false, Ordering::AcqRel) {
            thread::park();
        }
    }
}

const SCHEMA_SQL: &str = "\
CREATE TABLE IF NOT EXISTS projection_hwm (
    context TEXT PRIMARY KEY,
    seq INTEGER NOT NULL,
    batch_digest BLOB NOT NULL
);
CREATE TABLE IF NOT EXISTS filing_facts (
    fact_id TEXT PRIMARY KEY,
    context TEXT NOT NULL,
    seq INTEGER NOT NULL,
    company_id TEXT NOT NULL,
    form_kind TEXT NOT NULL,
    report_year INTEGER NOT NULL,
    schedule TEXT NOT NULL,
    line_code TEXT NOT NULL,
    account TEXT NOT NULL,
    amount_key BLOB NOT NULL,
    amount_mantissa_text TEXT NOT NULL,
    amount_scale INTEGER NOT NULL,
    amount_unit TEXT NOT NULL,
    source_cas_digest BLOB NOT NULL,
    effective_utc_ns INTEGER NOT NULL,
    decision_utc_ns INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_filing_facts_amount ON filing_facts (amount_key, fact_id);
CREATE TABLE IF NOT EXISTS tariff_docs (
    tariff_id TEXT PRIMARY KEY,
    context TEXT NOT NULL,
    seq INTEGER NOT NULL,
    pipeline_id TEXT NOT NULL,
    section_id TEXT NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    effective_utc_ns INTEGER NOT NULL,
    source_cas_digest BLOB NOT NULL
);
CREATE TABLE IF NOT EXISTS meas_vintages (
    claim_id TEXT PRIMARY KEY,
    context TEXT NOT NULL,
    seq INTEGER NOT NULL,
    point_id TEXT NOT NULL,
    gas_day TEXT NOT NULL,
    vintage INTEGER NOT NULL,
    superseded_by INTEGER,
    qty_key BLOB NOT NULL,
    qty_mantissa_text TEXT NOT NULL,
    qty_scale INTEGER NOT NULL,
    qty_unit TEXT NOT NULL,
    qty_basis TEXT NOT NULL,
    source_cas_digest BLOB NOT NULL,
    record_digest BLOB NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_meas_vintages_qty ON meas_vintages (qty_key, claim_id);
CREATE TABLE IF NOT EXISTS period_closes (
    close_id TEXT PRIMARY KEY,
    context TEXT NOT NULL,
    seq INTEGER NOT NULL,
    period TEXT NOT NULL,
    close_policy_id TEXT NOT NULL,
    vintage INTEGER NOT NULL,
    physical_status TEXT NOT NULL,
    evidence_status TEXT NOT NULL,
    title_status TEXT NOT NULL,
    tracker_status TEXT NOT NULL,
    settlement_status TEXT NOT NULL,
    imbalance_mantissa_text TEXT NOT NULL,
    imbalance_scale INTEGER NOT NULL,
    imbalance_unit TEXT NOT NULL,
    source_cas_digest BLOB NOT NULL
);
CREATE TABLE IF NOT EXISTS episode_leaderboard (
    episode_id TEXT PRIMARY KEY,
    context TEXT NOT NULL,
    seq INTEGER NOT NULL,
    campaign_id TEXT NOT NULL,
    episode_bundle_root BLOB NOT NULL,
    campaign_manifest_digest BLOB NOT NULL,
    scorer_receipt_id TEXT NOT NULL,
    scorer_receipt_digest BLOB NOT NULL,
    seed_commitment BLOB NOT NULL,
    score_key BLOB NOT NULL,
    score_mantissa_text TEXT NOT NULL,
    score_scale INTEGER NOT NULL,
    score_unit TEXT NOT NULL,
    aborted_reason TEXT
);
CREATE INDEX IF NOT EXISTS idx_episode_leaderboard_score ON episode_leaderboard (score_key, episode_id);
";

enum WorkerCmd {
    Clear {
        reply: Sender<Result<(), ProjectionError>>,
    },
    ApplyBatch {
        facts: Vec<(OrderedDecimalKey, FilingFactRow)>,
        tariffs: Vec<TariffTextRow>,
        meas: Vec<(OrderedDecimalKey, MeasVintageRow)>,
        closes: Vec<PeriodCloseRow>,
        episodes: Vec<(OrderedDecimalKey, EpisodeLeaderboardRow)>,
        context: String,
        seq: u64,
        batch_digest: [u8; 32],
        reply: Sender<Result<(), ProjectionError>>,
    },
    QueryFilingFacts {
        query: FilingQuery,
        window: Option<(u64, u32)>,
        amount_scale: RegisteredScale,
        reply: Sender<Result<Vec<FilingFactRow>, ProjectionError>>,
    },
    SearchTariffs {
        query_text: String,
        reply: Sender<Result<Vec<TariffTextRow>, ProjectionError>>,
    },
    QueryMeasVintages {
        query: MeasVintageQuery,
        amount_scale: RegisteredScale,
        reply: Sender<Result<Vec<MeasVintageRow>, ProjectionError>>,
    },
    QueryPeriodCloses {
        period: Option<String>,
        reply: Sender<Result<Vec<PeriodCloseRow>, ProjectionError>>,
    },
    QueryEpisodeLeaderboard {
        query: EpisodeLeaderboardQuery,
        amount_scale: RegisteredScale,
        reply: Sender<Result<Vec<EpisodeLeaderboardRow>, ProjectionError>>,
    },
    RestoreSnapshot {
        facts: Vec<(OrderedDecimalKey, FilingFactRow)>,
        tariffs: Vec<TariffTextRow>,
        meas: Vec<(OrderedDecimalKey, MeasVintageRow)>,
        closes: Vec<PeriodCloseRow>,
        episodes: Vec<(OrderedDecimalKey, EpisodeLeaderboardRow)>,
        hwm: BTreeMap<String, (u64, [u8; 32])>,
        reply: Sender<Result<(), ProjectionError>>,
    },
    InjectDrift {
        fact_id: String,
        corrupted_account: String,
        reply: Sender<Result<(), ProjectionError>>,
    },
}

/// Owns the single-threaded `!Send` `fsqlite::Connection` on a 16 MiB-stack worker thread.
struct FsqliteWorker {
    tx: Option<Sender<WorkerCmd>>,
    handle: Option<JoinHandle<()>>,
}

impl FsqliteWorker {
    fn spawn(root_cx: FsqliteCx) -> Result<Self, ProjectionError> {
        let (tx, rx): (Sender<WorkerCmd>, Receiver<WorkerCmd>) = mpsc::channel();
        let (init_tx, init_rx) = mpsc::channel::<Result<(), ProjectionError>>();

        let handle = thread::Builder::new()
            .name("fpline-fsqlite".to_owned())
            .stack_size(FSQLITE_WORKER_STACK_BYTES)
            .spawn(move || {
                let open_conn = |cx: &FsqliteCx| -> Result<Connection, ProjectionError> {
                    let env = ConnectionEnv::new_with_root_cx(RuntimeConfig::default(), cx);
                    let conn = block_on_inline(Connection::open_with_env(":memory:", env))
                        .map_err(|e| ProjectionError::Backend {
                            detail: format!("fsqlite open_with_env failed: {e}"),
                        })?;
                    block_on_inline(conn.execute_batch(SCHEMA_SQL)).map_err(|e| {
                        ProjectionError::Backend {
                            detail: format!("fsqlite schema init failed: {e}"),
                        }
                    })?;
                    Ok(conn)
                };

                let mut conn = match open_conn(&root_cx) {
                    Ok(c) => {
                        let _ = init_tx.send(Ok(()));
                        c
                    }
                    Err(e) => {
                        let _ = init_tx.send(Err(e));
                        return;
                    }
                };

                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        WorkerCmd::Clear { reply } => {
                            let res = open_conn(&root_cx).map(|c| {
                                conn = c;
                            });
                            let _ = reply.send(res);
                        }
                        WorkerCmd::ApplyBatch {
                            facts,
                            tariffs,
                            meas,
                            closes,
                            episodes,
                            context,
                            seq,
                            batch_digest,
                            reply,
                        } => {
                            let res = worker_apply_batch(
                                &conn,
                                &facts,
                                &tariffs,
                                &meas,
                                &closes,
                                &episodes,
                                &context,
                                seq,
                                &batch_digest,
                            );
                            let _ = reply.send(res);
                        }
                        WorkerCmd::QueryFilingFacts {
                            query,
                            window,
                            amount_scale,
                            reply,
                        } => {
                            let res = worker_query_filing_facts(&conn, &query, &amount_scale, window);
                            let _ = reply.send(res);
                        }
                        WorkerCmd::SearchTariffs { query_text, reply } => {
                            let res = worker_search_tariffs(&conn, &query_text);
                            let _ = reply.send(res);
                        }
                        WorkerCmd::QueryMeasVintages {
                            query,
                            amount_scale,
                            reply,
                        } => {
                            let res = worker_query_meas_vintages(&conn, &query, &amount_scale);
                            let _ = reply.send(res);
                        }
                        WorkerCmd::QueryPeriodCloses { period, reply } => {
                            let res = worker_query_period_closes(&conn, period.as_deref());
                            let _ = reply.send(res);
                        }
                        WorkerCmd::QueryEpisodeLeaderboard {
                            query,
                            amount_scale,
                            reply,
                        } => {
                            let res = worker_query_episode_leaderboard(&conn, &query, &amount_scale);
                            let _ = reply.send(res);
                        }
                        WorkerCmd::RestoreSnapshot {
                            facts,
                            tariffs,
                            meas,
                            closes,
                            episodes,
                            hwm,
                            reply,
                        } => {
                            let res = open_conn(&root_cx).and_then(|fresh| {
                                worker_restore_snapshot(
                                    &fresh, &facts, &tariffs, &meas, &closes, &episodes, &hwm,
                                )?;
                                conn = fresh;
                                Ok(())
                            });
                            let _ = reply.send(res);
                        }
                        WorkerCmd::InjectDrift {
                            fact_id,
                            corrupted_account,
                            reply,
                        } => {
                            let res = worker_inject_drift(&conn, &fact_id, &corrupted_account);
                            let _ = reply.send(res);
                        }
                    }
                }
            })
            .map_err(|e| ProjectionError::Backend {
                detail: format!("failed spawning fsqlite worker thread: {e}"),
            })?;

        match init_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                tx: Some(tx),
                handle: Some(handle),
            }),
            Ok(Err(e)) => {
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                let _ = handle.join();
                Err(ProjectionError::Backend {
                    detail: "fsqlite worker exited during initialization".into(),
                })
            }
        }
    }

    fn send(&self, cmd: WorkerCmd) -> Result<(), ProjectionError> {
        self.tx
            .as_ref()
            .ok_or_else(|| ProjectionError::Backend {
                detail: "fsqlite worker already shut down".into(),
            })?
            .send(cmd)
            .map_err(|_| ProjectionError::Backend {
                detail: "fsqlite worker channel disconnected".into(),
            })
    }
}

impl Drop for FsqliteWorker {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[inline(never)]
fn worker_insert_filing_fact(
    conn: &Connection,
    key: OrderedDecimalKey,
    row: &FilingFactRow,
) -> Result<(), ProjectionError> {
    let seq_i64 = i64::try_from(row.seq).map_err(|_| ProjectionError::Backend {
        detail: "seq exceeds i64".into(),
    })?;
    let params = [
        SqliteValue::Text(row.fact_id.as_str().into()),
        SqliteValue::Text(row.context.as_str().into()),
        SqliteValue::Integer(seq_i64),
        SqliteValue::Text(row.company_id.as_str().into()),
        SqliteValue::Text(row.form_kind.as_str().into()),
        SqliteValue::Integer(i64::from(row.report_year)),
        SqliteValue::Text(row.schedule.as_str().into()),
        SqliteValue::Text(row.line_code.as_str().into()),
        SqliteValue::Text(row.account.as_str().into()),
        SqliteValue::Blob(Arc::from(key.as_bytes().as_slice())),
        SqliteValue::Text(row.amount_mantissa.to_string().as_str().into()),
        SqliteValue::Integer(i64::from(row.amount_scale)),
        SqliteValue::Text(row.amount_unit.as_str().into()),
        SqliteValue::Blob(Arc::from(row.source_cas_digest.as_slice())),
        SqliteValue::Integer(row.effective_utc_ns),
        SqliteValue::Integer(row.decision_utc_ns),
    ];
    block_on_inline(conn.execute_with_params(
        "INSERT OR REPLACE INTO filing_facts (
            fact_id, context, seq, company_id, form_kind, report_year,
            schedule, line_code, account, amount_key, amount_mantissa_text,
            amount_scale, amount_unit, source_cas_digest,
            effective_utc_ns, decision_utc_ns
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
        &params,
    ))
    .map_err(|e| ProjectionError::Backend {
        detail: format!("fsqlite insert filing_fact failed: {e}"),
    })?;
    Ok(())
}

#[inline(never)]
fn worker_insert_tariff_doc(conn: &Connection, row: &TariffTextRow) -> Result<(), ProjectionError> {
    let seq_i64 = i64::try_from(row.seq).map_err(|_| ProjectionError::Backend {
        detail: "seq exceeds i64".into(),
    })?;
    let params = [
        SqliteValue::Text(row.tariff_id.as_str().into()),
        SqliteValue::Text(row.context.as_str().into()),
        SqliteValue::Integer(seq_i64),
        SqliteValue::Text(row.pipeline_id.as_str().into()),
        SqliteValue::Text(row.section_id.as_str().into()),
        SqliteValue::Text(row.title.as_str().into()),
        SqliteValue::Text(row.body.as_str().into()),
        SqliteValue::Integer(row.effective_utc_ns),
        SqliteValue::Blob(Arc::from(row.source_cas_digest.as_slice())),
    ];
    block_on_inline(conn.execute_with_params(
        "INSERT OR REPLACE INTO tariff_docs (
            tariff_id, context, seq, pipeline_id, section_id, title, body,
            effective_utc_ns, source_cas_digest
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        &params,
    ))
    .map_err(|e| ProjectionError::Backend {
        detail: format!("fsqlite insert tariff_doc failed: {e}"),
    })?;
    Ok(())
}

#[inline(never)]
fn worker_update_hwm(
    conn: &Connection,
    context: &str,
    seq: u64,
    batch_digest: &[u8; 32],
) -> Result<(), ProjectionError> {
    let hwm_seq = i64::try_from(seq).map_err(|_| ProjectionError::Backend {
        detail: "batch seq exceeds i64".into(),
    })?;
    let hwm_params = [
        SqliteValue::Text(context.into()),
        SqliteValue::Integer(hwm_seq),
        SqliteValue::Blob(Arc::from(batch_digest.as_slice())),
    ];
    block_on_inline(conn.execute_with_params(
        "INSERT OR REPLACE INTO projection_hwm (context, seq, batch_digest) VALUES (?1, ?2, ?3)",
        &hwm_params,
    ))
    .map_err(|e| ProjectionError::Backend {
        detail: format!("fsqlite update hwm failed: {e}"),
    })?;
    Ok(())
}

#[inline(never)]
fn worker_insert_meas_vintage(
    conn: &Connection,
    key: OrderedDecimalKey,
    row: &MeasVintageRow,
    mark_superseded: bool,
) -> Result<(), ProjectionError> {
    if mark_superseded && row.vintage > 0 {
        let sup_params = [
            SqliteValue::Integer(i64::from(row.vintage)),
            SqliteValue::Text(row.point_id.as_str().into()),
            SqliteValue::Text(row.gas_day.as_str().into()),
            SqliteValue::Integer(i64::from(row.vintage)),
        ];
        block_on_inline(conn.execute_with_params(
            "UPDATE meas_vintages SET superseded_by = ?1 \
             WHERE point_id = ?2 AND gas_day = ?3 AND vintage < ?4 AND superseded_by IS NULL",
            &sup_params,
        ))
        .map_err(|e| ProjectionError::Backend {
            detail: format!("fsqlite mark superseded meas_vintage failed: {e}"),
        })?;
    }
    let seq_i64 = i64::try_from(row.seq).map_err(|_| ProjectionError::Backend {
        detail: "seq exceeds i64".into(),
    })?;
    let sup_val = match row.superseded_by {
        None => SqliteValue::Null,
        Some(v) => SqliteValue::Integer(i64::from(v)),
    };
    let params = [
        SqliteValue::Text(row.claim_id.as_str().into()),
        SqliteValue::Text(row.context.as_str().into()),
        SqliteValue::Integer(seq_i64),
        SqliteValue::Text(row.point_id.as_str().into()),
        SqliteValue::Text(row.gas_day.as_str().into()),
        SqliteValue::Integer(i64::from(row.vintage)),
        sup_val,
        SqliteValue::Blob(Arc::from(key.as_bytes().as_slice())),
        SqliteValue::Text(row.qty_mantissa.to_string().as_str().into()),
        SqliteValue::Integer(i64::from(row.qty_scale)),
        SqliteValue::Text(row.qty_unit.as_str().into()),
        SqliteValue::Text(row.qty_basis.as_str().into()),
        SqliteValue::Blob(Arc::from(row.source_cas_digest.as_slice())),
        SqliteValue::Blob(Arc::from(row.record_digest.as_slice())),
    ];
    block_on_inline(conn.execute_with_params(
        "INSERT OR REPLACE INTO meas_vintages (
            claim_id, context, seq, point_id, gas_day, vintage, superseded_by,
            qty_key, qty_mantissa_text, qty_scale, qty_unit, qty_basis,
            source_cas_digest, record_digest
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        &params,
    ))
    .map_err(|e| ProjectionError::Backend {
        detail: format!("fsqlite insert meas_vintage failed: {e}"),
    })?;
    Ok(())
}

#[inline(never)]
fn worker_insert_period_close(
    conn: &Connection,
    row: &PeriodCloseRow,
) -> Result<(), ProjectionError> {
    let seq_i64 = i64::try_from(row.seq).map_err(|_| ProjectionError::Backend {
        detail: "seq exceeds i64".into(),
    })?;
    let params = [
        SqliteValue::Text(row.close_id.as_str().into()),
        SqliteValue::Text(row.context.as_str().into()),
        SqliteValue::Integer(seq_i64),
        SqliteValue::Text(row.period.as_str().into()),
        SqliteValue::Text(row.close_policy_id.as_str().into()),
        SqliteValue::Integer(i64::from(row.vintage)),
        SqliteValue::Text(row.physical_status.as_str().into()),
        SqliteValue::Text(row.evidence_status.as_str().into()),
        SqliteValue::Text(row.title_status.as_str().into()),
        SqliteValue::Text(row.tracker_status.as_str().into()),
        SqliteValue::Text(row.settlement_status.as_str().into()),
        SqliteValue::Text(row.imbalance_mantissa.to_string().as_str().into()),
        SqliteValue::Integer(i64::from(row.imbalance_scale)),
        SqliteValue::Text(row.imbalance_unit.as_str().into()),
        SqliteValue::Blob(Arc::from(row.source_cas_digest.as_slice())),
    ];
    block_on_inline(conn.execute_with_params(
        "INSERT OR REPLACE INTO period_closes (
            close_id, context, seq, period, close_policy_id, vintage,
            physical_status, evidence_status, title_status, tracker_status, settlement_status,
            imbalance_mantissa_text, imbalance_scale, imbalance_unit, source_cas_digest
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        &params,
    ))
    .map_err(|e| ProjectionError::Backend {
        detail: format!("fsqlite insert period_close failed: {e}"),
    })?;
    Ok(())
}

#[inline(never)]
fn worker_insert_episode_row(
    conn: &Connection,
    key: OrderedDecimalKey,
    row: &EpisodeLeaderboardRow,
) -> Result<(), ProjectionError> {
    let seq_i64 = i64::try_from(row.seq).map_err(|_| ProjectionError::Backend {
        detail: "seq exceeds i64".into(),
    })?;
    let aborted_val = match &row.aborted_reason {
        None => SqliteValue::Null,
        Some(r) => SqliteValue::Text(r.as_str().into()),
    };
    let params = [
        SqliteValue::Text(row.episode_id.as_str().into()),
        SqliteValue::Text(row.context.as_str().into()),
        SqliteValue::Integer(seq_i64),
        SqliteValue::Text(row.campaign_id.as_str().into()),
        SqliteValue::Blob(Arc::from(row.episode_bundle_root.as_slice())),
        SqliteValue::Blob(Arc::from(row.campaign_manifest_digest.as_slice())),
        SqliteValue::Text(row.scorer_receipt_id.as_str().into()),
        SqliteValue::Blob(Arc::from(row.scorer_receipt_digest.as_slice())),
        SqliteValue::Blob(Arc::from(row.seed_commitment.as_slice())),
        SqliteValue::Blob(Arc::from(key.as_bytes().as_slice())),
        SqliteValue::Text(row.score_mantissa.to_string().as_str().into()),
        SqliteValue::Integer(i64::from(row.score_scale)),
        SqliteValue::Text(row.score_unit.as_str().into()),
        aborted_val,
    ];
    block_on_inline(conn.execute_with_params(
        "INSERT OR REPLACE INTO episode_leaderboard (
            episode_id, context, seq, campaign_id, episode_bundle_root,
            campaign_manifest_digest, scorer_receipt_id, scorer_receipt_digest,
            seed_commitment, score_key, score_mantissa_text, score_scale,
            score_unit, aborted_reason
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        &params,
    ))
    .map_err(|e| ProjectionError::Backend {
        detail: format!("fsqlite insert episode_leaderboard failed: {e}"),
    })?;
    Ok(())
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn worker_apply_batch(
    conn: &Connection,
    facts: &[(OrderedDecimalKey, FilingFactRow)],
    tariffs: &[TariffTextRow],
    meas: &[(OrderedDecimalKey, MeasVintageRow)],
    closes: &[PeriodCloseRow],
    episodes: &[(OrderedDecimalKey, EpisodeLeaderboardRow)],
    context: &str,
    seq: u64,
    batch_digest: &[u8; 32],
) -> Result<(), ProjectionError> {
    block_on_inline(conn.execute("BEGIN")).map_err(|e| ProjectionError::Backend {
        detail: format!("fsqlite BEGIN failed: {e}"),
    })?;

    for (key, row) in facts {
        if let Err(err) = worker_insert_filing_fact(conn, *key, row) {
            let _ = block_on_inline(conn.execute("ROLLBACK"));
            return Err(err);
        }
    }
    for row in tariffs {
        if let Err(err) = worker_insert_tariff_doc(conn, row) {
            let _ = block_on_inline(conn.execute("ROLLBACK"));
            return Err(err);
        }
    }
    for (key, row) in meas {
        if let Err(err) = worker_insert_meas_vintage(conn, *key, row, true) {
            let _ = block_on_inline(conn.execute("ROLLBACK"));
            return Err(err);
        }
    }
    for row in closes {
        if let Err(err) = worker_insert_period_close(conn, row) {
            let _ = block_on_inline(conn.execute("ROLLBACK"));
            return Err(err);
        }
    }
    for (key, row) in episodes {
        if let Err(err) = worker_insert_episode_row(conn, *key, row) {
            let _ = block_on_inline(conn.execute("ROLLBACK"));
            return Err(err);
        }
    }
    if let Err(err) = worker_update_hwm(conn, context, seq, batch_digest) {
        let _ = block_on_inline(conn.execute("ROLLBACK"));
        return Err(err);
    }

    if let Err(e) = block_on_inline(conn.execute("COMMIT")) {
        let _ = block_on_inline(conn.execute("ROLLBACK"));
        return Err(ProjectionError::Backend {
            detail: format!("fsqlite COMMIT failed: {e}"),
        });
    }
    Ok(())
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn worker_restore_snapshot(
    conn: &Connection,
    facts: &[(OrderedDecimalKey, FilingFactRow)],
    tariffs: &[TariffTextRow],
    meas: &[(OrderedDecimalKey, MeasVintageRow)],
    closes: &[PeriodCloseRow],
    episodes: &[(OrderedDecimalKey, EpisodeLeaderboardRow)],
    hwm: &BTreeMap<String, (u64, [u8; 32])>,
) -> Result<(), ProjectionError> {
    block_on_inline(conn.execute("BEGIN")).map_err(|e| ProjectionError::Backend {
        detail: format!("fsqlite restore BEGIN failed: {e}"),
    })?;
    for (key, row) in facts {
        if let Err(err) = worker_insert_filing_fact(conn, *key, row) {
            let _ = block_on_inline(conn.execute("ROLLBACK"));
            return Err(err);
        }
    }
    for row in tariffs {
        if let Err(err) = worker_insert_tariff_doc(conn, row) {
            let _ = block_on_inline(conn.execute("ROLLBACK"));
            return Err(err);
        }
    }
    for (key, row) in meas {
        if let Err(err) = worker_insert_meas_vintage(conn, *key, row, false) {
            let _ = block_on_inline(conn.execute("ROLLBACK"));
            return Err(err);
        }
    }
    for row in closes {
        if let Err(err) = worker_insert_period_close(conn, row) {
            let _ = block_on_inline(conn.execute("ROLLBACK"));
            return Err(err);
        }
    }
    for (key, row) in episodes {
        if let Err(err) = worker_insert_episode_row(conn, *key, row) {
            let _ = block_on_inline(conn.execute("ROLLBACK"));
            return Err(err);
        }
    }
    for (ctx, (seq, digest)) in hwm {
        if let Err(err) = worker_update_hwm(conn, ctx, *seq, digest) {
            let _ = block_on_inline(conn.execute("ROLLBACK"));
            return Err(err);
        }
    }
    if let Err(e) = block_on_inline(conn.execute("COMMIT")) {
        let _ = block_on_inline(conn.execute("ROLLBACK"));
        return Err(ProjectionError::Backend {
            detail: format!("fsqlite restore COMMIT failed: {e}"),
        });
    }
    Ok(())
}

#[inline(never)]
fn worker_query_filing_facts(
    conn: &Connection,
    query: &FilingQuery,
    amount_scale: &RegisteredScale,
    window: Option<(u64, u32)>,
) -> Result<Vec<FilingFactRow>, ProjectionError> {
    let mut clauses: Vec<String> = Vec::new();
    let mut params: Vec<SqliteValue> = Vec::new();

    if let Some(ref fk) = query.form_kind {
        params.push(SqliteValue::Text(fk.as_str().into()));
        clauses.push(format!("form_kind = ?{}", params.len()));
    }
    if let Some(ref cid) = query.company_id {
        params.push(SqliteValue::Text(cid.as_str().into()));
        clauses.push(format!("company_id = ?{}", params.len()));
    }
    if let Some(ymin) = query.report_year_min {
        params.push(SqliteValue::Integer(i64::from(ymin)));
        clauses.push(format!("report_year >= ?{}", params.len()));
    }
    if let Some(ymax) = query.report_year_max {
        params.push(SqliteValue::Integer(i64::from(ymax)));
        clauses.push(format!("report_year <= ?{}", params.len()));
    }
    if let Some((m, s)) = query.min_amount {
        let (_, key) = amount_scale.encode_exact(m, s)?;
        params.push(SqliteValue::Blob(Arc::from(key.as_bytes().as_slice())));
        clauses.push(format!("amount_key >= ?{}", params.len()));
    }
    if let Some((m, s)) = query.max_amount {
        let (_, key) = amount_scale.encode_exact(m, s)?;
        params.push(SqliteValue::Blob(Arc::from(key.as_bytes().as_slice())));
        clauses.push(format!("amount_key <= ?{}", params.len()));
    }

    let mut sql = String::from(
        "SELECT fact_id, context, seq, company_id, form_kind, report_year, \
         schedule, line_code, account, amount_key, amount_mantissa_text, \
         amount_scale, amount_unit, source_cas_digest, effective_utc_ns, decision_utc_ns \
         FROM filing_facts",
    );
    if !clauses.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&clauses.join(" AND "));
    }
    sql.push_str(" ORDER BY amount_key ASC, fact_id ASC");
    if let Some((offset, limit)) = window {
        let offset = i64::try_from(offset).map_err(|_| ProjectionError::Backend {
            detail: "filing page offset exceeds i64".into(),
        })?;
        params.push(SqliteValue::Integer(i64::from(limit)));
        let limit_param = params.len();
        params.push(SqliteValue::Integer(offset));
        sql.push_str(&format!(" LIMIT ?{limit_param} OFFSET ?{}", params.len()));
    }

    let rows = block_on_inline(conn.query_with_params(&sql, &params)).map_err(|e| {
        ProjectionError::Backend {
            detail: format!("fsqlite query_filing_facts failed: {e}"),
        }
    })?;
    rows.iter().map(decode_filing_row).collect()
}

#[inline(never)]
fn worker_search_tariffs(
    conn: &Connection,
    query_text: &str,
) -> Result<Vec<TariffTextRow>, ProjectionError> {
    let rows = block_on_inline(conn.query(
        "SELECT tariff_id, context, seq, pipeline_id, section_id, title, body, \
         effective_utc_ns, source_cas_digest FROM tariff_docs ORDER BY tariff_id ASC",
    ))
    .map_err(|e| ProjectionError::Backend {
        detail: format!("fsqlite search_tariffs failed: {e}"),
    })?;
    let terms = tokenize_text(query_text);
    let mut out = Vec::new();
    for row in &rows {
        let doc = decode_tariff_row(row)?;
        if terms.is_empty() {
            out.push(doc);
            continue;
        }
        let doc_tokens = tokenize_text(&format!("{} {}", doc.title, doc.body));
        if terms.iter().all(|t| doc_tokens.binary_search(t).is_ok()) {
            out.push(doc);
        }
    }
    Ok(out)
}

#[inline(never)]
fn worker_query_meas_vintages(
    conn: &Connection,
    query: &MeasVintageQuery,
    amount_scale: &RegisteredScale,
) -> Result<Vec<MeasVintageRow>, ProjectionError> {
    let mut clauses: Vec<String> = Vec::new();
    let mut params: Vec<SqliteValue> = Vec::new();
    if let Some(ref pt) = query.point_id {
        params.push(SqliteValue::Text(pt.as_str().into()));
        clauses.push(format!("point_id = ?{}", params.len()));
    }
    if let Some(ref gd) = query.gas_day {
        params.push(SqliteValue::Text(gd.as_str().into()));
        clauses.push(format!("gas_day = ?{}", params.len()));
    }
    if let Some(v) = query.vintage {
        params.push(SqliteValue::Integer(i64::from(v)));
        clauses.push(format!("vintage = ?{}", params.len()));
    }
    if !query.include_superseded {
        clauses.push("superseded_by IS NULL".to_owned());
    }
    if let Some((m, s)) = query.min_qty {
        let (_, key) = amount_scale.encode_exact(m, s)?;
        params.push(SqliteValue::Blob(Arc::from(key.as_bytes().as_slice())));
        clauses.push(format!("qty_key >= ?{}", params.len()));
    }
    if let Some((m, s)) = query.max_qty {
        let (_, key) = amount_scale.encode_exact(m, s)?;
        params.push(SqliteValue::Blob(Arc::from(key.as_bytes().as_slice())));
        clauses.push(format!("qty_key <= ?{}", params.len()));
    }
    let mut sql = String::from(
        "SELECT claim_id, context, seq, point_id, gas_day, vintage, superseded_by, \
         qty_key, qty_mantissa_text, qty_scale, qty_unit, qty_basis, \
         source_cas_digest, record_digest FROM meas_vintages",
    );
    if !clauses.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&clauses.join(" AND "));
    }
    sql.push_str(" ORDER BY qty_key ASC, claim_id ASC");
    let rows = block_on_inline(conn.query_with_params(&sql, &params)).map_err(|e| {
        ProjectionError::Backend {
            detail: format!("fsqlite query_meas_vintages failed: {e}"),
        }
    })?;
    rows.iter().map(decode_meas_row).collect()
}

#[inline(never)]
fn worker_query_period_closes(
    conn: &Connection,
    period: Option<&str>,
) -> Result<Vec<PeriodCloseRow>, ProjectionError> {
    let (sql, params): (&str, Vec<SqliteValue>) = match period {
        Some(p) => (
            "SELECT close_id, context, seq, period, close_policy_id, vintage, \
             physical_status, evidence_status, title_status, tracker_status, settlement_status, \
             imbalance_mantissa_text, imbalance_scale, imbalance_unit, source_cas_digest \
             FROM period_closes WHERE period = ?1 ORDER BY close_id ASC",
            vec![SqliteValue::Text(p.into())],
        ),
        None => (
            "SELECT close_id, context, seq, period, close_policy_id, vintage, \
             physical_status, evidence_status, title_status, tracker_status, settlement_status, \
             imbalance_mantissa_text, imbalance_scale, imbalance_unit, source_cas_digest \
             FROM period_closes ORDER BY close_id ASC",
            vec![],
        ),
    };
    let rows = block_on_inline(conn.query_with_params(sql, &params)).map_err(|e| {
        ProjectionError::Backend {
            detail: format!("fsqlite query_period_closes failed: {e}"),
        }
    })?;
    rows.iter().map(decode_period_close_row).collect()
}

#[inline(never)]
fn worker_query_episode_leaderboard(
    conn: &Connection,
    query: &EpisodeLeaderboardQuery,
    amount_scale: &RegisteredScale,
) -> Result<Vec<EpisodeLeaderboardRow>, ProjectionError> {
    let mut clauses: Vec<String> = Vec::new();
    let mut params: Vec<SqliteValue> = Vec::new();
    if let Some(ref cid) = query.campaign_id {
        params.push(SqliteValue::Text(cid.as_str().into()));
        clauses.push(format!("campaign_id = ?{}", params.len()));
    }
    if let Some((m, s)) = query.min_score {
        let (_, key) = amount_scale.encode_exact(m, s)?;
        params.push(SqliteValue::Blob(Arc::from(key.as_bytes().as_slice())));
        clauses.push(format!("score_key >= ?{}", params.len()));
    }
    if let Some((m, s)) = query.max_score {
        let (_, key) = amount_scale.encode_exact(m, s)?;
        params.push(SqliteValue::Blob(Arc::from(key.as_bytes().as_slice())));
        clauses.push(format!("score_key <= ?{}", params.len()));
    }
    let mut sql = String::from(
        "SELECT episode_id, context, seq, campaign_id, episode_bundle_root, \
         campaign_manifest_digest, scorer_receipt_id, scorer_receipt_digest, \
         seed_commitment, score_key, score_mantissa_text, score_scale, \
         score_unit, aborted_reason FROM episode_leaderboard",
    );
    if !clauses.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&clauses.join(" AND "));
    }
    sql.push_str(" ORDER BY score_key ASC, episode_id ASC");
    let rows = block_on_inline(conn.query_with_params(&sql, &params)).map_err(|e| {
        ProjectionError::Backend {
            detail: format!("fsqlite query_episode_leaderboard failed: {e}"),
        }
    })?;
    rows.iter().map(decode_episode_row).collect()
}

#[inline(never)]
fn worker_inject_drift(
    conn: &Connection,
    fact_id: &str,
    corrupted_account: &str,
) -> Result<(), ProjectionError> {
    let params = [
        SqliteValue::Text(corrupted_account.into()),
        SqliteValue::Text(fact_id.into()),
    ];
    block_on_inline(conn.execute_with_params(
        "UPDATE filing_facts SET account = ?1 WHERE fact_id = ?2",
        &params,
    ))
    .map_err(|e| ProjectionError::Backend {
        detail: format!("fsqlite drift injection failed: {e}"),
    })?;
    Ok(())
}

/// Pinned `fsqlite` projection engine rooted in a deterministic `ConnectionEnv::new_with_root_cx`.
pub struct FsqliteEngine {
    amount_scale: RegisteredScale,
    worker: FsqliteWorker,
    hwm: BTreeMap<String, (u64, [u8; 32])>,
    cut: ProjectionCut,
}

impl FsqliteEngine {
    /// Open a deterministic `fsqlite` projection rooted in `root_cx` (`INT-FSQL-01`).
    pub fn open_with_root_cx(
        amount_scale: RegisteredScale,
        root_cx: FsqliteCx,
    ) -> Result<Self, ProjectionError> {
        let worker = FsqliteWorker::spawn(root_cx)?;
        Ok(Self {
            amount_scale,
            worker,
            hwm: BTreeMap::new(),
            cut: ProjectionCut::genesis(),
        })
    }

    /// Open a deterministic `fsqlite` projection with a fresh root `Cx` tagged with `(trace_id, decision_id, policy_id)`.
    pub fn open_deterministic(
        amount_scale: RegisteredScale,
        trace_id: u64,
        decision_id: u64,
        policy_id: u64,
    ) -> Result<Self, ProjectionError> {
        let root_cx = FsqliteCx::new().with_trace_context(trace_id, decision_id, policy_id);
        Self::open_with_root_cx(amount_scale, root_cx)
    }

    /// Discard the derived database completely and reopen a clean `fsqlite` connection under the same `Cx`.
    pub fn clear(&mut self) -> Result<(), ProjectionError> {
        let (reply, rx) = mpsc::channel();
        self.worker.send(WorkerCmd::Clear { reply })?;
        rx.recv().map_err(|_| ProjectionError::Backend {
            detail: "fsqlite worker dropped clear reply".into(),
        })??;
        self.hwm.clear();
        self.cut = ProjectionCut::genesis();
        Ok(())
    }

    #[must_use]
    pub fn amount_scale(&self) -> &RegisteredScale {
        &self.amount_scale
    }

    #[must_use]
    pub fn cut(&self) -> &ProjectionCut {
        &self.cut
    }

    #[must_use]
    pub fn high_water_marks(&self) -> BTreeMap<String, u64> {
        self.hwm
            .iter()
            .map(|(ctx, (seq, _))| (ctx.clone(), *seq))
            .collect()
    }

    #[must_use]
    pub fn hwm_digests(&self) -> BTreeMap<String, (u64, [u8; 32])> {
        self.hwm.clone()
    }

    /// Apply one authoritative committed batch in strict sequence order inside an `fsqlite` transaction.
    pub fn apply_batch(&mut self, batch: &ProjectionBatch) -> Result<(), ProjectionError> {
        let prev_seq = self.hwm.get(&batch.context).map_or(0, |(s, _)| *s);
        if batch.seq != prev_seq + 1 {
            return Err(ProjectionError::CutIntegrityViolation {
                detail: format!(
                    "context '{}' expected seq {}, got {}",
                    batch.context,
                    prev_seq + 1,
                    batch.seq
                ),
            });
        }

        // Pre-validate exact scale on every decimal row before starting SQL mutations.
        let mut validated_facts = Vec::new();
        let mut validated_tariffs = Vec::new();
        let mut validated_meas = Vec::new();
        let mut validated_closes = Vec::new();
        let mut validated_episodes = Vec::new();
        for event in &batch.events {
            match event {
                ProjectionEvent::UpsertFilingFact(row) => {
                    let (_, key) = row.ordered_amount_key(&self.amount_scale)?;
                    validated_facts.push((key, row.clone()));
                }
                ProjectionEvent::UpsertTariffText(row) => {
                    validated_tariffs.push(row.clone());
                }
                ProjectionEvent::UpsertMeasVintage(row) => {
                    let (_, key) = row.ordered_qty_key(&self.amount_scale)?;
                    validated_meas.push((key, row.clone()));
                }
                ProjectionEvent::UpsertPeriodClose(row) => {
                    validated_closes.push(row.clone());
                }
                ProjectionEvent::UpsertEpisodeRoot(row) => {
                    let (_, key) = row.ordered_score_key(&self.amount_scale)?;
                    validated_episodes.push((key, row.clone()));
                }
            }
        }

        let (reply, rx) = mpsc::channel();
        self.worker.send(WorkerCmd::ApplyBatch {
            facts: validated_facts,
            tariffs: validated_tariffs,
            meas: validated_meas,
            closes: validated_closes,
            episodes: validated_episodes,
            context: batch.context.clone(),
            seq: batch.seq,
            batch_digest: batch.batch_digest,
            reply,
        })?;
        rx.recv().map_err(|_| ProjectionError::Backend {
            detail: "fsqlite worker dropped apply_batch reply".into(),
        })??;

        self.hwm
            .insert(batch.context.clone(), (batch.seq, batch.batch_digest));
        Ok(())
    }

    pub fn seal_cut(&mut self, cut: ProjectionCut) -> Result<(), ProjectionError> {
        for (ctx, &expected_seq) in &cut.context_heads {
            let have = self.hwm.get(ctx).map_or(0, |(s, _)| *s);
            if have != expected_seq {
                return Err(ProjectionError::CutIntegrityViolation {
                    detail: format!(
                        "cannot seal cut '{}': context '{}' hwm {} != cut head {}",
                        cut.anchor_id, ctx, have, expected_seq
                    ),
                });
            }
        }
        for (ctx, &(have, _)) in &self.hwm {
            let expected = cut.context_heads.get(ctx).copied().unwrap_or(0);
            if have != expected {
                return Err(ProjectionError::CutIntegrityViolation {
                    detail: format!(
                        "cannot seal cut '{}': projected context '{}' hwm {} omitted or mismatched in cut ({})",
                        cut.anchor_id, ctx, have, expected
                    ),
                });
            }
        }
        self.cut = cut;
        Ok(())
    }

    pub(crate) fn restore_cut(&mut self, cut: ProjectionCut) {
        self.cut = cut;
    }

    /// Execute range and ordering query inside `fsqlite` using 16-byte BLOB key comparison.
    pub fn query_filing_facts(
        &self,
        query: &FilingQuery,
    ) -> Result<Vec<FilingFactRow>, ProjectionError> {
        self.query_filing_window(query, None)
    }

    pub(crate) fn query_filing_window(
        &self, query: &FilingQuery, window: Option<(u64, u32)>,
    ) -> Result<Vec<FilingFactRow>, ProjectionError> {
        let (reply, rx) = mpsc::channel();
        self.worker.send(WorkerCmd::QueryFilingFacts {
            window,
            query: query.clone(),
            amount_scale: self.amount_scale.clone(),
            reply,
        })?;
        rx.recv().map_err(|_| ProjectionError::Backend {
            detail: "fsqlite worker dropped query_filing_facts reply".into(),
        })?
    }

    /// Exact checked `i128` aggregation computed in Rust (never SQL `SUM`/`AVG`).
    /// Refuses `MixedUnits` (`FPLINE-REF-101`) if rows carry incompatible `amount_unit`s.
    pub fn aggregate_filing_amounts(
        &self,
        query: &FilingQuery,
    ) -> Result<ExactAggregate, ProjectionError> {
        let rows = self.query_filing_facts(query)?;
        let mut expected_unit: Option<&str> = None;
        let mut scaled = Vec::with_capacity(rows.len());
        for row in &rows {
            if let Some(first) = expected_unit {
                if row.amount_unit != first {
                    return Err(ProjectionError::MixedUnits {
                        first_unit: first.to_owned(),
                        conflicting_unit: row.amount_unit.clone(),
                    });
                }
            } else {
                expected_unit = Some(row.amount_unit.as_str());
            }
            let (m, _) = row.ordered_amount_key(&self.amount_scale)?;
            scaled.push(m);
        }
        Ok(checked_aggregate_i128(&scaled, self.amount_scale.scale)?)
    }

    /// Deterministic tariff full-text query ordered by `tariff_id ASC`.
    pub fn search_tariffs(&self, query_text: &str) -> Result<Vec<TariffTextRow>, ProjectionError> {
        let (reply, rx) = mpsc::channel();
        self.worker.send(WorkerCmd::SearchTariffs {
            query_text: query_text.to_owned(),
            reply,
        })?;
        rx.recv().map_err(|_| ProjectionError::Backend {
            detail: "fsqlite worker dropped search_tariffs reply".into(),
        })?
    }

    /// Query `CELL-MEAS` vintages inside `fsqlite` ordered strictly by 16-byte `qty_key` BLOB.
    pub fn query_meas_vintages(
        &self,
        query: &MeasVintageQuery,
    ) -> Result<Vec<MeasVintageRow>, ProjectionError> {
        let (reply, rx) = mpsc::channel();
        self.worker.send(WorkerCmd::QueryMeasVintages {
            query: query.clone(),
            amount_scale: self.amount_scale.clone(),
            reply,
        })?;
        rx.recv().map_err(|_| ProjectionError::Backend {
            detail: "fsqlite worker dropped query_meas_vintages reply".into(),
        })?
    }

    /// Checked Rust `i128` aggregation over `CELL-MEAS` quantities (never SQL `SUM`/`AVG`).
    pub fn aggregate_meas_quantities(
        &self,
        query: &MeasVintageQuery,
    ) -> Result<ExactAggregate, ProjectionError> {
        let rows = self.query_meas_vintages(query)?;
        let mut expected_unit: Option<&str> = None;
        let mut scaled = Vec::with_capacity(rows.len());
        for row in &rows {
            if let Some(first) = expected_unit {
                if row.qty_unit != first {
                    return Err(ProjectionError::MixedUnits {
                        first_unit: first.to_owned(),
                        conflicting_unit: row.qty_unit.clone(),
                    });
                }
            } else {
                expected_unit = Some(row.qty_unit.as_str());
            }
            let (m, _) = row.ordered_qty_key(&self.amount_scale)?;
            scaled.push(m);
        }
        Ok(checked_aggregate_i128(&scaled, self.amount_scale.scale)?)
    }

    pub fn query_period_closes(
        &self,
        period: Option<&str>,
    ) -> Result<Vec<PeriodCloseRow>, ProjectionError> {
        let (reply, rx) = mpsc::channel();
        self.worker.send(WorkerCmd::QueryPeriodCloses {
            period: period.map(ToOwned::to_owned),
            reply,
        })?;
        rx.recv().map_err(|_| ProjectionError::Backend {
            detail: "fsqlite worker dropped query_period_closes reply".into(),
        })?
    }

    /// Query `CELL-EP` leaderboard inside `fsqlite` ordered strictly by 16-byte `score_key` BLOB.
    pub fn query_episode_leaderboard(
        &self,
        query: &EpisodeLeaderboardQuery,
    ) -> Result<Vec<EpisodeLeaderboardRow>, ProjectionError> {
        let (reply, rx) = mpsc::channel();
        self.worker.send(WorkerCmd::QueryEpisodeLeaderboard {
            query: query.clone(),
            amount_scale: self.amount_scale.clone(),
            reply,
        })?;
        rx.recv().map_err(|_| ProjectionError::Backend {
            detail: "fsqlite worker dropped query_episode_leaderboard reply".into(),
        })?
    }

    pub fn aggregate_episode_scores(
        &self,
        query: &EpisodeLeaderboardQuery,
    ) -> Result<ExactAggregate, ProjectionError> {
        let rows = self.query_episode_leaderboard(query)?;
        let mut expected_unit: Option<&str> = None;
        let mut scaled = Vec::with_capacity(rows.len());
        for row in &rows {
            if let Some(first) = expected_unit {
                if row.score_unit != first {
                    return Err(ProjectionError::MixedUnits {
                        first_unit: first.to_owned(),
                        conflicting_unit: row.score_unit.clone(),
                    });
                }
            } else {
                expected_unit = Some(row.score_unit.as_str());
            }
            let (m, _) = row.ordered_score_key(&self.amount_scale)?;
            scaled.push(m);
        }
        Ok(checked_aggregate_i128(&scaled, self.amount_scale.scale)?)
    }

    /// Canonical portable BLAKE3 digest byte-identical to `SegmentsEngine::canonical_digest`.
    pub fn canonical_digest(&self) -> Result<[u8; 32], ProjectionError> {
        let facts = self.query_filing_facts(&FilingQuery::default())?;
        let tariffs = self.search_tariffs("")?;
        let meas = self.query_meas_vintages(&MeasVintageQuery {
            include_superseded: true,
            ..MeasVintageQuery::default()
        })?;
        let closes = self.query_period_closes(None)?;
        let episodes = self.query_episode_leaderboard(&EpisodeLeaderboardQuery::default())?;
        let mut keyed_facts = Vec::with_capacity(facts.len());
        for row in &facts {
            let (_, key) = row.ordered_amount_key(&self.amount_scale)?;
            keyed_facts.push((key, row));
        }
        let mut keyed_meas = Vec::with_capacity(meas.len());
        for row in &meas {
            let (_, key) = row.ordered_qty_key(&self.amount_scale)?;
            keyed_meas.push((key, row));
        }
        let mut keyed_eps = Vec::with_capacity(episodes.len());
        for row in &episodes {
            let (_, key) = row.ordered_score_key(&self.amount_scale)?;
            keyed_eps.push((key, row));
        }
        let tariff_refs: Vec<&TariffTextRow> = tariffs.iter().collect();
        let close_refs: Vec<&PeriodCloseRow> = closes.iter().collect();
        Ok(compute_canonical_digest_full(
            &self.amount_scale,
            &self.cut,
            &self.hwm,
            &keyed_facts,
            &tariff_refs,
            &keyed_meas,
            &close_refs,
            &keyed_eps,
        ))
    }

    /// Encode a verified `FMT-PROJ-1` snapshot byte frame from the current `fsqlite` state.
    pub fn export_verified_snapshot(&self) -> Result<(Vec<u8>, [u8; 32]), ProjectionError> {
        let facts = self.query_filing_facts(&FilingQuery::default())?;
        let tariffs = self.search_tariffs("")?;
        let meas = self.query_meas_vintages(&MeasVintageQuery {
            include_superseded: true,
            ..MeasVintageQuery::default()
        })?;
        let closes = self.query_period_closes(None)?;
        let episodes = self.query_episode_leaderboard(&EpisodeLeaderboardQuery::default())?;
        let mut keyed_facts = Vec::with_capacity(facts.len());
        for row in &facts {
            let (_, key) = row.ordered_amount_key(&self.amount_scale)?;
            keyed_facts.push((key, row));
        }
        let mut keyed_meas = Vec::with_capacity(meas.len());
        for row in &meas {
            let (_, key) = row.ordered_qty_key(&self.amount_scale)?;
            keyed_meas.push((key, row));
        }
        let mut keyed_eps = Vec::with_capacity(episodes.len());
        for row in &episodes {
            let (_, key) = row.ordered_score_key(&self.amount_scale)?;
            keyed_eps.push((key, row));
        }
        let tariff_refs: Vec<&TariffTextRow> = tariffs.iter().collect();
        let close_refs: Vec<&PeriodCloseRow> = closes.iter().collect();
        Ok(encode_verified_snapshot_full(
            &self.amount_scale,
            &self.cut,
            &self.hwm,
            &keyed_facts,
            &tariff_refs,
            &keyed_meas,
            &close_refs,
            &keyed_eps,
        ))
    }

    /// Bulk-restore a previously verified `DecodedSnapshot` inside a single `BEGIN`/`COMMIT` transaction.
    pub fn restore_decoded_snapshot(
        &mut self,
        decoded: DecodedSnapshot,
    ) -> Result<(), ProjectionError> {
        let (reply, rx) = mpsc::channel();
        self.worker.send(WorkerCmd::RestoreSnapshot {
            facts: decoded.facts,
            tariffs: decoded.tariffs,
            meas: decoded.meas_vintages,
            closes: decoded.period_closes,
            episodes: decoded.episodes,
            hwm: decoded.hwm.clone(),
            reply,
        })?;
        rx.recv().map_err(|_| ProjectionError::Backend {
            detail: "fsqlite worker dropped restore_snapshot reply".into(),
        })??;
        self.hwm = decoded.hwm;
        self.cut = decoded.cut;
        Ok(())
    }

    /// Corrupt one SQL column directly (for testing doctor drift detection and rebuild).
    pub fn inject_test_drift_corrupt_account(
        &self,
        fact_id: &str,
        corrupted_account: &str,
    ) -> Result<(), ProjectionError> {
        let (reply, rx) = mpsc::channel();
        self.worker.send(WorkerCmd::InjectDrift {
            fact_id: fact_id.to_owned(),
            corrupted_account: corrupted_account.to_owned(),
            reply,
        })?;
        rx.recv().map_err(|_| ProjectionError::Backend {
            detail: "fsqlite worker dropped inject_drift reply".into(),
        })?
    }
}

fn col_text(row: &Row, idx: usize) -> Result<String, ProjectionError> {
    match row.get(idx) {
        Some(SqliteValue::Text(t)) => Ok(t.to_string()),
        other => Err(ProjectionError::Backend {
            detail: format!("expected TEXT at column {idx}, got {other:?}"),
        }),
    }
}

fn col_i64(row: &Row, idx: usize) -> Result<i64, ProjectionError> {
    match row.get(idx) {
        Some(SqliteValue::Integer(v)) => Ok(*v),
        other => Err(ProjectionError::Backend {
            detail: format!("expected INTEGER at column {idx}, got {other:?}"),
        }),
    }
}

fn col_blob(row: &Row, idx: usize) -> Result<&[u8], ProjectionError> {
    match row.get(idx) {
        Some(SqliteValue::Blob(b)) => Ok(b.as_ref()),
        other => Err(ProjectionError::Backend {
            detail: format!("expected BLOB at column {idx}, got {other:?}"),
        }),
    }
}

fn col_digest32(row: &Row, idx: usize) -> Result<[u8; 32], ProjectionError> {
    let bytes = col_blob(row, idx)?;
    if bytes.len() != 32 {
        return Err(ProjectionError::Backend {
            detail: format!("expected 32-byte digest at column {idx}, got {}", bytes.len()),
        });
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(bytes);
    Ok(out)
}

fn decode_filing_row(row: &Row) -> Result<FilingFactRow, ProjectionError> {
    let key_bytes = col_blob(row, 9)?;
    let _ = OrderedDecimalKey::from_slice(key_bytes)?;
    let mantissa_text = col_text(row, 10)?;
    let amount_mantissa = mantissa_text
        .parse::<i128>()
        .map_err(|e| ProjectionError::Backend {
            detail: format!("invalid i128 mantissa '{mantissa_text}': {e}"),
        })?;
    let seq = u64::try_from(col_i64(row, 2)?).map_err(|_| ProjectionError::Backend {
        detail: "negative seq in fsqlite".into(),
    })?;
    let report_year = u32::try_from(col_i64(row, 5)?).map_err(|_| ProjectionError::Backend {
        detail: "invalid report_year in fsqlite".into(),
    })?;
    let amount_scale = u8::try_from(col_i64(row, 11)?).map_err(|_| ProjectionError::Backend {
        detail: "invalid amount_scale in fsqlite".into(),
    })?;
    Ok(FilingFactRow {
        fact_id: col_text(row, 0)?,
        context: col_text(row, 1)?,
        seq,
        company_id: col_text(row, 3)?,
        form_kind: col_text(row, 4)?,
        report_year,
        schedule: col_text(row, 6)?,
        line_code: col_text(row, 7)?,
        account: col_text(row, 8)?,
        amount_mantissa,
        amount_scale,
        amount_unit: col_text(row, 12)?,
        source_cas_digest: col_digest32(row, 13)?,
        effective_utc_ns: col_i64(row, 14)?,
        decision_utc_ns: col_i64(row, 15)?,
    })
}

fn decode_tariff_row(row: &Row) -> Result<TariffTextRow, ProjectionError> {
    let seq = u64::try_from(col_i64(row, 2)?).map_err(|_| ProjectionError::Backend {
        detail: "negative tariff seq in fsqlite".into(),
    })?;
    Ok(TariffTextRow {
        tariff_id: col_text(row, 0)?,
        context: col_text(row, 1)?,
        seq,
        pipeline_id: col_text(row, 3)?,
        section_id: col_text(row, 4)?,
        title: col_text(row, 5)?,
        body: col_text(row, 6)?,
        effective_utc_ns: col_i64(row, 7)?,
        source_cas_digest: col_digest32(row, 8)?,
    })
}

fn decode_meas_row(row: &Row) -> Result<MeasVintageRow, ProjectionError> {
    let _ = OrderedDecimalKey::from_slice(col_blob(row, 7)?)?;
    let seq = u64::try_from(col_i64(row, 2)?).map_err(|_| ProjectionError::Backend {
        detail: "negative meas seq in fsqlite".into(),
    })?;
    let vintage = u32::try_from(col_i64(row, 5)?).map_err(|_| ProjectionError::Backend {
        detail: "invalid meas vintage in fsqlite".into(),
    })?;
    let superseded_by = match row.get(6) {
        None | Some(SqliteValue::Null) => None,
        Some(SqliteValue::Integer(v)) => {
            Some(u32::try_from(*v).map_err(|_| ProjectionError::Backend {
                detail: "invalid meas superseded_by in fsqlite".into(),
            })?)
        }
        other => {
            return Err(ProjectionError::Backend {
                detail: format!("expected NULL/INTEGER for superseded_by, got {other:?}"),
            });
        }
    };
    let qty_mantissa = col_text(row, 8)?.parse::<i128>().map_err(|e| ProjectionError::Backend {
        detail: format!("invalid meas i128 mantissa: {e}"),
    })?;
    let qty_scale = u8::try_from(col_i64(row, 9)?).map_err(|_| ProjectionError::Backend {
        detail: "invalid meas qty_scale in fsqlite".into(),
    })?;
    Ok(MeasVintageRow {
        claim_id: col_text(row, 0)?,
        context: col_text(row, 1)?,
        seq,
        point_id: col_text(row, 3)?,
        gas_day: col_text(row, 4)?,
        vintage,
        superseded_by,
        qty_mantissa,
        qty_scale,
        qty_unit: col_text(row, 10)?,
        qty_basis: col_text(row, 11)?,
        source_cas_digest: col_digest32(row, 12)?,
        record_digest: col_digest32(row, 13)?,
    })
}

fn decode_period_close_row(row: &Row) -> Result<PeriodCloseRow, ProjectionError> {
    let seq = u64::try_from(col_i64(row, 2)?).map_err(|_| ProjectionError::Backend {
        detail: "negative close seq in fsqlite".into(),
    })?;
    let vintage = u32::try_from(col_i64(row, 5)?).map_err(|_| ProjectionError::Backend {
        detail: "invalid close vintage in fsqlite".into(),
    })?;
    let imbalance_mantissa = col_text(row, 11)?.parse::<i128>().map_err(|e| ProjectionError::Backend {
        detail: format!("invalid close i128 imbalance: {e}"),
    })?;
    let imbalance_scale = u8::try_from(col_i64(row, 12)?).map_err(|_| ProjectionError::Backend {
        detail: "invalid close imbalance_scale in fsqlite".into(),
    })?;
    Ok(PeriodCloseRow {
        close_id: col_text(row, 0)?,
        context: col_text(row, 1)?,
        seq,
        period: col_text(row, 3)?,
        close_policy_id: col_text(row, 4)?,
        vintage,
        physical_status: col_text(row, 6)?,
        evidence_status: col_text(row, 7)?,
        title_status: col_text(row, 8)?,
        tracker_status: col_text(row, 9)?,
        settlement_status: col_text(row, 10)?,
        imbalance_mantissa,
        imbalance_scale,
        imbalance_unit: col_text(row, 13)?,
        source_cas_digest: col_digest32(row, 14)?,
    })
}

fn decode_episode_row(row: &Row) -> Result<EpisodeLeaderboardRow, ProjectionError> {
    let _ = OrderedDecimalKey::from_slice(col_blob(row, 9)?)?;
    let seq = u64::try_from(col_i64(row, 2)?).map_err(|_| ProjectionError::Backend {
        detail: "negative episode seq in fsqlite".into(),
    })?;
    let score_mantissa = col_text(row, 10)?.parse::<i128>().map_err(|e| ProjectionError::Backend {
        detail: format!("invalid episode i128 score: {e}"),
    })?;
    let score_scale = u8::try_from(col_i64(row, 11)?).map_err(|_| ProjectionError::Backend {
        detail: "invalid episode score_scale in fsqlite".into(),
    })?;
    let aborted_reason = match row.get(13) {
        None | Some(SqliteValue::Null) => None,
        Some(SqliteValue::Text(t)) => Some(t.to_string()),
        other => {
            return Err(ProjectionError::Backend {
                detail: format!("expected NULL/TEXT for aborted_reason, got {other:?}"),
            });
        }
    };
    Ok(EpisodeLeaderboardRow {
        episode_id: col_text(row, 0)?,
        context: col_text(row, 1)?,
        seq,
        campaign_id: col_text(row, 3)?,
        episode_bundle_root: col_digest32(row, 4)?,
        campaign_manifest_digest: col_digest32(row, 5)?,
        scorer_receipt_id: col_text(row, 6)?,
        scorer_receipt_digest: col_digest32(row, 7)?,
        seed_commitment: col_digest32(row, 8)?,
        score_mantissa,
        score_scale,
        score_unit: col_text(row, 12)?,
        aborted_reason,
    })
}
