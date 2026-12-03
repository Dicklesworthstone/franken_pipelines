//! Versioned name comparisons. Original legal names remain with their source.
//!
//! This comparison profile uses pinned Unicode canonical decomposition, full
//! case folding, mark removal and token boundaries. It is never issuer evidence.
use fpline_claim::ScopeId;
use fpline_core::{Digest, hash::hash};
use std::{collections::BTreeSet, fmt};

mod data {
    include!("normalization_data.rs");
}

pub const UNICODE_VERSION: &str = data::UNICODE_VERSION;
pub const MAX_NAME_BYTES: usize = 4096;
pub const MAX_SUFFIXES: usize = 64;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NormalizationError {
    Empty,
    TooLong,
    UnsupportedScalar(u32),
    InvalidPolicy,
    DuplicateSuffix,
}
impl fmt::Display for NormalizationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("name has no comparison tokens"),
            Self::TooLong => f.write_str("name or normalization policy exceeds its bound"),
            Self::UnsupportedScalar(_) => {
                f.write_str("name contains a scalar outside the pinned profile")
            }
            Self::InvalidPolicy => f.write_str("normalization requires an explicit policy source"),
            Self::DuplicateSuffix => f.write_str("normalization policy repeats a canonical suffix"),
        }
    }
}
impl std::error::Error for NormalizationError {}

#[derive(Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct NormalizedName(String);
impl NormalizedName {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl fmt::Debug for NormalizedName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NormalizedName").finish_non_exhaustive()
    }
}

/// Caller-admitted corporate suffix policy. No spelling list or probability
/// threshold is implicitly substituted for the selected source policy.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NamePolicy {
    id: ScopeId,
    source: Digest,
    suffixes: Vec<String>,
    digest: Digest,
}
impl NamePolicy {
    pub fn from_admitted(
        id: ScopeId,
        source: Digest,
        suffixes: impl IntoIterator<Item = String>,
    ) -> Result<Self, NormalizationError> {
        if source.as_bytes() == &[0; 32] {
            return Err(NormalizationError::InvalidPolicy);
        }
        let mut canonical = BTreeSet::new();
        for suffix in suffixes {
            if canonical.len() >= MAX_SUFFIXES {
                return Err(NormalizationError::TooLong);
            }
            let normalized = tokens(&suffix)?;
            if !canonical.insert(normalized) {
                return Err(NormalizationError::DuplicateSuffix);
            }
        }
        let mut suffixes: Vec<_> = canonical.into_iter().collect();
        // Longest suffix wins, then lexical order. This is independent of the
        // order in which an owner loaded the policy's rows.
        suffixes.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        let mut bytes = b"fpline.crosswalk.name-policy/1\0".to_vec();
        put_text(&mut bytes, id.as_str());
        bytes.extend_from_slice(source.as_bytes());
        bytes.extend_from_slice(function_digest().as_bytes());
        bytes.extend_from_slice(&(suffixes.len() as u64).to_le_bytes());
        for suffix in &suffixes {
            put_text(&mut bytes, suffix);
        }
        Ok(Self {
            id,
            source,
            suffixes,
            digest: hash(&bytes),
        })
    }
    pub fn id(&self) -> &ScopeId {
        &self.id
    }
    pub const fn source(&self) -> Digest {
        self.source
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
    pub fn suffixes(&self) -> &[String] {
        &self.suffixes
    }

    pub fn normalize(&self, value: &str) -> Result<NormalizedName, NormalizationError> {
        let mut normalized = tokens(value)?;
        loop {
            let mut removed = false;
            for suffix in &self.suffixes {
                if normalized.len() > suffix.len()
                    && normalized.ends_with(suffix)
                    && normalized.as_bytes()[normalized.len() - suffix.len() - 1] == b' '
                {
                    normalized.truncate(normalized.len() - suffix.len() - 1);
                    removed = true;
                    break;
                }
            }
            if !removed {
                break;
            }
        }
        // A name made entirely of a suffix remains its own nonempty token;
        // suffix removal cannot turn unrelated legal names into one empty key.
        Ok(NormalizedName(normalized))
    }
}

pub fn function_digest() -> Digest {
    let mut bytes = b"fpline.crosswalk.name-normalization/1\0".to_vec();
    bytes.extend_from_slice(hash(include_bytes!("normalization.rs")).as_bytes());
    bytes.extend_from_slice(hash(include_bytes!("normalization_data.rs")).as_bytes());
    hash(&bytes)
}

fn put_text(bytes: &mut Vec<u8>, value: &str) {
    bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
    bytes.extend_from_slice(value.as_bytes());
}
fn class(code: u32) -> u8 {
    let index = data::CLASS.partition_point(|row| row.0 <= code);
    if index == 0 {
        return 0;
    }
    let row = data::CLASS[index - 1];
    if code <= row.1 { row.2 } else { 0 }
}
fn append(value: char, out: &mut String, separated: &mut bool) -> Result<(), NormalizationError> {
    match class(value as u32) {
        0 => return Err(NormalizationError::UnsupportedScalar(value as u32)),
        1 => {
            if *separated && !out.is_empty() {
                out.push(' ');
            }
            out.push(value);
            *separated = false;
        }
        2 => {}
        _ => *separated = true,
    }
    if out.len() > 4 * MAX_NAME_BYTES {
        return Err(NormalizationError::TooLong);
    }
    Ok(())
}
fn tokens(value: &str) -> Result<String, NormalizationError> {
    if value.len() > MAX_NAME_BYTES {
        return Err(NormalizationError::TooLong);
    }
    let mut out = String::new();
    let mut separated = false;
    for value in value.chars() {
        let code = value as u32;
        if (0xac00..0xd7a4).contains(&code) {
            let syllable = code - 0xac00;
            for code in [
                Some(0x1100 + syllable / 588),
                Some(0x1161 + (syllable % 588) / 28),
                if !syllable.is_multiple_of(28) {
                    Some(0x11a7 + syllable % 28)
                } else {
                    None
                },
            ]
            .into_iter()
            .flatten()
            {
                append(
                    char::from_u32(code).expect("Hangul decomposition scalar"),
                    &mut out,
                    &mut separated,
                )?;
            }
        } else if let Ok(index) = data::FOLD.binary_search_by_key(&code, |row| row.0) {
            for folded in data::FOLD[index].1.chars() {
                append(folded, &mut out, &mut separated)?;
            }
        } else {
            append(value, &mut out, &mut separated)?;
        }
    }
    if out.is_empty() {
        return Err(NormalizationError::Empty);
    }
    Ok(out)
}
