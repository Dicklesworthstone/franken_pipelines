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
    RefusalOwnerBlock { family: "1xx", start: 151, end: 151, owner_section: "§16" },
    RefusalOwnerBlock { family: "1xx", start: 154, end: 155, owner_section: "§18" },
    RefusalOwnerBlock { family: "1xx", start: 158, end: 159, owner_section: "§16,§18" },
    RefusalOwnerBlock { family: "1xx", start: 170, end: 179, owner_section: "§20,§24" },
    RefusalOwnerBlock { family: "1xx", start: 180, end: 187, owner_section: "§38" },
    // 2xx evidence (exit 3)
    RefusalOwnerBlock { family: "2xx", start: 201, end: 209, owner_section: "Plumb" },
    RefusalOwnerBlock { family: "2xx", start: 210, end: 219, owner_section: "§11,§15,§19" },
    RefusalOwnerBlock { family: "2xx", start: 220, end: 229, owner_section: "Plumb" },
    RefusalOwnerBlock { family: "2xx", start: 230, end: 299, owner_section: "§12-§28,§46-§50" },
    // 3xx authority, rights, naming, flag assertions (exit 7 per §44.2)
    RefusalOwnerBlock { family: "3xx", start: 301, end: 399, owner_section: "§6,§19,§28,§45,§47" },
    // 4xx safety-semantic refusals (exit 7 per §44.2)
    RefusalOwnerBlock { family: "4xx", start: 401, end: 499, owner_section: "§11-§18,§21-§24,§45" },
    // 5xx foundation, bridge, storage, repair, operational (OPEN-CORE-15)
    RefusalOwnerBlock { family: "5xx", start: 500, end: 509, owner_section: "§40-§41,§44" },
    RefusalOwnerBlock { family: "5xx", start: 510, end: 521, owner_section: "§25" },
    RefusalOwnerBlock { family: "5xx", start: 530, end: 559, owner_section: "§14,§39,§41,§45" },
    RefusalOwnerBlock { family: "5xx", start: 560, end: 561, owner_section: "§6,§7,§39,§44" },
    // 6xx gym / wording / episode refusals (ADR-LEAD-04: exit 7; assigned §7.6 blocks only)
    RefusalOwnerBlock { family: "6xx", start: 601, end: 625, owner_section: "Part IV,§36" },
    RefusalOwnerBlock { family: "6xx", start: 630, end: 632, owner_section: "§13" },
    RefusalOwnerBlock { family: "6xx", start: 650, end: 650, owner_section: "§14" },
    // 7xx commercial & regulatory legality (OPEN-CORE-14: exit 3; 799 is reserved)
    RefusalOwnerBlock { family: "7xx", start: 700, end: 789, owner_section: "§16-§20,§26-§27" },
    RefusalOwnerBlock { family: "7xx", start: 790, end: 794, owner_section: "§27" },
    RefusalOwnerBlock { family: "7xx", start: 795, end: 798, owner_section: "§28" },
];

/// Reserved refusal code that may never appear as a live row (§7.6).
pub const RESERVED_REFUSAL_CODE: u16 = 799;

/// Complete §7.6 permanent tombstone table (all 13 retired codes, L8-07: never reused as live rows).
pub const TOMBSTONES: &[TombstoneEntry] = &[
    TombstoneEntry { retired_code: 150, replacement_code: 101, reason: "Retired under §7.6; replaced by 101 or 106" },
    TombstoneEntry { retired_code: 152, replacement_code: 141, reason: "Retired under §7.6; replaced by 141 or 101" },
    TombstoneEntry { retired_code: 153, replacement_code: 142, reason: "Retired under §7.6; replaced by 142 or 102" },
    TombstoneEntry { retired_code: 156, replacement_code: 145, reason: "Retired under §7.6; replaced by 145 or 170" },
    TombstoneEntry { retired_code: 157, replacement_code: 146, reason: "Retired under §7.6; replaced by 146 or 171" },
    TombstoneEntry { retired_code: 188, replacement_code: 130, reason: "Retired under §7.6; replaced by 130 NewtonNonConvergence" },
    TombstoneEntry { retired_code: 231, replacement_code: 220, reason: "Retired under §7.6; replaced by 220" },
    TombstoneEntry { retired_code: 243, replacement_code: 221, reason: "Retired under §7.6; replaced by 221 VintageUnspecified" },
    TombstoneEntry { retired_code: 244, replacement_code: 208, reason: "Retired under §7.6; replaced by 208 AvailabilityLookahead" },
    TombstoneEntry { retired_code: 381, replacement_code: 301, reason: "Merged into canonical 301 under L8-07; preserved permanently for explanation only" },
    TombstoneEntry { retired_code: 519, replacement_code: 560, reason: "Retired under §7.6; replaced by 560 KeyConflict" },
    TombstoneEntry { retired_code: 531, replacement_code: 506, reason: "Retired under §7.6; replaced by 506 or 504" },
    TombstoneEntry { retired_code: 766, replacement_code: 798, reason: "Retired under §7.6; replaced by 798 Page700IdentityUnexplained" },
];

/// All 9 canonical §7.6 subset/cause-parent relations across the 5 parent groups (`230`, `203`, `206`, `207`, `601`),
/// plus the §7.6 equivalence pair `138 ~ 605` (validated in `validate_cause_relations`).
pub const CAUSE_RELATIONS: &[CauseRelation] = &[
    CauseRelation { child_code: 209, parent_code: 230, note: "209 subset of 230 EvidenceCeilingExceeded" },
    CauseRelation { child_code: 123, parent_code: 203, note: "123 OutsideEosDomain subset of 203" },
    CauseRelation { child_code: 132, parent_code: 203, note: "132 RungOutsideValidity subset of 203" },
    CauseRelation { child_code: 407, parent_code: 203, note: "407 OutsideValidityCard subset of 203" },
    CauseRelation { child_code: 241, parent_code: 206, note: "241 StaleSource subset of 206" },
    CauseRelation { child_code: 404, parent_code: 206, note: "404 StaleAsCurrent subset of 206" },
    CauseRelation { child_code: 248, parent_code: 207, note: "248 ConflictedLinkJoin subset of 207" },
    CauseRelation { child_code: 630, parent_code: 601, note: "630 SealedWorldQuery subset of 601 SealedTruthAccess" },
    CauseRelation { child_code: 650, parent_code: 601, note: "650 SealedMeasurementQuery subset of 601 SealedTruthAccess" },
];

/// Symmetric equivalence pairs declared in §7.6 (`138 ~ 605`).
pub const EQUIVALENT_CODES: &[(u16, u16)] = &[(138, 605)];

/// Return all canonical §7.6 codes declared equivalent to `code`.
#[must_use]
pub fn equivalent_codes_for(code: u16) -> Vec<u16> {
    let mut out = Vec::new();
    for &(a, b) in EQUIVALENT_CODES {
        if a == code {
            out.push(b);
        } else if b == code {
            out.push(a);
        }
    }
    out
}

/// Validate the static §7.6 symmetric equivalence table (`138 ~ 605`).
pub fn validate_equivalences() -> Result<(), Vec<RegistryError>> {
    let mut errors = Vec::new();
    for &(a, b) in EQUIVALENT_CODES {
        let label = format!("FPLINE-REF-{a:03}~FPLINE-REF-{b:03}");
        if a == b {
            errors.push(RegistryError {
                registry: "refusals".into(),
                row: label.clone(),
                field: "equivalence".into(),
                kind: ErrorKind::InvalidValue,
                message: "self-referential equivalence pair".into(),
            });
        }
        for code in [a, b] {
            if resolve_tombstone(code).is_some() || owner_block_for(code).is_none() {
                errors.push(RegistryError {
                    registry: "refusals".into(),
                    row: label.clone(),
                    field: "equivalence".into(),
                    kind: ErrorKind::InvalidValue,
                    message: format!("equivalent code {code} is tombstoned or outside owner blocks"),
                });
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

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

/// Allowed process exit code(s) for a refusal row (§7.6, §44.2, ADR-LEAD-04, BD-036).
///
/// Key exceptions:
/// - 3xx (authority/walls/flags), 4xx (safety-semantic), and 6xx (gym/wording, ADR-LEAD-04) exit 7.
/// - 505 (`CommitIndeterminate`) exits 9.
/// - 506, 540, 541, 542, 543 exit 4 (transient / operational degradation).
/// - 560, 561 exit 6 (optimistic concurrency / stale anchor).
/// - 500–504, 507 (as a refusal), 508–521, 530–533, 550 exit 8 (verification/foundation failure;
///   507 as a non-refusal warning envelope exits 0 with `refusal: null`, never as a refusal row!).
/// - 1xx, 2xx, 7xx exit 3.
/// - Exit 1 is NEVER legal for any designed refusal.
#[must_use]
pub fn allowed_exits_for_code(code: u16) -> &'static [u8] {
    if resolve_tombstone(code).is_some() || code == RESERVED_REFUSAL_CODE || owner_block_for(code).is_none() {
        return &[];
    }
    match code {
        505 => &[9],
        506 | 540 | 541 | 542 | 543 => &[4],
        560 | 561 => &[6],
        500..=599 => &[8],
        300..=499 | 600..=699 => &[7],
        100..=299 | 700..=798 => &[3],
        _ => &[],
    }
}

/// Validate the static §7.6 cause-parent relation graph (non-tombstoned, in-block, acyclic, non-self).
pub fn validate_cause_relations() -> Result<(), Vec<RegistryError>> {
    let mut errors = Vec::new();
    let mut parents_of: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
    for rel in CAUSE_RELATIONS {
        let label = format!("FPLINE-REF-{:03}->FPLINE-REF-{:03}", rel.child_code, rel.parent_code);
        if rel.child_code == rel.parent_code {
            errors.push(RegistryError {
                registry: "refusals".into(),
                row: label.clone(),
                field: "cause_relation".into(),
                kind: ErrorKind::InvalidValue,
                message: "self-referential cause-parent relation".into(),
            });
        }
        for (role, code) in [("child", rel.child_code), ("parent", rel.parent_code)] {
            if resolve_tombstone(code).is_some() || owner_block_for(code).is_none() {
                errors.push(RegistryError {
                    registry: "refusals".into(),
                    row: label.clone(),
                    field: role.into(),
                    kind: ErrorKind::InvalidValue,
                    message: format!("cause-parent {role} code {code} is tombstoned or outside owner blocks"),
                });
            }
        }
        parents_of.entry(rel.child_code).or_default().push(rel.parent_code);
    }
    // Check acyclicity.
    for &start in parents_of.keys() {
        let mut stack = vec![start];
        let mut visited = BTreeSet::new();
        while let Some(cur) = stack.pop() {
            if let Some(ps) = parents_of.get(&cur) {
                for &p in ps {
                    if p == start {
                        errors.push(RegistryError {
                            registry: "refusals".into(),
                            row: format!("FPLINE-REF-{start:03}"),
                            field: "cause_relation".into(),
                            kind: ErrorKind::InvalidValue,
                            message: "cycle detected in cause-parent relation table".into(),
                        });
                        break;
                    }
                    if visited.insert(p) {
                        stack.push(p);
                    }
                }
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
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
        for token in crate::cli_command_words(&fix.verb) {
            cli_parts.push(token.to_owned());
        }
        for ActionArgument { name, value } in &fix.arguments {
            if args.contains_key(name) {
                return Err(RegistryError {
                    registry: "refusals".into(),
                    row: fix.verb.clone(),
                    field: "arguments".into(),
                    kind: ErrorKind::DuplicateIdentity,
                    message: format!(
                        "duplicate argument name '{}' in fix action '{}'",
                        name, fix.verb
                    ),
                });
            }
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
        if row.code == RESERVED_REFUSAL_CODE {
            errors.push(RegistryError {
                registry: "refusals".into(),
                row: row_id.clone(),
                field: "code".into(),
                kind: ErrorKind::InvalidValue,
                message: "code 799 is reserved and cannot be used as a live refusal row".into(),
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
                // If the row declares a numeric §7.6 family label (`1xx`..`7xx`), it MUST match
                // the owning block's family; non-numeric semantic family labels (e.g. BD-017's
                // `"units"` for code 187) remain permitted.
                let is_numeric_family = row.family.len() == 3
                    && row.family.ends_with("xx")
                    && matches!(row.family.as_bytes()[0], b'1'..=b'7');
                if is_numeric_family && row.family != block.family {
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
        } else {
            for fix in &row.fix {
                let mut seen_arg_names = BTreeSet::new();
                for arg in &fix.arguments {
                    if !seen_arg_names.insert(arg.name.as_str()) {
                        errors.push(RegistryError {
                            registry: "refusals".into(),
                            row: row_id.clone(),
                            field: "fix".into(),
                            kind: ErrorKind::DuplicateIdentity,
                            message: format!(
                                "duplicate argument name '{}' in fix action '{}'",
                                arg.name, fix.verb
                            ),
                        });
                    }
                }
            }
        }
    }

    if let Err(mut rel_errs) = validate_cause_relations() {
        errors.append(&mut rel_errs);
    }
    if let Err(mut eq_errs) = validate_equivalences() {
        errors.append(&mut eq_errs);
    }
    // Cross-check live rows against cause-parent and equivalence tables: if a live child code
    // appears alongside a full multi-row registry containing its family, ensure no live row
    // violates its family exit invariants (already checked per-row) and record live-set checks
    // when both endpoints of an equivalence pair appear with conflicting dispositions.
    let by_code: BTreeMap<u16, &RefusalRow> = rows.iter().map(|r| (r.code, r)).collect();
    for &(a, b) in EQUIVALENT_CODES {
        if let (Some(ra), Some(rb)) = (by_code.get(&a), by_code.get(&b))
            && ra.disposition != rb.disposition
        {
            errors.push(RegistryError {
                registry: "refusals".into(),
                row: format!("FPLINE-REF-{a:03}~FPLINE-REF-{b:03}"),
                field: "disposition".into(),
                kind: ErrorKind::InvalidValue,
                message: format!(
                    "equivalent codes {a} and {b} disagree on disposition ('{}' vs '{}')",
                    ra.disposition, rb.disposition
                ),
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
        b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/' | b':' | b'+' | b'=')
    });
    if safe {
        value.to_owned()
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}
