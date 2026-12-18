//! Read an operator-approved, synthetic service month without a daemon or FA.
//! The caller must supply the separately retained export digest and scope.
//! The document MAC key comes from the verifier, never from the export.
use crate::{ChartOfAccounts, OutboxDocument, OutboxLog, ShadowExecutor, ShadowFold};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_formats::json::{Value as V, encode_sorted, parse};
use std::collections::{BTreeMap, BTreeSet};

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
    pub fold: ShadowFold,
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

fn verify_manifest(mut root: V, secret: &str) -> Checked<()> {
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
    Ok(())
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

fn verify_inventory(v: &V, log: &OutboxLog) -> Checked<()> {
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
    Ok(())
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
    let mut approvals = BTreeSet::new();
    let mut ledgers = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for (index, v) in vintages.iter().enumerate() {
        let end = number(v, "end")?;
        let paper = field(v, "digest")?;
        let locator = field(v, "workpaper")?;
        let approval = field(v, "approval")?;
        let ledger = field(v, "ledger")?;
        let replaced = match v.get("replaces") {
            Some(V::Null) => None,
            Some(V::String(s)) => Some(s.as_str()),
            _ => return Err("missing workpaper predecessor"),
        };
        if number(v, "generation")? != index
            || replaced != prior
            || !locators.insert(locator)
            || !approvals.insert(approval)
            || !ledgers.insert(ledger)
            || Digest::parse_hex(ledger).is_err()
            || Digest::parse_hex(paper).is_err()
        {
            return Err("approval chain");
        }
        let policy = field(v, "policy")?;
        let recorded = field(v, "recorded")?;
        let station_anchor = match v.get("stations") {
            None => None,
            Some(stations) if field(stations, "anchor")? == recorded => {
                let pin = field(stations, "anchor_digest")?;
                Digest::parse_hex(pin).map_err(|_| "invalid station pin")?;
                Digest::parse_hex(field(stations, "detail_digest")?)
                    .map_err(|_| "invalid station detail")?;
                Some(pin)
            }
            _ => return Err("unbound station cut"),
        };
        match v.get("billing") {
            Some(V::Null) if recorded == ledger || station_anchor.is_some() => {}
            Some(b @ V::Object(_)) if field(b, "anchor")? == recorded => {
                field(b, "system")?;
                for name in ["meter_plan", "anchor_digest", "input"] {
                    Digest::parse_hex(field(b, name)?).map_err(|_| "invalid billing pin")?;
                }
                if let Some(pin) = station_anchor
                    && field(b, "anchor_digest")? != pin
                {
                    return Err("different station and billing cuts");
                }
            }
            _ => return Err("unbound recorded cut"),
        }
        let mut refs = [
            locator.to_owned(),
            format!("approval:{approval}"),
            format!("policy:{policy}"),
            format!("ledger:{ledger}"),
        ];
        refs.sort();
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
            let outcome = log
                .append_bound(doc, &format!("blake3:{paper}"), &head)
                .map_err(|_| "outbox chain")?;
            if outcome.already_prepared() {
                return Err("duplicate receipt");
            }
        }
        verify_inventory(v, &log)?;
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
    verify_manifest(root, &secret)?;
    Ok(Verified {
        documents: log.documents().to_owned(),
        fold,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
