use crate::ClaimError;
use fpline_units::{ClassifiedOutput, OutputClass};
use std::fmt;

fn token(text: &str, prefix: &str) -> Result<(), ClaimError> {
    let suffix = text.strip_prefix(prefix)
        .ok_or_else(|| ClaimError::invalid("id", "wrong typed prefix"))?;
    if suffix.is_empty() || text.len() > 256 || !suffix.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-') || (prefix.is_empty() && b == b'.')) || !suffix.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric) || !suffix.as_bytes().last().is_some_and(u8::is_ascii_alphanumeric) {
        return Err(ClaimError::invalid("id", "expected bounded canonical ASCII identity"));
    }
    Ok(())
}
macro_rules! identity {
    ($name:ident, $prefix:literal) => {
        #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
        pub struct $name(String);
        impl $name {
            pub fn parse(text: &str) -> Result<Self, ClaimError> {
                token(text, $prefix)?;
                Ok(Self(text.into()))
            }
            pub fn as_str(&self) -> &str { &self.0 }
        }
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.0) }
        }
        impl ClassifiedOutput for $name { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; }
    };
}
identity!(FilingFactId, "ff_");
identity!(CalibrationId, "calib_");
identity!(TransformId, "transform.");
identity!(ScopeId, "");
