//! Translate already authenticated monthly workpapers into native FA v1 requests.
//! The shadow receipt and the destination vertex are distinct identities. No I/O.
use crate::{
    BridgeError, ChartOfAccounts, EntryClass, OutboxDocument, PeriodStatus, ShadowExecutor,
    ShadowFold, format_civil_date, format_money_string,
};
use fpline_core::hash::{Hasher, hash};
use fpline_formats::testlog::{Value, encode_sorted_json};
use std::collections::{BTreeMap, BTreeSet};

fn invalid(msg: &str) -> BridgeError {
    BridgeError::InvalidInput(msg.into())
}

fn vertex(domain: &[u8], fields: &[&[u8]]) -> Result<[u8; 16], BridgeError> {
    let mut h = Hasher::new();
    h.update(domain);
    for field in fields {
        let len =
            u32::try_from(field.len()).map_err(|_| invalid("FA identity component exceeds u32"))?;
        h.update(&len.to_le_bytes());
        h.update(field);
    }
    let mut id = [0; 16];
    id.copy_from_slice(&h.finalize().as_bytes()[..16]);
    Ok(id)
}

/// An FA named principal in the embedded profile. Issued identities must use
/// their actual resolved VID instead of deriving one from a display name.
pub fn named_principal(name: &str) -> Result<u128, BridgeError> {
    if name.trim().is_empty() {
        return Err(invalid("empty principal"));
    }
    Ok(u128::from_le_bytes(vertex(
        b"fa:vid:principal:v1",
        &[name.as_bytes()],
    )?))
}

// These are separate FA v1 wire limits. The external detail can be valid
// while the PostEntry that must carry the identical key is impossible.
const POST_KEY_BYTES: usize = 64;
const FEED_KEY_BYTES: usize = 128;

fn check_key(key: &str, feed_member: Option<usize>) -> Result<(), BridgeError> {
    let len = key.len();
    let post_invalid = !(1..=POST_KEY_BYTES).contains(&len);
    let feed_invalid = feed_member.is_some() && !(1..=FEED_KEY_BYTES).contains(&len);
    if !post_invalid && !feed_invalid {
        return Ok(());
    }
    let member = feed_member.map_or_else(String::new, |member| format!("member={member} "));
    let mut fields = Vec::new();
    if post_invalid {
        fields.push(format!("PostEntry.idempotency_key limit={POST_KEY_BYTES}"));
    }
    if feed_invalid {
        fields.push(format!("feed.batch_key limit={FEED_KEY_BYTES}"));
    }
    Err(BridgeError::InvalidKey(format!(
        "FA preflight bytes={len} {member}{} key_digest=blake3:{}",
        fields.join(", "),
        hash(key.as_bytes()).to_hex()
    )))
}

/// FA prints opaque book bytes in order and vertex IDs as hexadecimal u128.
pub fn entry_vid(book: [u8; 16], principal: u128, key: &str) -> Result<String, BridgeError> {
    if book == [0; 16] || principal == 0 {
        return Err(invalid("invalid FA destination"));
    }
    check_key(key, None)?;
    let raw = vertex(
        b"fa:vid:entry:v1",
        &[&book, &principal.to_le_bytes(), key.as_bytes()],
    )?;
    Ok(format!("{:032x}", u128::from_le_bytes(raw)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    pub book: String,
    pub book_id: [u8; 16],
    pub principal_scope: String,
    pub principal_vid: u128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeRequest {
    pub expected_vid: String,
    pub key: String,
    pub outbox_digest: String,
    /// Ordinary PostEntry payload. An alternative encoding of the same legs,
    /// never an additional entry to send alongside the reviewed feed.
    pub intent: Value,
    pub detail: Value,
}

fn obj<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Object(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn request(doc: &OutboxDocument, dest: &Destination) -> Result<NativeRequest, BridgeError> {
    let body = &doc.body;
    let key = body.key.as_str();
    if body.key.book() != dest.book || body.principal_scope != dest.principal_scope {
        return Err(invalid("outbox book or principal differs from destination"));
    }
    if !matches!(body.entry_class, EntryClass::Original) || body.key.generation() != 0 {
        return Err(BridgeError::IntentOutsideCatalog(
            "native original requires generation zero".into(),
        ));
    }
    if body.workpaper.is_none() || body.evidence_refs.is_empty() {
        return Err(invalid("expected workpaper evidence"));
    }
    let entry = body
        .entry
        .as_ref()
        .ok_or_else(|| invalid("missing original"))?;
    let mut legs = Vec::new();
    let mut rows = Vec::new();
    let mut groups = BTreeSet::new();
    for (i, line) in entry.lines.iter().enumerate() {
        if line.entity != body.key.entity() {
            return Err(invalid("posting entity differs from key"));
        }
        let mut fields = vec![
            ("account".into(), Value::string(&line.account)),
            ("side".into(), Value::string(line.side.as_str())),
            (
                "amount".into(),
                Value::string(format_money_string(line.amount)),
            ),
            ("entity".into(), Value::string(&line.entity)),
            (
                "dimensions".into(),
                Value::Object(
                    line.dimensions
                        .iter()
                        .map(|(k, v)| (k.clone(), Value::string(v)))
                        .collect(),
                ),
            ),
        ];
        groups.insert((&line.account, line.side.as_str(), &line.dimensions));
        legs.push(Value::Object(fields.clone()));
        // One retained workpaper line per source. Identical amounts remain
        // distinct by original ordinal. The signed digest commits all fields.
        let mut h = Hasher::new();
        h.update(b"fpline.fa.source-line.v1\0");
        h.update(doc.body_digest.as_bytes());
        h.update(&(i as u64).to_le_bytes());
        fields.push(("source_digest".into(), Value::string(h.finalize().to_hex())));
        rows.push(Value::Object(fields));
    }
    if rows.len() > 128 || groups.len() > 32 {
        return Err(invalid("split workpaper before dispatch"));
    }
    let date = Value::string(format_civil_date(body.effective_date));
    let intent = obj([
        ("effective_date", date.clone()),
        ("idempotency_key", Value::string(key)),
        ("description", Value::string(&entry.description)),
        ("legs", Value::Array(legs)),
    ]);
    let detail = obj([
        ("effective_date", date),
        ("feed", Value::string("fpline")),
        ("batch_key", Value::string(key)),
        ("rows", Value::Array(rows)),
    ]);
    Ok(NativeRequest {
        expected_vid: entry_vid(dest.book_id, dest.principal_vid, key)?,
        key: key.into(),
        outbox_digest: doc.body_digest.clone(),
        intent,
        detail,
    })
}

impl NativeRequest {
    /// Dispatch identity includes the destination-bound VID and the exact
    /// external feed source. A different target cannot resolve a lost reply.
    pub fn dispatch_digest(&self) -> Result<String, BridgeError> {
        let v = obj([
            ("vid", Value::string(&self.expected_vid)),
            ("key", Value::string(&self.key)),
            ("source", Value::string(&self.outbox_digest)),
            ("detail", self.detail.clone()),
            ("intent", self.intent.clone()),
        ]);
        Ok(hash(&encode_sorted_json(&v).map_err(|_| invalid("invalid FA request"))?).to_hex())
    }
}

/// Preflight the whole period before emitting even its first native request.
/// A shadow fold verifies MACs, posting laws, periods and idempotency. Replaying
/// identical input cannot double the native denominator.
pub fn compile_month(
    docs: &[OutboxDocument],
    secret: &str,
    chart: &ChartOfAccounts,
    period: &str,
    status: PeriodStatus,
    dest: &Destination,
) -> Result<(ShadowFold, Vec<NativeRequest>), BridgeError> {
    let first = docs
        .first()
        .ok_or_else(|| invalid("empty posting period"))?;
    if docs
        .iter()
        .any(|d| d.body.key.period() != period || d.body.key.world() != first.body.key.world())
    {
        return Err(invalid("mixed months or worlds"));
    }
    let fold = ShadowExecutor::new(chart, BTreeMap::from([(period.to_owned(), status)]))
        .fold(docs, secret)?;
    // Authenticate first. Report the original one-based input position even
    // when a retry would be deduplicated during request construction.
    for (index, doc) in docs.iter().enumerate() {
        check_key(doc.body.key.as_str(), Some(index + 1))?;
    }
    let mut seen = BTreeSet::new();
    let requests = docs
        .iter()
        .filter(|d| seen.insert(d.body.key.as_str()))
        .map(|d| request(d, dest))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((fold, requests))
}
