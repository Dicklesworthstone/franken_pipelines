//! Strict OPEN decision queue registry (`registries/open.toml`) and Owner Decision Records (`odr_`).
//!
//! Enforces **GATE-OPEN-01** (§54.2, §54.5, BD-047):
//! - Every row has an owner, deciding evidence (`decided_by`), fail-closed `default`,
//!   explicit non-empty `blocks` (or `["none"]`), non-empty `options`, and `needed_by`.
//! - Canonical IDs and aliases are unique with zero collisions.
//! - Rows are deterministically ordered by `(needed_by, id)` so the canonical digest
//!   is invariant to input row permutation.
//! - `OwnerDecisionRecord` (`odr_`) binds `open_id`, `question_digest`, `decision`,
//!   `decider_role`, `decided_at`, non-empty `evidence[]`, optional `supersedes`,
//!   `affected_sections[]`, validated `gates_rerun[]`, and optional `adr`/`scope`/`expires_at`.

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::Digest;
use fpline_core::hash::{Hasher, hash};

use crate::toml::{self, Table, Value};
use crate::{ErrorKind, MAX_REGISTRY_BYTES, RegistryError, SCHEMA_VERSION};

/// Who owns and may close an OPEN item (§54.5 rule 2).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum OpenOwnerClass {
    Owner,
    OwnerWithCounsel,
    Lead,
    Section,
}

impl OpenOwnerClass {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "owner" => Some(Self::Owner),
            "owner_with_counsel" => Some(Self::OwnerWithCounsel),
            "lead" => Some(Self::Lead),
            "section" => Some(Self::Section),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::OwnerWithCounsel => "owner_with_counsel",
            Self::Lead => "lead",
            Self::Section => "section",
        }
    }

    /// True if this item belongs to the §54.2 Owner Decision Queue (only closed by `odr_`).
    #[must_use]
    pub const fn is_owner_queue(self) -> bool {
        matches!(self, Self::Owner | Self::OwnerWithCounsel)
    }
}

/// Lifecycle status of a row in `registries/open.toml`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum OpenStatus {
    Open,
    Partial,
    Resolved,
}

impl OpenStatus {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "open" => Some(Self::Open),
            "partial" => Some(Self::Partial),
            "resolved" => Some(Self::Resolved),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Partial => "partial",
            Self::Resolved => "resolved",
        }
    }
}

/// One validated row in `registries/open.toml`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpenRow {
    pub id: String,
    pub aliases: Vec<String>,
    pub question: String,
    pub owner: OpenOwnerClass,
    pub owner_detail: String,
    pub decided_by: String,
    pub default: String,
    pub blocks: Vec<String>,
    pub blocking_milestones: Vec<String>,
    pub needed_by: String,
    pub needed_by_display: String,
    pub options: Vec<String>,
    pub evidence_links: Vec<String>,
    pub status: OpenStatus,
    pub question_digest: Digest,
}

impl OpenRow {
    /// True if `blocks` names at least one concrete target (i.e., not `["none"]`).
    #[must_use]
    pub fn blocks_anything(&self) -> bool {
        !(self.blocks.len() == 1 && self.blocks[0] == "none")
    }
}

/// Loaded, validated, canonically ordered OPEN decision queue registry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpenRegistry {
    epoch: u64,
    rows: Vec<OpenRow>,
    id_index: BTreeMap<String, usize>,
    alias_index: BTreeMap<String, usize>,
    canonical: String,
    digest: Digest,
    authored_digest: Digest,
}

impl OpenRegistry {
    /// Load and validate `registries/open.toml` under GATE-OPEN-01.
    pub fn load(text: &str) -> Result<Self, RegistryError> {
        let authored_digest = hash(text.as_bytes());
        let mut doc = toml::parse(text)
            .map_err(|e| err("<document>", "<syntax>", ErrorKind::Syntax, e))?;

        let version = req_uint(&doc, "<document>", "schema_version")?;
        if version != u64::from(SCHEMA_VERSION) {
            return Err(err(
                "<document>",
                "schema_version",
                ErrorKind::UnsupportedSchema,
                "only schema_version = 1 is supported",
            ));
        }
        let reg_name = req_string(&doc, "<document>", "registry")?;
        if reg_name != "open" {
            return Err(err(
                "<document>",
                "registry",
                ErrorKind::InvalidValue,
                "registry must be \"open\"",
            ));
        }
        let epoch = req_uint(&doc, "<document>", "epoch")?;
        if epoch == 0 {
            return Err(err(
                "<document>",
                "epoch",
                ErrorKind::InvalidValue,
                "epoch must be positive",
            ));
        }
        for key in doc.keys() {
            if !matches!(key.as_str(), "registry" | "schema_version" | "epoch" | "opens") {
                return Err(err(
                    "<document>",
                    key,
                    ErrorKind::UnknownField,
                    "unexpected top-level field in open.toml",
                ));
            }
        }

        let raw_rows = match doc.remove("opens") {
            Some(Value::Array(arr)) if !arr.is_empty() => arr,
            Some(Value::Array(_)) => {
                return Err(err(
                    "<document>",
                    "opens",
                    ErrorKind::InvalidValue,
                    "opens array must not be empty",
                ));
            }
            Some(_) => {
                return Err(err(
                    "<document>",
                    "opens",
                    ErrorKind::WrongType,
                    "opens must be an array of [[opens]] tables",
                ));
            }
            None => {
                return Err(err(
                    "<document>",
                    "opens",
                    ErrorKind::MissingField,
                    "required [[opens]] rows are absent",
                ));
            }
        };

        let mut parsed_pairs: Vec<(OpenRow, Value)> = Vec::with_capacity(raw_rows.len());
        let mut seen_ids = BTreeSet::new();
        let mut seen_aliases = BTreeSet::new();

        for (idx, val) in raw_rows.into_iter().enumerate() {
            let Value::Table(table) = val else {
                return Err(err(
                    &format!("opens[{idx}]"),
                    "opens",
                    ErrorKind::WrongType,
                    "expected [[opens]] row table",
                ));
            };
            let row = parse_open_row(&table, idx)?;
            if !seen_ids.insert(row.id.clone()) {
                return Err(err(
                    &row.id,
                    "id",
                    ErrorKind::DuplicateIdentity,
                    "duplicate canonical OPEN id",
                ));
            }
            for alias in &row.aliases {
                if alias == &row.id || !seen_aliases.insert(alias.clone()) {
                    return Err(err(
                        &row.id,
                        "aliases",
                        ErrorKind::DuplicateIdentity,
                        format!("duplicate or self-colliding alias '{alias}'"),
                    ));
                }
            }
            parsed_pairs.push((row, Value::Table(table)));
        }

        // Cross-check that no alias collides with any canonical OPEN id.
        for (row, _) in &parsed_pairs {
            for alias in &row.aliases {
                if seen_ids.contains(alias) {
                    return Err(err(
                        &row.id,
                        "aliases",
                        ErrorKind::DuplicateIdentity,
                        format!("alias '{alias}' collides with a canonical OPEN id"),
                    ));
                }
            }
        }

        // Deterministic sort by `(needed_by, id)` invariant to input permutation!
        parsed_pairs.sort_by(|(a, _), (b, _)| {
            a.needed_by
                .cmp(&b.needed_by)
                .then_with(|| a.id.cmp(&b.id))
        });

        let mut rows = Vec::with_capacity(parsed_pairs.len());
        let mut canonical_rows = Vec::with_capacity(parsed_pairs.len());
        let mut id_index = BTreeMap::new();
        let mut alias_index = BTreeMap::new();
        for (pos, (row, table_val)) in parsed_pairs.into_iter().enumerate() {
            id_index.insert(row.id.clone(), pos);
            for alias in &row.aliases {
                alias_index.insert(alias.clone(), pos);
            }
            rows.push(row);
            canonical_rows.push(table_val);
        }

        doc.insert("opens".into(), Value::Array(canonical_rows));
        let canonical = toml::canonical(&doc);
        if canonical.len() > MAX_REGISTRY_BYTES {
            return Err(err(
                "<document>",
                "<canonical>",
                ErrorKind::InvalidValue,
                "canonical open.toml exceeds the 4 MiB bound",
            ));
        }
        let digest = hash(canonical.as_bytes());

        Ok(Self {
            epoch,
            rows,
            id_index,
            alias_index,
            canonical,
            digest,
            authored_digest,
        })
    }

    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    #[must_use]
    pub fn rows(&self) -> &[OpenRow] {
        &self.rows
    }

    #[must_use]
    pub fn canonical_toml(&self) -> &str {
        &self.canonical
    }

    /// Canonical BLAKE3 digest (invariant to input row permutation).
    #[must_use]
    pub const fn digest(&self) -> Digest {
        self.digest
    }

    /// Raw authored file BLAKE3 digest (`§54.4`, BD-421 boundary).
    #[must_use]
    pub const fn authored_digest(&self) -> Digest {
        self.authored_digest
    }

    /// Resolve either a canonical OPEN ID (`OPEN-010`) or any registered alias (`OPEN-EBB-HARVEST`).
    #[must_use]
    pub fn resolve_id(&self, id_or_alias: &str) -> Option<&OpenRow> {
        let key = id_or_alias.trim();
        if let Some(&idx) = self.id_index.get(key) {
            return self.rows.get(idx);
        }
        if let Some(&idx) = self.alias_index.get(key) {
            return self.rows.get(idx);
        }
        None
    }

    /// Filter rows deterministically (preserving `(needed_by, id)` sort order).
    #[must_use]
    pub fn list(
        &self,
        owner_only: bool,
        blocking_milestone: Option<&str>,
        status: Option<OpenStatus>,
    ) -> Vec<&OpenRow> {
        self.rows
            .iter()
            .filter(|row| {
                if owner_only && !row.owner.is_owner_queue() {
                    return false;
                }
                if let Some(m) = blocking_milestone
                    && !row
                        .blocking_milestones
                        .iter()
                        .any(|bm| bm.eq_ignore_ascii_case(m))
                {
                    return false;
                }
                if let Some(st) = status
                    && row.status != st
                {
                    return false;
                }
                true
            })
            .collect()
    }
}

/// Append-only Owner Decision Record (`odr_`, §54.5 rule 5, BD-047).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OwnerDecisionRecord {
    pub odr_id: String,
    pub open_id: String,
    pub question_digest: Digest,
    pub decision: String,
    pub decider_role: String,
    pub decided_at: String,
    pub evidence: Vec<Digest>,
    pub supersedes: Option<String>,
    pub affected_sections: Vec<String>,
    pub gates_rerun: Vec<String>,
    pub adr: Option<String>,
    pub scope: Option<String>,
    pub expires_at: Option<String>,
}

/// Inputs to construct and validate a canonical `OwnerDecisionRecord`.
#[derive(Clone, Debug)]
pub struct OwnerDecisionInput {
    pub open_id: String,
    pub question_digest: Digest,
    pub decision: String,
    pub decider_role: String,
    pub decided_at: String,
    pub evidence: Vec<Digest>,
    pub supersedes: Option<String>,
    pub affected_sections: Vec<String>,
    pub gates_rerun: Vec<String>,
    pub adr: Option<String>,
    pub scope: Option<String>,
    pub expires_at: Option<String>,
}

impl OwnerDecisionRecord {
    /// Validate §54.5 rule 5 fields, verify every `gates_rerun[]` identifier against
    /// registered gate IDs, and derive the deterministic `odr_<hex16>` identity.
    pub fn build(input: OwnerDecisionInput) -> Result<Self, RegistryError> {
        let open_id = input.open_id.trim();
        if !open_id.starts_with("OPEN-") {
            return Err(err(
                open_id,
                "open_id",
                ErrorKind::InvalidValue,
                "open_id must start with OPEN-",
            ));
        }
        let decision = input.decision.trim();
        if decision.is_empty() {
            return Err(err(
                open_id,
                "decision",
                ErrorKind::MissingField,
                "decision text must be non-empty",
            ));
        }
        let decider_role = input.decider_role.trim();
        if decider_role.is_empty() {
            return Err(err(
                open_id,
                "decider_role",
                ErrorKind::MissingField,
                "decider_role must be non-empty",
            ));
        }
        let decided_at = input.decided_at.trim();
        let decided_unix = parse_iso_timestamp_unix_secs(decided_at).map_err(|msg| {
            err(
                open_id,
                "decided_at",
                ErrorKind::InvalidValue,
                msg,
            )
        })?;
        if let Some(ref exp) = input.expires_at {
            let exp_unix = parse_iso_timestamp_unix_secs(exp.trim()).map_err(|msg| {
                err(
                    open_id,
                    "expires_at",
                    ErrorKind::InvalidValue,
                    msg,
                )
            })?;
            if exp_unix < decided_unix {
                return Err(err(
                    open_id,
                    "expires_at",
                    ErrorKind::InvalidValue,
                    "expires_at must not precede decided_at",
                ));
            }
        }
        if input.evidence.is_empty() {
            return Err(err(
                open_id,
                "evidence",
                ErrorKind::MissingField,
                "owner decision requires at least one evidence digest",
            ));
        }
        for d in &input.evidence {
            if d.as_bytes() == &[0u8; 32] {
                return Err(err(
                    open_id,
                    "evidence",
                    ErrorKind::InvalidValue,
                    "evidence digest cannot be all-zero",
                ));
            }
        }
        if let Some(ref sup) = input.supersedes
            && !sup.starts_with("odr_")
        {
            return Err(err(
                open_id,
                "supersedes",
                ErrorKind::InvalidValue,
                "supersedes must reference an existing odr_ identifier",
            ));
        }
        for gate in &input.gates_rerun {
            if !is_registered_gate_id(gate) {
                return Err(err(
                    open_id,
                    "gates_rerun",
                    ErrorKind::InvalidValue,
                    format!("unregistered gate id '{gate}' in gates_rerun"),
                ));
            }
        }

        let odr_id = compute_odr_id(
            open_id,
            input.question_digest,
            decision,
            decider_role,
            decided_at,
            &input.evidence,
            input.supersedes.as_deref(),
            &input.affected_sections,
            &input.gates_rerun,
            input.adr.as_deref(),
            input.scope.as_deref(),
            input.expires_at.as_deref(),
        );

        Ok(Self {
            odr_id,
            open_id: open_id.to_owned(),
            question_digest: input.question_digest,
            decision: decision.to_owned(),
            decider_role: decider_role.to_owned(),
            decided_at: decided_at.to_owned(),
            evidence: input.evidence,
            supersedes: input.supersedes,
            affected_sections: input.affected_sections,
            gates_rerun: input.gates_rerun,
            adr: input.adr,
            scope: input.scope,
            expires_at: input.expires_at,
        })
    }
}

/// Deterministic `odr_<hex16>` identity over ALL canonical §54.5 decision fields
/// (including `affected_sections`, `adr`, `scope`, and `expires_at` so distinct narrow or
/// time-bounded approvals never collide).
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn compute_odr_id(
    open_id: &str,
    question_digest: Digest,
    decision: &str,
    decider_role: &str,
    decided_at: &str,
    evidence: &[Digest],
    supersedes: Option<&str>,
    affected_sections: &[String],
    gates_rerun: &[String],
    adr: Option<&str>,
    scope: Option<&str>,
    expires_at: Option<&str>,
) -> String {
    fn lp(h: &mut Hasher, s: &str) {
        h.update(&(s.len() as u32).to_le_bytes());
        h.update(s.as_bytes());
    }
    fn lp_opt(h: &mut Hasher, opt: Option<&str>) {
        match opt {
            None => {
                h.update(&[0u8]);
            }
            Some(s) => {
                h.update(&[1u8]);
                lp(h, s);
            }
        }
    }
    let mut h = Hasher::new();
    h.update(b"fpline.odr.v2\0");
    lp(&mut h, open_id);
    h.update(question_digest.as_bytes());
    lp(&mut h, decision);
    lp(&mut h, decider_role);
    lp(&mut h, decided_at);
    h.update(&(evidence.len() as u32).to_le_bytes());
    for d in evidence {
        h.update(d.as_bytes());
    }
    lp_opt(&mut h, supersedes);
    h.update(&(affected_sections.len() as u32).to_le_bytes());
    for sec in affected_sections {
        lp(&mut h, sec);
    }
    h.update(&(gates_rerun.len() as u32).to_le_bytes());
    for g in gates_rerun {
        lp(&mut h, g);
    }
    lp_opt(&mut h, adr);
    lp_opt(&mut h, scope);
    lp_opt(&mut h, expires_at);
    let digest = h.finalize();
    format!("odr_{}", &digest.to_hex()[..16])
}

/// Strictly parse canonical ISO date (`YYYY-MM-DD`) or UTC timestamp (`YYYY-MM-DDTHH:MM:SSZ`)
/// into exact proleptic Gregorian Unix seconds. Rejects arbitrary non-date tokens.
pub fn parse_iso_timestamp_unix_secs(raw: &str) -> Result<i64, &'static str> {
    let s = raw.trim();
    let b = s.as_bytes();
    let parse_u32 = |slice: &[u8]| -> Option<u32> {
        let mut acc = 0u32;
        for &c in slice {
            if !c.is_ascii_digit() {
                return None;
            }
            acc = acc * 10 + u32::from(c - b'0');
        }
        Some(acc)
    };
    let (year, month, day, hour, min, sec) = if b.len() == 10 {
        if b[4] != b'-' || b[7] != b'-' {
            return Err("expected canonical ISO date YYYY-MM-DD or UTC YYYY-MM-DDTHH:MM:SSZ");
        }
        let y = parse_u32(&b[0..4]).ok_or("invalid year in ISO date")?;
        let m = parse_u32(&b[5..7]).ok_or("invalid month in ISO date")?;
        let d = parse_u32(&b[8..10]).ok_or("invalid day in ISO date")?;
        (y, m, d, 0, 0, 0)
    } else if b.len() == 20 {
        if b[4] != b'-'
            || b[7] != b'-'
            || b[10] != b'T'
            || b[13] != b':'
            || b[16] != b':'
            || b[19] != b'Z'
        {
            return Err("expected canonical ISO date YYYY-MM-DD or UTC YYYY-MM-DDTHH:MM:SSZ");
        }
        let y = parse_u32(&b[0..4]).ok_or("invalid year in ISO timestamp")?;
        let m = parse_u32(&b[5..7]).ok_or("invalid month in ISO timestamp")?;
        let d = parse_u32(&b[8..10]).ok_or("invalid day in ISO timestamp")?;
        let hh = parse_u32(&b[11..13]).ok_or("invalid hour in ISO timestamp")?;
        let mm = parse_u32(&b[14..16]).ok_or("invalid minute in ISO timestamp")?;
        let ss = parse_u32(&b[17..19]).ok_or("invalid second in ISO timestamp")?;
        (y, m, d, hh, mm, ss)
    } else {
        return Err("expected canonical ISO date YYYY-MM-DD or UTC YYYY-MM-DDTHH:MM:SSZ");
    };
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) {
        return Err("ISO date year/month out of valid range");
    }
    let is_leap = (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap => 29,
        2 => 28,
        _ => unreachable!(),
    };
    if day == 0 || day > max_day || hour > 23 || min > 59 || sec > 59 {
        return Err("ISO date/time component out of calendar range");
    }
    // Howard Hinnant civil-from-days inverse (exact proleptic Gregorian days since 1970-01-01).
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Ok(days * 86_400 + i64::from(hour) * 3_600 + i64::from(min) * 60 + i64::from(sec))
}

/// Canonical registered M0-M6 gate and known-answer IDs (§52.3, §54.2).
///
/// Both base gate IDs AND scoped gate IDs must match the exact registered allowlists;
/// arbitrary unpinned `/suffix` paths are refused.
#[must_use]
pub fn is_registered_gate_id(gate_id: &str) -> bool {
    let trimmed = gate_id.trim();
    REGISTERED_GATE_IDS.contains(&trimmed) || REGISTERED_SCOPED_GATE_IDS.contains(&trimmed)
}

const REGISTERED_SCOPED_GATE_IDS: &[&str] = &[
    "GATE-AGENDA-01/M2/agenda",
    "GATE-BLOW-01/M4/balance-cell",
    "GATE-CAP-01/M4/archive",
    "GATE-CAP-01/M4/posted-index",
    "GATE-CBR-01/M2/public-smoke",
    "GATE-CBR-02/M2/gym-transcript",
    "GATE-CORE-02/M0/export_fuzz",
    "GATE-CORE-02/M0/golden",
    "GATE-CORE-02/M0/static",
    "GATE-CORE-12/M0/internal",
    "GATE-CORE-12/M2/public",
    "GATE-COUP-02/M0/live-dependency",
    "GATE-COUP-04/M0/mr-1",
    "GATE-COUP-04/M0/mr-2",
    "GATE-COUP-04/M0/mr-3",
    "GATE-COUP-04/M0/mr-4",
    "GATE-DATA-01/M0/catalogue",
    "GATE-DATA-01/M0/linkcheck",
    "GATE-DATA-05/M3/source-graph",
    "GATE-DATA-06/M3/station-match",
    "GATE-DATA-09/M3/hindcast-freeze",
    "GATE-DATA-10/M5/partner",
    "GATE-DEC-02/M1/calibration-status",
    "GATE-DLV-05/M5/evidence-map",
    "GATE-DLV-06/M6/read-only-api",
    "GATE-EOS-TABLE-01/M3/tabulated-scope",
    "GATE-FILE-03/M3/stamp",
    "GATE-FSIM-DRIFT/standing/report",
    "GATE-FSIM-LEAF-01/M3/admission",
    "GATE-FSIM-LEAF-02/M3/behaviour",
    "GATE-FSIM-LEAF-03/M3/contract",
    "GATE-FSIM-RECONV/standing/trigger",
    "GATE-GIRTH-KAT-01/M3/published-cards",
    "GATE-GYM-HUMAN-01/M6/parity",
    "GATE-GYM-MEMO-01/M3/parity",
    "GATE-GYM-NULL-01/M2/pilot-status",
    "GATE-GYM-NULL-01/release/rank-admission",
    "GATE-GYM-STATREV-01/M6/tail-severity",
    "GATE-GYM-THRU-01/M3/tier",
    "GATE-HYD-CAL/M3/viking",
    "GATE-HYD-DLP/M3/viking",
    "GATE-HYD-DLP/M4/alliance",
    "GATE-HYD-T6/M3/viking",
    "GATE-MEAS-05/M3/base-law",
    "GATE-MEAS-05/M4/alliance-archive",
    "GATE-MEAS-05/M4/alliance-law",
    "GATE-MKT-02/M4/nbpl",
    "GATE-NET-RECON-01/M3/named",
    "GATE-PACK-01/M3/two-host-pack",
    "GATE-PHYS-ADEQ/M3/synthetic",
    "GATE-PHYS-LONGSTEP/M3/event-free",
    "GATE-PHYS-THRU/M3/synthetic",
    "GATE-PHYS-VER/M3/synthetic",
    "GATE-PHYS-VER/M4/branched-feasibility",
    "GATE-RB-02/M1/internal",
    "GATE-RB-06/M1/t3",
    "GATE-RB-07/M1/t4",
    "GATE-ROBOT-01/M2/workbench",
    "GATE-SCHED-03/M3/archive",
    "GATE-SCHED-03/M3/synthetic",
    "GATE-SCOPE-01/M0/profiles",
    "GATE-SPEC-01/M4-M6/generated-views",
    "GATE-STOR-01/M4/192",
    "GATE-SYS-01/M0/coverage",
    "GATE-TRF-06/M1/synthetic",
    "GATE-TRF-06/M2/regco",
    "GATE-TRF-06/M4/full-lineage",
    "GATE-UPSTREAM-01/M3/contribution-probe",
    "GATE-VERBS-01/M0/cli",
    "GATE-VERBS-01/M1/transport",
    "KA-BLOW-01/M3/inventory",
    "KA-BLOW-03/M3/component-inventory",
    "KA-CAPX-01/M3/synthetic-looping",
    "KA-CON-01/M3/npw-fixture",
    "KA-DATA-05/M3/gtn-capacity",
    "KA-DATA-06/M3/offset-fit",
    "KA-DATA-08/M3/aer-tail",
    "KA-DATA-09/M3/gtn-final-cycle",
    "KA-DATA-13/M3/aer-fit",
    "KA-FLU-04/M3/pr-thermo",
    "KA-FLU-05/M3/component-hv",
    "KA-FLU-06/M3/card-schema",
    "KA-FLU-08/M3/gas",
    "KA-FLU-08/M3/liquid",
    "KA-MEAS-05/M1/retained-used",
    "KA-MEAS-06/M2/e2-close",
    "KA-NET-03/M3/restation",
    "KA-PIG-01/M4/deming",
    "KA-PIG-03/M4/weld-alignment",
    "KA-RB-02/M0/ceiling-nowcast",
    "KA-RB-02/M0/movement",
    "KA-RB-02/M0/multiplier",
    "KA-RB-02/M2/ceiling-audit",
    "KA-RB-05/official",
    "KA-SUB-07/M3/crs",
];

const REGISTERED_GATE_IDS: &[&str] = &[
    "GATE-AGENDA-01",
    "GATE-BLOW-01",
    "GATE-BLOW-02",
    "GATE-BLOW-03",
    "GATE-CAL-NULL",
    "GATE-CAP-01",
    "GATE-CAP-02",
    "GATE-CAP-03",
    "GATE-CAPX-01",
    "GATE-CAPX-02",
    "GATE-CAPX-03",
    "GATE-CAPX-04",
    "GATE-CBR-01",
    "GATE-CBR-02",
    "GATE-CBR-03",
    "GATE-CEO-E2E-01",
    "GATE-CEO-PLAY-01",
    "GATE-CHECK-01",
    "GATE-CLOSE-01",
    "GATE-CMP-RESP-01",
    "GATE-CONSOLE-01",
    "GATE-CORE-01",
    "GATE-CORE-02",
    "GATE-CORE-03",
    "GATE-CORE-04",
    "GATE-CORE-05",
    "GATE-CORE-06",
    "GATE-CORE-07",
    "GATE-CORE-08",
    "GATE-CORE-09",
    "GATE-CORE-10",
    "GATE-CORE-11",
    "GATE-CORE-12",
    "GATE-CORE-13",
    "GATE-CORE-14",
    "GATE-CORE-15",
    "GATE-CORE-16",
    "GATE-CORE-17",
    "GATE-CORE-18",
    "GATE-CORE-19",
    "GATE-CORE-20",
    "GATE-CORE-21",
    "GATE-COUP-01",
    "GATE-COUP-02",
    "GATE-COUP-03",
    "GATE-COUP-04",
    "GATE-CRYO-01",
    "GATE-DATA-01",
    "GATE-DATA-02",
    "GATE-DATA-03",
    "GATE-DATA-04",
    "GATE-DATA-05",
    "GATE-DATA-06",
    "GATE-DATA-07",
    "GATE-DATA-08",
    "GATE-DATA-09",
    "GATE-DATA-10",
    "GATE-DEBRIEF-01",
    "GATE-DEBRIEF-02",
    "GATE-DEC-01",
    "GATE-DEC-02",
    "GATE-DEC-03",
    "GATE-DEC-04",
    "GATE-DET-01",
    "GATE-DIFF-01",
    "GATE-DIFF-02",
    "GATE-DLV-00",
    "GATE-DLV-01",
    "GATE-DLV-02",
    "GATE-DLV-03",
    "GATE-DLV-04",
    "GATE-DLV-05",
    "GATE-DLV-06",
    "GATE-EOS-NIST",
    "GATE-EOS-TABLE-01",
    "GATE-FA-01",
    "GATE-FA-02",
    "GATE-FA-03",
    "GATE-FILE-01",
    "GATE-FILE-02",
    "GATE-FILE-03",
    "GATE-FILE-04",
    "GATE-FILE-05",
    "GATE-FLU-CARDS-01",
    "GATE-FREE-02",
    "GATE-FSIM-DRIFT",
    "GATE-FSIM-LEAF",
    "GATE-FSIM-LEAF-01",
    "GATE-FSIM-LEAF-02",
    "GATE-FSIM-LEAF-03",
    "GATE-FSIM-RECONV",
    "GATE-GATE-01",
    "GATE-GEN-01",
    "GATE-GIRTH-KAT",
    "GATE-GIRTH-KAT-01",
    "GATE-GIRTH-PUB-01",
    "GATE-GIRTH-REPRO-01",
    "GATE-GYM-ADVISE-01",
    "GATE-GYM-AUDIT-01",
    "GATE-GYM-BOUND-01",
    "GATE-GYM-CHALLENGE-01",
    "GATE-GYM-ENS-01",
    "GATE-GYM-EPOCH-01",
    "GATE-GYM-HAZ-01",
    "GATE-GYM-HUMAN-01",
    "GATE-GYM-MEMO-01",
    "GATE-GYM-NULL-01",
    "GATE-GYM-OBS-01",
    "GATE-GYM-PARITY-01",
    "GATE-GYM-PROBE-01",
    "GATE-GYM-REPLAY-01",
    "GATE-GYM-RESPONSE-01",
    "GATE-GYM-RESUME-01",
    "GATE-GYM-SCORE-01",
    "GATE-GYM-SEAL-01",
    "GATE-GYM-SHARE-01",
    "GATE-GYM-STATREV-01",
    "GATE-GYM-STEP-01",
    "GATE-GYM-TEXT-01",
    "GATE-GYM-THRU-01",
    "GATE-GYM-TV-01",
    "GATE-GYM-VALIDITY-01",
    "GATE-GYM-VERB-01",
    "GATE-GYM-WALL-01",
    "GATE-HOOP-GEN-01",
    "GATE-HOOP-GEN-02",
    "GATE-HOOP-HAZ-01",
    "GATE-HOOP-LDS-01",
    "GATE-HOOP-SEV-01",
    "GATE-HOOP-TARP-01",
    "GATE-HYD-CAL",
    "GATE-HYD-DLP",
    "GATE-HYD-T6",
    "GATE-LIQ-01",
    "GATE-LIQ-02",
    "GATE-LIQ-EVENT-01",
    "GATE-LRS-META",
    "GATE-MEAS-01",
    "GATE-MEAS-02",
    "GATE-MEAS-03",
    "GATE-MEAS-04",
    "GATE-MEAS-05",
    "GATE-MEAS-DESIGN-01",
    "GATE-MEDIUM-CO2-01",
    "GATE-MEDIUM-H2-01",
    "GATE-MEDIUM-LIQ-01",
    "GATE-MKT-01",
    "GATE-MKT-02",
    "GATE-MKT-03",
    "GATE-MULTINODE-01",
    "GATE-NAME-01",
    "GATE-NET-RECON-01",
    "GATE-NET-REG-01",
    "GATE-NET-XWALK-01",
    "GATE-OPEN-01",
    "GATE-ORG-01",
    "GATE-OSN-REGIME",
    "GATE-OT-01",
    "GATE-PACK-01",
    "GATE-PHYS-ADEQ",
    "GATE-PHYS-LONGSTEP",
    "GATE-PHYS-THRU",
    "GATE-PHYS-VER",
    "GATE-PIG-01",
    "GATE-PIN-BUMP",
    "GATE-PLAN-LINT-01",
    "GATE-PLUMB-E5",
    "GATE-PROG-01",
    "GATE-QST-01",
    "GATE-QST-02",
    "GATE-RB-01",
    "GATE-RB-02",
    "GATE-RB-03",
    "GATE-RB-04",
    "GATE-RB-05",
    "GATE-RB-06",
    "GATE-RB-07",
    "GATE-RB-FC",
    "GATE-RB-KA",
    "GATE-RB-REV",
    "GATE-REF-01",
    "GATE-REG-01",
    "GATE-REG-02",
    "GATE-RESTORE-01",
    "GATE-ROBOT-01",
    "GATE-ROBOT-02",
    "GATE-RQ-01",
    "GATE-SCHED-01",
    "GATE-SCHED-02",
    "GATE-SCHED-03",
    "GATE-SCOPE-01",
    "GATE-SEC-01",
    "GATE-SEC-TEXT-01",
    "GATE-SPEC-01",
    "GATE-SPEC-02",
    "GATE-STOR-01",
    "GATE-STOR-02",
    "GATE-STOR-03",
    "GATE-STORE-01",
    "GATE-SYS-01",
    "GATE-TEL-01",
    "GATE-TRENCH-LAB-01",
    "GATE-TRF-01",
    "GATE-TRF-02",
    "GATE-TRF-03",
    "GATE-TRF-04",
    "GATE-TRF-05",
    "GATE-TRF-06",
    "GATE-TRF-CAPTURE",
    "GATE-TRF-COS",
    "GATE-TRF-HAZARD",
    "GATE-TRF-LADDER",
    "GATE-TRF-LEGAL",
    "GATE-TUTOR-01",
    "GATE-UNITS-01",
    "GATE-UPSTREAM-01",
    "GATE-VERBS-01",
    "GATE-WALL-01",
    "GATE-WF-01",
    "GATE-WORD-01",
    "GATE-WORK-01",
    "KA-BLOW-01",
    "KA-BLOW-02",
    "KA-BLOW-03",
    "KA-BLOW-04",
    "KA-CAP-01",
    "KA-CAP-02",
    "KA-CAP-03",
    "KA-CAP-04",
    "KA-CAP-05",
    "KA-CAP-06",
    "KA-CAP-07",
    "KA-CAPX-01",
    "KA-CAPX-02",
    "KA-CAPX-03",
    "KA-CAPX-04",
    "KA-CAPX-05",
    "KA-CAPX-06",
    "KA-CAPX-07",
    "KA-CON-01",
    "KA-CON-02",
    "KA-CON-03",
    "KA-CORE-01",
    "KA-CORE-02",
    "KA-CORE-03",
    "KA-CORE-04",
    "KA-CORE-05",
    "KA-CRYO-01",
    "KA-DATA-01",
    "KA-DATA-02",
    "KA-DATA-03",
    "KA-DATA-04",
    "KA-DATA-05",
    "KA-DATA-06",
    "KA-DATA-07",
    "KA-DATA-08",
    "KA-DATA-09",
    "KA-DATA-10",
    "KA-DATA-11",
    "KA-DATA-12",
    "KA-DATA-13",
    "KA-DEC-01",
    "KA-DEC-02",
    "KA-FA-01",
    "KA-FA-02",
    "KA-FA-03",
    "KA-FA-04",
    "KA-FA-05",
    "KA-FA-06",
    "KA-FA-07",
    "KA-FA-08",
    "KA-FILE-01",
    "KA-FLU-01",
    "KA-FLU-02",
    "KA-FLU-03",
    "KA-FLU-04",
    "KA-FLU-05",
    "KA-FLU-06",
    "KA-FLU-08",
    "KA-HOOP-01",
    "KA-HOOP-02",
    "KA-HOOP-03",
    "KA-HOOP-04",
    "KA-HOOP-05",
    "KA-HOOP-06",
    "KA-HOOP-07",
    "KA-HOOP-08",
    "KA-HYD-01",
    "KA-HYD-02",
    "KA-HYD-03",
    "KA-HYD-04",
    "KA-HYD-05",
    "KA-HYD-06",
    "KA-HYD-07",
    "KA-HYD-08",
    "KA-HYD-09",
    "KA-LIQ-01",
    "KA-LIQ-02",
    "KA-LIQ-03",
    "KA-LIQ-04",
    "KA-LIQ-05",
    "KA-MEAS-01",
    "KA-MEAS-02",
    "KA-MEAS-03",
    "KA-MEAS-04",
    "KA-MEAS-05",
    "KA-MEAS-06",
    "KA-MEAS-07",
    "KA-MKT-01",
    "KA-NET-01",
    "KA-NET-02",
    "KA-NET-03",
    "KA-PIG-01",
    "KA-PIG-02",
    "KA-PIG-03",
    "KA-PIG-04",
    "KA-PIG-05",
    "KA-PIG-06",
    "KA-RB-01",
    "KA-RB-01R",
    "KA-RB-02",
    "KA-RB-03",
    "KA-RB-04",
    "KA-RB-05",
    "KA-RB-06",
    "KA-RB-GAS",
    "KA-SCHED-01",
    "KA-SCHED-02",
    "KA-SCHED-03",
    "KA-SCHED-04",
    "KA-SCHED-05",
    "KA-SCHED-06",
    "KA-STOR-01",
    "KA-STOR-02",
    "KA-STOR-03",
    "KA-SUB-01",
    "KA-SUB-02",
    "KA-SUB-03",
    "KA-SUB-04",
    "KA-SUB-06",
    "KA-SUB-07",
    "KA-SUB-08",
    "KA-SUB-09",
    "KA-SUB-10",
    "KA-SUB-11",
    "KA-SUB-12",
    "KA-SUB-13",
    "KA-SUB-14",
    "KA-SUB-15",
    "KA-SUB-16",
    "KA-SUB-17",
    "KA-SUB-18",
    "KA-TAIL-01",
    "KA-TRF-01",
    "KA-TRF-02",
    "KA-TRF-03",
    "KA-TRF-04",
];

fn parse_open_row(table: &Table, idx: usize) -> Result<OpenRow, RegistryError> {
    let fallback_row = format!("opens[{idx}]");
    let id = req_string(table, &fallback_row, "id")?;
    if !id.starts_with("OPEN-") {
        return Err(err(
            &id,
            "id",
            ErrorKind::InvalidValue,
            "OPEN id must begin with \"OPEN-\"",
        ));
    }

    const ALLOWED: &[&str] = &[
        "id",
        "aliases",
        "question",
        "owner",
        "owner_detail",
        "decided_by",
        "default",
        "blocks",
        "blocking_milestones",
        "needed_by",
        "needed_by_display",
        "options",
        "evidence_links",
        "status",
    ];
    for key in table.keys() {
        if !ALLOWED.contains(&key.as_str()) {
            return Err(err(
                &id,
                key,
                ErrorKind::UnknownField,
                "unknown field in [[opens]] row",
            ));
        }
    }

    let aliases = opt_string_array(table, &id, "aliases")?;
    let question = req_string(table, &id, "question")?;
    let owner_str = req_string(table, &id, "owner")?;
    let owner = OpenOwnerClass::parse(&owner_str).ok_or_else(|| {
        err(
            &id,
            "owner",
            ErrorKind::InvalidValue,
            format!("invalid owner class '{owner_str}'"),
        )
    })?;
    let owner_detail = req_string(table, &id, "owner_detail")?;
    let decided_by = req_string(table, &id, "decided_by")?;
    let default = req_string(table, &id, "default")?;
    let blocks = req_string_array(table, &id, "blocks")?;
    if blocks.is_empty() {
        return Err(err(
            &id,
            "blocks",
            ErrorKind::MissingField,
            "GATE-OPEN-01: blocks must be non-empty (use [\"none\"] when non-blocking)",
        ));
    }
    let blocking_milestones = opt_string_array(table, &id, "blocking_milestones")?;
    for ms in &blocking_milestones {
        if !matches!(ms.as_str(), "M0" | "M1" | "M2" | "M3" | "M4" | "M5" | "M6") {
            return Err(err(
                &id,
                "blocking_milestones",
                ErrorKind::InvalidValue,
                format!("invalid milestone '{ms}'; expected M0..M6"),
            ));
        }
    }
    let needed_by = req_string(table, &id, "needed_by")?;
    let needed_by_display = req_string(table, &id, "needed_by_display")?;
    let options = req_string_array(table, &id, "options")?;
    if options.is_empty() {
        return Err(err(
            &id,
            "options",
            ErrorKind::MissingField,
            "options must be non-empty",
        ));
    }
    let evidence_links = opt_string_array(table, &id, "evidence_links")?;
    let status_str = req_string(table, &id, "status")?;
    let status = OpenStatus::parse(&status_str).ok_or_else(|| {
        err(
            &id,
            "status",
            ErrorKind::InvalidValue,
            format!("invalid status '{status_str}'; expected open|partial|resolved"),
        )
    })?;

    let mut qh = Hasher::new();
    qh.update(b"fpline.open.question.v1\0");
    qh.update(id.as_bytes());
    qh.update(b"\0");
    qh.update(question.as_bytes());
    let question_digest = qh.finalize();

    Ok(OpenRow {
        id,
        aliases,
        question,
        owner,
        owner_detail,
        decided_by,
        default,
        blocks,
        blocking_milestones,
        needed_by,
        needed_by_display,
        options,
        evidence_links,
        status,
        question_digest,
    })
}

fn req_uint(table: &Table, row: &str, field: &str) -> Result<u64, RegistryError> {
    match table.get(field) {
        Some(Value::Int(n)) if *n >= 0 => Ok(*n as u64),
        Some(Value::Int(_)) => Err(err(row, field, ErrorKind::InvalidValue, "must be non-negative")),
        Some(_) => Err(err(row, field, ErrorKind::WrongType, "expected unsigned integer")),
        None => Err(err(row, field, ErrorKind::MissingField, "required field missing")),
    }
}

fn req_string(table: &Table, row: &str, field: &str) -> Result<String, RegistryError> {
    match table.get(field) {
        Some(Value::Str(s)) if !s.trim().is_empty() => Ok(s.clone()),
        Some(Value::Str(_)) => Err(err(row, field, ErrorKind::InvalidValue, "must not be empty")),
        Some(_) => Err(err(row, field, ErrorKind::WrongType, "expected string")),
        None => Err(err(row, field, ErrorKind::MissingField, "required field missing")),
    }
}

fn req_string_array(table: &Table, row: &str, field: &str) -> Result<Vec<String>, RegistryError> {
    match table.get(field) {
        Some(Value::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    Value::Str(s) if !s.trim().is_empty() => out.push(s.clone()),
                    Value::Str(_) => {
                        return Err(err(row, field, ErrorKind::InvalidValue, "array entry must not be empty"));
                    }
                    _ => return Err(err(row, field, ErrorKind::WrongType, "expected array of strings")),
                }
            }
            Ok(out)
        }
        Some(_) => Err(err(row, field, ErrorKind::WrongType, "expected array of strings")),
        None => Err(err(row, field, ErrorKind::MissingField, "required array missing")),
    }
}

fn opt_string_array(table: &Table, row: &str, field: &str) -> Result<Vec<String>, RegistryError> {
    if !table.contains_key(field) {
        return Ok(Vec::new());
    }
    req_string_array(table, row, field)
}

fn err(row: &str, field: &str, kind: ErrorKind, message: impl Into<String>) -> RegistryError {
    RegistryError {
        registry: "open".into(),
        row: row.into(),
        field: field.into(),
        kind,
        message: message.into(),
    }
}
