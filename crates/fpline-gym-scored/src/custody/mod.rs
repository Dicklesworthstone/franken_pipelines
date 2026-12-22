//! D-20 and AM-44. The host owns the OS boundary, entropy source and
//! private durable journal. This module runs only in the scorer process.
//! Public responses are built field by field, never by redacting a log.

use fpline_core::{
    Digest,
    hash::{derive_key, hash, keyed_hash},
};
use fpline_formats::json::{Value as V, encode_sorted, parse};
use fpline_gym_contract::{
    AccessView, BudgetSpec, DigestHex, Lane, OpaqueEpisodeId, ScoreRecord, SealReceipt, SimAlias,
};
use std::collections::{BTreeMap, BTreeSet};

#[path = "../approval/mod.rs"]
pub mod approval;
mod authority;
mod engine;
mod manifest;
mod protocol;

pub use authority::{agent_commitment, seed_commitment, truth_commitment, verify_seal};
pub use engine::{Custody, Journal, StartPermit};
pub use manifest::{Domain, Entropy};
pub use protocol::Plan;

/// Errors carry no secret, user-supplied text or process-specific diagnostic.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    SelfApproval,
    World,
    KeyConflict,
    Sealed,
    Visibility,
    Foreign,
    OverBudget,
    Estimate,
    Lane,
    Freeze,
    Unfunded,
    Replay,
    Invalid,
    Entropy,
    Collision,
    Clock,
    Storage,
    Busy,
}

impl Error {
    pub const fn refusal(self) -> Option<u16> {
        match self {
            Self::SelfApproval => Some(322),
            Self::World => Some(305),
            Self::KeyConflict => Some(560),
            Self::Sealed => Some(601),
            Self::Visibility => Some(602),
            Self::Foreign => Some(604),
            Self::OverBudget => Some(606),
            Self::Estimate => Some(609),
            Self::Lane => Some(611),
            Self::Freeze => Some(612),
            Self::Unfunded => Some(613),
            Self::Replay => Some(614),
            _ => None,
        }
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "scorer: {self:?}")
    }
}
impl std::error::Error for Error {}
impl From<fpline_gym_contract::GymError> for Error {
    fn from(_: fpline_gym_contract::GymError) -> Self {
        Self::Invalid
    }
}
pub type Result<T> = std::result::Result<T, Error>;
fn check(ok: bool, err: Error) -> Result<()> {
    if ok { Ok(()) } else { Err(err) }
}
fn obj<const N: usize>(items: [(&str, V); N]) -> V {
    V::Object(items.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}
fn canonical(v: &V) -> Result<Vec<u8>> {
    encode_sorted(v).map_err(|_| Error::Invalid)
}
fn content(v: &V) -> Result<Digest> {
    Ok(hash(&canonical(v)?))
}
fn pin(d: Digest) -> V {
    V::string(format!("blake3:{d}"))
}
fn digest(s: &str) -> Result<Digest> {
    let d = Digest::parse_hex(s.strip_prefix("blake3:").ok_or(Error::Invalid)?)
        .map_err(|_| Error::Invalid)?;
    check(d.as_bytes() != &[0; 32], Error::Invalid)?;
    Ok(d)
}
fn unhex(s: &str) -> Result<Vec<u8>> {
    check(
        s.len().is_multiple_of(2) && s.len() <= 65_536,
        Error::Invalid,
    )?;
    let digit = |x: u8| match x {
        b'0'..=b'9' => Ok(x - b'0'),
        b'a'..=b'f' => Ok(x - b'a' + 10),
        _ => Err(Error::Invalid),
    };
    s.as_bytes()
        .chunks_exact(2)
        .map(|p| Ok((digit(p[0])? << 4) | digit(p[1])?))
        .collect()
}
fn fixed<const N: usize>(s: &str) -> Result<[u8; N]> {
    unhex(s)?.try_into().map_err(|_| Error::Invalid)
}
fn hex(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(ALPHABET[usize::from(b >> 4)] as char);
        s.push(ALPHABET[usize::from(b & 15)] as char);
    }
    s
}
fn token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._:-/".contains(&c))
}
trait Fields {
    fn opt(&self, k: &str) -> Result<Option<&V>>;
    fn field(&self, k: &str) -> Result<&V> {
        self.opt(k)?.ok_or(Error::Invalid)
    }
    fn text(&self, k: &str) -> Result<&str> {
        self.field(k)?.as_str().ok_or(Error::Invalid)
    }
    fn id(&self, k: &str) -> Result<&str> {
        let s = self.text(k)?;
        check(token(s), Error::Invalid)?;
        Ok(s)
    }
    fn hash(&self, k: &str) -> Result<Digest> {
        digest(self.text(k)?)
    }
    fn unsigned(&self, k: &str) -> Result<u64> {
        match self.field(k)? {
            V::Number(n) => n.parse().map_err(|_| Error::Invalid),
            _ => Err(Error::Invalid),
        }
    }
    fn rows(&self, k: &str) -> Result<&[V]> {
        match self.field(k)? {
            V::Array(a) => Ok(a),
            _ => Err(Error::Invalid),
        }
    }
    fn keys(&self, expected: &[&str]) -> Result<()>;
}
impl Fields for V {
    fn opt(&self, k: &str) -> Result<Option<&V>> {
        if !matches!(self, V::Object(_)) {
            return Err(Error::Invalid);
        }
        Ok(self.get(k))
    }
    fn keys(&self, expected: &[&str]) -> Result<()> {
        let V::Object(o) = self else {
            return Err(Error::Invalid);
        };
        check(
            o.len() == expected.len() && expected.iter().all(|k| self.get(k).is_some()),
            Error::Invalid,
        )
    }
}
