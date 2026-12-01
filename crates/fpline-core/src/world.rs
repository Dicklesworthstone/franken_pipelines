//! The single parser and printer for §6.3's world key segment.
//!
//! Constructing a value confers no authority. Deployment context, alias minting,
//! and the mapping from opaque episode aliases to sealed truth belong to the
//! owning services, never to this value-type crate.
use crate::{
    determinism::{ClassifiedOutput, OutputClass},
    ids::{IdError, segment},
};
use std::{fmt, str::FromStr};

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct DeploymentId(String);
impl DeploymentId {
    /// Parse the server-assigned lowercase base-32 slug. This validates its
    /// canonical alphabet, not its origin or uniqueness in a deployment store.
    pub fn new(value: impl Into<String>) -> Result<Self, IdError> {
        let value = value.into();
        segment(&value)?;
        base32(&value)?;
        Ok(Self(value))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl fmt::Display for DeploymentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl FromStr for DeploymentId {
    type Err = IdError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}
impl ClassifiedOutput for DeploymentId {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

fn base32(value: &str) -> Result<(), IdError> {
    if value
        .bytes()
        .all(|b| b.is_ascii_lowercase() || matches!(b, b'2'..=b'7'))
    {
        Ok(())
    } else {
        Err(IdError::InvalidCharacter)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Opid(u32);
impl Opid {
    pub fn new(value: u32) -> Result<Self, IdError> {
        if value == 0 {
            Err(IdError::InvalidOpid)
        } else {
            Ok(Self(value))
        }
    }
    pub const fn get(self) -> u32 {
        self.0
    }
}
impl fmt::Display for Opid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}
impl FromStr for Opid {
    type Err = IdError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.is_empty() || value.starts_with('0') || !value.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(IdError::InvalidOpid);
        }
        Self::new(value.parse().map_err(|_| IdError::InvalidOpid)?)
    }
}
impl ClassifiedOutput for Opid {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct EpisodeAlias {
    scenario: String,
    seal: [u8; 4],
}
impl EpisodeAlias {
    /// Parse an opaque alias of exactly `w` and six lowercase base-32 digits.
    /// The scorer supplies both aliases from fresh entropy; accepting their
    /// syntax here does not prove that they were minted by that scorer.
    pub fn new(scenario: impl Into<String>, seal: [u8; 4]) -> Result<Self, IdError> {
        let scenario = scenario.into();
        segment(&scenario)?;
        if scenario.len() != 7 || !scenario.starts_with('w') {
            return Err(IdError::InvalidWorld);
        }
        base32(&scenario[1..])?;
        Ok(Self { scenario, seal })
    }
    pub fn scenario(&self) -> &str {
        &self.scenario
    }
    pub const fn seal(&self) -> &[u8; 4] {
        &self.seal
    }
}
impl ClassifiedOutput for EpisodeAlias {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum WorldId {
    Sim {
        alias: EpisodeAlias,
    },
    ShadowPublic {
        deployment: DeploymentId,
    },
    ShadowOperator {
        deployment: DeploymentId,
        opid: Opid,
    },
    Live {
        deployment: DeploymentId,
        opid: Opid,
    },
}

impl WorldId {
    pub fn parse(value: &str) -> Result<Self, IdError> {
        // Bound before collecting segments. No URL decoding, trimming, case
        // folding or alias normalization is permitted at an identity boundary.
        if value.len() > 2 * crate::ids::MAX_ID_BYTES + 16 {
            return Err(IdError::TooLong);
        }
        let parts: Vec<_> = value.split('.').collect();
        match parts.as_slice() {
            ["sim", scenario, seal_text] => {
                if seal_text.len() != 8 {
                    return Err(IdError::InvalidWorld);
                }
                let mut seal = [0; 4];
                for (index, pair) in seal_text.as_bytes().as_chunks::<2>().0.iter().enumerate() {
                    fn nibble(value: u8) -> Result<u8, IdError> {
                        match value {
                            b'0'..=b'9' => Ok(value - b'0'),
                            b'a'..=b'f' => Ok(value - b'a' + 10),
                            _ => Err(IdError::InvalidWorld),
                        }
                    }
                    seal[index] = (nibble(pair[0])? << 4) | nibble(pair[1])?;
                }
                Ok(Self::Sim {
                    alias: EpisodeAlias::new(*scenario, seal)?,
                })
            }
            ["shp", deployment] => Ok(Self::ShadowPublic {
                deployment: deployment.parse()?,
            }),
            ["sho", deployment, opid] => Ok(Self::ShadowOperator {
                deployment: deployment.parse()?,
                opid: opid.parse()?,
            }),
            ["live", deployment, opid] => Ok(Self::Live {
                deployment: deployment.parse()?,
                opid: opid.parse()?,
            }),
            _ => Err(IdError::InvalidWorld),
        }
    }

    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        self.to_string().into_bytes()
    }

    pub fn from_canonical_bytes(bytes: &[u8]) -> Result<Self, IdError> {
        Self::parse(std::str::from_utf8(bytes).map_err(|_| IdError::InvalidUtf8)?)
    }
}
impl fmt::Display for WorldId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sim { alias } => {
                write!(f, "sim.{}.", alias.scenario)?;
                for byte in alias.seal {
                    write!(f, "{byte:02x}")?;
                }
                Ok(())
            }
            Self::ShadowPublic { deployment } => write!(f, "shp.{deployment}"),
            Self::ShadowOperator { deployment, opid } => write!(f, "sho.{deployment}.{opid}"),
            Self::Live { deployment, opid } => write!(f, "live.{deployment}.{opid}"),
        }
    }
}
impl FromStr for WorldId {
    type Err = IdError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}
impl ClassifiedOutput for WorldId {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_text_round_trip() {
        for line in include_str!("../fixtures/worlds.tsv")
            .lines()
            .filter(|line| !line.starts_with('#'))
        {
            let (verdict, value) = line
                .split_once('\t')
                .expect("world corpus has verdict and text");
            match verdict {
                "valid" => {
                    let world =
                        WorldId::parse(value).unwrap_or_else(|err| panic!("{value}: {err}"));
                    assert_eq!(world.to_string(), value);
                    assert!(!world.to_string().contains(':'));
                    assert_eq!(
                        WorldId::from_canonical_bytes(&world.to_canonical_bytes()).unwrap(),
                        world
                    );
                }
                "invalid" => assert!(WorldId::parse(value).is_err(), "accepted {value}"),
                _ => panic!("unknown corpus verdict"),
            }
        }
    }

    #[test]
    fn every_constructor_prints_a_parseable_world() {
        let deployment = DeploymentId::new("prod2a").unwrap();
        let opid = Opid::new(12345).unwrap();
        for world in [
            WorldId::Sim {
                alias: EpisodeAlias::new("w7kq2ma", [0, 15, 127, 255]).unwrap(),
            },
            WorldId::ShadowPublic {
                deployment: deployment.clone(),
            },
            WorldId::ShadowOperator {
                deployment: deployment.clone(),
                opid,
            },
            WorldId::Live { deployment, opid },
        ] {
            assert_eq!(world.to_string().parse::<WorldId>().unwrap(), world);
        }
    }

    #[test]
    fn deployment_alphabet_and_bounds_are_canonical() {
        const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz234567";
        for byte in 0u8..=127 {
            let slug = format!("a{}z", char::from(byte));
            assert_eq!(
                DeploymentId::new(&slug).is_ok(),
                ALPHABET.contains(&byte),
                "deployment accepted a character outside the base-32 alphabet: {byte}"
            );
            assert_eq!(
                WorldId::parse(&format!("shp.{slug}")).is_ok(),
                ALPHABET.contains(&byte),
                "world parser disagrees with the deployment constructor: {byte}"
            );
        }
        assert!(DeploymentId::new("a".repeat(crate::ids::MAX_ID_BYTES)).is_ok());
        assert_eq!(DeploymentId::new(""), Err(IdError::Empty));
        assert_eq!(
            DeploymentId::new("a".repeat(crate::ids::MAX_ID_BYTES + 1)),
            Err(IdError::TooLong)
        );
        for invalid in ["Prod", "prod-1", "prod_2", "prod0", "prod8", "prod9", "pröd"] {
            assert!(DeploymentId::new(invalid).is_err(), "accepted {invalid}");
        }
    }

    #[test]
    fn episode_alias_is_not_an_arbitrary_identifier() {
        const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz234567";
        for byte in 0u8..=127 {
            let alias = format!("wabcde{}", char::from(byte));
            assert_eq!(
                EpisodeAlias::new(&alias, [0; 4]).is_ok(),
                ALPHABET.contains(&byte),
                "episode accepted a character outside the base-32 alphabet: {byte}"
            );
            assert_eq!(
                WorldId::parse(&format!("sim.{alias}.00000000")).is_ok(),
                ALPHABET.contains(&byte),
                "world parser disagrees with the episode constructor: {byte}"
            );
            let prefix = format!("{}abcdef", char::from(byte));
            assert_eq!(
                EpisodeAlias::new(prefix, [0; 4]).is_ok(),
                byte == b'w',
                "episode alias must start with the exact lowercase w prefix"
            );
        }
        for invalid in ["episode", "episode-1", "a_9", "w", "wabcde", "wabcdefg"] {
            assert!(EpisodeAlias::new(invalid, [0; 4]).is_err(), "accepted {invalid}");
        }
        for valid in ["waaaaaa", "w234567", "wzzzzzz", "w7kq2ma"] {
            let alias = EpisodeAlias::new(valid, [0, 15, 127, 255]).unwrap();
            let world = WorldId::Sim { alias };
            assert_eq!(WorldId::parse(&world.to_string()).unwrap(), world);
        }
    }
}
