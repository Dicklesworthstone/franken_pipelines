//! Pure scoring calculations. No actor input, key custody or I/O here.
//! The host supplies the frozen law and each attained position.
#![forbid(unsafe_code)]

#[cfg(feature = "m2")]
pub mod continuation;
