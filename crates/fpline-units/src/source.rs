//! Registry records are supplied by the registry owner; a citation is provenance,
//! not a claim-admission certificate.
use crate::{RoundingMode, UnitError};
use fpline_core::{Digest, RuleId};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Source {
    reference: String,
    digest: Digest,
}
impl Source {
    pub fn new(reference: impl Into<String>, digest: Digest) -> Result<Self, UnitError> {
        let reference = reference.into();
        if reference.trim().is_empty() || reference.len() > 4096 {
            return Err(UnitError::Invalid("source reference"));
        }
        Ok(Self { reference, digest })
    }
    pub fn reference(&self) -> &str {
        &self.reference
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoundingRule {
    id: RuleId,
    mode: RoundingMode,
    source: Source,
}
impl RoundingRule {
    pub fn new(id: RuleId, mode: RoundingMode, source: Source) -> Result<Self, UnitError> {
        if !id.as_str().starts_with("ROUND-") {
            return Err(UnitError::Invalid("rounding rule id"));
        }
        Ok(Self { id, mode, source })
    }
    pub fn id(&self) -> &RuleId {
        &self.id
    }
    pub const fn mode(&self) -> RoundingMode {
        self.mode
    }
    pub fn source(&self) -> &Source {
        &self.source
    }
}
