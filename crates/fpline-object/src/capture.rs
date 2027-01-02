//! Read-only FMT-ORACLE-1 capture metadata and CAS integrity checks.
//! Fixture generation, writes and known-answer evaluation stay in the lab.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::path::Path;

use crate::{CasError, CasStore};
use fpline_core::{
    Digest,
    hash::{Hasher, hash},
};
use fpline_formats::frame::{self, VersionPolicy};
use fpline_runtime::storage::{HeldLock, OsDurableFs};

pub const FMT_ORACLE_INDEX_KIND: u16 = 0x0AC1;
pub const ORACLE_INDEX_VERSION: VersionPolicy = VersionPolicy::initial();
pub const MAX_ORACLE_INDEX_BYTES: usize = 16 * 1024 * 1024;

/// Default M0 fixture-bytes budget (64 MiB).
pub const DEFAULT_FIXTURE_BUDGET_BYTES: u64 = 64 * 1024 * 1024;

/// Candidate binary/crate names prohibited in oracle generation commands (anti-circularity).
const FORBIDDEN_CANDIDATE_TOKENS: &[&str] = &[
    "fpline",
    "fplined",
    "fpline-ratebase",
    "fpline-regscreen",
    "fpline-cos",
    "fpline-tariff",
    "fpline-hydro",
    "fpline-liquids",
    "cargo run",
];

/// `FMT-ORACLE-1` capture provenance record stored alongside CAS oracle bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OracleCaptureRecord {
    pub oracle_id: String,
    pub version: u32,
    pub source: String,
    pub retrieved_at: String,
    pub publisher_version: String,
    pub licence: String,
    pub inputs_digest: [u8; 32],
    pub outputs_digest: [u8; 32],
    pub command: String,
    pub captured_by: String,
    pub reviewer: String,
    pub cohort_ids: Vec<String>,
    pub cfr_edition: Option<String>,
    pub regulation_derived: bool,
    pub bead_ref: Option<String>,
    pub erratum_reason: Option<String>,
    pub tombstoned_by_version: Option<u32>,
    pub payload_bytes: u64,
}

/// Accept an edition date alone or inside a citation such as
/// `49 CFR 192.105 (2026-10-01)`. A section number alone is not a date.
fn has_edition_date(citation: &str) -> bool {
    citation
        .split(|c: char| !c.is_ascii_digit() && c != '-')
        .any(|part| {
            let bytes = part.as_bytes();
            if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
                return false;
            }
            let Ok(year) = part[..4].parse::<u32>() else {
                return false;
            };
            let Ok(month) = part[5..7].parse::<u32>() else {
                return false;
            };
            let Ok(day) = part[8..].parse::<u32>() else {
                return false;
            };
            let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
            let days = match month {
                2 if leap => 29,
                2 => 28,
                4 | 6 | 9 | 11 => 30,
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                _ => return false,
            };
            year != 0 && (1..=days).contains(&day)
        })
}

impl OracleCaptureRecord {
    /// Validate every `FMT-ORACLE-1` provenance invariant before pinning or verification.
    pub fn validate(&self) -> Result<(), OracleError> {
        if self.oracle_id.trim().is_empty() {
            return Err(OracleError::IncompleteCapture("oracle_id is empty".into()));
        }
        if self.oracle_id.trim() != self.oracle_id || self.oracle_id.chars().any(char::is_control) {
            return Err(OracleError::IncompleteCapture(
                "oracle_id is not canonical".into(),
            ));
        }
        if self.version == 0 {
            return Err(OracleError::IncompleteCapture(
                "version must be >= 1".into(),
            ));
        }
        if self.source.trim().is_empty() {
            return Err(OracleError::IncompleteCapture("source is empty".into()));
        }
        if self.retrieved_at.trim().is_empty() {
            return Err(OracleError::IncompleteCapture(
                "retrieved_at is empty".into(),
            ));
        }
        if self.publisher_version.trim().is_empty() {
            return Err(OracleError::IncompleteCapture(
                "publisher_version is empty".into(),
            ));
        }
        if self.licence.trim().is_empty() {
            return Err(OracleError::IncompleteCapture("licence is empty".into()));
        }
        if self.command.trim().is_empty() {
            return Err(OracleError::IncompleteCapture("command is empty".into()));
        }
        if self.captured_by.trim().is_empty() {
            return Err(OracleError::IncompleteCapture(
                "captured_by is empty".into(),
            ));
        }
        if self.reviewer.trim().is_empty() {
            return Err(OracleError::IncompleteCapture("reviewer is empty".into()));
        }
        if self
            .cohort_ids
            .iter()
            .any(|s| s.trim().is_empty() || s.trim() != s)
            || self
                .cohort_ids
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != self.cohort_ids.len()
        {
            return Err(OracleError::IncompleteCapture(
                "empty or duplicate cohort identifier".into(),
            ));
        }
        if self.cohort_ids.len() > 4096 {
            return Err(OracleError::IncompleteCapture(
                "cohort_ids count exceeds 4096 bound".into(),
            ));
        }
        if self
            .captured_by
            .trim()
            .eq_ignore_ascii_case(self.reviewer.trim())
        {
            return Err(OracleError::SelfReviewed {
                oracle_id: self.oracle_id.clone(),
                actor: self.captured_by.clone(),
            });
        }
        // Treat crate spelling and executable spelling alike. Also catch
        // explicit module invocation and shell whitespace between cargo/run.
        let lower_cmd = self
            .command
            .to_ascii_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace("fpline_", "fpline-");
        let tokens: Vec<&str> = lower_cmd
            .split(|c: char| {
                c.is_whitespace() || matches!(c, '|' | ';' | '&' | '(' | ')' | '\'' | '"')
            })
            .filter(|t| !t.is_empty())
            .collect();
        for forbidden in FORBIDDEN_CANDIDATE_TOKENS {
            let matched = if forbidden.contains(' ') {
                lower_cmd.contains(forbidden)
            } else {
                tokens.iter().any(|t| {
                    let base = t.rsplit('/').next().unwrap_or(t);
                    base == *forbidden
                        || base
                            .split_once('.')
                            .is_some_and(|(name, _)| name == *forbidden)
                        || base.starts_with(&format!("{forbidden}_"))
                }) || lower_cmd.contains(&format!("{forbidden}-"))
            };
            if matched {
                return Err(OracleError::CandidateGenerated {
                    oracle_id: self.oracle_id.clone(),
                    command: self.command.clone(),
                });
            }
        }
        if self.regulation_derived
            && self
                .cfr_edition
                .as_deref()
                .is_none_or(|e| !has_edition_date(e))
        {
            return Err(OracleError::MissingCfrEdition {
                oracle_id: self.oracle_id.clone(),
            });
        }
        if self.version > 1
            && (self.bead_ref.as_deref().is_none_or(|b| b.trim().is_empty())
                || self
                    .erratum_reason
                    .as_deref()
                    .is_none_or(|r| r.trim().is_empty()))
        {
            return Err(OracleError::ErratumMetadataMissing {
                oracle_id: self.oracle_id.clone(),
                version: self.version,
            });
        }
        Ok(())
    }

    /// Deterministic length-prefixed BLAKE3 digest of this capture record metadata.
    #[must_use]
    pub fn record_digest(&self) -> [u8; 32] {
        fn push_lp(h: &mut Hasher, s: &str) {
            h.update(&(s.len() as u32).to_le_bytes());
            h.update(s.as_bytes());
        }
        let mut h = Hasher::new();
        h.update(b"fpline.oracle.capture.v2\0");
        push_lp(&mut h, &self.oracle_id);
        h.update(&self.version.to_le_bytes());
        push_lp(&mut h, &self.source);
        push_lp(&mut h, &self.retrieved_at);
        push_lp(&mut h, &self.publisher_version);
        push_lp(&mut h, &self.licence);
        h.update(&self.inputs_digest);
        h.update(&self.outputs_digest);
        push_lp(&mut h, &self.command);
        push_lp(&mut h, &self.captured_by);
        push_lp(&mut h, &self.reviewer);
        h.update(&(self.cohort_ids.len() as u32).to_le_bytes());
        for cohort in &self.cohort_ids {
            push_lp(&mut h, cohort);
        }
        h.update(&[u8::from(self.regulation_derived)]);
        match &self.cfr_edition {
            Some(cfr) => {
                h.update(&[1]);
                push_lp(&mut h, cfr);
            }
            None => {
                h.update(&[0]);
            }
        }
        match &self.bead_ref {
            Some(b) => {
                h.update(&[1]);
                push_lp(&mut h, b);
            }
            None => {
                h.update(&[0]);
            }
        }
        match &self.erratum_reason {
            Some(r) => {
                h.update(&[1]);
                push_lp(&mut h, r);
            }
            None => {
                h.update(&[0]);
            }
        }
        *h.finalize().as_bytes()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OracleError {
    IncompleteCapture(String),
    SelfReviewed {
        oracle_id: String,
        actor: String,
    },
    CandidateGenerated {
        oracle_id: String,
        command: String,
    },
    MissingCfrEdition {
        oracle_id: String,
    },
    ErratumMetadataMissing {
        oracle_id: String,
        version: u32,
    },
    VersionAlreadyExists {
        oracle_id: String,
        version: u32,
    },
    OracleNotFound {
        oracle_id: String,
        version: u32,
    },
    TamperedPayload {
        oracle_id: String,
        version: u32,
        detail: String,
    },
    FixtureBudgetExceeded {
        used_bytes: u64,
        budget_bytes: u64,
    },
    StoreLocked {
        path: String,
    },
    EmptyStore,
    Cas(String),
}

impl fmt::Display for OracleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IncompleteCapture(m) => write!(f, "incomplete FMT-ORACLE-1 capture: {m}"),
            Self::SelfReviewed { oracle_id, actor } => {
                write!(
                    f,
                    "oracle '{oracle_id}' violates reviewer != captured_by (actor '{actor}')"
                )
            }
            Self::CandidateGenerated { oracle_id, command } => {
                write!(
                    f,
                    "oracle '{oracle_id}' appears candidate-generated (command: '{command}')"
                )
            }
            Self::MissingCfrEdition { oracle_id } => {
                write!(
                    f,
                    "regulation-derived oracle '{oracle_id}' requires a dated cfr_edition (INV-COUP-07)"
                )
            }
            Self::ErratumMetadataMissing { oracle_id, version } => write!(
                f,
                "oracle '{oracle_id}' v{version} erratum requires bead_ref and erratum_reason"
            ),
            Self::VersionAlreadyExists { oracle_id, version } => write!(
                f,
                "oracle '{oracle_id}' v{version} already pinned; never overwrite in place (INV-COUP-02)"
            ),
            Self::OracleNotFound { oracle_id, version } => {
                write!(f, "oracle '{oracle_id}' v{version} not found")
            }
            Self::TamperedPayload {
                oracle_id,
                version,
                detail,
            } => write!(
                f,
                "oracle '{oracle_id}' v{version} failed integrity verification: {detail}"
            ),
            Self::FixtureBudgetExceeded {
                used_bytes,
                budget_bytes,
            } => write!(
                f,
                "fixture budget exceeded: {used_bytes} bytes > {budget_bytes} bytes"
            ),
            Self::StoreLocked { path } => write!(
                f,
                "oracle store '{path}' is already locked by another active handle"
            ),
            Self::EmptyStore => write!(
                f,
                "oracle store has zero active pinned oracles (GATE-COUP-01 forbids vacuous pass)"
            ),
            Self::Cas(m) => write!(f, "CAS storage error: {m}"),
        }
    }
}

impl std::error::Error for OracleError {}

impl From<CasError> for OracleError {
    fn from(value: CasError) -> Self {
        Self::Cas(value.to_string())
    }
}

fn read_bytes<'a>(buf: &'a [u8], cur: &mut usize, n: usize) -> Result<&'a [u8], String> {
    let end = cur.saturating_add(n);
    if end > buf.len() {
        return Err(format!("truncated oracle index at offset {cur}"));
    }
    let slice = &buf[*cur..end];
    *cur = end;
    Ok(slice)
}

fn read_u8(buf: &[u8], cur: &mut usize) -> Result<u8, String> {
    Ok(read_bytes(buf, cur, 1)?[0])
}

fn read_u32(buf: &[u8], cur: &mut usize) -> Result<u32, String> {
    let b: [u8; 4] = read_bytes(buf, cur, 4)?
        .try_into()
        .map_err(|_| "u32 slice".to_owned())?;
    Ok(u32::from_le_bytes(b))
}

fn read_u64(buf: &[u8], cur: &mut usize) -> Result<u64, String> {
    let b: [u8; 8] = read_bytes(buf, cur, 8)?
        .try_into()
        .map_err(|_| "u64 slice".to_owned())?;
    Ok(u64::from_le_bytes(b))
}

fn read_str(buf: &[u8], cur: &mut usize) -> Result<String, String> {
    let len = read_u32(buf, cur)? as usize;
    let raw = read_bytes(buf, cur, len)?;
    std::str::from_utf8(raw)
        .map(ToOwned::to_owned)
        .map_err(|_| "invalid UTF-8 in oracle index".to_owned())
}

fn read_opt_str(buf: &[u8], cur: &mut usize) -> Result<Option<String>, String> {
    match read_u8(buf, cur)? {
        0 => Ok(None),
        1 => Ok(Some(read_str(buf, cur)?)),
        _ => Err("invalid option tag in oracle index".to_owned()),
    }
}

fn decode_oracle_records(buf: &[u8]) -> Result<Vec<OracleCaptureRecord>, String> {
    let mut cur = 0usize;
    let count = read_u32(buf, &mut cur)? as usize;
    if count > 100_000 {
        return Err("oracle index record count exceeds bound".to_owned());
    }
    let mut out = Vec::with_capacity(count.min(256));
    for _ in 0..count {
        let oracle_id = read_str(buf, &mut cur)?;
        let version = read_u32(buf, &mut cur)?;
        let source = read_str(buf, &mut cur)?;
        let retrieved_at = read_str(buf, &mut cur)?;
        let publisher_version = read_str(buf, &mut cur)?;
        let licence = read_str(buf, &mut cur)?;
        let inputs_digest: [u8; 32] = read_bytes(buf, &mut cur, 32)?
            .try_into()
            .map_err(|_| "inputs_digest".to_owned())?;
        let outputs_digest: [u8; 32] = read_bytes(buf, &mut cur, 32)?
            .try_into()
            .map_err(|_| "outputs_digest".to_owned())?;
        let command = read_str(buf, &mut cur)?;
        let captured_by = read_str(buf, &mut cur)?;
        let reviewer = read_str(buf, &mut cur)?;
        let cohort_count = read_u32(buf, &mut cur)? as usize;
        if cohort_count > 4096 {
            return Err("cohort count exceeds bound".to_owned());
        }
        let mut cohort_ids = Vec::with_capacity(cohort_count.min(64));
        for _ in 0..cohort_count {
            cohort_ids.push(read_str(buf, &mut cur)?);
        }
        let regulation_derived = match read_u8(buf, &mut cur)? {
            0 => false,
            1 => true,
            _ => return Err("invalid bool tag in oracle index".to_owned()),
        };
        let cfr_edition = read_opt_str(buf, &mut cur)?;
        let bead_ref = read_opt_str(buf, &mut cur)?;
        let erratum_reason = read_opt_str(buf, &mut cur)?;
        let tombstoned_by_version = match read_u8(buf, &mut cur)? {
            0 => None,
            1 => Some(read_u32(buf, &mut cur)?),
            _ => return Err("invalid tombstone tag in oracle index".to_owned()),
        };
        let payload_bytes = read_u64(buf, &mut cur)?;
        out.push(OracleCaptureRecord {
            oracle_id,
            version,
            source,
            retrieved_at,
            publisher_version,
            licence,
            inputs_digest,
            outputs_digest,
            command,
            captured_by,
            reviewer,
            cohort_ids,
            cfr_edition,
            regulation_derived,
            bead_ref,
            erratum_reason,
            tombstoned_by_version,
            payload_bytes,
        });
    }
    if cur != buf.len() {
        return Err("trailing bytes in oracle index".to_owned());
    }
    Ok(out)
}

/// Validate the complete version history before selecting a record. Each
/// superseded row points to its immediate successor, including across version
/// jumps. There must be exactly one active (last) row per id.
pub fn decode_index(raw: &[u8], budget: u64) -> Result<Vec<OracleCaptureRecord>, OracleError> {
    let decoded = frame::decode(
        raw,
        FMT_ORACLE_INDEX_KIND,
        ORACLE_INDEX_VERSION,
        MAX_ORACLE_INDEX_BYTES,
    )
    .map_err(|e| OracleError::Cas(format!("decode oracle index: {e}")))?;
    let rows = decode_oracle_records(decoded.body).map_err(OracleError::Cas)?;
    let mut used = 0_u64;
    for (i, row) in rows.iter().enumerate() {
        row.validate()?;
        if row.inputs_digest == [0; 32] || row.outputs_digest == [0; 32] {
            return Err(OracleError::IncompleteCapture(
                "missing persisted CAS root".into(),
            ));
        }
        let next = rows.get(i + 1);
        if next.is_some_and(|n| (&n.oracle_id, n.version) <= (&row.oracle_id, row.version))
            || row.tombstoned_by_version
                != next
                    .filter(|n| n.oracle_id == row.oracle_id)
                    .map(|n| n.version)
        {
            return Err(OracleError::IncompleteCapture(
                "inconsistent oracle version history".into(),
            ));
        }
        used = used
            .checked_add(row.payload_bytes)
            .ok_or_else(|| OracleError::Cas("oracle payload byte count overflow".into()))?;
        if used > budget {
            return Err(OracleError::FixtureBudgetExceeded {
                used_bytes: used,
                budget_bytes: budget,
            });
        }
    }
    Ok(rows)
}

#[derive(Debug)]
pub struct CaptureVerification {
    pub record: OracleCaptureRecord,
    pub index_digest: Digest,
    pub input_bytes: u64,
    pub output_bytes: u64,
}

/// Read an existing store under the writer's lock, without creating a directory,
/// lock, index, or CAS object. Only a separately supplied record digest can
/// establish agreement with an external pin.
pub fn inspect_capture(
    root: &Path,
    id: &str,
    version: Option<u32>,
    expected: Option<Digest>,
) -> Result<CaptureVerification, OracleError> {
    let io = |e: std::io::Error| OracleError::Cas(e.to_string());
    let lock_path = root.join(".oracle.lock");
    let dir = fs::symlink_metadata(root).map_err(io)?;
    let before = fs::symlink_metadata(&lock_path).map_err(io)?;
    if !dir.is_dir() || !before.is_file() {
        return Err(OracleError::Cas("invalid oracle directory or lock".into()));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(fpline_runtime::storage::unix_nofollow_nonblock_flags());
    }
    let lock = HeldLock::shared(options.open(&lock_path).map_err(io)?).map_err(|_| {
        OracleError::StoreLocked {
            path: lock_path.display().to_string(),
        }
    })?;
    let check_identity = || {
        let current = fs::symlink_metadata(root).map_err(io)?;
        let named = fs::symlink_metadata(&lock_path).map_err(io)?;
        let opened = lock.metadata().map_err(io)?;
        if !current.is_dir() || !named.is_file() || !opened.is_file() {
            return Err(OracleError::Cas("invalid oracle directory or lock".into()));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let identity = |m: &fs::Metadata| (m.dev(), m.ino());
            if identity(&dir) != identity(&current)
                || identity(&before) != identity(&opened)
                || identity(&opened) != identity(&named)
            {
                return Err(OracleError::Cas("oracle directory or lock replaced".into()));
            }
        }
        Ok(())
    };
    check_identity()?;
    let read_index = || {
        OsDurableFs::new()
            .read_bytes_bounded(&root.join("oracles.fpln"), MAX_ORACLE_INDEX_BYTES + 4096)
            .map_err(|e| OracleError::Cas(format!("read oracle index: {e:?}")))
    };
    let raw = read_index()?;
    let record = decode_index(&raw, DEFAULT_FIXTURE_BUDGET_BYTES)?
        .into_iter()
        .find(|r| {
            r.oracle_id == id
                && version.map_or_else(|| r.tombstoned_by_version.is_none(), |v| r.version == v)
        })
        .ok_or_else(|| OracleError::OracleNotFound {
            oracle_id: id.into(),
            version: version.unwrap_or(0),
        })?;
    let mismatch = |detail: &str| OracleError::TamperedPayload {
        oracle_id: id.into(),
        version: record.version,
        detail: detail.into(),
    };
    if expected.is_some_and(|d| d != Digest::from_bytes(record.record_digest())) {
        return Err(mismatch("record digest mismatch"));
    }
    let (input_bytes, output_bytes) = CasStore::inspect_existing(root, |cas| {
        let inputs = cas.verify_object(Digest::from_bytes(record.inputs_digest))?;
        let outputs = cas.verify_object(Digest::from_bytes(record.outputs_digest))?;
        Ok::<_, CasError>((inputs.total_bytes, outputs.total_bytes))
    })??;
    if input_bytes.checked_add(output_bytes) != Some(record.payload_bytes) {
        return Err(mismatch("payload length mismatch"));
    }
    if raw != read_index()? {
        return Err(mismatch("index changed during verification"));
    }
    check_identity()?;
    Ok(CaptureVerification {
        record,
        index_digest: hash(&raw),
        input_bytes,
        output_bytes,
    })
}
