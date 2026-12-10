//! FMT-ENV-1 wire boundaries (BD-020).
//!
//! Decoding proves wire validity, not permission to execute an action. Callers
//! must bind decoded actions to the trusted registry, principal and world.
//! Neither an exit status nor a broken connection proves a write did not apply.
#![forbid(unsafe_code)]

mod action;
mod envelope;
mod flags;
pub mod json;
mod paging;
mod stream;
pub mod wire_args;

pub use action::*;
pub use envelope::*;
pub use flags::{Flags, HardFalse};
pub use paging::*;
pub use stream::*;
pub use json::Value as JsonValue;

use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EnvelopeError {
    Json(String),
    Limit,
    MissingField(String),
    UnknownField(String),
    InvalidField(String),
    InvalidFlags(String),
    InvalidAction(String),
    WorldMismatch,
    RegistryMismatch(String),
    FrameAfterTerminal,
    MissingTerminal,
    StreamContextChanged,
}
impl fmt::Display for EnvelopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(message) => write!(f, "invalid JSON: {message}"),
            Self::Limit => f.write_str("envelope exceeds its byte or nesting bound"),
            Self::MissingField(field) => write!(f, "missing envelope field: {field}"),
            Self::UnknownField(field) => write!(f, "unknown envelope field: {field}"),
            Self::InvalidField(field) => write!(f, "invalid envelope field: {field}"),
            Self::InvalidFlags(message) => write!(f, "invalid protected flags: {message}"),
            Self::InvalidAction(message) => write!(f, "invalid action: {message}"),
            Self::WorldMismatch => f.write_str("FPLINE-REF-305 WorldMismatch"),
            Self::RegistryMismatch(message) => write!(f, "registry mismatch: {message}"),
            Self::FrameAfterTerminal => f.write_str("a frame followed the terminal envelope"),
            Self::MissingTerminal => f.write_str("no valid terminal envelope"),
            Self::StreamContextChanged => f.write_str("stream verb, mode or pinned anchor changed"),
        }
    }
}
impl std::error::Error for EnvelopeError {}
impl serde::ser::Error for EnvelopeError {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self::Json(message.to_string())
    }
}

pub(crate) fn token(value: &str, field: &str) -> Result<(), EnvelopeError> {
    if value.is_empty() || value.len() > 512 || value.chars().any(char::is_control) {
        Err(EnvelopeError::InvalidField(field.into()))
    } else {
        Ok(())
    }
}
pub(crate) fn object(value: JsonValue, field: &str)
    -> Result<std::collections::BTreeMap<String, JsonValue>, EnvelopeError>
{
    match value {
        JsonValue::Object(map) => Ok(map),
        _ => Err(EnvelopeError::InvalidField(field.into())),
    }
}
pub(crate) fn take(map: &mut std::collections::BTreeMap<String, JsonValue>, field: &str)
    -> Result<JsonValue, EnvelopeError>
{
    map.remove(field).ok_or_else(|| EnvelopeError::MissingField(field.into()))
}
pub(crate) fn text(value: JsonValue, field: &str) -> Result<String, EnvelopeError> {
    match value {
        JsonValue::String(value) => Ok(value),
        _ => Err(EnvelopeError::InvalidField(field.into())),
    }
}
pub(crate) fn optional_text(value: Option<JsonValue>, field: &str)
    -> Result<Option<String>, EnvelopeError>
{
    match value {
        None | Some(JsonValue::Null) => Ok(None),
        Some(value) => text(value, field).map(Some),
    }
}
pub(crate) fn integer(value: JsonValue, field: &str) -> Result<u64, EnvelopeError> {
    match value {
        JsonValue::Number(value) if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) =>
            value.parse().map_err(|_| EnvelopeError::InvalidField(field.into())),
        _ => Err(EnvelopeError::InvalidField(field.into())),
    }
}
pub(crate) fn array(value: JsonValue, field: &str) -> Result<Vec<JsonValue>, EnvelopeError> {
    match value {
        JsonValue::Array(value) => Ok(value),
        _ => Err(EnvelopeError::InvalidField(field.into())),
    }
}
pub(crate) fn no_fields(map: &std::collections::BTreeMap<String, JsonValue>)
    -> Result<(), EnvelopeError>
{
    if let Some(key) = map.keys().next() {
        Err(EnvelopeError::UnknownField(key.clone()))
    } else {
        Ok(())
    }
}
pub(crate) fn optional_value(value: &Option<String>) -> JsonValue {
    value.as_ref().map_or(JsonValue::Null, |value| JsonValue::String(value.clone()))
}
pub(crate) fn anchored(value: &str) -> Result<(), EnvelopeError> {
    fpline_registry::RuntimeId::parse(value)
        .map_err(|_| EnvelopeError::InvalidField("anchor".into()))?;
    if !value.starts_with("anc_") {
        return Err(EnvelopeError::InvalidField("anchor".into()));
    }
    Ok(())
}
