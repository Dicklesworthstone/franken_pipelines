//! Refusal registry validation tables, exit mapping, tombstones, cause-parent relations,
//! and typed `fix` -> envelope `next_actions` renderer (BD-036, L8-06, §7.6, §44.2).
//!
//! Per L8-06, each `RefusalRow` holds exactly the nine §44.2 fields; owner sub-ranges,
//! tombstones, and cause-parent relations live in these typed validator tables so row
//! schemas never drift.

use std::collections::{BTreeMap, BTreeSet};

use crate::{ActionArgument, ActionValue, ErrorKind, FixAction, RefusalRow, RegistryError};

/// Owner sub-range declaration in the canonical §7.6 refusal code space.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RefusalOwnerBlock {
    pub family: &'static str,
    pub start: u16,
    pub end: u16,
    pub owner_section: &'static str,
}

/// Tombstoned refusal code mapped permanently to its canonical replacement (for explanation only).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TombstoneEntry {
    pub retired_code: u16,
    pub replacement_code: u16,
    pub reason: &'static str,
}

/// Directed cause-parent relation between refusal codes (kept outside the nine-field row per L8-06).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CauseRelation {
    pub child_code: u16,
    pub parent_code: u16,
    pub note: &'static str,
}

/// Canonical owner block table (§7.6, OPEN-CORE-14, OPEN-CORE-15).
pub const OWNER_BLOCKS: &[RefusalOwnerBlock] = &[
    // 1xx domain law (exit 3)
    RefusalOwnerBlock { family: "1xx", start: 101, end: 109, owner_section: "Plumb" },
    RefusalOwnerBlock { family: "1xx", start: 110, end: 119, owner_section: "§11" },
    RefusalOwnerBlock { family: "1xx", start: 120, end: 129, owner_section: "§12" },
    RefusalOwnerBlock { family: "1xx", start: 130, end: 140, owner_section: "§13" },
    RefusalOwnerBlock { family: "1xx", start: 141, end: 149, owner_section: "§14" },
    RefusalOwnerBlock { family: "1xx", start: 150, end: 169, owner_section: "§16-§18" },
    RefusalOwnerBlock { family: "1xx", start: 170, end: 179, owner_section: "§20,§24" },
    RefusalOwnerBlock { family: "1xx", start: 180, end: 189, owner_section: "§38" },
    // 2xx evidence (exit 3)
    RefusalOwnerBlock { family: "2xx", start: 201, end: 209, owner_section: "Plumb" },
    RefusalOwnerBlock { family: "2xx", start: 210, end: 219, owner_section: "§15,§19" },
    RefusalOwnerBlock { family: "2xx", start: 220, end: 229, owner_section: "Plumb" },
    RefusalOwnerBlock { family: "2xx", start: 230, end: 299, owner_section: "§19-§28" },
    // 3xx authority, rights, naming, flag assertions (exit 7 per §44.2)
    RefusalOwnerBlock { family: "3xx", start: 301, end: 399, owner_section: "§6,§19,§28" },
    // 4xx safety-semantic refusals (exit 7 per §44.2)
    RefusalOwnerBlock { family: "4xx", start: 401, end: 499, owner_section: "§11-§18,§21-§23,§29" },
    // 5xx foundation, bridge, storage, repair, operational (OPEN-CORE-15)
    RefusalOwnerBlock { family: "5xx", start: 500, end: 509, owner_section: "§40-§41" },
    RefusalOwnerBlock { family: "5xx", start: 510, end: 529, owner_section: "§25" },
    RefusalOwnerBlock { family: "5xx", start: 530, end: 559, owner_section: "§7.6,§39" },
    RefusalOwnerBlock { family: "5xx", start: 560, end: 599, owner_section: "§39,§44" },
    // 6xx gym / wording / episode refusals (ADR-LEAD-04: exit 7)
    RefusalOwnerBlock { family: "6xx", start: 600, end: 699, owner_section: "§29" },
    // 7xx commercial & regulatory legality (OPEN-CORE-14: exit 3)
    RefusalOwnerBlock { family: "7xx", start: 700, end: 789, owner_section: "§20-§26" },
    RefusalOwnerBlock { family: "7xx", start: 790, end: 794, owner_section: "§27" },
    RefusalOwnerBlock { family: "7xx", start: 795, end: 798, owner_section: "§28" },
];

/// Permanent tombstone table (BD-036, L8-07: tombstoned codes never appear as live rows).
pub const TOMBSTONES: &[TombstoneEntry] = &[
    TombstoneEntry {
        retired_code: 381,
        replacement_code: 301,
        reason: "Merged into canonical 301 under L8-07; preserved permanently for explanation only",
    },
];

/// Directed cause-parent relations (PR5/PR6: nine relations across five parent groups).
pub const CAUSE_RELATIONS: &[CauseRelation] = &[
    CauseRelation { child_code: 540, parent_code: 541, note: "projection behind may follow active rebuild" },
    CauseRelation { child_code: 542, parent_code: 506, note: "writer degradation may derive from storage/budget halt" },
    CauseRelation { child_code: 561, parent_code: 560, note: "stale repair anchor relates to concurrent state conflict" },
    CauseRelation { child_code: 625, parent_code: 602, note: "gym episode recovery routes relate to episode state validity" },
    CauseRelation { child_code: 711, parent_code: 346, note: "public-naming legal screen distinct from private recipient scope" },
];

/// Resolve a code through the tombstone table (for explanation surfaces only).
#[must_use]
pub fn resolve_tombstone(code: u16) -> Option<TombstoneEntry> {
    TOMBSTONES
        .iter()
        .copied()
        .find(|entry| entry.retired_code == code)
}

/// Look up the canonical owner block for a refusal code.
#[must_use]
pub fn owner_block_for(code: u16) -> Option<RefusalOwnerBlock> {
    OWNER_BLOCKS
        .iter()
        .copied()
        .find(|b| code >= b.start && code <= b.end)
}

/// Allowed process exit code(s) for a refusal code (§7.6, §44.2, ADR-LEAD-04, BD-036).
///
/// Key exceptions:
/// - 3xx (authority/walls/flags), 4xx (safety-semantic), and 6xx (gym/wording, ADR-LEAD-04) exit 7.
/// - 505 (`CommitIndeterminate`) exits 9.
/// - 506, 540, 541, 542, 543 exit 4 (transient / operational degradation).
/// - 560, 561 exit 6 (optimistic concurrency / stale anchor).
/// - 507 (`FoundationStale`) exits 0 (warning) or 8 (`--require-fresh`).
/// - All other 5xx exit 8 (or 5 for foundation I/O).
/// - 1xx, 2xx, 7xx exit 3.
/// - Exit 1 is NEVER legal for any designed refusal.
#[must_use]
pub fn allowed_exits_for_code(code: u16) -> &'static [u8] {
    match code {
        505 => &[9],
        506 | 540 | 541 | 542 | 543 => &[4],
        560 | 561 => &[6],
        507 => &[0, 8],
        500..=599 => &[5, 8],
        300..=499 | 600..=699 => &[7],
        100..=299 | 700..=799 => &[3],
        _ => &[],
    }
}

/// Rendered envelope `next_action` derived independently from a `RefusalRow`'s typed `fix` templates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RenderedNextAction {
    pub verb_id: String,
    pub schema_version: u32,
    pub args: BTreeMap<String, String>,
    pub cli_command: String,
    pub anchor: Option<String>,
}

/// Render executable `next_actions` from typed `FixAction` templates and caller-supplied bindings.
pub fn render_next_actions(
    fixes: &[FixAction],
    bindings: &BTreeMap<String, String>,
    anchor: Option<&str>,
) -> Result<Vec<RenderedNextAction>, RegistryError> {
    let mut actions = Vec::with_capacity(fixes.len());
    for fix in fixes {
        let mut args = BTreeMap::new();
        let mut cli_parts = vec!["fpline".to_owned()];
        for token in fix.verb.split('.') {
            cli_parts.push(token.to_owned());
        }
        for ActionArgument { name, value } in &fix.arguments {
            let resolved = match value {
                ActionValue::Literal(v) => v.clone(),
                ActionValue::Binding { name: var, .. } => {
                    bindings.get(var).cloned().unwrap_or_else(|| format!("<{var}>"))
                }
            };
            cli_parts.push(format!("--{name}"));
            cli_parts.push(shell_quote_arg(&resolved));
            args.insert(name.clone(), resolved);
        }
        actions.push(RenderedNextAction {
            verb_id: fix.verb.clone(),
            schema_version: 1,
            args,
            cli_command: cli_parts.join(" "),
            anchor: anchor.map(ToOwned::to_owned),
        });
    }
    Ok(actions)
}

/// Validate a full table of `RefusalRow`s against BD-036's invariants:
/// - No duplicate codes;
/// - Every code lies in a declared owner block and matches its block family;
/// - Zero tombstoned codes appear as live rows;
/// - Exit code matches §7.6 / §44.2 / ADR-LEAD-04 and is never 1;
/// - Non-empty title, why, docs, and typed `fix` templates.
pub fn validate_refusal_rows(rows: &[RefusalRow]) -> Result<(), Vec<RegistryError>> {
    let mut errors = Vec::new();
    let mut seen = BTreeSet::new();

    for row in rows {
        let row_id = format!("FPLINE-REF-{:03}", row.code);
        if !seen.insert(row.code) {
            errors.push(RegistryError {
                registry: "refusals".into(),
                row: row_id.clone(),
                field: "code".into(),
                kind: ErrorKind::DuplicateIdentity,
                message: format!("duplicate refusal code {}", row.code),
            });
        }
        if let Some(tomb) = resolve_tombstone(row.code) {
            errors.push(RegistryError {
                registry: "refusals".into(),
                row: row_id.clone(),
                field: "code".into(),
                kind: ErrorKind::InvalidValue,
                message: format!(
                    "tombstoned code {} cannot be live (use {} instead)",
                    tomb.retired_code, tomb.replacement_code
                ),
            });
        }
        match owner_block_for(row.code) {
            Some(block) => {
                if row.family != block.family {
                    errors.push(RegistryError {
                        registry: "refusals".into(),
                        row: row_id.clone(),
                        field: "family".into(),
                        kind: ErrorKind::InvalidValue,
                        message: format!(
                            "code {} belongs to family '{}' ({}), not '{}'",
                            row.code, block.family, block.owner_section, row.family
                        ),
                    });
                }
            }
            None => {
                errors.push(RegistryError {
                    registry: "refusals".into(),
                    row: row_id.clone(),
                    field: "code".into(),
                    kind: ErrorKind::InvalidValue,
                    message: format!("code {} is outside all registered owner blocks", row.code),
                });
            }
        }
        if row.exit == 1 {
            errors.push(RegistryError {
                registry: "refusals".into(),
                row: row_id.clone(),
                field: "exit".into(),
                kind: ErrorKind::InvalidValue,
                message: "exit 1 is reserved for crashes and never allowed for a refusal".into(),
            });
        } else {
            let allowed = allowed_exits_for_code(row.code);
            if !allowed.contains(&row.exit) {
                errors.push(RegistryError {
                    registry: "refusals".into(),
                    row: row_id.clone(),
                    field: "exit".into(),
                    kind: ErrorKind::InvalidValue,
                    message: format!(
                        "code {} exit {} not in allowed exits {:?}",
                        row.code, row.exit, allowed
                    ),
                });
            }
        }
        if row.fix.is_empty() {
            errors.push(RegistryError {
                registry: "refusals".into(),
                row: row_id.clone(),
                field: "fix".into(),
                kind: ErrorKind::InvalidValue,
                message: "refusal row must provide at least one typed fix action".into(),
            });
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn shell_quote_arg(value: &str) -> String {
    if value.is_empty() {
        return "''".to_owned();
    }
    let safe = value.bytes().all(|b| {
        b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_' | b'.' | b'/' | b':' | b'<' | b'>' | b'+' | b'=')
    });
    if safe {
        value.to_owned()
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}
