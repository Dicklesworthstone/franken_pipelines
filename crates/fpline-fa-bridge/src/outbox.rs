//! `FMT-OUTBOX-1` (`obx_`) canonical JSON codec, catalog guard (`INV-FA-02`), and append-only log (`§25.5.1`).

use crate::chart::validate_dimension_name;
use crate::error::BridgeError;
use crate::key::OutboxKey;
use fpline_core::hash::hash;
use fpline_formats::json;
use fpline_formats::testlog::Value as JsonVal;
use fpline_money::{Ccy, Money};
use fpline_time::CivilDate;
use std::collections::{BTreeMap, BTreeSet};

/// Canonical schema header for `FMT-OUTBOX-1` documents.
pub const OUTBOX_SCHEMA: &str = "fpline.outbox/1";

/// Prefix for deterministic keyed-BLAKE3 preparer authentication tags (M0–M1 shadow custody;
/// M2 subprocess custody adds Ed25519 under `BD-196`).
pub const PREPARER_SIG_PREFIX: &str = "blake3-mac-v1:";

/// Physical unit spellings explicitly forbidden in the money-only outbox (`§25.15`, `D-30`).
const PHYSICAL_UNITS: &[&str] = &[
    "dth",
    "mmbtu",
    "mcf",
    "bcf",
    "tcf",
    "gj",
    "mj",
    "bbl",
    "mbbl",
    "mmbbl",
    "gal",
    "mwh",
    "kwh",
    "therm",
    "therms",
    "ton",
    "tons",
    "tonne",
    "tonnes",
    "m3",
    "dekatherm",
    "dekatherms",
    "barrel",
    "barrels",
    "barrel-mile",
    "barrel-miles",
];

/// Debit or credit side of a balanced `PostEntry` journal line.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    Debit,
    Credit,
}

impl Side {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Debit => "debit",
            Self::Credit => "credit",
        }
    }

    fn parse(s: &str) -> Result<Self, BridgeError> {
        match s {
            "debit" => Ok(Self::Debit),
            "credit" => Ok(Self::Credit),
            other => Err(BridgeError::InvalidInput(format!(
                "invalid journal line side `{other}`"
            ))),
        }
    }
}

/// One balanced money-only posting line inside a `PostEntry`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PostingLine {
    pub entity: String,
    pub account: String,
    pub side: Side,
    pub amount: Money,
    pub dimensions: BTreeMap<String, String>,
    pub ecfr_citation: Option<String>,
    pub memo: Option<String>,
}

/// Canonical implemented FA intent subset (`PostEntry`, `§25.5.2`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PostEntry {
    pub description: String,
    pub source_workflow: Option<String>,
    pub lines: Vec<PostingLine>,
}

/// Upstream workflow candidates (`§25.4`) that compile strictly into `PostEntry`, or refuse `511`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorkflowIntent {
    PostEntry(PostEntry),
    Accrue { description: String, lines: Vec<PostingLine> },
    Reclass { description: String, lines: Vec<PostingLine> },
    RecordInvoice { description: String, lines: Vec<PostingLine> },
    RecordBill { description: String, lines: Vec<PostingLine> },
    Allocate { description: String, lines: Vec<PostingLine> },
    Unsupported { intent_name: String },
}

/// Compile an upstream workflow candidate into the supported `PostEntry` catalog subset,
/// refusing unsupported intents with `FPLINE-REF-511 IntentOutsideCatalog` (`INV-FA-02`).
pub fn compile_workflow_intent(intent: WorkflowIntent) -> Result<PostEntry, BridgeError> {
    let (workflow, description, lines) = match intent {
        WorkflowIntent::PostEntry(entry) => {
            validate_post_entry(&entry)?;
            return Ok(entry);
        }
        WorkflowIntent::Accrue { description, lines } => ("Accrue", description, lines),
        WorkflowIntent::Reclass { description, lines } => ("Reclass", description, lines),
        WorkflowIntent::RecordInvoice { description, lines } => ("RecordInvoice", description, lines),
        WorkflowIntent::RecordBill { description, lines } => ("RecordBill", description, lines),
        WorkflowIntent::Allocate { description, lines } => ("Allocate", description, lines),
        WorkflowIntent::Unsupported { intent_name } => {
            return Err(BridgeError::IntentOutsideCatalog(format!(
                "workflow intent `{intent_name}` is outside FA's implemented PostEntry catalog"
            )));
        }
    };
    let entry = PostEntry {
        description,
        source_workflow: Some(workflow.to_owned()),
        lines,
    };
    validate_post_entry(&entry)?;
    Ok(entry)
}

/// Lifecycle class governing slot uniqueness and closed-period predicates (`§25.5.1`, `R5 §B.6`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EntryClass {
    Original,
    Adjusting { approvals: Vec<String> },
    Withdrawal { target_key: String, reason: String },
    Supersession { supersedes_key: String, reason: String },
}

/// Lineage binding to the approved upstream workpaper (`§25.15`, PR2 binding).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkpaperBinding {
    pub workpaper_digest: String,
    pub expected_predecessor: String,
    pub compat_version: String,
}

impl WorkpaperBinding {
    pub fn validate(&self) -> Result<(), BridgeError> {
        if !is_prefixed_blake3(&self.workpaper_digest) {
            return Err(BridgeError::StaleWorkpaper(format!(
                "workpaper_digest must be blake3:<64 lowercase hex>, got `{}`",
                self.workpaper_digest
            )));
        }
        if self.expected_predecessor.trim().is_empty() {
            return Err(BridgeError::StaleWorkpaper(
                "expected_predecessor must not be empty".into(),
            ));
        }
        if self.compat_version.trim().is_empty() {
            return Err(BridgeError::StaleWorkpaper(
                "compat_version must not be empty".into(),
            ));
        }
        Ok(())
    }
}

/// Unsigned canonical body of an `FMT-OUTBOX-1` (`obx_`) document.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutboxBody {
    pub key: OutboxKey,
    pub principal_scope: String,
    pub preparer: String,
    pub effective_date: CivilDate,
    pub entry_class: EntryClass,
    pub evidence_refs: Vec<String>,
    pub workpaper: Option<WorkpaperBinding>,
    pub entry: Option<PostEntry>,
}

/// Signed `FMT-OUTBOX-1` (`obx_`) envelope with canonical BLAKE3 body digest and preparer MAC tag.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutboxDocument {
    pub outbox_id: String,
    pub body: OutboxBody,
    pub body_digest: String,
    pub fa_entry_identity: String,
    pub preparer_signature: String,
}

/// Receipt emitted by `OutboxLog::append`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutboxReceipt {
    pub seq: u64,
    pub outbox_id: String,
    pub key: String,
    pub body_digest: String,
    pub fa_entry_identity: String,
    pub workpaper: Option<WorkpaperBinding>,
    pub already_prepared: bool,
}

/// Outcome distinguishing fresh preparation from an exact idempotent replay (`§25.5.1`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OutboxWriteOutcome {
    Prepared(OutboxReceipt),
    AlreadyPrepared(OutboxReceipt),
}

impl OutboxWriteOutcome {
    #[must_use]
    pub const fn receipt(&self) -> &OutboxReceipt {
        match self {
            Self::Prepared(r) | Self::AlreadyPrepared(r) => r,
        }
    }

    #[must_use]
    pub const fn already_prepared(&self) -> bool {
        matches!(self, Self::AlreadyPrepared(_))
    }
}

fn is_prefixed_blake3(s: &str) -> bool {
    s.strip_prefix("blake3:").is_some_and(|hex| {
        hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

fn ccy_code(ccy: Ccy) -> &'static str {
    match ccy {
        Ccy::Usd => "USD",
        Ccy::Cad => "CAD",
    }
}

/// Format an exact `Money` amount in FA's canonical string spelling (e.g. `"303333.33 USD"`).
#[must_use]
pub fn format_money_string(money: Money) -> String {
    let minor = money.minor();
    let sign = if minor < 0 { "-" } else { "" };
    let abs = minor.unsigned_abs();
    format!("{sign}{}.{:02} {}", abs / 100, abs % 100, ccy_code(money.ccy()))
}

/// Parse FA's strict string money representation `"<major>.<2 minor digits> <USD|CAD>"`.
/// Rejects physical units with `PhysicalQuantityRejected` and unknown currencies with `182`.
pub fn parse_money_string(raw: &str) -> Result<Money, BridgeError> {
    if raw.trim() != raw {
        return Err(BridgeError::InvalidAmount(format!(
            "amount string has leading or trailing whitespace: `{raw}`"
        )));
    }
    let (num_part, unit_part) = raw.split_once(' ').ok_or_else(|| {
        BridgeError::InvalidAmount(format!(
            "expected `<major>.<minor> <CCY>`, got `{raw}`"
        ))
    })?;
    if unit_part.contains(' ') || unit_part.is_empty() {
        return Err(BridgeError::InvalidAmount(format!(
            "malformed currency suffix in `{raw}`"
        )));
    }
    if PHYSICAL_UNITS.contains(&unit_part.to_ascii_lowercase().as_str()) {
        return Err(BridgeError::PhysicalQuantityRejected(format!(
            "unit `{unit_part}` is a physical quantity"
        )));
    }
    let ccy = match unit_part {
        "USD" => Ccy::Usd,
        "CAD" => Ccy::Cad,
        other => {
            return Err(BridgeError::CurrencyMismatch(format!(
                "unsupported currency `{other}` (expected USD or CAD)"
            )));
        }
    };
    let (negative, unsigned) = match num_part.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, num_part),
    };
    if unsigned.starts_with('+') {
        return Err(BridgeError::InvalidAmount(format!(
            "leading `+` is not canonical in `{raw}`"
        )));
    }
    let (major_s, minor_s) = unsigned.split_once('.').ok_or_else(|| {
        BridgeError::InvalidAmount(format!(
            "expected exact two-digit decimal scale in `{raw}`"
        ))
    })?;
    if major_s.is_empty()
        || minor_s.len() != 2
        || !major_s.bytes().all(|b| b.is_ascii_digit())
        || !minor_s.bytes().all(|b| b.is_ascii_digit())
        || (major_s.len() > 1 && major_s.starts_with('0'))
    {
        return Err(BridgeError::InvalidAmount(format!(
            "non-canonical decimal spelling in `{raw}`"
        )));
    }
    let major: u128 = major_s
        .parse()
        .map_err(|_| BridgeError::InvalidAmount(format!("major units overflow in `{raw}`")))?;
    let minor: u128 = minor_s
        .parse()
        .map_err(|_| BridgeError::InvalidAmount(format!("minor units invalid in `{raw}`")))?;
    let total = major
        .checked_mul(100)
        .and_then(|v| v.checked_add(minor))
        .ok_or_else(|| BridgeError::InvalidAmount(format!("minor units overflow in `{raw}`")))?;
    if negative && total == 0 {
        return Err(BridgeError::InvalidAmount(
            "negative zero amount is forbidden".into(),
        ));
    }
    let signed = if negative {
        if total == 1_u128 << 127 {
            i128::MIN
        } else {
            let pos = i128::try_from(total)
                .map_err(|_| BridgeError::InvalidAmount(format!("amount overflow in `{raw}`")))?;
            -pos
        }
    } else {
        i128::try_from(total)
            .map_err(|_| BridgeError::InvalidAmount(format!("amount overflow in `{raw}`")))?
    };
    Ok(Money::new(ccy, signed))
}

/// Strictly parse an ISO-8601 civil date `YYYY-MM-DD`, refusing instants (FA-REF-100).
pub fn parse_civil_date_strict(raw: &str) -> Result<CivilDate, BridgeError> {
    if raw.len() != 10
        || raw.contains('T')
        || raw.contains('t')
        || raw.contains(':')
        || raw.contains('Z')
        || raw.contains(' ')
    {
        return Err(BridgeError::InvalidEffectiveDate(format!(
            "FA-REF-100: expected civil date YYYY-MM-DD (instants refused), got `{raw}`"
        )));
    }
    let b = raw.as_bytes();
    if b[4] != b'-'
        || b[7] != b'-'
        || !b[0..4].iter().all(u8::is_ascii_digit)
        || !b[5..7].iter().all(u8::is_ascii_digit)
        || !b[8..10].iter().all(u8::is_ascii_digit)
    {
        return Err(BridgeError::InvalidEffectiveDate(format!(
            "expected ASCII YYYY-MM-DD civil date, got `{raw}`"
        )));
    }
    let y: i32 = raw[0..4]
        .parse()
        .map_err(|_| BridgeError::InvalidEffectiveDate(format!("invalid year in `{raw}`")))?;
    let m: u8 = raw[5..7]
        .parse()
        .map_err(|_| BridgeError::InvalidEffectiveDate(format!("invalid month in `{raw}`")))?;
    let d: u8 = raw[8..10]
        .parse()
        .map_err(|_| BridgeError::InvalidEffectiveDate(format!("invalid day in `{raw}`")))?;
    CivilDate::new(y, m, d)
        .map_err(|e| BridgeError::InvalidEffectiveDate(format!("invalid civil date `{raw}`: {e}")))
}

#[must_use]
pub fn format_civil_date(date: CivilDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

fn validate_post_entry(entry: &PostEntry) -> Result<(), BridgeError> {
    if entry.description.trim().is_empty() {
        return Err(BridgeError::InvalidInput(
            "PostEntry description must not be empty".into(),
        ));
    }
    if let Some(ref wf) = entry.source_workflow
        && !matches!(
            wf.as_str(),
            "Accrue" | "Reclass" | "RecordInvoice" | "RecordBill" | "Allocate"
        )
    {
        return Err(BridgeError::IntentOutsideCatalog(format!(
            "source_workflow `{wf}` is outside FA's admitted workflow set"
        )));
    }
    if entry.lines.len() < 2 {
        return Err(BridgeError::InvalidInput(
            "PostEntry requires at least two lines".into(),
        ));
    }
    for line in &entry.lines {
        if line.entity.trim().is_empty() {
            return Err(BridgeError::InvalidInput(
                "posting line entity must not be empty".into(),
            ));
        }
        if line.account.trim().is_empty() {
            return Err(BridgeError::InvalidInput(
                "posting line account must not be empty".into(),
            ));
        }
        if line.amount.minor() <= 0 {
            return Err(BridgeError::InvalidAmount(format!(
                "posting line amount must be strictly positive, got {}",
                format_money_string(line.amount)
            )));
        }
        for (dk, dv) in &line.dimensions {
            validate_dimension_name(dk)?;
            if dv.trim().is_empty() {
                return Err(BridgeError::InvalidInput(format!(
                    "dimension `{dk}` value must not be empty"
                )));
            }
        }
    }
    Ok(())
}

impl OutboxBody {
    /// Validate body fields without relying on the shadow chart.
    pub fn validate(&self) -> Result<(), BridgeError> {
        if self.principal_scope.trim().is_empty() {
            return Err(BridgeError::InvalidInput(
                "principal_scope must not be empty".into(),
            ));
        }
        if self.preparer.trim().is_empty() {
            return Err(BridgeError::InvalidInput("preparer must not be empty".into()));
        }
        let mut seen_refs = BTreeSet::new();
        for ev in &self.evidence_refs {
            if ev.trim().is_empty() {
                return Err(BridgeError::InvalidInput(
                    "evidence_ref must not be empty".into(),
                ));
            }
            seen_refs.insert(ev.as_str());
        }
        if seen_refs.len() != self.evidence_refs.len() {
            return Err(BridgeError::InvalidInput(
                "duplicate evidence_ref in outbox body".into(),
            ));
        }
        if let Some(ref wp) = self.workpaper {
            wp.validate()?;
        }
        match &self.entry_class {
            EntryClass::Original => {
                let entry = self.entry.as_ref().ok_or_else(|| {
                    BridgeError::InvalidInput("Original outbox body requires PostEntry".into())
                })?;
                validate_post_entry(entry)?;
            }
            EntryClass::Adjusting { approvals } => {
                let mut seen_app = BTreeSet::new();
                for a in approvals {
                    if a.trim().is_empty() {
                        return Err(BridgeError::InvalidInput(
                            "approval identifier must not be empty".into(),
                        ));
                    }
                    if !seen_app.insert(a.as_str()) {
                        return Err(BridgeError::InvalidInput(format!(
                            "duplicate approval identifier `{a}`"
                        )));
                    }
                }
                let entry = self.entry.as_ref().ok_or_else(|| {
                    BridgeError::InvalidInput("Adjusting outbox body requires PostEntry".into())
                })?;
                validate_post_entry(entry)?;
            }
            EntryClass::Withdrawal { target_key, reason } => {
                let target = OutboxKey::parse(target_key)?;
                if target.slot_id() != self.key.slot_id() || target.generation() >= self.key.generation() {
                    return Err(BridgeError::InvalidGenTransition(format!(
                        "withdrawal target `{target_key}` must match slot `{}` at a strictly lower generation",
                        self.key.slot_id()
                    )));
                }
                if reason.trim().is_empty() {
                    return Err(BridgeError::InvalidInput(
                        "withdrawal reason must not be empty".into(),
                    ));
                }
                if self.entry.is_some() {
                    return Err(BridgeError::InvalidInput(
                        "Withdrawal outbox body must not carry PostEntry lines".into(),
                    ));
                }
            }
            EntryClass::Supersession {
                supersedes_key,
                reason,
            } => {
                let target = OutboxKey::parse(supersedes_key)?;
                if target.slot_id() != self.key.slot_id() || target.generation() >= self.key.generation() {
                    return Err(BridgeError::InvalidGenTransition(format!(
                        "supersession target `{supersedes_key}` must match slot `{}` at a strictly lower generation",
                        self.key.slot_id()
                    )));
                }
                if reason.trim().is_empty() {
                    return Err(BridgeError::InvalidInput(
                        "supersession reason must not be empty".into(),
                    ));
                }
                let entry = self.entry.as_ref().ok_or_else(|| {
                    BridgeError::InvalidInput(
                        "Supersession outbox body requires replacement PostEntry".into(),
                    )
                })?;
                validate_post_entry(entry)?;
            }
        }
        Ok(())
    }

    /// Encode canonical sorted-key UTF-8 JSON bytes for digesting and signing.
    /// Money amounts are always encoded as strings (never JSON numbers).
    pub fn canonical_bytes(&self) -> Result<Vec<u8>, BridgeError> {
        self.validate()?;
        let val = self.to_json_value();
        let mut out = String::new();
        write_canonical_json(&val, &mut out);
        Ok(out.into_bytes())
    }

    /// Compute canonical `blake3:<64 hex>` digest over `canonical_bytes()`.
    pub fn digest(&self) -> Result<String, BridgeError> {
        let bytes = self.canonical_bytes()?;
        Ok(format!("blake3:{}", hash(&bytes).to_hex()))
    }

    fn to_json_value(&self) -> JsonVal {
        let mut sorted_refs = self.evidence_refs.clone();
        sorted_refs.sort();
        let class_val = match &self.entry_class {
            EntryClass::Original => JsonVal::Object(vec![("kind".into(), JsonVal::String("Original".into()))]),
            EntryClass::Adjusting { approvals } => {
                let mut sorted_approvals = approvals.clone();
                sorted_approvals.sort();
                JsonVal::Object(vec![
                    (
                        "approvals".into(),
                        JsonVal::Array(sorted_approvals.into_iter().map(JsonVal::String).collect()),
                    ),
                    ("kind".into(), JsonVal::String("Adjusting".into())),
                ])
            }
            EntryClass::Withdrawal { target_key, reason } => JsonVal::Object(vec![
                ("kind".into(), JsonVal::String("Withdrawal".into())),
                ("reason".into(), JsonVal::String(reason.clone())),
                ("target_key".into(), JsonVal::String(target_key.clone())),
            ]),
            EntryClass::Supersession {
                supersedes_key,
                reason,
            } => JsonVal::Object(vec![
                ("kind".into(), JsonVal::String("Supersession".into())),
                ("reason".into(), JsonVal::String(reason.clone())),
                (
                    "supersedes_key".into(),
                    JsonVal::String(supersedes_key.clone()),
                ),
            ]),
        };
        let entry_val = match &self.entry {
            None => JsonVal::Null,
            Some(entry) => {
                let lines = entry
                    .lines
                    .iter()
                    .map(|l| {
                        let dims = l
                            .dimensions
                            .iter()
                            .map(|(k, v)| (k.clone(), JsonVal::String(v.clone())))
                            .collect();
                        JsonVal::Object(vec![
                            ("account".into(), JsonVal::String(l.account.clone())),
                            ("amount".into(), JsonVal::String(format_money_string(l.amount))),
                            ("dimensions".into(), JsonVal::Object(dims)),
                            (
                                "ecfr_citation".into(),
                                l.ecfr_citation
                                    .as_ref()
                                    .map_or(JsonVal::Null, |c| JsonVal::String(c.clone())),
                            ),
                            ("entity".into(), JsonVal::String(l.entity.clone())),
                            (
                                "memo".into(),
                                l.memo
                                    .as_ref()
                                    .map_or(JsonVal::Null, |m| JsonVal::String(m.clone())),
                            ),
                            ("side".into(), JsonVal::String(l.side.as_str().into())),
                        ])
                    })
                    .collect();
                JsonVal::Object(vec![
                    ("description".into(), JsonVal::String(entry.description.clone())),
                    ("lines".into(), JsonVal::Array(lines)),
                    (
                        "source_workflow".into(),
                        entry
                            .source_workflow
                            .as_ref()
                            .map_or(JsonVal::Null, |w| JsonVal::String(w.clone())),
                    ),
                ])
            }
        };
        let wp_val = match &self.workpaper {
            None => JsonVal::Null,
            Some(wp) => JsonVal::Object(vec![
                ("compat_version".into(), JsonVal::String(wp.compat_version.clone())),
                (
                    "expected_predecessor".into(),
                    JsonVal::String(wp.expected_predecessor.clone()),
                ),
                (
                    "workpaper_digest".into(),
                    JsonVal::String(wp.workpaper_digest.clone()),
                ),
            ]),
        };
        let intent_kind = match self.entry_class {
            EntryClass::Withdrawal { .. } => "Withdrawal",
            _ => "PostEntry",
        };
        JsonVal::Object(vec![
            (
                "effective_date".into(),
                JsonVal::String(format_civil_date(self.effective_date)),
            ),
            ("entry".into(), entry_val),
            ("entry_class".into(), class_val),
            (
                "evidence_refs".into(),
                JsonVal::Array(sorted_refs.into_iter().map(JsonVal::String).collect()),
            ),
            ("idempotency_key".into(), JsonVal::String(self.key.as_str().into())),
            ("intent_kind".into(), JsonVal::String(intent_kind.into())),
            ("preparer".into(), JsonVal::String(self.preparer.clone())),
            (
                "principal_scope".into(),
                JsonVal::String(self.principal_scope.clone()),
            ),
            ("schema".into(), JsonVal::String(OUTBOX_SCHEMA.into())),
            ("workpaper".into(), wp_val),
        ])
    }
}

/// Compute deterministic keyed-BLAKE3 preparer tag for an `OutboxBody` digest.
pub fn sign_body_digest(
    preparer: &str,
    signing_secret: &str,
    body_digest: &str,
) -> Result<String, BridgeError> {
    if preparer.trim().is_empty() || signing_secret.is_empty() || !is_prefixed_blake3(body_digest) {
        return Err(BridgeError::InvalidSignature(
            "preparer, non-empty secret, and valid blake3 body_digest are required".into(),
        ));
    }
    let key_bytes = fpline_core::hash::derive_key(
        "fpline.outbox.sig.blake3_key.v1",
        signing_secret.as_bytes(),
    );
    let mut buf = Vec::with_capacity(48 + preparer.len() + body_digest.len());
    buf.extend_from_slice(b"fpline.outbox.sig.blake3_mac.v1\0");
    for part in [preparer, body_digest] {
        let len = u64::try_from(part.len())
            .map_err(|_| BridgeError::Arithmetic("signature field length overflow".into()))?;
        buf.extend_from_slice(&len.to_le_bytes());
        buf.extend_from_slice(part.as_bytes());
    }
    Ok(format!(
        "{PREPARER_SIG_PREFIX}{}",
        fpline_core::hash::keyed_hash(&key_bytes, &buf).to_hex()
    ))
}

pub(super) fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

impl OutboxDocument {
    /// Validate, digest, and authenticate an `OutboxBody` into a signed `obx_` document.
    pub fn seal(body: OutboxBody, signing_secret: &str) -> Result<Self, BridgeError> {
        let body_digest = body.digest()?;
        let fa_entry_identity = body.key.fa_entry_identity(&body.principal_scope)?;
        let preparer_signature = sign_body_digest(&body.preparer, signing_secret, &body_digest)?;
        let hex = body_digest
            .strip_prefix("blake3:")
            .ok_or_else(|| BridgeError::Codec("missing blake3 prefix".into()))?;
        Ok(Self {
            outbox_id: format!("obx_{}", &hex[..16]),
            body,
            body_digest,
            fa_entry_identity,
            preparer_signature,
        })
    }

    /// Recompute canonical body digest, FA entry identity, and preparer authentication tag.
    pub fn verify(&self, signing_secret: &str) -> Result<(), BridgeError> {
        let recomputed = self.body.digest()?;
        if recomputed != self.body_digest {
            return Err(BridgeError::DigestMismatch {
                expected: self.body_digest.clone(),
                observed: recomputed,
            });
        }
        let hex = recomputed
            .strip_prefix("blake3:")
            .ok_or_else(|| BridgeError::Codec("missing blake3 prefix".into()))?;
        let want_id = format!("obx_{}", &hex[..16]);
        if self.outbox_id != want_id {
            return Err(BridgeError::DigestMismatch {
                expected: want_id,
                observed: self.outbox_id.clone(),
            });
        }
        let want_fa = self.body.key.fa_entry_identity(&self.body.principal_scope)?;
        if self.fa_entry_identity != want_fa {
            return Err(BridgeError::DigestMismatch {
                expected: want_fa,
                observed: self.fa_entry_identity.clone(),
            });
        }
        let want_sig = sign_body_digest(&self.body.preparer, signing_secret, &recomputed)?;
        if !ct_eq(self.preparer_signature.as_bytes(), want_sig.as_bytes()) {
            return Err(BridgeError::InvalidSignature(
                "preparer signature mismatch".into(),
            ));
        }
        Ok(())
    }

    /// Serialize the full signed `FMT-OUTBOX-1` envelope as canonical UTF-8 JSON bytes.
    pub fn encode_json(&self) -> Result<Vec<u8>, BridgeError> {
        self.body.validate()?;
        let val = JsonVal::Object(vec![
            ("body".into(), self.body.to_json_value()),
            ("body_digest".into(), JsonVal::String(self.body_digest.clone())),
            (
                "fa_entry_identity".into(),
                JsonVal::String(self.fa_entry_identity.clone()),
            ),
            ("outbox_id".into(), JsonVal::String(self.outbox_id.clone())),
            (
                "preparer_signature".into(),
                JsonVal::String(self.preparer_signature.clone()),
            ),
        ]);
        let mut out = String::new();
        write_canonical_json(&val, &mut out);
        Ok(out.into_bytes())
    }

    /// Parse raw `FMT-OUTBOX-1` JSON bytes through `fpline-formats`, strictly refusing JSON-number
    /// amounts, instant timestamps, out-of-catalog intents (`511`), digest mismatches, and bad MACs.
    pub fn decode_and_verify(bytes: &[u8], signing_secret: &str) -> Result<Self, BridgeError> {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| BridgeError::Codec("FMT-OUTBOX-1 payload must be valid UTF-8".into()))?;
        if !fpline_formats::unicode::is_nfc(text) {
            return Err(BridgeError::Codec("FMT-OUTBOX-1 payload must be UTF-8 NFC".into()));
        }
        let root = json::parse(bytes).map_err(|e| BridgeError::Codec(e.to_string()))?;
        let map = expect_object(&root, "document")?;
        reject_unknown_keys(
            &map,
            &["body", "body_digest", "fa_entry_identity", "outbox_id", "preparer_signature"],
            "document",
        )?;
        let outbox_id = expect_str(&map, "outbox_id")?.to_owned();
        let body_digest = expect_str(&map, "body_digest")?.to_owned();
        let fa_entry_identity = expect_str(&map, "fa_entry_identity")?.to_owned();
        let preparer_signature = expect_str(&map, "preparer_signature")?.to_owned();
        let body_val = map
            .get("body")
            .ok_or_else(|| BridgeError::Codec("missing `body`".into()))?;
        let body = decode_body(body_val)?;
        let doc = Self {
            outbox_id,
            body,
            body_digest,
            fa_entry_identity,
            preparer_signature,
        };
        doc.verify(signing_secret)?;
        Ok(doc)
    }
}

fn reject_unknown_keys(
    map: &BTreeMap<&str, &JsonVal>,
    allowed: &[&str],
    ctx: &str,
) -> Result<(), BridgeError> {
    for k in map.keys() {
        if !allowed.contains(k) {
            return Err(BridgeError::Codec(format!("{ctx}: unexpected key `{k}`")));
        }
    }
    Ok(())
}

fn expect_object<'a>(val: &'a JsonVal, ctx: &str) -> Result<BTreeMap<&'a str, &'a JsonVal>, BridgeError> {
    let JsonVal::Object(pairs) = val else {
        return Err(BridgeError::Codec(format!("{ctx}: expected JSON object")));
    };
    let mut map = BTreeMap::new();
    for (k, v) in pairs {
        if map.insert(k.as_str(), v).is_some() {
            return Err(BridgeError::Codec(format!("{ctx}: duplicate key `{k}`")));
        }
    }
    Ok(map)
}

fn expect_str<'a>(map: &BTreeMap<&str, &'a JsonVal>, key: &str) -> Result<&'a str, BridgeError> {
    match map.get(key) {
        Some(JsonVal::String(s)) => Ok(s.as_str()),
        Some(_) => Err(BridgeError::Codec(format!("`{key}` must be a JSON string"))),
        None => Err(BridgeError::Codec(format!("missing required key `{key}`"))),
    }
}

fn expect_opt_str(map: &BTreeMap<&str, &JsonVal>, key: &str) -> Result<Option<String>, BridgeError> {
    match map.get(key) {
        Some(JsonVal::Null) => Ok(None),
        Some(JsonVal::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(BridgeError::Codec(format!(
            "`{key}` must be a JSON string or null"
        ))),
        None => Err(BridgeError::Codec(format!("missing required key `{key}`"))),
    }
}

fn expect_str_array(map: &BTreeMap<&str, &JsonVal>, key: &str) -> Result<Vec<String>, BridgeError> {
    let Some(JsonVal::Array(items)) = map.get(key) else {
        return Err(BridgeError::Codec(format!("`{key}` must be a JSON array")));
    };
    items
        .iter()
        .map(|v| match v {
            JsonVal::String(s) => Ok(s.clone()),
            _ => Err(BridgeError::Codec(format!(
                "`{key}` array elements must be strings"
            ))),
        })
        .collect()
}

fn decode_body(val: &JsonVal) -> Result<OutboxBody, BridgeError> {
    let map = expect_object(val, "body")?;
    reject_unknown_keys(
        &map,
        &[
            "effective_date",
            "entry",
            "entry_class",
            "evidence_refs",
            "idempotency_key",
            "intent_kind",
            "preparer",
            "principal_scope",
            "schema",
            "workpaper",
        ],
        "body",
    )?;
    let schema = expect_str(&map, "schema")?;
    if schema != OUTBOX_SCHEMA {
        return Err(BridgeError::Codec(format!(
            "unsupported outbox schema `{schema}`"
        )));
    }
    let intent_kind = expect_str(&map, "intent_kind")?;
    if !matches!(intent_kind, "PostEntry" | "Withdrawal") {
        return Err(BridgeError::IntentOutsideCatalog(format!(
            "intent_kind `{intent_kind}` is outside FA's implemented PostEntry catalog"
        )));
    }
    let key = OutboxKey::parse(expect_str(&map, "idempotency_key")?)?;
    let principal_scope = expect_str(&map, "principal_scope")?.to_owned();
    let preparer = expect_str(&map, "preparer")?.to_owned();
    let effective_date = match map.get("effective_date") {
        Some(JsonVal::String(s)) => parse_civil_date_strict(s)?,
        Some(_) => {
            return Err(BridgeError::InvalidEffectiveDate(
                "FA-REF-100: effective_date must be a civil date string YYYY-MM-DD".into(),
            ));
        }
        None => {
            return Err(BridgeError::InvalidEffectiveDate(
                "missing effective_date".into(),
            ));
        }
    };
    let mut evidence_refs = expect_str_array(&map, "evidence_refs")?;
    evidence_refs.sort();
    let cls_map = expect_object(
        map.get("entry_class")
            .ok_or_else(|| BridgeError::Codec("missing `entry_class`".into()))?,
        "entry_class",
    )?;
    let entry_class = match expect_str(&cls_map, "kind")? {
        "Original" => {
            reject_unknown_keys(&cls_map, &["kind"], "entry_class")?;
            EntryClass::Original
        }
        "Adjusting" => {
            reject_unknown_keys(&cls_map, &["approvals", "kind"], "entry_class")?;
            let mut approvals = expect_str_array(&cls_map, "approvals")?;
            approvals.sort();
            EntryClass::Adjusting { approvals }
        }
        "Withdrawal" => {
            reject_unknown_keys(&cls_map, &["kind", "reason", "target_key"], "entry_class")?;
            EntryClass::Withdrawal {
                target_key: expect_str(&cls_map, "target_key")?.to_owned(),
                reason: expect_str(&cls_map, "reason")?.to_owned(),
            }
        }
        "Supersession" => {
            reject_unknown_keys(&cls_map, &["kind", "reason", "supersedes_key"], "entry_class")?;
            EntryClass::Supersession {
                supersedes_key: expect_str(&cls_map, "supersedes_key")?.to_owned(),
                reason: expect_str(&cls_map, "reason")?.to_owned(),
            }
        }
        other => {
            return Err(BridgeError::IntentOutsideCatalog(format!(
                "unknown entry_class `{other}`"
            )));
        }
    };
    let expected_intent_kind = match entry_class {
        EntryClass::Withdrawal { .. } => "Withdrawal",
        _ => "PostEntry",
    };
    if intent_kind != expected_intent_kind {
        return Err(BridgeError::IntentOutsideCatalog(format!(
            "intent_kind `{intent_kind}` does not match entry_class (expected `{expected_intent_kind}`)"
        )));
    }
    let workpaper = match map.get("workpaper") {
        Some(JsonVal::Null) => None,
        Some(wp_val) => {
            let wm = expect_object(wp_val, "workpaper")?;
            reject_unknown_keys(
                &wm,
                &["compat_version", "expected_predecessor", "workpaper_digest"],
                "workpaper",
            )?;
            Some(WorkpaperBinding {
                workpaper_digest: expect_str(&wm, "workpaper_digest")?.to_owned(),
                expected_predecessor: expect_str(&wm, "expected_predecessor")?.to_owned(),
                compat_version: expect_str(&wm, "compat_version")?.to_owned(),
            })
        }
        None => return Err(BridgeError::Codec("missing required key `workpaper`".into())),
    };
    let entry = match map.get("entry") {
        Some(JsonVal::Null) => None,
        Some(ev) => {
            let em = expect_object(ev, "entry")?;
            reject_unknown_keys(&em, &["description", "lines", "source_workflow"], "entry")?;
            let description = expect_str(&em, "description")?.to_owned();
            let source_workflow = expect_opt_str(&em, "source_workflow")?;
            let Some(JsonVal::Array(raw_lines)) = em.get("lines") else {
                return Err(BridgeError::Codec("`entry.lines` must be an array".into()));
            };
            let mut lines = Vec::with_capacity(raw_lines.len());
            for (idx, rl) in raw_lines.iter().enumerate() {
                let ctx_line = format!("entry.lines[{idx}]");
                let lm = expect_object(rl, &ctx_line)?;
                reject_unknown_keys(
                    &lm,
                    &["account", "amount", "dimensions", "ecfr_citation", "entity", "memo", "side"],
                    &ctx_line,
                )?;
                let amount = match lm.get("amount") {
                    Some(JsonVal::String(s)) => parse_money_string(s)?,
                    Some(JsonVal::Number(n)) => {
                        return Err(BridgeError::InvalidAmount(format!(
                            "R5 §B.9: JSON number amount `{n}` is refused; encode as string `<major>.<minor> <CCY>`"
                        )));
                    }
                    Some(_) => {
                        return Err(BridgeError::InvalidAmount(
                            "line amount must be a decimal currency string".into(),
                        ));
                    }
                    None => {
                        return Err(BridgeError::InvalidAmount("missing line amount".into()));
                    }
                };
                let dm = expect_object(
                    lm.get("dimensions")
                        .ok_or_else(|| BridgeError::Codec("missing `dimensions`".into()))?,
                    "dimensions",
                )?;
                let mut dimensions = BTreeMap::new();
                for (dk, dv) in dm {
                    let JsonVal::String(sv) = dv else {
                        return Err(BridgeError::Codec(format!(
                            "dimension `{dk}` value must be a string"
                        )));
                    };
                    dimensions.insert((*dk).to_owned(), sv.clone());
                }
                lines.push(PostingLine {
                    entity: expect_str(&lm, "entity")?.to_owned(),
                    account: expect_str(&lm, "account")?.to_owned(),
                    side: Side::parse(expect_str(&lm, "side")?)?,
                    amount,
                    dimensions,
                    ecfr_citation: expect_opt_str(&lm, "ecfr_citation")?,
                    memo: expect_opt_str(&lm, "memo")?,
                });
            }
            Some(PostEntry {
                description,
                source_workflow,
                lines,
            })
        }
        None => return Err(BridgeError::Codec("missing required key `entry`".into())),
    };
    let body = OutboxBody {
        key,
        principal_scope,
        preparer,
        effective_date,
        entry_class,
        evidence_refs,
        workpaper,
        entry,
    };
    body.validate()?;
    Ok(body)
}

fn write_json_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_canonical_json(val: &JsonVal, out: &mut String) {
    match val {
        JsonVal::Null => out.push_str("null"),
        JsonVal::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonVal::Number(n) => out.push_str(n),
        JsonVal::String(s) => write_json_string(s, out),
        JsonVal::Array(items) => {
            out.push('[');
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_canonical_json(item, out);
            }
            out.push(']');
        }
        JsonVal::Object(pairs) => {
            let mut sorted: Vec<&(String, JsonVal)> = pairs.iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            out.push('{');
            for (idx, (k, v)) in sorted.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_json_string(k, out);
                out.push(':');
                write_canonical_json(v, out);
            }
            out.push('}');
        }
    }
}

#[derive(Clone, Debug)]
struct SlotState {
    latest_gen: u64,
    live_key: Option<String>,
}

/// Ordered append-only outbox enforcing exact idempotency (`560` ALARM on body conflict),
/// preparer authentication, and single-live-Original monotonic slot generations (`§25.5.1`).
#[derive(Clone, Debug)]
pub struct OutboxLog {
    signing_secret: String,
    expected_compat_version: Option<String>,
    docs: Vec<OutboxDocument>,
    by_key: BTreeMap<String, OutboxReceipt>,
    slots: BTreeMap<String, SlotState>,
}

impl OutboxLog {
    pub fn new(signing_secret: impl Into<String>) -> Result<Self, BridgeError> {
        let secret = signing_secret.into();
        if secret.is_empty() {
            return Err(BridgeError::InvalidSignature(
                "signing secret must not be empty".into(),
            ));
        }
        Ok(Self {
            signing_secret: secret,
            expected_compat_version: None,
            docs: Vec::new(),
            by_key: BTreeMap::new(),
            slots: BTreeMap::new(),
        })
    }

    /// Pin the neutral compatibility version checked by `append_bound`.
    #[must_use]
    pub fn with_compat_version(mut self, version: impl Into<String>) -> Self {
        self.expected_compat_version = Some(version.into());
        self
    }

    /// Append raw `FMT-OUTBOX-1` JSON bytes after strict parsing and signature verification.
    pub fn append_json_bytes(&mut self, bytes: &[u8]) -> Result<OutboxWriteOutcome, BridgeError> {
        let doc = OutboxDocument::decode_and_verify(bytes, &self.signing_secret)?;
        self.append(doc)
    }

    fn check_existing_key(&self, key_str: &str, body_digest: &str) -> Result<Option<OutboxWriteOutcome>, BridgeError> {
        let Some(existing) = self.by_key.get(key_str) else {
            return Ok(None);
        };
        if existing.body_digest == body_digest {
            let mut replay = existing.clone();
            replay.already_prepared = true;
            return Ok(Some(OutboxWriteOutcome::AlreadyPrepared(replay)));
        }
        Err(BridgeError::KeyConflict {
            key: key_str.to_owned(),
            existing_digest: existing.body_digest.clone(),
            observed_digest: body_digest.to_owned(),
        })
    }

    /// Append a document bound to the coordinator's current approved workpaper digest, expected
    /// predecessor receipt digest, and neutral compatibility version (`§25.15`, PR2 binding).
    /// Signature verification and idempotent replay / `560 KeyConflict` checks execute first.
    pub fn append_bound(
        &mut self,
        doc: OutboxDocument,
        expected_workpaper_digest: &str,
        expected_predecessor: &str,
    ) -> Result<OutboxWriteOutcome, BridgeError> {
        doc.verify(&self.signing_secret)?;
        if let Some(outcome) = self.check_existing_key(doc.body.key.as_str(), &doc.body_digest)? {
            return Ok(outcome);
        }
        let wp = doc.body.workpaper.as_ref().ok_or_else(|| {
            BridgeError::StaleWorkpaper("bound append requires workpaper lineage metadata".into())
        })?;
        wp.validate()?;
        if wp.workpaper_digest != expected_workpaper_digest {
            return Err(BridgeError::StaleWorkpaper(format!(
                "workpaper_digest mismatch: expected `{expected_workpaper_digest}`, got `{}`",
                wp.workpaper_digest
            )));
        }
        if wp.expected_predecessor != expected_predecessor {
            return Err(BridgeError::StaleWorkpaper(format!(
                "expected_predecessor mismatch: expected `{expected_predecessor}`, got `{}`",
                wp.expected_predecessor
            )));
        }
        if let Some(ref compat) = self.expected_compat_version
            && wp.compat_version != *compat
        {
            return Err(BridgeError::StaleWorkpaper(format!(
                "compat_version mismatch: expected `{compat}`, got `{}`",
                wp.compat_version
            )));
        }
        self.append(doc)
    }

    /// Append a signed `OutboxDocument` to the ordered log.
    pub fn append(&mut self, doc: OutboxDocument) -> Result<OutboxWriteOutcome, BridgeError> {
        doc.verify(&self.signing_secret)?;
        let key_str = doc.body.key.as_str().to_owned();
        if let Some(outcome) = self.check_existing_key(&key_str, &doc.body_digest)? {
            return Ok(outcome);
        }
        let slot = doc.body.key.slot_id();
        let generation = doc.body.key.generation();
        let next_state = match (&doc.body.entry_class, self.slots.get(&slot)) {
            (EntryClass::Original | EntryClass::Adjusting { .. }, None) => {
                if generation != 0 {
                    return Err(BridgeError::InvalidGenTransition(format!(
                        "first document for slot `{slot}` must use g0, got g{generation}"
                    )));
                }
                SlotState {
                    latest_gen: 0,
                    live_key: Some(key_str.clone()),
                }
            }
            (EntryClass::Original | EntryClass::Adjusting { .. }, Some(prev)) => {
                if let Some(ref live) = prev.live_key {
                    return Err(BridgeError::DuplicateSlotOriginal(format!(
                        "slot `{slot}` already has live entry `{live}`; withdraw or supersede before incrementing gen (or assign a distinct slot for Adjusting)"
                    )));
                }
                if prev.latest_gen.checked_add(1) != Some(generation) {
                    return Err(BridgeError::InvalidGenTransition(format!(
                        "slot `{slot}` requires next sequential generation after withdrawal from g{}, got g{generation}",
                        prev.latest_gen
                    )));
                }
                SlotState {
                    latest_gen: generation,
                    live_key: Some(key_str.clone()),
                }
            }
            (EntryClass::Withdrawal { target_key, .. }, Some(prev)) => {
                if prev.live_key.as_deref() != Some(target_key.as_str()) {
                    return Err(BridgeError::InvalidGenTransition(format!(
                        "withdrawal target `{target_key}` does not match live entry {:?} in slot `{slot}`",
                        prev.live_key
                    )));
                }
                if prev.latest_gen.checked_add(1) != Some(generation) {
                    return Err(BridgeError::InvalidGenTransition(format!(
                        "withdrawal for slot `{slot}` requires next sequential generation after g{}, got g{generation}",
                        prev.latest_gen
                    )));
                }
                SlotState {
                    latest_gen: generation,
                    live_key: None,
                }
            }
            (EntryClass::Supersession { supersedes_key, .. }, Some(prev)) => {
                if prev.live_key.as_deref() != Some(supersedes_key.as_str()) {
                    return Err(BridgeError::InvalidGenTransition(format!(
                        "supersession target `{supersedes_key}` does not match live entry {:?} in slot `{slot}`",
                        prev.live_key
                    )));
                }
                if prev.latest_gen.checked_add(1) != Some(generation) {
                    return Err(BridgeError::InvalidGenTransition(format!(
                        "supersession for slot `{slot}` requires next sequential generation after g{}, got g{generation}",
                        prev.latest_gen
                    )));
                }
                SlotState {
                    latest_gen: generation,
                    live_key: Some(key_str.clone()),
                }
            }
            (EntryClass::Withdrawal { .. } | EntryClass::Supersession { .. }, None) => {
                return Err(BridgeError::InvalidGenTransition(format!(
                    "cannot withdraw or supersede empty slot `{slot}`"
                )));
            }
        };
        let seq = u64::try_from(self.docs.len() + 1)
            .map_err(|_| BridgeError::Arithmetic("outbox sequence overflow".into()))?;
        let receipt = OutboxReceipt {
            seq,
            outbox_id: doc.outbox_id.clone(),
            key: key_str.clone(),
            body_digest: doc.body_digest.clone(),
            fa_entry_identity: doc.fa_entry_identity.clone(),
            workpaper: doc.body.workpaper.clone(),
            already_prepared: false,
        };
        self.slots.insert(slot, next_state);
        self.by_key.insert(key_str, receipt.clone());
        self.docs.push(doc);
        Ok(OutboxWriteOutcome::Prepared(receipt))
    }

    /// Ordered documents stored in the outbox log.
    #[must_use]
    pub fn documents(&self) -> &[OutboxDocument] {
        &self.docs
    }

    #[must_use]
    pub fn live_key_for_slot(&self, slot_id: &str) -> Option<&str> {
        self.slots.get(slot_id).and_then(|s| s.live_key.as_deref())
    }

    /// Head body digest (or `"genesis"` when the log is empty).
    #[must_use]
    pub fn head_digest(&self) -> &str {
        self.docs
            .last()
            .map_or("genesis", |d| d.body_digest.as_str())
    }
}
