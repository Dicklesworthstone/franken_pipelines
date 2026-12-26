//! Offline, pre-outcome GATE-TRF-03 intake. Uses public exports from an
//! operator's offline CAS. No service credentials, forecasting outcomes,
//! filing fact lookups, legal status determinations or network requests.
use std::collections::{BTreeMap, BTreeSet};

use crate::fuel_inputs::{FuelInputError, codec::atoms::*};
use fpline_claim::FilingDimensionValue;
use fpline_core::{
    Digest,
    hash::{hash, sha256_bytes},
};
use fpline_envelope::{Flags, JsonValue as Value, json};
use fpline_object::CasStore;
use fpline_registry::{EvidenceOrigin, Registry, ToleranceKind};
use fpline_time::Instant;

mod clause;
mod command;
pub(crate) mod handoff;
mod prepare;
pub use command::run;

const GATE: &str = "GATE-TRF-03";
const PANEL: usize = 20;
const MAX_ROWS: usize = 4096;
const MAX_MANIFEST_BYTES: usize = 32 * 1024 * 1024;
const CASH: [&str; 4] = [
    "signed_true_up",
    "eligible_determinant",
    "deferral",
    "settlement",
];
const RULE: &str = "Public keyless FERC CID lookup, one stable filing system in all three years, first 20 ascending CIDs. No substitution for unavailable evidence.";

#[derive(Debug)]
enum Error {
    Invalid(&'static str),
    Refusal(u16),
}
impl From<FuelInputError> for Error {
    fn from(_: FuelInputError) -> Self {
        Self::Invalid("invalid field, unexpected key or missing input")
    }
}
type Result<T> = std::result::Result<T, Error>;
fn require(ok: bool, msg: &'static str) -> Result<()> {
    if ok { Ok(()) } else { Err(Error::Invalid(msg)) }
}

type Key = (String, i32);

fn canonical_cid(cid: &str) -> bool {
    cid.strip_prefix('C')
        .is_some_and(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_digit()))
}

struct Inventory {
    cut: Instant,
    snapshot: String,
    synthetic_replay: bool,
    systems: BTreeMap<Key, BTreeSet<FilingDimensionValue>>,
}

impl Inventory {
    fn read(bytes: &[u8]) -> Result<Self> {
        let doc = json::parse(bytes).map_err(|_| Error::Invalid("invalid Page 520 snapshot"))?;
        let (cut, filings, totals) = crate::census_inputs::fuel_inventory(&doc)?;
        let mut systems = BTreeMap::<Key, BTreeSet<_>>::new();
        for f in filings {
            let cid = f.key.cid.as_str();
            require(canonical_cid(cid), "expected canonical FERC CID")?;
            if f.published > cut {
                return Err(Error::Refusal(208));
            }
            if totals.contains(&f.key.system) {
                continue;
            }
            systems
                .entry((cid.to_owned(), f.key.year))
                .or_default()
                .insert(f.key.system);
        }
        require(
            !systems.is_empty() && systems.len() <= MAX_ROWS,
            "empty or oversized roster",
        )?;
        Ok(Self {
            cut,
            synthetic_replay: doc.get("fuel_scope").and_then(Value::as_str)
                == Some("synthetic_replay"),
            snapshot: fpline_formats::hex::encode(&sha256_bytes(bytes)),
            systems,
        })
    }

    fn template(&self, start: i32) -> Result<Value> {
        let (_, order) = self.select(start)?;
        let rows = self
            .systems
            .keys()
            .map(|(cid, year)| {
                object([
                    ("cid", text(cid)),
                    ("year", number(year)),
                    ("disposition", Value::Null),
                    ("clauses", Value::Array(vec![])),
                    ("cash", object(CASH.map(|k| (k, Value::Null)))),
                ])
            })
            .collect();
        Ok(object([
            ("schema", text("fpline.fuel-review/1")),
            ("snapshot_sha256", text(&self.snapshot)),
            ("window_start", number(start)),
            ("selection_rule", text(RULE)),
            ("candidates", order),
            ("tolerance_id", Value::Null),
            ("policy_digest", Value::Null),
            ("open_after_unix_secs", Value::Null),
            ("rows", Value::Array(rows)),
        ]))
    }

    // Neither access success nor any submitted classification is an input.
    fn select(&self, start: i32) -> Result<(BTreeSet<String>, Value)> {
        require(
            (2021..=2023).contains(&start),
            "window outside the Page 520 study",
        )?;
        let mut panel = BTreeSet::new();
        let mut order = Vec::new();
        let mut windows = BTreeMap::<&str, Vec<_>>::new();
        for ((cid, year), members) in &self.systems {
            let window = windows.entry(cid).or_default();
            if (start..=start + 2).contains(year) {
                window.push(members);
            }
        }
        for (cid, years) in windows {
            let reason = match years.as_slice() {
                [a, b, c] if a.len() != 1 || a != b || b != c => "ambiguous_system",
                [_, _, _] if panel.len() >= PANEL => "after_cut",
                [_, _, _] => {
                    panel.insert(cid.to_owned());
                    "selected"
                }
                _ => "incomplete_filing_window",
            };
            order.push(object([("cid", text(cid)), ("selection", text(reason))]));
        }
        Ok((panel, Value::Array(order)))
    }
}

#[derive(Default)]
struct Coverage {
    captured: usize,
    non_in_kind: usize,
    missing: BTreeMap<String, usize>,
    cash: [usize; 4],
}
impl Coverage {
    fn add(&mut self, disposition: &str, cash: &Value) -> Result<()> {
        match disposition {
            "captured" => self.captured += 1,
            "non_in_kind_clause" => self.non_in_kind += 1,
            _ => *self.missing.entry(disposition.to_owned()).or_default() += 1,
        }
        for (count, k) in self.cash.iter_mut().zip(CASH) {
            if get(cash, k)? != &Value::Null {
                *count += 1
            }
        }
        Ok(())
    }
    fn render(self) -> Value {
        let total = self.captured + self.non_in_kind + self.missing.values().sum::<usize>();
        object([
            ("filer_years", number(total)),
            ("captured", number(self.captured)),
            ("non_in_kind_clause", number(self.non_in_kind)),
            (
                "missing_by_cause",
                Value::Object(
                    self.missing
                        .into_iter()
                        .map(|(k, v)| (k, number(v)))
                        .collect(),
                ),
            ),
            (
                "cash_reference_counts",
                Value::Object(
                    CASH.into_iter()
                        .zip(self.cash)
                        .map(|(k, n)| (k.to_owned(), number(n)))
                        .collect(),
                ),
            ),
        ])
    }
}

struct Declaration {
    bytes: Vec<u8>,
    policy: Digest,
    cut: i64,
    opens: i64,
    full: bool,
}

impl Declaration {
    fn digest(&self) -> Digest {
        hash(&self.bytes)
    }
}

fn tolerance_registry(bytes: &[u8]) -> Result<Registry> {
    Registry::load(
        "tolerances",
        std::str::from_utf8(bytes)
            .map_err(|_| Error::Invalid("expected UTF-8 tolerance registry"))?,
    )
    .map_err(|_| Error::Invalid("invalid tolerance registry"))
}

fn declare(
    inventory: &Inventory,
    plan: &Value,
    tolerances: &Registry,
    mut intake: clause::Intake<'_>,
) -> Result<Declaration> {
    fields(
        plan,
        &[
            "schema",
            "snapshot_sha256",
            "window_start",
            "selection_rule",
            "candidates",
            "tolerance_id",
            "policy_digest",
            "open_after_unix_secs",
            "rows",
        ],
    )?;
    let start = i32_value(get(plan, "window_start")?)?;
    let (panel, order) = inventory.select(start)?;
    require(
        field(plan, "schema")? == "fpline.fuel-review/1"
            && field(plan, "snapshot_sha256")? == inventory.snapshot
            && field(plan, "selection_rule")? == RULE
            && get(plan, "candidates")? == &order,
        "snapshot or panel selection changed",
    )?;
    let policy = digest(get(plan, "policy_digest")?)?;
    let opens = integer(get(plan, "open_after_unix_secs")?)?;
    let cut = inventory.cut.unix_seconds();
    require(
        opens > cut && policy.as_bytes() != &[0; 32],
        "supply a log policy digest and a future outcome boundary",
    )?;
    let tol = tolerances
        .tolerance(field(plan, "tolerance_id")?)
        .map_err(|_| Error::Invalid("unknown tolerance_id"))?;
    require(
        tol.qoi == "fuel-retained-minus-used-mean-dth"
            && tol.kind == ToleranceKind::Absolute
            && tol.source.reference == GATE,
        "expected registered absolute three-year mean Dth tolerance for GATE-TRF-03",
    )?;
    let mut inputs = BTreeMap::new();
    for row in array(get(plan, "rows")?, MAX_ROWS * 2)? {
        fields(row, &["cid", "year", "disposition", "clauses", "cash"])?;
        let key = (field(row, "cid")?.to_owned(), i32_value(get(row, "year")?)?);
        require(
            inventory.systems.contains_key(&key),
            "row outside the Page 520 roster",
        )?;
        if let Some(previous) = inputs.insert(key, row)
            && previous != row
        {
            return Err(Error::Refusal(108));
        }
    }
    require(
        inputs.len() == inventory.systems.len(),
        "missing filer-year, supply an explicit disposition",
    )?;
    for row in inputs.values() {
        intake.watch(row)?;
    }
    let mut wider = Coverage::default();
    let mut selected = Coverage::default();
    let mut rows = Vec::new();
    for (key, systems) in &inventory.systems {
        let (cid, year) = key;
        let row = inputs
            .get(key)
            .ok_or(Error::Invalid("missing filer-year"))?;
        let in_panel = panel.contains(cid) && (start..=start + 2).contains(year);
        let disposition = field(row, "disposition")?;
        let clauses = intake.clauses(row, cid, *year, systems.len() == 1, None)?;
        let cash = intake.references(row, cid, *year)?;
        wider.add(disposition, &cash)?;
        if in_panel {
            selected.add(disposition, &cash)?;
        }
        rows.push(object([
            ("cid", text(cid)),
            ("year", number(year)),
            ("panel", Value::Bool(in_panel)),
            (
                "systems",
                Value::Array(
                    systems
                        .iter()
                        .map(dimension)
                        .collect::<std::result::Result<_, _>>()?,
                ),
            ),
            ("disposition", text(disposition)),
            ("clauses", clauses),
            ("cash", cash),
        ]));
    }
    intake.check_intervals()?;
    let header = object([
        ("schema", text("fpline.fuel-panel/1")),
        ("gate", text(GATE)),
        ("snapshot_sha256", text(&inventory.snapshot)),
        ("checked_vintage_unix_secs", number(cut)),
        ("open_after_unix_secs", number(opens)),
        ("policy_digest", text(policy.to_hex())),
        ("selection_rule", text(RULE)),
        ("candidates", order),
        ("window_start", number(start)),
        ("window_end", number(start + 2)),
        ("panel_cids", number(panel.len())),
        ("required_cids", number(PANEL)),
        ("fixed_pattern", text("positive every year")),
        (
            "tracker_pattern",
            text("positive and negative years and absolute three-year mean Dth within tolerance"),
        ),
        ("tolerance_id", text(&tol.id)),
        ("tolerance_row_digest", text(tol.content_digest().to_hex())),
        (
            "denominator",
            text("All 20 selected CIDs. Missing inputs stay incomplete U. Bounds C/N and (C+U)/N."),
        ),
        (
            "required_cash_evidence",
            Value::Array(CASH.map(text).into()),
        ),
        (
            "cash_rule",
            text("Null is unresolved. References alone do not prove cash capture."),
        ),
        ("panel_coverage", selected.render()),
        ("ledger_coverage", wider.render()),
        // BD-314, owner decision 2026-12-26: all ten hard-false flags, spelled only by fpline-envelope (check-flags).
        (
            "flags",
            Flags::new()
                .to_value()
                .map_err(|_| Error::Invalid("hard-false flags"))?,
        ),
        ("synthetic_replay", Value::Bool(inventory.synthetic_replay)),
        (
            "review_scope",
            text(
                "Operator-selected clauses, service, intervals, basis and references. Record pins and source history checked. No legal determination or cash adjudication.",
            ),
        ),
        ("outcomes_opened", Value::Bool(false)),
        (
            "synthetic_tolerance",
            Value::Bool(tol.source.origin == EvidenceOrigin::Synthetic),
        ),
    ]);
    // Canonical NDJSON keeps a full multi-year census within per-record JSON limits.
    let mut bytes = Vec::new();
    for record in std::iter::once(header).chain(rows) {
        let line =
            json::encode(&record).map_err(|_| Error::Invalid("oversized declaration record"))?;
        require(
            bytes.len() + line.len() < MAX_MANIFEST_BYTES,
            "manifest too large",
        )?;
        bytes.extend_from_slice(&line);
        bytes.push(b'\n');
    }
    Ok(Declaration {
        bytes,
        policy,
        cut,
        opens,
        full: panel.len() == PANEL
            && !inventory.synthetic_replay
            && tol.source.origin != EvidenceOrigin::Synthetic,
    })
}

#[cfg(test)]
mod tests;
