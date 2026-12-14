//! `FMT-OUTBOX-1` world-first idempotency key grammar and FA entry identity (`§25.5.1`, `§44.4`).
//!
//! Grammar:
//! `fpline1:<world>:fa.<slot_kind>:<book>:<entity>.<system|zone|contract-class>:PM<yyyy-mm>:g<gen>`

use crate::error::BridgeError;
use fpline_core::hash::hash;
use fpline_core::world::WorldId;
use std::fmt;

/// Parsed, canonical `FMT-OUTBOX-1` idempotency key.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct OutboxKey {
    raw: String,
    world: WorldId,
    slot_kind: String,
    book: String,
    entity: String,
    scope_unit: String,
    period_year: u16,
    period_month: u8,
    generation: u64,
}

fn valid_token(s: &str, allow_dot: bool) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_') || (allow_dot && b == b'.')
        })
        && !s.starts_with('.')
        && !s.ends_with('.')
        && !s.contains("..")
}

fn parse_pm(seg: &str) -> Result<(u16, u8), BridgeError> {
    let rest = seg
        .strip_prefix("PM")
        .ok_or_else(|| BridgeError::InvalidKey(format!("expected PM<yyyy-mm>, got `{seg}`")))?;
    let (ys, ms) = rest
        .split_once('-')
        .ok_or_else(|| BridgeError::InvalidKey(format!("expected PM<yyyy-mm>, got `{seg}`")))?;
    if ys.len() != 4
        || ms.len() != 2
        || !ys.bytes().all(|b| b.is_ascii_digit())
        || !ms.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(BridgeError::InvalidKey(format!(
            "invalid production month `{seg}`"
        )));
    }
    let year: u16 = ys
        .parse()
        .map_err(|_| BridgeError::InvalidKey(format!("invalid year in `{seg}`")))?;
    let month: u8 = ms
        .parse()
        .map_err(|_| BridgeError::InvalidKey(format!("invalid month in `{seg}`")))?;
    if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
        return Err(BridgeError::InvalidKey(format!(
            "out-of-range production month `{seg}`"
        )));
    }
    Ok((year, month))
}

fn parse_gen(seg: &str) -> Result<u64, BridgeError> {
    let digits = seg
        .strip_prefix('g')
        .ok_or_else(|| BridgeError::InvalidKey(format!("expected g<gen>, got `{seg}`")))?;
    if digits.is_empty()
        || !digits.bytes().all(|b| b.is_ascii_digit())
        || (digits.len() > 1 && digits.starts_with('0'))
    {
        return Err(BridgeError::InvalidKey(format!(
            "non-canonical generation `{seg}`"
        )));
    }
    digits
        .parse::<u64>()
        .map_err(|_| BridgeError::InvalidKey(format!("generation overflow in `{seg}`")))
}

impl OutboxKey {
    /// Parse and strictly validate a canonical `FMT-OUTBOX-1` key string.
    pub fn parse(raw: &str) -> Result<Self, BridgeError> {
        let parts: Vec<&str> = raw.split(':').collect();
        if parts.len() != 7 {
            return Err(BridgeError::InvalidKey(format!(
                "expected 7 colon-separated segments, got {}",
                parts.len()
            )));
        }
        if parts[0] != "fpline1" {
            return Err(BridgeError::InvalidKey(format!(
                "expected `fpline1` prefix, got `{}`",
                parts[0]
            )));
        }
        let world = WorldId::parse(parts[1])
            .map_err(|e| BridgeError::InvalidKey(format!("invalid world `{}`: {e}", parts[1])))?;
        let slot_kind = parts[2].strip_prefix("fa.").ok_or_else(|| {
            BridgeError::InvalidKey(format!("expected `fa.<slot_kind>` family, got `{}`", parts[2]))
        })?;
        if !valid_token(slot_kind, false) {
            return Err(BridgeError::InvalidKey(format!(
                "invalid slot_kind `{slot_kind}`"
            )));
        }
        let book = parts[3];
        if !valid_token(book, false) {
            return Err(BridgeError::InvalidKey(format!("invalid book `{book}`")));
        }
        let (entity, scope_unit) = parts[4].split_once('.').ok_or_else(|| {
            BridgeError::InvalidKey(format!(
                "subject must be `<entity>.<system|zone|contract-class>`, got `{}`",
                parts[4]
            ))
        })?;
        if !valid_token(entity, false) || !valid_token(scope_unit, true) {
            return Err(BridgeError::InvalidKey(format!(
                "invalid subject `{}`",
                parts[4]
            )));
        }
        let (period_year, period_month) = parse_pm(parts[5])?;
        let generation = parse_gen(parts[6])?;
        Ok(Self {
            raw: raw.to_owned(),
            world,
            slot_kind: slot_kind.to_owned(),
            book: book.to_owned(),
            entity: entity.to_owned(),
            scope_unit: scope_unit.to_owned(),
            period_year,
            period_month,
            generation,
        })
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.raw
    }

    #[must_use]
    pub const fn world(&self) -> &WorldId {
        &self.world
    }

    #[must_use]
    pub fn slot_kind(&self) -> &str {
        &self.slot_kind
    }

    #[must_use]
    pub fn book(&self) -> &str {
        &self.book
    }

    #[must_use]
    pub fn entity(&self) -> &str {
        &self.entity
    }

    #[must_use]
    pub fn scope_unit(&self) -> &str {
        &self.scope_unit
    }

    #[must_use]
    pub fn period(&self) -> String {
        format!("{:04}-{:02}", self.period_year, self.period_month)
    }

    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    /// Logical posting slot (everything before `:g<gen>`). At most one live `Original` may occupy a slot.
    #[must_use]
    pub fn slot_id(&self) -> String {
        format!(
            "fpline1:{}:fa.{}:{}:{}.{}:PM{:04}-{:02}",
            self.world,
            self.slot_kind,
            self.book,
            self.entity,
            self.scope_unit,
            self.period_year,
            self.period_month
        )
    }

    /// Legacy FMT-OUTBOX-1 commitment. It cannot identify a posted FA vertex.
    /// Use [crate::native::entry_vid] with the physical book ID for that.
    /// The local commitment hashes (book, principal_scope, idempotency_key) using
    /// length-prefixed BLAKE3 domain separation (`§25.5.1`).
    pub fn fa_entry_identity(&self, principal_scope: &str) -> Result<String, BridgeError> {
        if principal_scope.trim().is_empty() {
            return Err(BridgeError::InvalidInput(
                "principal_scope must not be empty".into(),
            ));
        }
        let mut buf = Vec::with_capacity(
            32 + self.book.len() + principal_scope.len() + self.raw.len(),
        );
        buf.extend_from_slice(b"fpline.fa_entry_id.v1\0");
        for part in [self.book.as_str(), principal_scope, self.raw.as_str()] {
            let len = u64::try_from(part.len())
                .map_err(|_| BridgeError::Arithmetic("entry identity field length overflow".into()))?;
            buf.extend_from_slice(&len.to_le_bytes());
            buf.extend_from_slice(part.as_bytes());
        }
        Ok(format!("blake3:{}", hash(&buf).to_hex()))
    }
}

impl fmt::Display for OutboxKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}
