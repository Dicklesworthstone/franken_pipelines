//! Read an operator-approved, synthetic service month without a daemon or FA.
//! The caller must supply the separately retained export digest and scope.
//! The document MAC key comes from the verifier, never from the export.
use crate::{
    ChartOfAccounts, OutboxDocument, OutboxLog, PostEntry, ShadowExecutor, ShadowFold, Side,
};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_formats::json::{Value as V, encode_sorted, parse};
use fpline_time::{CivilDate, Month};
use fpline_units::{
    Rational, RoundingMode,
    rational::{format_rational, parse_rational_str},
};
use std::collections::{BTreeMap, BTreeSet};

mod refund;
mod schedules;
mod settlement;
pub use refund::{RefundItem, RefundState, VerifiedRefund};
pub use settlement::{Adoption, AgreementSettlement, Bill, VerifiedMeterClose, VerifiedSettlement};

pub const SCHEMA: &str = "fpline.signed-month/2";

/// Raw private MAC key supplied independently by the local books operator.
pub type SigningKey = [u8; 32];

pub struct Expected<'a> {
    pub digest: Digest,
    pub world: &'a WorldId,
    pub book: &'a str,
    pub entity: &'a str,
    pub period: &'a str,
    pub recorded: &'a str,
    pub workpaper: Digest,
}

pub struct Verified {
    pub documents: Vec<OutboxDocument>,
    /// Every approval in order, including those with no journal event.
    /// Indices correspond to `fuel_history`, not the paid-only settlements.
    pub approvals: Vec<VerifiedApproval>,
    pub fold: ShadowFold,
    /// Common system and plan checked against every retained billing input.
    /// Includes prices and withdrawals that precede the first settlement.
    pub billing_scope: Option<BillingScope>,
    /// Paid approvals in historical order, including superseded settlements.
    pub settlements: Vec<VerifiedSettlement>,
    /// One state per approval, in the signed vintage order. Only the last
    /// state describes the selected cut. Never sum successive prices.
    pub fuel_history: Vec<FuelState>,
}

#[derive(Debug, Eq, PartialEq)]
pub struct BillingScope {
    pub system: String,
    pub meter_plan: Digest,
}

/// A signed cut and its contribution to the complete journal prefix.
#[derive(Debug, Eq, PartialEq)]
pub struct VerifiedApproval {
    pub generation: usize,
    pub approval: String,
    pub workpaper: String,
    pub workpaper_digest: Digest,
    pub replaces: Option<Digest>,
    pub policy: String,
    pub ledger: Digest,
    pub effective_date: CivilDate,
    /// Retained station or billing anchor, otherwise the ledger digest.
    pub recorded: String,
    pub anchor_digest: Option<Digest>,
    pub station_detail_digest: Option<Digest>,
    /// Source consumed by this settlement, price, or explicit withdrawal.
    pub billing_input_digest: Option<Digest>,
    /// Only documents added by this approval. This range can be empty.
    pub document_range: std::ops::Range<usize>,
    /// Live slots after applying the entire prefix through this approval.
    pub active_keys: BTreeSet<String>,
}

/// Gross USD activity in register order at the selected shadow cut.
pub struct AccountExplanation<'a> {
    pub balance: crate::TrialBalanceRow,
    pub lines: Vec<ExplainedLine<'a>>,
}

/// A reversal is authorized by one approval and undoes a line from another.
/// The register side is effective. The source line retains the original side,
/// citation, memo and allocation, including when the new entry has no lines.
pub struct ExplainedLine<'a> {
    pub register_index: usize,
    pub row: &'a crate::RegisterRow,
    pub approval: &'a VerifiedApproval,
    pub source_document: &'a OutboxDocument,
    pub source_approval: &'a VerifiedApproval,
    pub source_line: &'a crate::PostingLine,
}

impl Verified {
    /// Find the approval that issued this exact key, even after a correction
    /// or withdrawal. An unchanged live slot keeps its original approval.
    pub fn approval_for_key(&self, key: &str) -> Option<&VerifiedApproval> {
        let i = self
            .documents
            .iter()
            .position(|d| d.body.key.as_str() == key)?;
        self.approval_at(i)
    }

    fn approval_at(&self, i: usize) -> Option<&VerifiedApproval> {
        self.approvals
            .iter()
            .find(|cut| cut.document_range.contains(&i))
    }

    /// Follow each register line to the exact signed leg it applied or
    /// reversed. A fully reversed account still has activity. An account
    /// absent at this cut returns `Ok(None)`. Use on the result of `verify`
    /// before modifying its public fields. This does not reauthenticate it.
    pub fn explain_account(&self, account: &str) -> Checked<Option<AccountExplanation<'_>>> {
        const BAD: &str = "inconsistent account history";
        let mut lines = Vec::new();
        let mut gross = crate::TrialBalanceRow::default();
        for (register_index, row) in self.fold.register.iter().enumerate() {
            if row.account != account {
                continue;
            }
            let doc = self.documents.get(row.log_index).ok_or(BAD)?;
            let source = self.documents.get(row.source_log_index).ok_or(BAD)?;
            let leg = source
                .body
                .entry
                .as_ref()
                .and_then(|entry| entry.lines.get(row.source_line_index))
                .ok_or(BAD)?;
            let source_key = if row.reversed {
                match &doc.body.entry_class {
                    crate::EntryClass::Withdrawal { target_key, .. } => target_key,
                    crate::EntryClass::Supersession { supersedes_key, .. } => supersedes_key,
                    _ => return Err(BAD),
                }
            } else {
                &row.key
            };
            if doc.body.key.as_str() != row.key
                || doc.outbox_id != row.outbox_id
                || source.body.key.as_str() != source_key
                || leg.account != row.account
                || leg.entity != row.entity
                || leg.amount.minor() != row.minor
                || leg.dimensions != row.dimensions
                || (leg.side != row.side) != row.reversed
            {
                return Err(BAD);
            }
            let total = match row.side {
                Side::Debit => &mut gross.debit_minor,
                Side::Credit => &mut gross.credit_minor,
            };
            *total = total.checked_add(row.minor).ok_or(BAD)?;
            lines.push(ExplainedLine {
                register_index,
                row,
                approval: self.approval_at(row.log_index).ok_or(BAD)?,
                source_document: source,
                source_approval: self.approval_at(row.source_log_index).ok_or(BAD)?,
                source_line: leg,
            });
        }
        // Each verified month covers exactly one legal entity and USD.
        let balance = self
            .fold
            .trial_balance
            .iter()
            .find(|(k, _)| k.account == account);
        match balance {
            None if lines.is_empty() => Ok(None),
            Some((_, total)) if !lines.is_empty() && gross == *total => {
                Ok(Some(AccountExplanation {
                    balance: gross,
                    lines,
                }))
            }
            _ => Err(BAD),
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub enum FuelState {
    NoTransport,
    Unapproved,
    Withdrawn,
    /// Keyed by physical boundary. Shared agreements count once.
    Priced(BTreeMap<String, VerifiedFuel>),
}

#[derive(Debug, Eq, PartialEq)]
pub struct VerifiedFuel {
    pub tracker: String,
    pub clause: String,
    pub true_up_root: Digest,
    pub document_digest: Digest,
    pub agreements: BTreeSet<String>,
    pub opening_dth: Rational,
    pub closing_dth: Rational,
    pub cents_per_dth: Rational,
    /// A credit owed to shippers is positive. A shortfall is negative.
    pub signed_cents: i128,
}

type Checked<T> = Result<T, &'static str>;

/// Authenticate the canonical export before adding its manifest_mac field.
/// The preparer domain separates this tag from the journal document MACs.
/// Even a zero-cent approval with no new journal lines is covered.
pub fn sign_manifest(unsigned: &[u8], signing_secret: &str) -> Checked<String> {
    crate::sign_body_digest(
        "fplined-books-month-v2",
        signing_secret,
        &format!("blake3:{}", hash(unsigned)),
    )
    .map_err(|_| "month authentication")
}

fn verify_manifest(mut root: V, secret: &str) -> Checked<V> {
    let V::Object(fields) = &mut root else {
        return Err("month encoding");
    };
    let index = fields
        .iter()
        .position(|(k, _)| k == "manifest_mac")
        .ok_or("missing month authentication")?;
    let (_, tag) = fields.remove(index);
    let unsigned = encode_sorted(&root).map_err(|_| "month encoding")?;
    let wanted = sign_manifest(&unsigned, secret)?;
    if !tag
        .as_str()
        .is_some_and(|s| crate::outbox::ct_eq(s.as_bytes(), wanted.as_bytes()))
    {
        return Err("month authentication");
    }
    Ok(root)
}

fn field<'a>(v: &'a V, name: &str) -> Checked<&'a str> {
    v.get(name)
        .and_then(V::as_str)
        .filter(|x| !x.is_empty())
        .ok_or("missing month field")
}
fn rows<'a>(v: &'a V, name: &str) -> Checked<&'a [V]> {
    match v.get(name) {
        Some(V::Array(r)) if r.len() <= 20 => Ok(r),
        _ => Err("invalid month inventory"),
    }
}
fn number(v: &V, name: &str) -> Checked<usize> {
    let s = field(v, name)?;
    s.parse::<usize>()
        .ok()
        .filter(|n| n.to_string() == s)
        .ok_or("noncanonical count")
}

// Consume the same flat registry as Books without introducing a dependency
// on the service. Even a zero-posting cut must name a real book and entity.
fn book_system(book: &str, entity: &str, chart: &ChartOfAccounts) -> Checked<&'static str> {
    const BOOKS: &str = include_str!("../../../registries/books.toml");
    const INVALID: &str = "month book scope";
    let mut system = None;
    for line in BOOKS.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (id, row) = line.split_once(" = ").ok_or(INVALID)?;
        if id != book {
            continue;
        }
        let mut fields = row
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .ok_or(INVALID)?
            .split('|');
        let (Some(_), Some(owner), Some(unit), Some("FERC"), Some(part), None) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) else {
            return Err(INVALID);
        };
        if owner != entity
            || unit.is_empty()
            || system.replace(unit).is_some()
            || !matches!(
                (part, chart.id.as_str()),
                (
                    "201",
                    "ferc-usofa-part-201-v1" | "ferc-usofa-part-201-accruals-v1"
                ) | ("352", "ferc-usofa-part-352-v1")
            )
        {
            return Err(INVALID);
        }
    }
    system.ok_or(INVALID)
}

// The generic outbox also accepts slots that the Books replay cannot
// produce. Only fuel deferrals are keyed by physical boundary instead of
// the accounting system. verify_transport reconciles each such boundary.
fn check_slot(key: &crate::OutboxKey, system: &str) -> Checked<()> {
    match key.slot_kind() {
        "close-adit" if key.scope_unit() == system => Ok(()),
        _ if key.book() != "bk_gas" => Err("month slot scope"),
        "close-tracker" => Ok(()),
        slot if key.scope_unit() == system && schedules::REPLAY_ORDER.contains(&slot) => Ok(()),
        _ => Err("month slot scope"),
    }
}

const TAX: &str = "inconsistent deferred tax approval";

fn verify_tax(
    book: &str,
    approvals: &[VerifiedApproval],
    documents: &[OutboxDocument],
) -> Checked<()> {
    // Oil always recognizes tax. Gas can have release-only or rate-base
    // months. The first approval fixes the mode for all corrections.
    let mut required = (book == "bk_oil").then_some(true);
    for cut in approvals {
        let added = documents.get(cut.document_range.clone()).ok_or(TAX)?;
        let posted = tax_posted(book, cut.generation, added)?;
        if *required.get_or_insert(posted) != posted {
            return Err(TAX);
        }
    }
    Ok(())
}

// The service posts tax first, once per workpaper. The outbox already
// checked the supersession target, but permits withdrawals and adjusting
// entries that cannot represent an approved tax correction.
fn tax_posted(book: &str, generation: usize, added: &[OutboxDocument]) -> Checked<bool> {
    let mut tax = added
        .iter()
        .enumerate()
        .filter(|(_, d)| d.body.key.slot_kind() == "close-adit");
    let Some((position, doc)) = tax.next() else {
        return Ok(false);
    };
    if position != 0
        || tax.next().is_some()
        || usize::try_from(doc.body.key.generation()).ok() != Some(generation)
        || !matches!(
            (generation, &doc.body.entry_class),
            (0, crate::EntryClass::Original) | (1.., crate::EntryClass::Supersession { .. })
        )
    {
        return Err(TAX);
    }
    check_tax_posting(book, doc.body.entry.as_ref().ok_or(TAX)?)?;
    Ok(true)
}

// Books reclassifies deferred tax between exactly two accounts. A decrease
// reverses the sides, keeping the legal witness with its account.
fn check_tax_posting(book: &str, entry: &PostEntry) -> Checked<()> {
    let [a, b] = entry.lines.as_slice() else {
        return Err(TAX);
    };
    if entry.source_workflow.as_deref() != Some("Reclass")
        || a.side == b.side
        || a.amount != b.amount
        || a.amount.minor() <= 0
        || a.amount.ccy() != fpline_money::Ccy::Usd
    {
        return Err(TAX);
    }
    let accounts = match book {
        "bk_gas" => [
            ("282", "18 CFR Part 201, account 282, paragraph A"),
            ("254", "18 CFR Part 201, account 254, paragraph A"),
        ],
        "bk_oil" => [
            ("671", "18 CFR Part 352, account 671(a)"),
            ("64", "18 CFR Part 352, account 64(a)"),
        ],
        _ => return Err(TAX),
    };
    for (code, citation) in accounts {
        if !entry.lines.iter().any(|line| {
            line.account == code
                && line.dimensions.is_empty()
                && line.ecfr_citation.as_deref() == Some(citation)
        }) {
            return Err(TAX);
        }
    }
    Ok(())
}

// Only public fields enter these comparisons. decode_and_verify checks
// the MAC before we use any of the document's identity or evidence.
fn verify_receipt(
    doc: &OutboxDocument,
    frame: &V,
    expected: &Expected<'_>,
    refs: &[String],
    date: &str,
    head: &str,
) -> Checked<()> {
    let body = &doc.body;
    let k = &body.key;
    if doc.encode_json().map_err(|_| "document encoding")? != field(frame, "document")?.as_bytes() {
        return Err("noncanonical document");
    }
    if k.world() != expected.world
        || k.book() != expected.book
        || k.entity() != expected.entity
        || k.period() != expected.period
        || k.as_str() != field(frame, "key")?
        || k.generation().to_string() != field(frame, "generation")?
        || body.principal_scope != "synthetic-books"
        || body.preparer != "fplined-books"
        || body.evidence_refs != refs
        || body.effective_date.to_string() != date
        || field(frame, "body_digest")? != doc.body_digest
        || field(frame, "predecessor")? != head
    {
        return Err("outbox scope or predecessor");
    }
    Ok(())
}

fn verify_inventory(v: &V, log: &OutboxLog) -> Checked<BTreeSet<String>> {
    let active = rows(v, "active_keys")?;
    let distinct = active
        .iter()
        .map(|s| s.as_str().ok_or("slot key"))
        .collect::<Checked<BTreeSet<_>>>()?;
    let live_slots = log
        .documents()
        .iter()
        .filter_map(|d| log.live_key_for_slot(&d.body.key.slot_id()))
        .collect::<BTreeSet<_>>();
    if active.len() != distinct.len()
        || live_slots != distinct
        || field(v, "head")? != log.head_digest()
    {
        return Err("incomplete active inventory");
    }
    Ok(distinct.into_iter().map(str::to_owned).collect())
}

fn approval_pin(raw: &str) -> Checked<Digest> {
    Digest::parse_hex(raw)
        .ok()
        .filter(|d| d.as_bytes() != &[0; 32])
        .ok_or("invalid approval pin")
}

// Match the service's ScopeId spelling without adding a claim dependency
// to the money bridge. Workpaper and policy names have typed prefixes.
fn approval_id<'a>(v: &'a V, name: &str, prefix: &str) -> Checked<&'a str> {
    let id = field(v, name)?;
    let bytes = id.as_bytes();
    if id.len() > 256
        || !id.starts_with(prefix)
        || !bytes.first().is_some_and(u8::is_ascii_alphanumeric)
        || !bytes.last().is_some_and(u8::is_ascii_alphanumeric)
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    {
        return Err("invalid approval identity");
    }
    Ok(id)
}

// No receipt exists to attest the effective date of an empty interval.
// Check every cut against the same civil month-end used by Books.
fn approval_date(v: &V, period: &str) -> Checked<CivilDate> {
    let date = crate::parse_civil_date_strict(field(v, "effective_date")?)
        .map_err(|_| "approval period")?;
    let month = Month::new(date.year(), date.month()).map_err(|_| "approval period")?;
    if month.to_string() != period || date != month.end_inclusive() {
        return Err("approval period");
    }
    Ok(date)
}

fn approval_evidence(
    v: &V,
    recorded: &str,
    ledger: &str,
    history: &[VerifiedApproval],
) -> Checked<(Option<Digest>, Option<Digest>, Option<Digest>)> {
    let station = match v.get("stations") {
        None => None,
        Some(s) if field(s, "anchor")? == recorded => Some((
            approval_pin(field(s, "anchor_digest")?)?,
            approval_pin(field(s, "detail_digest")?)?,
        )),
        _ => return Err("unbound station cut"),
    };
    let (pin, input) = match v.get("billing") {
        Some(V::Null) => match station {
            Some((pin, _)) => (pin, None),
            None if recorded == ledger => return Ok((None, None, None)),
            None => return Err("unbound recorded cut"),
        },
        Some(b @ V::Object(_)) if field(b, "anchor")? == recorded => {
            field(b, "system")?;
            approval_pin(field(b, "meter_plan")?)?;
            let input = approval_pin(field(b, "input")?)?;
            let pin = approval_pin(field(b, "anchor_digest")?)?;
            if station.is_some_and(|(other, _)| other != pin) {
                return Err("different station and billing cuts");
            }
            (pin, Some(input))
        }
        _ => return Err("unbound recorded cut"),
    };
    // A price-only correction can legitimately reuse a retained anchor.
    // Its identity and digest still denote one immutable snapshot.
    let counter = |s: &str| {
        let n = s.strip_prefix("anc_")?.parse::<u64>().ok()?;
        (s == format!("anc_{n:016}")).then_some(n)
    };
    let number = counter(recorded).ok_or("unbound recorded cut")?;
    for old in history {
        if let Some(previous) = old.anchor_digest
            && (old.recorded == recorded) != (previous == pin)
        {
            return Err("conflicting recorded cut");
        }
        if old.recorded == recorded
            && old
                .billing_input_digest
                .zip(input)
                .is_some_and(|(a, b)| a != b)
        {
            return Err(TRANSPORT);
        }
        // Ledger-only approvals carry no anchor. They cannot reset the
        // evidence order for either independent source.
        if counter(&old.recorded).is_some_and(|prior| prior > number) {
            if station.is_some() && old.station_detail_digest.is_some() {
                return Err("stale station cut");
            }
            if input.is_some() && old.billing_input_digest.is_some() {
                return Err(TRANSPORT);
            }
        }
    }
    Ok((Some(pin), station.map(|(_, detail)| detail), input))
}

const TRANSPORT: &str = "inconsistent transport approval";
const TRANSPORT_SLOTS: [&str; 4] = ["close-tracker", "close-refund", "rev-firm", "rev-usage"];

fn cents(value: &V) -> Checked<i128> {
    let raw = value.as_str().ok_or(TRANSPORT)?;
    raw.parse::<i128>()
        .ok()
        .filter(|n| *n >= 0 && n.to_string() == raw)
        .ok_or(TRANSPORT)
}

fn amounts(value: &V) -> Checked<BTreeMap<&str, i128>> {
    let V::Object(items) = value else {
        return Err(TRANSPORT);
    };
    if items.is_empty() {
        return Err(TRANSPORT);
    }
    items
        .iter()
        .map(|(id, n)| {
            if id.is_empty() {
                return Err(TRANSPORT);
            }
            Ok((id.as_str(), cents(n)?))
        })
        .collect()
}

// Every settlement names the same agreements for both components, even
// when one component is zero. Compare each gross component separately.
fn revenue(value: &V) -> Checked<(i128, BTreeMap<&str, i128>)> {
    let split = amounts(value.get("agreements").ok_or(TRANSPORT)?)?;
    let total = cents(value.get("cents").ok_or(TRANSPORT)?)?;
    if split
        .values()
        .try_fold(0_i128, |sum, n| sum.checked_add(*n))
        != Some(total)
    {
        return Err(TRANSPORT);
    }
    Ok((total, split))
}

fn exact(row: &V, name: &str) -> Checked<Rational> {
    let raw = field(row, name)?;
    parse_rational_str(raw)
        .ok()
        .filter(|q| format_rational(*q) == raw)
        .ok_or(TRANSPORT)
}

// Repricing a retained true-up can change the index, never the gas.
#[derive(Clone, Copy, Eq, PartialEq)]
struct TrueUp<'a> {
    tracker: &'a str,
    boundary: &'a str,
    system: &'a str,
    clause: &'a str,
    opening: Rational,
    closing: Rational,
}

// The service prices each boundary separately. Recompute from the approved
// inputs here, independently of both the service's gross cents and the fold.
// A shortfall and excess can have identical cents and opposite obligations.
fn verify_trackers<'a>(
    inputs: &'a V,
    summary: &V,
    system: &str,
    period: &str,
    mut entries: BTreeMap<&str, &PostEntry>,
    history: &mut BTreeMap<Digest, TrueUp<'a>>,
) -> Checked<BTreeMap<String, VerifiedFuel>> {
    let V::Array(prices) = inputs else {
        return Err(TRANSPORT);
    };
    let mut totals = amounts(summary)?;
    let mut trackers = BTreeSet::new();
    let mut positions = BTreeMap::new();
    for price in prices {
        let boundary = field(price, "boundary")?;
        let doc = price.get("document").ok_or(TRANSPORT)?;
        let pin = hash(&encode_sorted(doc).map_err(|_| TRANSPORT)?);
        let root = Digest::parse_hex(field(doc, "true_up_root")?).map_err(|_| TRANSPORT)?;
        let source = TrueUp {
            tracker: field(doc, "tracker")?,
            boundary,
            system: field(doc, "system")?,
            clause: field(doc, "clause")?,
            opening: exact(price, "opening_dth")?,
            closing: exact(price, "closing_dth")?,
        };
        if field(price, "document_digest")? != pin.to_hex()
            || field(price, "rounding")? != "half_even"
            || source.system != system
            || field(doc, "period")? != period
            || field(doc, "kind")? != "compressor_fuel"
            || !trackers.insert(source.tracker)
            || history
                .insert(root, source)
                .is_some_and(|old| old != source)
        {
            return Err(TRANSPORT);
        }
        field(doc, "source")?;
        let rate = exact(doc, "cents_per_dth")?;
        if !rate.is_positive() {
            return Err(TRANSPORT);
        }
        let net = source
            .closing
            .checked_mul(rate)
            .and_then(|q| q.round(RoundingMode::HalfEven))
            .map_err(|_| TRANSPORT)?
            .value;
        let gross = net.checked_abs().ok_or(TRANSPORT)?;
        if totals.remove(boundary) != Some(gross)
            || cents(price.get("amount_cents").ok_or(TRANSPORT)?)? != gross
        {
            return Err(TRANSPORT);
        }
        positions.insert(
            boundary.into(),
            VerifiedFuel {
                tracker: source.tracker.into(),
                clause: source.clause.into(),
                true_up_root: root,
                document_digest: pin,
                agreements: BTreeSet::new(),
                opening_dth: source.opening,
                closing_dth: source.closing,
                cents_per_dth: rate,
                signed_cents: net,
            },
        );
        let accounts = rows(doc, "accounts")?;
        let entry = entries.remove(boundary);
        if net == 0 {
            if entry.is_some() || !accounts.is_empty() {
                return Err(TRANSPORT);
            }
            continue;
        }
        let (debit, credit) = if net < 0 {
            ("182.3", "854")
        } else {
            ("854", "254")
        };
        let lines = &entry.ok_or(TRANSPORT)?.lines;
        if accounts.len() != 2 || lines.len() != 2 {
            return Err(TRANSPORT);
        }
        for (witness, (side, account)) in accounts
            .iter()
            .zip([(Side::Debit, debit), (Side::Credit, credit)])
        {
            let citation = format!("18 CFR Part 201 Account {account}");
            let line = lines
                .iter()
                .find(|line| line.side == side)
                .ok_or(TRANSPORT)?;
            if witness.as_str() != Some(citation.as_str())
                || line.ecfr_citation.as_deref() != Some(citation.as_str())
                || line.account != account
                || line.amount.minor() != gross
            {
                return Err(TRANSPORT);
            }
        }
    }
    if !totals.is_empty() || !entries.is_empty() {
        return Err(TRANSPORT);
    }
    Ok(positions)
}

// Fuel and refund approvals both consume transport_boundary's measured
// close. A balanced flag alone cannot qualify stale or unmatched tickets.
fn verify_measured_close(close: &V) -> Checked<()> {
    let tickets = field(close, "current_tickets")?;
    if close.get("ordered_closes") != Some(&V::Bool(true))
        || close.get("balanced_current_close") != Some(&V::Bool(true))
        || exact(close, "residual_dth")? != Rational::ZERO
        || Digest::parse_hex(tickets).is_err()
        || tickets != field(close, "closed_tickets")?
    {
        return Err(TRANSPORT);
    }
    Ok(())
}

// The index document authenticates a price, not the Dth to multiply by
// that price. Read the quantity from every agreement at the pinned cut.
fn reconcile_fuel(source: &V, mut positions: BTreeMap<String, VerifiedFuel>) -> Checked<FuelState> {
    let Some(V::Object(boundaries)) = source.get("boundaries") else {
        return Err(TRANSPORT);
    };
    if boundaries.len() != positions.len() || positions.is_empty() {
        return Err(TRANSPORT);
    }
    for (boundary, close) in boundaries {
        if !positions.contains_key(boundary) {
            return Err(TRANSPORT);
        }
        verify_measured_close(close)?;
    }
    let Some(V::Array(rows)) = source.get("agreements") else {
        return Err(TRANSPORT);
    };
    let mut agreements = BTreeSet::new();
    for row in rows {
        let id = field(row, "agreement")?;
        let position = positions
            .get_mut(field(row, "boundary")?)
            .ok_or(TRANSPORT)?;
        let event = row.get("true_up").ok_or(TRANSPORT)?;
        if !agreements.insert(id)
            || !matches!(row.get("adoptions"), Some(V::Array(a)) if a.is_empty())
            || field(event, "basis")? != "original_close"
            || event.get("filed") != Some(&V::Bool(false))
            || field(event, "tracker")? != position.tracker
            || field(event, "clause")? != position.clause
            || field(event, "cas_root")? != position.true_up_root.to_hex()
            || exact(event, "closing_dth")? != position.closing_dth
        {
            return Err(TRANSPORT);
        }
        position.agreements.insert(id.into());
    }
    if positions.values().any(|p| p.agreements.is_empty()) {
        return Err(TRANSPORT);
    }
    Ok(FuelState::Priced(positions))
}

#[derive(Debug, Eq, PartialEq)]
struct TransportHistory {
    scope: Option<BillingScope>,
    settlements: Vec<VerifiedSettlement>,
    fuel: Vec<FuelState>,
}

// Check every event emitted in this approval. A withdrawal has no
// PostEntry but still consumes the current billing evidence.
fn transport_events(
    added: &[OutboxDocument],
    billed: bool,
    paid: bool,
) -> Checked<Option<&OutboxDocument>> {
    let mut refund = None;
    for doc in added {
        let kind = doc.body.key.slot_kind();
        let workflow = match kind {
            "close-tracker" if billed => Some("Accrue"),
            "close-refund" if paid => {
                if refund.replace(doc).is_some() {
                    return Err(TRANSPORT);
                }
                Some("Accrue")
            }
            "rev-firm" | "rev-usage" if paid => None,
            _ if TRANSPORT_SLOTS.contains(&kind) => return Err(TRANSPORT),
            _ => continue,
        };
        // Only refund provisions split by shipper. A tracker identifies
        // its boundary in the key and cannot charge a named party.
        if let Some(entry) = &doc.body.entry
            && (entry.source_workflow.as_deref() != workflow
                || entry.lines.iter().any(|line| {
                    line.entity != doc.body.key.entity()
                        || (kind != "close-refund" && !line.dimensions.is_empty())
                }))
        {
            return Err(TRANSPORT);
        }
    }
    Ok(refund)
}

// The journal already passed MAC, predecessor, per-approval inventory
// and balanced-fold verification. Match the signed explanations against
// those active entries, including historical approvals before a correction.
fn verify_transport(
    vintages: &[V],
    documents: &[OutboxDocument],
    period: &str,
    world: &str,
) -> Checked<TransportHistory> {
    let mut previous: Option<&V> = None;
    let mut true_ups = BTreeMap::new();
    let mut settlements = Vec::new();
    let mut fuel_history = Vec::with_capacity(vintages.len());
    let mut priced_source = None;
    let mut paid_source = None;
    let mut billing_scope = None;
    let mut meter_history = BTreeMap::<String, settlement::MeterHistory>::new();
    let mut adoptions = BTreeMap::new();
    let mut receipts = BTreeMap::new();
    let mut start = 0;
    for vintage in vintages {
        let end = number(vintage, "end")?;
        let added = documents.get(start..end).ok_or(TRANSPORT)?;
        start = end;
        let billed = matches!(vintage.get("billing"), Some(V::Object(_)));
        let paid = vintage.get("settlement_inputs").is_some();
        let refund_event = transport_events(added, billed, paid)?;
        let active = rows(vintage, "active_keys")?;
        let mut posted = BTreeMap::new();
        let mut revenue_keys = BTreeMap::new();
        let mut fuel = BTreeMap::new();
        for doc in documents {
            let key = &doc.body.key;
            let kind = key.slot_kind();
            if !TRANSPORT_SLOTS.contains(&kind)
                || !active.iter().any(|v| v.as_str() == Some(key.as_str()))
            {
                continue;
            }
            let entry = doc.body.entry.as_ref().ok_or(TRANSPORT)?;
            let binding = doc.body.workpaper.as_ref().ok_or(TRANSPORT)?;
            if binding.workpaper_digest.strip_prefix("blake3:") != Some(field(vintage, "digest")?) {
                return Err(TRANSPORT);
            }
            if kind == "close-tracker" {
                if fuel.insert(key.scope_unit(), entry).is_some() {
                    return Err(TRANSPORT);
                }
                continue;
            }
            let total = entry
                .lines
                .iter()
                .filter(|l| l.side == Side::Debit)
                .try_fold(0_i128, |sum, l| sum.checked_add(l.amount.minor()))
                .ok_or(TRANSPORT)?;
            if matches!(kind, "rev-firm" | "rev-usage") {
                settlement::check_posting(entry, total)?;
                revenue_keys.insert(kind, key.as_str().to_owned());
            }
            if posted.insert(kind, total).is_some() {
                return Err(TRANSPORT);
            }
        }
        let status = vintage.get("transport").ok_or(TRANSPORT)?;
        let inputs = vintage.get("tracker_inputs");
        let withdrawal = vintage.get("withdrawal_billing").is_some();
        if inputs.is_some() != matches!(status.get("close-tracker"), Some(V::Object(_)))
            || (inputs.is_none() && !fuel.is_empty())
            || paid != matches!(status.get("rev-firm"), Some(V::Object(_)))
            || vintage.get("tracker_billing").is_some() != (inputs.is_some() && !paid)
            || (!paid && vintage.get("refund_bills").is_some())
        {
            return Err(TRANSPORT);
        }
        match status {
            V::Null if previous.is_none() && !billed && !withdrawal && posted.is_empty() => {
                fuel_history.push(FuelState::NoTransport);
                continue;
            }
            V::Object(fields) if fields.len() == TRANSPORT_SLOTS.len() => {}
            _ => return Err(TRANSPORT),
        }
        let [Some(tracker), Some(refund), Some(firm), Some(usage)] =
            TRANSPORT_SLOTS.map(|k| status.get(k))
        else {
            return Err(TRANSPORT);
        };
        let was_unapproved =
            |k| previous.is_none_or(|p| p.get(k).and_then(V::as_str) == Some("unapproved"));
        // A billing cut is retained exactly for a settlement, a price
        // (including zero), or an explicit withdrawal of the last price.
        // A carried withdrawal does not by itself consume a fresh cut.
        let retiring = tracker.as_str() == Some("withdrawn")
            && matches!(
                previous.and_then(|p| p.get("close-tracker")),
                Some(V::Object(_))
            );
        if billed != (paid || inputs.is_some() || retiring) || withdrawal != (retiring && !paid) {
            return Err(TRANSPORT);
        }
        let billing = billed
            .then(|| settlement::billing(vintage, world, period))
            .transpose()
            .map_err(|_| TRANSPORT)?;
        // One workpaper chain uses one plan. A later approval cannot
        // drop just one share while retaining its boundary's full price.
        if let Some(b) = &billing {
            let coverage = b.coverage(&mut adoptions).map_err(|_| TRANSPORT)?;
            let scope = (b.system, b.meter_plan, coverage);
            if billing_scope.as_ref().is_some_and(|old| old != &scope) {
                return Err(TRANSPORT);
            }
            billing_scope = Some(scope);
            if retiring {
                b.verify_withdrawal(priced_source.take().ok_or(TRANSPORT)?)
                    .map_err(|_| TRANSPORT)?;
            }
        }
        if firm.as_str() == Some("unapproved") {
            if !was_unapproved("rev-firm")
                || usage.as_str() != Some("unapproved")
                || refund.as_str() != Some("unapproved")
            {
                return Err(TRANSPORT);
            }
        } else {
            let (firm_total, firm_split) = revenue(firm)?;
            let (usage_total, usage_split) = revenue(usage)?;
            if firm_split.keys().ne(usage_split.keys())
                || firm_total.checked_add(usage_total).is_none()
                || firm_split
                    .values()
                    .zip(usage_split.values())
                    .any(|(&a, &b)| a == 0 && b == 0)
                || posted.remove("rev-firm").unwrap_or(0) != firm_total
                || posted.remove("rev-usage").unwrap_or(0) != usage_total
            {
                return Err(TRANSPORT);
            }
            let paid_cut = billing.as_ref().ok_or(TRANSPORT)?;
            settlements.push(
                settlement::verify(
                    vintage,
                    paid_cut,
                    [firm_split, usage_split],
                    revenue_keys,
                    &mut receipts,
                    settlements.last().zip(paid_source),
                    refund_event,
                )
                .map_err(|_| TRANSPORT)?,
            );
            paid_source = Some(paid_cut.source);
            match refund.as_str() {
                Some("unapproved") if was_unapproved("close-refund") => {}
                Some("withdrawn") if !was_unapproved("close-refund") => {}
                _ if posted.remove("close-refund") == Some(cents(refund)?) => {}
                _ => return Err(TRANSPORT),
            }
        }
        fuel_history.push(match tracker.as_str() {
            Some("unapproved") if was_unapproved("close-tracker") => FuelState::Unapproved,
            Some("withdrawn") if !was_unapproved("close-tracker") => FuelState::Withdrawn,
            None => {
                let billing = billing.as_ref().ok_or(TRANSPORT)?;
                let positions = verify_trackers(
                    inputs.ok_or(TRANSPORT)?,
                    tracker,
                    billing.system,
                    period,
                    fuel,
                    &mut true_ups,
                )
                .map_err(|_| TRANSPORT)?;
                priced_source = Some(billing.source);
                reconcile_fuel(billing.source, positions).map_err(|_| TRANSPORT)?
            }
            _ => return Err(TRANSPORT),
        });
        if !posted.is_empty() {
            return Err(TRANSPORT);
        }
        // A ledger-only approval must not reset the last physical evidence.
        if let Some(b) = billing {
            for (boundary, close) in b.meter_closes {
                meter_history.entry(boundary).or_default().record(close)?;
            }
        }
        previous = Some(status);
    }
    settlement::verify_bill_history(&settlements)?;
    Ok(TransportHistory {
        scope: billing_scope.map(|(system, meter_plan, _)| BillingScope {
            system: system.into(),
            meter_plan,
        }),
        settlements,
        fuel: fuel_history,
    })
}

/// A single failure discards the entire candidate. Nothing is dispatched.
pub fn verify(
    bytes: &[u8],
    expected: &Expected<'_>,
    chart: &ChartOfAccounts,
    key: &SigningKey,
) -> Checked<Verified> {
    if key.iter().fold(0u8, |any, byte| any | byte) == 0 || hash(bytes) != expected.digest {
        return Err("month pin");
    }
    let root = parse(bytes).map_err(|_| "month encoding")?;
    if field(&root, "schema")? != SCHEMA
        || field(&root, "basis_state")? != "ShadowUncertified"
        || !matches!(
            expected.world,
            WorldId::ShadowOperator { .. } | WorldId::Sim { .. }
        )
        || field(&root, "world")? != expected.world.to_string()
        || field(&root, "book")? != expected.book
        || field(&root, "entity")? != expected.entity
        || field(&root, "period")? != expected.period
    {
        return Err("month scope");
    }
    let system = book_system(expected.book, expected.entity, chart)?;
    let secret = Digest::from_bytes(*key).to_hex();
    let frames = rows(&root, "documents")?;
    let vintages = rows(&root, "vintages")?;
    let last = vintages.last().ok_or("missing approval")?;
    if field(last, "recorded")? != expected.recorded
        || field(last, "digest")? != expected.workpaper.to_hex()
    {
        return Err("wrong approved cut");
    }
    let mut log = OutboxLog::new(&secret)
        .map_err(|_| "month verifier")?
        .with_compat_version("fpline.books-replay/1");
    let mut offset = 0;
    let mut prior = None;
    let mut locators = BTreeSet::new();
    let mut approval_ids = BTreeSet::new();
    let mut papers = BTreeSet::new();
    let mut approvals = Vec::with_capacity(vintages.len());
    let mut ledgers = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for (index, v) in vintages.iter().enumerate() {
        let end = number(v, "end")?;
        let paper_hex = field(v, "digest")?;
        let paper = approval_pin(paper_hex)?;
        let locator = approval_id(v, "workpaper", "wkp_")?;
        let approval = approval_id(v, "approval", "")?;
        let ledger = field(v, "ledger")?;
        let ledger_digest = approval_pin(ledger)?;
        let replaced = match v.get("replaces") {
            Some(V::Null) => None,
            Some(V::String(s)) => Some(approval_pin(s)?),
            _ => return Err("missing workpaper predecessor"),
        };
        if number(v, "generation")? != index
            || replaced != prior
            || !locators.insert(locator)
            || !approval_ids.insert(approval)
            || !ledgers.insert(ledger_digest)
            || !papers.insert(paper)
        {
            return Err("approval chain");
        }
        let policy = approval_id(v, "policy", "pol_")?;
        let effective_date = approval_date(v, expected.period)?;
        let recorded = field(v, "recorded")?;
        let (anchor_digest, station_detail_digest, billing_input_digest) =
            approval_evidence(v, recorded, ledger, &approvals)?;
        let mut refs = [
            locator.to_owned(),
            format!("approval:{approval}"),
            format!("policy:{policy}"),
            format!("ledger:{ledger}"),
        ];
        refs.sort();
        let binding = format!("blake3:{paper_hex}");
        for frame in frames.get(offset..end).ok_or("receipt interval")? {
            let raw = field(frame, "document")?.as_bytes();
            if field(frame, "digest")? != hash(raw).to_hex() {
                return Err("document digest");
            }
            let doc = OutboxDocument::decode_and_verify(raw, &secret)
                .map_err(|_| "document authentication")?;
            if !seen.insert(doc.body.key.as_str().to_owned()) {
                return Err("duplicate receipt");
            }
            let head = log.head_digest().to_owned();
            verify_receipt(
                &doc,
                frame,
                expected,
                &refs,
                field(v, "effective_date")?,
                &head,
            )?;
            check_slot(&doc.body.key, system)?;
            let outcome = log
                .append_bound(doc, &binding, &head)
                .map_err(|_| "outbox chain")?;
            if outcome.already_prepared() {
                return Err("duplicate receipt");
            }
        }
        approvals.push(VerifiedApproval {
            generation: index,
            approval: approval.into(),
            workpaper: locator.into(),
            workpaper_digest: paper,
            replaces: replaced,
            policy: policy.into(),
            ledger: ledger_digest,
            recorded: recorded.into(),
            effective_date,
            anchor_digest,
            station_detail_digest,
            billing_input_digest,
            document_range: offset..end,
            active_keys: verify_inventory(v, &log)?,
        });
        offset = end;
        prior = Some(paper);
    }
    if offset != frames.len() {
        return Err("unclaimed receipts");
    }
    let fold = ShadowExecutor::new(chart, BTreeMap::new())
        .fold(log.documents(), &secret)
        .map_err(|_| "invalid shadow fold")?;
    if fold.basis_state().as_str() != "ShadowUncertified"
        || field(&root, "fold_digest")? != fold.fold_digest
        || field(&root, "chart_digest")? != fold.chart_digest
        || number(&root, "register_count")? != fold.register.len()
        || number(&root, "active_count")? != fold.active_keys.len()
    {
        return Err("shadow result mismatch");
    }
    let Some(V::Object(trial)) = root.get("trial_cents") else {
        return Err("missing trial");
    };
    if trial.len() != fold.trial_balance.len() {
        return Err("trial coverage");
    }
    for (bucket, total) in &fold.trial_balance {
        let r = root
            .get("trial_cents")
            .and_then(|t| t.get(&bucket.account))
            .ok_or("missing account")?;
        if bucket.entity != expected.entity
            || bucket.currency != "USD"
            || field(r, "debit")? != total.debit_minor.to_string()
            || field(r, "credit")? != total.credit_minor.to_string()
        {
            return Err("trial cents");
        }
    }
    // No consumer-visible result until the entire approval history, including
    // non-posting decisions and evidence references, authenticates as a unit.
    let authenticated = verify_manifest(root, &secret)?;
    verify_tax(expected.book, &approvals, log.documents())?;
    schedules::verify(chart, &approvals, log.documents())?;
    let transport = verify_transport(
        rows(&authenticated, "vintages")?,
        log.documents(),
        expected.period,
        field(&authenticated, "world")?,
    )?;
    Ok(Verified {
        documents: log.documents().to_owned(),
        approvals,
        fold,
        billing_scope: transport.scope,
        settlements: transport.settlements,
        fuel_history: transport.fuel,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PostingLine;
    use fpline_money::UsdMoney;

    #[test]
    fn month_scope_uses_registered_entity_system_and_chart() {
        let gas = ChartOfAccounts::from_toml(include_str!(
            "../../../registries/charts/ferc_part_201.toml"
        ))
        .unwrap();
        let operating = ChartOfAccounts::part201_accruals().unwrap();
        let oil = ChartOfAccounts::from_toml(include_str!(
            "../../../registries/charts/ferc_part_352.toml"
        ))
        .unwrap();
        for book in ["bk_gas", "bk_oil", "bk_unknown"] {
            for entity in ["GasCo", "OilCo", "Other"] {
                for chart in [&gas, &operating, &oil] {
                    let expected = match (book, entity, chart == &oil) {
                        ("bk_gas", "GasCo", false) => Ok("gas"),
                        ("bk_oil", "OilCo", true) => Ok("oil"),
                        _ => Err("month book scope"),
                    };
                    assert_eq!(book_system(book, entity, chart), expected);
                }
            }
        }
    }

    #[test]
    fn only_gas_trackers_use_a_boundary_in_place_of_the_system() {
        for (book, owner, system) in [("bk_gas", "GasCo", "gas"), ("bk_oil", "OilCo", "oil")] {
            for slot in [
                "close-adit",
                "rev-usage",
                "close-refund",
                "close-tracker",
                "unsupported",
            ] {
                for unit in ["gas", "oil", "sys_clock"] {
                    let key = crate::OutboxKey::parse(&format!(
                        "fpline1:sho.deplocal.1:fa.{slot}:{book}:{owner}.{unit}:PM2024-02:g0"
                    ))
                    .unwrap();
                    let allowed = match slot {
                        "close-adit" => unit == system,
                        "close-tracker" => book == "bk_gas",
                        "unsupported" => false,
                        _ => book == "bk_gas" && unit == system,
                    };
                    assert_eq!(
                        check_slot(&key, system).is_ok(),
                        allowed,
                        "{}",
                        key.as_str()
                    );
                }
            }
        }
    }

    #[test]
    fn every_approval_closes_on_the_last_civil_day() {
        // Include the Gregorian century exceptions and months of all lengths.
        for year in [1900, 2000, 2024, 2025, 2100] {
            for month in 1..=12 {
                let last = match month {
                    2 if matches!(year, 2000 | 2024) => 29,
                    2 => 28,
                    4 | 6 | 9 | 11 => 30,
                    _ => 31,
                };
                let period = format!("{year}-{month:02}");
                for day in 1..=31 {
                    let stamp = format!("{period}-{day:02}");
                    let cut = V::Object(vec![("effective_date".into(), V::string(&stamp))]);
                    if day == last {
                        assert_eq!(approval_date(&cut, &period).unwrap().to_string(), stamp);
                    } else {
                        assert_eq!(approval_date(&cut, &period), Err("approval period"));
                    }
                    assert_eq!(approval_date(&cut, "2001-12"), Err("approval period"));
                }
            }
        }
    }

    #[test]
    fn station_and_payment_share_one_recorded_cut() {
        let recorded = "anc_0000000000000042";
        let pin = hash(b"meter snapshot");
        let detail = hash(b"station report");
        let fields = |anchor: Digest| {
            V::Object(vec![
                ("anchor".into(), V::string(recorded)),
                ("anchor_digest".into(), V::string(anchor.to_hex())),
                ("detail_digest".into(), V::string(detail.to_hex())),
            ])
        };
        let cut = |station: Digest| {
            V::Object(vec![
                ("stations".into(), fields(station)),
                (
                    "billing".into(),
                    V::Object(vec![
                        ("anchor".into(), V::string(recorded)),
                        ("anchor_digest".into(), V::string(pin.to_hex())),
                        ("system".into(), V::string("sys_A")),
                        ("meter_plan".into(), V::string(hash(b"plan").to_hex())),
                        ("input".into(), V::string(hash(b"billing").to_hex())),
                    ]),
                ),
            ])
        };
        let ledger = hash(b"ledger").to_hex();
        assert_eq!(
            approval_evidence(&cut(pin), recorded, &ledger, &[]),
            Ok((Some(pin), Some(detail), Some(hash(b"billing"))))
        );
        assert_eq!(
            approval_evidence(&cut(hash(b"other snapshot")), recorded, &ledger, &[]),
            Err("different station and billing cuts")
        );
        // A correction may reprice the same observations. Only the
        // report digest, not the immutable snapshot, may change.
        let prior = VerifiedApproval {
            generation: 0,
            approval: "approval_first".into(),
            workpaper: "wkp_first".into(),
            workpaper_digest: hash(b"original"),
            replaces: None,
            policy: "pol_first".into(),
            ledger: hash(b"earlier ledger"),
            effective_date: CivilDate::new(2025, 5, 31).unwrap(),
            recorded: recorded.into(),
            anchor_digest: Some(pin),
            station_detail_digest: Some(hash(b"earlier report")),
            billing_input_digest: Some(hash(b"billing")),
            document_range: 0..0,
            active_keys: BTreeSet::new(),
        };
        assert_eq!(
            approval_evidence(&cut(pin), recorded, &ledger, std::slice::from_ref(&prior)),
            Ok((Some(pin), Some(detail), Some(hash(b"billing"))))
        );
        let changed = VerifiedApproval {
            billing_input_digest: Some(hash(b"different billing at the same anchor")),
            ..prior
        };
        assert_eq!(
            approval_evidence(&cut(pin), recorded, &ledger, &[changed]),
            Err(TRANSPORT)
        );
    }

    #[test]
    fn billing_order_survives_ledger_only_approvals() {
        let input = hash(b"billing");
        let approval = |generation: usize, anchor: Option<&str>| {
            let ledger = hash(format!("ledger {generation}").as_bytes());
            VerifiedApproval {
                generation,
                approval: format!("approval_{generation}"),
                workpaper: format!("wkp_{generation}"),
                workpaper_digest: hash(format!("paper {generation}").as_bytes()),
                replaces: generation
                    .checked_sub(1)
                    .map(|n| hash(format!("paper {n}").as_bytes())),
                policy: "pol_first".into(),
                ledger,
                effective_date: CivilDate::new(2025, 5, 31).unwrap(),
                recorded: anchor.map_or_else(|| ledger.to_hex(), str::to_owned),
                anchor_digest: anchor.map(|s| hash(s.as_bytes())),
                station_detail_digest: None,
                billing_input_digest: anchor.map(|_| input),
                document_range: 0..0,
                active_keys: BTreeSet::new(),
            }
        };
        // Include the length change where lexical order would be wrong.
        for first in [10_u64, 9_999_999_999_999_999, 10_000_000_000_000_000] {
            let mut history = vec![approval(0, Some(&format!("anc_{first:016}")))];
            for generation in 1..=4 {
                for next in [first - 1, first, first + 1] {
                    let recorded = format!("anc_{next:016}");
                    let pin = hash(recorded.as_bytes());
                    let cut = V::Object(vec![(
                        "billing".into(),
                        V::Object(vec![
                            ("anchor".into(), V::string(&recorded)),
                            ("anchor_digest".into(), V::string(pin.to_hex())),
                            ("system".into(), V::string("sys_A")),
                            ("meter_plan".into(), V::string(hash(b"plan").to_hex())),
                            ("input".into(), V::string(input.to_hex())),
                        ]),
                    )]);
                    let result =
                        approval_evidence(&cut, &recorded, &hash(b"end").to_hex(), &history);
                    if next < first {
                        assert_eq!(result, Err(TRANSPORT));
                    } else {
                        assert_eq!(result, Ok((Some(pin), None, Some(input))));
                    }
                }
                history.push(approval(generation, None));
            }
        }
    }

    fn price(boundary: &str, tracker: &str, closing: &str, rate: &str, signed: i128) -> V {
        let accounts = match signed {
            0 => vec![],
            1.. => vec!["854", "254"],
            _ => vec!["182.3", "854"],
        };
        let doc = V::Object(vec![
            ("system".into(), V::string("SYS-A")),
            ("period".into(), V::string("2027-03")),
            ("tracker".into(), V::string(tracker)),
            (
                "true_up_root".into(),
                V::string(hash(tracker.as_bytes()).to_hex()),
            ),
            ("kind".into(), V::string("compressor_fuel")),
            ("source".into(), V::string("index_march")),
            ("clause".into(), V::string("true_up")),
            ("cents_per_dth".into(), V::string(rate)),
            (
                "accounts".into(),
                V::Array(
                    accounts
                        .into_iter()
                        .map(|code| V::string(format!("18 CFR Part 201 Account {code}")))
                        .collect(),
                ),
            ),
        ]);
        let pin = hash(&encode_sorted(&doc).unwrap());
        V::Object(vec![
            ("document".into(), doc),
            ("document_digest".into(), V::string(pin.to_hex())),
            ("boundary".into(), V::string(boundary)),
            ("opening_dth".into(), V::string("0")),
            ("closing_dth".into(), V::string(closing)),
            ("rounding".into(), V::string("half_even")),
            (
                "amount_cents".into(),
                V::string(signed.unsigned_abs().to_string()),
            ),
        ])
    }

    fn posting(debit: &str, credit: &str, gross: i128) -> PostEntry {
        let line = |side, code: &str| PostingLine {
            entity: "GasCo".into(),
            account: code.into(),
            side,
            amount: UsdMoney::new(gross).as_money(),
            dimensions: BTreeMap::new(),
            ecfr_citation: Some(format!("18 CFR Part 201 Account {code}")),
            memo: None,
        };
        PostEntry {
            description: "Synthetic compressor fuel deferral".into(),
            source_workflow: Some("Accrue".into()),
            lines: vec![line(Side::Credit, credit), line(Side::Debit, debit)],
        }
    }

    #[test]
    fn repeated_inputs_do_not_shift_the_source_of_equal_legs_or_reversals() {
        use crate::{EntryClass, OutboxBody, OutboxKey};
        let chart = ChartOfAccounts::from_toml(include_str!(
            "../../../registries/charts/ferc_part_201.toml"
        ))
        .unwrap();
        let executor = ShadowExecutor::new(&chart, BTreeMap::new());
        let key = |n| {
            format!(
                "fpline1:sim.w7kq2ma.3e81c0d9:fa.close-tracker:bk_gas:GasCo.east:PM2027-03:g{n}"
            )
        };
        let mut documents = Vec::new();
        for (i, class) in [
            EntryClass::Original,
            EntryClass::Supersession {
                supersedes_key: key(0),
                reason: "corrected".into(),
            },
            EntryClass::Withdrawal {
                target_key: key(1),
                reason: "withdrawn".into(),
            },
            EntryClass::Original,
        ]
        .into_iter()
        .enumerate()
        {
            let entry = (i != 2).then(|| {
                let mut e = posting("854", "254", 125);
                e.lines.extend(posting("854", "254", 125).lines);
                for (j, line) in e.lines.iter_mut().enumerate() {
                    line.memo = Some(format!("source {i} leg {j}"));
                }
                e
            });
            documents.push(
                OutboxDocument::seal(
                    OutboxBody {
                        key: OutboxKey::parse(&key(i)).unwrap(),
                        principal_scope: "synthetic-books".into(),
                        preparer: "fplined-books".into(),
                        effective_date: crate::parse_civil_date_strict("2027-03-31").unwrap(),
                        entry_class: class,
                        evidence_refs: vec![format!("approval:paper_{i}")],
                        workpaper: None,
                        entry,
                    },
                    "unit test",
                )
                .unwrap(),
            );
        }
        let fold = executor.fold(&documents, "unit test").unwrap();
        assert_eq!(fold.register.len(), 20);
        let blocks = [(0, 0), (1, 0), (1, 1), (2, 1), (3, 3)];
        for (i, row) in fold.register.iter().enumerate() {
            let (issued, source) = blocks[i / 4];
            assert_eq!(
                (row.log_index, row.source_log_index, row.source_line_index),
                (issued, source, i % 4)
            );
            assert_eq!(row.reversed, issued != source);
        }
        for mask in 0_u8..16 {
            let mut replay = Vec::new();
            for (i, doc) in documents.iter().enumerate() {
                replay.push(doc.clone());
                if mask & (1 << i) != 0 {
                    replay.push(doc.clone());
                }
            }
            assert_eq!(executor.fold(&replay, "unit test").unwrap(), fold);
        }
    }

    #[test]
    fn deferred_tax_preserves_account_witnesses_in_both_directions() {
        for (book, entity, debit, credit, dr, cr) in [
            (
                "bk_gas",
                "GasCo",
                "282",
                "254",
                "18 CFR Part 201, account 282, paragraph A",
                "18 CFR Part 201, account 254, paragraph A",
            ),
            (
                "bk_oil",
                "OilCo",
                "671",
                "64",
                "18 CFR Part 352, account 671(a)",
                "18 CFR Part 352, account 64(a)",
            ),
        ] {
            for gross in [1, 4_200, 4_200_000_000] {
                let mut entry = posting(debit, credit, gross);
                entry.source_workflow = Some("Reclass".into());
                for line in &mut entry.lines {
                    line.entity = entity.into();
                    line.ecfr_citation =
                        Some(if line.side == Side::Debit { dr } else { cr }.into());
                }
                assert_eq!(check_tax_posting(book, &entry), Ok(()));
                entry.lines[0].side = Side::Debit;
                entry.lines[1].side = Side::Credit;
                assert_eq!(check_tax_posting(book, &entry), Ok(()));
                entry.lines.reverse();
                assert_eq!(check_tax_posting(book, &entry), Ok(()));
                for fault in 0..8 {
                    let mut bad = entry.clone();
                    match fault {
                        0 => bad.lines[0].ecfr_citation = Some(cr.into()),
                        1 => bad.lines[0].side = Side::Debit,
                        2 => bad.lines[0].amount = UsdMoney::new(gross + 1).as_money(),
                        3 => {
                            bad.lines[0].dimensions =
                                BTreeMap::from([("party".into(), "ship_one".into())])
                        }
                        4 => bad.source_workflow = Some("Accrue".into()),
                        5 => bad.lines.extend(entry.lines.clone()),
                        6 => bad
                            .lines
                            .iter_mut()
                            .for_each(|l| l.amount = UsdMoney::new(0).as_money()),
                        _ => bad
                            .lines
                            .iter_mut()
                            .for_each(|l| l.amount = fpline_money::CadMoney::new(gross).as_money()),
                    }
                    assert_eq!(
                        check_tax_posting(book, &bad),
                        Err(TAX),
                        "{book} {gross} {fault}"
                    );
                }
            }
        }
    }

    #[test]
    fn cash_revenue_requires_the_undimensioned_cited_pair() {
        let mut entry = posting("131", "489.2", 761);
        assert_eq!(settlement::check_posting(&entry, 761), Ok(()));
        for wrong in [
            posting("489.2", "131", 761),
            posting("131", "489.2", 762),
            posting("131", "489.2", 0),
            posting("131", "496", 761),
        ] {
            assert_eq!(settlement::check_posting(&wrong, 761), Err(TRANSPORT));
        }
        entry.lines[0]
            .dimensions
            .insert("party".into(), "ship_one".into());
        assert_eq!(settlement::check_posting(&entry, 761), Err(TRANSPORT));
        entry.lines[0].dimensions.clear();
        entry.lines[1].ecfr_citation = None;
        assert_eq!(settlement::check_posting(&entry, 761), Err(TRANSPORT));
    }

    fn fuel_share(id: &str, boundary: &str, tracker: &str, closing: &str) -> V {
        V::Object(vec![
            ("agreement".into(), V::string(id)),
            ("boundary".into(), V::string(boundary)),
            ("state".into(), V::string("missing_bill")),
            ("adoptions".into(), V::Array(vec![])),
            (
                "true_up".into(),
                V::Object(vec![
                    ("basis".into(), V::string("original_close")),
                    ("filed".into(), V::Bool(false)),
                    (
                        "cas_root".into(),
                        V::string(hash(tracker.as_bytes()).to_hex()),
                    ),
                    ("clause".into(), V::string("true_up")),
                    ("tracker".into(), V::string(tracker)),
                    ("closing_dth".into(), V::string(closing)),
                ]),
            ),
        ])
    }

    fn fuel_input(boundaries: &[&str], agreements: Vec<V>) -> V {
        let close = |id: &&str| {
            let tickets = hash(id.as_bytes()).to_hex();
            (
                id.to_string(),
                V::Object(vec![
                    ("close_seq".into(), V::unsigned(42)),
                    ("close_vintage".into(), V::unsigned(0)),
                    ("close_policy".into(), V::string("pol_close")),
                    ("correction_deadline".into(), V::string("2027-09-30")),
                    ("settlement_status".into(), V::string("provisional")),
                    ("ordered_closes".into(), V::Bool(true)),
                    ("balanced_current_close".into(), V::Bool(true)),
                    ("residual_dth".into(), V::string("0")),
                    (
                        "close_root".into(),
                        V::string(hash(b"original close").to_hex()),
                    ),
                    (
                        "billing_close_root".into(),
                        V::string(hash(b"original close").to_hex()),
                    ),
                    ("current_tickets".into(), V::string(&tickets)),
                    ("closed_tickets".into(), V::string(tickets)),
                ]),
            )
        };
        V::Object(vec![
            ("world".into(), V::string("sim")),
            ("production_month".into(), V::string("PM2027-03")),
            (
                "meter_plan_digest".into(),
                V::string(hash(b"plan").to_hex()),
            ),
            ("system".into(), V::string("SYS-A")),
            ("eligible".into(), V::Bool(false)),
            ("agreements".into(), V::Array(agreements)),
            (
                "boundaries".into(),
                V::Object(boundaries.iter().map(close).collect()),
            ),
        ])
    }

    #[test]
    fn swapping_opposite_tracker_obligations_preserves_gross_but_fails_replay() {
        for (quantity, rate, gross) in [
            ("3/2", "5", 8_i128),
            ("5/2", "5", 12),
            ("10", "400", 4000),
            ("2", "400", 800),
        ] {
            let short = price("east", "a", &format!("-{quantity}"), rate, -gross);
            let excess = price("west", "b", quantity, rate, gross);
            let summary = V::Object(vec![
                ("east".into(), V::string(gross.to_string())),
                ("west".into(), V::string(gross.to_string())),
            ]);
            let asset = posting("182.3", "854", gross);
            let liability = posting("854", "254", gross);
            let check = |prices, a: &PostEntry, b: &PostEntry| {
                verify_trackers(
                    &V::Array(prices),
                    &summary,
                    "SYS-A",
                    "2027-03",
                    BTreeMap::from([("east", a), ("west", b)]),
                    &mut BTreeMap::new(),
                )
            };
            for inputs in [
                vec![short.clone(), excess.clone()],
                vec![excess.clone(), short.clone()],
            ] {
                let priced = check(inputs.clone(), &asset, &liability).unwrap();
                assert_eq!(priced["east"].signed_cents, -gross);
                assert_eq!(priced["west"].signed_cents, gross);
                let east = fuel_share("sa_A", "east", "a", &format!("-{quantity}"));
                let west = fuel_share("sa_B", "west", "b", quantity);
                let split = fuel_share("sa_C", "west", "b", quantity);
                let reconcile = |rows| {
                    reconcile_fuel(
                        &fuel_input(&["east", "west"], rows),
                        check(inputs.clone(), &asset, &liability).unwrap(),
                    )
                };
                let FuelState::Priced(result) =
                    reconcile(vec![west.clone(), east.clone(), split.clone()]).unwrap()
                else {
                    panic!("verified fuel schedule")
                };
                assert_eq!(result.len(), 2);
                assert_eq!(
                    result["west"].agreements,
                    BTreeSet::from(["sa_B".into(), "sa_C".into()])
                );
                for bad in [
                    vec![east.clone()],
                    vec![east.clone(), west.clone(), west.clone()],
                    vec![
                        east.clone(),
                        west.clone(),
                        fuel_share("sa_A", "west", "b", quantity),
                    ],
                    vec![
                        east.clone(),
                        west.clone(),
                        fuel_share("sa_C", "west", "b", "0"),
                    ],
                    vec![
                        east.clone(),
                        west.clone(),
                        fuel_share("sa_C", "west", "a", quantity),
                    ],
                    vec![
                        east.clone(),
                        west.clone(),
                        fuel_share("sa_C", "north", "b", quantity),
                    ],
                ] {
                    assert_eq!(reconcile(bad), Err(TRANSPORT));
                }
                assert_eq!(check(inputs, &liability, &asset), Err(TRANSPORT));
            }
            let repeated = price("west", "a", quantity, rate, gross);
            for bad in [
                vec![short.clone()],
                vec![short.clone(), short.clone()],
                vec![short, repeated],
            ] {
                assert_eq!(check(bad, &asset, &liability), Err(TRANSPORT));
            }
        }
    }

    #[test]
    fn zero_requires_exact_price_evidence_and_no_posting() {
        let summary = parse(br#"{"east":"0"}"#).unwrap();
        let inputs = |q, rate| V::Array(vec![price("east", "a", q, rate, 0)]);
        let check = |row: &V, system: &str, period: &str| {
            verify_trackers(
                row,
                &summary,
                system,
                period,
                BTreeMap::new(),
                &mut BTreeMap::new(),
            )
        };
        for q in ["-1/2", "0", "1/2"] {
            let zero = inputs(q, "1");
            let priced = check(&zero, "SYS-A", "2027-03").unwrap();
            assert_eq!(priced["east"].signed_cents, 0);
            assert_eq!(priced["east"].closing_dth, parse_rational_str(q).unwrap());
            for (system, period) in [("SYS-B", "2027-03"), ("SYS-A", "2027-04")] {
                assert!(check(&zero, system, period).is_err());
            }
            let active = posting("182.3", "854", 1);
            assert!(
                verify_trackers(
                    &zero,
                    &summary,
                    "SYS-A",
                    "2027-03",
                    BTreeMap::from([("east", &active)]),
                    &mut BTreeMap::new(),
                )
                .is_err()
            );
        }
        for (q, rate) in [
            ("-501/1000", "1"),
            ("501/1000", "1"),
            ("1/2", "0"),
            ("0", "-1"),
            ("0", "2/2"),
            ("-0", "1"),
            ("2/4", "1"),
            ("1", "1/0"),
            ("170141183460469231731687303715884105727", "2"),
            ("-170141183460469231731687303715884105728", "1"),
        ] {
            assert!(check(&inputs(q, rate), "SYS-A", "2027-03").is_err());
        }
        // All three would price to zero. The same true-up can be repriced,
        // but the third version silently changes its signed quantity.
        let history = [
            inputs("1/2", "1"),
            inputs("1/2", "1/4"),
            inputs("-1/2", "1/4"),
        ];
        let mut roots = BTreeMap::new();
        for (i, row) in history.iter().enumerate() {
            assert_eq!(
                verify_trackers(
                    row,
                    &summary,
                    "SYS-A",
                    "2027-03",
                    BTreeMap::new(),
                    &mut roots
                )
                .map(|_| ()),
                if i == 2 { Err(TRANSPORT) } else { Ok(()) }
            );
        }
    }

    #[test]
    fn repricing_cannot_replace_the_billed_quantity_or_reopen_the_meter_close() {
        let summary = parse(br#"{"east":"0"}"#).unwrap();
        let original = fuel_input(&["east"], vec![fuel_share("sa_A", "east", "a", "1/2")]);
        let reconcile = |source: &V, dth: &str, rate: &str| {
            let prices = V::Array(vec![price("east", "a", dth, rate, 0)]);
            let priced = verify_trackers(
                &prices,
                &summary,
                "SYS-A",
                "2027-03",
                BTreeMap::new(),
                &mut BTreeMap::new(),
            )
            .unwrap();
            reconcile_fuel(source, priced)
        };
        // Every product is exactly half a cent and has no journal key.
        assert!(reconcile(&original, "1/2", "1").is_ok());
        for n in 1..=32 {
            assert_eq!(
                reconcile(&original, &n.to_string(), &format!("1/{}", 2 * n)),
                Err(TRANSPORT)
            );
        }
        for (field, replacement) in [
            ("ordered_closes", V::Bool(false)),
            ("balanced_current_close", V::Bool(false)),
            ("residual_dth", V::string("-1/10")),
            ("current_tickets", V::string(hash(b"revised").to_hex())),
        ] {
            let mut stale = original.clone();
            let V::Object(fields) = &mut stale else {
                panic!()
            };
            let (_, V::Object(boundaries)) =
                fields.iter_mut().find(|(k, _)| k == "boundaries").unwrap()
            else {
                panic!()
            };
            let V::Object(close) = &mut boundaries[0].1 else {
                panic!()
            };
            close.iter_mut().find(|(k, _)| k == field).unwrap().1 = replacement;
            assert_eq!(reconcile(&stale, "1/2", "1"), Err(TRANSPORT));
        }
    }

    #[test]
    fn zero_tracker_keeps_approval_history_without_a_posting() {
        let priced = fuel_input(
            &["sys_clock"],
            vec![fuel_share("sa_A", "sys_clock", "a", "130200")],
        );
        let stale = fuel_input(
            &["sys_clock"],
            vec![parse(br#"{"agreement":"sa_A","boundary":"sys_clock","state":"missing_true_up","adoptions":[],"bills":[]}"#).unwrap()],
        );
        let cut = |source: Option<&V>, label: &str| {
            let billing = if let Some(input) = source {
                format!(
                    r#"{{"system":"SYS-A","meter_plan":"{}","input":"{}"}}"#,
                    hash(b"plan").to_hex(),
                    hash(&encode_sorted(input).unwrap()).to_hex()
                )
            } else {
                "null".to_owned()
            };
            let mut value = parse(
                format!(
                    r#"{{"billing":{billing},"end":"0","active_keys":[],"transport":{{
                "rev-firm":"unapproved","rev-usage":"unapproved",
                "close-refund":"unapproved","close-tracker":{label}}}}}"#
                )
                .as_bytes(),
            )
            .unwrap();
            let V::Object(fields) = &mut value else {
                panic!()
            };
            if label.starts_with('{') {
                fields.push((
                    "tracker_inputs".into(),
                    V::Array(vec![price("sys_clock", "a", "130200", "1/1000000", 0)]),
                ));
                if let Some(input) = source {
                    fields.push(("tracker_billing".into(), input.clone()));
                }
            } else if let Some(input) = source {
                fields.push(("withdrawal_billing".into(), input.clone()));
            }
            value
        };
        let preview = cut(None, r#""unapproved""#);
        let zero = cut(Some(&priced), r#"{"sys_clock":"0"}"#);
        let withdraw = cut(Some(&stale), r#""withdrawn""#);
        let carried = cut(None, r#""withdrawn""#);
        let history = [
            preview.clone(),
            zero.clone(),
            withdraw.clone(),
            carried.clone(),
            zero.clone(),
        ];
        for end in 1..=history.len() {
            let transport = verify_transport(&history[..end], &[], "2027-03", "sim").unwrap();
            assert!(transport.settlements.is_empty());
            assert_eq!(
                transport.scope,
                (end > 1).then(|| BillingScope {
                    system: "SYS-A".into(),
                    meter_plan: hash(b"plan"),
                })
            );
            let states = transport.fuel;
            assert_eq!(states.len(), end);
            match (end, states.last().unwrap()) {
                (1, FuelState::Unapproved) | (3 | 4, FuelState::Withdrawn) => {}
                (2 | 5, FuelState::Priced(rows)) => {
                    assert_eq!(rows["sys_clock"].signed_cents, 0);
                    assert_eq!(
                        rows["sys_clock"].closing_dth,
                        Rational::from_integer(130200)
                    );
                }
                _ => panic!("wrong approval history at cut {end}"),
            }
        }
        // A reinstated price can stand alone, but cannot silently switch
        // the original close across a withdrawal and a ledger-only carry.
        let rebound = String::from_utf8(encode_sorted(&priced).unwrap())
            .unwrap()
            .replace(
                &hash(b"original close").to_hex(),
                &hash(b"other close").to_hex(),
            );
        let rebound = cut(
            Some(&parse(rebound.as_bytes()).unwrap()),
            r#"{"sys_clock":"0"}"#,
        );
        assert_ne!(rebound, zero);
        verify_transport(std::slice::from_ref(&rebound), &[], "2027-03", "sim").unwrap();
        let mut switched = history;
        switched[4] = rebound;
        assert_eq!(
            verify_transport(&switched, &[], "2027-03", "sim"),
            Err(TRANSPORT)
        );
        // A missing preparation may return, as above. A recorded meter
        // adoption cannot vanish, even across ledger-only carries.
        let mut share = fuel_share("sa_A", "sys_clock", "a", "130200");
        let V::Object(fields) = &mut share else {
            panic!()
        };
        fields.iter_mut().find(|(k, _)| k == "adoptions").unwrap().1 =
            V::Array(vec![V::Object(vec![
                ("ppa_ref".into(), V::string("ppa_a")),
                ("source_vintage".into(), V::string("march_2")),
                ("receipt".into(), V::string(hash(b"adopted").to_hex())),
            ])]);
        let revised = fuel_input(&["sys_clock"], vec![share]);
        let mut revised_history = vec![zero.clone(), cut(Some(&revised), r#""withdrawn""#)];
        for _ in 0..=8 {
            let accepted = verify_transport(&revised_history, &[], "2027-03", "sim").unwrap();
            assert_eq!(accepted.fuel.last(), Some(&FuelState::Withdrawn));
            revised_history.push(zero.clone());
            assert_eq!(
                verify_transport(&revised_history, &[], "2027-03", "sim"),
                Err(TRANSPORT)
            );
            *revised_history.last_mut().unwrap() = carried.clone();
        }
        // A new cash status or a repeated price digest cannot retire the gas.
        for source in [&priced, &stale] {
            let mut altered = source.clone();
            let V::Object(fields) = &mut altered else {
                panic!()
            };
            fields.iter_mut().find(|(k, _)| k == "eligible").unwrap().1 = V::Bool(true);
            let bad = [zero.clone(), cut(Some(&altered), r#""withdrawn""#)];
            assert_eq!(
                verify_transport(&bad, &[], "2027-03", "sim"),
                Err(TRANSPORT)
            );
        }
        for bad in [
            [preview.clone(), withdraw.clone()],
            [zero.clone(), preview.clone()],
            [zero.clone(), carried],
            [zero.clone(), cut(Some(&priced), r#""withdrawn""#)],
            [withdraw, zero],
            [preview.clone(), cut(Some(&priced), r#""unapproved""#)],
            [preview.clone(), cut(None, r#"{"sys_clock":"0"}"#)],
            [preview.clone(), cut(Some(&priced), r#"{"sys_clock":"1"}"#)],
            [preview, cut(Some(&priced), r#"{"sys_clock":"00"}"#)],
        ] {
            assert_eq!(
                verify_transport(&bad, &[], "2027-03", "sim"),
                Err(TRANSPORT)
            );
        }
    }

    #[test]
    fn agreement_splits_are_exact_unsigned_cents() {
        for n in 0..=100 {
            let row = format!(
                r#"{{"cents":"100","agreements":{{"a":"{n}","b":"{}"}}}}"#,
                100 - n
            );
            let value = parse(row.as_bytes()).unwrap();
            assert_eq!(revenue(&value).unwrap().0, 100);
        }
        for bad in [
            r#"{"cents":"100","agreements":{"a":"99"}}"#,
            r#"{"cents":"0","agreements":{}}"#,
            r#"{"cents":"1","agreements":{"a":"-1","b":"2"}}"#,
            r#"{"cents":"1","agreements":{"a":"01"}}"#,
            r#"{"cents":"0","agreements":{"a":"170141183460469231731687303715884105727","b":"1"}}"#,
        ] {
            assert_eq!(revenue(&parse(bad.as_bytes()).unwrap()), Err(TRANSPORT));
        }
    }

    #[test]
    fn agreement_allocation_is_bound_even_when_the_total_is_unchanged() {
        let original = br#"{"agreements":{"a":"400","b":"600"},"cents":"1000"}"#;
        let key = "synthetic-manifest-test";
        let tag = sign_manifest(original, key).unwrap();
        // Independent b3sum vector using the length-prefixed preparer and digest.
        assert_eq!(
            tag,
            "blake3-mac-v1:f9644585d852aaa5b9f233d5d2331f18dc6937e14765752122baa6bdb1ec0af6"
        );
        for a in 395..=405 {
            let raw = format!(
                r#"{{"manifest_mac":"{tag}","cents":"1000","agreements":{{"b":"{}","a":"{a}"}}}}"#,
                1000 - a
            );
            let parsed = parse(raw.as_bytes()).unwrap();
            assert!(verify_manifest(parsed.clone(), "other-signer").is_err());
            assert_eq!(verify_manifest(parsed, key).is_ok(), a == 400);
        }
        assert!(verify_manifest(parse(original).unwrap(), key).is_err());
    }
}
