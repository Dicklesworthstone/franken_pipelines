//! Canonical `WorldId` value type, §6.3 dotted text grammar, and canonical bytes
//! (PR4 lead ruling, §6.3, §6.4, §42.2 L-1).
//!
//! This module is the **single** parser and printer for §6.3 world strings across the
//! entire workspace (`fpline-authz` BD-034 and `fpline-verbs` BD-044 call here and never
//! re-parse world strings):
//! - `sim.<scenario>.<seal8>`: `<scenario>` = `w` + 6 RFC 4648 lowercase base-32 chars (`[a-z2-7]`),
//!   `<seal8>` = 8 lowercase hex chars (`[0-9a-f]{8}`).
//! - `shp.<dep>`: `<dep>` = 1..=32 RFC 4648 lowercase base-32 chars (`[a-z2-7]`).
//! - `sho.<dep>.<opid>`: `<dep>` as above, `<opid>` = 1..=12 ASCII digits (non-zero PHMSA OPID).
//! - `live.<dep>.<opid>`: `<dep>` and `<opid>` as above.
//!
//! Every printed `WorldId` is a single `:`-free ASCII key segment (§6.4) with exact
//! `parse(print(w)) == w` and `print(parse(s)) == s` round-trip guarantees.

use core::fmt;
use core::str::FromStr;

use crate::class::{ClassifiedOutput, FieldClass, OutputClass, OutputSchema};

/// Canonical byte format version tag for [`WorldId::to_canonical_bytes`].
const WORLD_CANON_VERSION: u8 = 1;
const TAG_SIM: u8 = 1;
const TAG_SHADOW_PUBLIC: u8 = 2;
const TAG_SHADOW_OPERATOR: u8 = 3;
const TAG_LIVE: u8 = 4;

/// Maximum byte length of a deployment slug (`<dep>`).
pub const MAX_DEPLOYMENT_SLUG_LEN: usize = 32;

/// Maximum byte length of a PHMSA operator id (`<opid>`).
pub const MAX_OPID_LEN: usize = 12;

/// Operational mode corresponding to a [`WorldId`] (§6.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WorldMode {
    /// Sealed Gym simulation (`sim.<scenario>.<seal8>`).
    Gym,
    /// Public-lane Shadow (`shp.<dep>`).
    ShadowPublic,
    /// Operator-extract Shadow (`sho.<dep>.<opid>`).
    ShadowOperator,
    /// Live-advisory (`live.<dep>.<opid>`).
    Live,
}

/// Typed validation and parse errors for §6.3 `WorldId` strings and canonical bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldIdError {
    /// Input was empty.
    Empty,
    /// Input contained forbidden whitespace, control characters, non-ASCII, or `:`.
    ForbiddenCharacter { byte: u8 },
    /// World kind prefix was not one of `sim`, `shp`, `sho`, or `live`.
    UnknownPrefix { found: String },
    /// Dotted segment count did not match the variant's grammar.
    WrongSegmentCount {
        prefix: &'static str,
        expected: usize,
        found: usize,
    },
    /// Sim `<scenario>` alias did not match `w[a-z2-7]{6}` (also rejects `sc_*` ids).
    InvalidSimScenario { found: String },
    /// Sim `<seal8>` alias did not match `[0-9a-f]{8}`.
    InvalidSimSeal8 { found: String },
    /// Deployment slug `<dep>` did not match RFC 4648 lowercase base-32 `[a-z2-7]{1,32}`.
    InvalidDeploymentSlug { found: String },
    /// Operator id `<opid>` did not match non-zero numeric PHMSA OPID `[0-9]{1,12}`.
    InvalidOpid { found: String },
    /// Canonical byte representation was truncated, had an unknown tag/version, or invalid UTF-8.
    InvalidCanonicalBytes { detail: &'static str },
}

impl fmt::Display for WorldIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("world id is empty"),
            Self::ForbiddenCharacter { byte } => {
                write!(f, "world id contains forbidden byte 0x{byte:02x}")
            }
            Self::UnknownPrefix { found } => {
                write!(
                    f,
                    "unknown world prefix `{found}` (expected `sim`, `shp`, `sho`, or `live`)"
                )
            }
            Self::WrongSegmentCount {
                prefix,
                expected,
                found,
            } => write!(
                f,
                "world `{prefix}` expects {expected} dot-separated segments, got {found}"
            ),
            Self::InvalidSimScenario { found } => write!(
                f,
                "invalid sim scenario alias `{found}` (expected `w` + 6 lowercase RFC 4648 base-32 chars `[a-z2-7]`; never `sc_`)"
            ),
            Self::InvalidSimSeal8 { found } => write!(
                f,
                "invalid sim seal8 `{found}` (expected 8 lowercase hex chars `[0-9a-f]`)"
            ),
            Self::InvalidDeploymentSlug { found } => write!(
                f,
                "invalid deployment slug `{found}` (expected 1..={MAX_DEPLOYMENT_SLUG_LEN} lowercase RFC 4648 base-32 chars `[a-z2-7]`)"
            ),
            Self::InvalidOpid { found } => write!(
                f,
                "invalid PHMSA opid `{found}` (expected 1..={MAX_OPID_LEN} ASCII digits with at least one non-zero digit)"
            ),
            Self::InvalidCanonicalBytes { detail } => {
                write!(f, "invalid canonical WorldId bytes: {detail}")
            }
        }
    }
}

impl std::error::Error for WorldIdError {}

fn is_lower_base32_byte(b: u8) -> bool {
    matches!(b, b'a'..=b'z' | b'2'..=b'7')
}

fn is_lower_hex_byte(b: u8) -> bool {
    matches!(b, b'0'..=b'9' | b'a'..=b'f')
}

/// Opaque per-episode Gym alias (`<scenario>.<seal8>`, e.g., `w7kq2ma.3e81c0d9`).
///
/// Both components are CSPRNG-drawn opaque aliases minted by `fpline-scored`;
/// `fpline-core` validates and compares them without ever resolving or deriving
/// them from `ScenarioId` (`sc_`) or sealed seeds (§6.3, §32.9).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EpisodeAlias {
    scenario: String,
    seal8: String,
}

impl EpisodeAlias {
    /// Validates and constructs an [`EpisodeAlias`] from `<scenario>` and `<seal8>`.
    pub fn new(scenario: &str, seal8: &str) -> Result<Self, WorldIdError> {
        let sb = scenario.as_bytes();
        if sb.len() != 7 || sb[0] != b'w' || !sb[1..].iter().copied().all(is_lower_base32_byte) {
            return Err(WorldIdError::InvalidSimScenario {
                found: scenario.to_owned(),
            });
        }
        let hb = seal8.as_bytes();
        if hb.len() != 8 || !hb.iter().copied().all(is_lower_hex_byte) {
            return Err(WorldIdError::InvalidSimSeal8 {
                found: seal8.to_owned(),
            });
        }
        Ok(Self {
            scenario: scenario.to_owned(),
            seal8: seal8.to_owned(),
        })
    }

    /// Returns the opaque `<scenario>` segment (`w` + 6 base-32 chars).
    #[must_use]
    pub fn scenario(&self) -> &str {
        &self.scenario
    }

    /// Returns the opaque `<seal8>` segment (8 lowercase hex chars).
    #[must_use]
    pub fn seal8(&self) -> &str {
        &self.seal8
    }
}

impl fmt::Display for EpisodeAlias {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.scenario, self.seal8)
    }
}

impl ClassifiedOutput for EpisodeAlias {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_core::world::EpisodeAlias",
            authoritative: true,
            fields: vec![
                FieldClass::classified("scenario", OutputClass::Exact),
                FieldClass::classified("seal8", OutputClass::Exact),
            ],
        }
    }
}

/// Server-assigned lower-case RFC 4648 base-32 deployment slug (`<dep>`, §6.3/§6.4).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DeploymentId(String);

impl DeploymentId {
    /// Validates and constructs a [`DeploymentId`].
    pub fn new(slug: &str) -> Result<Self, WorldIdError> {
        let bytes = slug.as_bytes();
        if bytes.is_empty()
            || bytes.len() > MAX_DEPLOYMENT_SLUG_LEN
            || !bytes.iter().copied().all(is_lower_base32_byte)
        {
            return Err(WorldIdError::InvalidDeploymentSlug {
                found: slug.to_owned(),
            });
        }
        Ok(Self(slug.to_owned()))
    }

    /// Returns the canonical lowercase base-32 deployment slug.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DeploymentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl ClassifiedOutput for DeploymentId {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_core::world::DeploymentId",
            authoritative: true,
            fields: vec![FieldClass::classified("slug", OutputClass::Exact)],
        }
    }
}

/// PHMSA Operator Identifier (`<opid>`, numeric ASCII digits, non-zero).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Opid(String);

impl Opid {
    /// Validates and constructs a PHMSA [`Opid`].
    pub fn new(raw: &str) -> Result<Self, WorldIdError> {
        let bytes = raw.as_bytes();
        if bytes.is_empty()
            || bytes.len() > MAX_OPID_LEN
            || !bytes.iter().all(u8::is_ascii_digit)
            || !bytes.iter().any(|&b| b != b'0')
        {
            return Err(WorldIdError::InvalidOpid {
                found: raw.to_owned(),
            });
        }
        Ok(Self(raw.to_owned()))
    }

    /// Returns the canonical numeric PHMSA OPID string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Opid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl ClassifiedOutput for Opid {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_core::world::Opid",
            authoritative: true,
            fields: vec![FieldClass::classified("digits", OutputClass::Exact)],
        }
    }
}

/// Stable world identity shared across all crates (§6.3, §42.2 L-1).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WorldId {
    /// Gym: `sim.<scenario>.<seal8>`; mapping lives in `fpline-scored` only.
    Sim { alias: EpisodeAlias },
    /// Shadow on the public lane: `shp.<dep>`.
    ShadowPublic { deployment: DeploymentId },
    /// Shadow on authorized operator extracts: `sho.<dep>.<opid>`.
    ShadowOperator {
        deployment: DeploymentId,
        opid: Opid,
    },
    /// Live-advisory: `live.<dep>.<opid>`.
    Live {
        deployment: DeploymentId,
        opid: Opid,
    },
}

impl WorldId {
    /// Single workspace parser for §6.3 dotted world strings (PR4 lead ruling).
    ///
    /// Rejects empty strings, whitespace, control bytes, non-ASCII, embedded `:`,
    /// uppercase characters, `sc_*` scenario ids, and wrong segment counts.
    pub fn parse(input: &str) -> Result<Self, WorldIdError> {
        if input.is_empty() {
            return Err(WorldIdError::Empty);
        }
        for &b in input.as_bytes() {
            if !b.is_ascii() || b.is_ascii_whitespace() || b.is_ascii_control() || b == b':' {
                return Err(WorldIdError::ForbiddenCharacter { byte: b });
            }
        }
        let parts: Vec<&str> = input.split('.').collect();
        match parts[0] {
            "sim" => {
                if parts.len() != 3 {
                    return Err(WorldIdError::WrongSegmentCount {
                        prefix: "sim",
                        expected: 3,
                        found: parts.len(),
                    });
                }
                let alias = EpisodeAlias::new(parts[1], parts[2])?;
                Ok(Self::Sim { alias })
            }
            "shp" => {
                if parts.len() != 2 {
                    return Err(WorldIdError::WrongSegmentCount {
                        prefix: "shp",
                        expected: 2,
                        found: parts.len(),
                    });
                }
                let deployment = DeploymentId::new(parts[1])?;
                Ok(Self::ShadowPublic { deployment })
            }
            "sho" => {
                if parts.len() != 3 {
                    return Err(WorldIdError::WrongSegmentCount {
                        prefix: "sho",
                        expected: 3,
                        found: parts.len(),
                    });
                }
                let deployment = DeploymentId::new(parts[1])?;
                let opid = Opid::new(parts[2])?;
                Ok(Self::ShadowOperator { deployment, opid })
            }
            "live" => {
                if parts.len() != 3 {
                    return Err(WorldIdError::WrongSegmentCount {
                        prefix: "live",
                        expected: 3,
                        found: parts.len(),
                    });
                }
                let deployment = DeploymentId::new(parts[1])?;
                let opid = Opid::new(parts[2])?;
                Ok(Self::Live { deployment, opid })
            }
            other => Err(WorldIdError::UnknownPrefix {
                found: other.to_owned(),
            }),
        }
    }

    /// Single workspace printer for §6.3 dotted world strings (guaranteed `:`-free).
    #[must_use]
    pub fn to_canonical_string(&self) -> String {
        self.to_string()
    }

    /// Returns the operational [`WorldMode`] of this world.
    #[must_use]
    pub const fn mode(&self) -> WorldMode {
        match self {
            Self::Sim { .. } => WorldMode::Gym,
            Self::ShadowPublic { .. } => WorldMode::ShadowPublic,
            Self::ShadowOperator { .. } => WorldMode::ShadowOperator,
            Self::Live { .. } => WorldMode::Live,
        }
    }

    /// Encodes `self` into deterministic versioned canonical bytes:
    /// `[version=1, variant_tag, len_u16_le, field1..., (len_u16_le, field2...)]`.
    #[must_use]
    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(32);
        out.push(WORLD_CANON_VERSION);
        match self {
            Self::Sim { alias } => {
                out.push(TAG_SIM);
                push_str(&mut out, alias.scenario());
                push_str(&mut out, alias.seal8());
            }
            Self::ShadowPublic { deployment } => {
                out.push(TAG_SHADOW_PUBLIC);
                push_str(&mut out, deployment.as_str());
            }
            Self::ShadowOperator { deployment, opid } => {
                out.push(TAG_SHADOW_OPERATOR);
                push_str(&mut out, deployment.as_str());
                push_str(&mut out, opid.as_str());
            }
            Self::Live { deployment, opid } => {
                out.push(TAG_LIVE);
                push_str(&mut out, deployment.as_str());
                push_str(&mut out, opid.as_str());
            }
        }
        out
    }

    /// Decodes a [`WorldId`] from bytes produced by [`Self::to_canonical_bytes`],
    /// validating every component and rejecting trailing garbage.
    pub fn from_canonical_bytes(bytes: &[u8]) -> Result<Self, WorldIdError> {
        if bytes.len() < 2 {
            return Err(WorldIdError::InvalidCanonicalBytes {
                detail: "truncated header",
            });
        }
        if bytes[0] != WORLD_CANON_VERSION {
            return Err(WorldIdError::InvalidCanonicalBytes {
                detail: "unsupported version byte",
            });
        }
        let mut cursor = 2usize;
        let world = match bytes[1] {
            TAG_SIM => {
                let sc = read_str(bytes, &mut cursor)?;
                let s8 = read_str(bytes, &mut cursor)?;
                Self::Sim {
                    alias: EpisodeAlias::new(sc, s8)?,
                }
            }
            TAG_SHADOW_PUBLIC => {
                let dep = read_str(bytes, &mut cursor)?;
                Self::ShadowPublic {
                    deployment: DeploymentId::new(dep)?,
                }
            }
            TAG_SHADOW_OPERATOR => {
                let dep = read_str(bytes, &mut cursor)?;
                let op = read_str(bytes, &mut cursor)?;
                Self::ShadowOperator {
                    deployment: DeploymentId::new(dep)?,
                    opid: Opid::new(op)?,
                }
            }
            TAG_LIVE => {
                let dep = read_str(bytes, &mut cursor)?;
                let op = read_str(bytes, &mut cursor)?;
                Self::Live {
                    deployment: DeploymentId::new(dep)?,
                    opid: Opid::new(op)?,
                }
            }
            _ => {
                return Err(WorldIdError::InvalidCanonicalBytes {
                    detail: "unknown variant tag",
                });
            }
        };
        if cursor != bytes.len() {
            return Err(WorldIdError::InvalidCanonicalBytes {
                detail: "trailing bytes after canonical WorldId",
            });
        }
        Ok(world)
    }
}

fn push_str(out: &mut Vec<u8>, s: &str) {
    let len = u16::try_from(s.len()).unwrap_or(u16::MAX);
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn read_str<'a>(bytes: &'a [u8], cursor: &mut usize) -> Result<&'a str, WorldIdError> {
    if bytes.len().saturating_sub(*cursor) < 2 {
        return Err(WorldIdError::InvalidCanonicalBytes {
            detail: "truncated string length",
        });
    }
    let len = u16::from_le_bytes([bytes[*cursor], bytes[*cursor + 1]]) as usize;
    *cursor += 2;
    if bytes.len().saturating_sub(*cursor) < len {
        return Err(WorldIdError::InvalidCanonicalBytes {
            detail: "truncated string payload",
        });
    }
    let slice = &bytes[*cursor..*cursor + len];
    *cursor += len;
    core::str::from_utf8(slice).map_err(|_| WorldIdError::InvalidCanonicalBytes {
        detail: "invalid UTF-8 in string payload",
    })
}

impl fmt::Display for WorldId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sim { alias } => write!(f, "sim.{alias}"),
            Self::ShadowPublic { deployment } => write!(f, "shp.{deployment}"),
            Self::ShadowOperator { deployment, opid } => write!(f, "sho.{deployment}.{opid}"),
            Self::Live { deployment, opid } => write!(f, "live.{deployment}.{opid}"),
        }
    }
}

impl FromStr for WorldId {
    type Err = WorldIdError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl ClassifiedOutput for WorldId {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_core::world::WorldId",
            authoritative: true,
            fields: vec![
                FieldClass::classified("mode", OutputClass::Exact),
                FieldClass::classified("canonical_text", OutputClass::Exact),
            ],
        }
    }
}
