//! Reconcile the signed bill input with both the cash receipts and the
//! journal split. Two agreements can trade firm for usage without changing
//! either journal total or either agreement's total collection.
use super::{
    BTreeMap, BTreeSet, Checked, Digest, PostEntry, Rational, Side, TRANSPORT, V, cents,
    encode_sorted, exact, field, hash,
};

#[derive(Debug, Eq, PartialEq)]
pub struct VerifiedSettlement {
    pub approval: String,
    pub recorded: String,
    pub workpaper: String,
    pub workpaper_digest: Digest,
    pub billing_input: Digest,
    pub system: String,
    pub meter_plan: Digest,
    /// A zero component has no live key at this approval.
    pub firm_key: Option<String>,
    pub usage_key: Option<String>,
    /// One physical close per boundary, shared by all its agreements.
    pub meter_closes: BTreeMap<String, VerifiedMeterClose>,
    pub agreements: BTreeMap<String, AgreementSettlement>,
    pub refund: super::RefundState,
}

/// The bill uses the original close. A later statement or a correction to
/// the current tickets can change the physical state without changing cash.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerifiedMeterClose {
    pub billing_close_root: Digest,
    pub close_root: Digest,
    pub close_seq: u64,
    pub close_vintage: u32,
    pub close_policy: String,
    pub correction_deadline: fpline_time::CivilDate,
    pub closed_tickets: Digest,
    pub current_tickets: Digest,
    pub residual_dth: Rational,
    pub balanced_current_close: bool,
    ordered: bool,
    qualified: bool,
}

#[derive(Debug, Eq, PartialEq)]
pub struct AgreementSettlement {
    pub boundary: String,
    pub firm_cents: i128,
    pub usage_cents: i128,
    /// Original bill followed by each signed change, including zero changes.
    pub bills: Vec<Bill>,
    pub collections: BTreeMap<String, i128>,
}

#[derive(Debug, Eq, PartialEq)]
pub struct Bill {
    pub reference: String,
    pub cas_root: Digest,
    pub delta_cents: i128,
    pub adoption: Option<Adoption>,
}

#[derive(Debug, Eq, PartialEq)]
pub struct Adoption {
    pub ppa_ref: String,
    pub source_vintage: String,
    pub receipt: Digest,
}

impl Adoption {
    fn read(change: &V) -> Checked<Self> {
        Ok(Self {
            ppa_ref: field(change, "ppa_ref")?.into(),
            source_vintage: field(change, "source_vintage")?.into(),
            receipt: digest(change, "receipt")?,
        })
    }
}

// The producer derives the reference from the prepared bill (including
// the agreement and predecessor) and the CAS root from the stored record.
// Both identities must survive a later reissue of the same dollar amount.
fn check_bill_identity<'a>(
    history: impl Iterator<Item = (&'a String, &'a AgreementSettlement)>,
) -> Checked<()> {
    let mut references = BTreeMap::new();
    let mut roots = BTreeMap::new();
    let mut splits = BTreeMap::new();
    for (id, paid) in history {
        let mut previous = None;
        for bill in &paid.bills {
            let identity = (id, previous, bill);
            if references
                .insert(&bill.reference, identity)
                .is_some_and(|old| old != identity)
                || roots
                    .insert(bill.cas_root, &bill.reference)
                    .is_some_and(|old| old != &bill.reference)
            {
                return Err(TRANSPORT);
            }
            previous = Some(bill.cas_root);
        }
        // The final bill also pins the cumulative split. Equal gross
        // revenue does not permit moving cents between firm and usage.
        let split = (paid.firm_cents, paid.usage_cents);
        if splits
            .insert(previous.ok_or(TRANSPORT)?, split)
            .is_some_and(|old| old != split)
        {
            return Err(TRANSPORT);
        }
    }
    Ok(())
}

pub(super) fn verify_bill_history(settlements: &[VerifiedSettlement]) -> Checked<()> {
    check_bill_identity(settlements.iter().flat_map(|s| &s.agreements))
}

pub(super) fn check_posting(entry: &PostEntry, gross: i128) -> Checked<()> {
    if gross <= 0 || entry.lines.len() != 2 {
        return Err(TRANSPORT);
    }
    for (side, account) in [(Side::Debit, "131"), (Side::Credit, "489.2")] {
        let line = entry
            .lines
            .iter()
            .find(|l| l.side == side)
            .ok_or(TRANSPORT)?;
        let citation = format!("18 CFR Part 201 Account {account}");
        if line.account != account
            || line.amount.minor() != gross
            || !line.dimensions.is_empty()
            || line.ecfr_citation.as_deref() != Some(citation.as_str())
        {
            return Err(TRANSPORT);
        }
    }
    Ok(())
}

fn digest(row: &V, key: &str) -> Checked<Digest> {
    Digest::parse_hex(field(row, key)?).map_err(|_| TRANSPORT)
}

// The twenty-item outbox inventory limit does not apply to individual
// payments or meter corrections within a single posting.
fn list<'a>(row: &'a V, key: &str) -> Checked<&'a [V]> {
    match row.get(key) {
        Some(V::Array(items)) => Ok(items),
        _ => Err(TRANSPORT),
    }
}

fn bills(row: &V, total: i128) -> Checked<Vec<Bill>> {
    let chain = list(row, "bills")?;
    let changes = list(row, "adoptions")?;
    if chain.len().checked_sub(1) != Some(changes.len()) {
        return Err(TRANSPORT);
    }
    let mut refs = BTreeSet::new();
    let mut roots = BTreeSet::new();
    let mut adopted = BTreeSet::new();
    let mut sum = 0_i128;
    let mut bills = Vec::with_capacity(chain.len());
    for (i, bill) in chain.iter().enumerate() {
        let reference = field(bill, "reference")?;
        let cas_root = digest(bill, "cas_root")?;
        let raw = field(bill, "delta_cents")?;
        let delta_cents = raw.parse::<i128>().map_err(|_| TRANSPORT)?;
        if delta_cents.to_string() != raw || !refs.insert(reference) || !roots.insert(cas_root) {
            return Err(TRANSPORT);
        }
        let adoption = if i == 0 {
            if bill.get("ppa_ref").is_some() {
                return Err(TRANSPORT);
            }
            None
        } else {
            let change = Adoption::read(&changes[i - 1])?;
            let ppa_ref = field(bill, "ppa_ref")?;
            if ppa_ref != change.ppa_ref || !adopted.insert(ppa_ref) {
                return Err(TRANSPORT);
            }
            Some(change)
        };
        sum = sum.checked_add(delta_cents).ok_or(TRANSPORT)?;
        bills.push(Bill {
            reference: reference.into(),
            cas_root,
            delta_cents,
            adoption,
        });
    }
    if sum != total {
        return Err(TRANSPORT);
    }
    Ok(bills)
}

fn agreement(row: &V, firm: i128, usage: i128) -> Checked<AgreementSettlement> {
    let cumulative = row.get("cumulative").ok_or(TRANSPORT)?;
    let total = firm.checked_add(usage).ok_or(TRANSPORT)?;
    if field(row, "state")? != "prepared" || total <= 0 {
        return Err(TRANSPORT);
    }
    for (key, expected) in [
        ("reservation_cents", firm),
        ("usage_cents", usage),
        ("revenue_cents", total),
        ("overrun_cents", 0),
        ("surcharge_cents", 0),
        ("cash_fuel_cents", 0),
        ("release_cents", 0),
        ("service_cents", 0),
    ] {
        if cents(cumulative.get(key).ok_or(TRANSPORT)?)? != expected {
            return Err(TRANSPORT);
        }
    }
    Ok(AgreementSettlement {
        boundary: field(row, "boundary")?.into(),
        firm_cents: firm,
        usage_cents: usage,
        bills: bills(row, total)?,
        collections: BTreeMap::new(),
    })
}

type Receipts = BTreeMap<String, (String, i128)>;

fn collect(
    rows: &[V],
    agreements: &mut BTreeMap<String, AgreementSettlement>,
    seen: &mut Receipts,
) -> Checked<()> {
    let mut current = BTreeSet::new();
    for row in rows {
        let id = field(row, "agreement")?;
        let receipt = field(row, "receipt")?;
        let amount = cents(row.get("amount_cents").ok_or(TRANSPORT)?)?;
        let paid = agreements.get_mut(id).ok_or(TRANSPORT)?;
        if amount == 0
            || !current.insert(receipt)
            || seen
                .get(receipt)
                .is_some_and(|(owner, n)| owner != id || *n != amount)
        {
            return Err(TRANSPORT);
        }
        seen.insert(receipt.into(), (id.into(), amount));
        paid.collections.insert(receipt.into(), amount);
    }
    for paid in agreements.values() {
        let cash = paid
            .collections
            .values()
            .try_fold(0_i128, |a, b| a.checked_add(*b))
            .ok_or(TRANSPORT)?;
        if Some(cash) != paid.firm_cents.checked_add(paid.usage_cents) {
            return Err(TRANSPORT);
        }
    }
    Ok(())
}

pub(super) struct Billing<'a> {
    pub(super) source: &'a V,
    pub(super) system: &'a str,
    pub(super) meter_plan: Digest,
    pub(super) meter_closes: BTreeMap<String, VerifiedMeterClose>,
    input: Digest,
}

impl VerifiedMeterClose {
    fn read(row: &V, qualified: bool) -> Checked<Self> {
        // A boundary close is transport evidence. A missing field is an
        // inconsistent transport approval, like a malformed one, and never
        // the generic month-field error.
        let text = |key| field(row, key).map_err(|_| TRANSPORT);
        let count = |key| {
            let Some(V::Number(raw)) = row.get(key) else {
                return Err(TRANSPORT);
            };
            raw.parse::<u64>()
                .ok()
                .filter(|n| n.to_string() == raw.as_str())
                .ok_or(TRANSPORT)
        };
        let pin = |key| super::approval_pin(text(key)?).map_err(|_| TRANSPORT);
        let Some(V::Bool(ordered)) = row.get("ordered_closes") else {
            return Err(TRANSPORT);
        };
        let closed_tickets = pin("closed_tickets")?;
        let current_tickets = pin("current_tickets")?;
        let residual_dth = exact(row, "residual_dth").map_err(|_| TRANSPORT)?;
        let balanced =
            qualified && closed_tickets == current_tickets && residual_dth == Rational::ZERO;
        let close_seq = count("close_seq")?;
        if close_seq == 0
            || (qualified && !*ordered)
            || text("settlement_status")? != "provisional"
            || row.get("balanced_current_close") != Some(&V::Bool(balanced))
        {
            return Err(TRANSPORT);
        }
        Ok(Self {
            billing_close_root: pin("billing_close_root")?,
            close_root: pin("close_root")?,
            close_seq,
            close_vintage: count("close_vintage")?.try_into().map_err(|_| TRANSPORT)?,
            close_policy: text("close_policy")?.into(),
            correction_deadline: crate::parse_civil_date_strict(text("correction_deadline")?)
                .map_err(|_| TRANSPORT)?,
            closed_tickets,
            current_tickets,
            residual_dth,
            balanced_current_close: balanced,
            ordered: *ordered,
            qualified,
        })
    }

    fn follows(&self, prior: &Self) -> bool {
        if self.billing_close_root != prior.billing_close_root
            || self.close_seq < prior.close_seq
            || (self.current_tickets == prior.current_tickets
                && self.residual_dth != prior.residual_dth)
        {
            return false;
        }
        // A ticket can be corrected before a new close is published. Only
        // the current observation may change at an unchanged close sequence.
        if self.close_seq == prior.close_seq {
            return self.close_root == prior.close_root
                && self.closed_tickets == prior.closed_tickets
                && self.close_vintage == prior.close_vintage
                && self.close_policy == prior.close_policy
                && self.correction_deadline == prior.correction_deadline
                && self.qualified == prior.qualified
                && self.ordered == prior.ordered;
        }
        self.close_root != prior.close_root
            && self.close_root != self.billing_close_root
            && (!self.ordered
                || (prior.ordered
                    && self.close_vintage > prior.close_vintage
                    && self.close_policy == prior.close_policy))
    }
}

/// Keep one history per physical boundary, including cuts without payment.
/// A ticket digest covers its vintage and claim. Even a correction back to
/// the original quantity must have a new identity.
#[derive(Default)]
pub(super) struct MeterHistory {
    last: Option<VerifiedMeterClose>,
    statements: BTreeSet<Digest>,
    tickets: BTreeSet<Digest>,
}

impl MeterHistory {
    pub(super) fn record(&mut self, close: VerifiedMeterClose) -> Checked<()> {
        let prior = self.last.as_ref();
        if prior.is_some_and(|old| !close.follows(old)) {
            return Err(TRANSPORT);
        }
        let new_statement = prior.is_none_or(|old| old.close_seq != close.close_seq);
        if new_statement && !self.statements.insert(close.close_root) {
            return Err(TRANSPORT);
        }
        // Only a new statement samples tickets again. A carried statement
        // still points at the old observation, even after a correction.
        let mut current = prior.map(|old| old.current_tickets);
        for pin in new_statement
            .then_some(close.closed_tickets)
            .into_iter()
            .chain([close.current_tickets])
        {
            if current != Some(pin) && !self.tickets.insert(pin) {
                return Err(TRANSPORT);
            }
            current = Some(pin);
        }
        self.last = Some(close);
        Ok(())
    }
}

// Replay the boundary coverage and status rules from transport_boundary.
// Paid revenue can have newer tickets than the close. Fuel and provisions
// independently require a balanced current close.
fn meter_closes(source: &V) -> Checked<BTreeMap<String, VerifiedMeterClose>> {
    let Some(V::Object(boundaries)) = source.get("boundaries") else {
        return Err(TRANSPORT);
    };
    let mut states = BTreeMap::new();
    let mut eligible = true;
    for share in list(source, "agreements")? {
        let boundary = field(share, "boundary")?;
        let state = field(share, "state")?;
        let qualified = match state {
            "prepared" | "missing_bill" | "missing_adjustment" | "missing_true_up"
            | "unsupported_lines" => true,
            "unqualified_close" => false,
            _ => return Err(TRANSPORT),
        };
        eligible &= state == "prepared";
        if states
            .insert(boundary, qualified)
            .is_some_and(|old| old != qualified)
        {
            return Err(TRANSPORT);
        }
    }
    if states.is_empty()
        || states.len() != boundaries.len()
        || source.get("eligible") != Some(&V::Bool(eligible))
    {
        return Err(TRANSPORT);
    }
    let mut closes = BTreeMap::new();
    for (id, row) in boundaries {
        let qualified = states.remove(id.as_str()).ok_or(TRANSPORT)?;
        closes.insert(id.clone(), VerifiedMeterClose::read(row, qualified)?);
    }
    Ok(closes)
}

// Replay transport_boundary's balance rule. The previous price established
// that its close was qualified and its tickets had zero residual.
fn changed_close(original: &V, close: &V, unqualified: bool) -> Checked<bool> {
    let Some(V::Bool(ordered)) = close.get("ordered_closes") else {
        return Err(TRANSPORT);
    };
    let previous = digest(original, "closed_tickets")?;
    let closed = digest(close, "closed_tickets")?;
    let current = digest(close, "current_tickets")?;
    let residual = exact(close, "residual_dth")?;
    let balanced = !unqualified && current == closed && residual == Rational::ZERO;
    if digest(original, "billing_close_root")? != digest(close, "billing_close_root")?
        || (!ordered && !unqualified)
        || (current == previous && residual != Rational::ZERO)
        || (digest(original, "close_root")? == digest(close, "close_root")?
            && (closed != previous || unqualified))
        || close.get("balanced_current_close") != Some(&V::Bool(balanced))
    {
        return Err(TRANSPORT);
    }
    Ok(!balanced || closed != previous)
}

impl<'a> Billing<'a> {
    // Each meter snapshot is a prefix of the same ledger, even when a
    // withdrawal predates the first paid bill. Compare by agreement, since
    // two agreements can legitimately share one physical correction.
    pub(super) fn coverage(
        &self,
        history: &mut BTreeMap<&'a str, Vec<Adoption>>,
    ) -> Checked<BTreeMap<&'a str, &'a str>> {
        let mut by_agreement = BTreeMap::new();
        let mut shared = BTreeMap::new();
        for row in list(self.source, "agreements")? {
            let id = field(row, "agreement")?;
            if by_agreement.insert(id, field(row, "boundary")?).is_some() {
                return Err(TRANSPORT);
            }
            let prior = history.entry(id).or_default();
            let changes = list(row, "adoptions")?;
            if changes.len() < prior.len() {
                return Err(TRANSPORT);
            }
            let mut refs = BTreeSet::new();
            for (i, change) in changes.iter().enumerate() {
                let reference = field(change, "ppa_ref")?;
                if !refs.insert(reference) {
                    return Err(TRANSPORT);
                }
                let observed = Adoption::read(change)?;
                // The same physical event may serve several shares. Its
                // vintage and receipt must agree even on the first cut.
                let event = (field(change, "source_vintage")?, observed.receipt);
                if shared
                    .insert(reference, event)
                    .is_some_and(|old| old != event)
                {
                    return Err(TRANSPORT);
                }
                match prior.get(i) {
                    Some(old) if old != &observed => return Err(TRANSPORT),
                    Some(_) => {}
                    None => prior.push(observed),
                }
            }
        }
        Ok(by_agreement)
    }

    // The earlier price already established one original true-up per boundary.
    // A different bill or collection alone cannot invalidate that price.
    pub(super) fn verify_withdrawal(&self, priced: &V) -> Checked<()> {
        let Some(V::Object(before)) = priced.get("boundaries") else {
            return Err(TRANSPORT);
        };
        let Some(V::Object(now)) = self.source.get("boundaries") else {
            return Err(TRANSPORT);
        };
        if before.len() != now.len() {
            return Err(TRANSPORT);
        }
        let mut superseded = false;
        let mut originals = BTreeMap::new();
        for row in list(priced, "agreements")? {
            originals.insert(
                field(row, "boundary")?,
                row.get("true_up").ok_or(TRANSPORT)?,
            );
        }
        let mut events = BTreeMap::new();
        for row in list(self.source, "agreements")? {
            let boundary = field(row, "boundary")?;
            let original = originals.get(boundary).ok_or(TRANSPORT)?;
            let event = row.get("true_up");
            let state = field(row, "state")?;
            let observation = (event, state == "unqualified_close");
            if events
                .insert(boundary, observation)
                .is_some_and(|old| old != observation)
            {
                return Err(TRANSPORT);
            }
            // coverage checked every receipt and its agreement's history.
            superseded |= !list(row, "adoptions")?.is_empty();
            if let Some(event) = event {
                if state == "missing_true_up"
                    || field(event, "basis")? != "original_close"
                    || event.get("filed") != Some(&V::Bool(false))
                    || field(event, "tracker")? != field(original, "tracker")?
                    || field(event, "clause")? != field(original, "clause")?
                    || exact(event, "closing_dth")? != exact(original, "closing_dth")?
                {
                    return Err(TRANSPORT);
                }
                digest(event, "cas_root")?;
            } else {
                if !matches!(state, "missing_true_up" | "unqualified_close")
                    || self.source.get("eligible") != Some(&V::Bool(false))
                {
                    return Err(TRANSPORT);
                }
                superseded = true;
            }
        }
        for (id, close) in now {
            let original = priced
                .get("boundaries")
                .and_then(|b| b.get(id))
                .ok_or(TRANSPORT)?;
            let &(_, unqualified) = events.get(id.as_str()).ok_or(TRANSPORT)?;
            superseded |= changed_close(original, close, unqualified)?;
        }
        superseded.then_some(()).ok_or(TRANSPORT)
    }
}

// A price and its withdrawal can both precede collection. Each decision
// has exactly one source, checked against its own physical input digest.
pub(super) fn billing<'a>(vintage: &'a V, world: &str, period: &str) -> Checked<Billing<'a>> {
    let pin = vintage.get("billing").ok_or(TRANSPORT)?;
    let source = match (
        vintage.get("settlement_inputs"),
        vintage.get("tracker_billing"),
        vintage.get("withdrawal_billing"),
    ) {
        (Some(inputs), None, None) => inputs.get("billing").ok_or(TRANSPORT)?,
        (None, Some(source), None) | (None, None, Some(source)) => source,
        _ => return Err(TRANSPORT),
    };
    let input = hash(&encode_sorted(source).map_err(|_| TRANSPORT)?);
    let system = field(pin, "system")?;
    let meter_plan = digest(pin, "meter_plan")?;
    if input != digest(pin, "input")?
        || field(source, "world")? != world
        || field(source, "production_month")?.strip_prefix("PM") != Some(period)
        || field(source, "system")? != system
        || digest(source, "meter_plan_digest")? != meter_plan
    {
        return Err(TRANSPORT);
    }
    Ok(Billing {
        source,
        system,
        meter_plan,
        meter_closes: meter_closes(source)?,
        input,
    })
}

pub(super) fn verify(
    vintage: &V,
    billing: &Billing<'_>,
    [mut firm, mut usage]: [BTreeMap<&str, i128>; 2],
    mut keys: BTreeMap<&str, String>,
    receipts: &mut Receipts,
    previous: Option<(&VerifiedSettlement, &V)>,
    refund_event: Option<&super::OutboxDocument>,
) -> Checked<VerifiedSettlement> {
    let inputs = vintage.get("settlement_inputs").ok_or(TRANSPORT)?;
    let prior = previous.map(|(paid, _)| paid);
    let Billing {
        source,
        system,
        meter_plan,
        ref meter_closes,
        input,
    } = *billing;
    if source.get("eligible") != Some(&V::Bool(true))
        || prior.is_some_and(|p| {
            p.system != system
                || p.meter_plan != meter_plan
                || p.agreements
                    .keys()
                    .map(String::as_str)
                    .ne(firm.keys().copied())
        })
    {
        return Err(TRANSPORT);
    }
    let boundaries = source.get("boundaries").ok_or(TRANSPORT)?;
    let mut agreements = BTreeMap::new();
    for row in list(source, "agreements")? {
        let id = field(row, "agreement")?;
        let paid = agreement(
            row,
            firm.remove(id).ok_or(TRANSPORT)?,
            usage.remove(id).ok_or(TRANSPORT)?,
        )?;
        if !matches!(boundaries.get(&paid.boundary), Some(V::Object(_))) {
            return Err(TRANSPORT);
        }
        if let Some(previous) = prior {
            let old = previous.agreements.get(id).ok_or(TRANSPORT)?;
            // A reissue can change preparation references while retaining
            // the same meter events. A new correction must extend the chain.
            let reissue = paid.bills.len() == old.bills.len()
                && paid
                    .bills
                    .iter()
                    .zip(&old.bills)
                    .all(|(a, b)| a.adoption == b.adoption && a.delta_cents == b.delta_cents);
            if old.boundary != paid.boundary || (!reissue && !paid.bills.starts_with(&old.bills)) {
                return Err(TRANSPORT);
            }
        }
        agreements.insert(id.into(), paid);
    }
    if !firm.is_empty() || !usage.is_empty() || agreements.is_empty() {
        return Err(TRANSPORT);
    }
    collect(list(inputs, "collections")?, &mut agreements, receipts)?;
    let refund = super::refund::verify(
        vintage,
        billing,
        &agreements,
        prior.map(|p| &p.refund),
        refund_event,
    )?;
    if let Some((old, before)) = previous
        && matches!(old.refund, super::RefundState::Accrued(_))
    {
        check_reserve_change(
            before,
            source,
            &old.agreements,
            &agreements,
            matches!(refund, super::RefundState::Accrued(_)),
        )?;
    }
    Ok(VerifiedSettlement {
        approval: field(vintage, "approval")?.into(),
        recorded: field(vintage, "recorded")?.into(),
        workpaper: field(vintage, "workpaper")?.into(),
        workpaper_digest: digest(vintage, "digest")?,
        billing_input: input,
        system: system.into(),
        meter_plan,
        firm_key: keys.remove("rev-firm"),
        usage_key: keys.remove("rev-usage"),
        meter_closes: meter_closes.clone(),
        agreements,
        refund,
    })
}

// A new anchor or a change in collections cannot invalidate a provision
// on unchanged prepared bills. Compare the physical evidence even if the
// new close is balanced again after a ticket correction.
fn check_reserve_change(
    before: &V,
    now: &V,
    prior: &BTreeMap<String, AgreementSettlement>,
    current: &BTreeMap<String, AgreementSettlement>,
    accrued: bool,
) -> Checked<()> {
    let Some(V::Object(boundaries)) = before.get("boundaries") else {
        return Err(TRANSPORT);
    };
    let Some(V::Object(latest)) = now.get("boundaries") else {
        return Err(TRANSPORT);
    };
    if boundaries.len() != latest.len() {
        return Err(TRANSPORT);
    }
    let mut revised = false;
    for (id, close) in boundaries {
        let next = now
            .get("boundaries")
            .and_then(|v| v.get(id))
            .ok_or(TRANSPORT)?;
        revised |= changed_close(close, next, false)?;
    }
    let same_bills = prior
        .iter()
        .all(|(id, old)| current.get(id).is_some_and(|row| row.bills == old.bills));
    if (accrued && revised) || (!accrued && !revised && same_bills) {
        return Err(TRANSPORT);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::month::parse;

    fn paid_close() -> V {
        let pin = |s: &str| V::string(hash(s.as_bytes()).to_hex());
        V::Object(vec![
            ("billing_close_root".into(), pin("original")),
            ("close_root".into(), pin("original")),
            ("close_seq".into(), V::unsigned(42)),
            ("close_vintage".into(), V::unsigned(0)),
            ("close_policy".into(), V::string("pol_close")),
            ("correction_deadline".into(), V::string("2027-09-30")),
            ("settlement_status".into(), V::string("provisional")),
            ("closed_tickets".into(), pin("tickets")),
            ("current_tickets".into(), pin("tickets")),
            ("residual_dth".into(), V::string("0")),
            ("ordered_closes".into(), V::Bool(true)),
            ("balanced_current_close".into(), V::Bool(true)),
        ])
    }

    fn replace(row: &mut V, field: &str, value: V) {
        let V::Object(fields) = row else { panic!() };
        let prior = &mut fields.iter_mut().find(|(key, _)| key == field).unwrap().1;
        *prior = value;
    }

    #[test]
    fn one_paid_close_per_boundary_even_without_a_fuel_price_or_reserve() {
        let source = |shares, boundaries| {
            V::Object(vec![
                ("eligible".into(), V::Bool(true)),
                ("agreements".into(), V::Array(shares)),
                ("boundaries".into(), V::Object(boundaries)),
            ])
        };
        let share = |id: &str, boundary: &str| {
            V::Object(vec![
                ("agreement".into(), V::string(id)),
                ("boundary".into(), V::string(boundary)),
                ("state".into(), V::string("prepared")),
            ])
        };
        let shares = vec![share("a", "east"), share("b", "east")];
        let east = ("east".into(), paid_close());
        let west = ("west".into(), paid_close());
        let accepted = meter_closes(&source(shares.clone(), vec![east.clone()])).unwrap();
        assert_eq!(accepted.len(), 1);
        assert_eq!(accepted["east"].close_seq, 42);
        assert_eq!(accepted["east"].closed_tickets, hash(b"tickets"));
        for boundaries in [
            vec![],
            vec![("east".into(), V::Object(vec![]))],
            vec![west.clone()],
            vec![east.clone(), west],
        ] {
            assert_eq!(
                meter_closes(&source(shares.clone(), boundaries)),
                Err(TRANSPORT)
            );
        }
        let V::Object(fields) = paid_close() else {
            panic!()
        };
        for i in 0..fields.len() {
            let mut incomplete = fields.clone();
            let (missing, _) = incomplete.remove(i);
            assert_eq!(
                meter_closes(&source(
                    shares.clone(),
                    vec![("east".into(), V::Object(incomplete))]
                )),
                Err(TRANSPORT),
                "{missing}"
            );
        }
        for (key, value) in [
            ("ordered_closes", V::Bool(false)),
            ("settlement_status", V::string("final")),
            ("close_seq", V::unsigned(0)),
            ("close_seq", V::string("42")),
            ("close_vintage", V::unsigned(1_u64 << 32)),
            ("correction_deadline", V::string("2027-09-31")),
            ("close_root", V::string("0".repeat(64))),
            ("billing_close_root", V::string("bad")),
        ] {
            let mut row = paid_close();
            replace(&mut row, key, value);
            assert_eq!(
                VerifiedMeterClose::read(&row, true),
                Err(TRANSPORT),
                "{key}"
            );
        }
    }

    #[test]
    fn tickets_may_change_before_the_next_close_but_the_statement_is_immutable() {
        let first = VerifiedMeterClose::read(&paid_close(), true).unwrap();
        for changed in [false, true] {
            for residual in ["-1/2", "0", "1/2"] {
                for claimed in [false, true] {
                    let mut row = paid_close();
                    if changed {
                        replace(
                            &mut row,
                            "current_tickets",
                            V::string(hash(b"later").to_hex()),
                        );
                    }
                    replace(&mut row, "residual_dth", V::string(residual));
                    replace(&mut row, "balanced_current_close", V::Bool(claimed));
                    let accepted =
                        VerifiedMeterClose::read(&row, true).is_ok_and(|now| now.follows(&first));
                    assert_eq!(
                        accepted,
                        if changed {
                            !claimed
                        } else {
                            residual == "0" && claimed
                        }
                    );
                }
            }
        }
        for seq in [41, 42, 43] {
            for vintage in [0, 1, 2] {
                for same_root in [false, true] {
                    let mut next = first.clone();
                    next.close_seq = seq;
                    next.close_vintage = vintage;
                    if !same_root {
                        next.close_root = hash(b"later");
                    }
                    assert_eq!(
                        next.follows(&first),
                        (seq == 42 && vintage == 0 && same_root)
                            || (seq == 43 && vintage > 0 && !same_root)
                    );
                    next.billing_close_root = hash(b"other original");
                    assert!(!next.follows(&first));
                }
            }
        }
    }

    #[test]
    fn a_carried_close_can_catch_up_but_never_resurrect_a_superseded_ticket_or_statement() {
        let first = VerifiedMeterClose::read(&paid_close(), true).unwrap();
        let mut corrected = first.clone();
        corrected.current_tickets = hash(b"correction");
        corrected.balanced_current_close = false;
        let mut history = MeterHistory::default();
        history.record(first.clone()).unwrap();
        history.record(corrected.clone()).unwrap();
        history.record(corrected.clone()).unwrap();
        assert_eq!(history.record(first.clone()), Err(TRANSPORT));

        let mut closed = corrected.clone();
        closed.close_seq += 1;
        closed.close_vintage += 1;
        closed.close_root = hash(b"second");
        closed.closed_tickets = corrected.current_tickets;
        closed.balanced_current_close = true;
        history.record(closed.clone()).unwrap();
        let mut next = closed.clone();
        next.close_seq += 1;
        next.close_vintage += 1;
        next.close_root = hash(b"third");
        history.record(next.clone()).unwrap();
        next.close_seq += 1;
        next.close_vintage += 1;
        next.close_root = closed.close_root;
        assert_eq!(history.record(next.clone()), Err(TRANSPORT));
        next.close_root = hash(b"fourth");
        next.closed_tickets = first.closed_tickets;
        next.current_tickets = first.current_tickets;
        assert_eq!(history.record(next), Err(TRANSPORT));
    }

    #[test]
    fn adoption_prefix_is_per_agreement_and_survives_reordering() {
        let change = |name: &str, vintage: &str, receipt: &[u8]| {
            V::Object(vec![
                ("ppa_ref".into(), V::string(name)),
                ("source_vintage".into(), V::string(vintage)),
                ("receipt".into(), V::string(hash(receipt).to_hex())),
            ])
        };
        let first = change("one", "v1", b"one");
        let second = change("two", "v2", b"two");
        let share = |id: &str, corrections| {
            V::Object(vec![
                ("agreement".into(), V::string(id)),
                ("boundary".into(), V::string("east")),
                ("adoptions".into(), V::Array(corrections)),
            ])
        };
        let source = |rows| V::Object(vec![("agreements".into(), V::Array(rows))]);
        let original = source(vec![share("a", vec![first.clone()]), share("b", vec![])]);
        let check = |a: Vec<V>| -> Checked<usize> {
            let next = source(vec![share("b", vec![first.clone()]), share("a", a)]);
            let mut history = BTreeMap::new();
            for input in [&original, &next] {
                Billing {
                    source: input,
                    system: "SYS-A",
                    meter_plan: hash(b"plan"),
                    meter_closes: BTreeMap::new(),
                    input: hash(&encode_sorted(input).unwrap()),
                }
                .coverage(&mut history)?;
            }
            Ok(history["a"].len())
        };
        assert_eq!(check(vec![first.clone()]), Ok(1));
        assert_eq!(check(vec![first.clone(), second.clone()]), Ok(2));
        // Neither agreement has history on its first cut. Cross-check the
        // shared event independently of the per-agreement prefix check.
        for other in [
            change("one", "v2", b"one"),
            change("one", "v1", b"different"),
        ] {
            let split = source(vec![
                share("a", vec![first.clone()]),
                share("b", vec![other]),
            ]);
            let cut = Billing {
                source: &split,
                system: "SYS-A",
                meter_plan: hash(b"plan"),
                meter_closes: BTreeMap::new(),
                input: hash(&encode_sorted(&split).unwrap()),
            };
            assert_eq!(cut.coverage(&mut BTreeMap::new()), Err(TRANSPORT));
        }
        for bad in [
            vec![],
            vec![second, first.clone()],
            vec![first.clone(), first.clone()],
            vec![change("other", "v1", b"one")],
            vec![change("one", "v3", b"one")],
            vec![change("one", "v1", b"changed")],
        ] {
            assert_eq!(check(bad), Err(TRANSPORT));
        }
    }

    #[test]
    fn withdrawal_replays_the_close_instead_of_trusting_a_balance_flag() {
        let close = |root: &str, closed: &str, current: &str, residual: &str, balanced| {
            let pin = |s: &str| V::string(hash(s.as_bytes()).to_hex());
            V::Object(vec![
                ("billing_close_root".into(), pin("first")),
                ("close_root".into(), pin(root)),
                ("closed_tickets".into(), pin(closed)),
                ("current_tickets".into(), pin(current)),
                ("residual_dth".into(), V::string(residual)),
                ("ordered_closes".into(), V::Bool(true)),
                ("balanced_current_close".into(), V::Bool(balanced)),
            ])
        };
        let first = close("first", "a", "a", "0", true);
        let snapshot = |row| {
            V::Object(vec![(
                "boundaries".into(),
                V::Object(vec![("east".into(), row)]),
            )])
        };
        let mut base = prepared_agreement();
        base.bills.truncate(1);
        base.firm_cents += 10;
        let paid = BTreeMap::from([("a".into(), base)]);
        let original = snapshot(first.clone());
        // Price-only reapprovals and fresh closes over the same tickets
        // retain the reserve. A revised measurement retires it even when
        // the replacement tickets balance to zero.
        for (next, retained) in [
            (first.clone(), true),
            (close("second", "a", "a", "0", true), true),
            (close("second", "b", "b", "0", true), false),
            (close("first", "a", "b", "1/2", false), false),
        ] {
            let now = snapshot(next);
            for accrue in [false, true] {
                assert_eq!(
                    check_reserve_change(&original, &now, &paid, &paid, accrue),
                    if retained == accrue {
                        Ok(())
                    } else {
                        Err(TRANSPORT)
                    },
                );
            }
        }
        let check = |candidate: V| changed_close(&first, &candidate, false);
        assert_eq!(check(first.clone()), Ok(false));
        assert_eq!(check(close("second", "a", "a", "0", true)), Ok(false));
        assert_eq!(check(close("first", "a", "b", "1/2", false)), Ok(true));
        assert_eq!(check(close("second", "b", "b", "0", true)), Ok(true));
        let unqualified = close("second", "a", "a", "0", false);
        assert_eq!(changed_close(&first, &unqualified, true), Ok(true));
        for bad in [
            unqualified,
            close("first", "a", "a", "0", false),
            close("first", "a", "a", "1/2", false),
            close("first", "a", "b", "0", true),
            close("first", "b", "b", "0", true),
        ] {
            assert_eq!(check(bad), Err(TRANSPORT));
        }
    }

    fn prepared() -> String {
        format!(
            r#"{{
            "agreement":"a","boundary":"east","state":"prepared",
            "bills":[
                {{"reference":"bill","cas_root":"{}","delta_cents":"110"}},
                {{"reference":"change","cas_root":"{}","delta_cents":"-10","ppa_ref":"ppa"}}
            ],
            "adoptions":[{{"ppa_ref":"ppa","source_vintage":"march_2","receipt":"{}"}}],
            "cumulative":{{"reservation_cents":"60","usage_cents":"40","revenue_cents":"100",
                "overrun_cents":"0","surcharge_cents":"0","cash_fuel_cents":"0",
                "release_cents":"0","service_cents":"0"}}
        }}"#,
            hash(b"original").to_hex(),
            hash(b"adjustment").to_hex(),
            hash(b"adoption").to_hex()
        )
    }

    fn prepared_agreement() -> AgreementSettlement {
        agreement(&parse(prepared().as_bytes()).unwrap(), 60, 40).unwrap()
    }

    #[test]
    fn paid_bill_identities_survive_intervening_reissues_and_equal_totals() {
        let a = String::from("a");
        let b = String::from("b");
        let original = prepared_agreement();
        let mut reissued = prepared_agreement();
        for bill in &mut reissued.bills {
            bill.reference.push_str("_new");
            bill.cas_root = hash(bill.reference.as_bytes());
        }
        let check = |id: &String, next: &AgreementSettlement| {
            check_bill_identity([(&a, &original), (&a, &reissued), (id, next)].into_iter())
        };
        assert_eq!(check(&a, &original), Ok(()));
        assert_eq!(check(&a, &reissued), Ok(()));
        assert_eq!(check(&b, &original), Err(TRANSPORT));
        for index in 0..2 {
            let mut changed = prepared_agreement();
            changed.bills[index].reference.push_str("_other");
            assert_eq!(check(&a, &changed), Err(TRANSPORT));
            let mut changed = prepared_agreement();
            changed.bills[index].cas_root = hash(b"other");
            assert_eq!(check(&a, &changed), Err(TRANSPORT));
        }
        let mut changed = prepared_agreement();
        changed.bills[0].reference.push_str("_new");
        changed.bills[0].cas_root = reissued.bills[0].cas_root;
        assert_eq!(check(&a, &changed), Err(TRANSPORT));
        for delta in -40..=40 {
            let mut changed = prepared_agreement();
            changed.firm_cents += delta;
            changed.usage_cents -= delta;
            assert_eq!(check(&a, &changed).is_ok(), delta == 0);
        }
    }

    #[test]
    fn every_redistribution_preserving_both_journal_and_collection_totals_is_detected() {
        let source = parse(prepared().as_bytes()).unwrap();
        for move_cents in -40..=40 {
            for delta in [move_cents, -move_cents] {
                let result = agreement(&source, 60 + delta, 40 - delta);
                assert_eq!(result.is_ok(), delta == 0);
            }
        }
        let paid = agreement(&source, 60, 40).unwrap();
        assert!(paid.bills[0].adoption.is_none());
        assert_eq!(
            paid.bills[1].adoption.as_ref().unwrap().receipt,
            hash(b"adoption")
        );
        for (from, to) in [
            ("-10", "-010"),
            ("-10", "-11"),
            ("110\"", "170141183460469231731687303715884105728\""),
            ("\"ppa\"", "\"other\""),
            ("\"prepared\"", "\"missing_adjustment\""),
            ("\"service_cents\":\"0\"", "\"service_cents\":\"1\""),
            ("\"change\"", "\"bill\""),
        ] {
            let bad = prepared().replacen(from, to, 1);
            assert_eq!(
                agreement(&parse(bad.as_bytes()).unwrap(), 60, 40),
                Err(TRANSPORT)
            );
        }
    }

    #[test]
    fn cash_can_repeat_between_approvals_but_cannot_change_owner_or_amount() {
        let source = parse(prepared().as_bytes()).unwrap();
        let mut seen = Receipts::new();
        let mut pay = |a: &str, b: &str, first: &str, second: &str| {
            let mut agreements = BTreeMap::from([
                ("a".into(), agreement(&source, 60, 40).unwrap()),
                ("b".into(), agreement(&source, 60, 40).unwrap()),
            ]);
            let cash = format!(
                r#"{{"cash":[
                {{"agreement":"a","receipt":"{a}","amount_cents":"{first}"}},
                {{"agreement":"a","receipt":"extra","amount_cents":"{second}"}},
                {{"agreement":"b","receipt":"{b}","amount_cents":"100"}}
            ]}}"#
            );
            let inputs = parse(cash.as_bytes()).unwrap();
            collect(list(&inputs, "cash").unwrap(), &mut agreements, &mut seen)
        };
        assert_eq!(pay("one", "two", "80", "20"), Ok(()));
        assert_eq!(pay("one", "two", "80", "20"), Ok(()));
        assert_eq!(pay("two", "one", "80", "20"), Err(TRANSPORT));
        assert_eq!(pay("one", "two", "79", "21"), Err(TRANSPORT));
        assert_eq!(pay("one", "one", "80", "20"), Err(TRANSPORT));
        assert_eq!(pay("new", "two", "81", "20"), Err(TRANSPORT));
        assert_eq!(pay("newer", "two", "080", "20"), Err(TRANSPORT));
    }
}
