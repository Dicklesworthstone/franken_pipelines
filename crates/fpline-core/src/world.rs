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
    pub fn new(value: impl Into<String>) -> Result<Self, IdError> {
        let value = value.into();
        segment(&value)?;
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
    pub fn new(scenario: impl Into<String>, seal: [u8; 4]) -> Result<Self, IdError> {
        let scenario = scenario.into();
        segment(&scenario)?;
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
        let deployment = DeploymentId::new("prod-1").unwrap();
        let opid = Opid::new(12345).unwrap();
        for world in [
            WorldId::Sim {
                alias: EpisodeAlias::new("episode_123", [0, 15, 127, 255]).unwrap(),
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
}
