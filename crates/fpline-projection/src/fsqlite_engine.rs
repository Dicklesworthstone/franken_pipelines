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
    FilingFactRow, FilingQuery, ProjectionBatch, ProjectionCut, ProjectionError, ProjectionEvent,
    TariffTextRow, compute_canonical_digest, tokenize_text,
};
use crate::snapshot::{DecodedSnapshot, encode_verified_snapshot};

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
";

enum WorkerCmd {
    Clear {
        reply: Sender<Result<(), ProjectionError>>,
    },
    ApplyBatch {
        facts: Vec<(OrderedDecimalKey, FilingFactRow)>,
        tariffs: Vec<TariffTextRow>,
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
    RestoreSnapshot {
        facts: Vec<(OrderedDecimalKey, FilingFactRow)>,
        tariffs: Vec<TariffTextRow>,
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
                            context,
                            seq,
                            batch_digest,
                            reply,
                        } => {
                            let res =
                                worker_apply_batch(&conn, &facts, &tariffs, &context, seq, &batch_digest);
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
                        WorkerCmd::RestoreSnapshot {
                            facts,
                            tariffs,
                            hwm,
                            reply,
                        } => {
                            let res = open_conn(&root_cx).and_then(|fresh| {
                                worker_restore_snapshot(&fresh, &facts, &tariffs, &hwm)?;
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
fn worker_apply_batch(
    conn: &Connection,
    facts: &[(OrderedDecimalKey, FilingFactRow)],
    tariffs: &[TariffTextRow],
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
fn worker_restore_snapshot(
    conn: &Connection,
    facts: &[(OrderedDecimalKey, FilingFactRow)],
    tariffs: &[TariffTextRow],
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

        // Pre-validate exact scale on every filing fact before starting SQL mutations.
        let mut validated_facts = Vec::new();
        let mut validated_tariffs = Vec::new();
        for event in &batch.events {
            match event {
                ProjectionEvent::UpsertFilingFact(row) => {
                    let (_, key) = row.ordered_amount_key(&self.amount_scale)?;
                    validated_facts.push((key, row.clone()));
                }
                ProjectionEvent::UpsertTariffText(row) => {
                    validated_tariffs.push(row.clone());
                }
            }
        }

        let (reply, rx) = mpsc::channel();
        self.worker.send(WorkerCmd::ApplyBatch {
            facts: validated_facts,
            tariffs: validated_tariffs,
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

    /// Canonical portable BLAKE3 digest byte-identical to `SegmentsEngine::canonical_digest`.
    pub fn canonical_digest(&self) -> Result<[u8; 32], ProjectionError> {
        let facts = self.query_filing_facts(&FilingQuery::default())?;
        let tariffs = self.search_tariffs("")?;
        let mut keyed = Vec::with_capacity(facts.len());
        for row in &facts {
            let (_, key) = row.ordered_amount_key(&self.amount_scale)?;
            keyed.push((key, row));
        }
        let tariff_refs: Vec<&TariffTextRow> = tariffs.iter().collect();
        Ok(compute_canonical_digest(
            &self.amount_scale,
            &self.cut,
            &self.hwm,
            &keyed,
            &tariff_refs,
        ))
    }

    /// Encode a verified `FMT-PROJ-1` snapshot byte frame from the current `fsqlite` state.
    pub fn export_verified_snapshot(&self) -> Result<(Vec<u8>, [u8; 32]), ProjectionError> {
        let facts = self.query_filing_facts(&FilingQuery::default())?;
        let tariffs = self.search_tariffs("")?;
        let mut keyed = Vec::with_capacity(facts.len());
        for row in &facts {
            let (_, key) = row.ordered_amount_key(&self.amount_scale)?;
            keyed.push((key, row));
        }
        let tariff_refs: Vec<&TariffTextRow> = tariffs.iter().collect();
        Ok(encode_verified_snapshot(
            &self.amount_scale,
            &self.cut,
            &self.hwm,
            &keyed,
            &tariff_refs,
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
